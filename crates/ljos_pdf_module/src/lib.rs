//! `QtQuick.Pdf` as a module library: `ljos_pdf`'s own `register`, behind
//! the header the runtime's loader reads before it calls it
//! (docs/research/15-runtime-modules.md §3.2). An `Image` whose file is a
//! PDF document asks for it too, by what the set's manifest says it
//! provides.

ljos_dylib::export_module!(["QtQuick.Pdf", "Ljos.Pdf"], ljos_pdf::register);
