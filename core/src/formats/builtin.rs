//! Своя стандартная библиотека и примеры, вшитые в программу.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use super::json::{self, Json};
use super::project::{Project, Property, PropertyValue};
use super::{native, Child, Class, LoadedProject, Variable};
use crate::player::editor;

include!(concat!(env!("OUT_DIR"), "/builtin.rs"));

/// Свойство проекта: брать свою библиотеку раньше найденной на машине (так
/// помечены наши примеры - им нужны именно наши переменные).
pub const PREFER_PROPERTY: &str = "modern_library";

fn file(table: &'static [(&str, &str)], name: &str) -> Option<&'static str> {
    table.iter().find(|(n, _)| *n == name).map(|(_, text)| *text)
}

/// Имиджи своей библиотеки с иконками.
pub fn library() -> &'static [Class] {
    static CLASSES: OnceLock<Vec<Class>> = OnceLock::new();
    CLASSES.get_or_init(|| {
        let icons = file(LIBRARY, "icons.json").and_then(|t| json::parse(t).ok());
        LIBRARY
            .iter()
            .filter_map(|(name, meta)| {
                let stem = name.strip_suffix(".strat.json")?;
                let text = file(LIBRARY, &format!("{stem}.strat")).unwrap_or_default();
                let mut class = native::class_from_text(meta, text).expect("своя библиотека разбирается");
                if let Some(ops) = icons.as_ref().and_then(|j| j.get(&class.name)).and_then(Json::as_array) {
                    let mut space = editor::open(&class, editor::Kind::Icon);
                    for op in ops {
                        editor::apply(&mut space, op).expect("своя иконка рисуется");
                    }
                    editor::store(&mut class, editor::Kind::Icon, &space);
                }
                Some(class)
            })
            .collect()
    })
}

#[derive(Debug)]
pub struct Example {
    pub id: &'static str,
    pub title: &'static str,
    pub description: &'static str,
}

pub fn examples() -> Vec<Example> {
    EXAMPLES
        .iter()
        .filter_map(|(name, text)| {
            let id = name.strip_suffix("/about.txt")?;
            let (title, description) = text.split_once('\n').unwrap_or((text, ""));
            Some(Example { id, title: title.trim(), description: description.trim() })
        })
        .collect()
}

/// Распаковывает пример в `base/<id>`. Уже распакованный не трогает: там
/// могут быть правки пользователя.
pub fn extract_example(id: &str, base: &Path) -> std::io::Result<PathBuf> {
    if !examples().iter().any(|e| e.id == id) {
        return Err(std::io::Error::new(std::io::ErrorKind::NotFound, "нет такого примера"));
    }
    let dir = base.join(id);
    if dir.join(native::PROJECT_FILE).is_file() {
        return Ok(dir);
    }
    let prefix = format!("{id}/");
    // project.json - признак готового примера, поэтому пишется последним и
    // переименованием: прерванная распаковка в следующий раз повторится
    let mut files: Vec<_> = EXAMPLES.iter().filter_map(|(name, text)| Some((name.strip_prefix(&prefix)?, text))).collect();
    files.sort_by_key(|(name, _)| *name == native::PROJECT_FILE);
    for (name, text) in files {
        let path = dir.join(name);
        std::fs::create_dir_all(path.parent().unwrap_or(&dir))?;
        if name == native::PROJECT_FILE {
            let part = path.with_extension("part");
            std::fs::write(&part, text)?;
            std::fs::rename(part, path)?;
        } else {
            std::fs::write(path, text)?;
        }
    }
    Ok(dir)
}

/// Папка данных программы в профиле пользователя.
pub fn user_dir() -> PathBuf {
    let env = |name: &str| std::env::var_os(name).filter(|v| !v.is_empty()).map(PathBuf::from);
    let base = if cfg!(windows) {
        env("APPDATA")
    } else if cfg!(target_os = "macos") {
        env("HOME").map(|h| h.join("Library/Application Support"))
    } else {
        env("XDG_DATA_HOME").or_else(|| env("HOME").map(|h| h.join(".local/share")))
    };
    base.unwrap_or_else(std::env::temp_dir).join("stratum-modern")
}

/// Где пользователю держать проекты: «Документы/Stratum», а если папки
/// документов не нашлось - папка данных программы.
pub fn projects_dir() -> PathBuf {
    let home = std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).map(PathBuf::from);
    let documents = home.and_then(|home| {
        // на Linux имя папки локализовано и записано в user-dirs.dirs
        let configured = std::fs::read_to_string(home.join(".config/user-dirs.dirs")).ok().and_then(|text| {
            let line = text.lines().find_map(|l| l.trim().strip_prefix("XDG_DOCUMENTS_DIR="))?;
            let value = line.trim_matches('"');
            Some(match value.strip_prefix("$HOME/") {
                Some(rest) => home.join(rest),
                None => PathBuf::from(value),
            })
        });
        Some(configured.unwrap_or_else(|| home.join("Documents"))).filter(|d| d.is_dir() && *d != home)
    });
    match documents {
        Some(d) => d.join("Stratum"),
        None => user_dir().join("projects"),
    }
}

/// Новый проект с окном модели на схеме - в свободной папке внутри `base`.
pub fn create_starter(base: &Path) -> std::io::Result<PathBuf> {
    let dir = (1..)
        .map(|n| base.join(format!("project{n}")))
        .find(|d| !d.exists())
        .expect("свободный номер найдётся");
    let main = Class {
        name: "Main".into(),
        version: 0x3003,
        vars: vec![Variable { name: "HSpace".into(), var_type: "HANDLE".into(), default: String::new(), description: String::new(), flags: 0 }],
        children: vec![Child { class_name: "LGSpace".into(), handle: 2, name: "win".into(), x: 0.0, y: 0.0, flags: 0 }],
        ..Default::default()
    };
    let project = LoadedProject {
        project: Project {
            root: "Main".into(),
            properties: vec![Property { key: PREFER_PROPERTY.into(), value: PropertyValue::Int(1) }],
            ..Default::default()
        },
        classes: vec![main],
        own_classes: 1,
        ..Default::default()
    };
    native::save(&dir, &project)?;
    Ok(dir)
}
