//! Where packages are installed: `<root>/<kind>/<id>/<version>/`, with a
//! `current` file in `<id>/` naming the version the application runs and
//! the one before it.
//!
//! A version is unpacked beside the others into a folder of its own, and
//! then one rename of `current` switches to it. A rename replaces a file
//! whole, so a crash at any moment leaves the old version current or the
//! new one, never half of each. `current` is a file and not a link, so
//! that it means the same on every system, Windows too.

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use serde::{Deserialize, Serialize};

use crate::archive::{MANIFEST, Package};
use crate::error::{Error, ManifestError};
use crate::manifest::{Manifest, Permissions};
use crate::names;

/// The file in a package's folder that names its current version.
pub const CURRENT: &str = "current";
/// The file in a package's folder that holds what its user granted it.
pub const GRANTED: &str = "granted.json";

/// The folder that holds an application's packages, by kind.
#[derive(Clone, Debug)]
pub struct Store {
    root: PathBuf,
}

/// Compiles a package's source as it installs, for an application that
/// links a compiler. It runs on the unpacked package before it is
/// switched to, and writes what it makes there (`qml.pack`); a package
/// whose source does not compile is not installed.
pub trait SourceCompiler {
    /// Compiles the source under `dir`. `Ok` says what was made, for
    /// whoever installs; `Err` is what the compiler said.
    ///
    /// # Errors
    /// The source does not compile.
    fn compile(&self, dir: &Path, manifest: &Manifest) -> Result<String, String>;
}

/// How one install goes.
#[derive(Clone, Copy, Default)]
pub struct Install<'a> {
    /// The user has seen what the package asks for, and granted it.
    pub consent: bool,
    /// An older version than the current may be installed.
    pub allow_downgrade: bool,
    /// Compiles source as it installs; without one a package that
    /// carries source is refused.
    pub compiler: Option<&'a dyn SourceCompiler>,
}

impl std::fmt::Debug for Install<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Install")
            .field("consent", &self.consent)
            .field("allow_downgrade", &self.allow_downgrade)
            .field("compiles", &self.compiler.is_some())
            .finish()
    }
}

/// A package [`Store::remove`] removed.
#[derive(Debug)]
#[must_use]
pub struct Removed {
    /// Why the folder the package was moved to could not be deleted, when
    /// it could not. The package is gone all the same: the folder has a
    /// scratch name, under which nothing reads it as a package, and is
    /// left in the store.
    pub leftover: Option<Error>,
}

/// A package as it is installed.
#[derive(Clone, Debug)]
pub struct Installed {
    pub manifest: Manifest,
    /// The version before the current, kept for one step back.
    pub previous: Option<semver::Version>,
    /// The folder of the current version.
    pub dir: PathBuf,
    /// What the compiler said it made, on the install that compiled.
    pub compiled: Option<String>,
}

impl Installed {
    /// The file the application starts the package from.
    #[must_use]
    pub fn entry(&self) -> PathBuf {
        self.dir.join(&self.manifest.entry)
    }
}

#[derive(Debug, Serialize, Deserialize)]
struct Current {
    version: semver::Version,
    previous: Option<semver::Version>,
}

static SERIAL: AtomicU64 = AtomicU64::new(0);

/// A name in a package's folder no version can have, unique to this
/// process and call.
fn scratch(what: &str) -> String {
    let n = SERIAL.fetch_add(1, Ordering::Relaxed);
    format!(".{what}-{}-{n}", std::process::id())
}

impl Store {
    /// A store at `root`, which holds a folder for each kind.
    pub fn new(root: impl Into<PathBuf>) -> Store {
        Store { root: root.into() }
    }

    /// The store of the application `app` in the user's data directory,
    /// or nothing on a system that has none for it.
    #[must_use]
    pub fn for_app(app: &str) -> Option<Store> {
        crate::data_dir().map(|d| Store::new(d.join(app)))
    }

    #[must_use]
    pub fn root(&self) -> &Path {
        &self.root
    }

    fn package_dir(&self, kind: &str, id: &str) -> Result<PathBuf, Error> {
        if !names::is_kind(kind) {
            return Err(ManifestError::Kind { kind: kind.into() }.into());
        }
        if !names::is_id(id) {
            return Err(ManifestError::Id { id: id.into() }.into());
        }
        Ok(self.root.join(kind).join(id))
    }

