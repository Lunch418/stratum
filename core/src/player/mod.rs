//! Плеер: локальный HTTP-сервер, отдающий страницу с транспортом и живым
//! окном модели. Внешних зависимостей нет — HTTP разбирается вручную,
//! ровно настолько, насколько нужно странице.
//!
//! Симуляция крутится в отдельном потоке; страница опрашивает `/frame`
//! и отправляет команды и события мыши/клавиатуры на `/event`.

pub mod api;
pub mod editor;
pub mod guard;

use crate::formats::{self, Class, LoadedProject};
use crate::gfx::svg;
use crate::lang;
use crate::sim::{wm, Simulation};
use std::collections::HashMap;
use std::collections::VecDeque;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const PAGE: &str = include_str!("player.html");

#[derive(Debug, Clone)]
enum Event {
    Run,
    Pause,
    Step,
    Reset,
    Back,
    Speed(u32),
    /// Ответ на диалог модели: число (кнопка) или строка (InputBox).
    Dialog { answer: String },
    /// Гипербаза: предыдущая страница.
    HyperBack,
    /// «Больше не замечать» в предупреждении о математической ошибке.
    IgnoreMath,
    /// «Моделирование → Очистить → Закрыть окна / Закрыть потоки»
    CloseWindows,
    CloseStreams,
    Mouse { window: String, msg: u32, x: f64, y: f64, keys: u32 },
    Key { msg: u32, vk: u32 },
    /// Действие в контроле окна модели: код уведомления и новое значение.
    Control { window: String, handle: u32, code: u32, text: Option<String>, checked: Option<bool> },
}

/// Наблюдаемая переменная: значения по тактам для графика.
pub struct Trace {
    pub id: u32,
    pub instance: usize,
    pub var: String,
    pub points: VecDeque<(u64, f64)>,
}

pub const TRACE_LEN: usize = 2000;

/// Условная точка останова: выражение на языке Stratum в контексте
/// экземпляра (`index`) или всех экземпляров имиджа (`class`).
pub struct Breakpoint {
    pub id: u32,
    pub index: Option<usize>,
    pub class: Option<String>,
    pub expr: String,
    pub enabled: bool,
}

/// Где остановилась модель по точке останова или ошибке.
#[derive(Clone)]
pub struct Halt {
    pub kind: &'static str,
    pub message: String,
    pub instance: Option<usize>,
    pub line: u32,
}

pub const HISTORY_LEN: usize = 60;

pub struct Shared {
    /// Папки библиотек — для повторного открытия проектов.
    pub libraries: Vec<PathBuf>,
    /// Проект не открыт (пустая заготовка).
    pub empty: bool,
    pub sim: Simulation,
    /// Снимки перед каждым тактом — для шага назад.
    pub past: VecDeque<Simulation>,
    pub breakpoints: Vec<Breakpoint>,
    pub next_breakpoint: u32,
    /// Последняя остановка: ошибка или точка останова.
    pub halt: Option<Halt>,
    /// Диалог модели, ждущий ответа: такт откачен и будет выполнен заново.
    pub dialog: Option<crate::runtime::builtins::DialogRequest>,
    /// Модель шла, когда появился диалог — после ответа продолжить.
    resume_after_dialog: bool,
    /// Ответы на диалоги текущего (повторяемого) такта.
    dialog_answers: Vec<crate::runtime::Value>,
    /// Гиперпереходы для страницы (одноразовая очередь кадра): эффект смены
    /// страницы, запуск приложения, загрузка другого проекта.
    hyper_events: Vec<crate::formats::vdr::Hyper>,
    pub traces: Vec<Trace>,
    pub next_trace: u32,
    pub running: bool,
    pub fps: u32,
    /// Обработка математических ошибок (свойство проекта `MathMode`):
    /// 0 — остановка, 1 — предупреждение, 2 — протокол, 3 — не замечать.
    pub math_mode: u32,
    events: VecDeque<Event>,
    pub error: Option<String>,
    /// Проект в памяти: правки IDE ложатся сюда, симуляция собирается из него.
    pub project: LoadedProject,
    /// Разобранные тексты по имени имиджа (в нижнем регистре).
    pub models: HashMap<String, lang::Model>,
    /// Есть несохранённые правки.
    pub dirty: bool,
    /// Есть правки, не записанные на диск.
    pub unsaved: bool,
    /// Снимки собственных имиджей для Undo/Redo (правки IDE).
    pub history: Vec<Vec<Class>>,
    pub future: Vec<Vec<Class>>,
}

impl Shared {
    /// Открывает другой проект на месте текущего.
    pub fn open(&mut self, path: PathBuf) -> Result<(), String> {
        let project = load(&path, &self.libraries)?;
        let sim = Simulation::build(&project).map_err(|e| e.to_string())?;
        self.models = project
            .classes
            .iter()
            .filter_map(|c| lang::parse(&c.text).ok().map(|m| (c.name.to_lowercase(), m)))
            .collect();
        self.empty = path.as_os_str().is_empty();
        self.project = project;
        self.sim = sim;
        self.running = false;
        self.error = None;
        self.halt = None;
        self.past.clear();
        self.history.clear();
        self.future.clear();
        self.traces.clear();
        self.breakpoints.clear();
        self.dirty = false;
        self.unsaved = false;
        self.apply_project_options();
        Ok(())
    }

    /// Математические ошибки такта по MathMode: 0 — остановка, 1 —
    /// предупреждение (пауза с выбором, как окно «Математическая ошибка»
    /// оригинала), 2 — запись в сообщения, 3 — не замечать. Значения уже
    /// подставлены ядром так же, как в оригинале.
    fn handle_math_errors(&mut self) {
        let errors = std::mem::take(&mut self.sim.effects.math_errors);
        let Some(first) = errors.first() else { return };
        let more = if errors.len() > 1 { format!(" (и ещё {})", errors.len() - 1) } else { String::new() };
        match self.math_mode {
            0 => {
                self.running = false;
                self.halt = Some(Halt { kind: "error", message: format!("математическая ошибка — {first}{more}"), instance: None, line: 0 });
            }
            1 => {
                self.running = false;
                self.halt = Some(Halt { kind: "math", message: format!("{first}{more}"), instance: None, line: 0 });
            }
            2 => {
                for e in errors {
                    self.sim.effects.log.push(format!("такт {}: математическая ошибка — {e}", self.sim.tick_number()));
                }
            }
            _ => {}
        }
    }

