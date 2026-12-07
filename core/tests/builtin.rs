//! Своя библиотека и примеры: всё разбирается, считается и рисуется.

use stratum_core::formats::{self, builtin};
use stratum_core::gfx::svg;
use stratum_core::sim::Simulation;

fn open(id: &str) -> Simulation {
    let tag = format!("{:?}", std::thread::current().id()).replace(['(', ')'], "-");
    let base = std::env::temp_dir().join(format!("stratum-examples-{}-{tag}{id}", std::process::id()));
    let dir = builtin::extract_example(id, &base).unwrap();
    let project = formats::load_project(&dir, &[]).unwrap().unwrap();
    let mut sim = Simulation::build(&project).unwrap();
    for _ in 0..150 {
        sim.step().unwrap();
    }
    std::fs::remove_dir_all(base).unwrap();
    sim
}

#[test]
fn library_parses() {
    let lib = builtin::library();
    assert!(lib.len() >= 12);
    for c in lib {
        assert!(stratum_core::lang::parse(&c.text).is_ok(), "{}: {:?}", c.name, stratum_core::lang::parse(&c.text).err());
        assert!(c.icon.is_some(), "{}: нет иконки", c.name);
    }
}

#[test]
fn every_example_draws_a_window() {
    let examples = builtin::examples();
    assert!(examples.len() >= 5);
    for e in examples {
        let sim = open(e.id);
        let gfx = &sim.effects.gfx;
        assert_eq!(gfx.windows.len(), 1, "{}", e.id);
        assert!(sim.effects.missing.is_empty(), "{}: {:?}", e.id, sim.effects.missing);
        let space = gfx.windows.values().next().copied().unwrap();
        assert!(svg::render(gfx.space(space).unwrap()).contains("<path") || svg::render(gfx.space(space).unwrap()).contains("<poly"), "{}", e.id);
    }
}

fn space(sim: &Simulation) -> stratum_core::gfx::Handle {
    *sim.effects.gfx.windows.values().next().unwrap()
}

fn root_value(sim: &Simulation, name: &str) -> f64 {
    let root = (0..sim.instances().len()).find(|&i| sim.instances()[i].parent.is_none()).unwrap();
    sim.value(root, name).unwrap().as_float()
}

fn click(sim: &mut Simulation, x: f64, y: f64) {
    let sp = space(sim);
    sim.mouse(sp, 513, x, y, 1).unwrap();
    sim.mouse(sp, 514, x, y, 0).unwrap();
    sim.step().unwrap();
}

#[test]
fn controls_answer_the_mouse() {
    // флажок и ввод числа
    let mut sim = open("03-traffic");
    click(&mut sim, 269.0, 339.0);
    assert_eq!(root_value(&sim, "night"), 1.0);
    click(&mut sim, 366.0, 382.0);
    assert_eq!(root_value(&sim, "step"), 2.0);
    click(&mut sim, 272.0, 382.0);
    assert_eq!(root_value(&sim, "step"), 1.0);

    // ползунок тянется и за пределами дорожки
    let mut sim = open("01-sine");
    let sp = space(&sim);
    sim.mouse(sp, 513, 170.0, 40.0, 1).unwrap();
    sim.mouse(sp, 512, 130.0, 200.0, 1).unwrap();
    assert!((root_value(&sim, "amp") - 0.5).abs() < 1e-9);
    sim.mouse(sp, 514, 130.0, 200.0, 0).unwrap();
    sim.mouse(sp, 512, 30.0, 40.0, 0).unwrap();
    assert!((root_value(&sim, "amp") - 0.5).abs() < 1e-9);

    // кнопка
    let mut sim = open("02-ball");
    sim.mouse(space(&sim), 513, 390.0, 26.0, 1).unwrap();
    sim.step().unwrap();
    assert_eq!(root_value(&sim, "by"), 80.0);
}

#[test]
fn starter_project_opens_a_window() {
    let base = std::env::temp_dir().join(format!("stratum-starter-{}", std::process::id()));
    let dir = builtin::create_starter(&base).unwrap();
    assert_ne!(builtin::create_starter(&base).unwrap(), dir);
    let project = formats::load_project(&dir, &[]).unwrap().unwrap();
    let mut sim = Simulation::build(&project).unwrap();
    sim.step().unwrap();
    assert_eq!(sim.effects.gfx.windows.len(), 1);
    std::fs::remove_dir_all(base).unwrap();
}

#[test]
fn interrupted_extraction_is_repeated() {
    let base = std::env::temp_dir().join(format!("stratum-partial-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let id = builtin::examples()[0].id;
    // папка на месте state.json обрывает распаковку посередине
    std::fs::create_dir_all(base.join(id).join("state.json")).unwrap();
    assert!(builtin::extract_example(id, &base).is_err());
    assert!(!base.join(id).join("project.json").exists());
    std::fs::remove_dir(base.join(id).join("state.json")).unwrap();
    let dir = builtin::extract_example(id, &base).unwrap();
    assert!(dir.join("project.json").is_file() && dir.join("state.json").is_file());
    std::fs::remove_dir_all(&base).unwrap();
}
