//! A set as `mise run bundle --dylib` lays it out (steps D1 and D2 of
//! docs/research/15-runtime-modules.md): a program in `bin/`, in `lib/`
//! the shared runtime and Rust's standard library it loads, and in
//! `lib/ljos/` the module libraries it may load and the manifest naming
//! them. The scenarios read what is in the set, what the program's dynamic
//! section asks the loader for, what two of its programs share once they
//! run, and which modules a program loads when its files import them.
//!
//! The set the layout scenarios read is named by `LJOS_DYLIB_SET`, as
//! `LJOS_BIN` names `ljos`: `features:run` lays it out before the ledger
//! starts, as CI's features-build job does, since a first build of the
//! runtime takes far longer than a scenario's deadline. A run that names
//! none (the test run straight from cargo) builds it in the first scenario
//! that asks. A [`Program`] is laid out from a scenario's
//! own files, so each is a build of its own; the runtime and the module
//! libraries are the same build every time, and only the program relinks.
//! A runner with no Rust copies each program from `LJOS_DYLIB_PROGRAMS`,
//! where a run that built them kept them.

use std::{
    collections::BTreeSet,
    fs,
    path::{Path, PathBuf},
    process::{Command, ExitStatus, Stdio},
    sync::{Mutex, OnceLock, PoisonError},
    time::{Duration, Instant},
};

use ljos_child::Reaped;
use serde_json::{Value, json};

use crate::backend::attached::{Reached, Running as Attached};
use crate::backend::testrun;

/// The variable naming a set laid out already.
const SET_VAR: &str = "LJOS_DYLIB_SET";
/// What the set is built from when none is named: the QML of the example
/// the bundle builds every program from.
const APP: &str = "examples/packed-app/qml";
/// The runtime's file, as cargo names a path package's dylib: without a
/// hash, unless `__CARGO_DEFAULT_LIB_METADATA` asked for one
/// (`libljos_dylib-<hex>.so`), as a build sharing its target directory may.
const RUNTIME: &str = "libljos_dylib";
/// Rust's standard library, as the toolchain names it.
const STD: &str = "libstd";
/// Where the program looks for both, from its own directory.
const BESIDE: &str = "$ORIGIN/../lib";

/// How long a program may take to start and go idle.
const SETTLE: Duration = Duration::from_secs(20);
/// A program none of whose threads the scheduler has run for this long
/// has gone idle. Longer than the longest a program defers work of its
/// own after it last ran: the shell gives the heap freed at start-up back
/// a second after the first frame (`ljos_shell`'s `HEAP_TRIM_AFTER`), and
/// a program that has not done that yet is not idle, it is waiting to.
const QUIET: Duration = Duration::from_millis(1500);
/// How often the threads are read while waiting for that.
const SAMPLE: Duration = Duration::from_millis(10);

/// The set, its directory and the one program in its `bin/`.
#[derive(Debug, Clone)]
pub struct Set {
    dir: PathBuf,
    program: PathBuf,
}

impl Set {
    /// `LJOS_DYLIB_SET`, or the set this run lays out the first time a
    /// scenario asks for one.
    ///
    /// # Errors
    /// The set cannot be built, or is not laid out as a set.
    pub fn find() -> Result<Self, String> {
        static DIR: OnceLock<Result<PathBuf, String>> = OnceLock::new();
        let dir = DIR
            .get_or_init(|| match std::env::var_os(SET_VAR) {
                Some(dir) => Ok(PathBuf::from(dir)),
                None => laid_out(),
            })
            .clone()?;
        Self::at(dir)
    }

    /// The set laid out at `dir`.
    fn at(dir: PathBuf) -> Result<Self, String> {
        let bin = dir.join("bin");
        let mut programs = fs::read_dir(&bin)
            .map_err(|e| {
                format!(
                    "the set {} (`mise-tasks/bundle {APP} --dylib`) has no bin/: {e}; {KEPT_BY}",
                    dir.display()
                )
            })?
            .filter_map(|entry| entry.ok().map(|entry| entry.path()))
            .filter(|path| path.is_file());
        let program = programs
            .next()
            .ok_or_else(|| format!("the set {} has no program in bin/", dir.display()))?;
        if programs.next().is_some() {
            return Err(format!(
                "the set {} has more than one program in bin/",
                dir.display()
            ));
        }
        Ok(Self { dir, program })
    }

    /// Whether the set holds the files `wanted` names and no others: each
    /// a path below the set, with `<set>` for the set's own name and
    /// `<hash>` for the hash cargo or the toolchain put in a library's name
    /// (a `-` and hex digits), when the name has one.
    ///
    /// # Errors
    /// A name has no file, or one file more than one, or a file no name.
    pub fn holds_only(&self, wanted: &[String]) -> Result<(), String> {
        let name = self
            .dir
            .file_name()
            .and_then(|name| name.to_str())
            .ok_or_else(|| format!("the set {} has no name", self.dir.display()))?;
        let mut files = Vec::new();
        files_below(&self.dir, "", &mut files)?;
        let mut unclaimed = files.clone();
        for want in wanted {
            let pattern = pattern_of(&want.replace("<set>", name))?;
            let matched: Vec<&String> = files.iter().filter(|f| pattern.is_match(f)).collect();
            match matched.as_slice() {
                [one] => unclaimed.retain(|f| f != *one),
                [] => return Err(format!("the set has no {want:?}; it holds {files:?}")),
                many => return Err(format!("the set has more than one {want:?}: {many:?}")),
            }
        }
        if unclaimed.is_empty() {
            Ok(())
        } else {
            Err(format!("the set holds more than was named: {unclaimed:?}"))
        }
    }

    /// Whether the program asks the loader for the runtime and the standard
    /// library by the names the set gives them, and looks for them in
    /// `../lib` from its own directory and nowhere the system says first.
    ///
    /// # Errors
    /// The dynamic section cannot be read, or says something else.
    pub fn finds_runtime_beside(&self) -> Result<(), String> {
        let dynamic = Dynamic::of(&self.program)?;
        // DT_RPATH, not DT_RUNPATH: a runpath is only searched for the
        // program's own needs, not for what the runtime and its modules
        // load in turn; and LD_LIBRARY_PATH comes before a runpath but
        // after an rpath.
        if !dynamic.runpath.is_empty() {
            return Err(format!(
                "the program has a runpath {:?}, which LD_LIBRARY_PATH comes before and the runtime's own needs do not use",
                dynamic.runpath
            ));
        }
        if dynamic.rpath != [BESIDE] {
            return Err(format!(
                "the program's rpath is {:?}, not [{BESIDE:?}]",
                dynamic.rpath
            ));
        }
        for library in [RUNTIME, STD] {
            let Some(needed) = dynamic.needed.iter().find(|n| is_library(n, library)) else {
                return Err(format!(
                    "the program does not need {library}<hash>.so; it needs {:?}",
                    dynamic.needed
                ));
            };
            if !self.dir.join("lib").join(needed).is_file() {
                return Err(format!(
                    "the program needs {needed}, which the set's lib/ lacks"
                ));
            }
        }
        Ok(())
    }

    /// Starts two copies of the program with no window, waits until both
    /// are idle, and reads how much of the runtime each maps and is counted.
    ///
    /// # Errors
    /// A copy cannot start, ends, does not go idle, or maps no runtime.
    pub fn run_twice(&self) -> Result<Vec<Mapped>, String> {
        let outside =
            tempfile::tempdir().map_err(|e| format!("cannot make a directory to run in: {e}"))?;
        let mut running = Vec::new();
        for copy in ["first", "second"] {
            let errors = outside.path().join(format!("{copy}.err"));
            let file = fs::File::create(&errors)
                .map_err(|e| format!("cannot make a file for the {copy} copy's errors: {e}"))?;
            // As the author's commands run: no display and a session bus
            // that is not there. Nor a library path, so the loader finds
            // the runtime only where the program says to look.
            let mut command = Command::new(&self.program);
            command
                .arg("--headless")
                .current_dir(outside.path())
                .env(
                    "DBUS_SESSION_BUS_ADDRESS",
                    format!(
                        "unix:path={}",
                        outside.path().join("no-session-bus").display()
                    ),
                )
                .env_remove("WAYLAND_DISPLAY")
                .env_remove("DISPLAY")
                .env_remove("LD_LIBRARY_PATH")
                .env_remove("LD_PRELOAD")
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(file);
            let child = Reaped::spawn(&mut command)
                .map_err(|e| format!("cannot start the {copy} copy of the set's program: {e}"))?;
            running.push((copy, child, errors));
        }
        // Both run before either is read: a page is shared once a second
        // process maps it, so the first copy's count is only right then.
        for (copy, child, errors) in &mut running {
            settle(copy, child, errors.as_path())?;
        }
        let lib = fs::canonicalize(self.dir.join("lib"))
            .map_err(|e| format!("cannot find the set's lib/: {e}"))?;
        let mut mapped = Vec::new();
        for &(copy, ref child, _) in &running {
            mapped.push(Mapped::runtime_of(copy, child.id(), &lib)?);
        }
        for (copy, child, _) in &mut running {
            child
                .stop()
                .map_err(|e| format!("cannot stop the {copy} copy: {e}"))?;
        }
        Ok(mapped)
    }
}

/// How much of the runtime's file a process maps (Rss) and how much of
/// that it is counted, each shared page split between the processes that
/// map it (Pss), in kB as `/proc/<pid>/smaps` says them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mapped {
    pub copy: &'static str,
    pub rss: u64,
    pub pss: u64,
}

