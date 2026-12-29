//! A program on the shared runtime, laid out: `bin/<program>`, the runtime
//! and Rust's standard library in `lib/`, the modules in `lib/ljos/`
//! (docs/research/15-runtime-modules.md).

use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Context as _, bail};

use super::chromium::Chromium;
use super::plan::Module;

/// One file of the set: where it goes below the set's directory, and what
/// it is made from.
#[derive(Debug, PartialEq, Eq)]
pub struct File {
    pub into: String,
    pub from: PathBuf,
    /// A program or a library, which is stripped, and weighed by a report.
    pub code: bool,
}

/// Where the set's files come from.
#[derive(Debug)]
pub struct Sources<'a> {
    pub built: &'a Path,
    pub program: &'a str,
    /// The `deps/` the program was linked in: a copy cargo puts elsewhere
    /// may be another build's.
    pub deps: PathBuf,
    /// The toolchain's `lib/` for the program's machine.
    pub std: PathBuf,
    pub modules: &'a [&'static Module],
    /// For a set that shows web pages.
    pub chromium: Option<&'a Chromium>,
}

impl Sources<'_> {
    /// The set's files and its id. The runtime and the standard library
    /// are the ones the program was linked against, by the names it asks
    /// the loader for: the build directory keeps every earlier build's
    /// runtime beside this one's.
    pub fn files(&self) -> anyhow::Result<(Vec<File>, String)> {
        let built = self.built.display();
        let needed = needed_by(self.built)?;
        let runtime = needed
            .iter()
            .find(|lib| is_library(lib, "ljos_dylib"))
            .with_context(|| {
                format!("{built} needs no libljos_dylib.so, so it was linked statically (is packed-app's dylib feature on?)")
            })?;
        let std = needed
            .iter()
            .find(|lib| lib.starts_with("libstd-") && lib.ends_with(".so"))
            .with_context(|| {
                format!(
                    "{built} needs no libstd<hash>.so, which a program on a Rust dylib always does"
                )
            })?;
        let runtime_file = self.deps.join(runtime);
        let std_file = self.std.join(std);
        for (lib, file) in [(runtime, &runtime_file), (std, &std_file)] {
            if !file.is_file() {
                bail!(
                    "{built} needs {lib}, and there is none at {}",
                    file.display()
                );
            }
        }
        let id = set_id(&runtime_file, RUNTIME)?;
        let mut files = vec![
            File {
                into: format!("bin/{}", self.program),
                from: self.built.to_owned(),
                code: true,
            },
            File {
                into: format!("lib/{runtime}"),
                from: runtime_file,
                code: true,
            },
            File {
                into: format!("lib/{std}"),
                from: std_file,
                code: true,
            },
        ];
        for module in self.modules {
            files.push(File {
                into: format!("lib/ljos/{}", module.file),
                from: self.module(module, runtime, &id)?,
                code: true,
            });
        }
        if let Some(chromium) = self.chromium {
            files.extend(chromium.files()?);
        }
        Ok((files, id))
    }

    /// The newest library of `module` that needs the program's runtime and
    /// carries its set id, which is what the loader checks: a set that
    /// cannot load its own modules is not one to ship.
    fn module(&self, module: &Module, runtime: &str, id: &str) -> anyhow::Result<PathBuf> {
        let mut found = Vec::new();
        for entry in std::fs::read_dir(&self.deps)
            .with_context(|| format!("cannot read {}", self.deps.display()))?
        {
            let entry = entry?;
            if is_library(&entry.file_name().to_string_lossy(), module.krate) {
                found.push((entry.metadata()?.modified()?, entry.path()));
            }
        }
        found.sort();
        let mut seen = String::new();
        for (_, file) in found.iter().rev() {
            let _ = write!(seen, "\n  {}", file.display());
            match needed_by(file) {
                Ok(needs) => {
                    if needs.iter().any(|lib| lib == runtime)
                        && set_id(file, MODULE).is_ok_and(|its| its == id)
                    {
                        return Ok(file.clone());
                    }
                }
                // One a stopped build left half written: the one this
                // build made may be beside it.
                Err(why) => {
                    let _ = write!(seen, " ({why:#})");
                }
            }
        }
        bail!(
            "cargo left no lib{}<hash>.so for {} in {} that needs {runtime} and was built for its set ({id}); found:{}",
            module.krate,
            module.part,
            self.deps.display(),
            if seen.is_empty() { " none" } else { &seen }
        )
    }
}

