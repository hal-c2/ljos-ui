//! A packed application (`features/tooling/packed-log.feature`): the
//! scenario's project compiled into a pack, as a shipped program embeds
//! it, run by a program on the `ljos` facade, the `packed_log` example of
//! `ljos`. Its stderr is read, never read, read late or closed, and its
//! stdout, where a handler of its own writes the log, is read.

use std::{
    io::{BufRead, BufReader, Read},
    path::PathBuf,
    process::{Command, Stdio},
    sync::{Arc, Mutex},
    thread::JoinHandle,
    time::{Duration, Instant},
};

use ljos_child::Reaped;

use super::{App, Rig, lock};
use crate::backend::testrun;

/// How long a packed application may run before it is taken as stalled.
const LIMIT: Duration = Duration::from_secs(60);
/// How long stderr is left unread when it is read late: longer than the
/// application takes to log more than the pipe and the queue hold.
const LATE: Duration = Duration::from_secs(2);
/// The name of the thread that writes the errors (`ljos_runtime::stderr`).
const WRITER: &str = "ljos-stderr";

/// What becomes of the application's stderr.
#[derive(Clone, Copy, Debug)]
pub enum Errors {
    /// Read as it is written.
    Read,
    /// A pipe nobody reads.
    NeverRead,
    /// Read only after [`LATE`].
    ReadLate,
    /// Closed before the program starts.
    Closed,
}

/// The seed of the key a shaken program's updates are signed with, when
/// the program takes only those, and of another key. Fixed, so that a
/// failing scenario names the same keys each run.
const OWN_SEED: [u8; 32] = [1; 32];
const OTHER_SEED: [u8; 32] = [2; 32];

/// How an update a shaken program is given is signed (§7 S9).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Signing {
    /// Not signed.
    Unsigned,
    /// With the program's key.
    Own,
    /// With a key that is not the program's.
    Other,
    /// With the program's key, and changed after.
    OwnChanged,
}

impl Signing {
    /// `pack` as an update signed this way.
    fn apply(self, pack: Vec<u8>) -> Vec<u8> {
        use ljos_engine::update::signed;
        match self {
            Signing::Unsigned => pack,
            Signing::Own => signed::sign(&OWN_SEED, &pack),
            Signing::Other => signed::sign(&OTHER_SEED, &pack),
            Signing::OwnChanged => {
                let mut signed = signed::sign(&OWN_SEED, &pack);
                if let Some(last) = signed.last_mut() {
                    *last ^= 1;
                }
                signed
            }
        }
    }
}

/// How a shaken program takes its updates, as the scenario set it up.
#[derive(Clone, Debug, Default)]
pub(super) struct Updates {
    /// It was built with an update key and takes only updates signed
    /// with it.
    pub(super) signed_only: bool,
    /// How long an update runs on trial before it is promoted
    /// (`LJOS_UPDATE_TRIAL_MS`), when not the program's own.
    pub(super) trial_ms: Option<u64>,
}

/// What a run of the packed application is given besides its pack: the
/// application's own arguments, and variables set in its environment.
#[derive(Clone, Debug, Default)]
pub struct Given {
    pub args: Vec<String>,
    pub env: Vec<(String, String)>,
}

/// What the program does with the log, as `packed_log` takes it.
#[derive(Clone, Copy, Debug)]
pub enum Log {
    Stderr,
    Own,
    Setup,
    Kept,
}

impl Log {
    fn arg(self) -> &'static str {
        match self {
            Log::Stderr => "stderr",
            Log::Own => "own",
            Log::Setup => "setup",
            Log::Kept => "kept",
        }
    }
}

/// How the project is packed: as a build script packs it unless said
/// otherwise.
#[derive(Clone, Debug, Default)]
pub struct Packing {
    /// The kinds of files carried besides the QML, by extension; `None`
    /// for the build's own choice.
    pub kinds: Option<Vec<String>>,
    /// A file that does not compile is packed as a failure, where a build
    /// would stop.
    pub keep_failing: bool,
    /// The pack carries the sources, for a program whose users change it
    /// while it runs (`Options::with_sources`).
    pub sources: bool,
    /// The pack leaves out the files nothing reaches from `Main`, as a
    /// shaken build does (`Options::pack_reached`).
    pub shaken: bool,
    /// What the build keeps whatever reaches it (`Options::keeping`):
    /// files, pictures and types, as `--keep` names them.
    pub keep: Vec<String>,
    /// Whether the pack leaves out the files' descriptions (`///`
    /// comments): `Some(true)` strips them (`Options::stripping_docs`),
    /// `Some(false)` keeps them (`Options::keeping_docs`), `None` is the
    /// build's own choice, which strips them in a shaken pack.
    pub docs: Option<bool>,
    /// The locales whose catalogues a shaken pack carries
    /// (`Options::with_locales`); empty for every one.
    pub locales: Vec<String>,
    /// The fonts a shaken pack cuts to the characters its program writes
    /// out (`Options::subsetting_font`).
    pub subset: Vec<String>,
}