impl Mapped {
    fn runtime_of(copy: &'static str, pid: u32, lib: &Path) -> Result<Self, String> {
        let smaps = fs::read_to_string(format!("/proc/{pid}/smaps"))
            .map_err(|e| format!("cannot read the {copy} copy's memory map: {e}"))?;
        let (mut rss, mut pss) = (0, 0);
        let mut outside = Vec::new();
        let mut current = false;
        for line in smaps.lines() {
            let words: Vec<&str> = line.split_whitespace().collect();
            let Some(first) = words.first() else { continue };
            if !first.ends_with(':') && first.contains('-') {
                // A mapping's first line: range, mode, offset, device,
                // inode, and the file, which may have spaces in its name.
                let path = words.get(5..).map(|w| w.join(" ")).unwrap_or_default();
                let file = Path::new(&path);
                current = file
                    .file_name()
                    .and_then(|name| name.to_str())
                    .is_some_and(|name| is_library(name, RUNTIME));
                if current && file.parent() != Some(lib) {
                    outside.push(path);
                    current = false;
                }
                continue;
            }
            if current {
                let kb = words.get(1).and_then(|n| n.parse::<u64>().ok());
                match (*first, kb) {
                    ("Rss:", Some(kb)) => rss += kb,
                    ("Pss:", Some(kb)) => pss += kb,
                    _ => {}
                }
            }
        }
        if !outside.is_empty() {
            return Err(format!(
                "the {copy} copy maps a runtime from outside the set's {}: {outside:?}",
                lib.display()
            ));
        }
        if rss == 0 {
            return Err(format!("the {copy} copy maps no page of the set's runtime"));
        }
        Ok(Self { copy, rss, pss })
    }
}

/// What a program's dynamic section asks of the loader.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Dynamic {
    pub needed: Vec<String>,
    pub rpath: Vec<String>,
    pub runpath: Vec<String>,
}

impl Dynamic {
    /// Read with `readelf -d`, else `objdump -p`, whichever this machine
    /// has (binutils', or LLVM's under the same names).
    ///
    /// # Errors
    /// Neither tool can read the program.
    pub fn of(program: &Path) -> Result<Self, String> {
        let mut tried = Vec::new();
        for (tool, args) in [
            ("readelf", ["-d"]),
            ("llvm-readelf", ["-d"]),
            ("objdump", ["-p"]),
        ] {
            match Command::new(tool)
                .args(args)
                .arg(program)
                .stdin(Stdio::null())
                .output()
            {
                Ok(out) if out.status.success() => {
                    let text = String::from_utf8_lossy(&out.stdout);
                    return Ok(if tool == "objdump" {
                        Self::from_objdump(&text)
                    } else {
                        Self::from_readelf(&text)
                    });
                }
                Ok(out) => tried.push(format!(
                    "{tool}: {}",
                    String::from_utf8_lossy(&out.stderr).trim()
                )),
                Err(e) => tried.push(format!("{tool}: {e}")),
            }
        }
        Err(format!(
            "cannot read the dynamic section of {}: {}",
            program.display(),
            tried.join("; ")
        ))
    }

    /// ` 0x…0001 (NEEDED)  Shared library: [libstd-….so]`
    fn from_readelf(text: &str) -> Self {
        let mut dynamic = Self::default();
        for line in text.lines() {
            let value = || {
                let open = line.rfind('[')?;
                let close = line.rfind(']')?;
                line.get(open + 1..close).map(str::to_owned)
            };
            if line.contains("(NEEDED)") {
                dynamic.needed.extend(value());
            } else if line.contains("(RPATH)") {
                dynamic
                    .rpath
                    .extend(value().as_deref().map(paths).unwrap_or_default());
            } else if line.contains("(RUNPATH)") {
                dynamic
                    .runpath
                    .extend(value().as_deref().map(paths).unwrap_or_default());
            }
        }
        dynamic
    }

    /// `  NEEDED               libstd-….so`
    fn from_objdump(text: &str) -> Self {
        let mut dynamic = Self::default();
        for line in text.lines() {
            let mut words = line.split_whitespace();
            let (Some(key), Some(value)) = (words.next(), words.next()) else {
                continue;
            };
            match key {
                "NEEDED" => dynamic.needed.push(value.to_owned()),
                "RPATH" => dynamic.rpath.extend(paths(value)),
                "RUNPATH" => dynamic.runpath.extend(paths(value)),
                _ => {}
            }
        }
        dynamic
    }

    /// Whether the program loads a library of Ljós's or Rust's own, so
    /// cannot start from its one file.
    #[must_use]
    pub fn needs_rust_libraries(&self) -> Vec<&str> {
        self.needed
            .iter()
            .map(String::as_str)
            .filter(|n| n.starts_with("libljos") || is_library(n, STD))
            .collect()
    }
}

/// Whether a program built on the facade without `--dylib` starts from its
/// one file: `packed_log`, the program the packed-application scenarios
/// run, linked as the bundle links a static program.
///
/// # Errors
/// The program cannot be built or read, or needs a library of Ljós's or of
/// Rust's.
pub fn static_program_stands_alone() -> Result<(), String> {
    let program = testrun::example_bin("LJOS_PACKED_LOG_BIN", "ljos", "packed_log")
        .map_err(|e| e.to_string())?;
    let dynamic = Dynamic::of(&program)?;
    match dynamic.needs_rust_libraries().as_slice() {
        [] => Ok(()),
        needs => Err(format!(
            "{} needs {needs:?} to start, so is not one file",
            program.display()
        )),
    }
}

fn paths(list: &str) -> Vec<String> {
    list.split(':')
        .filter(|p| !p.is_empty())
        .map(str::to_owned)
        .collect()
}

/// The parts every set a scenario builds carries, whatever its QML reaches,
/// by the bundle's `--with` names. mise-tasks/features/run and
/// scripts/ci-features-build.sh read the same file, so what they build is
/// the runtime the scenarios' programs link.
const SET_PARTS: &str = include_str!("../../../../scripts/set-parts.txt");

/// The names on the line `kind` of [`SET_PARTS`]: `modules`, the module
/// libraries, or `pictures`, the picture formats.
fn set_parts(kind: &str) -> &'static str {
    SET_PARTS
        .lines()
        .find_map(|line| line.strip_prefix(kind)?.strip_prefix(' '))
        .map_or("", str::trim)
}

/// Where a set keeps its module libraries, from the set.
const MODULES_DIR: &str = "lib/ljos";
/// What a module's header starts with: its magic, then header version 1
/// in the target's byte order, little-endian on every target the bundle
/// lays a set out for. The set id comes next
/// (crates/ljos_engine/src/module_header.rs).
const MODULE_HEADER: &[u8] = b"LJOSMOD\0\x01\0\0\0";
/// What the steps' own QML writes once the item that imported a module is
/// gone.
const GONE: &str = "the item that imported the module is gone";
/// What a file the steps write in the user's directory says when it is
/// shown, before its name.
const USERS_SHOWN: &str = "shown: the user's";
/// What the program writes before a fault of the user's files
/// (examples/packed-app, `UserQml::on_fault`).
const USERS_FAULT: &str = "packed-app: ";

/// A program of a set the scenario lays out from its own files: the flags
/// it is built with, what the scenario does to the set before it runs,
/// and the run.
#[derive(Debug, Default)]
pub struct Program {
    flags: Vec<String>,
    removed: Vec<String>,
    other_build: Vec<String>,
    /// Whether the program is given a directory of its user's files
    /// (`--user-dir`), empty when it starts.
    user: bool,
    running: Option<Running>,
    /// What the program's threads ran while it was left alone, one line
    /// each; empty when none ran.
    idle: Option<Vec<String>>,
    /// What its inspector last answered.
    answer: Option<Value>,
}

#[derive(Debug)]
struct Running {
    /// Where the set is laid out and the program runs, and its
    /// inspector's token is written; gone with the scenario.
    dir: tempfile::TempDir,
    set: PathBuf,
    child: Reaped,
    errors: PathBuf,
    /// The user's directory the program was given.
    user: Option<PathBuf>,
    /// How the program ended, when it did before it went idle.
    ended: Option<ExitStatus>,
}

impl Program {
    /// A program built with `flags`, which name `--dylib`, into a set that
    /// carries every module library the bundle makes; or, built with
    /// `--with user-qml` and no `--dylib`, a static program its users
    /// change, alone in the set's `bin/`.
    ///
    /// # Errors
    /// The flags name neither: a static program loads no module.
    pub fn built_with(flags: &str) -> Result<Self, String> {
        let flags: Vec<String> = flags.split_whitespace().map(str::to_owned).collect();
        let users_change_it = flags
            .windows(2)
            .any(|w| w[0] == "--with" && w[1].split(',').any(|part| part == "user-qml"));
        if !is_dylib(&flags) && !users_change_it {
            return Err(format!(
                "a program that loads modules is built with --dylib, and a static one its users change with --with user-qml; the scenario gave {flags:?}"
            ));
        }
        Ok(Self {
            flags,
            ..Self::default()
        })
    }

    /// Removes `file` (a path from the set) once the set is laid out.
    ///
    /// # Errors
    /// The program has run already.
    pub fn remove(&mut self, file: &str) -> Result<(), String> {
        self.not_yet_run()?;
        self.removed.push(file.to_owned());
        Ok(())
    }

    /// Makes the module library `file` one of another build once the set is
    /// laid out: the same library with another set id in its header, which
    /// is what a module built from other sources, flags or compiler
    /// carries. A real second build would take as long as the first, and
    /// the loader can tell them apart by nothing but the id.
    ///
    /// # Errors
    /// The program has run already.
    pub fn from_other_build(&mut self, file: &str) -> Result<(), String> {
        self.not_yet_run()?;
        self.other_build.push(file.to_owned());
        Ok(())
    }

    /// Gives the program a directory of its user's files, empty when it
    /// starts (`--user-dir`): the set must have been built with
    /// `--with user-qml`.
    ///
    /// # Errors
    /// The program has run already.
    pub fn with_user_dir(&mut self) -> Result<(), String> {
        self.not_yet_run()?;
        self.user = true;
        Ok(())
    }

