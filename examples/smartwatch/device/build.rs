//! Compiles the smartwatch for a device, as an app's build does: the files
//! `Main.ljos` reaches into one pack, `Ljos.Design`'s into another, the
//! bindings and handlers of both into the Rust that runs them, and the
//! glyphs the program draws into a bake. The device links no parser and no
//! font, only the engine that reads the packs and the code made from them.
//!
//! `Ljos.Design` is compiled from its own QML (`crates/ljos_design_qml`),
//! as the desktop compiles it into the library it registers: the crate
//! that does that for a desktop needs `std`.

use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use ljos_compiler::reach::{self, ReachFile};
use ljos_engine::MapSource;
use ljos_front::QtTypeOracle;
use ljos_glyphs_bake::{Request, Severity, bake};

/// The file everything is reached from.
const ROOT: &str = "Main";
/// Where `Ljos.Design`'s files are keyed, as its `qmldir` places them.
const DESIGN: &str = "Ljos/Design/";

fn main() {
    let manifest = PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").expect("cargo sets it"));
    let app = manifest.join("..");
    let design = manifest.join("../../../crates/ljos_design_qml/qml");
    for dir in [&app, &design] {
        rerun_for(dir);
    }

    let results = ljos_compiler::compile_roots_styled(&[&app, &design], QtTypeOracle, None)
        .unwrap_or_else(|e| panic!("the smartwatch reads: {e}"));
    let compiled: Vec<_> = results
        .iter()
        .map(|r| {
            let c = match &r.result {
                Ok(c) if !c.has_errors() => c,
                Ok(c) => panic!("{}: {:?}", r.key, c.diagnostics),
                Err(d) => panic!("{}: {d:?}", r.key),
            };
            let text = r
                .path
                .as_deref()
                .and_then(|p| std::fs::read_to_string(p).ok())
                .unwrap_or_default();
            (r, &c.file, text)
        })
        .collect();

    let files: Vec<ReachFile<'_>> = compiled
        .iter()
        .map(|(r, file, text)| ReachFile {
            key: &r.key,
            compiled: file,
            source: Some(text),
        })
        .collect();
    let analysis = reach::analyse(&files, Some(ROOT), &QtTypeOracle);
    let found = analysis.reach;

    // What runs: every file the root reaches, and every file of
    // `Ljos.Design`, which the engine reads by its key when a type of it
    // is first looked up. The 3D watch and the showcase around it are not
    // reached.
    let mut app_files = MapSource::new();
    let mut design_files = MapSource::new();
    let mut design_keys = Vec::new();
    let mut rust = String::new();
    let mut tables = String::new();
    for (r, file, _) in &compiled {
        let is_design = r.key.starts_with(DESIGN);
        if !is_design && r.key != ROOT && !found.files.contains(&r.name()) {
            continue;
        }
        let module = module_of(&r.key);
        // The engine has no JS: the scripts' text and the translatable
        // strings' list would be decoded into the heap and never read.
        let (generated, file) =
            ljos_compiler::aot::generate_stripped(file, &QtTypeOracle, "ljos_engine::aot");
        // The generated code is a build's, not ours to lint. A script's
        // functions are generated in each file that imports it, and a file
        // calls only some of them, hence `dead_code`.
        let _ = writeln!(
            rust,
            "#[allow(unused_mut, unused_variables, unused_assignments, unreachable_code, \
             unused_labels, dead_code, unused_parens, unused_braces, clippy::all, \
             clippy::pedantic)]\n\
             mod {module} {{\n{}\n}}",
            generated.rust
        );
        let _ = write!(tables, "&{module}::FILE, ");
        if is_design {
            design_keys.push(r.key.clone());
            design_files.insert(&r.key, file);
        } else {
            app_files.insert(&r.key, file);
        }
    }
    let _ = writeln!(
        rust,
        "pub static COMPILED: &[&ljos_engine::aot::File] = &[{tables}];"
    );
    let keys: Vec<String> = design_keys.iter().map(|k| format!("{k:?}")).collect();
    let _ = writeln!(
        rust,
        "pub static DESIGN_KEYS: &[&str] = &[{}];",
        keys.join(", ")
    );

    let (request, diagnostics) = Request::from_reach(&found, found.kept_characters([]), &[]);
    for d in &diagnostics {
        match d.severity {
            Severity::Error => panic!("the glyphs: {}", d.message),
            _ => println!("cargo::warning=the glyphs: {}", d.message),
        }
    }
    let glyphs = bake(&request).unwrap_or_else(|e| panic!("the glyphs bake: {e}"));
    // The device links no font: what the bake leaves out or draws from
    // another font than asked is what the device shows where the desktop
    // shows the real glyph, so it is said here, where it can still be
    // fixed, and not found on the panel.
    for d in &glyphs.report.diagnostics {
        match d.severity {
            Severity::Error => panic!("the glyphs bake: {}", d.message),
            _ => println!("cargo::warning=the glyphs bake: {}", d.message),
        }
    }
    assert!(
        glyphs.report.unbaked.is_empty(),
        "the watch shows characters no font draws, which the device would show as \
         the replacement glyph: {:?}",
        glyphs.report.unbaked
    );

    let out = PathBuf::from(std::env::var_os("OUT_DIR").expect("cargo sets it"));
    let write = |name: &str, bytes: &[u8]| {
        std::fs::write(out.join(name), bytes).expect("OUT_DIR is writable");
    };
    write(
        "main.pack",
        &app_files.to_pack().expect("the program packs"),
    );
    write(
        "design.pack",
        &design_files.to_pack().expect("Ljos.Design packs"),
    );
    write("compiled.rs", rust.as_bytes());
    write("glyphs.bake", &glyphs.bytes);
}

/// A Rust module name for the file `key`: its path, with each character
/// a name cannot have as `_`.
fn module_of(key: &str) -> String {
    let mut name = String::from("file_");
    name.extend(key.chars().map(|c| {
        if c.is_ascii_alphanumeric() {
            c.to_ascii_lowercase()
        } else {
            '_'
        }
    }));
    name
}

/// Builds again when a file under `dir` changes, or one is added.
fn rerun_for(dir: &Path) {
    let mut seen = BTreeSet::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(dir) = stack.pop() {
        println!("cargo::rerun-if-changed={}", dir.display());
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            // This crate is under the app's directory: its own build
            // output is not the program.
            let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
            if name == "device" || name == "target" || name == "assets" {
                continue;
            }
            if path.is_dir() {
                stack.push(path);
            } else if seen.insert(path.clone()) {
                println!("cargo::rerun-if-changed={}", path.display());
            }
        }
    }
}
