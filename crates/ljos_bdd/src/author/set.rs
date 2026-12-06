//! A set as `mise run bundle --dylib` lays it out (step D1 of
//! docs/research/15-runtime-modules.md): a program in `bin/`, and in
//! `lib/` the shared runtime and Rust's standard library it loads. The
//! scenarios read what is in the set, what the program's dynamic section
//! asks the loader for, and what two of its programs share once they run.
//!
//! The set is built once for the whole run, or named by `LJOS_DYLIB_SET`
//! for a runner with no Rust to build it with, as `LJOS_BIN` names `ljos`.

use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::OnceLock,
    time::{Duration, Instant},
};

use ljos_child::Reaped;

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
/// CPU time that has not moved for this long is a program gone idle.
const QUIET: Duration = Duration::from_millis(400);
/// How often the CPU time is read while waiting for that.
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
        let bin = dir.join("bin");
        let mut programs = fs::read_dir(&bin)
            .map_err(|e| format!("the set {} has no bin/: {e}", dir.display()))?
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

/// Lays the set out from [`APP`] with the bundle, where the bundle puts a
/// set when it is given no place, and says where: the last line it prints
/// is `<set>: <n> bytes in 3 files (…)`.
fn laid_out() -> Result<PathBuf, String> {
    let root = testrun::workspace_root();
    let out = Command::new(root.join("mise-tasks/bundle"))
        .arg(root.join(APP))
        .arg("--dylib")
        .current_dir(&root)
        // A path is the bundle's own, not one typed where mise was started.
        .env_remove("MISE_ORIGINAL_CWD")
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
fn files_below(dir: &Path, prefix: &str, into: &mut Vec<String>) -> Result<(), String> {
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

/// Waits until the copy has used no CPU time for [`QUIET`]: started, its
/// first frame laid out, and asleep until something happens.
fn settle(copy: &str, child: &mut Reaped, errors: &Path) -> Result<(), String> {
    let started = Instant::now();
    let mut last = None;
    let mut since = Instant::now();
    while started.elapsed() < SETTLE {
        if let Some(status) = child
            .try_wait()
            .map_err(|e| format!("cannot wait for the {copy} copy: {e}"))?
        {
            let said = fs::read_to_string(errors).unwrap_or_default();
            return Err(format!(
                "the {copy} copy of the set's program ended ({status}) before it went idle:\n{said}"
            ));
        }
        let used = cpu_ticks(child.id())?;
        if last != Some(used) {
            last = Some(used);
            since = Instant::now();
        } else if since.elapsed() >= QUIET {
            return Ok(());
        }
        std::thread::sleep(SAMPLE);
    }
    Err(format!(
        "the {copy} copy of the set's program was still busy after {SETTLE:?}"
    ))
}

/// User and system time, fields 14 and 15 of `/proc/<pid>/stat`, counted
/// after the name, which may itself hold spaces and parentheses.
fn cpu_ticks(pid: u32) -> Result<u64, String> {
    let stat = fs::read_to_string(format!("/proc/{pid}/stat"))
        .map_err(|e| format!("cannot read how busy process {pid} is: {e}"))?;
    let after = stat
        .rsplit_once(')')
        .map(|(_, after)| after)
        .ok_or_else(|| format!("/proc/{pid}/stat has no name: {stat}"))?;
    let fields: Vec<&str> = after.split_whitespace().collect();
    let tick = |i: usize| fields.get(i).and_then(|f| f.parse::<u64>().ok());
    match (tick(11), tick(12)) {
        (Some(user), Some(system)) => Ok(user + system),
        _ => Err(format!("/proc/{pid}/stat has no CPU times: {stat}")),
    }
}

#[cfg(test)]
mod tests {
    use super::{Dynamic, RUNTIME, STD, is_library, pattern_of};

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
}
