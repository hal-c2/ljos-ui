//! A command of the author's caught half way through what it does to the
//! project's files (features/tooling/migrate-interrupted.feature): someone
//! saves a file under it, or it is stopped.
//!
//! The command is held still (`SIGSTOP`) while the step acts, so what the
//! step finds of the files is what the command meets when it goes on. Only
//! the moment it is held at is a race, and a command that is over by then
//! fails the step, which says so.
//!
//! A program that reads one file and writes it back is over too soon for
//! that, so there the file itself says when it is read ([`SavedOnceRead`]).

use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread::JoinHandle,
};

use super::{Files, Rig, Slot, text_of};

/// A signal that ends a command.
#[derive(Clone, Copy, Debug)]
pub enum End {
    /// Ctrl-C, which the command may see.
    Interrupt,
    /// `kill -9`, which it cannot.
    Kill,
}

/// A file of the project that is saved with another text the moment a
/// program has begun to read it, which reads the old one to its end all the
/// same, as it would of a file it has open.
///
/// Until then a pipe is in the file's place. A pipe is opened to be written
/// only once somebody opens it to read, so the moment is known and not
/// guessed: the new text takes the name first, and the reader is given the
/// old one after.
pub(super) struct SavedOnceRead {
    name: String,
    /// Said when the program the file was for is over.
    over: Arc<AtomicBool>,
    saver: JoinHandle<Result<(), String>>,
}

impl SavedOnceRead {
    /// Saves `source` as the project's file `name`, at `path`, once it is
    /// read. `beside` is a directory of the same disk, for the text to wait
    /// in.
    #[cfg(unix)]
    fn arm(name: &str, path: PathBuf, beside: &Path, source: &str) -> Result<Self, String> {
        use std::{ffi::CString, os::unix::ffi::OsStrExt as _};

        let failed = |e: std::io::Error| format!("cannot have {name:?} saved once it is read: {e}");
        let was = fs::read(&path).map_err(failed)?;
        let new = beside.join("saved-once-read");
        fs::write(&new, text_of(source) + "\n").map_err(failed)?;
        fs::remove_file(&path).map_err(failed)?;
        let pipe = CString::new(path.as_os_str().as_bytes()).map_err(|e| e.to_string())?;
        // SAFETY: `pipe` is a string that ends in a zero, for as long as the
        // call is.
        if unsafe { libc::mkfifo(pipe.as_ptr(), 0o600) } != 0 {
            return Err(failed(std::io::Error::last_os_error()));
        }
        let over = Arc::new(AtomicBool::new(false));
        let (told, saved) = (Arc::clone(&over), name.to_owned());
        let saver = std::thread::spawn(move || save_once_read(&saved, &path, &new, &was, &told));
        Ok(Self {
            name: name.to_owned(),
            over,
            saver,
        })
    }

    #[cfg(not(unix))]
    fn arm(name: &str, _: PathBuf, _: &Path, _: &str) -> Result<Self, String> {
        Err(format!(
            "{name:?} cannot be saved once it is read on this system"
        ))
    }

    /// The program is over: whether it had read the file.
    pub(super) fn finish(self) -> Result<(), String> {
        self.over.store(true, Ordering::Relaxed);
        let Self { name, saver, .. } = self;
        saver
            .join()
            .map_err(|_| format!("{name:?} could not be saved"))?
    }
}

/// Waits for the pipe at `path` to be read, until `over`, puts the file
/// `new` in its place and gives the reader `was`.
#[cfg(unix)]
fn save_once_read(
    name: &str,
    path: &Path,
    new: &Path,
    was: &[u8],
    over: &AtomicBool,
) -> Result<(), String> {
    use std::{
        io::Write as _,
        os::{fd::AsRawFd as _, unix::fs::OpenOptionsExt as _},
        time::Duration,
    };

    let failed = |e: std::io::Error| format!("cannot save {name:?} once it is read: {e}");
    let mut pipe = loop {
        // Without a reader this fails, where it would otherwise wait for one
        // that may never come.
        let opened = fs::OpenOptions::new()
            .write(true)
            .custom_flags(libc::O_NONBLOCK)
            .open(path);
        match opened {
            Ok(pipe) => break pipe,
            Err(e) if e.raw_os_error() != Some(libc::ENXIO) => return Err(failed(e)),
            Err(_) if over.load(Ordering::Relaxed) => {
                fs::rename(new, path).map_err(failed)?;
                return Err(format!("{name:?} was not read"));
            }
            Err(_) => std::thread::sleep(Duration::from_millis(1)),
        }
    };
    fs::rename(new, path).map_err(failed)?;
    // A text longer than a pipe holds waits for the reader.
    // SAFETY: it takes numbers, and `pipe` is open for as long as the call is.
    if unsafe { libc::fcntl(pipe.as_raw_fd(), libc::F_SETFL, libc::O_WRONLY) } == -1 {
        return Err(failed(std::io::Error::last_os_error()));
    }
    pipe.write_all(was).map_err(failed)
}

