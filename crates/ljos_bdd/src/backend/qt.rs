//! The Qt oracle (ARCHITECTURE.md §18.3).
//!
//! Qt cannot be driven interactively from a child process, so this backend is
//! a recorder: it keeps the scenario's operations as a JSON program and, when
//! a step needs an answer (`get`, `call`, `log`, ...), replays the whole
//! program in a freshly generated `driver.qml` run by `qml6` and reads the
//! observations back. Replay keeps scenarios independent and deterministic at
//! the cost of ~0.1-0.3 s per question. Nothing here polls: a run is one
//! process that the backend waits for.

use std::{
    collections::BTreeMap,
    fs,
    io::{BufRead, BufReader},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{
        Arc,
        atomic::{AtomicU32, Ordering},
        mpsc,
    },
    thread,
    time::{Duration, Instant},
};

use ljos_child::Reaped;
use serde_json::{Value, json};

use super::{
    A11yNode, Assistive, Backend, BackendError, Environment, Files, Input, LogEntry, LogLevel,
    Platform, PointerStep, QmlFile, Result, Tooling,
    rfb::{Chord, Endpoint, HeldStep, Rfb, SCREEN, char_keysym},
};
use crate::web::{Held, WebServer};

/// Marks the driver's result line among ordinary Qt log output.
const MARKER: &str = "@@ljos@@";
/// The driver's request for the input of the op with the index that follows.
const INPUT_MARKER: &str = "@@input@@";
/// What Qt's browser has in the `user-agent` it sends, and Ljós's has not.
const WEB_ENGINE: &str = "QtWebEngine";
/// The input platform's start-up notice, a warning that no scenario caused.
const VNC_NOTICE: &str = "QVncServer created on port";

/// What the driver gets only in a run that sends input: the handler that
/// sees the pointer move ending each input step (see `rfb.rs`).
///
/// The two pixels that move lands on are the driver's own, on the window's
/// content item above everything the scenario shows. A modal popup's
/// overlay is the driver's sibling there, and it takes every hover beneath
/// it, the driver's and the content item's included: a handler anywhere
/// lower never saw the move, and the run waited until it timed out (#1365).
/// An item that takes hover hides it from the items under it, so the spot
/// is as small as the move: the scenario never sees the pointer there.
const INPUT_HANDLER: &str = r"    Item {
        parent: driver.Window.window ? driver.Window.window.contentItem : driver
        x: driver.width - 2
        y: driver.height - 1
        width: 2
        height: 1
        z: Number.MAX_VALUE
        HoverHandler {
            onPointChanged: {
                var p = point.scenePosition
                if (driver.waiting && p.y === driver.height - 1 && p.x === driver.width - 2 + driver.acks % 2) {
                    driver.waiting = false
                    driver.acks++
                    driver.run()
                }
            }
        }
    }
";
/// What the driver gets besides in a run that holds the pointer down across
/// steps. Such a step cannot end with the move to the corner pixel: with the
/// button down that move would be part of the drag. Handlers see the step's
/// own event instead and go on once Qt has delivered it.
///
/// Both sit where a popup cannot hide the event from them (#1365). The
/// press, move and release reach an item above everything, a popup's
/// overlay included, whose handler takes a passive grab: that takes nothing
/// from what is beneath. A hover is watched from the window's content item,
/// the ancestor of the driver and of every popup alike, since an item above
/// that took the hover would hide it from the scenario's own. Where a modal
/// popup's dim covers the target no handler sees a hover, as no item
/// beneath the dim does.
const HELD_HANDLER: &str = r#"    function heldDone() { expect = null; waiting = false; Qt.callLater(run) }
    function heldAt(p) { return p.x === expect.x && p.y === expect.y }
    HoverHandler {
        parent: driver.Window.window ? driver.Window.window.contentItem : driver
        onPointChanged: {
            var e = driver.expect
            if (driver.waiting && e && e.step === "hover" && driver.heldAt(point.scenePosition)) driver.heldDone()
        }
    }
    Item {
        parent: driver.Window.window ? driver.Window.window.contentItem : driver
        width: driver.width
        height: driver.height
        z: Number.MAX_VALUE
        PointHandler {
            onActiveChanged: {
                var e = driver.expect
                if (driver.waiting && e && e.step === (active ? "press" : "release")) driver.heldDone()
            }
            onPointChanged: {
                var e = driver.expect
                if (active && driver.waiting && e && e.step === "move" && driver.heldAt(point.scenePosition)) driver.heldDone()
            }
        }
    }
"#;
/// The ops that are input, sent over the input channel. `driver.qml`
/// stops at the same ones and waits for the acknowledgement.
const INPUT_OPS: [&str; 5] = ["key", "pointer", "type", "double", "drag"];
static RUN_ID: AtomicU32 = AtomicU32::new(0);

const DRIVER_TEMPLATE: &str = include_str!("driver.qml");

#[derive(Debug)]
pub struct QtBackend {
    qml: String,
    dir: Option<PathBuf>,
    files: BTreeMap<String, String>,
    /// `.ts` sources by file name; released next to the driver before a run.
    translations: BTreeMap<String, String>,
    /// Files that are not QML (images), written beside the QML files.
    resources: BTreeMap<String, Vec<u8>>,
    program: Vec<Value>,
    /// Expressions of `bind` ops, emitted as functions in the driver.
    binders: Vec<String>,
    /// Last replay, valid while `program.len()` matches.
    cache: Option<(usize, Run)>,
    /// `QT_QUICK_CONTROLS_STYLE` for the run.
    controls_style: Option<String>,
    /// `-style` on qml6's command line.
    command_line_style: Option<String>,
    /// The scenario's controls configuration file and variables.
    controls_conf: Option<String>,
    controls_vars: Vec<(String, String)>,
    /// The locale variables of the run; `None` is `LANG=en_US.UTF-8`.
    locale_env: Option<Vec<(String, String)>>,
    /// What the scenario's web server holds back from a first request.
    held: Option<Arc<Held>>,
}

