//! Packages an application installs while it runs: shells, plugins, or
//! any kind it names.
//!
//! A package is a zip file with `manifest.json` at its root (see
//! [`Manifest`]). [`Package::open`] reads one and checks every entry
//! against the application's [`Policy`] before anything is written: no
//! entry may name a place outside the package, be a link, or be a native
//! library, and the package may not be bigger or hold more entries than
//! the application allows. [`Store::install`] unpacks it into
//! `<root>/<kind>/<id>/<version>/` and switches to it with one rename of
//! `current`; [`Store::rollback`] goes one step back.
//!
//! The crate reads no source and links no compiler: an application that
//! compiles the source a package carries passes a [`SourceCompiler`].
//! Nothing here runs on its own; an application asks for an update when
//! its user does, or as it starts.

mod archive;
mod error;
mod manifest;
mod names;
mod policy;
mod store;

pub use archive::{MANIFEST, Package, is_source, pack};
pub use error::{Error, ManifestError};
pub use manifest::{Access, Folder, MAX_MANIFEST_BYTES, Manifest, Permissions};
pub use names::is_app_name;
pub use policy::{Policy, api_version};
pub use store::{CURRENT, GRANTED, Install, Installed, Removed, SourceCompiler, Store};

use std::path::PathBuf;

/// The user's data directory, where an application keeps what it
/// installs: `$XDG_DATA_HOME` or `~/.local/share` on Linux and the BSDs,
/// `~/Library/Application Support` on macOS, `%APPDATA%` on Windows.
/// Nothing on a system whose applications keep data in a sandbox the
/// application names itself (iOS, Android, the web).
#[must_use]
pub fn data_dir() -> Option<PathBuf> {
    let var = |name: &str| {
        std::env::var_os(name)
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
    };
    if cfg!(any(
        target_os = "ios",
        target_os = "android",
        target_family = "wasm"
    )) {
        None
    } else if cfg!(target_os = "macos") {
        var("HOME").map(|h| h.join("Library/Application Support"))
    } else if cfg!(windows) {
        var("APPDATA")
    } else {
        var("XDG_DATA_HOME")
            .filter(|p| p.is_absolute())
            .or_else(|| var("HOME").map(|h| h.join(".local/share")))
    }
}
