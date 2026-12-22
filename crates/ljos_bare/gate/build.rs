//! Compiles the gate's program into Rust: its files into `static`s the
//! engine reads in place, and its bindings and handlers into the code that
//! runs them, as an app's build for a device does. The gate links no
//! parser and decodes no file.
//!
//! The program is `Main.ljos` around the smartwatch's own clock
//! (`examples/smartwatch/WallClock.ljos`): the part of the watch that
//! runs with no JS engine today. The rest still has expressions only the
//! JS engine runs (`ljos check --stats examples/smartwatch` counts them),
//! so the whole watch joins the gate when those compile.

use std::fmt::Write as _;
use std::path::PathBuf;

use ljos_compiler::{Project, compile_file};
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

    let mut files = Vec::new();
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
        files.push((key, compiled.file));
    }
    let _ = writeln!(
        rust,
        "pub static COMPILED: &[&ljos_engine::aot::File] = &[{tables}];"
    );
    let files: Vec<_> = files.iter().map(|(key, file)| (*key, file)).collect();
    let files = ljos_compiler::aot::place(&[("FILES", &files)], "ljos_engine::aot")
        .unwrap_or_else(|e| panic!("{e}"));

    let out = PathBuf::from(std::env::var_os("OUT_DIR").expect("cargo sets it"));
    std::fs::write(out.join("files.rs"), files).expect("OUT_DIR is writable");
    std::fs::write(out.join("compiled.rs"), rust).expect("OUT_DIR is writable");
}
