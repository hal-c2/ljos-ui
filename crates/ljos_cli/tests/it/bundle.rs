//! `ljos bundle` with a Rust that builds nothing: what it asks cargo for,
//! where, and with which variables, which no dry run shows. The last test
//! has cargo fetch a toolkit and build a program with it, and reads the
//! revision from what cargo checked out.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const HOST: &str = "x86_64-unknown-linux-gnu";
const BOARD: &str = "aarch64-unknown-linux-gnu";

/// Notes where it ran, its words and the variables that matter, and makes
/// the program where cargo would for the machine it is told.
const CARGO: &str = r#"#!/bin/sh
case " $* " in
  *" metadata "*)
    echo '{"build_directory":"'"${METADATA_SAYS:-$BENCH/built}"'"}'
    exit 0 ;;
esac
{
  echo "cargo $*"
  echo "in $(pwd -P)"
  env | grep -aE '^((HOST_|TARGET_)?PKG_CONFIG|RUSTFLAGS=|CARGO_BUILD_BUILD_DIR=|CARGO_TARGET_|CARGO_PROFILE_|LJOS_APP_)' | sort
} >>"$BENCH/notes"
target="${CARGO_BUILD_TARGET:-$SETTINGS_TARGET}" into='' was=''
for word in "$@"; do
  [ "$was" != --target ] || target="$word"
  [ "$was" != --target-dir ] || into="$word"
  was="$word"
done
# The line a dry run prints leaves the place to cargo.
[ -n "$into" ] || exit 0
made="$into/${target:+$target/}small"
mkdir -p "$made"
program=packed-app
case " $* " in *" ljos_example_packed_panel "*) program=packed-panel ;; esac
printf built >"$made/$program"
echo '{"reason":"compiler-artifact","target":{"name":"'$program'"},"executable":"'"$made/$program"'"}'
"#;

const RUSTC: &str = "#!/bin/sh\n\
    [ \"$1\" != -vV ] || echo 'host: x86_64-unknown-linux-gnu'\n\
    [ \"$1\" != --version ] || echo 'rustc 1.0.0'\n\
    [ \"$2\" != target-libdir ] || echo \"$BENCH/std/$4\"\n";

/// Stands for `scripts/size_report.py`, which strips the program.
const PYTHON: &str = r#"#!/bin/sh
echo "report $*" >>"$BENCH/notes"
was=''
for word in "$@"; do
  [ "$was" != --stripped ] || printf stripped >"$word"
  was="$word"
done
"#;

struct Bench {
    dir: tempfile::TempDir,
}

impl Bench {
    fn new() -> Self {
        let bench = Self {
            dir: tempfile::tempdir().unwrap(),
        };
        for (tool, script) in [
            ("cargo", CARGO),
            ("rustc", RUSTC),
            ("python3", PYTHON),
            ("board-cc", "#!/bin/sh\n"),
        ] {
            bench.tool(tool, script);
        }
        bench.write("toolkit/examples/packed-app/Cargo.toml", "");
        bench.write("sysroot/pc/fontconfig.pc", "");
        for triple in [HOST, BOARD] {
            bench.write(&format!("std/{triple}/libstd.rlib"), "");
        }
        bench.write("app/Main.ljos", "import Ljos.Ui\n\nItem {}\n");
        bench
    }

    fn root(&self) -> PathBuf {
        self.dir.path().canonicalize().unwrap()
    }

    fn at(&self, path: &str) -> PathBuf {
        self.root().join(path)
    }

    /// The user's cache, which a Mac has at a place of its own below the
    /// home directory.
    fn cache(&self) -> PathBuf {
        self.at(if cfg!(target_os = "macos") {
            "person/Library/Caches"
        } else {
            "person/.cache"
        })
    }