#[derive(Debug, Clone)]
struct Run {
    results: Vec<Value>,
    log: Vec<LogEntry>,
}

/// The variables a program's locale is read from.
const LOCALE_VARS: [&str; 7] = [
    "LANG",
    "LANGUAGE",
    "LC_ALL",
    "LC_MESSAGES",
    "LC_NUMERIC",
    "LC_TIME",
    "LC_COLLATE",
];

impl Default for QtBackend {
    fn default() -> Self {
        Self::new()
    }
}

impl QtBackend {
    #[must_use]
    pub fn new() -> Self {
        Self {
            qml: std::env::var("QML6").unwrap_or_else(|_| "qml6".into()),
            dir: None,
            files: BTreeMap::new(),
            translations: BTreeMap::new(),
            resources: BTreeMap::new(),
            program: Vec::new(),
            binders: Vec::new(),
            cache: None,
            controls_style: None,
            command_line_style: None,
            controls_conf: None,
            controls_vars: Vec::new(),
            locale_env: None,
            held: None,
        }
    }

    fn work_dir(&mut self) -> Result<PathBuf> {
        if let Some(d) = &self.dir {
            return Ok(d.clone());
        }
        let d = std::env::temp_dir().join(format!(
            "ljos-bdd-qt-{}-{}",
            std::process::id(),
            RUN_ID.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(&d)?;
        self.dir = Some(d.clone());
        Ok(d)
    }

    fn push(&mut self, op: Value) {
        self.program.push(op);
        self.cache = None;
    }

    /// Replay the program and return the observation of its last op.
    fn run(&mut self) -> Result<Run> {
        if let Some((n, run)) = &self.cache
            && *n == self.program.len()
        {
            return Ok(run.clone());
        }
        let dir = self.work_dir()?;
        for (name, source) in &self.files {
            // `look/Palette.qml`: a file of a directory the scenario imports.
            if let Some(parent) = dir.join(name).parent() {
                fs::create_dir_all(parent)?;
            }
            fs::write(dir.join(name), source)?;
        }
        for (name, bytes) in &self.resources {
            if let Some(parent) = dir.join(name).parent() {
                fs::create_dir_all(parent)?;
            }
            fs::write(dir.join(name), bytes)?;
        }
        self.release_translations(&dir)?;
        let program = serde_json::to_string(&self.program)
            .map_err(|e| BackendError::Failed(e.to_string()))?;
        let binders: String = self
            .binders
            .iter()
            .enumerate()
            // `with (self)` lets the expression name the target's properties unqualified,
            // exactly as a binding written inside the object would.
            .map(|(i, e)| {
                format!("    function bind{i}(self) {{ return Qt.binding(function() {{ with (self) {{ return ({e}); }} }}); }}\n")
            })
            .collect();
        let driver = DRIVER_TEMPLATE
            .replace("/*PROGRAM*/[]", &program)
            .replace("/*BINDERS*/", &binders)
            .replace(
                "/*INPUT*/\n",
                if self.sends_input() {
                    INPUT_HANDLER
                } else {
                    ""
                },
            )
            .replace(
                "/*HELD*/\n",
                if self.has_pointer_steps() {
                    HELD_HANDLER
                } else {
                    ""
                },
            )
            .replace("/*DIR*/\"\"", &json!(file_url(&dir)).to_string())
            .replace(
                "/*GRAB*/\"\"",
                &json!(dir.join("grab.png").to_string_lossy()).to_string(),
            );
        let driver_path = dir.join("driver.qml");
        fs::write(&driver_path, driver)?;

        let waited: u64 = self.program.iter().filter_map(|o| o["ms"].as_u64()).sum();
        // This run asks for everything for the first time.
        if let Some(held) = &self.held {
            held.forget(WEB_ENGINE);
        }
        let stderr = self.spawn(&driver_path, Duration::from_millis(20_000 + waited))?;
        let run = parse_stderr(&stderr)?;
        self.cache = Some((self.program.len(), run.clone()));
        Ok(run)
    }

    /// Qt loads translations only from `.qm` files, so each staged `.ts` is
    /// compiled by Qt's own `lrelease`, to where `qml6` looks for the
    /// catalogue of the UI language: `i18n/qml_<language>.qm` beside the
    /// main file. The `.qm` is an opaque artefact of the oracle; nothing
    /// here reads it.
    fn release_translations(&self, dir: &Path) -> Result<()> {
        if self.translations.is_empty() {
            return Ok(());
        }
        let out_dir = dir.join("i18n");
        fs::create_dir_all(&out_dir)?;
        for (name, ts) in &self.translations {
            let language = ts_language(ts).ok_or_else(|| {
                BackendError::Failed(format!("{name}: the TS element has no language attribute"))
            })?;
            let ts_path = dir.join(name);
            fs::write(&ts_path, ts)?;
            let qm = out_dir.join(format!("qml_{language}.qm"));
            let tool = lrelease();
            let out = Command::new(&tool)
                .arg(&ts_path)
                .arg("-qm")
                .arg(&qm)
                .stdin(Stdio::null())
                .output()
                .map_err(|e| BackendError::Failed(format!("cannot start {tool}: {e}")))?;
            if !out.status.success() {
                return Err(BackendError::Failed(format!(
                    "{tool} rejected {name}: {}{}",
                    String::from_utf8_lossy(&out.stdout),
                    String::from_utf8_lossy(&out.stderr)
                )));
            }
        }
        Ok(())
    }

    /// Whether the program presses keys or clicks. Only then does the replay
    /// run on Qt's `vnc` platform, the one that takes input (`rfb.rs`); every
    /// other scenario stays on `offscreen`.
    fn sends_input(&self) -> bool {
        self.program
            .iter()
            .any(|op| op["op"].as_str().is_some_and(|o| INPUT_OPS.contains(&o)))
    }

    /// Whether the program holds the pointer down across steps, or moves it
    /// with no button down.
    fn has_pointer_steps(&self) -> bool {
        self.program.iter().any(|op| op["step"].is_string())
    }

    /// Whether the button is down after the program as recorded so far.
    fn button_down(&self) -> bool {
        self.program
            .iter()
            .rev()
            .find_map(|op| op["step"].as_str())
            .is_some_and(|step| step == "press" || step == "move")
    }

    /// Where a step of a held pointer left the pointer, when it was the
    /// last input. Any other input leaves it at the corner pixel.
    fn pointer_at(&self) -> Option<(u64, u64)> {
        let last = self
            .program
            .iter()
            .rev()
            .find(|op| op["op"].as_str().is_some_and(|o| INPUT_OPS.contains(&o)))?;
        last["step"].as_str()?;
        last["x"].as_u64().zip(last["y"].as_u64())
    }

    /// Input that ends with the acknowledgement move cannot be sent while
    /// the button is down: the move would let go.
    fn refuse_while_button_down(&self) -> Result<()> {
        if self.button_down() {
            return Err(BackendError::Unsupported {
                backend: "qt",
                what: "other input while the pointer is held down",
            });
        }
        Ok(())
    }

    /// Sends what the op at `index` asks for, then the acknowledgement move.
    fn send_input(&self, rfb: &mut Rfb, index: usize) -> Result<()> {
        let op = self
            .program
            .get(index)
            .ok_or_else(|| BackendError::Failed(format!("the driver asked for input {index}")))?;
        match op["op"].as_str() {
            Some("key") => {
                let chord = Chord::parse(op["chord"].as_str().unwrap_or_default())
                    .map_err(BackendError::Failed)?;
                rfb.press(&chord)?;
            }
            Some("pointer") if op["step"].is_string() => {
                let at = |k: &str| op[k].as_u64().and_then(|v| u16::try_from(v).ok());
                let step = op["step"].as_str().and_then(HeldStep::parse);
                let (step, (x, y)) = step.zip(at("x").zip(at("y"))).ok_or_else(|| {
                    BackendError::Failed(format!("op {index} is no step of a held pointer"))
                })?;
                rfb.held(step, x, y)?;
            }
            Some("pointer") => {
                let at = |k: &str| op[k].as_u64().and_then(|v| u16::try_from(v).ok());
                let (x, y) = at("x").zip(at("y")).ok_or_else(|| {
                    BackendError::Failed(format!("op {index} has no pointer position"))
                })?;
                let mask = op["button"]
                    .as_u64()
                    .and_then(|b| u8::try_from(b).ok())
                    .unwrap_or(1);
                rfb.click(mask, x, y)?;
            }
            Some("double") => {
                let at = |k: &str| op[k].as_u64().and_then(|v| u16::try_from(v).ok());
                let (x, y) = at("x").zip(at("y")).ok_or_else(|| {
                    BackendError::Failed(format!("op {index} has no pointer position"))
                })?;
                let count = op["count"].as_u64().map_or(2, |c| c.clamp(2, 3) as u8);
                rfb.clicks(count, x, y)?;
            }
            Some("drag") => {
                let at = |k: &str| op[k].as_u64().and_then(|v| u16::try_from(v).ok());
                let ends = at("x").zip(at("y")).zip(at("x2").zip(at("y2")));
                let (from, to) = ends.ok_or_else(|| {
                    BackendError::Failed(format!("op {index} has no pointer positions"))
                })?;
                rfb.drag(from, to)?;
            }
            Some("type") => rfb.type_text(op["text"].as_str().unwrap_or_default())?,
            other => {
                return Err(BackendError::Failed(format!(
                    "the driver asked for input at op {index}, which is {other:?}"
                )));
            }
        }
        Ok(())
    }

    fn spawn(&self, driver: &Path, timeout: Duration) -> Result<String> {
        let input = if self.sends_input() {
            Some(Endpoint::choose()?)
        } else {
            None
        };
        let platform = input
            .as_ref()
            .map_or_else(|| "offscreen".to_owned(), Endpoint::platform);
        let mut command = input
            .as_ref()
            .map_or_else(|| Command::new(&self.qml), |i| i.command(&self.qml));
        match &self.controls_style {
            Some(style) => command.env("QT_QUICK_CONTROLS_STYLE", style),
            None => command.env_remove("QT_QUICK_CONTROLS_STYLE"),
        };
        oracle_env(&mut command, driver.parent().unwrap_or(driver), &platform)?;
        if let Some(text) = &self.controls_conf {
            let path = driver.with_file_name("qtquickcontrols2.conf");
            fs::write(&path, text)?;
            command.env("QT_QUICK_CONTROLS_CONF", path);
        }
        for (k, v) in &self.controls_vars {
            command.env(k, v);
        }
        if let Some(vars) = &self.locale_env {
            command.env_remove("LANG");
            for (k, v) in vars {
                command.env(k, v);
            }
        }
        command.arg(driver);
        if let Some(name) = &self.command_line_style {
            command.arg("-style").arg(name);
        }
        // Killed on every way out, a failed `try_wait` as much as a timeout.
        let mut child = Reaped::spawn(
            command
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::piped()),
        )
        .map_err(|e| BackendError::Failed(format!("cannot start {}: {e}", self.qml)))?;
        let pipe = child.stderr.take().expect("stderr is piped");
        // Read on a thread so a chatty app cannot fill the pipe while we wait.
        // The driver's requests for input come out of the same pipe; they are
        // passed on as they arrive and kept out of the log.
        let (requests, wanted) = mpsc::channel::<usize>();
        let reader = thread::spawn(move || {
            let mut text = String::new();
            let mut pipe = BufReader::new(pipe);
            let mut line = Vec::new();
            while pipe.read_until(b'\n', &mut line).is_ok_and(|n| n > 0) {
                let l = String::from_utf8_lossy(&line);
                if let Some((_, index)) = l.split_once(INPUT_MARKER) {
                    if let Ok(index) = index.trim().parse() {
                        let _ = requests.send(index);
                    }
                } else if !l.contains(VNC_NOTICE) {
                    text.push_str(&l);
                }
                line.clear();
            }
            text
        });
        let deadline = Instant::now() + timeout;
        let mut rfb: Option<Rfb> = None;
        // The input op the driver last asked for: a run that times out
        // says where it stood, since a bare timeout names no cause (#1365).
        let mut asked: Option<usize> = None;
        let outcome = loop {
            if child.try_wait()?.is_some() {
                break Ok(());
            }
            if Instant::now() > deadline {
                break Err(None);
            }
            match wanted.recv_timeout(Duration::from_millis(5)) {
                Ok(index) => {
                    asked = Some(index);
                    let sent = input
                        .as_ref()
                        .ok_or_else(|| BackendError::Failed("input on a run without it".into()))
                        .and_then(|endpoint| {
                            if rfb.is_none() {
                                rfb = Some(Rfb::connect(endpoint, deadline)?);
                            }
                            let rfb = rfb.as_mut().expect("just connected");
                            self.send_input(rfb, index)
                        });
                    if let Err(e) = sent {
                        break Err(Some(e));
                    }
                }
                Err(mpsc::RecvTimeoutError::Timeout) => {}
                // The pipe closed: the process is on its way out.
                Err(mpsc::RecvTimeoutError::Disconnected) => {
                    thread::sleep(Duration::from_millis(5));
                }
            }
        };
        // Ended before the reader is joined: its pipe closes only then.
        if outcome.is_err() {
            let _ = child.stop();
        }
        // Its log is what the run is judged by: a reader that panicked
        // leaves no outcome to report, which is not an empty log.
        let text = reader
            .join()
            .map_err(|_| BackendError::Failed("the reader of qml6's log panicked".into()))?;
        match outcome {
            Ok(()) => Ok(text),
            Err(Some(e)) => Err(e),
            Err(None) => Err(BackendError::Failed(timed_out(
                timeout,
                asked.map(|i| (i, self.program.get(i).unwrap_or(&Value::Null))),
                &text,
            ))),
        }
    }

    /// Record `op`, replay, and return the record of that op.
    fn ask(&mut self, op: Value) -> Result<Value> {
        self.push(op);
        let run = self.run()?;
        let record = run
            .results
            .get(self.program.len() - 1)
            .cloned()
            .ok_or_else(|| BackendError::Failed("driver stopped before answering".into()))?;
        match record["error"].as_str() {
            Some(e) => Err(BackendError::Failed(e.to_owned())),
            None => Ok(record["value"].clone()),
        }
    }
}

impl Drop for QtBackend {
    fn drop(&mut self) {
        if let Some(d) = &self.dir {
            let _ = fs::remove_dir_all(d);
        }
    }
}

/// What a run that timed out says: where the driver stood, and what qml6
/// logged until then.
fn timed_out(timeout: Duration, asked: Option<(usize, &Value)>, log: &str) -> String {
    let mut message = format!("qml6 timed out after {timeout:?}");
    match asked {
        Some((index, op)) => message.push_str(&format!(
            ": the driver waited on input op {index} {op}, which was sent; the event that \
             ends it never reached the driver's handler, so something in the window took it"
        )),
        None => message.push_str(
            ": the driver asked for no input and never printed its result, so it was \
             still at an op that did not finish",
        ),
    }
    // The end of the log is where the run stopped.
    let lines: Vec<&str> = log.lines().collect();
    let tail = &lines[lines.len().saturating_sub(LOG_TAIL)..];
    if !tail.is_empty() {
        message.push_str("\nqml6's log, at its end:\n");
        message.push_str(&tail.join("\n"));
    }
    message
}

/// The lines of qml6's log a timed out run reports.
const LOG_TAIL: usize = 20;

/// Qt 6's `lrelease`. Distributions that also ship Qt 5 put the Qt 5 tool
/// first on the path, so the Qt 6 names are tried before the bare one.
fn lrelease() -> String {
    if let Ok(tool) = std::env::var("LRELEASE") {
        return tool;
    }
    let candidates = ["lrelease6", "lrelease-qt6", "/usr/lib/qt6/bin/lrelease"];
    candidates
        .iter()
        .find(|c| {
            Command::new(c)
                .arg("-version")
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status()
                .is_ok_and(|s| s.success())
        })
        .map_or_else(|| "lrelease".to_owned(), |c| (*c).to_owned())
}

/// The `language` attribute of the `TS` element.
fn ts_language(ts: &str) -> Option<String> {
    let (_, after) = ts.split_once("<TS")?;
    let (tag, _) = after.split_once('>')?;
    let (_, rest) = tag.split_once("language=\"")?;
    let (language, _) = rest.split_once('"')?;
    (!language.is_empty()).then(|| language.to_owned())
}

fn file_url(p: &Path) -> String {
    format!("{}/", ljos_engine::file_url(p))
}

/// Split Qt's stderr into driver observations and log entries.
/// The environment every run of the Qt oracle has, whoever runs it (the
/// scenario backend here, the differential fuzzer in `ljos_fuzz`): one
/// expectation per program, whatever the developer's desktop, locale or
/// clock. `dir` is the program's own directory.
///
/// # Errors
/// When the program's home cannot be made in `dir`.
pub fn oracle_env(command: &mut Command, dir: &Path, platform: &str) -> std::io::Result<()> {
    super::own_home(command, dir)?;
    // The style is the scenario's, never the developer's.
    command
        .env_remove("QT_QUICK_CONTROLS_CONF")
        .env_remove("QT_QUICK_CONTROLS_FALLBACK_STYLE");
    // The developer's own locale stays out.
    for k in LOCALE_VARS {
        command.env_remove(k);
    }
    command
        .env("LANG", "en_US.UTF-8")
        .env("QT_FORCE_STDERR_LOGGING", "1")
        .env("QT_QPA_PLATFORM", platform)
        .env("QT_QUICK_BACKEND", "software")
        .env("QT_MESSAGE_PATTERN", "%{type}|%{message}")
        // A module the program writes (`Kit/qmldir`) is found by its
        // name from the program's own directory.
        .env("QML_IMPORT_PATH", dir)
        .env("TZ", "UTC")
        // The desktop's settings stay out: a platform theme that reads
        // them would give the controls a dark palette on a desktop that
        // prefers one.
        .env("GSETTINGS_BACKEND", "memory")
        // A platform theme the desktop names (`gtk3`, say) hands Qt its
        // accent colour, and every palette colour made from it (PdfStyle's
        // selectionColor) would be the machine's, not Qt's own.
        .env_remove("QT_QPA_PLATFORMTHEME");
    // Chromium's sandbox needs namespaces a test machine may not grant;
    // the pages here are the scenario's own.
    if std::env::var_os("QTWEBENGINE_CHROMIUM_FLAGS").is_none() {
        command.env("QTWEBENGINE_CHROMIUM_FLAGS", "--no-sandbox");
    }
    Ok(())
}

/// The level of a line Qt logged under `QT_MESSAGE_PATTERN="%{type}|…"`.
#[must_use]
pub fn log_level(kind: &str) -> LogLevel {
    match kind {
        "warning" => LogLevel::Warning,
        "critical" | "fatal" => LogLevel::Critical,
        "info" => LogLevel::Info,
        _ => LogLevel::Debug,
    }
}

fn parse_stderr(stderr: &str) -> Result<Run> {
    let mut results = None;
    let mut log: Vec<LogEntry> = Vec::new();
    for line in stderr.lines() {
        let Some((kind, msg)) = line.split_once('|') else {
            // Continuation of a multi-line message.
            if let Some(last) = log.last_mut() {
                last.message.push('\n');
                last.message.push_str(line);
            }
            continue;
        };
        if let Some(json) = msg.strip_prefix(MARKER) {
            results =
                Some(serde_json::from_str::<Vec<Value>>(json).map_err(|e| {
                    BackendError::Failed(format!("driver produced invalid JSON: {e}"))
                })?);
            continue;
        }
        log.push(LogEntry {
            level: log_level(kind),
            message: msg.to_owned(),
        });
    }
    let results = results.ok_or_else(|| {
        BackendError::Failed(format!(
            "qml6 printed no result (is Qt 6 installed?). stderr:\n{stderr}"
        ))
    })?;
    Ok(Run { results, log })
}

impl Backend for QtBackend {
    fn name(&self) -> &'static str {
        "qt"
    }

