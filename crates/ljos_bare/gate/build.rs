//! Compiles `Main.ljos` into the pack the gate embeds, as an app's build
//! does: the gate links no parser, only the engine that reads the pack.

use std::path::PathBuf;

use ljos_compiler::{Project, compile_file};
use ljos_engine::MapSource;
use ljos_front::QtTypeOracle;

fn main() {
    let manifest = PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").expect("cargo sets it"));
    let main = manifest.join("Main.ljos");
    println!("cargo::rerun-if-changed={}", main.display());
    let source =
        std::fs::read_to_string(&main).unwrap_or_else(|e| panic!("{}: {e}", main.display()));

    let mut project = Project::new(QtTypeOracle);
    project.add_ljos("Main", source);
    let compiled = compile_file(&project, "Main").unwrap_or_else(|d| panic!("Main.ljos: {d:?}"));
    assert!(
        !compiled.has_errors(),
        "Main.ljos: {:?}",
        compiled.diagnostics
    );
    let mut files = MapSource::new();
    files.insert("Main", compiled.file);
    let pack = files.to_pack().expect("the program packs");

    let out = PathBuf::from(std::env::var_os("OUT_DIR").expect("cargo sets it"));
    std::fs::write(out.join("main.pack"), pack).expect("OUT_DIR is writable");
}
