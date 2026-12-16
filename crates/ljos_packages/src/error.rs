//! Why a package is refused, said so that whoever installs it can fix it.

use std::path::PathBuf;

use crate::manifest::{Folder, Permissions};

/// A manifest field that is wrong.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ManifestError {
    #[error("manifest.json is not a manifest: {0}")]
    Json(String),
    #[error("the kind {kind:?} is not a lower-case name of letters, digits and dashes")]
    Kind { kind: String },
    #[error(
        "the id {id:?} is not a lower-case name of letters, digits, dots, dashes and underscores"
    )]
    Id { id: String },
    #[error("the version {version:?} is not semver (major.minor.patch)")]
    Version { version: String },
    #[error("the range of Ljós {range:?} is not a semver range (\">=1.2.0\", \"^1\")")]
    Range { range: String },
    #[error("the entry {entry:?} {why}")]
    Entry { entry: String, why: &'static str },
    #[error("the update URL {url:?} is not https")]
    UpdateUrl { url: String },
    // Debug-quoted: a folder that is refused may hold anything, line
    // breaks and terminal escapes too.
    #[error("the folder {folder:?} is not one of {}", folder_names())]
    Folder { folder: String },
    #[error("the access {access:?} to {folder} is not read, write or read-write")]
    Access { folder: String, access: String },
    #[error("the host {host:?} is not a host name, or *. and one")]
    Host { host: String },
    #[error("the tool {tool:?} is not a lower-case name of letters, digits and underscores")]
    Tool { tool: String },
}

fn folder_names() -> String {
    Folder::ALL.map(Folder::name).join(", ")
}

/// Why a package is not read, installed, rolled back or removed.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{path}: {source}")]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("the package is not a zip file: {0}")]
    Zip(String),
    #[error("the package has no manifest.json at its root")]
    NoManifest,
    #[error("the package's manifest.json is bigger than {limit} bytes")]
    ManifestTooBig { limit: u64 },
    #[error(transparent)]
    Manifest(#[from] ManifestError),
    #[error("the entry {entry} is not in the package")]
    NoEntry { entry: String },
    #[error("the entry {name:?} {why}")]
    BadName { name: String, why: &'static str },
    #[error("the entry {name:?} is a link, which a package may not hold")]
    Link { name: String },
    #[error("the entry {name:?} is neither a file nor a folder")]
    Special { name: String },
    #[error("the entry {name:?} is encrypted")]
    Encrypted { name: String },
    #[error("the entry {name:?} is compressed in a way packages are not (only stored or deflated)")]
    Method { name: String },
    #[error("the entries {first:?} and {second:?} differ only in case")]
    CaseClash { first: String, second: String },
    #[error("the entry {name:?} is both a file and a folder")]
    FileFolder { name: String },
    #[error("the entry {name:?} is a native library, which a package may not carry")]
    Native { name: String },
    #[error("the package is bigger than the {limit} bytes this application allows")]
    TooBig { limit: u64 },
    #[error("the package holds more than the {limit} entries this application allows")]
    TooMany { limit: usize },
    #[error("the package needs Ljós {range}, and this is Ljós {have}")]
    Api {
        range: semver::VersionReq,
        have: semver::Version,
    },
    #[error("a .{extension} file holds a {expected}, but this package is a {kind}")]
    KindMismatch {
        extension: String,
        expected: String,
        kind: String,
    },
    #[error("this application takes no .{extension} file (it takes {takes})")]
    Extension { extension: String, takes: String },
    #[error("this application takes no {kind} packages")]
    Kind { kind: String },
    #[error("the package carries source ({files}), which this application does not compile")]
    Source { files: String },
    #[error("the package's source does not compile:\n{0}")]
    Compile(String),
    #[error("{id} {version} is already installed")]
    AlreadyInstalled {
        id: String,
        version: semver::Version,
    },
    #[error("{id} {version} is older than the installed {installed}")]
    Older {
        id: String,
        version: semver::Version,
        installed: semver::Version,
    },
    #[error("{id} asks for permissions it has not been granted:\n{}", describe(.missing))]
    NeedsConsent { id: String, missing: Permissions },
    #[error("no {kind} {id} is installed")]
    NotInstalled { kind: String, id: String },
    #[error("{id} has no version before {version}")]
    NoPrevious {
        id: String,
        version: semver::Version,
    },
    #[error("the record {path} is damaged: {why}")]
    Damaged { path: PathBuf, why: String },
}

fn describe(p: &Permissions) -> String {
    p.describe()
        .iter()
        .map(|l| format!("  {l}"))
        .collect::<Vec<_>>()
        .join("\n")
}

impl Error {
    pub(crate) fn io(path: impl Into<PathBuf>) -> impl FnOnce(std::io::Error) -> Error {
        let path = path.into();
        move |source| Error::Io { path, source }
    }
}