/// Whether `file` is the library of `krate`. Cargo leaves the hash out of
/// a path package's dylib, unless a build that shares its target directory
/// asks for it.
fn is_library(file: &str, krate: &str) -> bool {
    file.strip_prefix("lib")
        .and_then(|rest| rest.strip_prefix(krate))
        .and_then(|rest| rest.strip_suffix(".so"))
        .is_some_and(|hash| hash.is_empty() || hash.starts_with('-'))
}

/// The libraries `file` asks the loader for.
fn needed_by(file: &Path) -> anyhow::Result<Vec<String>> {
    let Some((tool, words)) = [("readelf", "-d"), ("llvm-readelf", "-d"), ("objdump", "-p")]
        .into_iter()
        .find(|(tool, _)| crate::android::on_path(tool).is_some())
    else {
        bail!(
            "--dylib reads what the program needs with readelf or objdump (binutils, or LLVM's llvm-readelf), and none is on PATH"
        );
    };
    let output = Command::new(tool)
        .arg(words)
        .arg(file)
        .output()
        .with_context(|| format!("cannot start {tool}"))?;
    if !output.status.success() {
        bail!(
            "{tool} cannot read {}: {}",
            file.display(),
            String::from_utf8_lossy(&output.stderr).trim()
        );
    }
    Ok(needed_in(&String::from_utf8_lossy(&output.stdout)))
}

/// Of readelf's `… (NEEDED)  Shared library: [libc.so.6]` and objdump's
/// `  NEEDED  libc.so.6`, the names.
fn needed_in(listing: &str) -> Vec<String> {
    listing
        .lines()
        .filter(|line| line.contains("NEEDED"))
        .filter_map(|line| match line.split_once('[') {
            Some((_, name)) => name.split_once(']').map(|(name, _)| name),
            None => line.split_whitespace().nth(1),
        })
        .map(str::to_owned)
        .collect()
}

/// How the header a runtime and a module carry begins: its magic, then the
/// header's version (`ljos_engine::module_header`).
const RUNTIME: &[u8; 12] = b"LJOSRUN\0\x01\0\0\0";
const MODULE: &[u8; 12] = b"LJOSMOD\0\x01\0\0\0";

/// The id of the set a library was built for: the 32 bytes after the start
/// of its header.
fn set_id(file: &Path, header: &[u8; 12]) -> anyhow::Result<String> {
    let bytes = std::fs::read(file).with_context(|| format!("cannot read {}", file.display()))?;
    let ids = ids_in(&bytes, header);
    match ids.as_slice() {
        [id] => Ok(id.clone()),
        [] => bail!("{} has no set id", file.display()),
        ids => bail!(
            "{} has more than one set id: {}",
            file.display(),
            ids.join(" ")
        ),
    }
}

fn ids_in(bytes: &[u8], header: &[u8; 12]) -> Vec<String> {
    let mut ids: Vec<String> = Vec::new();
    let mut rest = bytes;
    while let Some(at) = rest.iter().position(|&byte| byte == header[0]) {
        rest = &rest[at..];
        if let Some(id) = rest.strip_prefix(header).and_then(|id| id.get(..32)) {
            let mut hex = String::with_capacity(64);
            for byte in id {
                let _ = write!(hex, "{byte:02x}");
            }
            if !ids.contains(&hex) {
                ids.push(hex);
            }
        }
        rest = &rest[1..];
    }
    ids
}

/// Which modules the runtime may load. It names the set, so the runtime
/// refuses a manifest of another build before it opens anything the
/// manifest names.
fn manifest(id: &str, modules: &[&Module]) -> String {
    let list = |names: &[&str]| {
        let quoted: Vec<String> = names.iter().map(|name| format!("\"{name}\"")).collect();
        quoted.join(", ")
    };
    let entries: Vec<String> = modules
        .iter()
        .map(|module| {
            format!(
                "\n    {{ \"name\": \"{}\", \"file\": \"{}\", \"uris\": [{}], \"types\": [{}], \"provides\": [{}], \"needs\": [{}] }}",
                module.part,
                module.file,
                list(module.uris),
                list(module.types),
                list(module.provides),
                list(module.needs)
            )
        })
        .collect();
    format!(
        "{{ \"set\": \"{id}\",\n  \"modules\": [{} ] }}\n",
        entries.join(",")
    )
}

