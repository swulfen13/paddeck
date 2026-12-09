//! Bettet die Web-App (app/dist) in die Companion ein. Fehlt sie, kommt eine Hinweisseite rein,
//! damit `cargo build` auch ohne vorherigen Web-Build funktioniert.

use std::path::Path;

fn main() {
    let manifest = std::env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR");
    let dist = Path::new(&manifest).join("../app/dist");
    let fallback = Path::new(&manifest).join("web-missing");

    let dir = if dist.join("index.html").is_file() {
        dist
    } else {
        println!("cargo:warning=app/dist fehlt – Web-App nicht eingebettet (cd app && npx expo export -p web)");
        fallback
    };
    let dir = dir.canonicalize().expect("Web-Ordner nicht lesbar");
    // Windows liefert "\\?\C:\..." – für include_dir den normalen Pfad nehmen
    let dir = dir.display().to_string();
    let dir = dir.strip_prefix(r"\\?\").unwrap_or(&dir).to_string();

    println!("cargo:rustc-env=PADDECK_WEB_DIR={dir}");
    println!("cargo:rerun-if-changed={dir}");
    println!("cargo:rerun-if-changed=../app/dist");
    println!("cargo:rerun-if-changed=web-missing");
}