    fn load(&mut self, files: &[QmlFile], entry: &str) -> Result<()> {
        for f in files {
            self.files.insert(f.name.clone(), f.source.clone());
        }
        // Loading reports component errors through the result, so ask.
        self.ask(json!({"op": "load", "file": entry})).map(drop)
    }

    fn set(&mut self, object: &str, property: &str, value: &Value) -> Result<()> {
        self.ask(json!({"op": "set", "obj": object, "prop": property, "value": value}))
            .map(drop)
    }

    fn bind(&mut self, object: &str, property: &str, expression: &str) -> Result<()> {
        self.binders.push(expression.to_owned());
        let id = self.binders.len() - 1;
        self.ask(json!({"op": "bind", "obj": object, "prop": property, "binder": id}))
            .map(drop)
    }

    fn get(&mut self, object: &str, property: &str) -> Result<Value> {
        self.ask(json!({"op": "read", "obj": object, "prop": property}))
    }

    fn call(&mut self, object: &str, method: &str, args: &[Value]) -> Result<Value> {
        self.ask(json!({"op": "call", "obj": object, "method": method, "args": args}))
    }

    fn exists(&mut self, object: &str) -> Result<bool> {
        Ok(self
            .ask(json!({"op": "exists", "obj": object}))?
            .as_bool()
            .unwrap_or(false))
    }