    fn write(&self, path: &str, text: &str) {
        let file = self.at(path);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, text).unwrap();
    }

    fn tool(&self, name: &str, script: &str) {
        use std::os::unix::fs::PermissionsExt as _;
        let path = format!("bin/{name}");
        self.write(&path, script);
        std::fs::set_permissions(self.at(&path), std::fs::Permissions::from_mode(0o755)).unwrap();
    }

    /// `ljos bundle` in the application's directory, with nothing the
    /// caller's shell or `cargo test` says of a build.
    fn command(&self) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_ljos"));
        command
            .arg("bundle")
            .current_dir(self.at("app"))
            .env("HOME", self.at("person"))
            .env("XDG_CACHE_HOME", self.cache());
        for (name, _) in std::env::vars_os() {
            let text = name.to_string_lossy();
            if text.contains("PKG_CONFIG")
                || text.contains("RUSTFLAGS")
                || text.starts_with("CARGO")
                || text.starts_with("RUSTC")
                || text.starts_with("LJOS_BUNDLE")
                || text.starts_with("LJOS_TOOLKIT")
            {
                command.env_remove(name);
            }
        }
        command
    }

    fn bundle(&self, words: &[&str], variables: &[(&str, &str)]) -> Output {
        let path = std::env::var("PATH").unwrap_or_default();
        self.write("notes", "");
        self.command()
            .arg("--toolkit")
            .arg(self.at("toolkit"))
            .args(words)
            .env("PATH", format!("{}:{path}", self.at("bin").display()))
            .env("BENCH", self.root())
            .env("SETTINGS_TARGET", "")
            // Not the settings of whoever runs the tests.
            .env("CARGO_HOME", self.at("cargo"))
            .env(
                "CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER",
                self.at("bin/board-cc"),
            )
            .env(
                "CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_LINKER",
                self.at("bin/board-cc"),
            )
            .envs(variables.iter().copied())
            .output()
            .unwrap()
    }

    /// Cargo's settings of `dir`, where `variable` is the stand-in's for
    /// them.
    fn settings(&self, dir: &str, (variable, triple): (&str, &str)) {
        let text = if variable == "SETTINGS_TARGET" && !triple.is_empty() {
            format!("[build]\ntarget = \"{triple}\"\n")
        } else {
            String::new()
        };
        self.write(&format!("{dir}/.cargo/config.toml"), &text);
    }

    fn notes(&self) -> String {
        std::fs::read_to_string(self.at("notes")).unwrap()
    }
}

fn said(output: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    )
}

#[track_caller]
fn passed(output: &Output) -> String {
    let said = said(output);
    assert!(output.status.success(), "{said}");
    said
}

#[test]
fn a_program_goes_below_the_applications_target_directory() {
    let bench = Bench::new();
    let said = passed(&bench.bundle(&[], &[]));
    let work = bench.at("app/target/bundle");
    let program = work.join("app");
    assert_eq!(std::fs::read_to_string(&program).unwrap(), "built");
    assert!(
        said.contains(&format!("{}: 5 bytes (small profile", program.display())),
        "{said}"
    );
    // The run's own directory is gone with the run.
    let left: Vec<_> = std::fs::read_dir(&work)
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .collect();
    assert_eq!(left, ["app"]);

    let notes = bench.notes();
    for line in [
        // A checkout is built in as its developer builds it.
        format!("in {}", bench.at("toolkit").display()),
        format!("CARGO_BUILD_BUILD_DIR={}", bench.at("built").display()),
        format!("LJOS_APP_DIR={}", bench.at("app").display()),
        "LJOS_APP_ROOT=Main".to_owned(),
    ] {
        assert!(notes.lines().any(|noted| noted == line), "{line}\n{notes}");
    }
    assert!(notes.contains("\nLJOS_APP_FILES="), "{notes}");
}

/// A directory's name is bytes, which need not be text.
#[test]
fn the_applications_directory_is_named_as_it_is() {
    use std::os::unix::ffi::OsStrExt as _;
    let bench = Bench::new();
    let named = bench.root().join(std::ffi::OsStr::from_bytes(b"app-\xff"));
    std::fs::rename(bench.at("app"), &named).unwrap();
    std::os::unix::fs::symlink(&named, bench.at("app")).unwrap();
    let out = bench.at("out");
    passed(&bench.bundle(&[], &[("LJOS_BUNDLE_DIR", out.to_str().unwrap())]));
    let notes = std::fs::read(bench.at("notes")).unwrap();
    let line = [b"LJOS_APP_DIR=", named.as_os_str().as_bytes()].concat();
    assert!(
        notes
            .split(|&byte| byte == b'\n')
            .any(|noted| noted == line),
        "{}",
        String::from_utf8_lossy(&notes)
    );
}

