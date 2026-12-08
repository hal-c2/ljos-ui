//! The QML compiler as a library of a set: what reads a user's directory
//! in a program built with `user-qml-module`, behind the header the
//! runtime's loader reads before it calls it
//! (docs/research/15-runtime-modules.md, step D4). The bundle copies this
//! library into a set as `lib/ljos/libljos_compiler.so` and names it in
//! `lib/ljos/modules.json` as providing `compiler`; a program loads it
//! (`Engine::load_capability`) when its user's first file comes, or a
//! script first compiles QML of a text, and never before.

use ljos_dylib::Engine;

/// Installs the compiler as the engine's `UserLayer`, which the program
/// then hands the user's directory to. The types the compiler checks the
/// user's files against are read from the engine when it first compiles
/// one: every module the program registered by then.
fn register(engine: &Engine) {
    // QML compiled in this process chooses the platform's own style when
    // the program has it, as a program linked with the compiler does.
    ljos_dev::add_linked_styles(ljos_styles::style_names());
    ljos_dev::install_layer(engine, ljos_oracle::EngineOracle::from_engine);
}

ljos_dylib::export_module!(provides, register);
