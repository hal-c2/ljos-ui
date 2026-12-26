//! A scenario whose files are compiled ahead of time: the code is in
//! `aot/`, written by running the scenario with `LJOS_AOT_FIXTURES=write`
//! from the files exactly as the engine loads them. It is written into the
//! checkout the run is started in, whichever one the runner was built from.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use super::{Live, failed, key_of, qmldir_of};
use crate::backend::Result;

/// The variable that has a run write the code of the files it compiles
/// ahead of time.
const WRITE_VAR: &str = "LJOS_AOT_FIXTURES";

const RUNTIME: &str = "ljos_engine::aot";

pub(super) use super::aot::COMPILED;

fn writing() -> bool {
    std::env::var(WRITE_VAR).is_ok_and(|v| v == "write")
}

/// Where the code is, from the checkout's root.
const DIR: &str = "crates/ljos_bdd/src/backend/ljos/aot";

fn dir() -> Result<PathBuf> {
    let checkout = crate::checkout::to_write(&format!("what {WRITE_VAR}=write writes"));
    Ok(checkout.map_err(failed)?.join(DIR))
}

fn hex(key: &[u8; 32]) -> String {
    key[..12].iter().fold(String::new(), |mut s, b| {
        let _ = write!(s, "{b:02x}");
        s
    })
}

impl Live {
    /// After the files `names` are given: each has its compiled code, or
    /// with `LJOS_AOT_FIXTURES=write` has it written.
    pub(super) fn compiled_ahead(&self, names: &[&str]) -> Result<()> {
        let source = self
            .engine
            .component_source()
            .ok_or_else(|| failed("no files are given"))?;
        let mut missing = Vec::new();
        for name in names {
            if qmldir_of(name).is_some() || ljos_ir::files::split(name).is_none() {
                continue;
            }
            let Some(file) = source.load(key_of(name)) else {
                continue;
            };
            let key = ljos_ir::aot::content_key(&file);
            if writing() {
                write(&file, key, &super::oracle())?;
            } else if !COMPILED.iter().any(|f| f.content == key) {
                missing.push(*name);
            }
        }
        if missing.is_empty() {
            return Ok(());
        }
        // The key is the file's IR as the build's table of types reads it:
        // naming the table tells code never written for a file apart from a
        // file whose IR the table changes, which the other build finds code for.
        let table = if qt_types::has_qt_table() {
            "Qt's type table"
        } else {
            "no Qt type table (LJOS_QT_TYPES=none)"
        };
        Err(failed(format!(
            "no code was compiled ahead of time from {} as this scenario gives it, \
             compiled against {table}: run the scenario with {WRITE_VAR}=write to \
             write it, then again. If the other build finds code for it in these same \
             fixtures, the file's IR depends on the table, which it must not",
            missing.join(", ")
        )))
    }
}

fn write(
    file: &ljos_ir::CompiledFile,
    key: [u8; 32],
    oracle: &impl ljos_front::TypeOracle,
) -> Result<()> {
    let generated = ljos_compiler::aot::generate(file, oracle, RUNTIME);
    let dir = dir()?;
    let path = dir.join(format!("k{}.rs", hex(&key)));
    std::fs::write(&path, &generated.rust)
        .map_err(|e| failed(format!("cannot write {}: {e}", path.display())))?;
    index(&dir)
}

