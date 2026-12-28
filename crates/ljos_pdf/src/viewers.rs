//! The viewers of `QtQuick.Pdf` (`PdfMultiPageView` and the rest), which are
//! QML (`qml/`) compiled when the crate is built.

use ljos_controls::style_kit::{self, STYLES_URL_PREFIX, StyleLibrary};
use ljos_engine::{Engine, Version};

static PACK: [u8; PACK_LEN] = *include_bytes!(concat!(env!("OUT_DIR"), "/viewers.bin"));
const PACK_LEN: usize = include_bytes!(concat!(env!("OUT_DIR"), "/viewers.bin")).len();

/// Registers the viewers, in `Ljos.Pdf` under the names they have in
/// `QtQuick.Pdf`.
pub(crate) fn register(engine: &Engine) {
    // The files say they are the toolkit's own, as a style's do, so what
    // looks at a program (the audit, the inspector) takes them for no file
    // of its author's.
    let (libraries, undecoded) = StyleLibrary::from_pack(&PACK, STYLES_URL_PREFIX);
    for (directory, library) in libraries {
        let names = library.type_names();
        engine.add_component_library(library);
        for name in names {
            for (uri, version) in [
                ("QtQuick.Pdf", Version::new(5, 0)),
                ("Ljos.Pdf", Version::new(1, 0)),
            ] {
                let key = format!("{directory}/{name}");
                if let Err(err) = engine.register_file_type(uri, version, &key) {
                    style_kit::warn(engine, format!("{uri}.{name}: {err}"));
                }
            }
        }
    }
    for bad in undecoded {
        style_kit::warn(engine, format!("ljos_pdf: {bad}"));
    }
}