    fn advance(&mut self, ms: u64) -> Result<()> {
        // Recorded only: the replay performs the wait where it belongs in time.
        self.push(json!({"op": "wait", "ms": ms}));
        Ok(())
    }

    fn replays(&self) -> bool {
        true
    }

    fn served_by(&mut self, web: &WebServer) {
        self.held = Some(web.held());
    }

    fn click(&mut self, _: &str, _: &str) -> Result<()> {
        Err(BackendError::Unsupported {
            backend: "qt",
            what: "click by role and name needs the accessibility bridge",
        })
    }

    fn key(&mut self, chord: &str) -> Result<()> {
        // Recorded only, like a wait; a chord the oracle cannot type is
        // reported by the step that names it.
        Chord::parse(chord).map_err(BackendError::Failed)?;
        self.refuse_while_button_down()?;
        self.push(json!({"op": "key", "chord": chord}));
        Ok(())
    }

    fn pointer(&mut self, step: PointerStep, x: f64, y: f64) -> Result<()> {
        let (x, y) = on_screen(x, y)?;
        let held = self.button_down();
        let step = match step {
            PointerStep::Press if held => {
                return Err(BackendError::Failed(
                    "the pointer is pressed already".into(),
                ));
            }
            PointerStep::Release if !held => {
                return Err(BackendError::Failed("the pointer is not pressed".into()));
            }
            PointerStep::Press => HeldStep::Press,
            PointerStep::Release => HeldStep::Release,
            PointerStep::Move if held => HeldStep::Move,
            PointerStep::Move => HeldStep::Hover,
        };
        let moves = matches!(step, HeldStep::Move | HeldStep::Hover);
        if moves && self.pointer_at() == Some((u64::from(x), u64::from(y))) {
            // A move to where the pointer is, is no event: nothing would
            // acknowledge it.
            self.push(json!({"op": "nop"}));
            return Ok(());
        }
        self.push(json!({"op": "pointer", "step": step.name(), "x": x, "y": y}));
        Ok(())
    }

