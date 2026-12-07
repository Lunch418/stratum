//! Чтение файлов Stratum 2000: имиджи, проекты, снимки состояния.
//!
//! Все форматы восстановлены по корпусу; спецификации - в `docs/formats/`.

pub mod avi;
pub mod builtin;
pub mod cls;
pub mod cp1251;
pub mod dbf;
pub mod json;
pub mod midi;
pub mod native;
pub mod project;
pub mod reader;
pub mod sequencer;
pub mod tracker;
pub mod vdr;
pub mod writer;

pub use cls::{Child, Class, Link, LinkStyle, Pad, SheetOptions, Variable};
pub use project::{Project, State};
pub use vdr::Picture;
pub use reader::{FormatError, Result};

use std::path::{Path, PathBuf};

/// Проект целиком: `project.spj`, все `.cls` рядом с ним и `_preload.stt`.
#[derive(Debug, Default)]
pub struct LoadedProject {
    pub dir: PathBuf,
    pub project: Project,
    /// Имиджи проекта, затем имиджи подключённых библиотек.
    pub classes: Vec<Class>,
    /// Сколько первых элементов `classes` принадлежат самому проекту.
    pub own_classes: usize,
    pub state: Option<State>,
    /// Папки библиотек, из которых подключены имиджи.
    pub library_dirs: Vec<PathBuf>,
}

impl LoadedProject {
    /// Имидж по имени, без учёта регистра - язык регистронезависим.
    pub fn class(&self, name: &str) -> Option<&Class> {
        self.classes.iter().find(|c| crate::lang::same_name(&c.name, name))
    }

    pub fn root(&self) -> Option<&Class> {
        self.class(&self.project.root)
    }
}

/// Открывает проект по пути к `.spj` или к папке проекта. `libraries` -
/// папки стандартной библиотеки (`library/`, `add.lib/`): их имиджи
/// подключаются после имиджей проекта и не перекрывают одноимённые.
pub fn load_project(
    path: &Path,
    libraries: &[PathBuf],
) -> std::io::Result<std::result::Result<LoadedProject, FormatError>> {
    if native::is_native(path) {
        let mut loaded = match native::load(path)? {
            Ok(p) => p,
            Err(e) => return Ok(Err(e)),
        };
        // библиотеки из project.json - относительно папки проекта
        let mut dirs: Vec<PathBuf> = loaded
            .library_dirs
            .iter()
            .map(|d| if d.is_absolute() { d.clone() } else { loaded.dir.join(d) })
            .collect();
        dirs.extend(libraries.iter().cloned());
        loaded.library_dirs = dirs.clone();
        if let Err(e) = attach_libraries(&dirs, &mut loaded)? {
            return Ok(Err(e));
        }
        return Ok(Ok(loaded));
    }
    let (dir, spj) = if path.is_dir() {
        let spj = std::fs::read_dir(path)?
            .filter_map(|e| e.ok().map(|e| e.path()))
            .find(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("spj") || e.eq_ignore_ascii_case("prj")));
        match spj {
            Some(spj) => (path.to_path_buf(), spj),
            None => return Ok(Err(FormatError {
                path: path.display().to_string(),
                offset: 0,
                message: "в папке нет файла проекта .spj/.prj".into(),
            })),
        }
    } else {
        (path.parent().unwrap_or(Path::new(".")).to_path_buf(), path.to_path_buf())
    };

    let data = std::fs::read(&spj)?;
    let project = match project::parse_project(&data, &spj.display().to_string()) {
        Ok(p) => p,
        Err(e) => return Ok(Err(e)),
    };

    let mut loaded = LoadedProject {
        dir: dir.clone(),
        project,
        library_dirs: libraries.to_vec(),
        ..Default::default()
    };
    if let Err(e) = load_classes(&dir, &mut loaded.classes)? {
        return Ok(Err(e));
    }
    loaded.own_classes = loaded.classes.len();
    if let Err(e) = attach_libraries(libraries, &mut loaded)? {
        return Ok(Err(e));
    }

    // стартовые значения: _preload.stt, а если его нет или он не читается -
    // DEFAULT.STT ("Сохранить в DEFAULT.STT" оригинала, старая редакция)
    for name in ["_preload.stt", "_PRELOAD.STT", "DEFAULT.STT", "default.stt"] {
        let p = dir.join(name);
        if p.exists() {
            let data = std::fs::read(&p)?;
            if let Ok(s) = project::parse_state(&data, &p.display().to_string()) {
                loaded.state = Some(s);
                break;
            }
        }
    }
    Ok(Ok(loaded))
}

