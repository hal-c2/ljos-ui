//! `Qt.labs.lottieqt` and `Ljos.Lottie` as a module library: `ljos_lottie`'s own `register`,
//! behind the header the runtime's loader reads before it calls it
//! (docs/research/15-runtime-modules.md §3.2). The bundle copies this
//! library into a set as `lib/ljos/libljos_lottie.so` and names it in
//! `lib/ljos/modules.json`; a program of the set that never imports the
//! module never maps it.

ljos_dylib::export_module!(["Qt.labs.lottieqt", "Ljos.Lottie"], ljos_lottie::register);