    fn a11y_tree(&mut self) -> Result<A11yNode> {
        Err(BackendError::Unsupported {
            backend: "qt",
            what: "default accessible names need a QAccessible helper",
        })
    }

    fn log(&mut self) -> Result<Vec<LogEntry>> {
        // A `log` question is a no-op op so the replay ends exactly here.
        self.push(json!({"op": "nop"}));
        Ok(self.run()?.log)
    }

    fn grab(&mut self) -> Result<Vec<u8>> {
        self.ask(json!({"op": "grab"}))?;
        let path = self.work_dir()?.join("grab.png");
        Ok(fs::read(path)?)
    }

    fn as_input(&mut self) -> Option<&mut dyn Input> {
        Some(self)
    }

    fn as_assistive(&mut self) -> Option<&mut dyn Assistive> {
        Some(self)
    }

    fn as_files(&mut self) -> Option<&mut dyn Files> {
        Some(self)
    }

    fn as_environment(&mut self) -> Option<&mut dyn Environment> {
        Some(self)
    }

    fn as_platform(&mut self) -> Option<&mut dyn Platform> {
        Some(self)
    }

    fn as_tooling(&mut self) -> Option<&mut dyn Tooling> {
        Some(self)
    }
}

impl Input for QtBackend {
    fn key_hold(&mut self, _: &str, _: u32) -> Result<()> {
        Err(BackendError::Unsupported {
            backend: "qt",
            what: "auto-repeat: the input platform does not mark repeated presses",
        })
    }