    /// Свойства проекта, влияющие на выполнение: режим ошибок и таймер.
    pub fn apply_project_options(&mut self) {
        use crate::formats::project::PropertyValue;
        let int = |key: &str| match self.project.project.property(key) {
            Some(PropertyValue::Int(i)) => Some(*i),
            _ => None,
        };
        // без свойства — как настройка среды оригинала по умолчанию:
        // окно-предупреждение
        self.math_mode = int("MathMode").unwrap_or(1).min(3);
        if let Some(n) = int("newton_iter") {
            self.sim.newton_iterations = n.clamp(1, 1000) as usize;
        }
        if let Some(e) = int("newton_eps") {
            self.sim.newton_tolerance = 10f64.powi(-(e.min(15) as i32));
        }
        // run_mode 1 — «по таймеру, через N мс»
        if int("run_mode") == Some(1) {
            if let Some(ms) = int("runtimer").filter(|m| *m > 0) {
                self.fps = (1000 / ms).clamp(1, 1000);
            }
        }
    }

    /// Один такт с историей, обработкой ошибки и точками останова.
    pub fn advance(&mut self) {
        self.past.push_back(self.sim.clone());
        if self.past.len() > HISTORY_LEN {
            self.past.pop_front();
        }
        self.sim.effects.dialog_answers = self.dialog_answers.clone();
        let result = self.sim.step();
        // модель спросила пользователя: откатываем такт, ждём ответа и
        // выполняем такт заново уже с ответом
        if let Some(req) = self.sim.effects.dialog_request.take() {
            if let Some(prev) = self.past.pop_back() {
                self.sim = prev;
            }
            self.dialog = Some(req);
            self.resume_after_dialog = self.running;
            self.running = false;
            return;
        }
        self.dialog_answers.clear();
        self.handle_math_errors();
        if let Err(e) = result {
            match self.math_mode {
                0 => {
                    self.running = false;
                    self.error = Some(describe_error(&self.sim, &e));
                    self.halt = Some(Halt { kind: "error", message: e.message.clone(), instance: e.instance, line: e.line });
                }
                // предупреждение — остановка без блокировки продолжения
                1 => {
                    self.running = false;
                    self.halt = Some(Halt { kind: "warning", message: e.message.clone(), instance: e.instance, line: e.line });
                }
                2 => self.sim.effects.log.push(format!("такт {}: {}", self.sim.tick_number(), describe_error(&self.sim, &e))),
                _ => {}
            }
        }
        self.sample_traces();
        self.check_breakpoints();
    }

    pub fn step_back(&mut self) -> bool {
        let Some(prev) = self.past.pop_back() else { return false };
        self.sim = prev;
        self.running = false;
        self.error = None;
        self.halt = None;
        let tick = self.sim.tick_number();
        for t in &mut self.traces {
            while t.points.back().is_some_and(|p| p.0 >= tick) {
                t.points.pop_back();
            }
        }
        true
    }

    fn check_breakpoints(&mut self) {
        if self.breakpoints.is_empty() || self.error.is_some() {
            return;
        }
        let n = self.sim.instances().len();
        let bps: Vec<(u32, Option<usize>, Option<String>, String)> = self
            .breakpoints
            .iter()
            .filter(|b| b.enabled)
            .map(|b| (b.id, b.index, b.class.clone(), b.expr.clone()))
            .collect();
        for (id, index, class, expr) in bps {
            let targets: Vec<usize> = match (index, class) {
                (Some(i), _) if i < n => vec![i],
                (_, Some(c)) => (0..n).filter(|&i| self.sim.instances()[i].class_name.eq_ignore_ascii_case(&c)).collect(),
                _ => Vec::new(),
            };
            for i in targets {
                match self.sim.eval_in(i, &expr) {
                    Ok(v) if v.as_float() != 0.0 => {
                        self.running = false;
                        let path = self.sim.instances()[i].path.clone();
                        self.halt = Some(Halt { kind: "breakpoint", message: format!("точка останова #{id}: {expr} — {path}"), instance: Some(i), line: 0 });
                        self.sim.effects.log.push(format!("остановлено: {expr} в {path} (такт {})", self.sim.tick_number()));
                        return;
                    }
                    Ok(_) => {}
                    Err(e) => {
                        self.sim.effects.log.push(format!("точка останова #{id}: {e}"));
                        if let Some(b) = self.breakpoints.iter_mut().find(|b| b.id == id) {
                            b.enabled = false;
                        }
                    }
                }
            }
        }
    }

    /// После каждого такта дописывает значения наблюдаемых переменных.
    pub fn sample_traces(&mut self) {
        let tick = self.sim.tick_number();
        let n = self.sim.instances().len();
        for t in &mut self.traces {
            if t.instance >= n {
                continue;
            }
            let Some(v) = self.sim.value(t.instance, &t.var) else { continue };
            let f = v.as_float();
            if t.points.back().is_some_and(|p| p.0 == tick) {
                continue;
            }
            t.points.push_back((tick, f));
            if t.points.len() > TRACE_LEN {
                t.points.pop_front();
            }
        }
    }

    /// Вызывается перед каждой правкой проекта: запоминает состояние.
    pub fn remember(&mut self) {
        let own = self.project.classes[..self.project.own_classes].to_vec();
        self.history.push(own);
        if self.history.len() > 100 {
            self.history.remove(0);
        }
        self.future.clear();
        self.dirty = true;
        self.unsaved = true;
    }


