//! When cargo runs this crate's build script again. Most of the toolkit is
//! built on this crate, so a script that is never up to date builds all of it
//! again each time: `mise run fuzz:qt` did, once per area, wherever no table
//! of Qt's types had been generated (#1898).

use std::{
    fs::{self, File},
    path::{Path, PathBuf},
    process::Command,
    time::{Duration, SystemTime},
};

/// A package of its own with this crate's build script and nothing else.
struct Package(PathBuf);

/// What a build of the package did.
#[derive(Debug, PartialEq)]
struct Built {
    /// Nothing had to be built.
    fresh: bool,
    /// The build script found a table.
    table: bool,
}

const NO_TABLE: Built = Built {
    fresh: false,
    table: false,
};
const TABLE: Built = Built {
    fresh: false,
    table: true,
};

impl Package {
    fn new(name: &str) -> Self {
        // The target directory may be shared by checkouts that test at once.
        let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
            .join(format!("qt_types-{name}-{}", std::process::id()));
        fs::create_dir_all(dir.join("src")).unwrap();
        fs::copy(
            Path::new(env!("CARGO_MANIFEST_DIR")).join("build.rs"),
            dir.join("build.rs"),
        )
        .unwrap();
        fs::write(
            dir.join("Cargo.toml"),
            "[package]\nname = \"scratch\"\nedition = \"2024\"\n\n[workspace]\n",
        )
        .unwrap();
        fs::write(dir.join("src/lib.rs"), "").unwrap();
        Self(dir)
    }

    fn table(&self) -> PathBuf {
        self.0.join("src/types.txt")
    }

    fn build(&self, qt_types: Option<&Path>) -> Built {
        let mut cargo = Command::new(env!("CARGO"));
        cargo
            .current_dir(&self.0)
            .args(["build", "--offline", "--message-format=json"])
            .arg("--target-dir")
            .arg(self.0.join("target"))
            .env_remove("LJOS_QT_TYPES")
            // The checkout's own, which writes down whose each build is.
            .env_remove("RUSTC_WORKSPACE_WRAPPER")
            .env_remove("CARGO_BUILD_RUSTC_WORKSPACE_WRAPPER");
        if let Some(path) = qt_types {
            cargo.env("LJOS_QT_TYPES", path);
        }
        let out = cargo.output().expect("cargo runs");
        assert!(
            out.status.success(),
            "cargo build failed: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        let messages = String::from_utf8(out.stdout).expect("cargo prints text");
        let of = |reason: &str| {
            let reason = format!("\"reason\":\"{reason}\"");
            messages.lines().filter(move |line| line.contains(&reason))
        };
        assert_eq!(of("build-script-executed").count(), 1, "{messages}");
        assert!(of("compiler-artifact").count() > 0, "{messages}");
        Built {
            fresh: of("compiler-artifact").all(|line| line.contains("\"fresh\":true")),
            table: of("build-script-executed").all(|line| line.contains("qt_types_table")),
        }
    }
}

impl Drop for Package {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn fresh(built: Built) -> Built {
    Built {
        fresh: true,
        ..built
    }
}

#[test]
fn a_checkout_without_a_table_is_built_once_and_notices_one() {
    let package = Package::new("none");
    assert_eq!(package.build(None), NO_TABLE);
    assert_eq!(package.build(None), fresh(NO_TABLE));

    // Copied from elsewhere with its date: only the directory is newer.
    fs::write(package.table(), "module QtQml 2.15\n").unwrap();
    File::options()
        .write(true)
        .open(package.table())
        .and_then(|file| file.set_modified(SystemTime::now() - Duration::from_secs(86_400)))
        .unwrap();
    assert_eq!(package.build(None), TABLE);
    assert_eq!(package.build(None), fresh(TABLE));

    fs::remove_file(package.table()).unwrap();
    assert_eq!(package.build(None), NO_TABLE);
    assert_eq!(package.build(None), fresh(NO_TABLE));
}

#[test]
fn a_table_the_caller_names_is_noticed_when_it_appears() {
    let package = Package::new("named");
    let table = package.0.join("elsewhere.txt");
    assert_eq!(package.build(Some(&table)), NO_TABLE);
    fs::write(&table, "module QtQml 2.15\n").unwrap();
    assert_eq!(package.build(Some(&table)), TABLE);
    assert_eq!(package.build(Some(&table)), fresh(TABLE));
}