    fn window_active(&mut self, active: bool) -> Result<()> {
        self.push(json!({"op": "active", "value": active}));
        Ok(())
    }

    /// A click of the left mouse button: what the input platform can send,
    /// and what a touch becomes for a `MouseArea` or a `TapHandler`.
    fn touch(&mut self, x: f64, y: f64) -> Result<()> {
        let inside = |v: f64| (0.0..f64::from(SCREEN)).contains(&v);
        if !inside(x) || !inside(y) {
            return Err(BackendError::Failed(format!(
                "{x}, {y} is outside the {SCREEN} pixel window"
            )));
        }
        self.refuse_while_button_down()?;
        self.push(json!({"op": "pointer", "x": x as u16, "y": y as u16}));
        Ok(())
    }

    fn type_text(&mut self, text: &str) -> Result<()> {
        if let Some(c) = text.chars().find(|c| char_keysym(*c).is_none()) {
            return Err(BackendError::Failed(format!(
                "the Qt oracle cannot type {c:?}"
            )));
        }
        self.refuse_while_button_down()?;
        self.push(json!({"op": "type", "text": text}));
        Ok(())
    }

    /// Through QtTest, as touches are: the input platform gives a mouse
    /// event no modifiers, whatever keys are down (checked on Qt 6.11).
    fn click_holding(&mut self, modifiers: &str, x: f64, y: f64) -> Result<()> {
        let mut held = 0;
        for m in modifiers.split('+').filter(|m| !m.is_empty()) {
            held |= match m.to_ascii_lowercase().as_str() {
                "shift" => 0x0200_0000,
                "ctrl" => 0x0400_0000,
                "alt" => 0x0800_0000,
                "meta" => 0x1000_0000,
                _ => {
                    return Err(BackendError::Failed(format!(
                        "unknown modifier {m:?} in {modifiers:?}"
                    )));
                }
            };
        }
        let (x, y) = on_screen(x, y)?;
        self.refuse_while_button_down()?;
        self.push(json!({"op": "click", "x": x, "y": y, "modifiers": held}));
        Ok(())
    }

    fn click_button(&mut self, button: super::OtherButton, x: f64, y: f64) -> Result<()> {
        let (x, y) = on_screen(x, y)?;
        self.refuse_while_button_down()?;
        // RFB's button mask: 2 is the middle button, 4 the right.
        let mask = match button {
            super::OtherButton::Right => 4,
            super::OtherButton::Middle => 2,
        };
        self.push(json!({"op": "pointer", "x": x, "y": y, "button": mask}));
        Ok(())
    }