    pub fn undo(&mut self) -> bool {
        let Some(snapshot) = self.history.pop() else { return false };
        let lib_count = self.project.classes.len() - self.project.own_classes;
        let current = self.swap_snapshot_keeping(snapshot, lib_count);
        self.future.push(current);
        true
    }

    pub fn redo(&mut self) -> bool {
        let Some(snapshot) = self.future.pop() else { return false };
        let lib_count = self.project.classes.len() - self.project.own_classes;
        let current = self.swap_snapshot_keeping(snapshot, lib_count);
        self.history.push(current);
        true
    }

    fn swap_snapshot_keeping(&mut self, snapshot: Vec<Class>, lib_count: usize) -> Vec<Class> {
        let n = self.project.own_classes;
        let new_len = snapshot.len();
        let current: Vec<Class> = self.project.classes.splice(..n, snapshot).collect();
        self.project.own_classes = new_len;
        debug_assert_eq!(self.project.classes.len() - new_len, lib_count);
        self.reparse();
        self.dirty = true;
        self.unsaved = true;
        current
    }

    /// Перечитывает тексты собственных имиджей после Undo/Redo.
    fn reparse(&mut self) {
        for c in &self.project.classes[..self.project.own_classes] {
            match lang::parse(&c.text) {
                Ok(m) => {
                    self.models.insert(c.name.to_lowercase(), m);
                }
                Err(_) => {
                    self.models.remove(&c.name.to_lowercase());
                }
            }
        }
    }
}

pub struct Options {
    pub project: PathBuf,
    pub libraries: Vec<PathBuf>,
    pub port: u16,
    pub fps: u32,
    /// Папка со сборкой IDE (`app/dist`); без неё отдаётся страница плеера.
    pub static_dir: Option<PathBuf>,
    /// Файлы IDE, вшитые в оболочку (Tauri): путь → (MIME, байты). Проверяются
    /// раньше `static_dir`, поэтому установленной программе папка не нужна.
    pub assets: Option<Assets>,
    /// Токен сессии; `None` — сгенерировать случайный.
    pub token: Option<String>,
}

pub type Assets = Arc<dyn Fn(&str) -> Option<(String, Vec<u8>)> + Send + Sync>;

/// Наибольшее тело запроса: правки растров идут hex-строкой, 32 МБ хватает.
const MAX_BODY: usize = 32 << 20;
/// Одновременных соединений не больше этого — остальные получают 503.
const MAX_CONNECTIONS: usize = 64;

/// Что нужно обработчику запроса кроме общего состояния.
struct Server {
    static_dir: Option<PathBuf>,
    assets: Option<Assets>,
    token: String,
    port: u16,
}

fn load(project: &PathBuf, libraries: &[PathBuf]) -> Result<LoadedProject, String> {
    if project.as_os_str().is_empty() {
        return Ok(empty_project());
    }
    formats::load_project(project, libraries)
        .map_err(|e| format!("{}: {e}", project.display()))?
        .map_err(|e| e.to_string())
}

/// Пустой проект — IDE без открытого файла: один корневой имидж без текста.
fn empty_project() -> LoadedProject {
    let root = Class { name: "Main".into(), version: 0x3003, ..Default::default() };
    let mut project = LoadedProject {
        dir: PathBuf::new(),
        project: formats::Project { root: "Main".into(), ..Default::default() },
        classes: vec![root],
        own_classes: 1,
        state: None,
        library_dirs: Vec::new(),
    };
    formats::attach_builtin(&mut project);
    project
}

/// Запускает плеер и не возвращается, пока сервер жив.
pub fn serve(opts: Options) -> Result<(), String> {
    serve_with(opts, |_, _| {})
}

/// То же, но с уведомлением о фактическом порте (при `port = 0` порт
/// выбирает система) — нужно оболочке Tauri, чтобы открыть окно.
pub fn serve_with(opts: Options, on_ready: impl FnOnce(u16, &str)) -> Result<(), String> {
    let project = load(&opts.project, &opts.libraries)?;
    let sim = Simulation::build(&project).map_err(|e| e.to_string())?;
    let models = project
        .classes
        .iter()
        .filter_map(|c| lang::parse(&c.text).ok().map(|m| (c.name.to_lowercase(), m)))
        .collect();
    let shared = Arc::new(Mutex::new(Shared {
        libraries: opts.libraries.clone(),
        empty: opts.project.as_os_str().is_empty(),
        sim,
        past: VecDeque::new(),
        breakpoints: Vec::new(),
        next_breakpoint: 1,
        halt: None,
        dialog: None,
        dialog_answers: Vec::new(),
        hyper_events: Vec::new(),
        resume_after_dialog: false,
        traces: Vec::new(),
        next_trace: 1,
        running: false,
        fps: opts.fps.max(1),
        math_mode: 0,
        events: VecDeque::new(),
        error: None,
        project,
        models,
        dirty: false,
        unsaved: false,
        history: Vec::new(),
        future: Vec::new(),
    }));
    shared.lock().unwrap().apply_project_options();
    let static_dir = opts.static_dir.clone();

    // поток симуляции: события, затем такт по расписанию
    let worker = Arc::clone(&shared);
    std::thread::spawn(move || loop {
        let started = Instant::now();
        let fps = {
            let mut s = worker.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            while let Some(ev) = s.events.pop_front() {
                guarded(&mut s, |s| apply_event(s, ev));
            }
            if s.running && !s.sim.stopped && s.error.is_none() {
                guarded(&mut s, Shared::advance);
            }
            s.fps
        };
        let budget = Duration::from_millis((1000 / fps.max(1)) as u64);
        let spent = started.elapsed();
        if spent < budget {
            std::thread::sleep(budget - spent);
        }
    });

    let listener = TcpListener::bind(("127.0.0.1", opts.port)).map_err(|e| format!("порт {}: {e}", opts.port))?;
    let port = listener.local_addr().map(|a| a.port()).unwrap_or(opts.port);
    let token = opts.token.clone().unwrap_or_else(guard::new_token);
    println!(
        "{}: http://127.0.0.1:{}/?token={}  (Ctrl+C — выход)",
        if static_dir.is_some() || opts.assets.is_some() { "IDE" } else { "плеер" },
        port,
        token
    );
    on_ready(port, &token);
    let server = Arc::new(Server { static_dir, assets: opts.assets.clone(), token, port });
    let active = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    for stream in listener.incoming() {
        let Ok(mut stream) = stream else { continue };
        use std::sync::atomic::Ordering;
        if active.load(Ordering::SeqCst) >= MAX_CONNECTIONS {
            let _ = stream.write_all(b"HTTP/1.1 503 Service Unavailable\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
            continue;
        }
        let slot = Slot::take(&active);
        let (shared, server) = (Arc::clone(&shared), Arc::clone(&server));
        std::thread::spawn(move || {
            // место освобождается и при панике обработчика (Drop)
            let _slot = slot;
            let _ = stream.set_read_timeout(Some(Duration::from_secs(30)));
            let handled = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| handle(stream, &shared, &server)));
            if handled.is_err() {
                // паника под замком отравила бы общее состояние навсегда:
                // этот запрос потерян, остальные работают дальше
                shared.clear_poison();
            }
        });
    }
    Ok(())
}

