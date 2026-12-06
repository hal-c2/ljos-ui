//! The modules the program registers, by the features it was built with:
//! the same lists for the build script, which compiles the QML against
//! their types, and for the program, which runs it with them.

/// Registers every module the program carries. A program on the shared
/// runtime (`dylib`) carries only the [`linked`] ones: the runtime loads
/// each [`loadable`] one from the set's `lib/ljos/` the first time a file
/// imports it.
pub fn register(engine: &ljos::Engine) {
    linked(engine);
    #[cfg(not(feature = "dylib"))]
    loadable(engine);
}

/// The modules linked into the program however it is built.
pub fn linked(engine: &ljos::Engine) {
    #[cfg(feature = "quick3d")]
    ljos_quick3d::register(engine);
    #[cfg(feature = "folderlistmodel")]
    ljos_folderlistmodel::register(engine);
    #[cfg(feature = "localstorage")]
    ljos_localstorage::register(engine);
    #[cfg(feature = "xml")]
    ljos_xml::register(engine);
    #[cfg(feature = "jsonmodel")]
    ljos_jsonmodel::register(engine);
    #[cfg(feature = "timeline")]
    ljos_timeline::register(engine);
    #[cfg(feature = "positioning")]
    ljos_positioning::register(engine);
    let _ = engine;
}

/// The modules that are a library of their own in a set (`bundle --dylib`
/// builds each as `lib/ljos/lib<name>.so`): linked into a static program,
/// and left out of one on the shared runtime, which never maps one the
/// program does not import. The build script registers them either way:
/// the QML is compiled against their types.
#[cfg_attr(feature = "dylib", allow(dead_code))]
pub fn loadable(engine: &ljos::Engine) {
    #[cfg(feature = "lottie")]
    ljos_lottie::register(engine);
    let _ = engine;
}