    fn clicks(&mut self, count: u8, x: f64, y: f64) -> Result<()> {
        let (x, y) = on_screen(x, y)?;
        self.refuse_while_button_down()?;
        self.push(json!({"op": "double", "x": x, "y": y, "count": count}));
        Ok(())
    }

    fn drag(&mut self, from: (f64, f64), to: (f64, f64)) -> Result<()> {
        let (x, y) = on_screen(from.0, from.1)?;
        let (x2, y2) = on_screen(to.0, to.1)?;
        self.refuse_while_button_down()?;
        self.push(json!({"op": "drag", "x": x, "y": y, "x2": x2, "y2": y2}));
        Ok(())
    }

    /// QtTest's touch events, which go through the window as a touch
    /// screen's do; the input platform carries one pointer only.
    fn touch_frames(&mut self, frames: &[super::TouchFrame]) -> Result<()> {
        let mut out = Vec::new();
        for frame in frames {
            let mut points = Vec::new();
            for &(id, x, y) in frame {
                let (x, y) = on_screen(x, y)?;
                points.push(json!([id, x, y]));
            }
            out.push(Value::Array(points));
        }
        self.refuse_while_button_down()?;
        self.push(json!({"op": "touches", "frames": out}));
        Ok(())
    }

    fn wheel(&mut self, _: (f64, f64), _: super::WheelBy) -> Result<()> {
        // RFB has wheel buttons (4 and 5), and Qt's `vnc` platform makes no
        // event of them (checked on Qt 6.11).
        Err(BackendError::Unsupported {
            backend: "qt",
            what: "wheel events: the input platform has none",
        })
    }

    fn compose(&mut self, _: &str) -> Result<()> {
        Err(BackendError::Unsupported {
            backend: "qt",
            what: "an input method: the input platform has none",
        })
    }

    fn input_method_holds(&mut self, _: &super::HeldText) -> Result<()> {
        Err(BackendError::Unsupported {
            backend: "qt",
            what: "an input method: the input platform has none",
        })
    }

    fn input_method_geometry(&mut self) -> Result<Option<super::InputMethodGeometry>> {
        Err(BackendError::Unsupported {
            backend: "qt",
            what: "an input method: the input platform has none",
        })
    }

    fn commit(&mut self, _: &str) -> Result<()> {
        Err(BackendError::Unsupported {
            backend: "qt",
            what: "an input method: the input platform has none",
        })
    }
}

impl Assistive for QtBackend {
    fn a11y_focus(&mut self, _: &str, _: &str) -> Result<()> {
        Err(BackendError::Unsupported {
            backend: "qt",
            what: "an assistive technology's requests need the accessibility bridge",
        })
    }
}

impl Files for QtBackend {
    fn resource(&mut self, name: &str, bytes: &[u8]) -> Result<()> {
        self.resources.insert(name.to_owned(), bytes.to_vec());
        self.cache = None;
        Ok(())
    }
}

impl Environment for QtBackend {
    fn controls_style(&mut self, name: &str) -> Result<()> {
        self.controls_style = Some(name.to_owned());
        self.cache = None;
        Ok(())
    }

    fn command_line_style(&mut self, name: &str) -> Result<()> {
        self.command_line_style = Some(name.to_owned());
        self.cache = None;
        Ok(())
    }

    fn controls_configuration(&mut self, text: &str) -> Result<()> {
        self.controls_conf = Some(text.to_owned());
        self.cache = None;
        Ok(())
    }

    fn controls_variable(&mut self, name: &str, value: &str) -> Result<()> {
        self.controls_vars.push((name.to_owned(), value.to_owned()));
        self.cache = None;
        Ok(())
    }

    fn resolve_urls_on_assignment(&mut self, value: &str) -> Result<()> {
        self.controls_variable("QML_COMPAT_RESOLVE_URLS_ON_ASSIGNMENT", value)
    }

    fn locale_environment(&mut self, vars: &[(String, String)]) -> Result<()> {
        self.locale_env = Some(vars.to_vec());
        self.cache = None;
        Ok(())
    }

    // Qt's profile has its storage once it is made: a view of it never
    // waits for it.
    fn profile_ready(&mut self, _storage_name: &str) -> Result<()> {
        Ok(())
    }

    // Qt always reads the machine's fonts.
    fn system_fonts(&mut self) -> Result<()> {
        Ok(())
    }

    // qml6 takes its key bindings from the desktop, and its `offscreen` and
    // `vnc` platforms ask none: they have the Windows column, whatever the
    // machine (Ctrl+K deletes nothing there, as on Windows).
    fn key_bindings(&mut self, platform: ljos_quick::keys::Platform) -> Result<()> {
        match platform {
            ljos_quick::keys::Platform::Windows => Ok(()),
            _ => Err(BackendError::NotImplemented(
                "another platform's key bindings",
            )),
        }
    }

    fn translation(&mut self, name: &str, ts: &str) -> Result<()> {
        if !name.ends_with(".ts") {
            return Err(BackendError::NotImplemented("a catalogue Qt does not read"));
        }
        self.translations.insert(name.to_owned(), ts.to_owned());
        self.cache = None;
        Ok(())
    }

    fn set_ui_language(&mut self, language: &str) -> Result<()> {
        self.ask(json!({"op": "language", "value": language}))
            .map(drop)
    }
}

impl Platform for QtBackend {
    fn xhr_local_read(&mut self) -> Result<()> {
        self.controls_vars
            .push(("QML_XHR_ALLOW_FILE_READ".to_owned(), "1".to_owned()));
        self.cache = None;
        Ok(())
    }

    fn set_clipboard(&mut self, text: &str) -> Result<()> {
        self.ask(json!({"op": "copy", "value": text})).map(drop)
    }