    /// Starts the program from QML of the steps' own, with its user's
    /// directory, and waits until it is idle or has ended.
    ///
    /// # Errors
    /// As [`Program::load`].
    pub fn start(&mut self) -> Result<(), String> {
        self.user = true;
        let project =
            tempfile::tempdir().map_err(|e| format!("cannot make a project directory: {e}"))?;
        fs::write(project.path().join("Main.qml"), APPLICATIONS_MAIN)
            .map_err(|e| format!("cannot write the program's Main.qml: {e}"))?;
        self.load(project.path(), "Main")
    }

    /// Writes `name`, a QML file of the steps' own, in the user's
    /// directory, starting the program first if it has not run, and waits
    /// until the program shows it or says why not, and is idle again.
    ///
    /// # Errors
    /// The program cannot start, has no user's directory, ends, or says
    /// nothing of the file in time.
    pub fn user_writes(&mut self, name: &str) -> Result<(), String> {
        if self.running.is_none() {
            self.start()?;
        }
        let dir = self.still_running()?.user.clone().ok_or_else(|| {
            "the program has no user's directory; use `And the user's directory is empty`"
                .to_owned()
        })?;
        fs::write(dir.join(name), users_file(name)?)
            .map_err(|e| format!("cannot write the user's {name}: {e}"))?;
        let shown = format!("{USERS_SHOWN} {name}");
        let started = Instant::now();
        loop {
            let said = self.said()?;
            if said.contains(&shown) || said.contains(USERS_FAULT) {
                break;
            }
            self.still_running()?;
            if started.elapsed() >= SETTLE {
                return Err(format!(
                    "the program said nothing of the user's {name} within {SETTLE:?}:\n{said}"
                ));
            }
            std::thread::sleep(SAMPLE);
        }
        let running = self.running.as_mut().ok_or("the program has not run")?;
        let errors = running.errors.clone();
        settle("program", &mut running.child, &errors)
    }

    /// Whether the program showed the user's `name`, the file the steps
    /// wrote in the user's directory, and was told of no fault.
    ///
    /// # Errors
    /// It did not, or the program has not run.
    pub fn shows_users(&self, name: &str) -> Result<(), String> {
        let said = self.said()?;
        if said.contains(USERS_FAULT) {
            return Err(format!("the program was told of a fault:\n{said}"));
        }
        self.log_says(&format!("{USERS_SHOWN} {name}"))
    }

    fn not_yet_run(&self) -> Result<(), String> {
        if self.running.is_some() {
            return Err("the program has run already; change the set before it loads".to_owned());
        }
        Ok(())
    }

    /// Lays the set out from the project `project`, with the component
    /// `root` its root, does to it what the scenario said, and runs the
    /// program with no window until it is idle or has ended.
    ///
    /// # Errors
    /// The set cannot be laid out or changed, or the program cannot start
    /// or stays busy.
    pub fn load(&mut self, project: &Path, root: &str) -> Result<(), String> {
        self.not_yet_run()?;
        let dir =
            tempfile::tempdir().map_err(|e| format!("cannot make a directory for the set: {e}"))?;
        let set = dir.path().join("set");
        provide(project, root, &self.flags, &set)?;
        for file in &self.removed {
            fs::remove_file(set.join(file))
                .map_err(|e| format!("cannot remove {file} from the set: {e}"))?;
        }
        for file in &self.other_build {
            let path = set.join(file);
            let bytes = fs::read(&path).map_err(|e| format!("cannot read {file}: {e}"))?;
            let other = of_another_build(&bytes).map_err(|e| format!("{file}: {e}"))?;
            fs::write(&path, other).map_err(|e| format!("cannot write {file}: {e}"))?;
        }
        let errors = dir.path().join("program.err");
        let file = fs::File::create(&errors)
            .map_err(|e| format!("cannot make a file for the program's errors: {e}"))?;
        // As `Set::run_twice` runs its copies: no display, no session bus,
        // and no library path, so the program finds the runtime and the
        // runtime its modules only where the set puts them.
        let mut command = Command::new(set.join("bin").join("set"));
        let user = if self.user {
            let user = dir.path().join("user");
            fs::create_dir(&user).map_err(|e| format!("cannot make the user's directory: {e}"))?;
            command.arg(format!("--user-dir={}", user.display()));
            Some(user)
        } else {
            None
        };
        command
            .arg("--headless")
            .current_dir(dir.path())
            .env(
                "DBUS_SESSION_BUS_ADDRESS",
                format!("unix:path={}", dir.path().join("no-session-bus").display()),
            )
            .env_remove("WAYLAND_DISPLAY")
            .env_remove("DISPLAY")
            .env_remove("LD_LIBRARY_PATH")
            .env_remove("LD_PRELOAD")
            .env_remove("LJOS_MODULE_PATH")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(file);
        // A program built with the inspector serves it only when asked,
        // and the token goes where `inspect` looks for it, not into the
        // directory the author ran the scenarios from.
        if self.flags.iter().any(|f| f == INSPECTOR) {
            command
                .env("LJOS_MCP", "inspect")
                .env("LJOS_MCP_DIR", dir.path());
        } else {
            command.env_remove("LJOS_MCP");
        }
        let mut child = Reaped::spawn(&mut command)
            .map_err(|e| format!("cannot start the set's program: {e}"))?;
        let ended = settle_or_end("program", &mut child)?;
        self.running = Some(Running {
            dir,
            set,
            child,
            errors,
            user,
            ended,
        });
        Ok(())
    }

    /// Loads QML of the steps' own that imports `uri` in an item it lets go
    /// a moment after it starts, and waits until the program has loaded the
    /// module and is idle.
    ///
    /// # Errors
    /// As [`Program::load`], or the steps have no QML for `uri`, or the
    /// program did not load it.
    pub fn load_one(&mut self, uri: &str) -> Result<(), String> {
        let project =
            tempfile::tempdir().map_err(|e| format!("cannot make a project directory: {e}"))?;
        fs::write(project.path().join("Main.qml"), importing(uri)?)
            .map_err(|e| format!("cannot write the program's Main.qml: {e}"))?;
        self.load(project.path(), "Main")?;
        self.loaded_modules_are(&[uri.to_owned()])
    }

    fn running(&self) -> Result<&Running, String> {
        self.running.as_ref().ok_or_else(|| {
            "the program has not run; use `When the program loads \"Main.qml\"`".to_owned()
        })
    }

    /// What the program has written to its errors, which its log goes to.
    fn said(&self) -> Result<String, String> {
        let running = self.running()?;
        fs::read_to_string(&running.errors)
            .map_err(|e| format!("cannot read what the program wrote: {e}"))
    }

    /// The running program, or why it is not.
    fn still_running(&self) -> Result<&Running, String> {
        let running = self.running()?;
        match running.ended {
            None => Ok(running),
            Some(status) => Err(format!(
                "the program ended ({status}) before it went idle:\n{}",
                self.said()?
            )),
        }
    }

    /// Whether the program's log has `text` in it.
    ///
    /// # Errors
    /// It has not, or the program has not run.
    pub fn log_says(&self, text: &str) -> Result<(), String> {
        let said = self.said()?;
        if said.contains(text) {
            Ok(())
        } else {
            Err(format!(
                "the program's log does not say {text:?}; it says:\n{said}"
            ))
        }
    }

    /// Whether the program went idle with nothing of `text` in its log.
    ///
    /// # Errors
    /// It has written it, or the program has not run, or ended.
    pub fn log_does_not_say(&self, text: &str) -> Result<(), String> {
        self.still_running()?;
        let said = self.said()?;
        if said.contains(text) {
            Err(format!("the program's log says {text:?}:\n{said}"))
        } else {
            Ok(())
        }
    }

    /// Whether the libraries the program's log says it loaded are those of
    /// `wanted` (see [`libraries_named`]), and those it maps under
    /// `lib/ljos` are the same, no fewer and no more: a library the program
    /// let go would be unmapped, one it opened without saying so would be
    /// mapped.
    ///
    /// # Errors
    /// The program ended, or loaded others, or maps others, or `wanted` has
    /// a name that is no one library's.
    pub fn loaded_modules_are(&self, wanted: &[String]) -> Result<(), String> {
        let running = self.still_running()?;
        let said = self.said()?;
        let logged = loaded_in_log(&said);
        let from: BTreeSet<String> = logged.iter().map(|(_, file)| file.clone()).collect();
        let named = if wanted.is_empty() {
            BTreeSet::new()
        } else {
            let manifest = running.set.join(MODULES_DIR).join("modules.json");
            let text = fs::read_to_string(&manifest)
                .map_err(|e| format!("cannot read {}: {e}", manifest.display()))?;
            let manifest: Value = serde_json::from_str(&text)
                .map_err(|e| format!("{} is not JSON: {e}", manifest.display()))?;
            libraries_named(&manifest, wanted)?
        };
        // A library said to be loaded twice is one too many as well.
        if from != named || logged.len() != from.len() {
            return Err(format!(
                "the program's log says it loaded {logged:?}, not {wanted:?} from {named:?}:\n{said}"
            ));
        }
        let mapped = mapped_under(running.child.id(), &running.set, MODULES_DIR)?;
        if mapped != from {
            return Err(format!(
                "the program maps {mapped:?} under {MODULES_DIR}, and its log says it loaded modules from {from:?}"
            ));
        }
        Ok(())
    }

    /// Whether the program maps no file under `dir`, a directory of the set.
    ///
    /// # Errors
    /// It maps one, or has ended.
    pub fn maps_nothing_under(&self, dir: &str) -> Result<(), String> {
        let running = self.still_running()?;
        let mapped = mapped_under(running.child.id(), &running.set, dir)?;
        if mapped.is_empty() {
            Ok(())
        } else {
            Err(format!("the program maps {mapped:?}"))
        }
    }

