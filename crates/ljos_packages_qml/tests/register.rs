//! `Packages` in a host that links no compiler, as such a host registers
//! it: through the facade alone, with [`ljos_packages_qml::register`].
//! `ljos run` always hands its compiler in, so the features cannot reach
//! this path.

use std::fs;
use std::path::Path;

use ljos::prelude::*;
use ljos_packages_qml::{Packages, register};

/// Installs the package in `file` into `folder` with `Packages`, and says
/// how its promise was answered.
fn install(file: &Path, folder: &Path) -> String {
    let engine = ljos::engine();
    register(&engine);
    let packages = engine
        .create_by_name("Ljos.Packages", "Packages", None)
        .unwrap();
    let folder = Url(Atom::from(file_url(folder).as_str()));
    engine.set(packages, Packages::FOLDER, folder).unwrap();
    let promise = engine
        .invoke_by_name(
            packages,
            "install",
            &[Value::from(file_url(file).as_str()), Value::Undefined],
        )
        .unwrap();
    let watch = engine
        .eval_js(
            "(p) => p.then(() => { globalThis.answered = 'installed' }, \
             (e) => { globalThis.answered = `refused: ${e.message}` })",
        )
        .unwrap();
    engine.try_call_js(&watch, &[promise]).unwrap();
    Platform::of(&engine).finish(&engine);
    engine.run_pending_calls();
    engine
        .eval_js("globalThis.answered")
        .unwrap()
        .to_js_string()
        .to_string()
}

fn package(dir: &Path, entry: &str, files: &[(&str, &str)]) -> Vec<u8> {
    let manifest = format!(
        r#"{{"kind":"plugin","id":"org.example.hello","version":"1.0.0","ljos":">=0.0.0","entry":"{entry}"}}"#
    );
    fs::write(dir.join("manifest.json"), manifest).unwrap();
    for (name, text) in files {
        fs::write(dir.join(name), text).unwrap();
    }
    ljos_packages::pack(dir).unwrap()
}

#[test]
fn a_host_without_a_compiler_refuses_a_package_that_carries_source() {
    let made = tempfile::tempdir().unwrap();
    let source = made.path().join("hello");
    fs::create_dir(&source).unwrap();
    let bytes = package(
        &source,
        "Hello.ljos",
        &[("Hello.ljos", "import Ljos.Ui\nItem {}\n")],
    );
    let file = made.path().join("hello.ljplug");
    fs::write(&file, bytes).unwrap();
    let folder = made.path().join("packages");

    let answered = install(&file, &folder);

    assert!(
        answered.starts_with("refused: the package carries source (Hello.ljos)"),
        "{answered}"
    );
    assert!(!folder.join("plugin").exists(), "nothing is installed");
}

#[test]
fn a_host_without_a_compiler_installs_a_package_without_source() {
    let made = tempfile::tempdir().unwrap();
    let source = made.path().join("hello");
    fs::create_dir(&source).unwrap();
    let bytes = package(
        &source,
        "main.js",
        &[("main.js", "export const hello = 1\n")],
    );
    let file = made.path().join("hello.ljplug");
    fs::write(&file, bytes).unwrap();
    let folder = made.path().join("packages");

    assert_eq!(install(&file, &folder), "installed");
    assert!(
        folder
            .join("plugin/org.example.hello/1.0.0/main.js")
            .is_file()
    );
}