    /// The package `id` of `kind` as it is installed, or nothing.
    ///
    /// # Errors
    /// Its folder cannot be read, or its records are damaged.
    pub fn get(&self, kind: &str, id: &str) -> Result<Option<Installed>, Error> {
        let dir = self.package_dir(kind, id)?;
        let Some(current) = read_current(&dir)? else {
            return Ok(None);
        };
        let version_dir = dir.join(current.version.to_string());
        let manifest_path = version_dir.join(MANIFEST);
        let text = fs::read(&manifest_path).map_err(Error::io(&manifest_path))?;
        let manifest = Manifest::parse(&text)?;
        Ok(Some(Installed {
            manifest,
            previous: current.previous,
            dir: version_dir,
            compiled: None,
        }))
    }

    /// What the user granted the package `id` of `kind`: nothing, when
    /// they granted nothing.
    ///
    /// # Errors
    /// The record cannot be read, or is damaged.
    pub fn granted(&self, kind: &str, id: &str) -> Result<Permissions, Error> {
        let path = self.package_dir(kind, id)?.join(GRANTED);
        match fs::read(&path) {
            Ok(text) => serde_json::from_slice(&text).map_err(|e| Error::Damaged {
                path,
                why: e.to_string(),
            }),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Permissions::default()),
            Err(e) => Err(Error::io(path)(e)),
        }
    }

    /// What the current version of the package may reach as it runs:
    /// what it asks for, held to what was granted.
    ///
    /// # Errors
    /// As [`Store::get`] and [`Store::granted`].
    pub fn allowed(&self, kind: &str, id: &str) -> Result<Permissions, Error> {
        let Some(installed) = self.get(kind, id)? else {
            return Err(Error::NotInstalled {
                kind: kind.into(),
                id: id.into(),
            });
        };
        Ok(installed
            .manifest
            .permissions
            .intersection(&self.granted(kind, id)?))
    }

    /// What `package` asks for that its user has not granted: what to show
    /// before it is installed with consent.
    ///
    /// # Errors
    /// As [`Store::granted`].
    pub fn to_grant(&self, package: &Package) -> Result<Permissions, Error> {
        let m = package.manifest();
        Ok(m.permissions.beyond(&self.granted(&m.kind, &m.id)?))
    }

    /// Installs `package` and makes it current.
    ///
    /// # Errors
    /// The package is refused (see [`Error`]), or a file cannot be
    /// written; nothing is left of it then, and what was current stays.
    pub fn install(&self, package: &Package, how: Install<'_>) -> Result<Installed, Error> {
        let m = package.manifest();
        let source = package.source_files();
        if how.compiler.is_none() && !source.is_empty() {
            return Err(Error::Source {
                files: source.join(", "),
            });
        }
        let dir = self.package_dir(&m.kind, &m.id)?;
        let current = read_current(&dir)?;
        if let Some(current) = &current {
            if current.version == m.version {
                return Err(Error::AlreadyInstalled {
                    id: m.id.clone(),
                    version: m.version.clone(),
                });
            }
            if m.version < current.version && !how.allow_downgrade {
                return Err(Error::Older {
                    id: m.id.clone(),
                    version: m.version.clone(),
                    installed: current.version.clone(),
                });
            }
        }
        let granted = self.granted(&m.kind, &m.id)?;
        let missing = m.permissions.beyond(&granted);
        if !missing.is_empty() && !how.consent {
            return Err(Error::NeedsConsent {
                id: m.id.clone(),
                missing,
            });
        }

        let made = make_dirs(&dir)?;
        let staging = dir.join(scratch("staging"));
        let result = self.switch(package, how, &dir, &staging, current, &granted);
        if result.is_err() {
            let _ = fs::remove_dir_all(&staging);
            for d in made.iter().rev() {
                // Only folders this install made, and only while empty.
                let _ = fs::remove_dir(d);
            }
        }
        result
    }

    fn switch(
        &self,
        package: &Package,
        how: Install<'_>,
        dir: &Path,
        staging: &Path,
        current: Option<Current>,
        granted: &Permissions,
    ) -> Result<Installed, Error> {
        let m = package.manifest();
        unpack(package, staging)?;
        let compiled = match how.compiler {
            Some(c) if !package.source_files().is_empty() => {
                Some(c.compile(staging, m).map_err(Error::Compile)?)
            }
            _ => None,
        };
        sync_dir(staging);

        let version = m.version.to_string();
        let target = dir.join(&version);
        // A folder of this version that is not current (left by a
        // rollback, or the version before) is set aside, not merged into.
        let aside = if target.exists() {
            let aside = dir.join(scratch("old"));
            fs::rename(&target, &aside).map_err(Error::io(&target))?;
            Some(aside)
        } else {
            None
        };
        // Until the record of what is current is written, every failure
        // puts back what was there: the new version's folder goes, the one
        // set aside returns, so that a refused install leaves nothing.
        let undo = |e: Error| {
            let _ = fs::remove_dir_all(&target);
            if let Some(aside) = &aside {
                let _ = fs::rename(aside, &target);
            }
            e
        };
        fs::rename(staging, &target)
            .map_err(Error::io(&target))
            .map_err(undo)?;
        let previous = current.map(|c| c.version);
        record(dir, m, how.consent, granted, previous.clone()).map_err(undo)?;
        if let Some(aside) = aside {
            let _ = fs::remove_dir_all(aside);
        }

        let keep = [Some(version), previous.as_ref().map(ToString::to_string)];
        collect(dir, &keep);
        Ok(Installed {
            manifest: m.clone(),
            previous,
            dir: target,
            compiled,
        })
    }

    /// Makes the version before current again, and removes the one that
    /// was. There is one step back: after it, none.
    ///
    /// # Errors
    /// The package is not installed, has no version before, or its
    /// records cannot be written.
    pub fn rollback(&self, kind: &str, id: &str) -> Result<Installed, Error> {
        let dir = self.package_dir(kind, id)?;
        let current = read_current(&dir)?.ok_or_else(|| Error::NotInstalled {
            kind: kind.into(),
            id: id.into(),
        })?;
        let Some(previous) = current.previous.clone() else {
            return Err(Error::NoPrevious {
                id: id.into(),
                version: current.version,
            });
        };
        let previous_dir = dir.join(previous.to_string());
        if !previous_dir.is_dir() {
            return Err(Error::Damaged {
                path: previous_dir,
                why: "the version before is not on disk".into(),
            });
        }
        // The version before is read before anything is switched: a
        // damaged one leaves the current version current, and whole.
        let manifest_path = previous_dir.join(MANIFEST);
        let text = fs::read(&manifest_path).map_err(Error::io(&manifest_path))?;
        let manifest = Manifest::parse(&text).map_err(|why| Error::Damaged {
            path: manifest_path.clone(),
            why: why.to_string(),
        })?;
        if manifest.id != id || manifest.kind != kind || manifest.version != previous {
            return Err(Error::Damaged {
                path: manifest_path,
                why: format!(
                    "it is {} {} {}, not {kind} {id} {previous}",
                    manifest.kind, manifest.id, manifest.version
                ),
            });
        }
        write_json(
            &dir,
            CURRENT,
            &Current {
                version: previous.clone(),
                previous: None,
            },
        )?;
        sync_dir(&dir);
        let _ = fs::remove_dir_all(dir.join(current.version.to_string()));
        Ok(Installed {
            manifest,
            previous: None,
            dir: previous_dir,
            compiled: None,
        })
    }

    /// Removes every version of the package, and what was granted it.
    ///
    /// # Errors
    /// The package is not installed, or its folder cannot be moved out of
    /// its name. Once it is, the package is removed: a folder that cannot
    /// then be deleted is in [`Removed::leftover`].
    pub fn remove(&self, kind: &str, id: &str) -> Result<Removed, Error> {
        let dir = self.package_dir(kind, id)?;
        if read_current(&dir)?.is_none() {
            return Err(Error::NotInstalled {
                kind: kind.into(),
                id: id.into(),
            });
        }
        // Renamed away first, so that the package is gone at once and a
        // removal cut short leaves no half of it under its own name.
        let aside = self.root.join(kind).join(scratch("removing"));
        fs::rename(&dir, &aside).map_err(Error::io(&dir))?;
        Ok(Removed {
            leftover: fs::remove_dir_all(&aside).err().map(Error::io(&aside)),
        })
    }

    /// Every package installed, by kind and then id.
    ///
    /// # Errors
    /// A folder cannot be read, or a record is damaged.
    pub fn list(&self) -> Result<Vec<Installed>, Error> {
        let mut out = Vec::new();
        for kind in names_in(&self.root)? {
            if !names::is_kind(&kind) {
                continue;
            }
            for id in names_in(&self.root.join(&kind))? {
                if !names::is_id(&id) {
                    continue;
                }
                if let Some(installed) = self.get(&kind, &id)? {
                    out.push(installed);
                }
            }
        }
        Ok(out)
    }
}

