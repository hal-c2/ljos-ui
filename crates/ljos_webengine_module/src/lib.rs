//! `QtWebEngine` as a module library: `ljos_webengine`'s own `register`,
//! behind the header the runtime's loader reads before it calls it
//! (docs/research/15-runtime-modules.md §3.2). It needs libcef, so a
//! program maps Chromium when its first page's file is imported, and one
//! that shows no page never does.

ljos_dylib::export_module!(["QtWebEngine"], ljos_webengine::register);
