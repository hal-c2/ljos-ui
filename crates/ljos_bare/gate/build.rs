//! Compiles the gate's program into the pack it embeds, and its bindings
//! and handlers into the Rust that runs them, as an app's build does: the
//! gate links no parser, only the engine that reads the pack and the code
//! made from it.
//!
//! The program is `Main.ljos` around the smartwatch's own clock
//! (`examples/smartwatch/WallClock.ljos`): the part of the watch that
//! runs with no JS engine today. The rest still has expressions only the
//! JS engine runs (`ljos check --stats examples/smartwatch` counts them),
//! so the whole watch joins the gate when those compile.

use std::fmt::Write as _;
use std::path::PathBuf;

use ljos_compiler::{Project, compile_file};
use ljos_engine::MapSource;
use ljos_front::QtTypeOracle;

/// Each file the program loads: its key, its path from this crate and the
/// module its compiled code goes in.
const FILES: [(&str, &str, &str); 2] = [
    (
        "WallClock",
        "../../../examples/smartwatch/WallClock.ljos",
        "wall_clock",
    ),
    ("Main", "Main.ljos", "main_file"),
];

fn main() {
    let manifest = PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").expect("cargo sets it"));
    let mut project = Project::new(QtTypeOracle);
    for (key, path, _) in FILES {
        let path = manifest.join(path);
        println!("cargo::rerun-if-changed={}", path.display());
        let source =
            std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        project.add_ljos(key, source);
    }

    let mut files = MapSource::new();
    let mut rust = String::new();
    let mut tables = String::new();
    for (key, _, module) in FILES {
        let compiled = compile_file(&project, key).unwrap_or_else(|d| panic!("{key}: {d:?}"));
        assert!(!compiled.has_errors(), "{key}: {:?}", compiled.diagnostics);
        let generated =
            ljos_compiler::aot::generate(&compiled.file, &QtTypeOracle, "ljos_engine::aot");
        // The generated code is a build's, not ours to lint.
        let _ = writeln!(
            rust,
            "#[allow(unused_mut, unused_variables, unused_assignments, unreachable_code, \
             unused_labels, unused_parens, unused_braces, clippy::all, clippy::pedantic)]\n\
             mod {module} {{\n{}\n}}",
            generated.rust
        );
        let _ = write!(tables, "&{module}::FILE, ");
        files.insert(key, compiled.file);
    }
    let _ = writeln!(
        rust,
        "pub static COMPILED: &[&ljos_engine::aot::File] = &[{tables}];"
    );
    let pack = files.to_pack().expect("the program packs");

    let out = PathBuf::from(std::env::var_os("OUT_DIR").expect("cargo sets it"));
    std::fs::write(out.join("main.pack"), pack).expect("OUT_DIR is writable");
    std::fs::write(out.join("compiled.rs"), rust).expect("OUT_DIR is writable");
}
