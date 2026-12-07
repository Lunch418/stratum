//! Вшивает в ядро свою библиотеку (`../library`) и примеры (`../examples`).

use std::fmt::Write;
use std::path::Path;

fn walk(dir: &Path, rel: &str, out: &mut Vec<(String, String)>) {
    let mut entries: Vec<_> = std::fs::read_dir(dir).expect("нет папки с данными").map(|e| e.unwrap().path()).collect();
    entries.sort();
    for path in entries {
        let name = format!("{rel}{}", path.file_name().unwrap().to_string_lossy());
        if path.is_dir() {
            walk(&path, &format!("{name}/"), out);
        } else {
            out.push((name, path.display().to_string()));
        }
    }
}

fn main() {
    // CARGO_MANIFEST_DIR абсолютен, canonicalize не нужен (на Windows он даёт \\?\)
    let root = Path::new(&std::env::var("CARGO_MANIFEST_DIR").unwrap()).parent().unwrap().to_path_buf();
    let mut code = String::new();
    for (constant, dir) in [("LIBRARY", "library"), ("EXAMPLES", "examples")] {
        println!("cargo:rerun-if-changed=../{dir}");
        let mut files = Vec::new();
        walk(&root.join(dir), "", &mut files);
        writeln!(code, "pub static {constant}: &[(&str, &str)] = &[").unwrap();
        for (name, path) in files {
            writeln!(code, "    ({name:?}, include_str!({path:?})),").unwrap();
        }
        code.push_str("];\n");
    }
    let out = Path::new(&std::env::var("OUT_DIR").unwrap()).join("builtin.rs");
    std::fs::write(out, code).unwrap();
}
