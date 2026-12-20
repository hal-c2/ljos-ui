//! TypeScript reads the declarations of Ljós's API without an error, for
//! each set of modules a file imports: what `ljos types --dts` writes and
//! what every check of a file reads beside it. A declaration TypeScript
//! rejects is an error in every file checked against it, which the check
//! reports as one outside the file (#1508: TypeScript 7 rejected
//! `Application.arguments`, a name a strict script may not declare).
//!
//! Without a TypeScript (`LJOS_TSC`, or `deno` on the `PATH`) it is
//! skipped, except on CI, which installs one (scripts/ci-tsc-install.sh):
//! there a skip would pass what it is there to catch.

use ljos_compiler::ts::{self, Api, Checker, Layout, dts};

/// The sets of modules a file of Ljós's API imports: each one alone with
/// `Ljos.Ui`, which every file imports, and all of them.
fn imports() -> Vec<Vec<&'static str>> {
    let mut sets: Vec<Vec<&str>> = dts::MODULES
        .iter()
        .map(|uri| {
            let mut set = vec![dts::API];
            if *uri != dts::API {
                set.push(*uri);
            }
            set
        })
        .collect();
    sets.push(dts::MODULES.to_vec());
    sets
}

#[test]
fn typescript_reads_the_declarations_of_each_import_without_an_error() {
    let Some(checker) = Checker::find() else {
        assert!(
            std::env::var_os("CI").is_none(),
            "no TypeScript on CI: set LJOS_TSC (scripts/ci-tsc-install.sh) or put deno on the PATH"
        );
        println!("SKIPPED: no tsc (set LJOS_TSC, or put deno on the PATH)");
        return;
    };
    let mut wrong = Vec::new();
    for set in imports() {
        let api = Api::of_all(&set).expect("Ljós's modules are in the table");
        let dir = tempfile::Builder::new()
            .prefix("ljos-dts-")
            .tempdir()
            .expect("a directory");
        std::fs::write(dir.path().join("ljos.d.ts"), api.declarations()).expect("written");
        std::fs::write(dir.path().join(ts::tsc::CORE_FILE), dts::core_module()).expect("written");
        let said = checker
            .check(dir.path(), &["ljos.d.ts".to_owned()], &Layout::default())
            .unwrap_or_else(|e| panic!("TypeScript ran on {set:?}'s declarations: {e}"));
        wrong.extend(said.iter().map(|s| {
            format!(
                "{set:?}: {}:{}:{}: {} [{}]",
                s.file, s.line, s.column, s.message, s.code
            )
        }));
    }
    assert!(
        wrong.is_empty(),
        "TypeScript rejects the declarations:\n{}",
        wrong.join("\n")
    );
}