/// The profile the help and the guide name for trying a program: the one
/// that ships, without the pass over the whole program at every build.
#[test]
fn a_program_to_try_is_the_one_that_ships_without_lto() {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../Cargo.toml");
    let manifest: toml::Table = std::fs::read_to_string(manifest).unwrap().parse().unwrap();
    let trial = manifest["profile"]["trial"].as_table().unwrap();
    assert_eq!(trial["inherits"].as_str(), Some("small"));
    assert_eq!(trial["lto"].as_str(), Some("off"));
    assert_eq!(trial.len(), 2, "{trial:?}");
}

#[test]
fn a_build_for_size_names_the_profile_to_try_a_program_with() {
    let bench = Bench::new();
    let named = "--profile trial";
    for (words, says) in [
        (&[][..], true),
        (&["--profile", "small"], true),
        (&["--profile", "trial"], false),
        // What is weighed is the program that ships.
        (&["--report"], false),
    ] {
        let said = passed(&bench.bundle(words, &[]));
        assert_eq!(said.contains(named), says, "{words:?}: {said}");
    }
}

/// Cargo runs elsewhere, and would read a relative path from there.
#[test]
fn where_the_work_goes_may_be_named_from_here() {
    let bench = Bench::new();
    passed(&bench.bundle(&[], &[("LJOS_BUNDLE_DIR", "out")]));
    let program = bench.at("app/out/app");
    assert_eq!(std::fs::read_to_string(program).unwrap(), "built");
}

/// A CMakeLists names files to keep, and a program built from it carries
/// them: also one of a directory that is not looked in.
#[test]
fn a_program_is_built_again_when_a_file_it_was_told_to_keep_changes() {
    let bench = Bench::new();
    bench.write(
        "app/CMakeLists.txt",
        "qt_add_executable(app main.cpp)\n\
         qt_add_resources(app data PREFIX /data FILES .assets/data.csv)\n",
    );
    let key = |data: &str| {
        bench.write("app/.assets/data.csv", data);
        passed(&bench.bundle(&[], &[]));
        let notes = bench.notes();
        let line = notes
            .lines()
            .find(|line| line.starts_with("LJOS_APP_FILES="));
        line.unwrap_or_else(|| panic!("no key: {notes}")).to_owned()
    };
    let one = key("1");
    assert_ne!(one, key("2"));
    assert_eq!(one, key("1"));
}

/// A tree cargo keeps is shared by everything that names its revision:
/// nothing is built in it, and its lock file is not written. What is
/// compiled of it is kept once for every tier: cargo tells units of
/// another target, profile or feature apart itself.
#[test]
fn a_toolkit_cargo_keeps_is_not_built_in() {
    let plain: &[&str] = &[];
    for words in [plain, &["--tier", "panel"]] {
        let bench = Bench::new();
        bench.write("toolkit/.cargo-ok", "");
        let toolkit = bench.at("toolkit");
        let own = toolkit.join("target");
        passed(&bench.bundle(words, &[("METADATA_SAYS", own.to_str().unwrap())]));
        let notes = bench.notes();
        assert!(
            notes.contains(&format!(
                "cargo build --manifest-path {} --locked ",
                toolkit.join("Cargo.toml").display()
            )),
            "{notes}"
        );
        let kept = bench.cache().join("ljos/bundle/toolkit");
        for line in [
            format!("in {}", bench.at("app").display()),
            format!("CARGO_BUILD_BUILD_DIR={}", kept.display()),
        ] {
            assert!(notes.lines().any(|noted| noted == line), "{line}\n{notes}");
        }
        // The mark a build leaves that had its turn there.
        assert!(kept.join(".ljos-bundle").is_file(), "{words:?}");
    }
}