/// A packed application that ran to its end.
pub(super) struct Packed {
    took: Duration,
    output: String,
    errors: String,
}

impl Rig {
    /// The project compiled into a pack beside it, as `packing` says, and
    /// read back as the program reads it.
    pub(super) fn pack(&mut self, packing: &Packing) -> Result<PathBuf, String> {
        let on_error = if packing.keep_failing {
            ljos::dev::OnError::Record
        } else {
            ljos::dev::OnError::Fail
        };
        let source = ljos::dev::compile(self.dir.path(), None, on_error)
            .map_err(|e| format!("the project does not compile: {e}"))?;
        let options = options(packing);
        // Beside the pack, as a build writes it, and read back from the
        // file: what the scenario reads is what a reader of the file gets.
        // `ljos::dev::compile` with no Engine compiles against the table.
        let reach = options.reach(&source, &[self.dir.path()], &ljos_front::QtTypeOracle);
        let pack = if packing.shaken {
            options.pack_reached(&source, &[self.dir.path()], &reach)
        } else {
            options.pack(&source, &[self.dir.path()])
        }
        .map_err(|e| format!("the project cannot be packed: {e}"))?;
        let file: PathBuf = self.outside.path().join("app.pack");
        std::fs::write(&file, &pack).map_err(|e| format!("cannot write the pack: {e}"))?;
        let reach_file = ljos::build::reach_path(&file);
        let text = reach
            .to_json()
            .map_err(|e| format!("the reach cannot be written: {e}"))?;
        std::fs::write(&reach_file, text).map_err(|e| format!("cannot write the reach: {e}"))?;
        let text = std::fs::read_to_string(&reach_file)
            .map_err(|e| format!("cannot read the reach back: {e}"))?;
        self.reach = Some(
            ljos::build::Reach::from_json(&text)
                .map_err(|e| format!("the reach cannot be read: {e}"))?,
        );
        self.pack = Some(
            ljos_engine::MapSource::from_pack(&pack)
                .map_err(|e| format!("the pack cannot be read: {e}"))?,
        );
        self.packing = Some(packing.clone());
        Ok(file)
    }

    /// The project packed shaken, as a program built from it keeps it,
    /// run with an update made of the QML in its directory `update` and
    /// signed as `signing` says (docs/research/14-tree-shaking.md §7, S9).
    /// The update is made for the program as `ljos update` makes it, from
    /// the set the program kept, but not checked here: the program's own
    /// check is what the scenario sees.
    pub(super) fn run_updated(&mut self, update: &str, signing: Signing) -> Result<(), String> {
        let (kept, installed, engine, oracle) = self.kept()?;
        let file = self.update_file(update, signing, &installed, &engine, &oracle)?;
        let given = Given {
            args: Vec::new(),
            env: vec![
                ("LJOS_PACKED_KEPT".to_owned(), kept.display().to_string()),
                ("LJOS_PACKED_UPDATE".to_owned(), file.display().to_string()),
            ],
        };
        self.run_packed(Log::Stderr, Errors::Read, &given)
    }

    /// The shaken program started with its updates in slots beside the
    /// project (`App::update_slots`), the update in the directory
    /// `update` signed as `signing` says staged first when one is given,
    /// and the slots rolled back first when `roll_back` (§7 S9).
    pub(super) fn start_slotted(
        &mut self,
        update: Option<(&str, Signing)>,
        roll_back: bool,
    ) -> Result<(), String> {
        let (kept, installed, engine, oracle) = self.kept()?;
        let slots = self.outside.path().join("slots");
        let mut env = vec![
            ("LJOS_PACKED_KEPT".to_owned(), kept.display().to_string()),
            ("LJOS_PACKED_SLOTS".to_owned(), slots.display().to_string()),
        ];
        if let Some((update, signing)) = update {
            let file = self.update_file(update, signing, &installed, &engine, &oracle)?;
            env.push(("LJOS_PACKED_STAGE".to_owned(), file.display().to_string()));
        }
        if roll_back {
            env.push(("LJOS_PACKED_ROLL_BACK".to_owned(), "1".to_owned()));
        }
        if let Some(ms) = self.updates.trial_ms {
            env.push((ljos_engine::update::TRIAL_MS_VAR.to_owned(), ms.to_string()));
        }
        let given = Given {
            args: Vec::new(),
            env,
        };
        self.run_packed(Log::Stderr, Errors::Read, &given)
    }

