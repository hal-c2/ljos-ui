//! `manifest.json`: what a package says it is and what it asks for.

use std::collections::BTreeMap;
use std::fmt;

use serde::{Deserialize, Serialize};

use crate::error::ManifestError;
use crate::names;

/// The longest manifest read. A manifest is a few hundred bytes; this
/// keeps a hostile one from being inflated whole into memory.
pub const MAX_MANIFEST_BYTES: u64 = 64 * 1024;

/// A package's manifest, checked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Manifest {
    /// What the application calls packages of this kind: `shell`,
    /// `plugin`. The application decides which kinds it takes.
    pub kind: String,
    /// The package's name, unique within its kind: lower case, as a
    /// folder of every system can be named.
    pub id: String,
    pub version: semver::Version,
    /// The versions of Ljós the package works with.
    pub ljos: semver::VersionReq,
    /// The file the application starts the package from, relative to its
    /// root.
    pub entry: String,
    pub permissions: Permissions,
    /// Where the application may ask for a newer version, when it asks.
    pub update_url: Option<String>,
    /// A signature the application may check against keys it trusts.
    pub signature: Option<String>,
}

/// What a package may reach. Nothing unless named.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Permissions {
    /// The user's folders it may read or write, by name.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub files: BTreeMap<Folder, Access>,
    /// The hosts it may reach on the network: `api.example.org`, or
    /// `*.example.org` for every name under one.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub network: Vec<String>,
    /// The MCP tools it offers agents.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub mcp: Vec<String>,
}

/// One of the user's folders, by the name every platform has for it. A
/// package names these and never a path, so that a manifest means the
/// same on every system and cannot ask for the system's own files.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Folder {
    Documents,
    Pictures,
    Music,
    Movies,
    Downloads,
    Desktop,
    Home,
}

impl Folder {
    pub const ALL: [Folder; 7] = [
        Folder::Documents,
        Folder::Pictures,
        Folder::Music,
        Folder::Movies,
        Folder::Downloads,
        Folder::Desktop,
        Folder::Home,
    ];

    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Folder::Documents => "documents",
            Folder::Pictures => "pictures",
            Folder::Music => "music",
            Folder::Movies => "movies",
            Folder::Downloads => "downloads",
            Folder::Desktop => "desktop",
            Folder::Home => "home",
        }
    }

    fn parse(name: &str) -> Option<Folder> {
        Folder::ALL.into_iter().find(|f| f.name() == name)
    }
}

impl fmt::Display for Folder {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

/// What a package may do with the files of a folder. Writing does not
/// let it read, as a script's own file grants have it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Access {
    Read,
    Write,
    ReadWrite,
}

impl Access {
    #[must_use]
    pub fn reads(self) -> bool {
        matches!(self, Access::Read | Access::ReadWrite)
    }

    #[must_use]
    pub fn writes(self) -> bool {
        matches!(self, Access::Write | Access::ReadWrite)
    }

    /// Whether `self` lets everything `other` does.
    #[must_use]
    pub fn covers(self, other: Access) -> bool {
        (self.reads() || !other.reads()) && (self.writes() || !other.writes())
    }

    fn join(self, other: Access) -> Access {
        if self.covers(other) {
            self
        } else if other.covers(self) {
            other
        } else {
            Access::ReadWrite
        }
    }

    fn parse(name: &str) -> Option<Access> {
        match name {
            "read" => Some(Access::Read),
            "write" => Some(Access::Write),
            "read-write" => Some(Access::ReadWrite),
            _ => None,
        }
    }
}