/// Build scripts run on this machine and read the plain names.
#[test]
fn a_boards_libraries_are_given_under_the_boards_name() {
    let bench = Bench::new();
    let sysroot = bench.at("sysroot");
    let sysroot = sysroot.to_str().unwrap();
    let libraries = format!("{sysroot}/pc");
    let set = [
        ("PKG_CONFIG_SYSROOT_DIR", sysroot),
        ("PKG_CONFIG_PATH", libraries.as_str()),
        ("RUSTFLAGS", "-C target-cpu=cortex-a53"),
    ];
    for (words, more) in [
        (vec!["--target", BOARD], None),
        (vec![], Some(("CARGO_BUILD_TARGET", BOARD))),
    ] {
        let variables: Vec<_> = set.into_iter().chain(more).collect();
        let said = passed(&bench.bundle(&words, &variables));
        let notes = bench.notes();
        for line in [
            format!("PKG_CONFIG_PATH_aarch64_unknown_linux_gnu={libraries}"),
            format!("PKG_CONFIG_SYSROOT_DIR_aarch64_unknown_linux_gnu={sysroot}"),
            "RUSTFLAGS=-C target-cpu=cortex-a53".to_owned(),
        ] {
            assert!(notes.lines().any(|noted| noted == line), "{line}\n{notes}");
        }
        for plain in ["PKG_CONFIG_PATH=", "PKG_CONFIG_SYSROOT_DIR="] {
            assert!(!notes.contains(&format!("\n{plain}")), "{notes}");
        }
        assert!(said.contains(&format!("small profile, {BOARD}")), "{said}");
    }
}

/// zig links where nobody named a linker, and not for this machine, whose
/// libraries it does not find.
#[test]
fn a_linker_the_author_named_is_the_one_that_links() {
    let bench = Bench::new();
    bench.tool("zig", "#!/bin/sh\n");
    let sysroot = bench.at("sysroot");
    let variables = [
        ("PKG_CONFIG_SYSROOT_DIR", sysroot.to_str().unwrap()),
        ("CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER", ""),
        ("CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_LINKER", ""),
    ];
    let linker = |triple: &str| {
        passed(&bench.bundle(&["--target", triple], &variables));
        let name = triple.replace('-', "_").to_uppercase();
        let notes = bench.notes();
        let set = notes
            .lines()
            .find_map(|line| line.strip_prefix(&format!("CARGO_TARGET_{name}_LINKER=")));
        set.unwrap_or_default().to_owned()
    };
    assert_eq!(linker(HOST), "");
    let zig = bench.at(&format!("app/target/bundle/.zig/{BOARD}/cc"));
    assert_eq!(linker(BOARD), zig.to_str().unwrap());
    // What cargo takes from its settings nobody sets over them.
    bench.write(
        "toolkit/.cargo/config.toml",
        &format!("[target.{BOARD}]\nlinker = \"board-cc\"\n"),
    );
    assert_eq!(linker(BOARD), "");
}

/// rustc names the start files it ships for a musl target, and zig brings
/// its own: with both the program has two `_start`s.
#[test]
fn zig_is_handed_none_of_the_start_files_rust_ships() {
    let bench = Bench::new();
    let triple = "aarch64-unknown-linux-musl";
    bench.write(&format!("std/{triple}/libstd.rlib"), "");
    bench.tool("zig", "#!/bin/sh\necho \"$*\"\n");
    let words = ["--tier", "panel", "--target", triple];
    passed(&bench.bundle(&words, &[]));
    let path = std::env::var("PATH").unwrap_or_default();
    let linked = Command::new(bench.at(&format!("app/target/bundle/.zig/{triple}/cc")))
        .args([
            "--target=aarch64-unknown-linux-musl",
            "/std/self-contained/crt1.o",
        ])
        .args(["app.o", "-L", "/std/self-contained", "-lc", "-o", "app"])
        .env("PATH", format!("{}:{path}", bench.at("bin").display()))
        .output()
        .unwrap();
    assert_eq!(
        passed(&linked).trim(),
        "cc -target aarch64-linux-musl app.o -L /std/self-contained -lc -o app"
    );
}

#[test]
fn a_machine_rust_has_no_library_for_is_said_before_any_build() {
    let bench = Bench::new();
    std::fs::remove_dir_all(bench.at("std").join(BOARD)).unwrap();
    let refused = bench.bundle(&["--target", BOARD], &[]);
    let said = said(&refused);
    assert_eq!(refused.status.code(), Some(1), "{said}");
    assert!(
        said.contains(&format!("rustup target add {BOARD}")),
        "{said}"
    );
    assert_eq!(bench.notes(), "");
}

