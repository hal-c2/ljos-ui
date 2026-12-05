//! Compiles the application's QML ahead of time into the pack the
//! program embeds: the directory `LJOS_APP_DIR` names, or `qml/` beside
//! this file when it names none (so that the workspace builds and checks
//! this crate like any other). The pack carries no sources: the program
//! links no parser and never reads them. `reach.json` beside it says what
//! the program reaches from its root.

use std::path::PathBuf;

fn main() {
    println!("cargo:rerun-if-env-changed=LJOS_APP_DIR");
    println!("cargo:rerun-if-env-changed=LJOS_APP_ROOT");
    println!("cargo:rerun-if-env-changed=LJOS_APP_TITLE");
    let here = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").expect("cargo sets it"));
    let out = PathBuf::from(std::env::var("OUT_DIR").expect("cargo sets it"));
    let dir = std::env::var_os("LJOS_APP_DIR").map_or_else(|| here.join("qml"), PathBuf::from);
    let root = std::env::var("LJOS_APP_ROOT").unwrap_or_else(|_| "Main".to_owned());
    let title = std::env::var("LJOS_APP_TITLE").unwrap_or_else(|_| root.clone());
    println!("cargo:rustc-env=LJOS_APP_ROOT={root}");
    println!("cargo:rustc-env=LJOS_APP_TITLE={title}");
    // `reach.json` beside the pack reads what the program reaches from the
    // root it runs.
    if let Err(e) = ljos::build::Options::new()
        .without_sources()
        .with_root(root.as_str())
        .compile_dirs(&[&dir], register, &out.join("qml.pack"))
    {
        panic!("{}: {e}", dir.display());
    }
}

#[path = "src/modules.rs"]
mod modules;
use modules::register;
