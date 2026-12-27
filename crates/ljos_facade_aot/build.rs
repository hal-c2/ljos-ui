//! Compiles `qml/` against the native types `ljostypes.json` describes
//! into `$OUT_DIR/qml.pack`, and its bindings and handlers to Rust in
//! `$OUT_DIR/qml.rs`. `tests/it/types.rs` writes the type file.
//!
//! `shaken/` is a program of its own, for `tests/it/shaken.rs`: it links
//! no JavaScript engine, and what only that would run is in the
//! `modules.rs` its shaken build writes.

fn main() {
    let out = std::path::PathBuf::from(std::env::var_os("OUT_DIR").expect("cargo sets it"));
    if let Err(e) = ljos::build::compile_dirs_with_types_to_rust(
        &["qml".as_ref()],
        "ljostypes.json".as_ref(),
        &out.join("qml.pack"),
    ) {
        panic!("{e}");
    }
    let shaken = out.join("shaken");
    std::fs::create_dir_all(&shaken).expect("a directory in OUT_DIR");
    if let Err(e) = ljos::build::Options::new()
        .without_sources()
        .with_shake(ljos::build::Shake::Types)
        .linking([])
        .without_js()
        .compile_dirs(&["shaken".as_ref()], |_| {}, &shaken.join("qml.pack"))
    {
        panic!("{e}");
    }
}