    fn set_clipboard_html(&mut self, html: &str) -> Result<()> {
        self.ask(json!({"op": "copyHtml", "value": html})).map(drop)
    }

    fn clipboard(&mut self) -> Result<String> {
        Ok(self
            .ask(json!({"op": "paste"}))?
            .as_str()
            .unwrap_or_default()
            .to_owned())
    }
}

impl Tooling for QtBackend {
    fn run_tests(
        &mut self,
        files: &[QmlFile],
        run: &super::testrun::TestRun,
    ) -> Result<super::testrun::TestReport> {
        super::testrun::run_qt(files, run)
    }
}

/// A point of the window in whole pixels, as the input channel sends it.
fn on_screen(x: f64, y: f64) -> Result<(u16, u16)> {
    let inside = |v: f64| (0.0..f64::from(SCREEN)).contains(&v);
    if !inside(x) || !inside(y) {
        return Err(BackendError::Failed(format!(
            "{x}, {y} is outside the {SCREEN} pixel window"
        )));
    }
    Ok((x as u16, y as u16))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stderr_splits_results_and_log() {
        let err = "warning|x.qml:3: Binding loop detected\nsecond line\ndebug|hello\ndebug|@@ljos@@[{\"value\":1}]\n";
        let run = parse_stderr(err).unwrap();
        assert_eq!(run.results.len(), 1);
        assert_eq!(run.log.len(), 2);
        assert_eq!(run.log[0].level, LogLevel::Warning);
        assert_eq!(
            run.log[0].message,
            "x.qml:3: Binding loop detected\nsecond line"
        );
    }

    #[test]
    fn each_run_has_its_first_request_held() {
        let server = WebServer::start().unwrap();
        let held = server.held();
        let mut qt = QtBackend::new();
        // It never runs: what comes before it does is what counts.
        qt.qml = "ljos-bdd-no-such-program".to_owned();
        qt.served_by(&server);
        let agents = ["QtWebEngine/6.11.2 Chrome/140", "Chrome/156"];
        for agent in agents {
            assert!(held.first(agent, "/a.html"));
        }
        qt.run().unwrap_err();
        assert!(held.first(agents[0], "/a.html"));
        assert!(!held.first(agents[1], "/a.html"), "it was not run again");
    }

    #[test]
    fn language_comes_from_the_ts_element() {
        let ts = "<?xml version=\"1.0\"?>\n<!DOCTYPE TS>\n<TS version=\"2.1\" language=\"is_IS\">\n</TS>";
        assert_eq!(ts_language(ts).as_deref(), Some("is_IS"));
        assert_eq!(ts_language("<TS version=\"2.1\">"), None);
    }

    #[test]
    fn a_timeout_names_the_input_the_driver_waited_on() {
        let op = json!({ "op": "key", "chord": "Ctrl+K" });
        let message = timed_out(Duration::from_secs(20), Some((3, &op)), "debug|opened\n");
        assert!(message.starts_with("qml6 timed out after 20s: the driver waited on input op 3"));
        assert!(message.contains(r#""chord":"Ctrl+K""#), "{message}");
        assert!(
            message.ends_with("qml6's log, at its end:\ndebug|opened"),
            "{message}"
        );
    }

    #[test]
    fn a_timeout_without_input_says_so_and_keeps_the_end_of_the_log() {
        let log: String = (0..30).map(|i| format!("debug|line {i}\n")).collect();
        let message = timed_out(Duration::from_secs(20), None, &log);
        assert!(message.contains("asked for no input"), "{message}");
        assert!(!message.contains("line 9\n"), "{message}");
        assert!(message.ends_with("debug|line 29"), "{message}");
        assert_eq!(message.matches("debug|line").count(), LOG_TAIL);
    }

    #[test]
    fn missing_result_is_an_error() {
        assert!(parse_stderr("warning|boom\n").is_err());
    }

    #[test]
    fn a_held_pointer_is_recorded_step_by_step() {
        let mut qt = QtBackend::new();
        qt.pointer(PointerStep::Move, 10.0, 10.0).unwrap();
        qt.pointer(PointerStep::Press, 10.0, 20.0).unwrap();
        qt.pointer(PointerStep::Move, 10.0, 40.0).unwrap();
        // No event comes of a move to where the pointer is.
        qt.pointer(PointerStep::Move, 10.0, 40.0).unwrap();
        qt.pointer(PointerStep::Release, 10.0, 40.0).unwrap();
        let steps: Vec<_> = qt
            .program
            .iter()
            .map(|op| op["step"].as_str().unwrap_or("-"))
            .collect();
        assert_eq!(steps, ["hover", "press", "move", "-", "release"]);
        assert!(qt.has_pointer_steps());
        assert!(!qt.button_down());
    }

    #[test]
    fn nothing_else_is_sent_while_the_pointer_is_held() {
        let mut qt = QtBackend::new();
        assert!(qt.pointer(PointerStep::Release, 10.0, 10.0).is_err());
        qt.pointer(PointerStep::Press, 10.0, 10.0).unwrap();
        assert!(qt.pointer(PointerStep::Press, 10.0, 10.0).is_err());
        assert!(matches!(
            qt.key("Tab"),
            Err(BackendError::Unsupported { .. })
        ));
        assert!(matches!(
            qt.touch(5.0, 5.0),
            Err(BackendError::Unsupported { .. })
        ));
        qt.pointer(PointerStep::Release, 10.0, 10.0).unwrap();
        qt.key("Tab").unwrap();
        // The key's acknowledgement left the pointer in the corner.
        assert_eq!(qt.pointer_at(), None);
    }
}