/// The set's place, made anew, so that no library of an earlier build
/// stays beside the ones the program needs. Only a set's own `bin/` and
/// `lib/` are replaced: a directory with anything else in it is not one a
/// bundle made.
pub fn make_room(out: &Path) -> anyhow::Result<()> {
    if let Ok(there) = std::fs::symlink_metadata(out) {
        if !there.is_dir() {
            bail!(
                "{} is not a directory, and --dylib lays out a set in one",
                out.display()
            );
        }
        for entry in std::fs::read_dir(out)? {
            let name = entry?.file_name();
            if name != "bin" && name != "lib" {
                bail!(
                    "{} holds {}, so it is not a set: name another --out",
                    out.display(),
                    name.to_string_lossy()
                );
            }
        }
        for part in ["bin", "lib"] {
            let part = out.join(part);
            match std::fs::remove_dir_all(&part) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
                    return Err(e).with_context(|| format!("cannot remove {}", part.display()));
                }
                _ => {}
            }
        }
    }
    for part in ["bin", "lib/ljos"] {
        let part = out.join(part);
        std::fs::create_dir_all(&part)
            .with_context(|| format!("cannot make {}", part.display()))?;
    }
    Ok(())
}

/// The manifest's place in the set.
pub const MANIFEST: &str = "lib/ljos/modules.json";

pub fn write_manifest(out: &Path, id: &str, modules: &[&Module]) -> anyhow::Result<()> {
    let file = out.join(MANIFEST);
    std::fs::write(&file, manifest(id, modules))
        .with_context(|| format!("cannot write {}", file.display()))
}

/// Makes the directories of `files`, and copies those that are no code.
pub fn place_data(out: &Path, files: &[File]) -> anyhow::Result<()> {
    for File { into, from, code } in files {
        let into = out.join(into);
        if let Some(parent) = into.parent() {
            std::fs::create_dir_all(parent)
                .with_context(|| format!("cannot make {}", parent.display()))?;
        }
        if !code {
            std::fs::copy(from, &into)
                .with_context(|| format!("cannot write {}", into.display()))?;
        }
    }
    Ok(())
}

/// Each program and library stripped into its place, with the strip
/// `scripts/size_report.py` would pick: `STRIP` if set, for another
/// machine's files its own and then LLVM's, which reads every
/// architecture, and for this machine's the system's before LLVM's.
pub fn strip(out: &Path, files: &[File], elsewhere: Option<&str>) -> anyhow::Result<()> {
    let tool = match std::env::var("STRIP").ok().filter(|tool| !tool.is_empty()) {
        Some(tool) => tool,
        None => strippers(elsewhere)
            .into_iter()
            .find(|tool| crate::android::on_path(tool).is_some())
            .context("--dylib strips each file with strip (binutils, or LLVM's llvm-strip), and none is on PATH; or set STRIP")?,
    };
    for File { into, from, .. } in files.iter().filter(|file| file.code) {
        let into = out.join(into);
        let status = Command::new(&tool)
            .arg("--strip-all")
            .arg("-o")
            .arg(&into)
            .arg(from)
            .status()
            .with_context(|| format!("cannot start {tool}"))?;
        if !status.success() {
            bail!(
                "{tool} could not strip {} into {}",
                from.display(),
                into.display()
            );
        }
    }
    Ok(())
}

fn strippers(elsewhere: Option<&str>) -> Vec<String> {
    let mut tools = match elsewhere {
        Some(triple) => vec![
            format!("{triple}-strip"),
            format!("{}-strip", triple.replacen("-unknown-", "-", 1)),
            "llvm-strip".to_owned(),
            "strip".to_owned(),
        ],
        None => vec!["strip".to_owned(), "llvm-strip".to_owned()],
    };
    tools.dedup();
    tools
}

/// The directory cargo builds `profile` into: its `dev` and `test` go
/// into `debug/`, and `bench` into `release/`.
pub fn profile_dir(profile: &str) -> &str {
    match profile {
        "dev" | "test" => "debug",
        "bench" => "release",
        profile => profile,
    }
}

#[cfg(test)]
mod tests {
    use super::super::plan;
    use super::*;

    #[test]
    fn a_library_is_known_with_and_without_its_hash() {
        assert!(is_library("libljos_dylib.so", "ljos_dylib"));
        assert!(is_library("libljos_dylib-0a1b.so", "ljos_dylib"));
        assert!(!is_library("libljos_dylib_more.so", "ljos_dylib"));
        assert!(!is_library("libljos_dylib.rlib", "ljos_dylib"));
    }

