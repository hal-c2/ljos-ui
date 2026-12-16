//! Reading a package: every entry is checked, and inflated once into
//! memory, before anything is written.
//!
//! The package is read whole, so that what is checked is what is
//! installed: a file that changes between a check and a write cannot slip
//! anything past. The caps of the application's [`Policy`] bound what
//! that costs.

use std::collections::BTreeMap;
use std::io::{Cursor, Read, Write};
use std::path::Path;

use crate::error::Error;
use crate::manifest::{MAX_MANIFEST_BYTES, Manifest};
use crate::names::check_entry_name;
use crate::policy::Policy;

/// The name of the manifest at a package's root.
pub const MANIFEST: &str = "manifest.json";

/// A package read and checked, every file of it in memory.
#[derive(Clone, Debug)]
pub struct Package {
    manifest: Manifest,
    /// Each file's path, `/` between its parts, and its bytes.
    files: BTreeMap<String, Vec<u8>>,
    /// Folders the zip names, with no file in them perhaps.
    folders: Vec<String>,
}

impl Package {
    /// Reads the package at `path`, its extension checked against the
    /// kinds `policy` maps.
    ///
    /// # Errors
    /// The file cannot be read, or the package is refused.
    pub fn open(path: &Path, policy: &Policy) -> Result<Package, Error> {
        let file = std::fs::File::open(path).map_err(Error::io(path))?;
        let len = file.metadata().map_err(Error::io(path))?.len();
        if len > policy.max_package_bytes {
            return Err(Error::TooBig {
                limit: policy.max_package_bytes,
            });
        }
        let mut bytes = Vec::with_capacity(usize::try_from(len).unwrap_or(0));
        // One byte past the cap tells a file that grew since it was
        // measured from one that did not; saturating, as a cap may be the
        // largest number.
        file.take(policy.max_package_bytes.saturating_add(1))
            .read_to_end(&mut bytes)
            .map_err(Error::io(path))?;
        let extension = path.extension().and_then(|e| e.to_str());
        Package::from_bytes(bytes, extension, policy)
    }