/// Writes what was granted and then which version is current: the second
/// is the install's one commit. When it fails, what was granted is put
/// back as it was, so that a refused install grants nothing.
fn record(
    dir: &Path,
    m: &Manifest,
    consent: bool,
    granted: &Permissions,
    previous: Option<semver::Version>,
) -> Result<(), Error> {
    let had_granted = dir.join(GRANTED).is_file();
    if consent {
        write_json(dir, GRANTED, &granted.union(&m.permissions))?;
    }
    let current = Current {
        version: m.version.clone(),
        previous,
    };
    if let Err(e) = write_json(dir, CURRENT, &current) {
        if consent {
            let _ = if had_granted {
                write_json(dir, GRANTED, granted)
            } else {
                fs::remove_file(dir.join(GRANTED)).map_err(Error::io(dir))
            };
        }
        return Err(e);
    }
    sync_dir(dir);
    Ok(())
}

/// The names in `dir`, sorted; none when it is not there.
fn names_in(dir: &Path) -> Result<Vec<String>, Error> {
    let entries = match fs::read_dir(dir) {
        Ok(e) => e,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(Error::io(dir)(e)),
    };
    let mut names = Vec::new();
    for entry in entries {
        let entry = entry.map_err(Error::io(dir))?;
        if let Some(name) = entry.file_name().to_str()
            && entry.file_type().is_ok_and(|t| t.is_dir())
        {
            names.push(name.to_owned());
        }
    }
    names.sort();
    Ok(names)
}