    /// The project packed shaken, and the set a program built from it
    /// kept, written in the form the program carries in `modules.rs`'s
    /// `KEPT`, which `App::update` reads.
    fn kept(
        &mut self,
    ) -> Result<
        (
            PathBuf,
            ljos_engine::update::Installed,
            ljos_engine::Engine,
            ljos::build::EngineOracle,
        ),
        String,
    > {
        let mut packing = self.packing.clone().unwrap_or_default();
        packing.shaken = true;
        self.pack(&packing)?;
        let engine = ljos::engine();
        let oracle = ljos::build::EngineOracle::from_engine(&engine);
        // The rig packs shaken by `pack_reached`; the kept set is a build
        // that shakes by types, what `mise run bundle` asks for, read as
        // the build reads it: compiled and reached against the engine, as
        // the update is, not against the table the rig packs with.
        let mut options = options(&packing).with_shake(ljos::build::Shake::Types);
        if self.updates.signed_only {
            let key = ljos_engine::update::signed::public_key(&OWN_SEED);
            options = options
                .with_update_key(&ljos_engine::update::signed::to_hex(&key))
                .map_err(|e| format!("the update key is refused: {e}"))?;
        }
        let built = ljos::dev::compile(self.dir.path(), Some(&engine), ljos::dev::OnError::Fail)
            .map_err(|e| format!("the project does not compile against the engine: {e}"))?;
        let reach = options.reach(&built, &[self.dir.path()], &oracle);
        let installed = options.installed(&engine, &reach, &oracle);
        let kept = self.outside.path().join("kept.bin");
        std::fs::write(&kept, installed.to_binary())
            .map_err(|e| format!("cannot write the kept set: {e}"))?;
        Ok((kept, installed, engine, oracle))
    }

    /// The update made of the QML in the directory `update` for the
    /// program that kept `installed`, signed as `signing` says, in a file
    /// beside the project.
    fn update_file(
        &self,
        update: &str,
        signing: Signing,
        installed: &ljos_engine::update::Installed,
        engine: &ljos_engine::Engine,
        oracle: &ljos::build::EngineOracle,
    ) -> Result<PathBuf, String> {
        let dir = self.dir.path().join(update);
        let source = ljos::dev::compile(&dir, Some(engine), ljos::dev::OnError::Fail)
            .map_err(|e| format!("the update does not compile: {e}"))?;
        let (pack, _) = ljos::build::Options::for_installed(installed)
            .update_pack(&source, &[dir.as_path()], engine, oracle)
            .map_err(|e| format!("the update cannot be packed: {e}"))?;
        let file = self.outside.path().join("update.pack");
        std::fs::write(&file, signing.apply(pack))
            .map_err(|e| format!("cannot write the update: {e}"))?;
        Ok(file)
    }

    /// The project compiled into a pack beside it, as it was last packed
    /// (a build script's way when it was not), and the program that runs a
    /// pack.
    fn packed_command(&mut self, log: Log, given: &Given) -> Result<Command, String> {
        let packing = self.packing.clone().unwrap_or_default();
        let file = self.pack(&packing)?;
        let bin = testrun::example_bin("LJOS_PACKED_LOG_BIN", "ljos", "packed_log")
            .map_err(|e| e.to_string())?;
        // As `Rig::command` runs `ljos`: no display, no session bus.
        let mut command = Command::new(bin);
        // Before what the scenario gives it, which it keeps.
        super::suite_task::as_the_author(&mut command, &self.runner);
        command
            .arg(file)
            .args(["Main", log.arg()])
            .args(if given.args.is_empty() {
                &[][..]
            } else {
                &["--"][..]
            })
            .args(&given.args)
            .envs(given.env.iter().map(|(k, v)| (k, v)))
            .current_dir(self.dir.path())
            .env(
                "DBUS_SESSION_BUS_ADDRESS",
                format!(
                    "unix:path={}",
                    self.outside.path().join("no-session-bus").display()
                ),
            )
            .env_remove("WAYLAND_DISPLAY")
            .env_remove("DISPLAY")
            .stdin(Stdio::null());
        Ok(command)
    }