    /// Reads a package from its bytes; `extension` is that of the file it
    /// came in, when it came in one.
    ///
    /// # Errors
    /// The package is refused.
    pub fn from_bytes(
        bytes: Vec<u8>,
        extension: Option<&str>,
        policy: &Policy,
    ) -> Result<Package, Error> {
        if bytes.len() as u64 > policy.max_package_bytes {
            return Err(Error::TooBig {
                limit: policy.max_package_bytes,
            });
        }
        let mapped = policy
            .kind_of(extension)
            .map_err(|takes| Error::Extension {
                extension: extension.unwrap_or("").to_owned(),
                takes,
            })?;
        let mut zip =
            zip::ZipArchive::new(Cursor::new(bytes)).map_err(|e| Error::Zip(e.to_string()))?;
        // The zip reader keeps one entry of a name given twice, so the
        // second would be neither counted nor checked.
        if zip.has_duplicate_names() {
            return Err(Error::Zip("it names an entry twice".into()));
        }
        if zip.len() > policy.max_entries {
            return Err(Error::TooMany {
                limit: policy.max_entries,
            });
        }
        let mut files = BTreeMap::new();
        let mut folders = Vec::new();
        let mut folded: BTreeMap<String, String> = BTreeMap::new();
        let mut unpacked: u64 = 0;
        for i in 0..zip.len() {
            let mut entry = zip.by_index(i).map_err(|e| Error::Zip(e.to_string()))?;
            let name = std::str::from_utf8(entry.name_raw())
                .map_err(|_| Error::BadName {
                    name: String::from_utf8_lossy(entry.name_raw()).into_owned(),
                    why: "is not UTF-8",
                })?
                .to_owned();
            check_entry_name(&name).map_err(|why| Error::BadName {
                name: name.clone(),
                why,
            })?;
            let is_folder = name.ends_with('/');
            match entry.unix_mode().map(|m| m & 0o170_000) {
                None | Some(0) => {}
                Some(0o040_000) if is_folder => {}
                Some(0o100_000) if !is_folder => {}
                Some(0o120_000) => return Err(Error::Link { name }),
                Some(_) => return Err(Error::Special { name }),
            }
            if entry.encrypted() {
                return Err(Error::Encrypted { name });
            }
            let path = name.trim_end_matches('/').to_owned();
            if let Some(first) = folded.insert(path.to_lowercase(), path.clone()) {
                if first == path {
                    return Err(Error::BadName {
                        name,
                        why: "is in the package twice",
                    });
                }
                return Err(Error::CaseClash {
                    first,
                    second: path,
                });
            }
            if is_folder {
                folders.push(path);
                continue;
            }
            if !matches!(
                entry.compression(),
                zip::CompressionMethod::Stored | zip::CompressionMethod::Deflated
            ) {
                return Err(Error::Method { name });
            }
            if is_native_name(&path) {
                return Err(Error::Native { name: path });
            }
            // What the zip says an entry weighs is not trusted: what it
            // inflates to is counted, and stopped one byte past the cap.
            // The manifest has a cap of its own, so it is stopped there.
            let room = policy.max_unpacked_bytes.saturating_sub(unpacked);
            let cap = if path == MANIFEST {
                room.min(MAX_MANIFEST_BYTES)
            } else {
                room
            };
            let mut data = Vec::with_capacity(usize::try_from(entry.size().min(cap)).unwrap_or(0));
            (&mut entry)
                .take(cap.saturating_add(1))
                .read_to_end(&mut data)
                .map_err(|e| Error::Zip(format!("{path}: {e}")))?;
            if path == MANIFEST && data.len() as u64 > MAX_MANIFEST_BYTES {
                return Err(Error::ManifestTooBig {
                    limit: MAX_MANIFEST_BYTES,
                });
            }
            if data.len() as u64 > room {
                return Err(Error::TooBig {
                    limit: policy.max_unpacked_bytes,
                });
            }
            unpacked += data.len() as u64;
            if is_native_bytes(&data) {
                return Err(Error::Native { name: path });
            }
            files.insert(path, data);
        }
        check_folders(&files, &folders)?;
        let text = files.get(MANIFEST).ok_or(Error::NoManifest)?;
        let manifest = Manifest::parse(text)?;
        if !manifest.ljos.matches(&policy.api) {
            return Err(Error::Api {
                range: manifest.ljos.clone(),
                have: policy.api.clone(),
            });
        }
        if let Some(expected) = mapped {
            if expected != manifest.kind {
                return Err(Error::KindMismatch {
                    extension: extension.unwrap_or("").to_owned(),
                    expected: expected.to_owned(),
                    kind: manifest.kind,
                });
            }
        } else if !policy.takes_kind(&manifest.kind) {
            return Err(Error::Kind {
                kind: manifest.kind,
            });
        }
        if !files.contains_key(&manifest.entry) {
            return Err(Error::NoEntry {
                entry: manifest.entry,
            });
        }
        Ok(Package {
            manifest,
            files,
            folders,
        })
    }

    #[must_use]
    pub fn manifest(&self) -> &Manifest {
        &self.manifest
    }

    /// Each file's path and bytes, in order of path.
    pub fn files(&self) -> impl Iterator<Item = (&str, &[u8])> {
        self.files.iter().map(|(p, b)| (p.as_str(), b.as_slice()))
    }

    /// The folders the zip names.
    pub fn folders(&self) -> impl Iterator<Item = &str> {
        self.folders.iter().map(String::as_str)
    }

    /// The files that run only once compiled (see [`is_source`]).
    #[must_use]
    pub fn source_files(&self) -> Vec<&str> {
        self.files
            .keys()
            .filter(|p| is_source(p))
            .map(String::as_str)
            .collect()
    }
}