fn read_current(dir: &Path) -> Result<Option<Current>, Error> {
    let path = dir.join(CURRENT);
    match fs::read(&path) {
        Ok(text) => serde_json::from_slice(&text)
            .map(Some)
            .map_err(|e| Error::Damaged {
                path,
                why: e.to_string(),
            }),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(Error::io(path)(e)),
    }
}

/// Writes `name` in `dir` whole: into a file of its own, then one rename.
fn write_json<T: Serialize>(dir: &Path, name: &str, value: &T) -> Result<(), Error> {
    #[cfg(test)]
    if tests::FAIL_WRITING.with(|f| f.get() == Some(name)) {
        return Err(Error::io(dir.join(name))(std::io::Error::other(
            "refused by the test",
        )));
    }
    let tmp = dir.join(scratch(name));
    let path = dir.join(name);
    let text = serde_json::to_vec_pretty(value).expect("records serialize");
    let written = (|| {
        let mut f = OpenOptions::new().write(true).create_new(true).open(&tmp)?;
        f.write_all(&text)?;
        f.sync_all()
    })();
    if let Err(e) = written {
        let _ = fs::remove_file(&tmp);
        return Err(Error::io(&tmp)(e));
    }
    fs::rename(&tmp, &path).map_err(|e| {
        let _ = fs::remove_file(&tmp);
        Error::io(&path)(e)
    })
}

/// Makes `dir` and those above it, returning those it made, outermost
/// first.
fn make_dirs(dir: &Path) -> Result<Vec<PathBuf>, Error> {
    let mut missing = Vec::new();
    let mut at = Some(dir);
    while let Some(d) = at {
        if d.as_os_str().is_empty() || d.is_dir() {
            break;
        }
        missing.push(d.to_path_buf());
        at = d.parent();
    }
    missing.reverse();
    for d in &missing {
        match fs::create_dir(d) {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(Error::io(d)(e)),
        }
    }
    Ok(missing)
}

fn unpack(package: &Package, into: &Path) -> Result<(), Error> {
    fs::create_dir(into).map_err(Error::io(into))?;
    for folder in package.folders() {
        let path = into.join(folder);
        fs::create_dir_all(&path).map_err(Error::io(&path))?;
    }
    for (name, bytes) in package.files() {
        let path = into.join(name);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(Error::io(parent))?;
        }
        let written = (|| {
            let mut f = OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&path)?;
            f.write_all(bytes)?;
            f.sync_all()
        })();
        written.map_err(Error::io(&path))?;
    }
    Ok(())
}

/// Removes the versions in `dir` other than those kept, and what this
/// process set aside. Another process's scratch is left alone: it may be
/// installing now.
fn collect(dir: &Path, keep: &[Option<String>]) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let mine = format!("-{}-", std::process::id());
    for entry in entries.flatten() {
        let Some(name) = entry.file_name().to_str().map(str::to_owned) else {
            continue;
        };
        if !entry.file_type().is_ok_and(|t| t.is_dir()) {
            continue;
        }
        let stale = if name.starts_with('.') {
            name.contains(&mine)
        } else {
            semver::Version::parse(&name).is_ok() && !keep.iter().flatten().any(|k| *k == name)
        };
        if stale {
            let _ = fs::remove_dir_all(entry.path());
        }
    }
}