/// However cargo was told of the machine: a budget of one machine's
/// program is not held to another's, and another's tools read its files.
#[test]
fn a_report_names_the_machine_cargo_built_for() {
    let bench = Bench::new();
    let sysroot = bench.at("sysroot");
    let sysroot = ("PKG_CONFIG_SYSROOT_DIR", sysroot.to_str().unwrap());
    for (words, more, triple, cross) in [
        (vec![], ("SETTINGS_TARGET", ""), HOST, false),
        (vec!["--target", HOST], ("SETTINGS_TARGET", ""), HOST, false),
        (
            vec!["--target", BOARD],
            ("SETTINGS_TARGET", ""),
            BOARD,
            true,
        ),
        (vec![], ("CARGO_BUILD_TARGET", BOARD), BOARD, true),
        (vec![], ("SETTINGS_TARGET", BOARD), BOARD, true),
    ] {
        let words: Vec<_> = ["--report", "--js"].into_iter().chain(words).collect();
        bench.settings("toolkit", more);
        passed(&bench.bundle(&words, &[sysroot, more]));
        let notes = bench.notes();
        let reports: Vec<_> = notes
            .lines()
            .filter(|line| line.starts_with("report "))
            .collect();
        let [report] = reports.as_slice() else {
            panic!("not one report: {notes}");
        };
        assert!(report.contains(&format!("--target {triple} ")), "{report}");
        assert_eq!(report.contains(" --cross "), cross, "{report}");
    }
}

/// It links no text stack, so another machine's asks for no sysroot, and a
/// panic of it ends in its service manager, not in tables it carries.
#[test]
fn a_panels_program_is_built_with_no_sysroot_and_no_unwinding() {
    let bench = Bench::new();
    for (words, made_for) in [(vec![], HOST), (vec!["--target", BOARD], BOARD)] {
        let words: Vec<_> = ["--tier", "panel"].into_iter().chain(words).collect();
        let said = passed(&bench.bundle(&words, &[]));
        assert!(
            said.contains(&format!("5 bytes (small profile, {made_for}")),
            "{said}"
        );
        assert!(said.contains("no accessibility tree"), "{said}");
        let program = bench.at("app/target/bundle/app");
        assert_eq!(std::fs::read_to_string(&program).unwrap(), "built");
        let notes = bench.notes();
        for line in [
            "CARGO_PROFILE_SMALL_PANIC=abort".to_owned(),
            "LJOS_APP_ROOT=Main".to_owned(),
            format!("LJOS_APP_DIR={}", bench.at("app").display()),
        ] {
            assert!(notes.lines().any(|noted| noted == line), "{line}\n{notes}");
        }
        assert!(notes.contains(" --bin packed-panel "), "{notes}");
        assert!(notes.contains("\nLJOS_APP_FILES="), "{notes}");
    }
    // A program with a window unwinds: a handler's panic is not its end.
    passed(&bench.bundle(&["--tier", "app"], &[]));
    assert!(!bench.notes().contains("_PANIC="), "{}", bench.notes());
}

#[test]
fn a_report_of_a_panels_program_strips_it_itself() {
    let bench = Bench::new();
    passed(&bench.bundle(&["--tier", "panel", "--report"], &[]));
    let notes = bench.notes();
    assert!(notes.contains("CARGO_PROFILE_SMALL_STRIP=false"), "{notes}");
    assert!(notes.contains(" --name=app "), "{notes}");
    let out = bench.at("app/target/bundle/app");
    assert_eq!(std::fs::read_to_string(out).unwrap(), "stripped");
}

#[test]
fn a_panels_program_for_no_linux_is_refused_before_any_build() {
    let bench = Bench::new();
    let refused = bench.bundle(
        &["--tier", "panel"],
        &[("CARGO_BUILD_TARGET", "aarch64-apple-darwin")],
    );
    let said = said(&refused);
    assert_eq!(refused.status.code(), Some(1), "{said}");
    assert!(said.contains("aarch64-apple-darwin"), "{said}");
    assert_eq!(bench.notes(), "");
}