/// A file may not also be a folder, nor sit under a file, and the folders
/// a path implies are held to case as named entries are: on a file system
/// that ignores case, `A` and `a/b.txt` are one name, as `a/x` and `A/y`
/// put two folders in one.
fn check_folders(files: &BTreeMap<String, Vec<u8>>, folders: &[String]) -> Result<(), Error> {
    // Each name folded to lower case: the name as given, and whether it is
    // a file. The names given are told apart already, so only the folders
    // they imply can clash here.
    let mut seen: BTreeMap<String, (&str, bool)> = BTreeMap::new();
    for path in files.keys() {
        seen.insert(path.to_lowercase(), (path, true));
    }
    for path in folders {
        seen.insert(path.to_lowercase(), (path, false));
    }
    for path in files.keys().chain(folders) {
        let mut at = path.as_str();
        while let Some((parent, _)) = at.rsplit_once('/') {
            match seen.get(&parent.to_lowercase()) {
                Some(&(first, true)) if first == parent => {
                    return Err(Error::FileFolder {
                        name: parent.to_owned(),
                    });
                }
                Some(&(first, _)) if first != parent => {
                    return Err(Error::CaseClash {
                        first: first.to_owned(),
                        second: parent.to_owned(),
                    });
                }
                Some(_) => {}
                None => {
                    seen.insert(parent.to_lowercase(), (parent, false));
                }
            }
            at = parent;
        }
    }
    Ok(())
}

/// Whether `path` is a file that runs only once compiled: a component
/// (`.qml`, `.ljos`) or a typed script (`.ts`, `.lts`), as the compiler and
/// `ljos_shell`'s reload take them. A `.d.ts` is types alone, and `.js` and
/// `.mjs` run as they are.
///
/// Case is ignored: a package may be unpacked on a file system that ignores
/// it, where `Main.QML` is loaded as `Main.qml` is.
#[must_use]
pub fn is_source(path: &str) -> bool {
    let lower = path.to_ascii_lowercase();
    lower.ends_with(".qml")
        || lower.ends_with(".ljos")
        || lower.ends_with(".lts")
        || (lower.ends_with(".ts") && !lower.ends_with(".d.ts"))
}

