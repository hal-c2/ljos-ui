//! Pictures that are documents of pages (PDF). What reads one is not in this
//! crate: `ljos_pdf` hands its reader over when it is registered, which in a
//! set of programs is when a library of its own is loaded
//! (docs/research/15-runtime-modules.md). A page's size, its budget and its
//! place in the cache are worked out here, as they are for every picture.

use std::sync::OnceLock;

use ljos_engine::{Engine, LogLevel};

use super::ImageStore;

/// Opens documents. Called on any thread, from the bytes alone.
pub trait DocumentReader: Send + Sync {
    /// The document `bytes` are, read from `url`. None for one that cannot
    /// be read, whatever the reason.
    fn open(&self, url: &str, bytes: &[u8]) -> Option<Box<dyn Document>>;
}

/// A document a [`DocumentReader`] opened.
pub trait Document {
    /// How many pages it has.
    fn pages(&self) -> u32;
    /// The size of `page`, which it has, in points.
    fn size(&self, page: u32) -> (f64, f64);
    /// `page` drawn over nothing, `width` by `height` pixels in
    /// premultiplied RGBA. None for more pixels a side than it can draw.
    fn draw(&self, page: u32, width: u32, height: u32) -> Option<Vec<u8>>;
}

// One for the process: pictures are decoded on threads that have no engine,
// and a loaded library is never let go.
static READER: OnceLock<&'static dyn DocumentReader> = OnceLock::new();

/// Sets what pictures that are documents are read with. The first reader
/// set stays.
pub fn set_document_reader(reader: &'static dyn DocumentReader) {
    let _ = READER.set(reader);
}

pub(super) fn reader() -> Option<&'static dyn DocumentReader> {
    READER.get().copied()
}

/// Whether `bytes` are a PDF document, by its header, which readers look
/// for in the first kilobyte.
pub(super) fn is_document(bytes: &[u8]) -> bool {
    bytes[..bytes.len().min(1024)]
        .windows(5)
        .any(|w| w == b"%PDF-")
}

/// Loads the library that reads documents, for a picture no reader was
/// there for. Whether there is one now: false in a program linked without
/// one, and where the library cannot be loaded, which is said once.
pub(super) fn load_reader(engine: &Engine) -> bool {
    if reader().is_some() {
        return true;
    }
    if let Err(err) = engine.load_capability("pdf") {
        let said = err.to_string();
        if ImageStore::of(engine).first_missing(said.clone()) {
            engine.log(LogLevel::Warning, super::CATEGORY, said);
        }
    }
    reader().is_some()
}