    /// Runs the packed application to its end, at most [`LIMIT`].
    pub(super) fn run_packed(
        &mut self,
        log: Log,
        errors: Errors,
        given: &Given,
    ) -> Result<(), String> {
        self.packed = None;
        let mut command = self.packed_command(log, given)?;
        let mut command = match errors {
            Errors::Closed => {
                let mut sh = Command::new("sh");
                sh.args(["-c", r#"exec "$0" "$@" 2>&-"#])
                    .arg(command.get_program())
                    .args(command.get_args())
                    .current_dir(self.dir.path())
                    .stdin(Stdio::null());
                for (key, value) in command.get_envs() {
                    match value {
                        Some(value) => sh.env(key, value),
                        None => sh.env_remove(key),
                    };
                }
                sh
            }
            _ => {
                command.stderr(Stdio::piped());
                command
            }
        };
        let started = Instant::now();
        let mut child = Reaped::spawn(command.stdout(Stdio::piped()))
            .map_err(|e| format!("cannot start the packed application: {e}"))?;
        let output = child.stdout.take().map(|out| read_all(out, Duration::ZERO));
        // A pipe nobody reads is held open, so that a write to it blocks
        // once it is full instead of failing.
        let mut held = None;
        let read = match errors {
            Errors::Read => child.stderr.take().map(|err| read_all(err, Duration::ZERO)),
            Errors::ReadLate => child.stderr.take().map(|err| read_all(err, LATE)),
            Errors::NeverRead => {
                held = child.stderr.take();
                None
            }
            Errors::Closed => None,
        };
        let status = loop {
            if let Some(status) = child
                .try_wait()
                .map_err(|e| format!("cannot wait for the packed application: {e}"))?
            {
                break status;
            }
            if started.elapsed() > LIMIT {
                let _ = child.stop();
                return Err(format!(
                    "the packed application did not end in {} s",
                    LIMIT.as_secs()
                ));
            }
            std::thread::sleep(Duration::from_millis(10));
        };
        let took = started.elapsed();
        drop(held);
        let output = joined(output);
        let errors = joined(read);
        if !status.success() {
            return Err(format!(
                "the packed application failed ({status}); it wrote:\n{output}\n{errors}"
            ));
        }
        self.packed = Some(Packed {
            took,
            output,
            errors,
        });
        Ok(())
    }

    /// Starts the packed application, its log on stderr, and leaves it
    /// running: the application the steps of a started one look at.
    pub(super) fn start_packed(&mut self) -> Result<(), String> {
        self.server = None;
        self.app = None;
        let mut command = self.packed_command(Log::Stderr, &Given::default())?;
        let mut child = Reaped::spawn(command.stdout(Stdio::null()).stderr(Stdio::piped()))
            .map_err(|e| format!("cannot start the packed application: {e}"))?;
        let stderr = child
            .stderr
            .take()
            .ok_or("the packed application has no errors to read")?;
        let errors = Arc::new(Mutex::new(Vec::new()));
        {
            let errors = Arc::clone(&errors);
            std::thread::spawn(move || {
                for line in BufReader::new(stderr).lines() {
                    let Ok(line) = line else { break };
                    lock(&errors).push(line);
                }
            });
        }
        self.app = Some(App {
            child,
            errors,
            desktop: None,
            bus_from: None,
            errors_from: 0,
            wakes_from: None,
            wakes_counted_at: None,
            token_file: PathBuf::new(),
            burst: None,
            kept: None,
        });
        Ok(())
    }

    pub(super) fn packed(&self) -> Result<&Packed, String> {
        self.packed.as_ref().ok_or_else(|| {
            "the packed application has not run; use `When the packed application runs`".to_owned()
        })
    }
}

impl Packed {
    pub(super) fn errors(&self) -> &str {
        &self.errors
    }

    pub(super) fn output(&self) -> &str {
        &self.output
    }

    pub(super) fn took(&self) -> Duration {
        self.took
    }
}

/// The build's options `packing` says, as a build script sets them.
fn options(packing: &Packing) -> ljos::build::Options {
    let options = if packing.sources {
        ljos::build::Options::new().with_sources()
    } else {
        ljos::build::Options::new().without_sources()
    };
    // A pack built for the reach is a shaken build's, as `--shake types`
    // makes it: one that does not shake leaves nothing out.
    let options = if packing.shaken {
        options.with_shake(ljos::build::Shake::Types)
    } else {
        options
    };
    let mut options = match &packing.kinds {
        Some(kinds) => options.with_files(kinds.iter().map(String::as_str)),
        None => options,
    };
    for pattern in &packing.keep {
        options = options.keeping(pattern.as_str());
    }
    if !packing.locales.is_empty() {
        options = options.with_locales(packing.locales.iter().map(String::as_str));
    }
    for pattern in &packing.subset {
        options = options.subsetting_font(pattern.as_str());
    }
    match packing.docs {
        Some(true) => options.stripping_docs(),
        Some(false) => options.keeping_docs(),
        None => options,
    }
}

/// Whether the started application has a thread that writes its errors.
pub(super) fn has_writer(app: &App) -> Result<bool, String> {
    Ok(app.wakes()?.values().any(|(name, _)| name == WRITER))
}

/// Reads `from` to its end on a thread of its own, after `wait`.
fn read_all(mut from: impl Read + Send + 'static, wait: Duration) -> JoinHandle<String> {
    std::thread::spawn(move || {
        std::thread::sleep(wait);
        let mut bytes = Vec::new();
        let _ = from.read_to_end(&mut bytes);
        String::from_utf8_lossy(&bytes).into_owned()
    })
}

fn joined(reader: Option<JoinHandle<String>>) -> String {
    reader
        .and_then(|reader| reader.join().ok())
        .unwrap_or_default()
}