fn is_native_name(path: &str) -> bool {
    let file = path.rsplit('/').next().unwrap_or(path).to_ascii_lowercase();
    let ends = [".so", ".dylib", ".dll", ".exe", ".node"];
    if ends.iter().any(|e| file.ends_with(e)) {
        return true;
    }
    // libfoo.so.1, libfoo.so.1.2
    file.split_once(".so.").is_some_and(|(_, rest)| {
        rest.split('.')
            .all(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
    })
}

/// Whether `data` starts as a program or library of one of the systems
/// Ljós runs on does: ELF, Mach-O (each width and order, and fat of each
/// width), PE.
fn is_native_bytes(data: &[u8]) -> bool {
    const MAGIC: [[u8; 4]; 7] = [
        [0x7f, b'E', b'L', b'F'],
        [0xfe, 0xed, 0xfa, 0xce],
        [0xfe, 0xed, 0xfa, 0xcf],
        [0xce, 0xfa, 0xed, 0xfe],
        [0xcf, 0xfa, 0xed, 0xfe],
        [0xca, 0xfe, 0xba, 0xbe],
        [0xca, 0xfe, 0xba, 0xbf],
    ];
    if data.len() >= 4 && MAGIC.iter().any(|m| data[..4] == *m) {
        return true;
    }
    // A PE file starts with "MZ", and says at 0x3c where "PE\0\0" is.
    if data.len() >= 0x40 && data.starts_with(b"MZ") {
        let at = u32::from_le_bytes([data[0x3c], data[0x3d], data[0x3e], data[0x3f]]) as usize;
        // Checked: on a 32-bit system the offset may be the last address.
        return at
            .checked_add(4)
            .and_then(|end| data.get(at..end))
            .is_some_and(|sig| sig == b"PE\0\0");
    }
    false
}

/// Makes a package of the directory `dir`: every file under it, deflated,
/// in order of path. Links and anything that is not a file or a folder
/// are refused, as installing would refuse them.
///
/// # Errors
/// The directory cannot be read, holds a link, or a name no package may
/// have.
pub fn pack(dir: &Path) -> Result<Vec<u8>, Error> {
    let mut found = Vec::new();
    walk(dir, "", &mut found)?;
    found.sort();
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .unix_permissions(0o644);
    for name in found {
        check_entry_name(&name).map_err(|why| Error::BadName {
            name: name.clone(),
            why,
        })?;
        let path = dir.join(&name);
        let bytes = std::fs::read(&path).map_err(Error::io(&path))?;
        zip.start_file(name.as_str(), options)
            .map_err(|e| Error::Zip(e.to_string()))?;
        zip.write_all(&bytes).map_err(Error::io(&path))?;
    }
    let out = zip.finish().map_err(|e| Error::Zip(e.to_string()))?;
    Ok(out.into_inner())
}

fn walk(dir: &Path, prefix: &str, found: &mut Vec<String>) -> Result<(), Error> {
    for entry in std::fs::read_dir(dir).map_err(Error::io(dir))? {
        let entry = entry.map_err(Error::io(dir))?;
        let path = entry.path();
        let name = entry.file_name();
        let name = name.to_str().ok_or_else(|| Error::BadName {
            name: name.to_string_lossy().into_owned(),
            why: "is not UTF-8",
        })?;
        let rel = format!("{prefix}{name}");
        let kind = entry.file_type().map_err(Error::io(&path))?;
        if kind.is_symlink() {
            return Err(Error::Link { name: rel });
        } else if kind.is_dir() {
            walk(&path, &format!("{rel}/"), found)?;
        } else if kind.is_file() {
            found.push(rel);
        } else {
            return Err(Error::Special { name: rel });
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn native_names() {
        for n in [
            "libx.so",
            "a/libx.so.1",
            "libx.so.1.2",
            "x.dylib",
            "X.DLL",
            "a.node",
        ] {
            assert!(is_native_name(n), "{n}");
        }
        for n in ["notes.so.txt", "Main.ljos", "song.ogg", "x.solid"] {
            assert!(!is_native_name(n), "{n}");
        }
    }

    #[test]
    fn native_bytes() {
        assert!(is_native_bytes(b"\x7fELF\x02\x01"));
        assert!(is_native_bytes(&[0xcf, 0xfa, 0xed, 0xfe, 0]));
        assert!(is_native_bytes(&[0xca, 0xfe, 0xba, 0xbf, 0]));
        let mut pe = vec![0u8; 0x80];
        pe[..2].copy_from_slice(b"MZ");
        pe[0x3c] = 0x40;
        pe[0x40..0x44].copy_from_slice(b"PE\0\0");
        assert!(is_native_bytes(&pe));
        pe[0x41] = b'X';
        assert!(!is_native_bytes(&pe));
        assert!(!is_native_bytes(b"MZ is a text"));
        assert!(!is_native_bytes(b"\0asm\x01\0\0\0"));
    }

    #[test]
    fn a_pe_offset_past_the_end_is_not_native() {
        let mut pe = vec![0u8; 0x80];
        pe[..2].copy_from_slice(b"MZ");
        for at in [u32::MAX, u32::MAX - 3, 0x7d, 0x80] {
            pe[0x3c..0x40].copy_from_slice(&at.to_le_bytes());
            assert!(!is_native_bytes(&pe), "{at:#x}");
        }
        // The last four bytes are still read.
        pe[0x3c..0x40].copy_from_slice(&0x7cu32.to_le_bytes());
        pe[0x7c..0x80].copy_from_slice(b"PE\0\0");
        assert!(is_native_bytes(&pe));
    }

    #[test]
    fn source_is_what_runs_only_once_compiled() {
        for n in [
            "Main.qml",
            "a/Main.ljos",
            "MAIN.QML",
            "util.ts",
            "a/b/util.lts",
            "Util.TS",
            "x.d.lts",
        ] {
            assert!(is_source(n), "{n}");
        }
        for n in [
            "types.d.ts",
            "a/Types.D.TS",
            "main.js",
            "lib.mjs",
            "data.json",
            "notes.tsx",
            "qml.pack",
            "x.qmlx",
        ] {
            assert!(!is_source(n), "{n}");
        }
    }
}
