//! Chromium in a set: libcef with the files it reads, and the helper it
//! starts its processes from, all in `lib/cef/`. The build of the `cef`
//! crate fetches it and names its directory to cargo; the web engine's
//! library finds it there when it is loaded
//! (`crates/ljos_webengine_module/build.rs`).

use std::path::{Path, PathBuf};

use anyhow::Context as _;

use super::set::File;

/// Where a set has it.
pub const DIR: &str = "lib/cef";

/// The helper as cargo builds it for a set, and as the web engine looks
/// for it.
const BUILT_HELPER: &str = "ljos-webengine-set-helper";
pub const HELPER: &str = "lib/cef/ljos-webengine-helper";

/// What cargo said of Chromium while it built a set.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Chromium {
    distribution: Option<PathBuf>,
    helper: Option<PathBuf>,
}

impl Chromium {
    pub fn take(&mut self, message: &serde_json::Value) {
        let words = |key: &str| {
            let list = message[key].as_array().into_iter().flatten();
            list.filter_map(serde_json::Value::as_str)
        };
        if message["reason"] == "build-script-executed"
            && words("linked_libs").any(|lib| lib == "dylib=cef")
        {
            self.distribution = words("linked_paths")
                .map(|path| PathBuf::from(path.strip_prefix("native=").unwrap_or(path)))
                .find(|dir| dir.join("libcef.so").is_file());
        }
        if message["reason"] == "compiler-artifact" && message["target"]["name"] == BUILT_HELPER {
            self.helper = message["executable"].as_str().map(PathBuf::from);
        }
    }

    /// The files of a set that shows web pages.
    pub fn files(&self) -> anyhow::Result<Vec<File>> {
        let distribution = self
            .distribution
            .as_deref()
            .context("cargo named no directory with libcef.so, which the web engine loads")?;
        let helper = self
            .helper
            .clone()
            .with_context(|| format!("cargo built no {BUILT_HELPER}"))?;
        let mut files = vec![File {
            into: HELPER.to_owned(),
            from: helper,
            code: true,
        }];
        for (dir, below) in [
            (distribution.to_owned(), ""),
            (distribution.join("locales"), "locales/"),
        ] {
            for name in names_in(&dir)? {
                if below.is_empty() && ships(&name) || name.ends_with(".pak") {
                    files.push(File {
                        into: format!("{DIR}/{below}{name}"),
                        from: dir.join(&name),
                        code: is_library(&name),
                    });
                }
            }
        }
        Ok(files)
    }
}

fn names_in(dir: &Path) -> anyhow::Result<Vec<String>> {
    let mut names = Vec::new();
    for entry in std::fs::read_dir(dir).with_context(|| format!("cannot read {}", dir.display()))? {
        let entry = entry?;
        if entry.file_type()?.is_file() {
            names.push(entry.file_name().to_string_lossy().into_owned());
        }
    }
    names.sort();
    Ok(names)
}

fn is_library(name: &str) -> bool {
    name.ends_with(".so") || name.contains(".so.")
}

/// Whether Chromium reads `name` as it runs, or its licences ask for it.
/// The rest is for building against it, and `chrome-sandbox`, which the
/// web engine does not use (`no_sandbox`).
fn ships(name: &str) -> bool {
    is_library(name)
        || [".pak", ".dat", ".bin"]
            .iter()
            .any(|end| name.ends_with(end))
        || ["vk_swiftshader_icd.json", "CREDITS.html", "LICENSE.txt"].contains(&name)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn a_set_has_what_chromium_reads_and_not_what_builds_against_it() {
        let dir = tempfile::tempdir().unwrap();
        let cef = dir.path();
        for sub in ["locales", "include"] {
            std::fs::create_dir(cef.join(sub)).unwrap();
        }
        for name in [
            "libcef.so",
            "libvulkan.so.1",
            "resources.pak",
            "icudtl.dat",
            "v8_context_snapshot.bin",
            "vk_swiftshader_icd.json",
            "CREDITS.html",
            "archive.json",
            "CMakeLists.txt",
            "chrome-sandbox",
            "locales/de.pak",
            "locales/de.pak.info",
            "include/cef_app.h",
        ] {
            std::fs::write(cef.join(name), "x").unwrap();
        }
        let mut chromium = Chromium::default();
        assert!(chromium.files().is_err());
        for message in [
            json!({ "reason": "build-script-executed", "linked_libs": ["static=opus"], "linked_paths": ["native=/elsewhere"] }),
            json!({ "reason": "build-script-executed", "linked_libs": ["dylib=cef"], "linked_paths": ["native=/wrapper", format!("native={}", cef.display())] }),
            json!({ "reason": "compiler-artifact", "target": { "name": "ljos-webengine-set-helper" }, "executable": "/t/helper" }),
        ] {
            chromium.take(&message);
        }
        let files = chromium.files().unwrap();
        let laid: Vec<(&str, bool)> = files.iter().map(|f| (f.into.as_str(), f.code)).collect();
        assert_eq!(
            laid,
            [
                ("lib/cef/ljos-webengine-helper", true),
                ("lib/cef/CREDITS.html", false),
                ("lib/cef/icudtl.dat", false),
                ("lib/cef/libcef.so", true),
                ("lib/cef/libvulkan.so.1", true),
                ("lib/cef/resources.pak", false),
                ("lib/cef/v8_context_snapshot.bin", false),
                ("lib/cef/vk_swiftshader_icd.json", false),
                ("lib/cef/locales/de.pak", false),
            ]
        );
    }
}
