//! `QtMultimedia` as a module library: `ljos_media`'s own `register`,
//! behind the header the runtime's loader reads before it calls it
//! (docs/research/15-runtime-modules.md §3.2). The codecs come with it, and
//! the system's sound library, which a program that plays nothing then does
//! not need to be there.

ljos_dylib::export_module!(["QtMultimedia", "Ljos.Media"], ljos_media::register);