    /// Whether the program refused to start, saying `text`.
    ///
    /// # Errors
    /// It is running, or ended saying something else, or ended well.
    pub fn failed_with(&self, text: &str) -> Result<(), String> {
        let running = self.running()?;
        let said = self.said()?;
        match running.ended {
            None => Err(format!(
                "the program loaded and went idle; it says:\n{said}"
            )),
            Some(status) if status.success() => Err(format!(
                "the program ended well ({status}); it says:\n{said}"
            )),
            Some(_) if said.contains(text) => Ok(()),
            Some(status) => Err(format!(
                "the program ended ({status}) without saying {text:?}; it says:\n{said}"
            )),
        }
    }

    /// Waits until the program's own QML says the item that imported the
    /// module is gone, and the program is idle again. The QML lets the
    /// item go itself: a set's program takes no orders from outside.
    ///
    /// # Errors
    /// It never says so, or ends.
    pub fn item_gone(&mut self) -> Result<(), String> {
        let started = Instant::now();
        while !self.said()?.contains(GONE) {
            self.still_running()?;
            if started.elapsed() >= SETTLE {
                return Err(format!(
                    "the program did not let the module's item go within {SETTLE:?}:\n{}",
                    self.said()?
                ));
            }
            std::thread::sleep(SAMPLE);
        }
        let running = self.running.as_mut().ok_or("the program has not run")?;
        let errors = running.errors.clone();
        settle("program", &mut running.child, &errors)
    }

    /// Calls `tool` of the running program's inspector with no arguments,
    /// as an agent would through `ljos attach`, and keeps the answer.
    ///
    /// # Errors
    /// The program was not built with `--inspector`, has ended, serves no
    /// inspector, or the tool refused.
    pub fn inspect(&mut self, tool: &str) -> Result<(), String> {
        let token = self.inspector_token()?;
        let pid = self.still_running()?.child.id();
        let ljos = testrun::ljos_bin().map_err(|e| e.to_string())?;
        // Attached for the one call: the program is this scenario's to
        // end, not the way in's.
        let mut way_in =
            Attached::attach(&ljos, &token, Pid(pid), (0, 0, 0, 0)).map_err(|e| e.to_string())?;
        let answer = way_in.ask(tool, json!({})).map_err(|e| e.to_string())?;
        self.answer = Some(answer);
        Ok(())
    }

    /// The token file the running program's inspector wrote, once it has:
    /// what `ljos attach` and `ljos observe` are given to reach it.
    ///
    /// # Errors
    /// The program was not built with `--inspector`, has ended, or wrote
    /// no token in time.
    pub fn inspector_token(&self) -> Result<PathBuf, String> {
        if !self.flags.iter().any(|f| f == INSPECTOR) {
            return Err(format!(
                "a set's program serves an inspector only when built with {INSPECTOR}; \
                 the scenario gave {:?}",
                self.flags
            ));
        }
        let running = self.still_running()?;
        let pid = running.child.id();
        let token = running
            .dir
            .path()
            .join(format!("target/ljos/mcp-{pid}.json"));
        let started = Instant::now();
        while !token.is_file() {
            self.still_running()?;
            if started.elapsed() >= SETTLE {
                return Err(format!(
                    "the program wrote no inspector token to {} within {SETTLE:?}:\n{}",
                    token.display(),
                    self.said()?
                ));
            }
            std::thread::sleep(SAMPLE);
        }
        Ok(token)
    }

    fn answer(&self) -> Result<&Value, String> {
        self.answer.as_ref().ok_or_else(|| {
            "no inspector tool was called; use `When an agent calls the inspector tool \"app_modules\"`"
                .to_owned()
        })
    }

    /// Whether the last answer lists the module `uri` with the library it
    /// was loaded from under `lib/ljos/`, the runtime's set id and its
    /// load time.
    ///
    /// # Errors
    /// It does not, or no tool was called.
    pub fn answer_lists_module(&self, uri: &str) -> Result<(), String> {
        let answer = self.answer()?;
        let runtime_id = answer["runtime"]["set_id"].as_str().unwrap_or_default();
        let Some(module) = answer["modules"].as_array().and_then(|modules| {
            modules.iter().find(|m| {
                m["uris"]
                    .as_array()
                    .is_some_and(|uris| uris.iter().any(|u| u == uri))
            })
        }) else {
            return Err(format!(
                "the answer lists no module of {uri:?}:\n{answer:#}"
            ));
        };
        let path = module["path"].as_str().unwrap_or_default();
        if !path.starts_with(&format!("{MODULES_DIR}/")) {
            return Err(format!(
                "{uri:?} is listed from {path:?}, not a library under {MODULES_DIR}/:\n{answer:#}"
            ));
        }
        let set_id = module["set_id"].as_str().unwrap_or_default();
        if set_id.is_empty() || set_id != runtime_id {
            return Err(format!(
                "{uri:?} is listed with the build {set_id:?}, the runtime with {runtime_id:?}:\n{answer:#}"
            ));
        }
        match module["load_ms"].as_f64() {
            Some(ms) if ms >= 0.0 => Ok(()),
            _ => Err(format!(
                "{uri:?} is listed with no time it took to load:\n{answer:#}"
            )),
        }
    }

    /// The libraries the last answer says the program could still load.
    fn answered_loadable(&self) -> Result<&Vec<Value>, String> {
        let answer = self.answer()?;
        answer["loadable"]
            .as_array()
            .ok_or_else(|| format!("the answer has no list of what could be loaded:\n{answer:#}"))
    }

    /// Whether the last answer says the program could still load the
    /// library `name`, from a file under `lib/ljos/`, for the type `of` it
    /// adds to a module.
    ///
    /// # Errors
    /// It does not, or no tool was called.
    pub fn answer_can_load(&self, name: &str, of: &str) -> Result<(), String> {
        let loadable = self.answered_loadable()?;
        let has_type = |library: &Value| {
            library["types"]
                .as_array()
                .is_some_and(|types| types.iter().any(|t| t == of))
        };
        let in_set = |library: &Value| {
            library["path"]
                .as_str()
                .is_some_and(|path| path.starts_with(&format!("{MODULES_DIR}/")))
        };
        if loadable
            .iter()
            .any(|l| l["name"] == name && has_type(l) && in_set(l))
        {
            return Ok(());
        }
        Err(format!(
            "no library {name:?} with {of:?} under {MODULES_DIR}/ is said to be left to load:\n{:#}",
            json!(loadable)
        ))
    }

    /// Whether the last answer leaves the library `name` out of those the
    /// program could still load.
    ///
    /// # Errors
    /// It has it, or no tool was called.
    pub fn answer_cannot_load(&self, name: &str) -> Result<(), String> {
        let loadable = self.answered_loadable()?;
        if loadable.iter().any(|l| l["name"] == name) {
            return Err(format!(
                "{name:?} is said to be left to load:\n{:#}",
                json!(loadable)
            ));
        }
        Ok(())
    }

    /// Whether the last answer lists the runtime the program loaded, with
    /// its library under `lib/` and the id of its build.
    ///
    /// # Errors
    /// It does not, or no tool was called.
    pub fn answer_lists_runtime(&self) -> Result<(), String> {
        let answer = self.answer()?;
        let runtime = &answer["runtime"];
        let path = runtime["path"].as_str().unwrap_or_default();
        let set_id = runtime["set_id"].as_str().unwrap_or_default();
        if path.starts_with("lib/")
            && path.contains(RUNTIME)
            && !set_id.is_empty()
            && set_id.bytes().all(|b| b.is_ascii_hexdigit())
        {
            Ok(())
        } else {
            Err(format!(
                "the answer lists no runtime under lib/ with a build id:\n{answer:#}"
            ))
        }
    }

    /// Leaves the idle program alone for `time`, and keeps which of its
    /// threads the scheduler ran meanwhile, for how long and how often.
    ///
    /// # Errors
    /// The program has ended, or its threads cannot be read.
    pub fn leave_idle(&mut self, time: Duration) -> Result<(), String> {
        let pid = self.still_running()?.child.id();
        let before = Threads::of(pid)?;
        std::thread::sleep(time);
        let after = Threads::of(pid)?;
        self.still_running()?;
        self.idle = Some(before.ran_until(&after));
        Ok(())
    }

    /// Whether the program used no CPU time while it was left alone.
    ///
    /// # Errors
    /// It used some, or was not left alone.
    pub fn used_no_cpu(&self) -> Result<(), String> {
        match &self.idle {
            None => Err(
                "the program was not left idle; use `When the program is idle for 2 seconds`"
                    .to_owned(),
            ),
            Some(ran) if ran.is_empty() => Ok(()),
            Some(ran) => Err(format!(
                "the program ran while it was idle:\n  {}\nIt says:\n{}",
                ran.join("\n  "),
                self.said()?
            )),
        }
    }
}

/// The flag a program serves its inspector with.
const INSPECTOR: &str = "--inspector";

/// The set's program as the way in to its inspector sees it: the scenario
/// started it and ends it, so the way in only says how it is.
#[derive(Debug)]
struct Pid(u32);

impl Reached for Pid {
    fn state(&mut self) -> String {
        if Path::new(&format!("/proc/{}", self.0)).exists() {
            "still running".to_owned()
        } else {
            "ended".to_owned()
        }
    }

    fn end(&mut self) {}
}