/// Makes a folder's renames durable, where the system lets a folder be
/// synced; elsewhere the rename is as durable as the system makes it.
fn sync_dir(dir: &Path) {
    #[cfg(unix)]
    if let Ok(f) = fs::File::open(dir) {
        let _ = f.sync_all();
    }
    #[cfg(not(unix))]
    let _ = dir;
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::io::{Cursor, Write};

    use super::*;
    use crate::Policy;

    thread_local! {
        /// The record whose write fails, to see what a failure leaves.
        pub(super) static FAIL_WRITING: Cell<Option<&'static str>> = const { Cell::new(None) };
    }

    fn package(version: &str, network: &str) -> Package {
        let m = format!(
            r#"{{"kind":"plugin","id":"org.example.hello","version":"{version}","ljos":">=0.0.0","entry":"main.js","permissions":{{"network":[{network}]}}}}"#
        );
        let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
        let options = zip::write::SimpleFileOptions::default();
        for (name, bytes) in [
            ("manifest.json", m.as_bytes()),
            ("main.js", b"1".as_slice()),
        ] {
            zip.start_file(name, options).unwrap();
            zip.write_all(bytes).unwrap();
        }
        let bytes = zip.finish().unwrap().into_inner();
        Package::from_bytes(bytes, Some("ljplug"), &Policy::new()).unwrap()
    }

    fn consent() -> Install<'static> {
        Install {
            consent: true,
            ..Install::default()
        }
    }

    /// Every name in the package's folder, scratch too.
    fn names(dir: &Path) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(dir)
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    }

    fn failing<T>(record: &'static str, f: impl FnOnce() -> T) -> T {
        FAIL_WRITING.with(|w| w.set(Some(record)));
        let out = f();
        FAIL_WRITING.with(|w| w.set(None));
        out
    }

    #[test]
    fn a_switch_that_fails_leaves_what_was_there() {
        for record in [CURRENT, GRANTED] {
            let root = tempfile::tempdir().unwrap();
            let store = Store::new(root.path());
            let dir = root.path().join("plugin").join("org.example.hello");
            store
                .install(&package("1.0.0", r#""a.example.org""#), consent())
                .unwrap();
            let before = names(&dir);
            let granted = fs::read(dir.join(GRANTED)).unwrap();

            let new = package("1.1.0", r#""a.example.org","b.example.org""#);
            let refused = failing(record, || store.install(&new, consent()));
            assert!(
                matches!(refused, Err(Error::Io { .. })),
                "{record}: {refused:?}"
            );

            assert_eq!(
                names(&dir),
                before,
                "{record}: no folder of 1.1.0, no scratch"
            );
            assert_eq!(fs::read(dir.join(GRANTED)).unwrap(), granted, "{record}");
            let current = store.get("plugin", "org.example.hello").unwrap().unwrap();
            assert_eq!(current.manifest.version.to_string(), "1.0.0", "{record}");
            store.install(&new, consent()).unwrap();
        }
    }

    #[test]
    fn a_first_install_that_fails_grants_nothing() {
        let root = tempfile::tempdir().unwrap();
        let store = Store::new(root.path());
        let new = package("1.0.0", r#""a.example.org""#);
        let refused = failing(CURRENT, || store.install(&new, consent()));
        assert!(matches!(refused, Err(Error::Io { .. })), "{refused:?}");
        assert!(store.list().unwrap().is_empty());
        assert!(
            store
                .granted("plugin", "org.example.hello")
                .unwrap()
                .is_empty()
        );
        assert!(
            !root.path().join("plugin").exists(),
            "the folders it made go too"
        );
    }

    #[test]
    fn a_folder_set_aside_comes_back_when_the_switch_fails() {
        let root = tempfile::tempdir().unwrap();
        let store = Store::new(root.path());
        let dir = root.path().join("plugin").join("org.example.hello");
        store
            .install(&package("1.0.0", ""), Install::default())
            .unwrap();
        // A folder of 1.1.0 that is not current, as a cut-short run leaves.
        fs::create_dir(dir.join("1.1.0")).unwrap();
        fs::write(dir.join("1.1.0").join("left"), b"x").unwrap();
        let before = names(&dir);

        let refused = failing(CURRENT, || {
            store.install(&package("1.1.0", ""), Install::default())
        });
        assert!(refused.is_err());
        assert_eq!(names(&dir), before);
        assert!(dir.join("1.1.0").join("left").is_file());
    }
}