#[test]
fn a_report_of_a_program_without_the_js_engine_weighs_it_with_it_too() {
    let bench = Bench::new();
    let said = passed(&bench.bundle(&["--report"], &[]));
    let notes = bench.notes();
    let builds: Vec<_> = notes
        .lines()
        .filter(|line| line.starts_with("cargo build "))
        .map(|line| line.contains("--no-default-features"))
        .collect();
    assert_eq!(builds, [true, false], "{notes}");
    let out = bench.at("app/target/bundle/app");
    assert_eq!(std::fs::read_to_string(&out).unwrap(), "stripped");
    assert!(out.with_file_name("app.with-js").is_file());
    assert!(said.contains("leaving it out saves 0 bytes"), "{said}");
}

/// The report's own flags begin as such a name does.
#[test]
fn a_report_takes_a_name_that_begins_with_dashes() {
    let bench = Bench::new();
    std::fs::rename(bench.at("app"), bench.at("--app")).unwrap();
    std::os::unix::fs::symlink(bench.at("--app"), bench.at("app")).unwrap();
    passed(&bench.bundle(&["--report", "--js"], &[]));
    let notes = bench.notes();
    assert!(notes.contains(" --name=--app "), "{notes}");
}

/// `--target` sets `CARGO_BUILD_TARGET` aside, and a set names its machine.
#[test]
fn a_set_is_built_for_the_machine_cargo_build_target_names() {
    let bench = Bench::new();
    for (variables, triple) in [(vec![], HOST), (vec![("CARGO_BUILD_TARGET", BOARD)], BOARD)] {
        let said = passed(&bench.bundle(&["--dylib", "--dry"], &variables));
        assert!(said.contains(&format!(" --target {triple} ")), "{said}");
        assert_eq!(bench.notes(), "");
    }
}

/// The line a dry run prints is one to copy into a shell.
#[test]
fn a_shell_reads_back_the_flags_a_dry_run_prints() {
    let bench = Bench::new();
    let flags = "-C link-arg=-Wl,-rpath,'$ORIGIN'";
    let said = passed(&bench.bundle(&["--dylib", "--dry"], &[("RUSTFLAGS", flags)]));
    let line = said
        .lines()
        .find(|line| line.starts_with("RUSTFLAGS="))
        .unwrap_or_else(|| panic!("no flags: {said}"));
    let (set, _) = line.split_once(" LJOS_APP_DIR=").unwrap();
    let read = Command::new("sh")
        .args(["-c", &format!("{set}; printf %s \"$RUSTFLAGS\"")])
        .output()
        .unwrap();
    assert_eq!(
        String::from_utf8(read.stdout).unwrap(),
        format!("{flags} -C prefer-dynamic")
    );
}

/// A checkout is a workspace, and cargo finds it from where it runs.
#[test]
fn what_a_dry_run_prints_builds_from_anywhere() {
    let bench = Bench::new();
    std::fs::rename(bench.at("toolkit"), bench.at("tool kit")).unwrap();
    std::os::unix::fs::symlink(bench.at("tool kit"), bench.at("toolkit")).unwrap();
    let said = passed(&bench.bundle(&["--dry"], &[]));
    let lines: Vec<_> = said
        .lines()
        .skip_while(|line| !line.starts_with("cd "))
        .take(2)
        .collect();
    let path = std::env::var("PATH").unwrap_or_default();
    let ran = Command::new("sh")
        .args(["-ec", &lines.join("\n")])
        .current_dir(bench.root())
        .env("PATH", format!("{}:{path}", bench.at("bin").display()))
        .env("BENCH", bench.root())
        .output()
        .unwrap();
    passed(&ran);
    let notes = bench.notes();
    let place = format!("in {}", bench.at("tool kit").display());
    assert!(notes.lines().any(|line| line == place), "{notes}\n{said}");
    assert!(notes.contains("\nLJOS_APP_ROOT=Main"), "{notes}\n{said}");
}

