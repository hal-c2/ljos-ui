//! Ljós's runtime as one shared library.
//!
//! Every program built statically carries its own copy of the engine, the
//! scene, the renderer and the shell, so two Ljós programs on one machine
//! hold two copies of the same code on disk and in memory. A program that
//! depends on this crate (`use ljos_dylib as _;`) links `ljos` and
//! everything under it from `libljos_dylib<hash>.so` instead, and every
//! program of a set maps that one file, sharing its pages
//! (docs/research/15-runtime-modules.md, step D1).
//!
//! The crate is the `ljos` facade, re-exported, with the facade's features
//! passed through by name. The program still writes against `ljos`; rustc
//! finds `ljos` inside this library and links it from there. What it adds
//! is the set's id, which the module libraries of the set carry and the
//! loader checks before it runs any of their code (step D2).

pub use ljos::*;

// build.rs reads the linker with it; built here only for its tests.
#[cfg(test)]
mod linker;

/// The set id of this runtime: BLAKE3 over the compiler, the target, the
/// profile, the features and the sources it was built from (build.rs). A
/// module built in the same build copies it at compile time
/// ([`export_module!`]); the loader refuses a module whose copy differs
/// before any of its code runs.
pub const SET_ID: modules::SetId = include!(concat!(env!("OUT_DIR"), "/set_id.rs"));

/// The runtime's header, which the loader reads its own set id from.
/// Only this library exports it: a program linked statically has none, and
/// loads no module libraries (it was built with every module it uses).
#[unsafe(no_mangle)]
pub static LJOS_RUNTIME: modules::RuntimeHeader = modules::RuntimeHeader::new(SET_ID);

/// Exports a module library's header, `LJOS_MODULE`: the URIs of the
/// modules it registers and the function that registers them, under this
/// runtime's [`SET_ID`].
///
/// A module library is a crate of `crate-type = ["dylib"]` that depends on
/// this crate and on the module's own, and says only this:
///
/// ```ignore
/// ljos_dylib::export_module!(["Qt.labs.lottieqt", "Ljos.Lottie"], ljos_lottie::register);
/// ```
///
/// Built in the same cargo invocation as the program, it links the
/// runtime from this library rather than its own copy, and only the
/// module's own code is in its file.
///
/// A library that provides a capability rather than modules (the
/// compiler a user's directory needs) registers no URI; the manifest
/// names what it provides, and the runtime loads it by that name
/// (`Engine::load_capability`):
///
/// ```ignore
/// ljos_dylib::export_module!(provides, my_compiler::register);
/// ```
#[macro_export]
macro_rules! export_module {
    (provides, $register:path $(,)?) => {
        #[unsafe(no_mangle)]
        pub static LJOS_MODULE: $crate::modules::ModuleHeader = {
            const URIS: &[$crate::modules::ModuleStr] = &[];
            static LIST: $crate::modules::UriList = $crate::modules::UriList::new(URIS);
            $crate::modules::ModuleHeader::new($crate::SET_ID, &LIST, $register)
        };
    };
    ([$($uri:literal),+ $(,)?], $register:path $(,)?) => {
        #[unsafe(no_mangle)]
        pub static LJOS_MODULE: $crate::modules::ModuleHeader = {
            const URIS: &[$crate::modules::ModuleStr] =
                &[$($crate::modules::ModuleStr::new($uri)),+];
            static LIST: $crate::modules::UriList = $crate::modules::UriList::new(URIS);
            $crate::modules::ModuleHeader::new($crate::SET_ID, &LIST, $register)
        };
    };
}