    #[test]
    fn what_a_file_needs_is_read_from_either_tool() {
        let readelf =
            " 0x1 (NEEDED)  Shared library: [libstd-1a.so]\n 0x1d (RUNPATH) Library runpath: [x]\n";
        let objdump = "Dynamic Section:\n  NEEDED               libstd-1a.so\n  SONAME  y\n";
        assert_eq!(needed_in(readelf), ["libstd-1a.so"]);
        assert_eq!(needed_in(objdump), ["libstd-1a.so"]);
    }

    #[test]
    fn a_header_is_the_engines() {
        use ljos_engine::{HEADER_VERSION, MODULE_MAGIC, RUNTIME_MAGIC};
        for (ours, magic) in [(RUNTIME, RUNTIME_MAGIC), (MODULE, MODULE_MAGIC)] {
            assert_eq!(ours[..8], magic);
            assert_eq!(ours[8..], HEADER_VERSION.to_le_bytes());
        }
    }

    #[test]
    fn a_set_id_is_read_once_however_often_it_is_there() {
        let mut bytes = b"LLJOSRUN no header".to_vec();
        for id in [7u8, 7, 9] {
            bytes.extend(RUNTIME);
            bytes.extend([id; 32]);
        }
        assert_eq!(ids_in(&bytes, RUNTIME), ["07".repeat(32), "09".repeat(32)]);
        assert_eq!(ids_in(&bytes, MODULE), [""; 0]);
    }

    #[test]
    fn the_manifest_is_json_with_modules_and_without() {
        for parts in [
            vec![],
            ["lottie", "user-qml", "xml"].map(str::to_owned).to_vec(),
        ] {
            let text = manifest("ab", &plan::modules(&parts));
            let read: serde_json::Value = serde_json::from_str(&text).unwrap();
            assert_eq!(read["set"], "ab");
            assert_eq!(read["modules"].as_array().unwrap().len(), parts.len());
            if !parts.is_empty() {
                assert_eq!(read["modules"][0]["uris"][0], "Qt.labs.lottieqt");
                assert_eq!(read["modules"][0]["uris"][1], "Ljos.Lottie");
                assert_eq!(read["modules"][1]["provides"][0], "compiler");
                assert_eq!(read["modules"][2]["types"][0], "Ljos.Models.XmlListModel");
            }
        }
    }

    #[test]
    fn the_manifest_says_what_a_library_needs() {
        let text = manifest(
            "ab",
            &plan::modules(&["webrtc", "media"].map(str::to_owned)),
        );
        let read: serde_json::Value = serde_json::from_str(&text).unwrap();
        assert_eq!(read["modules"][0]["needs"], serde_json::json!(["media"]));
        assert_eq!(read["modules"][1]["needs"], serde_json::json!([]));
    }

    #[test]
    fn a_library_nothing_can_read_does_not_end_the_search() {
        let dir = tempfile::tempdir().unwrap();
        let files = ["libljos_lottie_module-1.so", "libljos_lottie_module-2.so"];
        for file in files {
            std::fs::write(dir.path().join(file), "half a library").unwrap();
        }
        let modules = plan::modules(&["lottie".to_owned()]);
        let sources = Sources {
            built: dir.path(),
            program: "app",
            deps: dir.path().to_owned(),
            std: dir.path().to_owned(),
            modules: &modules,
            chromium: None,
        };
        let refused = sources
            .module(modules[0], "libljos_dylib.so", "ab")
            .unwrap_err()
            .to_string();
        for file in files {
            assert!(refused.contains(&format!("{file} (")), "{refused}");
        }
    }

    #[test]
    fn only_a_set_is_replaced() {
        let dir = tempfile::tempdir().unwrap();
        let out = dir.path().join("app");
        make_room(&out).unwrap();
        std::fs::write(out.join("lib/old.so"), "").unwrap();
        make_room(&out).unwrap();
        assert!(!out.join("lib/old.so").exists());
        std::fs::write(out.join("notes.txt"), "").unwrap();
        let refused = make_room(&out).unwrap_err().to_string();
        assert!(refused.contains("holds notes.txt"), "{refused}");
        assert!(out.join("lib/ljos").is_dir());
    }

    #[test]
    fn another_machines_files_are_stripped_by_its_own_tools_first() {
        assert_eq!(
            strippers(Some("aarch64-unknown-linux-gnu")),
            [
                "aarch64-unknown-linux-gnu-strip",
                "aarch64-linux-gnu-strip",
                "llvm-strip",
                "strip"
            ]
        );
        assert_eq!(strippers(None), ["strip", "llvm-strip"]);
    }
}
