//! Compiles the application's QML ahead of time into the pack the
//! program embeds: the directory `LJOS_APP_DIR` names, or `qml/` beside
//! this file when it names none (so that the workspace builds and checks
//! this crate like any other). The pack carries no sources: the program
//! links no parser and never reads them.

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
    // A program on the shared runtime finds it in `lib/` beside its own
    // `bin/` (mise run bundle --dylib), wherever the set is unpacked, and
    // never in the system's directories. DT_RPATH rather than the newer
    // DT_RUNPATH, which only the program's own NEEDED entries are looked up
    // by: an RPATH also serves what those libraries load in turn, so the
    // standard library that libljos_dylib needs is found in the same
    // `lib/`. The linker may default to RUNPATH, hence --disable-new-dtags.
    // `$ORIGIN` reaches the linker as written: no shell is between.
    if std::env::var_os("CARGO_FEATURE_DYLIB").is_some()
        && std::env::var("CARGO_CFG_TARGET_OS").is_ok_and(|os| os == "linux")
    {
        println!("cargo:rustc-link-arg-bins=-Wl,-rpath,$ORIGIN/../lib");
        println!("cargo:rustc-link-arg-bins=-Wl,--disable-new-dtags");
    }
    if let Err(e) = ljos::build::Options::new().without_sources().compile_dirs(
        &[&dir],
        register,
        &out.join("qml.pack"),
    ) {
        panic!("{}: {e}", dir.display());
    }
}

// `register` is the program's: under `dylib` it leaves out what the set
// loads. The QML is compiled against every module either way.
#[path = "src/modules.rs"]
#[allow(dead_code)]
mod modules;

fn register(engine: &ljos::Engine) {
    modules::linked(engine);
    modules::loadable(engine);
}