/// Сначала папки библиотек, затем своя вшитая библиотека - она даёт только
/// то, чего нигде не нашлось. Проект со свойством `modern_library` (наши
/// примеры) берёт свою раньше.
fn attach_libraries(dirs: &[PathBuf], loaded: &mut LoadedProject) -> std::io::Result<std::result::Result<(), FormatError>> {
    let prefer = loaded.project.properties.iter().any(|p| p.key == builtin::PREFER_PROPERTY);
    if prefer {
        attach_builtin(loaded);
    }
    for lib in dirs {
        if let Err(e) = attach_library(lib, loaded)? {
            return Ok(Err(e));
        }
    }
    attach_builtin(loaded);
    Ok(Ok(()))
}

/// Добавляет имиджи своей библиотеки, которых в проекте ещё нет.
pub fn attach_builtin(loaded: &mut LoadedProject) {
    for c in builtin::library() {
        if loaded.class(&c.name).is_none() {
            loaded.classes.push(c.clone());
        }
    }
}

/// Подключает имиджи библиотеки; одноимённые с уже загруженными пропускаются.
fn attach_library(lib: &Path, loaded: &mut LoadedProject) -> std::io::Result<std::result::Result<(), FormatError>> {
    if !lib.is_dir() {
        return Ok(Ok(()));
    }
    let mut found = Vec::new();
    if let Err(e) = load_classes(lib, &mut found)? {
        return Ok(Err(e));
    }
    for c in found {
        if loaded.class(&c.name).is_none() {
            loaded.classes.push(c);
        }
    }
    Ok(Ok(()))
}

fn load_classes(dir: &Path, out: &mut Vec<Class>) -> std::io::Result<std::result::Result<(), FormatError>> {
    let mut entries: Vec<PathBuf> = Vec::new();
    collect_classes(dir, &mut entries)?;
    entries.sort();
    for file in entries {
        let data = std::fs::read(&file)?;
        if data.len() < 2 || &data[0..2] != b"SB" {
            continue;
        }
        match cls::parse(&data, &file.display().to_string()) {
            Ok(c) => out.push(c),
            Err(e) => return Ok(Err(e)),
        }
    }
    Ok(Ok(()))
}

/// Папки библиотек по умолчанию: `STRATUM_LIBRARY` (список, как в PATH:
/// через `:`, на Windows через `;`), иначе `fixtures/library` и
/// `fixtures/add.lib` в текущем каталоге или выше, иначе установленный
/// Stratum - в Wine или в Program Files.
pub fn default_library_dirs() -> Vec<PathBuf> {
    // список папок в STRATUM_LIBRARY - в формате PATH своей системы
    // (на Windows разделитель ";", пути вида C:\...)
    if let Some(env) = std::env::var_os("STRATUM_LIBRARY") {
        return std::env::split_paths(&env).filter(|p| !p.as_os_str().is_empty()).collect();
    }
    let mut candidates = Vec::new();
    for base in [Path::new("."), Path::new(".."), Path::new("../..")] {
        for sub in ["fixtures/library", "fixtures/add.lib"] {
            candidates.push(base.join(sub));
        }
    }
    // установленный Stratum 2000: под Wine или прямо в Program Files
    let mut installs = Vec::new();
    if let Some(home) = std::env::var_os("HOME") {
        installs.push(Path::new(&home).join(".wine32/drive_c/Program Files/Stratum"));
    }
    for var in ["ProgramFiles(x86)", "ProgramFiles", "ProgramW6432"] {
        if let Some(dir) = std::env::var_os(var) {
            installs.push(Path::new(&dir).join("Stratum"));
        }
    }
    if cfg!(windows) {
        installs.push(PathBuf::from(r"C:\Program Files (x86)\Stratum"));
        installs.push(PathBuf::from(r"C:\Program Files\Stratum"));
    }
    for dir in installs {
        for sub in ["library", "add.lib"] {
            let p = dir.join(sub);
            if !candidates.contains(&p) {
                candidates.push(p);
            }
        }
    }
    candidates.into_iter().filter(|p| p.is_dir()).collect()
}

fn collect_classes(dir: &Path, out: &mut Vec<PathBuf>) -> std::io::Result<()> {
    for entry in std::fs::read_dir(dir)? {
        let path = entry?.path();
        if path.is_dir() {
            collect_classes(&path, out)?;
        } else if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("cls")) {
            out.push(path);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_stt_gives_start_values_without_preload() {
        // проект оригинала без _preload.stt, но с DEFAULT.STT в старой редакции
        let src = PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../fixtures/PROJECTS/samples/ENGINE"));
        if !src.is_dir() {
            return; // корпус собирается локально
        }
        let dir = std::env::temp_dir().join(format!("stratum-default-stt-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        for e in std::fs::read_dir(&src).unwrap().flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            if !name.eq_ignore_ascii_case("_preload.stt") && e.path().is_file() {
                std::fs::copy(e.path(), dir.join(&name)).unwrap();
            }
        }
        let loaded = load_project(&dir, &[]).unwrap().unwrap();
        let state = loaded.state.expect("DEFAULT.STT не прочитан");
        assert_eq!(state.root, "Engine");
        assert!(state.images.iter().any(|i| i.class_name == "Rotate3d"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