impl Slot {
    /// Saves `source` as the project's file `name` as soon as the next
    /// program the author runs, or the next tool the agent calls, has begun
    /// to read it; what that reads is the file as it is now.
    ///
    /// # Errors
    /// There is no such file, or another is to be saved already.
    pub fn save_once_read(
        &mut self,
        files: &Files,
        name: &str,
        source: &str,
    ) -> Result<(), String> {
        let rig = self.rig(files)?;
        if rig.saved_once_read.is_some() {
            return Err("one file at a time is saved once it is read".to_owned());
        }
        let path = rig.path(name)?;
        let armed = SavedOnceRead::arm(name, path, rig.outside.path(), source)?;
        rig.saved_once_read = Some(armed);
        rig.written.insert(name.to_owned(), source.to_owned());
        Ok(())
    }

    /// Runs `ljos …` in the project, and saves `source` as the project's
    /// file `name` as soon as there is a file `once`.
    ///
    /// # Errors
    /// The command cannot be run, was over before that, or had written
    /// `name` by then.
    pub fn run_and_save(
        &mut self,
        files: &Files,
        line: &str,
        once: &str,
        (name, source): (&str, &str),
    ) -> Result<(), String> {
        let rig = self.rig(files)?;
        let (once, path) = (rig.path(once)?, rig.path(name)?);
        let failed = |e: std::io::Error| format!("cannot save {name:?}: {e}");
        let before = fs::read(&path).map_err(failed)?;
        rig.run_midway(line, &|| once.symlink_metadata().is_ok(), |_| {
            if fs::read(&path).ok().as_ref() != Some(&before) {
                return Err(format!("`{line}` had written {name:?} already"));
            }
            fs::write(&path, text_of(source) + "\n").map_err(failed)
        })?;
        rig.written.insert(name.to_owned(), source.to_owned());
        Ok(())
    }

    /// Runs `ljos …` in the project, and ends it with `end` as soon as the
    /// file `name` is not as it was. Its status is then the one a shell
    /// gives where the signal ended it.
    ///
    /// # Errors
    /// The command cannot be run, or was over before that.
    pub fn run_and_end(
        &mut self,
        files: &Files,
        line: &str,
        name: &str,
        end: End,
    ) -> Result<(), String> {
        let rig = self.rig(files)?;
        let path = rig.path(name)?;
        let before = fs::read(&path).map_err(|e| format!("cannot read {name:?}: {e}"))?;
        let changed = || fs::read(&path).ok().as_ref() != Some(&before);
        rig.run_midway(line, &changed, |running| running.end(end))
    }

    /// Whether the project holds the files the scenario gave, as it gave
    /// them, and nothing else.
    ///
    /// # Errors
    /// What differs.
    pub fn holds_what_was_given(&mut self, files: &Files) -> Result<(), String> {
        let rig = self.rig(files)?;
        let mut there = below(rig.dir.path())?;
        let mut wrong = Vec::new();
        for (name, source) in files {
            match there.remove(name) {
                None => wrong.push(format!("{name:?} is gone")),
                Some(text) if text != (text_of(source) + "\n").as_bytes() => {
                    let text = String::from_utf8_lossy(&text);
                    wrong.push(format!("{name:?} is now:\n{text}"));
                }
                Some(_) => {}
            }
        }
        wrong.extend(there.keys().map(|name| format!("{name:?} was not given")));
        if wrong.is_empty() {
            return Ok(());
        }
        let more = wrong.len().saturating_sub(5);
        wrong.truncate(5);
        Err(format!("{}\nand {more} more", wrong.join("\n")))
    }

    /// Whether no file of the project has a name that ends in `end`.
    ///
    /// # Errors
    /// One does.
    pub fn has_none_ending(&mut self, files: &Files, end: &str) -> Result<(), String> {
        let there = below(self.rig(files)?.dir.path())?;
        let found: Vec<_> = there.keys().filter(|name| name.ends_with(end)).collect();
        match found[..] {
            [] => Ok(()),
            [first, ..] => Err(format!("the project has {}, {first:?} first", found.len())),
        }
    }
}

