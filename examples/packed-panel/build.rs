//! Compiles the application's files for a panel (`ljos::build::Device`): the
//! directory `LJOS_APP_DIR` names, or `qml/` beside this file when it names
//! none, from its root `LJOS_APP_ROOT` (`Main`), into Rust and a bake of the
//! glyphs they draw.
//!
//! `LJOS_APP_FILES` stands for the content of the directory's files, as
//! `ljos bundle` reads them: the build then runs again when it changes.

use std::path::PathBuf;

use ljos::build::Device;

fn main() {
    for name in ["LJOS_APP_DIR", "LJOS_APP_ROOT", "LJOS_APP_FILES"] {
        println!("cargo:rerun-if-env-changed={name}");
    }
    let named = |name| std::env::var_os(name).filter(|value| !value.is_empty());
    let package = PathBuf::from(named("CARGO_MANIFEST_DIR").expect("cargo sets it"));
    let out = PathBuf::from(named("OUT_DIR").expect("cargo sets it"));
    let app = named("LJOS_APP_DIR").map_or_else(|| package.join("qml"), PathBuf::from);
    let root = named("LJOS_APP_ROOT").map_or_else(
        || "Main".to_owned(),
        |root| root.into_string().expect("a file's name is text"),
    );
    println!("cargo:rustc-env=LJOS_APP_ROOT={root}");
    Device::of_package(package)
        .with_root(root)
        .compile_dirs(&[&app], &out)
        .unwrap_or_else(|e| panic!("{e}"));
}