impl Permissions {
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.files.is_empty() && self.network.is_empty() && self.mcp.is_empty()
    }

    /// What `self` asks for that `granted` does not let: what a user is
    /// asked again for when a package updates.
    #[must_use]
    pub fn beyond(&self, granted: &Permissions) -> Permissions {
        Permissions {
            files: self
                .files
                .iter()
                .filter(|(folder, access)| {
                    !granted
                        .files
                        .get(folder)
                        .is_some_and(|have| have.covers(**access))
                })
                .map(|(folder, access)| (*folder, *access))
                .collect(),
            network: self
                .network
                .iter()
                .filter(|host| !granted.network.contains(host))
                .cloned()
                .collect(),
            mcp: self
                .mcp
                .iter()
                .filter(|tool| !granted.mcp.contains(tool))
                .cloned()
                .collect(),
        }
    }

    /// Everything either lets.
    #[must_use]
    pub fn union(&self, other: &Permissions) -> Permissions {
        let mut files = self.files.clone();
        for (folder, access) in &other.files {
            files
                .entry(*folder)
                .and_modify(|have| *have = have.join(*access))
                .or_insert(*access);
        }
        let mut network = self.network.clone();
        network.extend(
            other
                .network
                .iter()
                .filter(|h| !self.network.contains(h))
                .cloned(),
        );
        let mut mcp = self.mcp.clone();
        mcp.extend(other.mcp.iter().filter(|t| !self.mcp.contains(t)).cloned());
        Permissions {
            files,
            network,
            mcp,
        }
    }

    /// What both let: what a package runs with, the manifest of its
    /// current version held to what its user granted.
    #[must_use]
    pub fn intersection(&self, other: &Permissions) -> Permissions {
        let files = self
            .files
            .iter()
            .filter_map(|(folder, access)| {
                let have = other.files.get(folder)?;
                let reads = access.reads() && have.reads();
                let writes = access.writes() && have.writes();
                let access = match (reads, writes) {
                    (true, true) => Access::ReadWrite,
                    (true, false) => Access::Read,
                    (false, true) => Access::Write,
                    (false, false) => return None,
                };
                Some((*folder, access))
            })
            .collect();
        Permissions {
            files,
            network: self
                .network
                .iter()
                .filter(|h| other.network.contains(h))
                .cloned()
                .collect(),
            mcp: self
                .mcp
                .iter()
                .filter(|t| other.mcp.contains(t))
                .cloned()
                .collect(),
        }
    }

    /// One line a person can read for each thing asked for, in the order
    /// files, network, tools.
    #[must_use]
    pub fn describe(&self) -> Vec<String> {
        let mut lines = Vec::new();
        for (folder, access) in &self.files {
            lines.push(match access {
                Access::Read => format!("reads the files in {folder}"),
                Access::Write => format!("writes the files in {folder}"),
                Access::ReadWrite => format!("reads and writes the files in {folder}"),
            });
        }
        for host in &self.network {
            lines.push(format!("reaches {host} on the network"));
        }
        for tool in &self.mcp {
            lines.push(format!("offers agents the tool {tool}"));
        }
        lines
    }

    fn check(raw: RawPermissions) -> Result<Permissions, ManifestError> {
        let mut files = BTreeMap::new();
        for (folder, access) in raw.files {
            let named = Folder::parse(&folder).ok_or_else(|| ManifestError::Folder {
                folder: folder.clone(),
            })?;
            let access = Access::parse(&access).ok_or_else(|| ManifestError::Access {
                folder: folder.clone(),
                access: access.clone(),
            })?;
            files.insert(named, access);
        }
        let mut network = Vec::new();
        for host in raw.network {
            if !names::is_host(&host) {
                return Err(ManifestError::Host { host });
            }
            if !network.contains(&host) {
                network.push(host);
            }
        }
        let mut mcp = Vec::new();
        for tool in raw.mcp {
            if !names::is_tool(&tool) {
                return Err(ManifestError::Tool { tool });
            }
            if !mcp.contains(&tool) {
                mcp.push(tool);
            }
        }
        Ok(Permissions {
            files,
            network,
            mcp,
        })
    }
}

/// The manifest as JSON has it, before anything is checked. Unknown
/// fields are let through: what a newer Ljós adds an older one does not
/// grant, and the range of Ljós says which it needs.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawManifest {
    kind: String,
    id: String,
    version: String,
    ljos: String,
    entry: String,
    #[serde(default)]
    permissions: RawPermissions,
    #[serde(default)]
    update_url: Option<String>,
    #[serde(default)]
    signature: Option<String>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct RawPermissions {
    files: BTreeMap<String, String>,
    network: Vec<String>,
    mcp: Vec<String>,
}

impl Manifest {
    /// Reads and checks a manifest's text.
    ///
    /// # Errors
    /// The text is not a manifest, or a field of it is wrong.
    pub fn parse(text: &[u8]) -> Result<Manifest, ManifestError> {
        let raw: RawManifest =
            serde_json::from_slice(text).map_err(|e| ManifestError::Json(e.to_string()))?;
        if !names::is_kind(&raw.kind) {
            return Err(ManifestError::Kind { kind: raw.kind });
        }
        if !names::is_id(&raw.id) {
            return Err(ManifestError::Id { id: raw.id });
        }
        let version = semver::Version::parse(&raw.version).map_err(|_| ManifestError::Version {
            version: raw.version.clone(),
        })?;
        let ljos = semver::VersionReq::parse(&raw.ljos).map_err(|_| ManifestError::Range {
            range: raw.ljos.clone(),
        })?;
        if let Err(why) = names::check_entry_name(&raw.entry) {
            return Err(ManifestError::Entry {
                entry: raw.entry,
                why,
            });
        }
        if let Some(url) = &raw.update_url
            && !url.starts_with("https://")
        {
            return Err(ManifestError::UpdateUrl { url: url.clone() });
        }
        Ok(Manifest {
            kind: raw.kind,
            id: raw.id,
            version,
            ljos,
            entry: raw.entry,
            permissions: Permissions::check(raw.permissions)?,
            update_url: raw.update_url,
            signature: raw.signature,
        })
    }
}
