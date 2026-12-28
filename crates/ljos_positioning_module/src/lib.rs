//! `QtPositioning` as a module library: `ljos_positioning`'s own `register`, behind
//! the header the runtime's loader reads before it calls it
//! (docs/research/15-runtime-modules.md §3.2).

ljos_dylib::export_module!(
    ["QtPositioning", "Ljos.Positioning"],
    ljos_positioning::register
);