/// Занятое соединение: счётчик уменьшается при любом выходе из потока.
struct Slot(Arc<std::sync::atomic::AtomicUsize>);

impl Slot {
    fn take(active: &Arc<std::sync::atomic::AtomicUsize>) -> Slot {
        active.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        Slot(Arc::clone(active))
    }
}

impl Drop for Slot {
    fn drop(&mut self) {
        self.0.fetch_sub(1, std::sync::atomic::Ordering::SeqCst);
    }
}

/// Паника ядра на данных модели (испорченный файл, непредусмотренный
/// случай) не должна отравлять общее состояние и останавливать сервер:
/// модель останавливается с ошибкой, IDE продолжает работать.
fn guarded(s: &mut Shared, f: impl FnOnce(&mut Shared)) {
    if let Err(p) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| f(s))) {
        let msg = p.downcast_ref::<&str>().map(|m| m.to_string()).or_else(|| p.downcast_ref::<String>().cloned()).unwrap_or_default();
        s.running = false;
        s.error = Some(format!("внутренняя ошибка ядра: {msg}"));
    }
}

fn apply_event(s: &mut Shared, ev: Event) {
    match ev {
        Event::Run => s.running = true,
        Event::Pause => s.running = false,
        Event::Step => {
            s.running = false;
            s.halt = None;
            if s.error.is_none() {
                s.advance();
            }
        }
        Event::Back => {
            s.step_back();
        }
        Event::Reset => match Simulation::build(&s.project) {
            Ok(sim) => {
                s.sim = sim;
                s.past.clear();
                s.running = false;
                s.error = None;
                s.halt = None;
                for t in &mut s.traces {
                    t.points.clear();
                }
            }
            Err(e) => s.error = Some(e.to_string()),
        },
        Event::Speed(fps) => s.fps = fps.clamp(1, 1000),
        Event::IgnoreMath => {
            s.math_mode = 3;
            s.halt = None;
            s.running = true;
        }
        Event::CloseWindows => {
            let names = s.sim.effects.gfx.window_order.clone();
            for n in names {
                s.sim.effects.gfx.close_window(&n);
            }
        }
        Event::CloseStreams => {
            // как CloseStream: файл, открытый на запись, получает содержимое
            for (_, st) in std::mem::take(&mut s.sim.effects.streams.items) {
                if let (Some(p), true) = (&st.file, st.writable) {
                    let _ = std::fs::write(p, &st.data);
                }
            }
        }
        Event::HyperBack => {
            s.sim.effects.gfx.hyper_back();
        }
        Event::Dialog { answer } => {
            if let Some(req) = s.dialog.take() {
                let v = match req.kind {
                    "input" | "open" | "save" | "folder" => crate::runtime::Value::Str(answer),
                    "color" => crate::runtime::Value::Color(answer.parse().unwrap_or(0.0)),
                    _ => crate::runtime::Value::Float(answer.parse().unwrap_or(1.0)),
                };
                s.dialog_answers.push(v);
                // повторяем такт с ответом; если модель шла — продолжит сама
                s.advance();
                s.running = s.dialog.is_none() && s.error.is_none() && s.resume_after_dialog;
            }
        }
        Event::Mouse { window, msg, x, y, keys } => {
            if window == crate::runtime::ogre::WINDOW_NAME {
                s.sim.effects.ogre.mouse_event(msg, x, y, keys);
                return;
            }
            if let Some(space) = s.sim.effects.gfx.window_space(&window) {
                // координаты страницы → координаты пространства
                let (ox, oy, k) = s
                    .sim
                    .effects
                    .gfx
                    .space(space)
                    .map(|sp| (sp.origin.0, sp.origin.1, sp.scale.0.max(0.001)))
                    .unwrap_or((0.0, 0.0, 1.0));
                let (sx, sy) = ((x + ox) / k, (y + oy) / k);
                if let Err(e) = s.sim.mouse(space, msg, sx, sy, keys) {
                    s.error = Some(e.message);
                }
                // гипербаза: щелчок по объекту со ссылкой (или по члену группы со
                // ссылкой) — «открыть окно» или системная команда CM_PREVPAGE
                if msg == 514 {
                    let jump = s.sim.effects.gfx.space(space).and_then(|sp| {
                        let mut at = sp.object_at(sx, sy);
                        while let Some(o) = at.and_then(|h| sp.objects.get(&h)) {
                            if o.hyper.is_some() {
                                return o.hyper.clone();
                            }
                            at = o.parent;
                        }
                        // кнопки гипербазы — часто группы растров внутри групп
                        // (флаг 0x1000), в которые попадание не ловит: берём
                        // объект со ссылкой по габариту, верхний по Z-порядку
                        let z = |h: u32| sp.zorder.iter().position(|&q| sp.top_ancestor(q) == h).unwrap_or(0);
                        sp.objects
                            .values()
                            .filter(|o| o.hyper.is_some() && o.visible && sx >= o.x && sx <= o.x + o.w && sy >= o.y && sy <= o.y + o.h)
                            .max_by_key(|o| z(o.handle))
                            .and_then(|o| o.hyper.clone())
                    });
                    match jump {
                        Some(mut h) if h.mode == 0 => {
                            // окно не указано — страница меняется в том же окне
                            if h.window.is_empty() {
                                h.window = window.clone();
                            }
                            let jumped = s.sim.effects.gfx.hyper_jump(&h.window, &h.target);
                            // «Объект» ссылки получает WM_HYPERJUMP (_Target, _Window)
                            if jumped && !h.object.is_empty() {
                                if let Err(e) = s.sim.hyperjump_message(&h.object, &h.target, &h.window) {
                                    s.error = Some(e.message);
                                }
                            }
                            if jumped && !h.effect.is_empty() {
                                s.hyper_events.push(h);
                            }
                        }
                        // запуск приложения и загрузка проекта решает страница
                        Some(h) if h.mode == 1 || h.mode == 2 => s.hyper_events.push(h),
                        Some(h) if h.mode == 4 && h.target.eq_ignore_ascii_case("CM_PREVPAGE") => {
                            s.sim.effects.gfx.hyper_back();
                        }
                        _ => {}
                    }
                }
            }
        }
        Event::Control { window, handle, code, text, checked } => {
            if let Some(space) = s.sim.effects.gfx.window_space(&window) {
                if let Some(o) = s.sim.effects.gfx.space_mut(space).and_then(|sp| sp.objects.get_mut(&handle)) {
                    if let crate::gfx::Shape::Control { text: t, checked: c, .. } = &mut o.shape {
                        if let Some(text) = text {
                            *t = text;
                        }
                        if let Some(checked) = checked {
                            *c = checked;
                        }
                    }
                }
                if let Err(e) = s.sim.control_notify(space, handle, code) {
                    s.error = Some(e.message);
                }
            }
        }
        Event::Key { msg, vk } => {
            s.sim.effects.ogre.key_event(msg, vk);
            let spaces: Vec<_> = s.sim.effects.gfx.spaces.keys().copied().collect();
            for space in spaces {
                if let Err(e) = s.sim.key(space, msg, vk) {
                    s.error = Some(e.message);
                }
            }
        }
    }
}

