//! What an application takes: which kinds, in files of which extensions,
//! for which Ljós, and how big.

/// What an application lets in. Built by the application, never read
/// from a package.
#[derive(Clone, Debug)]
pub struct Policy {
    kinds: Vec<(String, String)>,
    /// The version of Ljós a package's range is checked against.
    pub api: semver::Version,
    /// The most bytes a package's file may have.
    pub max_package_bytes: u64,
    /// The most bytes its entries may unpack to, together.
    pub max_unpacked_bytes: u64,
    /// The most entries it may hold, folders counted.
    pub max_entries: usize,
}

impl Default for Policy {
    fn default() -> Self {
        Policy {
            kinds: Vec::new(),
            api: api_version(),
            max_package_bytes: 64 * 1024 * 1024,
            max_unpacked_bytes: 256 * 1024 * 1024,
            max_entries: 4096,
        }
    }
}

/// The version of Ljós this crate is.
#[must_use]
pub fn api_version() -> semver::Version {
    semver::Version::parse(env!("CARGO_PKG_VERSION")).expect("the crate's version is semver")
}

impl Policy {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Takes packages of `kind` in files ending in `extension` (with or
    /// without its dot). An application that names no kinds takes every
    /// kind in a file of any extension.
    #[must_use]
    pub fn kind(mut self, kind: &str, extension: &str) -> Self {
        let extension = extension.trim_start_matches('.').to_ascii_lowercase();
        self.kinds.push((kind.to_owned(), extension));
        self
    }

    /// Caps both what a package's file and what its entries may weigh.
    #[must_use]
    pub fn max_bytes(mut self, bytes: u64) -> Self {
        self.max_package_bytes = bytes;
        self.max_unpacked_bytes = bytes;
        self
    }

    #[must_use]
    pub fn max_entries(mut self, entries: usize) -> Self {
        self.max_entries = entries;
        self
    }

    /// The kinds taken, each with its extension.
    #[must_use]
    pub fn kinds(&self) -> &[(String, String)] {
        &self.kinds
    }

    /// The kind a file of `extension` holds, when the application maps
    /// extensions; `Err` lists what it takes.
    pub(crate) fn kind_of(&self, extension: Option<&str>) -> Result<Option<&str>, String> {
        if self.kinds.is_empty() {
            return Ok(None);
        }
        let extension = extension.map(str::to_ascii_lowercase);
        self.kinds
            .iter()
            .find(|(_, ext)| Some(ext) == extension.as_ref())
            .map(|(kind, _)| Some(kind.as_str()))
            .ok_or_else(|| {
                self.kinds
                    .iter()
                    .map(|(kind, ext)| format!(".{ext} for a {kind}"))
                    .collect::<Vec<_>>()
                    .join(", ")
            })
    }

    pub(crate) fn takes_kind(&self, kind: &str) -> bool {
        self.kinds.is_empty() || self.kinds.iter().any(|(k, _)| k == kind)
    }
}