/// The variable naming programs laid out already, for a runner with no
/// Rust to build them with: `<dir>/<flags>/lib/` holds the libraries of
/// the sets built with those flags, and `<dir>/<flags>/bin/<files>` the
/// program built from those files, each name a [`key`]; `<dir>/bundled/`
/// the programs the author builds with the bundle ([`super::bundled`]).
pub(super) const PROGRAMS_VAR: &str = "LJOS_DYLIB_PROGRAMS";
/// The variable naming where a run that builds its programs keeps each
/// as [`PROGRAMS_VAR`] reads them, before the scenario changes its set.
pub(super) const PROGRAMS_OUT_VAR: &str = "LJOS_DYLIB_PROGRAMS_OUT";
/// Which of CI's jobs should have built what a scenario does not find, and
/// what tells it to: said with each such failure, as the job that fails
/// has no Rust and is not the one to look at.
pub(super) const KEPT_BY: &str = "in CI the job `features-build` keeps it (on a pull request, the \
     job `features` before its scenarios), by scripts/ci-features-build.sh, which finds the \
     scenarios that build by the steps scripts/set-steps.txt lists";

/// Lays the set out at `set` from `project`, built with `flags` and with
/// `root` its root: copied from [`PROGRAMS_VAR`] when that names
/// programs, else built, and kept in [`PROGRAMS_OUT_VAR`] when that is
/// set.
fn provide(project: &Path, root: &str, flags: &[String], set: &Path) -> Result<(), String> {
    let flags_key = key(&[
        flags.join(" ").as_bytes(),
        set_parts("modules").as_bytes(),
        set_parts("pictures").as_bytes(),
    ]);
    let mut files = Vec::new();
    files_below(project, "", &mut files)?;
    files.sort();
    let mut parts: Vec<Vec<u8>> = vec![root.as_bytes().to_vec()];
    for file in &files {
        parts.push(file.as_bytes().to_vec());
        parts.push(fs::read(project.join(file)).map_err(|e| format!("cannot read {file}: {e}"))?);
    }
    let files_key = key(&parts.iter().map(Vec::as_slice).collect::<Vec<_>>());
    if let Some(programs) = std::env::var_os(PROGRAMS_VAR) {
        let built = PathBuf::from(programs).join(&flags_key);
        let program = built.join("bin").join(&files_key);
        if !program.is_file() {
            return Err(not_kept(flags, &program));
        }
        // A static program has no libraries.
        if built.join("lib").exists() {
            copy_tree(&built.join("lib"), &set.join("lib"))?;
        }
        fs::create_dir_all(set.join("bin")).map_err(|e| format!("cannot make bin/: {e}"))?;
        copy_runnable(&program, &set.join("bin").join("set"))?;
        return Ok(());
    }
    testrun::may_build(
        &format!(
            "the program built with {flags:?} would be built here (mise-tasks/bundle, which {PROGRAMS_OUT_VAR} keeps)"
        ),
        PROGRAMS_VAR,
    )?;
    lay_out(project, root, flags, set)?;
    if let Some(out) = std::env::var_os(PROGRAMS_OUT_VAR) {
        let built = PathBuf::from(out).join(&flags_key);
        // The libraries are the same build for every program with these
        // flags: the first keeps them.
        keep_libraries(flags, &built, set)?;
        fs::create_dir_all(built.join("bin")).map_err(|e| format!("cannot make bin/: {e}"))?;
        copy_runnable(
            &set.join("bin").join("set"),
            &built.join("bin").join(&files_key),
        )?;
    }
    Ok(())
}

/// Keeps the libraries of `set`, built with `flags`, in `built`, or checks
/// that they are those it keeps already. A static program has none.
///
/// They are copied beside their place and take it whole: a run that ends
/// during the copy leaves nothing a later one would take for a kept
/// runtime, whose manifest can be there before the libraries it names.
fn keep_libraries(flags: &[String], built: &Path, set: &Path) -> Result<(), String> {
    // Scenarios run on threads of one process, and two may build a program
    // with the same flags.
    static KEEPING: Mutex<()> = Mutex::new(());
    let _keeping = KEEPING.lock().unwrap_or_else(PoisonError::into_inner);
    let (from, kept) = (set.join("lib"), built.join("lib"));
    if kept.exists() {
        return one_runtime(flags, built, set);
    }
    if !from.exists() {
        return Ok(());
    }
    let part = built.join("lib.part");
    if part.exists() {
        fs::remove_dir_all(&part).map_err(|e| format!("cannot remove {}: {e}", part.display()))?;
    }
    copy_tree(&from, &part)?;
    fs::rename(&part, &kept).map_err(|e| format!("cannot keep {}: {e}", kept.display()))
}

/// Whether `set`, built with `flags`, has the runtime `built` keeps for
/// those flags, by the set id each manifest names. A program kept beside
/// another build's runtime would fail where it is copied to, on a runner
/// that has no way to say why.
fn one_runtime(flags: &[String], built: &Path, set: &Path) -> Result<(), String> {
    let manifest = |of: &Path| {
        let path = of.join(MODULES_DIR).join("modules.json");
        fs::read(&path).map_err(|e| format!("cannot read {}: {e}", path.display()))
    };
    if manifest(built)? == manifest(set)? {
        return Ok(());
    }
    Err(format!(
        "the program built with {flags:?} from these files has another runtime than the one kept \
         for those flags ({}): its QML reaches a part of the toolkit the others' does not, which \
         every such program is to be built with (scripts/set-parts.txt)",
        built.display()
    ))
}

/// Why the program built with `flags`, which would be `program`, is not
/// there to copy.
fn not_kept(flags: &[String], program: &Path) -> String {
    format!(
        "{PROGRAMS_VAR} has no program built with {flags:?} from these files ({}); \
         the run that lays them out sets {PROGRAMS_OUT_VAR} and runs this scenario; {KEPT_BY}",
        program.display()
    )
}

/// A name for `parts` that changes when any of them does: FNV-1a over
/// each part's length and bytes, so the same parts name the same program
/// in the run that builds it and in the one that copies it.
pub(super) fn key(parts: &[&[u8]]) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let mut eat = |bytes: &[u8]| {
        for byte in bytes {
            hash ^= u64::from(*byte);
            hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
        }
    };
    for part in parts {
        eat(&(part.len() as u64).to_le_bytes());
        eat(part);
    }
    format!("{hash:016x}")
}

/// Copies the directory `from` to `to`, every file runnable: an artifact
/// a runner downloads has lost its files' modes.
fn copy_tree(from: &Path, to: &Path) -> Result<(), String> {
    fs::create_dir_all(to).map_err(|e| format!("cannot make {}: {e}", to.display()))?;
    let entries = fs::read_dir(from).map_err(|e| format!("cannot read {}: {e}", from.display()))?;
    for entry in entries {
        let entry = entry.map_err(|e| format!("cannot read {}: {e}", from.display()))?;
        let path = entry.path();
        if path.is_dir() {
            copy_tree(&path, &to.join(entry.file_name()))?;
        } else {
            copy_runnable(&path, &to.join(entry.file_name()))?;
        }
    }
    Ok(())
}

/// Copies the file `from` to `to` and makes it runnable.
pub(super) fn copy_runnable(from: &Path, to: &Path) -> Result<(), String> {
    // Scenarios run on threads of one process. One that forks while this
    // one writes `to` keeps the write open in its child until that child's
    // exec, and running `to` meanwhile fails with "Text file busy" (#1548).
    // A child process writes it instead and closes it before it exits, so
    // no descriptor of this process ever points at what runs.
    #[cfg(unix)]
    {
        let installed = std::process::Command::new("install")
            .args(["-m", "755"])
            .arg(from)
            .arg(to)
            .output()
            .map_err(|e| format!("cannot start install to copy {}: {e}", from.display()))?;
        if !installed.status.success() {
            return Err(format!(
                "cannot copy {} to {}: install {}: {}",
                from.display(),
                to.display(),
                installed.status,
                String::from_utf8_lossy(&installed.stderr).trim()
            ));
        }
    }
    // No fork, so no copy held open in another process.
    #[cfg(not(unix))]
    fs::copy(from, to)
        .map_err(|e| format!("cannot copy {} to {}: {e}", from.display(), to.display()))?;
    Ok(())
}

/// Whether `flags` build a program of a set rather than a static one.
fn is_dylib(flags: &[String]) -> bool {
    flags.iter().any(|f| f == "--dylib")
}

/// The profile a static program is built in when the scenario names
/// none. The bundle's own, `small`, links the whole program with fat LTO
/// in one unit, which takes longer than a scenario's deadline; what the
/// scenario reads is how the program behaves, not what it weighs.
const STATIC_PROFILE: &str = "dev";

/// Lays a set out from `project` with the bundle: the program built with
/// `flags`, with the parts of [`SET_PARTS`]; a static program, in
/// [`STATIC_PROFILE`] unless the flags name one, goes alone into the set's
/// `bin/`, under the name a set's program has.
///
/// A cold build takes minutes, so the bundle writes to a log beside the
/// set and the watchdog is told: a scenario it ends says it was building
/// the set, and the line cargo had reached.
fn lay_out(project: &Path, root: &str, flags: &[String], set: &Path) -> Result<(), String> {
    let workspace = crate::checkout::root();
    let mut args: Vec<String> = flags.to_vec();
    if is_dylib(flags) {
        args.extend([
            "--with".to_owned(),
            format!("{},{}", set_parts("modules"), set_parts("pictures")),
        ]);
    } else if !flags
        .iter()
        .any(|f| f == "--profile" || f.starts_with("--profile="))
    {
        args.extend(["--profile".to_owned(), STATIC_PROFILE.to_owned()]);
    }
    let what = format!(
        "building the set with flags {} (mise-tasks/bundle)",
        args.join(" ")
    );
    args.extend(["--root".to_owned(), root.to_owned(), "--out".to_owned()]);
    let out_path = if is_dylib(flags) {
        set.to_path_buf()
    } else {
        set.join("bin").join("set")
    };
    let log_path = PathBuf::from(format!("{}.bundle.log", set.display()));
    let log = fs::File::create(&log_path)
        .map_err(|e| format!("cannot make {}: {e}", log_path.display()))?;
    let log_err = log
        .try_clone()
        .map_err(|e| format!("cannot share {}: {e}", log_path.display()))?;
    let started = Instant::now();
    let status = {
        let _busy = crate::watchdog::busy(&what, Some(&log_path));
        let mut bundle = Command::new(workspace.join("mise-tasks/bundle"));
        super::suite_task::not_the_suites(&mut bundle);
        bundle
            .arg(project)
            .args(&args)
            .arg(&out_path)
            .current_dir(&workspace)
            .stdin(Stdio::null())
            .stdout(log)
            .stderr(log_err)
            .status()
            .map_err(|e| format!("cannot run the bundle: {e}"))?
    };
    if status.success() {
        return Ok(());
    }
    let output = fs::read(&log_path)
        .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
        .unwrap_or_else(|e| format!("(cannot read {}: {e})", log_path.display()));
    Err(format!(
        "{what} failed ({status}) after {} s:\n{output}",
        started.elapsed().as_secs()
    ))
}