fn handle(mut stream: TcpStream, shared: &Arc<Mutex<Shared>>, server: &Server) -> std::io::Result<()> {
    let mut reader = BufReader::new(stream.try_clone()?);
    let mut request_line = String::new();
    reader.read_line(&mut request_line)?;
    let mut parts = request_line.split_whitespace();
    let method = parts.next().unwrap_or("").to_string();
    let target = parts.next().unwrap_or("/").to_string();
    let mut content_length = 0usize;
    let mut headers = guard::Headers::default();
    let mut header_count = 0;
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line)? == 0 || line == "\r\n" || line == "\n" {
            break;
        }
        header_count += 1;
        if header_count > 100 || line.len() > 16 << 10 {
            return reply(&mut stream, "431 Request Header Fields Too Large", "text/plain", b"", None);
        }
        if let Some(v) = line.to_ascii_lowercase().strip_prefix("content-length:") {
            content_length = v.trim().parse().unwrap_or(0);
        }
        guard::Headers::read(&line, &mut headers);
    }
    let (path, query) = match target.split_once('?') {
        Some((p, q)) => (p.to_string(), q.to_string()),
        None => (target.clone(), String::new()),
    };

    // чужой Host (DNS rebinding) или чужой Origin — отказ для любого пути
    if !guard::host_ok(&headers, server.port) || !guard::origin_ok(&headers, server.port) {
        return reply(&mut stream, "403 Forbidden", "text/plain", "чужой адрес".as_bytes(), None);
    }
    let query_token = param(&query, "token");
    let authorized = guard::token_ok(&headers, query_token, &server.token);
    // страница IDE с верным токеном в ссылке: запомнить его в cookie
    let set_cookie = (authorized && query_token.is_some()).then(|| format!("{}={}; Path=/; HttpOnly; SameSite=Strict", guard::COOKIE, server.token));
    let is_api = path == "/frame" || path == "/event" || path.starts_with("/api/");
    if is_api && !authorized {
        return reply(&mut stream, "401 Unauthorized", "application/json; charset=utf-8", "{\"error\":\"нет токена сессии: откройте IDE по ссылке из консоли\"}".as_bytes(), None);
    }
    // тело читается только после проверок: иначе любая страница в браузере
    // заставляла бы сервер выделять и ждать до MAX_BODY на каждое соединение
    if content_length > MAX_BODY {
        return reply(&mut stream, "413 Payload Too Large", "text/plain", b"", None);
    }
    let mut body_bytes = Vec::new();
    if authorized && content_length > 0 {
        body_bytes = vec![0; content_length];
        reader.read_exact(&mut body_bytes)?;
    }
    let body_text = String::from_utf8_lossy(&body_bytes).into_owned();

    let (status, mime, body): (&str, &str, Vec<u8>) = match (method.as_str(), path.as_str()) {
        ("GET", "/frame") => ("200 OK", "application/json; charset=utf-8", frame_json(shared).into_bytes()),
        ("POST", "/event") => {
            if let Some(ev) = parse_event(&query) {
                shared.lock().unwrap().events.push_back(ev);
            }
            ("200 OK", "text/plain", b"ok".to_vec())
        }
        // файл проекта или библиотеки по имени (звук, картинки): ищется как
        // ресурсы модели — в папке проекта и библиотек
        ("GET", "/api/file") => {
            let name = param(&query, "name").map(url_decode).unwrap_or_default();
            let found = if name.is_empty() || name.contains("..") {
                None
            } else {
                shared.lock().unwrap().sim.effects.gfx.find_file(&name)
            };
            // звук отдаётся только из папки проекта, не из библиотек и не снаружи
            let found = found.filter(|p| {
                let audio = p.extension().and_then(|e| e.to_str()).is_some_and(|e| matches!(e.to_ascii_lowercase().as_str(), "wav" | "mp3" | "ogg" | "mid" | "midi" | "mod" | "flac" | "aif" | "aiff"));
                !audio || {
                    let root = shared.lock().unwrap().sim.effects.gfx.project_dir.clone();
                    match (std::fs::canonicalize(p), std::fs::canonicalize(root)) {
                        (Ok(p), Ok(r)) => p.starts_with(r),
                        _ => false,
                    }
                }
            });
            // MIDI и MOD отдаются отрисованными в WAV
            let seq = found.as_ref().filter(|p| crate::formats::sequencer::is_sequence(p)).and_then(|p| crate::formats::sequencer::render_cached(p));
            let found = if found.as_ref().is_some_and(|p| crate::formats::sequencer::is_sequence(p)) && seq.is_none() { None } else { found };
            match found.and_then(|p| match &seq {
                Some(w) => Some((p.with_extension("wav"), w.to_vec())),
                None => std::fs::read(&p).ok().map(|d| (p, d)),
            }) {
                Some((p, data)) => {
                    let mime = match p.extension().and_then(|e| e.to_str()).map(|e| e.to_ascii_lowercase()).as_deref() {
                        Some("wav") => "audio/wav",
                        Some("mp3") => "audio/mpeg",
                        Some("ogg") => "audio/ogg",
                        Some("mid") | Some("midi") => "audio/midi",
                        Some("bmp") | Some("dbm") => "image/bmp",
                        Some("png") => "image/png",
                        Some("jpg") | Some("jpeg") => "image/jpeg",
                        _ => "application/octet-stream",
                    };
                    ("200 OK", mime, data)
                }
                None => ("404 Not Found", "text/plain", b"no such file".to_vec()),
            }
        }
        (m, p) if p.starts_with("/api/") => {
            let r = api::handle(m, p, &query, &body_text, shared);
            (r.status, r.mime, r.body.into_bytes())
        }
        ("GET", p) => {
            let found = asset(server, p).or_else(|| asset(server, "/index.html"));
            match found {
                Some((mime, data)) => return reply(&mut stream, "200 OK", &mime, &data, set_cookie.as_deref()),
                // без сборки IDE — встроенная страница плеера
                None => ("200 OK", "text/html; charset=utf-8", PAGE.as_bytes().to_vec()),
            }
        }
        _ => ("405 Method Not Allowed", "text/plain", "метод не поддерживается".as_bytes().to_vec()),
    };
    reply(&mut stream, status, mime, &body, set_cookie.as_deref())
}

