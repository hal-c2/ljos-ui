//! `QtQml.XmlListModel` as a module library: `ljos_xml`'s own `register`, behind
//! the header the runtime's loader reads before it calls it
//! (docs/research/15-runtime-modules.md §3.2). It adds its types to
//! `Ljos.Models`, which the runtime has itself, so a file that uses one
//! from there loads the library when its first object is made (§4.2).

ljos_dylib::export_module!(["QtQml.XmlListModel", "Ljos.Models"], ljos_xml::register);
