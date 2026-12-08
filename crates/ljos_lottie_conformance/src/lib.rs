//! The Lottie conformance gate.
//!
//! It draws each file of a corpus with `ljos_lottie`, at the frames reference
//! pictures exist for, and scores each frame with the gallery's perceptual
//! metric. Files are grouped by the format features they use, so the report
//! says which parts of the format Ljós draws right. A plain-text baseline
//! lists the files known to be wrong; the gate fails on a failure it does not
//! list and on a listed file that now passes, so the list only shrinks on
//! purpose and never hides a fix.
//!
//! The references are pictures, never code: After Effects' own renders where
//! the corpus ships them, ThorVG's (drawn by the separate `oracle` tool, which
//! no Ljós crate links) for the rest.

pub mod check;
pub mod cli;
pub mod corpus;
pub mod draw;
pub mod features;
pub mod lists;
pub mod report;

use std::path::PathBuf;

/// Why a run could not finish. A file drawn wrong is not an error: it is an
/// outcome.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{}: {source}", path.display())]
    Io {
        path: PathBuf,
        source: std::io::Error,
    },
    #[error("{}: {why}", path.display())]
    Picture { path: PathBuf, why: String },
    #[error(
        "tolerances.txt: {name} has {value:?}, not a share from 0 to 1 and an optional patch size"
    )]
    Tolerance { name: String, value: String },
    #[error("no feature is called {0:?}; the report's table names them")]
    Feature(String),
}