/// Those of the directory cargo runs in: a developer's checkout, or the
/// application for a toolkit cargo keeps.
#[test]
fn cargos_settings_name_the_machine() {
    let bench = Bench::new();
    bench.settings("app", ("SETTINGS_TARGET", BOARD));
    let dry = |words: &[&str]| {
        let words: Vec<_> = ["--dylib", "--dry"].iter().chain(words).copied().collect();
        bench.bundle(&words, &[])
    };
    let said = passed(&dry(&[]));
    assert!(said.contains(&format!(" --target {HOST} ")), "{said}");
    bench.write("toolkit/.cargo-ok", "");
    let said = passed(&dry(&[]));
    assert!(said.contains(&format!(" --target {BOARD} ")), "{said}");

    bench.write(
        "app/.cargo/config.toml",
        &format!("[build]\ntarget = [\"{HOST}\", \"{BOARD}\"]\n"),
    );
    let refused = dry(&[]);
    let said = self::said(&refused);
    assert_eq!(refused.status.code(), Some(1), "{said}");
    assert!(
        said.contains("name it with --target") && said.contains(&format!("({BOARD}, {HOST})")),
        "{said}"
    );
    let said = passed(&dry(&["--target", "host-tuple"]));
    assert!(said.contains(&format!(" --target {HOST} ")), "{said}");
}

#[test]
fn what_there_is_no_layout_or_reader_for_is_refused_before_any_build() {
    let bench = Bench::new();
    for flag in ["--dylib", "--report"] {
        let refused = bench.bundle(
            &[flag, "--js"],
            &[("CARGO_BUILD_TARGET", "aarch64-apple-darwin")],
        );
        let said = said(&refused);
        assert_eq!(refused.status.code(), Some(1), "{said}");
        assert!(
            said.contains(&format!("{flag} ")) && said.contains("aarch64-apple-darwin"),
            "{said}"
        );
        assert_eq!(bench.notes(), "");
    }
}

#[test]
fn a_machine_without_rust_is_told_where_to_get_it() {
    let bench = Bench::new();
    let nothing = bench.at("sysroot");
    let refused = bench.bundle(&[], &[("PATH", nothing.to_str().unwrap())]);
    let said = said(&refused);
    assert_eq!(refused.status.code(), Some(1), "{said}");
    assert!(
        said.contains("https://rustup.rs") && said.contains(env!("CARGO_PKG_RUST_VERSION")),
        "{said}"
    );
}

/// The trees cargo has checked out: `<repository>-<hash>/<revision>`.
fn checkouts(dir: &Path) -> Vec<PathBuf> {
    let under = |dir: &Path| {
        std::fs::read_dir(dir)
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .collect::<Vec<_>>()
    };
    under(dir).iter().flat_map(|dir| under(dir)).collect()
}

