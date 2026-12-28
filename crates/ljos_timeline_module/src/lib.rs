//! `QtQuick.Timeline` as a module library: `ljos_timeline`'s own `register`, behind
//! the header the runtime's loader reads before it calls it
//! (docs/research/15-runtime-modules.md §3.2).

ljos_dylib::export_module!(
    ["QtQuick.Timeline", "Ljos.Timeline"],
    ljos_timeline::register
);