/// Writes `mod.rs` again for the files the directory has: scenarios run
/// on several threads, and each writes the whole of it.
fn index(dir: &Path) -> Result<()> {
    let mut modules: Vec<String> = std::fs::read_dir(dir)
        .map_err(|e| failed(format!("cannot read {}: {e}", dir.display())))?
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().into_string().ok()?;
            let module = name.strip_suffix(".rs")?;
            (module.starts_with('k')).then(|| module.to_owned())
        })
        .collect();
    modules.sort();
    let mut out = String::from(
        "//! Code compiled ahead of time from the QML of the scenarios that say\n\
         //! \"Given the files are compiled ahead of time\". Running those with\n\
         //! `LJOS_AOT_FIXTURES=write` writes it; it is matched to a file by the\n\
         //! file's content, so code no scenario's file is any more is never run.\n\
         //! Generated: do not edit.\n\n",
    );
    for m in &modules {
        let _ = writeln!(
            out,
            "#[allow(\n    unused_mut,\n    unused_variables,\n    unused_assignments,\n    \
             unreachable_code,\n    unused_labels,\n    dead_code,\n    unused_parens,\n    unused_braces,\n    \
             clippy::all,\n    clippy::pedantic\n)]\nmod {m};"
        );
    }
    out.push_str("\npub(in crate::backend) static COMPILED: &[&ljos_engine::aot::File] = &[");
    if !modules.is_empty() {
        out.push('\n');
    }
    for m in &modules {
        let _ = writeln!(out, "    &{m}::FILE,");
    }
    out.push_str("];\n");
    let tmp = dir.join(format!("mod.rs.{}", std::process::id()));
    std::fs::write(&tmp, out).map_err(|e| failed(format!("cannot write the index: {e}")))?;
    std::fs::rename(&tmp, dir.join("mod.rs"))
        .map_err(|e| failed(format!("cannot write the index: {e}")))
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::path::Path;

    use super::{DIR, WRITE_VAR};
    use crate::backend::{Backend as _, QmlFile, ljos::LjosBackend};

    /// Set in the process the test starts in the other checkout.
    const CHILD_VAR: &str = "LJOS_BDD_TEST_WRITES_FIXTURES";

    fn code_in(checkout: &Path) -> BTreeMap<String, Vec<u8>> {
        std::fs::read_dir(checkout.join(DIR))
            .unwrap()
            .map(|e| {
                let e = e.unwrap();
                let name = e.file_name().into_string().unwrap();
                (name, std::fs::read(e.path()).unwrap())
            })
            .collect()
    }

    /// The runner a sibling worktree built writes into the checkout it is
    /// started in, and leaves the one it was built from as it was: that
    /// one is somebody else's work.
    #[test]
    fn code_is_written_into_the_checkout_the_run_is_started_in() {
        if std::env::var_os(CHILD_VAR).is_some() {
            let mut b = LjosBackend::new();
            b.as_environment()
                .unwrap()
                .compiled_ahead_of_time()
                .unwrap();
            let file = QmlFile {
                name: "Main.qml".into(),
                // Of no scenario's, so its code can be in no checkout yet.
                source: "import QtQuick\nItem { property int startedElsewhere: width + 1980 }\n"
                    .into(),
            };
            b.load(&[file], "Main.qml").unwrap();
            return;
        }
        let built_from = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let before = code_in(&built_from);
        let started_in = crate::checkout::stand_in();
        let package = started_in.path().join("crates/ljos_bdd");
        std::fs::create_dir_all(started_in.path().join(DIR)).unwrap();
        let out = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "backend::ljos::compiled::tests::code_is_written_into_the_checkout_the_run_is_started_in",
                "--nocapture",
                "--test-threads=1",
            ])
            .current_dir(package)
            .env(CHILD_VAR, "1")
            .env(WRITE_VAR, "write")
            .output()
            .expect("run the child");
        let said = format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        assert!(out.status.success(), "{said}");
        // `--exact` with a name no test has runs nothing, and passes.
        assert!(said.contains("1 passed"), "{said}");

        let written: Vec<String> = code_in(started_in.path()).into_keys().collect();
        let [code, index] = &written[..] else {
            panic!("not one file's code and the index: {written:?}\n{said}");
        };
        assert!(code.starts_with('k') && code.ends_with(".rs"), "{code}");
        assert_eq!(index, "mod.rs");
        let after = code_in(&built_from);
        let names = |m: &BTreeMap<String, Vec<u8>>| m.keys().cloned().collect::<Vec<_>>();
        assert_eq!(names(&after), names(&before));
        assert!(
            after == before,
            "the code of the checkout built from changed"
        );
    }
}