/// Файл IDE: сначала вшитый в оболочку, потом из папки сборки.
fn asset(server: &Server, path: &str) -> Option<(String, Vec<u8>)> {
    if let Some(f) = &server.assets {
        if let Some(found) = f(path) {
            return Some(found);
        }
    }
    static_file(server.static_dir.as_deref(), path).map(|(m, d)| (m.to_string(), d))
}

/// Ответ с запретом кэша, встраивания в чужие страницы и подмены типа.
fn reply(stream: &mut TcpStream, status: &str, mime: &str, body: &[u8], set_cookie: Option<&str>) -> std::io::Result<()> {
    let cookie = set_cookie.map(|c| format!("Set-Cookie: {c}\r\n")).unwrap_or_default();
    // страница IDE: скрипты только свои (Monaco — из воркеров blob:), шрифты Google
    let csp = if mime.starts_with("text/html") {
        "Content-Security-Policy: default-src 'self'; script-src 'self' blob:; worker-src 'self' blob:; style-src 'self' 'unsafe-inline'; font-src 'self' data:; img-src 'self' data: blob:; media-src 'self' blob:; connect-src 'self'; frame-ancestors 'none'\r\n"
    } else {
        ""
    };
    let response = format!(
        "HTTP/1.1 {status}\r\nContent-Type: {mime}\r\nContent-Length: {}\r\nCache-Control: no-store\r\n\
         X-Content-Type-Options: nosniff\r\nX-Frame-Options: DENY\r\nReferrer-Policy: no-referrer\r\n{csp}{cookie}Connection: close\r\n\r\n",
        body.len()
    );
    stream.write_all(response.as_bytes())?;
    stream.write_all(body)?;
    stream.flush()
}

/// Файл из папки сборки IDE; пути вне папки не отдаются.
fn static_file(dir: Option<&std::path::Path>, path: &str) -> Option<(&'static str, Vec<u8>)> {
    let dir = dir?;
    let rel = path.trim_start_matches('/');
    // «:» и «\» — диск и разделитель Windows: `dir.join("C:/…")` там дал бы
    // абсолютный путь в обход папки
    if rel.is_empty() || rel.contains("..") || rel.contains(':') || rel.contains('\\') || std::path::Path::new(rel).is_absolute() {
        return None;
    }
    let file = dir.join(rel);
    let data = std::fs::read(&file).ok()?;
    let mime = match file.extension().and_then(|e| e.to_str()).unwrap_or("") {
        "html" => "text/html; charset=utf-8",
        "js" => "text/javascript; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "json" => "application/json; charset=utf-8",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "woff2" => "font/woff2",
        "ttf" => "font/ttf",
        _ => "application/octet-stream",
    };
    Some((mime, data))
}

pub(crate) fn param<'a>(query: &'a str, key: &str) -> Option<&'a str> {
    query.split('&').find_map(|kv| kv.strip_prefix(key).and_then(|rest| rest.strip_prefix('=')))
}

