use std::path::{Path, PathBuf};

const BLOCKLIST_FILES: [&str; 4] = ["en.txt", "tr.txt", "ek.txt", "test.txt"];

fn main() {
    println!("cargo:rerun-if-changed=icons");
    copy_blocklists();
    tauri_build::build()
}

fn copy_blocklists() {
    let source = Path::new("src").join("blocklist");
    let out_dir = PathBuf::from(std::env::var("OUT_DIR").expect("OUT_DIR yok"));
    println!("cargo:rerun-if-changed={}", source.display());
    let mut missing = Vec::new();
    for name in BLOCKLIST_FILES {
        let path = source.join(name);
        println!("cargo:rerun-if-changed={}", path.display());
        let text = std::fs::read_to_string(&path).unwrap_or_else(|_| {
            missing.push(name);
            String::new()
        });
        std::fs::write(out_dir.join(format!("blocklist_{name}")), text).expect("liste OUT_DIR'a yazılamadı");
    }
    if missing.iter().any(|name| *name != "test.txt") {
        println!(
            "cargo:warning=Küfür listeleri eksik ({}): asistan adı filtresi bu derlemede kapalı. Bkz. src-tauri/src/blocklist/KAYNAK.md",
            missing.join(", ")
        );
    }
}
