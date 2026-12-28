//! A part of the toolkit a bundled program takes leaves the JS engine as
//! the program has it. Cargo builds a crate once with every feature anyone
//! asks of it, so one part that asks for `js` links QuickJS into a program
//! built without it (`--no-js`), and into the runtime of a whole set. This
//! asks cargo what examples/packed-app links.

use std::process::Command;

const PROGRAM: &str = "ljos_example_packed_app";
const JS_ENGINE: &str = "ljos_rquickjs_core";

/// The parts that run without the JS engine. Local storage and Lottie are
/// not among them: a database is only reached from a script, and an
/// animation's expressions are one.
const PARTS: [&str; 7] = [
    "folderlistmodel",
    "jsonmodel",
    "media",
    "pdf",
    "positioning",
    "timeline",
    "xml",
];

/// Whether the program links `krate`, built with `features` alone and
/// beside `libraries`, as the bundle builds a set's.
fn links(krate: &str, features: &[&str], libraries: &[String]) -> bool {
    let named: Vec<_> = features.iter().map(|f| format!("{PROGRAM}/{f}")).collect();
    let mut cargo = Command::new(env!("CARGO"));
    cargo
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .args(["tree", "--offline", "--edges", "normal"])
        .args(["--prefix", "none", "--format", "{p}"])
        .args(["--no-default-features", "--features", &named.join(",")])
        .args(["-p", PROGRAM]);
    for library in libraries {
        cargo.args(["-p", library]);
    }
    let out = cargo.output().expect("cargo tree runs");
    assert!(
        out.status.success(),
        "cargo tree failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout)
        .expect("cargo tree prints text")
        .lines()
        .any(|line| line.split_whitespace().next() == Some(krate))
}

#[test]
fn a_part_brings_no_js_engine_into_a_program_without_it() {
    let brings: Vec<_> = PARTS
        .into_iter()
        .filter(|part| links(JS_ENGINE, &[part], &[]))
        .collect();
    assert!(brings.is_empty(), "these link the JS engine: {brings:?}");
}

#[test]
fn a_library_brings_no_js_engine_into_a_set_without_it() {
    let brings: Vec<_> = PARTS
        .into_iter()
        // Built into the runtime, not a library.
        .filter(|part| *part != "media")
        .filter(|part| {
            let library = format!("ljos_{part}_module");
            links(JS_ENGINE, &["dylib", part], &[library])
        })
        .collect();
    assert!(brings.is_empty(), "these link the JS engine: {brings:?}");
}

#[test]
fn the_program_with_the_js_engine_links_it() {
    // So that the tests above cannot pass because the name went stale.
    assert!(links(JS_ENGINE, &["js", "pdf"], &[]));
}
