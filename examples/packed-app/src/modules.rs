//! The modules the program registers, by the features it was built with:
//! the same list for the build script, which compiles the QML against
//! their types, and for the program, which runs it with them.

/// Registers every module the program was built with.
pub fn register(engine: &ljos::Engine) {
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
    #[cfg(feature = "lottie")]
    ljos_lottie::register(engine);
    #[cfg(feature = "timeline")]
    ljos_timeline::register(engine);
    #[cfg(feature = "positioning")]
    ljos_positioning::register(engine);
    let _ = engine;
}