/// The whole way of an author with nothing but `ljos`: cargo fetches the
/// revision and builds the program in it, by its own lock file. The next
/// application finds the toolkit compiled. The repository here holds a
/// toolkit of two small crates.
#[test]
fn a_toolkit_is_fetched_by_its_revision_and_kept() {
    let bench = Bench::new();
    for (file, text) in [
        (
            "Cargo.toml",
            "[workspace]\nresolver = \"3\"\nmembers = [\"crates/ljos_child\", \"examples/packed-app\"]\n\
             [profile.small]\ninherits = \"release\"\n",
        ),
        (
            "Cargo.lock",
            "# This file is automatically @generated by Cargo.\n\
             # It is not intended for manual editing.\n\
             version = 4\n\n[[package]]\nname = \"ljos_child\"\nversion = \"0.0.0\"\n\n\
             [[package]]\nname = \"ljos_example_packed_app\"\nversion = \"0.0.0\"\n\
             dependencies = [\n \"ljos_child\",\n]\n",
        ),
        (
            "crates/ljos_child/Cargo.toml",
            "[package]\nname = \"ljos_child\"\nversion = \"0.0.0\"\nedition = \"2024\"\n",
        ),
        ("crates/ljos_child/src/lib.rs", ""),
        (
            "examples/packed-app/Cargo.toml",
            "[package]\nname = \"ljos_example_packed_app\"\nversion = \"0.0.0\"\nedition = \"2024\"\n\
             [[bin]]\nname = \"packed-app\"\npath = \"src/main.rs\"\n\
             [dependencies]\nljos_child = { path = \"../../crates/ljos_child\" }\n\
             [features]\ndefault = [\"js\", \"gl\", \"x11\", \"title-bar\"]\n\
             js = []\ngl = []\nx11 = []\ntitle-bar = []\n",
        ),
        (
            "examples/packed-app/src/main.rs",
            "fn main() { println!(\"{} js={}\", env!(\"LJOS_APP_ROOT\"), cfg!(feature = \"js\")); }\n",
        ),
    ] {
        bench.write(&format!("repository/{file}"), text);
    }
    let repository = bench.at("repository");
    let git = |words: &[&str]| {
        let output = Command::new("git")
            .args(["-c", "user.name=t", "-c", "user.email=t@example.org"])
            .args(["-c", "commit.gpgsign=false"])
            .args(words)
            .current_dir(&repository)
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .output()
            .unwrap();
        passed(&output);
        String::from_utf8(output.stdout).unwrap().trim().to_owned()
    };
    git(&["init", "--quiet"]);
    git(&["add", "."]);
    git(&["commit", "--quiet", "--message", "A toolkit"]);
    let revision = git(&["rev-parse", "HEAD"]);

    // The cargo that runs this test, with a home of its own to keep the
    // repository in. `rustc` beside it is of the same toolchain.
    let cargo = std::env::var_os("CARGO").map_or_else(|| env!("CARGO").into(), PathBuf::from);
    let rustc = cargo.with_file_name("rustc");
    let url = format!("file://{}", repository.display());
    let bundle_in = |app: &str, revision: &str| {
        let mut command = bench.command();
        command.current_dir(bench.at(app));
        if rustc.is_file() {
            command.env("RUSTC", &rustc);
        }
        let output = command
            .args(["--toolkit", revision])
            .env("CARGO", &cargo)
            .env("CARGO_HOME", bench.at("home"))
            .env("LJOS_TOOLKIT_GIT", &url)
            .output()
            .unwrap();
        passed(&output)
    };
    let bundle = |revision: &str| bundle_in("app", revision);
    let said = bundle(&revision);
    assert!(said.contains(&url) && said.contains(&revision), "{said}");
    let compiles_the_toolkit = |said: &str| said.contains("Compiling ljos_child ");
    assert!(compiles_the_toolkit(&said), "{said}");
    let program = bench.at("app/target/bundle/app");
    let ran = |program: &Path| passed(&Command::new(program).output().unwrap());
    assert_eq!(ran(&program), "Main js=false\n");

    bench.write("second/Main.ljos", "import Ljos.Ui\n\nItem {}\n");
    let said = bundle_in("second", &revision);
    assert!(!compiles_the_toolkit(&said), "{said}");
    let second = bench.at("second/target/bundle/second");
    assert_eq!(ran(&second), "Main js=false\n");

    // Another `ljos` brings another revision, and takes nothing the first
    // one built.
    bench.write(
        "repository/examples/packed-app/src/main.rs",
        "fn main() { println!(\"newer {}\", env!(\"LJOS_APP_ROOT\")); }\n",
    );
    git(&["commit", "--quiet", "--all", "--message", "A newer toolkit"]);
    let newer = git(&["rev-parse", "HEAD"]);
    bundle(&newer);
    assert_eq!(ran(&program), "newer Main\n");

    // An installed `ljos` is built in such a checkout, and its build script
    // reads the revision there.
    let mut read: Vec<_> = checkouts(&bench.at("home/git/checkouts"))
        .iter()
        .map(|tree| {
            assert!(tree.join(".cargo-ok").is_file(), "{}", tree.display());
            crate::commit::commit_of(&tree.join(".git"))
        })
        .collect();
    read.sort();
    let mut fetched = [Some(revision.clone()), Some(newer)];
    fetched.sort();
    assert_eq!(read, fetched);

    // The second time nothing is fetched: the repository may be gone.
    std::fs::remove_dir_all(&repository).unwrap();
    std::fs::remove_file(&program).unwrap();
    bundle(&revision);
    assert_eq!(ran(&program), "Main js=false\n");
}