pub(crate) fn url_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'%' if i + 2 < bytes.len() => {
                // по байтам: после «%» может стоять не ASCII, и срез строки
                // по индексу i + 3 разрезал бы букву (паника)
                let hex = |b: u8| (b as char).to_digit(16);
                if let (Some(h), Some(l)) = (hex(bytes[i + 1]), hex(bytes[i + 2])) {
                    let v = (h * 16 + l) as u8;
                    out.push(v);
                    i += 3;
                    continue;
                }
                out.push(b'%');
                i += 1;
            }
            b'+' => {
                out.push(b' ');
                i += 1;
            }
            b => {
                out.push(b);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn parse_event(query: &str) -> Option<Event> {
    let num = |k: &str| param(query, k).and_then(|v| v.parse::<f64>().ok());
    Some(match param(query, "type")? {
        "run" => Event::Run,
        "pause" => Event::Pause,
        "step" => Event::Step,
        "reset" => Event::Reset,
        "back" => Event::Back,
        "speed" => Event::Speed(num("fps")? as u32),
        "dialog" => Event::Dialog { answer: param(query, "answer").map(url_decode).unwrap_or_default() },
        "hyperback" => Event::HyperBack,
        "ignoremath" => Event::IgnoreMath,
        "closewindows" => Event::CloseWindows,
        "closestreams" => Event::CloseStreams,
        "mouse" => Event::Mouse {
            window: url_decode(param(query, "win")?),
            msg: num("msg")? as u32,
            x: num("x")?,
            y: num("y")?,
            keys: num("keys").unwrap_or(0.0) as u32,
        },
        "key" => Event::Key { msg: num("msg").unwrap_or(wm::KEYDOWN as f64) as u32, vk: num("vk")? as u32 },
        "control" => Event::Control {
            window: url_decode(param(query, "win")?),
            handle: num("handle")? as u32,
            code: num("code").unwrap_or(0.0) as u32,
            text: param(query, "text").map(url_decode),
            checked: param(query, "checked").map(|v| v == "1"),
        },
        _ => return None,
    })
}

pub(crate) fn json_string(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn frame_json(shared: &Arc<Mutex<Shared>>) -> String {
    let mut s = shared.lock().unwrap();
    let pending_sounds = std::mem::take(&mut s.sim.effects.sounds);
    s.sim.effects.sounds = pending_sounds.clone();
    // окно рендеринга Ogre: картинка обновляется, когда модель отрисовала кадр
    let ogre_frames = s.sim.effects.ogre.frames_svg();
    let gfx = &s.sim.effects.gfx;
    let mut windows = Vec::new();
    for (i, name) in gfx.window_order.iter().enumerate() {
        let Some(sp) = gfx.window_space(name).and_then(|h| gfx.space(h)) else { continue };
        if !sp.visible {
            continue;
        }
        // контролы отдаются отдельно: страница кладёт поверх SVG настоящие
        // кнопки и поля ввода
        // как в svg::render: translate(-origin) scale(k)
        let (ox, oy, k) = (sp.origin.0, sp.origin.1, sp.scale.0.max(0.001));
        let controls: Vec<String> = sp
            .objects
            .values()
            .filter(|o| o.visible)
            .filter_map(|o| match &o.shape {
                crate::gfx::Shape::Control { class, text, style, checked, enabled, .. } => Some(format!(
                    "{{\"handle\":{},\"class\":{},\"text\":{},\"style\":{},\"checked\":{},\"enabled\":{},\"x\":{},\"y\":{},\"w\":{},\"h\":{}}}",
                    o.handle, json_string(class), json_string(text), style, checked, enabled,
                    o.x * k - ox, o.y * k - oy, o.w * k, o.h * k
                )),
                _ => None,
            })
            .collect();
        windows.push(format!(
            "{{\"id\":{i},\"name\":{},\"w\":{},\"h\":{},\"size\":{},\"style\":{},\"svg\":{},\"controls\":[{}]}}",
            json_string(name),
            sp.client.0,
            sp.client.1,
            json_string(&sp.window_size),
            json_string(&sp.window_style),
            json_string(&svg::render_in(sp, Some(gfx))),
            controls.join(",")
        ));
    }
    for (k, (name, w, h, svg)) in ogre_frames.iter().enumerate() {
        windows.push(format!(
            "{{\"id\":{},\"name\":{},\"w\":{w},\"h\":{h},\"size\":\"default\",\"style\":\"default\",\"svg\":{},\"controls\":[]}}",
            gfx.window_order.len() + k,
            json_string(name),
            json_string(svg)
        ));
    }
    let hyper: Vec<String> = std::mem::take(&mut s.hyper_events)
        .iter()
        .map(|h| format!("{{\"mode\":{},\"target\":{},\"window\":{},\"effect\":{}}}", h.mode, json_string(&h.target), json_string(&h.window), json_string(&h.effect)))
        .collect();
    let mut log: Vec<String> = s.sim.effects.log.iter().rev().take(8).map(|l| json_string(l)).collect();
    if let Some(e) = &s.error {
        log.insert(0, json_string(&format!("ошибка: {e}")));
    }
    // звук: страница проигрывает файлы через /api/file; очередь одноразовая
    s.sim.effects.sounds.clear();
    let sounds: Vec<String> = pending_sounds
        .iter()
        .map(|(cmd, file, looped)| format!("{{\"cmd\":{},\"file\":{},\"loop\":{looped}}}", json_string(cmd), json_string(file)))
        .collect();
    let audio: Vec<String> = std::mem::take(&mut s.sim.effects.audio.cmds)
        .iter()
        .map(|c| {
            format!(
                "{{\"cmd\":{},\"id\":{},\"file\":{},\"volume\":{},\"balance\":{},\"tone\":{},\"repeat\":{},\"pos\":{}}}",
                json_string(c.cmd), c.id, json_string(&c.file), c.volume, c.balance, c.tone, c.repeat, c.pos
            )
        })
        .collect();
    let halt = match &s.halt {
        Some(h) => {
            let inst = h.instance.and_then(|i| s.sim.instances().get(i));
            format!(
                "{{\"kind\":{},\"message\":{},\"instance\":{},\"path\":{},\"class\":{},\"line\":{}}}",
                json_string(h.kind),
                json_string(&h.message),
                h.instance.map(|i| i.to_string()).unwrap_or("null".into()),
                json_string(inst.map(|i| i.path.as_str()).unwrap_or("")),
                json_string(inst.map(|i| i.class_name.as_str()).unwrap_or("")),
                h.line
            )
        }
        None => "null".into(),
    };
    let dialog = match &s.dialog {
        Some(d) => format!(
            "{{\"kind\":{},\"title\":{},\"text\":{},\"style\":{},\"default\":{}}}",
            json_string(d.kind),
            json_string(&d.title),
            json_string(&d.text),
            d.style,
            json_string(&d.default)
        ),
        None => "null".into(),
    };
    // вызовы, которые ядро не выполняет (подсистем нет): плеер показывает
    // их списком, чтобы модель не выглядела работающей, когда это не так
    let mut unsupported: Vec<(&String, &u32)> = s.sim.effects.missing.iter().collect();
    unsupported.sort();
    let unsupported: Vec<String> = unsupported.iter().map(|(n, c)| format!("{{\"name\":{},\"count\":{c}}}", json_string(n))).collect();
    let browse: Vec<String> = s
        .sim
        .effects
        .dbs
        .browse
        .iter()
        .map(|b| {
            let cols: Vec<String> = b
                .columns
                .iter()
                .map(|c| format!("{{\"field\":{},\"width\":{},\"header\":{},\"readonly\":{}}}", json_string(&c.field), c.width, json_string(&c.header), c.readonly))
                .collect();
            let file = b.file.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            format!("{{\"window\":{},\"file\":{},\"columns\":[{}]}}", json_string(&b.window), json_string(&file), cols.join(","))
        })
        .collect();
    format!(
        "{{\"tick\":{},\"running\":{},\"stopped\":{},\"canBack\":{},\"canHyperBack\":{},\"halt\":{},\"dialog\":{},\"unsupported\":[{}],\"browse\":[{}],\"windows\":[{}],\"sounds\":[{}],\"audio\":[{}],\"hyper\":[{}],\"log\":[{}]}}",
        s.sim.tick_number(),
        s.running,
        s.sim.stopped,
        !s.past.is_empty(),
        !s.sim.effects.gfx.hyper_history.is_empty(),
        halt,
        dialog,
        unsupported.join(","),
        browse.join(","),
        windows.join(","),
        sounds.join(","),
        audio.join(","),
        hyper.join(","),
        log.join(",")
    )
}

/// Текст ошибки с именем экземпляра и строкой.
fn describe_error(sim: &Simulation, e: &crate::sim::interp::RuntimeError) -> String {
    let mut out = e.message.clone();
    if let Some(inst) = e.instance.and_then(|i| sim.instances().get(i)) {
        out = format!("{} [{}]: {out}", inst.path, inst.class_name);
    }
    if e.line > 0 {
        out = format!("{out} (строка {})", e.line);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn url_decode_survives_broken_escapes() {
        assert_eq!(url_decode("a%20b+c"), "a b c");
        assert_eq!(url_decode("%D0%96"), "Ж");
        // «%» и сразу не-ASCII: раньше срез строки паниковал
        assert_eq!(url_decode("%aЖ"), "%aЖ");
        assert_eq!(url_decode("%Жa"), "%Жa");
        assert_eq!(url_decode("%+1"), "% 1");
        assert_eq!(url_decode("100%"), "100%");
    }

    #[test]
    fn static_files_stay_inside_build_folder() {
        let dir = std::env::temp_dir().join(format!("stratum-static-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("index.html"), "ok").unwrap();
        assert!(static_file(Some(&dir), "/index.html").is_some());
        for bad in ["/../etc/passwd", "/C:/Windows/win.ini", "/C:\\Windows\\win.ini", "//etc/passwd", "/\\\\server\\share\\x"] {
            assert!(static_file(Some(&dir), bad).is_none(), "{bad}");
        }
        let _ = std::fs::remove_file(dir.join("index.html"));
        let _ = std::fs::remove_dir(&dir);
    }

    #[test]
    fn slot_is_released_when_handler_panics() {
        let active = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let slot = Slot::take(&active);
        assert_eq!(active.load(std::sync::atomic::Ordering::SeqCst), 1);
        let _ = std::thread::spawn(move || {
            let _slot = slot;
            panic!("обработчик упал");
        })
        .join();
        assert_eq!(active.load(std::sync::atomic::Ordering::SeqCst), 0);
    }

    #[test]
    fn panic_in_model_stops_it_without_poisoning() {
        let project = empty_project();
        let sim = Simulation::build(&project).unwrap();
        let shared = Arc::new(Mutex::new(Shared {
            libraries: Vec::new(),
            empty: true,
            sim,
            past: VecDeque::new(),
            breakpoints: Vec::new(),
            next_breakpoint: 1,
            halt: None,
            dialog: None,
            resume_after_dialog: false,
            dialog_answers: Vec::new(),
            hyper_events: Vec::new(),
            traces: Vec::new(),
            next_trace: 1,
            running: true,
            fps: 30,
            math_mode: 0,
            events: VecDeque::new(),
            error: None,
            project,
            models: HashMap::new(),
            dirty: false,
            unsaved: false,
            history: Vec::new(),
            future: Vec::new(),
        }));
        {
            let mut s = shared.lock().unwrap();
            guarded(&mut s, |_| panic!("испорченный растр"));
            assert!(!s.running);
            assert!(s.error.as_deref().is_some_and(|e| e.contains("испорченный растр")));
        }
        assert!(!shared.is_poisoned());
    }
}