/// Every file below `dir`, by its path from there, with what it holds. A
/// link is one with what it leads to.
fn below(dir: &Path) -> Result<BTreeMap<String, Vec<u8>>, String> {
    let failed = |path: &Path, e: std::io::Error| format!("cannot read {}: {e}", path.display());
    let mut files = BTreeMap::new();
    let mut dirs: Vec<PathBuf> = vec![dir.to_owned()];
    while let Some(at) = dirs.pop() {
        for entry in fs::read_dir(&at).map_err(|e| failed(&at, e))? {
            let entry = entry.map_err(|e| failed(&at, e))?;
            let path = entry.path();
            if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
                dirs.push(path);
                continue;
            }
            let name = path.strip_prefix(dir).unwrap_or(&path);
            let name = name.to_string_lossy().into_owned();
            files.insert(name, fs::read(&path).map_err(|e| failed(&path, e))?);
        }
    }
    Ok(files)
}

/// A command held still.
#[cfg(unix)]
struct Held(libc::pid_t);

#[cfg(unix)]
impl Held {
    /// Holds the process `pid`, a child that was not waited for yet. It is
    /// still, or it has ended, once this returns.
    fn hold(pid: u32) -> Result<Self, String> {
        let held = Self(libc::pid_t::try_from(pid).map_err(|e| e.to_string())?);
        held.send(libc::SIGSTOP)?;
        // SAFETY: a signal's description is numbers, which may be zero.
        let mut how: libc::siginfo_t = unsafe { std::mem::zeroed() };
        // Left to be waited for, as whoever started the child does.
        let what = libc::WSTOPPED | libc::WEXITED | libc::WNOWAIT;
        // SAFETY: `how` is there to be written for as long as the call is.
        if unsafe { libc::waitid(libc::P_PID, pid, &raw mut how, what) } != 0 {
            return Err(failed("cannot wait for the command to stand still"));
        }
        Ok(held)
    }

    fn end(&self, end: End) -> Result<(), String> {
        self.send(match end {
            End::Interrupt => libc::SIGINT,
            End::Kill => libc::SIGKILL,
        })
    }

    fn go_on(self) -> Result<(), String> {
        self.send(libc::SIGCONT)
    }

    fn send(&self, signal: libc::c_int) -> Result<(), String> {
        // SAFETY: it takes two numbers. The process is a child that was not
        // waited for, so its number is no other's.
        if unsafe { libc::kill(self.0, signal) } == 0 {
            Ok(())
        } else {
            Err(failed("cannot signal the command"))
        }
    }
}

#[cfg(unix)]
fn failed(what: &str) -> String {
    format!("{what}: {}", std::io::Error::last_os_error())
}

#[cfg(unix)]
impl Rig {
    /// Runs `line` in the project, and once `reached` says so, holds it
    /// still for as long as `act` takes.
    fn run_midway(
        &mut self,
        line: &str,
        reached: &dyn Fn() -> bool,
        act: impl FnOnce(&Held) -> Result<(), String>,
    ) -> Result<(), String> {
        use std::{
            os::unix::process::ExitStatusExt as _,
            time::{Duration, Instant},
        };

        use super::{ANSWER, Ran, Reaped};

        let start = |e: std::io::Error| format!("cannot start `{line}`: {e}");
        // A file, as nobody reads a pipe while the command runs.
        let said = tempfile::NamedTempFile::new().map_err(start)?;
        let (command, _desktop) = self.command(line, None)?;
        let mut command = self.in_a_shell(&command);
        command.stdout(said.reopen().map_err(start)?);
        let mut child = Reaped::spawn(&mut command).map_err(start)?;
        let output = || fs::read_to_string(said.path()).unwrap_or_default();
        let ended = || format!("`{line}` was over before it was caught:\n{}", output());
        let wait = |e: std::io::Error| format!("cannot wait for `{line}`: {e}");

        let since = Instant::now();
        while !reached() {
            if child.try_wait().map_err(wait)?.is_some() {
                return Err(ended());
            }
            if since.elapsed() > ANSWER {
                return Err(format!("`{line}` did not get there in {ANSWER:?}"));
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        let held = Held::hold(child.id())?;
        if child.try_wait().map_err(wait)?.is_some() {
            return Err(ended());
        }
        act(&held)?;
        held.go_on()?;
        let status = child.finish().map_err(wait)?;
        let by_signal = || status.signal().map(|signal| 128 + signal);
        self.ran = Some(Ran {
            status: (status.code().or_else(by_signal))
                .ok_or_else(|| format!("`{line}` ended without a status"))?,
            output: output(),
            stdout: None,
        });
        Ok(())
    }
}

#[cfg(not(unix))]
struct Held;

#[cfg(not(unix))]
impl Held {
    fn end(&self, _: End) -> Result<(), String> {
        Ok(())
    }
}

#[cfg(not(unix))]
impl Rig {
    fn run_midway(
        &mut self,
        line: &str,
        _: &dyn Fn() -> bool,
        _: impl FnOnce(&Held) -> Result<(), String>,
    ) -> Result<(), String> {
        Err(format!("`{line}` cannot be held still on this system"))
    }
}