/// The application's own root, which a user's file of the same name
/// takes the place of.
const APPLICATIONS_MAIN: &str = "import QtQuick
Item {
    Component.onCompleted: console.log(\"the application's own Main.qml is shown\")
}
";

/// A QML file the user writes, which says it is shown.
///
/// Its root is a `Rectangle`, not the application's `Item`: a file whose
/// root keeps its type is applied to the object already there, which does
/// not run `Component.onCompleted` again (features/hot-reload/state.feature),
/// so only a root of another type is made anew and says so.
fn users_file(name: &str) -> Result<String, String> {
    if !name.ends_with(".qml") {
        return Err(format!(
            "the steps write only QML in the user's directory, not {name:?}"
        ));
    }
    Ok(format!(
        r#"import QtQuick
Rectangle {{
    Component.onCompleted: console.log("{USERS_SHOWN} {name}")
}}
"#
    ))
}

/// QML that imports `uri`, makes one object of it in an item of a `Loader`,
/// and lets the item go a moment later, the object writing [`GONE`] as it
/// goes. The item around it is there for a type that is none, as a model.
fn importing(uri: &str) -> Result<String, String> {
    let item = match uri {
        "Qt.labs.lottieqt" => "LottieAnimation",
        "QtQml.XmlListModel" => "XmlListModel",
        other => {
            return Err(format!(
                "the steps have no QML that imports {other:?}; they know \"Qt.labs.lottieqt\" \
                 and \"QtQml.XmlListModel\""
            ));
        }
    };
    Ok(format!(
        r#"import QtQuick
import {uri}

Item {{
    Loader {{
        id: holder
        sourceComponent: Component {{
            Item {{
                {item} {{
                    Component.onDestruction: console.log("{GONE}")
                }}
            }}
        }}
    }}
    // Once the program has started: the module's last item goes.
    Timer {{
        interval: 200
        running: true
        onTriggered: holder.active = false
    }}
}}
"#
    ))
}

/// The library bytes `bytes` as another build would have them: each
/// module header's set id with its first byte changed.
fn of_another_build(bytes: &[u8]) -> Result<Vec<u8>, String> {
    let mut other = bytes.to_vec();
    let mut headers = 0;
    let mut at = 0;
    while let Some(found) = other[at..]
        .windows(MODULE_HEADER.len())
        .position(|w| w == MODULE_HEADER)
    {
        let id = at + found + MODULE_HEADER.len();
        let Some(byte) = other.get_mut(id) else {
            break;
        };
        *byte ^= 0xff;
        headers += 1;
        at = id;
    }
    if headers == 0 {
        return Err("has no module header".to_owned());
    }
    Ok(other)
}

/// The modules each `ljos.modules` line of a log says were loaded, with
/// the library they were loaded from as the line names it:
/// `info: module "A" loaded from lib/ljos/liba.so in 1.2 ms`, or
/// `modules "A", "B" …` for a library of more than one.
fn loaded_in_log(said: &str) -> Vec<(Vec<String>, String)> {
    said.lines()
        .filter_map(|line| {
            let line = line.trim().strip_prefix("info: ")?;
            let rest = line
                .strip_prefix("modules ")
                .or_else(|| line.strip_prefix("module "))?;
            let (uris, rest) = rest.split_once(" loaded from ")?;
            let (file, _) = rest.rsplit_once(" in ")?;
            let uris: Vec<String> = uris
                .split(", ")
                .map(|uri| uri.strip_prefix('"')?.strip_suffix('"').map(str::to_owned))
                .collect::<Option<_>>()?;
            Some((uris, file.to_owned()))
        })
        .collect()
}

/// The files, by their path from the set, of the libraries `wanted` names in
/// `manifest`, the set's `modules.json`. A library is named by a module that
/// is its own (`Qt.labs.lottieqt` or `Ljos.Lottie`, or both), by what it
/// provides (`compiler`) or by the name the bundle gives it (`jsonmodel`). A
/// module of the runtime's that libraries only add types to names none of
/// them: `Ljos.Models` would be the JSON model's as much as the XML list's.
///
/// # Errors
/// A name is no library's, or that of several.
fn libraries_named(manifest: &Value, wanted: &[String]) -> Result<BTreeSet<String>, String> {
    let libraries = manifest["modules"]
        .as_array()
        .map_or(&[][..], Vec::as_slice);
    wanted
        .iter()
        .map(|name| {
            let is_its = |library: &&Value| {
                let lists = |key: &str| {
                    library[key]
                        .as_array()
                        .is_some_and(|names| names.iter().any(|n| n == name.as_str()))
                };
                library["name"] == name.as_str() || lists("uris") || lists("provides")
            };
            let files: Vec<&str> = libraries
                .iter()
                .filter(is_its)
                .filter_map(|library| library["file"].as_str())
                .collect();
            match files[..] {
                [file] => Ok(format!("{MODULES_DIR}/{file}")),
                _ => Err(format!(
                    "{name:?} names {files:?} in the set's modules.json, not one library:\n{manifest:#}"
                )),
            }
        })
        .collect()
}

/// The files under `dir` of the set at `set` that process `pid` maps, by
/// their path from the set.
fn mapped_under(pid: u32, set: &Path, dir: &str) -> Result<BTreeSet<String>, String> {
    let maps = fs::read_to_string(format!("/proc/{pid}/maps"))
        .map_err(|e| format!("cannot read the program's memory map: {e}"))?;
    let set = fs::canonicalize(set).map_err(|e| format!("cannot find the set: {e}"))?;
    let under = set.join(dir);
    let mut mapped = BTreeSet::new();
    for line in maps.lines() {
        // Range, mode, offset, device, inode, then the file, which may have
        // spaces in its name.
        let words: Vec<&str> = line.split_whitespace().collect();
        let Some(path) = words.get(5..).map(|w| w.join(" ")) else {
            continue;
        };
        let file = Path::new(&path);
        if file.starts_with(&under)
            && let Ok(from_set) = file.strip_prefix(&set)
        {
            mapped.insert(from_set.to_string_lossy().into_owned());
        }
    }
    Ok(mapped)
}

/// Lays the set out from [`APP`] with the bundle, where the bundle puts a
/// set when it is given no place, and says where: the last line it prints
/// is `<set>: <n> bytes in <count> files (…)`.
fn laid_out() -> Result<PathBuf, String> {
    testrun::may_build(
        &format!(
            "the set the scenario reads would be built here (`mise-tasks/bundle {APP} --dylib`)"
        ),
        SET_VAR,
    )?;
    let root = crate::checkout::root();
    let _busy = crate::watchdog::busy(
        &format!("building the set from {APP} with --dylib (mise-tasks/bundle)"),
        None,
    );
    let mut bundle = Command::new(root.join("mise-tasks/bundle"));
    // A path is the bundle's own, not one typed where mise was started.
    super::suite_task::not_the_suites(&mut bundle);
    let out = bundle
        .arg(root.join(APP))
        .arg("--dylib")
        .current_dir(&root)
        .stdin(Stdio::null())
        .output()
        .map_err(|e| format!("cannot run the bundle: {e}"))?;
    let stdout = String::from_utf8_lossy(&out.stdout);
    if !out.status.success() {
        return Err(format!(
            "`mise-tasks/bundle {APP} --dylib` failed ({}):\n{}{stdout}",
            out.status,
            String::from_utf8_lossy(&out.stderr)
        ));
    }
    stdout
        .lines()
        .rev()
        .find_map(|line| {
            let (dir, rest) = line.rsplit_once(": ")?;
            rest.contains(" bytes in ").then(|| PathBuf::from(dir))
        })
        .ok_or_else(|| format!("the bundle did not say where it laid the set out:\n{stdout}"))
}

/// Every file below `dir`, by its path from the set, `/` between parts.
pub(super) fn files_below(dir: &Path, prefix: &str, into: &mut Vec<String>) -> Result<(), String> {
    let entries = fs::read_dir(dir).map_err(|e| format!("cannot read {}: {e}", dir.display()))?;
    for entry in entries {
        let entry = entry.map_err(|e| format!("cannot read {}: {e}", dir.display()))?;
        let name = entry.file_name().to_string_lossy().into_owned();
        let path = format!("{prefix}{name}");
        if entry.path().is_dir() {
            files_below(&entry.path(), &format!("{path}/"), into)?;
        } else {
            into.push(path);
        }
    }
    into.sort();
    Ok(())
}

/// A file's name with `<hash>` standing for the `-` and hex digits rustc or
/// cargo put there, if they put any.
fn pattern_of(name: &str) -> Result<regex::Regex, String> {
    let parts: Vec<String> = name.split("<hash>").map(regex::escape).collect();
    regex::Regex::new(&format!("^{}$", parts.join("(?:-[0-9a-f]+)?")))
        .map_err(|e| format!("{name:?} is not a name to look for: {e}"))
}

/// Whether `name` is the shared library `library`, with or without the hash
/// cargo or rustc may put in its name: `libstd.so` or `libstd-<hex>.so`.
fn is_library(name: &str, library: &str) -> bool {
    name.strip_prefix(library)
        .and_then(|rest| rest.strip_suffix(".so"))
        .is_some_and(|hash| {
            hash.is_empty()
                || hash.strip_prefix('-').is_some_and(|hex| {
                    !hex.is_empty() && hex.bytes().all(|b| b.is_ascii_hexdigit())
                })
        })
}

/// Waits until the scheduler has run none of the copy's threads for
/// [`QUIET`]: started, its first frame laid out, and asleep until something
/// happens.
fn settle(copy: &str, child: &mut Reaped, errors: &Path) -> Result<(), String> {
    match settle_or_end(copy, child)? {
        None => Ok(()),
        Some(status) => {
            let said = fs::read_to_string(errors).unwrap_or_default();
            Err(format!(
                "the {copy} copy of the set's program ended ({status}) before it went idle:\n{said}"
            ))
        }
    }
}

/// Waits until the copy is idle, as [`settle`] does, or has ended, and
/// says how if it has: a program that refuses its root ends, and that is
/// what some scenarios are after.
fn settle_or_end(copy: &str, child: &mut Reaped) -> Result<Option<ExitStatus>, String> {
    let started = Instant::now();
    let mut last = None;
    let mut since = Instant::now();
    while started.elapsed() < SETTLE {
        if let Some(status) = child
            .try_wait()
            .map_err(|e| format!("cannot wait for the {copy} copy: {e}"))?
        {
            return Ok(Some(status));
        }
        let threads = Threads::of(child.id())?;
        if last.as_ref() != Some(&threads) {
            last = Some(threads);
            since = Instant::now();
        } else if since.elapsed() >= QUIET {
            return Ok(None);
        }
        std::thread::sleep(SAMPLE);
    }
    Err(format!(
        "the {copy} copy of the set's program was still busy after {SETTLE:?}"
    ))
}

/// What the scheduler says of each thread of a process
/// (`/proc/<pid>/task/<tid>/schedstat`): the time it has run, in
/// nanoseconds, and how many times it was put on a CPU, by thread id.
///
/// Not the process's user and system time (`/proc/<pid>/stat`): those
/// count in ticks of 10 ms, so a program that ran 5 ms just before a
/// window and 6 ms in it shows a tick that is nothing the window holds,
/// and one that runs a few ms in every window shows none in most. A run
/// count moves on every wake-up, however short.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Threads(std::collections::BTreeMap<u32, Thread>);

#[derive(Debug, Clone, PartialEq, Eq)]
struct Thread {
    name: String,
    ran_ns: u64,
    runs: u64,
}

impl Threads {
    /// The threads of process `pid` now. One that ends while they are read
    /// is left out: the next read tells it from the threads that stayed.
    fn of(pid: u32) -> Result<Self, String> {
        let tasks = fs::read_dir(format!("/proc/{pid}/task"))
            .map_err(|e| format!("cannot read the threads of process {pid}: {e}"))?;
        let mut threads = std::collections::BTreeMap::new();
        for task in tasks.flatten() {
            let Some(tid) = task.file_name().to_str().and_then(|t| t.parse().ok()) else {
                continue;
            };
            let Ok(stat) = fs::read_to_string(task.path().join("schedstat")) else {
                continue;
            };
            let name = fs::read_to_string(task.path().join("comm")).unwrap_or_default();
            threads.insert(tid, Thread::parse(name.trim(), &stat)?);
        }
        if threads.is_empty() {
            return Err(format!(
                "process {pid} has no thread whose schedstat can be read"
            ));
        }
        Ok(Self(threads))
    }

    /// What ran from `self` to `later`, a line for each thread: one that
    /// ran, one that started, and one that ended.
    fn ran_until(&self, later: &Self) -> Vec<String> {
        let mut ran = Vec::new();
        for (tid, now) in &later.0 {
            match self.0.get(tid) {
                // Both, since a kernel that does not keep `sched_info` leaves
                // the run count where it is; the time on a CPU always moves.
                Some(then) if then.ran_ns == now.ran_ns && then.runs == now.runs => {}
                Some(then) => ran.push(format!(
                    "thread {tid} \"{}\" ran {} times for {} µs",
                    now.name,
                    now.runs.saturating_sub(then.runs),
                    now.ran_ns.saturating_sub(then.ran_ns) / 1000
                )),
                None => ran.push(format!(
                    "thread {tid} \"{}\" started and ran {} times for {} µs",
                    now.name,
                    now.runs,
                    now.ran_ns / 1000
                )),
            }
        }
        for (tid, then) in &self.0 {
            if !later.0.contains_key(tid) {
                ran.push(format!("thread {tid} \"{}\" ended", then.name));
            }
        }
        ran
    }
}

impl Thread {
    /// `<ns on a CPU> <ns waiting for one> <times put on one>`.
    fn parse(name: &str, schedstat: &str) -> Result<Self, String> {
        let fields: Vec<u64> = schedstat
            .split_whitespace()
            .map(str::parse)
            .collect::<Result<_, _>>()
            .map_err(|e| format!("schedstat {schedstat:?} is not three counts: {e}"))?;
        match fields.as_slice() {
            [ran_ns, _, runs] => Ok(Self {
                name: name.to_owned(),
                ran_ns: *ran_ns,
                runs: *runs,
            }),
            _ => Err(format!("schedstat {schedstat:?} is not three counts")),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::{collections::BTreeSet, fs};

    use serde_json::json;

    use super::{
        Dynamic, MODULE_HEADER, MODULES_DIR, RUNTIME, STD, Set, Thread, Threads, is_library,
        keep_libraries, key, laid_out, libraries_named, loaded_in_log, not_kept, of_another_build,
        one_runtime, pattern_of, provide, set_parts,
    };
    use crate::backend::testrun;

    // Asked in a ledger run under LJOS_FEATURES_NO_BUILD=1 with nothing
    // built named, the set a scenario reads and a program it lays out are
    // refused before the bundle runs, each naming what names a built one.
    #[cfg(unix)]
    #[test]
    fn a_set_or_its_program_is_not_laid_out_when_builds_are_refused() {
        if !testrun::refusing_builds_child() {
            testrun::run_refusing_builds(
                "author::set::tests::a_set_or_its_program_is_not_laid_out_when_builds_are_refused",
            );
            return;
        }
        let err = laid_out().expect_err("the set is refused");
        assert!(
            err.starts_with(
                "LJOS_FEATURES_NO_BUILD=1, and the set the scenario reads would be built here"
            ) && err.ends_with("name it with LJOS_DYLIB_SET"),
            "{err}"
        );
        let project = tempfile::tempdir().unwrap();
        let set = tempfile::tempdir().unwrap();
        let err = provide(project.path(), ".", &["--dylib".to_owned()], set.path())
            .expect_err("the program is refused");
        assert!(
            err.starts_with(
                "LJOS_FEATURES_NO_BUILD=1, and the program built with [\"--dylib\"] would be built here"
            ) && err.ends_with("name it with LJOS_DYLIB_PROGRAMS"),
            "{err}"
        );
        assert!(!set.path().join("bin").exists(), "nothing is laid out");
    }

    // A runner with no Rust that was given neither the set nor a program
    // says which one, and the job that should have kept it (#1676).
    #[test]
    fn a_set_or_a_program_nothing_kept_names_itself_and_the_job_that_keeps_it() {
        let nothing = tempfile::tempdir().unwrap();
        let set = nothing.path().join("set/packed-app");
        let no_set = Set::at(set.clone()).expect_err("there is no set");
        assert!(no_set.contains(&set.display().to_string()), "{no_set}");
        assert!(
            no_set.contains("mise-tasks/bundle examples/packed-app/qml --dylib"),
            "{no_set}"
        );
        let program = nothing.path().join("0/bin/1");
        let flags = ["--dylib".to_owned(), "--inspector".to_owned()];
        let no_program = not_kept(&flags, &program);
        assert!(
            no_program.contains(r#"["--dylib", "--inspector"]"#)
                && no_program.contains(&program.display().to_string()),
            "{no_program}"
        );
        for err in [no_set, no_program] {
            for said in [
                "`features-build`",
                "scripts/ci-features-build.sh",
                "scripts/set-steps.txt",
            ] {
                assert!(err.contains(said), "{said}: {err}");
            }
        }
    }

    #[test]
    fn readelf_and_objdump_say_the_same_section_the_same() {
        let readelf = "\
Dynamic section at offset 0x1d38 contains 30 entries:
  Tag        Type                         Name/Value
 0x0000000000000001 (NEEDED)             Shared library: [libljos_dylib-0a1b2c3d4e5f6789.so]
 0x0000000000000001 (NEEDED)             Shared library: [libstd-9f8e7d6c5b4a3210.so]
 0x0000000000000001 (NEEDED)             Shared library: [libc.so.6]
 0x000000000000000f (RPATH)              Library rpath: [$ORIGIN/../lib]
";
        let objdump = "\
Dynamic Section:
  NEEDED               libljos_dylib-0a1b2c3d4e5f6789.so
  NEEDED               libstd-9f8e7d6c5b4a3210.so
  NEEDED               libc.so.6
  RPATH                $ORIGIN/../lib
";
        let want = Dynamic {
            needed: vec![
                "libljos_dylib-0a1b2c3d4e5f6789.so".into(),
                "libstd-9f8e7d6c5b4a3210.so".into(),
                "libc.so.6".into(),
            ],
            rpath: vec!["$ORIGIN/../lib".into()],
            runpath: vec![],
        };
        assert_eq!(Dynamic::from_readelf(readelf), want);
        assert_eq!(Dynamic::from_objdump(objdump), want);
        assert_eq!(
            want.needs_rust_libraries(),
            [
                "libljos_dylib-0a1b2c3d4e5f6789.so",
                "libstd-9f8e7d6c5b4a3210.so"
            ]
        );
    }

    #[test]
    fn a_runpath_is_told_from_an_rpath() {
        let readelf =
            " 0x000000000000001d (RUNPATH)            Library runpath: [$ORIGIN/../lib:/opt/lib]\n";
        let dynamic = Dynamic::from_readelf(readelf);
        assert!(dynamic.rpath.is_empty());
        assert_eq!(dynamic.runpath, ["$ORIGIN/../lib", "/opt/lib"]);
    }

    #[test]
    fn a_hash_stands_for_hex_digits_if_any_and_nothing_else_is_loose() {
        let runtime = pattern_of("lib/libljos_dylib<hash>.so").unwrap();
        assert!(runtime.is_match("lib/libljos_dylib-0a1b2c3d4e5f6789.so"));
        assert!(runtime.is_match("lib/libljos_dylib.so"));
        assert!(!runtime.is_match("lib/libljos_dylib-.so"));
        assert!(!runtime.is_match("lib/libljos_dylibX0a1b.so"));
        assert!(!runtime.is_match("lib/libljos_dylib-0a1b.so.old"));
    }

    #[test]
    fn a_library_is_told_by_its_name_with_or_without_a_hash() {
        assert!(is_library("libljos_dylib.so", RUNTIME));
        assert!(is_library("libljos_dylib-0a1b.so", RUNTIME));
        assert!(is_library("libstd-64f5f36fb0927694.so", STD));
        assert!(!is_library("libstd_detect-f99f.so", STD));
        assert!(!is_library("libljos_dylib-.so", RUNTIME));
        assert!(!is_library("libljos_dylib.so.1", RUNTIME));
    }

    #[test]
    fn a_program_is_named_by_every_part_and_where_each_ends() {
        let one = key(&[b"Main", b"Main.qml", b"Item {}"]);
        assert_eq!(one, key(&[b"Main", b"Main.qml", b"Item {}"]));
        assert_ne!(one, key(&[b"Main", b"Main.qml", b"Item { }"]));
        // The same bytes split another way are other files.
        assert_ne!(one, key(&[b"Main", b"Main.qmlItem", b" {}"]));
        assert_eq!(one.len(), 16);
    }

    #[test]
    fn a_program_is_kept_only_beside_its_own_runtime() {
        let set_of = |id: &str| {
            let set = tempfile::tempdir().unwrap();
            let modules = set.path().join("lib/ljos");
            std::fs::create_dir_all(&modules).unwrap();
            std::fs::write(modules.join("modules.json"), id).unwrap();
            set
        };
        let (kept, same, other) = (set_of("a"), set_of("a"), set_of("b"));
        let flags = ["--dylib".to_owned()];
        assert_eq!(one_runtime(&flags, kept.path(), same.path()), Ok(()));
        let err = one_runtime(&flags, kept.path(), other.path()).unwrap_err();
        assert!(
            err.contains("another runtime") && err.contains("scripts/set-parts.txt"),
            "{err}"
        );
    }

    #[test]
    fn the_log_says_which_modules_came_from_which_library() {
        let said = "\
warning: something else
info: module \"Qt.labs.lottieqt\" loaded from lib/ljos/libljos_lottie.so in 1.4 ms
info: modules \"A\", \"A.B\" loaded from /opt/mods/liba.so in 0.2 ms
info: module loaded from nowhere
";
        assert_eq!(
            loaded_in_log(said),
            [
                (
                    vec!["Qt.labs.lottieqt".to_owned()],
                    "lib/ljos/libljos_lottie.so".to_owned()
                ),
                (
                    vec!["A".to_owned(), "A.B".to_owned()],
                    "/opt/mods/liba.so".to_owned()
                ),
            ]
        );
    }

    #[test]
    fn a_library_is_named_by_a_module_of_its_own_by_what_it_provides_or_by_its_name() {
        let manifest = json!({ "modules": [
            { "name": "lottie", "file": "l.so", "uris": ["Qt.labs.lottieqt", "Ljos.Lottie"] },
            { "name": "jsonmodel", "file": "j.so", "uris": [],
              "types": ["Ljos.Models.JsonListModel"] },
            { "name": "xml", "file": "x.so", "uris": ["QtQml.XmlListModel"],
              "types": ["Ljos.Models.XmlListModel"] },
            { "name": "user-qml", "file": "c.so", "uris": [], "provides": ["compiler"] },
        ] });
        let named = |names: &[&str]| {
            let names: Vec<String> = names.iter().map(|n| (*n).to_owned()).collect();
            libraries_named(&manifest, &names)
        };
        let files = |files: &[&str]| -> Result<BTreeSet<String>, String> {
            Ok(files.iter().map(|f| format!("lib/ljos/{f}")).collect())
        };
        assert_eq!(named(&["Ljos.Lottie"]), files(&["l.so"]));
        assert_eq!(
            named(&["Qt.labs.lottieqt", "Ljos.Lottie"]),
            files(&["l.so"])
        );
        assert_eq!(
            named(&["jsonmodel", "QtQml.XmlListModel"]),
            files(&["j.so", "x.so"])
        );
        assert_eq!(named(&["compiler"]), files(&["c.so"]));
        assert_eq!(named(&[]), files(&[]));
        // Both add a type to it, so it says neither.
        assert!(named(&["Ljos.Models"]).is_err());
        assert!(named(&["Ljos.Timeline"]).is_err());
    }

    #[test]
    fn the_parts_of_a_set_are_named_for_each_kind() {
        assert!(set_parts("modules").split(',').any(|p| p == "lottie"));
        assert!(set_parts("pictures").split(',').any(|p| p == "webp"));
        for kind in ["modules", "pictures"] {
            assert!(!set_parts(kind).contains(' '), "{kind}: one word");
        }
        assert_eq!(set_parts("others"), "");
    }

    #[test]
    fn libraries_whose_copy_was_cut_short_are_not_taken_for_kept_ones() {
        let (set, out) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let modules = set.path().join(MODULES_DIR);
        fs::create_dir_all(&modules).unwrap();
        fs::write(modules.join("modules.json"), "a").unwrap();
        fs::write(modules.join("libljos_x.so"), "x").unwrap();
        // The manifest and a library of another build, and not the rest.
        let part = out.path().join("lib.part").join("ljos");
        fs::create_dir_all(&part).unwrap();
        fs::write(part.join("modules.json"), "a").unwrap();
        fs::write(part.join("libljos_old.so"), "o").unwrap();
        let flags = ["--dylib".to_owned()];
        assert_eq!(keep_libraries(&flags, out.path(), set.path()), Ok(()));
        let kept = out.path().join(MODULES_DIR);
        assert_eq!(fs::read(kept.join("libljos_x.so")).unwrap(), b"x");
        assert!(!kept.join("libljos_old.so").exists());
        assert!(!out.path().join("lib.part").exists());
        // Kept now, and compared by the next program's.
        assert_eq!(keep_libraries(&flags, out.path(), set.path()), Ok(()));
    }

    #[test]
    fn another_build_changes_the_set_id_and_nothing_else() {
        let mut library = b"ELF....".to_vec();
        library.extend_from_slice(MODULE_HEADER);
        let start = library.len();
        library.extend_from_slice(&[0x11; 32]);
        library.extend_from_slice(b"rest");
        let other = of_another_build(&library).unwrap();
        assert_eq!(other.len(), library.len());
        assert_eq!(other[start], 0x11 ^ 0xff);
        assert_eq!(other[..start], library[..start]);
        assert_eq!(other[start + 1..], library[start + 1..]);
        assert!(of_another_build(b"no header here").is_err());
    }

    #[test]
    fn a_thread_that_ran_for_less_than_a_tick_is_named_with_what_it_ran() {
        let threads = |list: &[(u32, &str, &str)]| {
            Threads(
                list.iter()
                    .map(|(tid, name, stat)| (*tid, Thread::parse(name, stat).unwrap()))
                    .collect(),
            )
        };
        let before = threads(&[
            (10, "packed-app", "500000000 2000 40\n"),
            (11, "worker", "1000 0 1\n"),
        ]);
        // 1.5 ms, under a 10 ms tick, and the main thread untouched.
        let after = threads(&[
            (10, "packed-app", "500000000 2000 40\n"),
            (11, "worker", "1501000 0 4\n"),
            (12, "late", "7000 0 1\n"),
        ]);
        assert_eq!(
            before.ran_until(&after),
            [
                "thread 11 \"worker\" ran 3 times for 1500 µs",
                "thread 12 \"late\" started and ran 1 times for 7 µs",
            ]
        );
        let gone = threads(&[
            (10, "packed-app", "500000000 2000 40\n"),
            (11, "worker", "1501000 0 4\n"),
        ]);
        assert_eq!(
            after.ran_until(&gone),
            ["thread 12 \"late\" ended"],
            "a thread that is gone is named; the others ran no more"
        );
        assert!(after.ran_until(&after).is_empty());
        // A kernel that keeps no run counts: the time on a CPU still tells.
        let uncounted = threads(&[(10, "packed-app", "500000000 2000 0\n")]);
        let later = threads(&[(10, "packed-app", "500004000 2000 0\n")]);
        assert_eq!(
            uncounted.ran_until(&later),
            ["thread 10 \"packed-app\" ran 0 times for 4 µs"]
        );
        assert!(Thread::parse("x", "1 2").is_err());
    }
}
