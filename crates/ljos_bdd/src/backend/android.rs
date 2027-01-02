//! The `@android` surface: a scenario run on a phone or an emulator, in
//! the application the runner installs there once
//! (`examples/android_scenarios`), driven over adb.
//!
//! Each scenario writes its files into that application's own files
//! directory (`run-as`), with its entry as `Main.qml`, and starts it anew
//! with its inspector. The application lays the files over the window
//! built in, as a user's files are laid over a shipped application's, so
//! a scenario takes no build. The computer reaches the inspector as
//! `ljos android connect` does (a port forwarded over adb, the token read
//! with `run-as`) and asks it through `ljos attach`, as the `@desktop`
//! backend asks its own; what the user and the system do to the
//! application (the home screen, a turn, Back, the system ending its
//! screen or its process) is adb's `input`, `settings` and `am`.
//!
//! `mise run features:android` installs the application and names the
//! device in `LJOS_BDD_ANDROID`, as `adb -s` takes it.

use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use super::attached::{Reached, Running, SEEN, is_stale};
use super::inspector::{Ask, Seen};
use super::{
    Assistive, Backend, BackendError, Device, LogEntry, LogLevel, Platform, PointerStep, QmlFile,
    Reload, Result, SystemDialogAnswer, Tooling,
};

/// Names the device the scenarios run on, as `adb -s` takes it; set when
/// one is there.
pub const ENV: &str = "LJOS_BDD_ANDROID";
/// The id of the application the scenarios run in, when it is not the
/// one `examples/android_scenarios` builds.
pub const ID_ENV: &str = "LJOS_BDD_ANDROID_ID";
/// What `ljos android run examples/android_scenarios` installs.
pub const DEFAULT_ID: &str = "dev.ljos.ljos_example_android_scenarios";
/// The activity the Gradle template (`android/`) declares.
const ACTIVITY: &str = "dev.ljos.LjosActivity";
/// `Qt.ApplicationHidden` and `Qt.ApplicationActive`.
const HIDDEN: i64 = 1;
const ACTIVE: i64 = 4;
/// The extra of the intent that starts the application with its inspector
/// (`LjosActivity`).
const MCP_EXTRA: &str = "dev.ljos.MCP";
/// What the runner asks of the inspector, as on the desktop.
const CAPS: &str = "inspect,input,mutate,eval";
/// The extra of the intent that starts the application following the
/// developer's saves (`ljos android run --watch`, `ljos_dev::sources`).
const SOURCES_EXTRA: &str = "dev.ljos.SOURCES";
/// How long the application has to connect for the saves, and to apply
/// one it was sent.
const SAVES: Duration = Duration::from_secs(15);
/// How long the reload generation holds before what was saved counts as
/// applied: past the quiet time the application's watcher waits for
/// (`ljos_dev::debounce::QUIET`, 120 ms) and a pass to apply it.
const RELOAD_HOLDS: Duration = Duration::from_millis(400);
/// How long the application may take to start and serve its inspector:
/// an emulator without a GPU of its own is slow to.
const STARTUP: Duration = Duration::from_secs(60);
/// Where the scenario's files go, below the application's data directory.
const FILES: &str = "files/qml";
/// What the application writes when the scenario's files do not compile.
const FAULT: &str = "files/scenario-fault.txt";
/// What lets the scenario's application read local files, when it is
/// there (`examples/android_scenarios`).
const XHR_LOCAL_READ: &str = "files/xhr-local-read";
/// The count the scenario's application sets its badge to as it starts,
/// when it is there (`examples/android_scenarios`).
const BADGE: &str = "files/badge";
/// The channel of the notification whose number is the application's
/// badge (`showBadge` of the template's `LjosServices`).
const BADGE_CHANNEL: &str = "ljos.badge";

/// The permissions `examples/android_scenarios` declares, which each
/// scenario starts from never asked for.
const DECLARED: [&str; 3] = [
    "android.permission.CAMERA",
    "android.permission.RECORD_AUDIO",
    "android.permission.POST_NOTIFICATIONS",
];
/// What the template's `LjosPermissions` remembers it asked for.
const ASKED: &str = "shared_prefs/dev.ljos.permissions.xml";
/// How long the system's question of a permission may take to come.
const ASKING: Duration = Duration::from_secs(5);

/// What `find` sees in what `read` gives, read again while it sees
/// nothing until `until`. That nothing was seen is said by a read made at
/// `until` or after it: one before it says nothing of a question that
/// comes later. A read that fails then is tried again for `grace` more,
/// and is an error after that: a screen not read proves nothing.
fn seen_until<S, T>(
    until: Instant,
    grace: Duration,
    mut read: impl FnMut() -> Result<S>,
    find: impl Fn(&S) -> Option<T>,
) -> Result<Option<T>> {
    loop {
        // When the read began: a screen captured before `until` says
        // nothing of what comes after it, however late the read returns.
        let began = Instant::now();
        match read() {
            Ok(seen) => {
                if let Some(found) = find(&seen) {
                    return Ok(Some(found));
                }
                if began >= until {
                    return Ok(None);
                }
            }
            Err(e) if Instant::now() > until + grace => return Err(e),
            Err(_) => {}
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// The question on screen: its words, and the activity record that shows
/// it (`ActivityRecord{1f2e u0 …}`, from `dumpsys activity activities`).
/// Each request starts an activity of its own, so the same words asked
/// again, for another object or a stage after it, are another question.
#[derive(Debug, PartialEq)]
struct Shown {
    message: Option<String>,
    front: Option<String>,
}

impl Shown {
    fn of(nodes: &[ScreenNode], activities: &str) -> Self {
        Shown {
            message: nodes
                .iter()
                .find(|n| n.id.ends_with(":id/permission_message"))
                .map(|n| n.text.clone()),
            front: front_record(activities).map(str::to_owned),
        }
    }

    /// Whether the question `asked` showed has been answered: no question
    /// is on screen now, or another one is.
    fn answers(&self, asked: &Shown) -> bool {
        self.message.is_none() || self.message != asked.message || self.front != asked.front
    }
}

/// The window with the input focus, from `dumpsys window`'s
/// `mCurrentFocus=Window{… u0 <component>}` line: what a tap reaches.
fn focused_window(dump: &str) -> Option<&str> {
    dump.lines()
        .find_map(|l| l.trim().strip_prefix("mCurrentFocus="))
        .map(str::trim)
        .filter(|w| *w != "null")
}

/// Whether `window` is the system's question of a permission.
fn is_question(window: &str) -> bool {
    window.contains("/com.android.permissioncontroller.permission.ui.GrantPermissionsActivity")
}

/// Whether the activity in front, by `dumpsys activity activities`, is
/// `package`'s: back from a question, it has been told the answer, which
/// the system hands it before it resumes.
fn package_in_front(activities: &str, package: &str) -> bool {
    activities
        .lines()
        .find(|l| l.contains("topResumedActivity") || l.contains("ResumedActivity:"))
        .is_some_and(|l| l.contains(&format!(" {package}/")))
}

/// What the input dispatcher said it did not deliver, among `logcat`'s
/// lines: a tap it sent nowhere names the window that swallowed it.
fn dropped_touches(logcat: &str) -> Vec<&str> {
    logcat
        .lines()
        .filter(|l| l.contains("Not sending touch"))
        .filter_map(|l| {
            l.split_once("InputDispatcher: ")
                .map(|(_, said)| said.trim())
        })
        .collect()
}

/// The record of the activity in front: what tells one started activity
/// from another of the same class.
fn front_record(activities: &str) -> Option<&str> {
    activities
        .lines()
        .find(|l| l.contains("topResumedActivity") || l.contains("ResumedActivity:"))?
        .split_once("ActivityRecord{")?
        .1
        .split(' ')
        .next()
}

/// What `dumpsys activity activities` says of `package`: its records and
/// the lines that name it, in the order told, at most `most` of them. What
/// tells a reopened application that never came to front from one that is
/// there but not resumed, or finishing.
fn about_package<'a>(activities: &'a str, package: &str, most: usize) -> Vec<&'a str> {
    let named = format!("{package}/");
    activities
        .lines()
        .filter(|l| l.contains(&named))
        .map(str::trim)
        .take(most)
        .collect()
}

/// The last `most` lines that tell why `package` went: its own errors
/// (`errors`, its user's main and crash logs: a panic, a Java exception
/// the runtime ended it on, a native abort and the signal it ended on)
/// and the system's word on its processes that died or that it stopped,
/// with who asked for it (`deaths`, ActivityManager's).
fn endings<'a>(errors: &'a str, deaths: &'a str, package: &str, most: usize) -> Vec<&'a str> {
    let process = format!("Process {package} ");
    let stopped = format!(":{package}/");
    let told: Vec<&str> = errors
        .lines()
        .filter(|l| {
            l.contains(" E ljos")
                || l.contains(" E AndroidRuntime")
                || ABORTED.iter().any(|said| l.contains(said))
        })
        .chain(deaths.lines().filter(|l| {
            l.contains(&process) && l.contains("has died")
                || l.contains(" Killing ") && l.contains(&stopped)
        }))
        .map(str::trim)
        .collect();
    told[told.len().saturating_sub(most)..].to_vec()
}

/// The count the system shows on `package`'s icon, from `dumpsys
/// notification --noredact`: the number of its notification in the badge
/// channel, when the system lets that notification show a badge (the
/// record's own `mShowBadge`, which weighs the channel and the user's
/// settings). 0 when there is none.
fn badge_in(dump: &str, package: &str) -> u32 {
    let pkg = format!(" pkg={package} ");
    let channel = format!("Notification(channel={BADGE_CHANNEL} ");
    dump.split("NotificationRecord(")
        .skip(1)
        .find(|record| {
            let head = record.lines().next().unwrap_or_default();
            format!(" {head}").contains(&pkg) && head.contains(&channel)
        })
        .map_or(0, |record| {
            let field = |name: &str| {
                record
                    .lines()
                    .find_map(|l| l.trim().strip_prefix(name).map(str::trim))
            };
            if field("mShowBadge=") == Some("true") {
                field("number=").and_then(|n| n.parse().ok()).unwrap_or(0)
            } else {
                0
            }
        })
}

/// The permission (as the steps name it) the system's question on screen
/// asks for, by its English words.
fn permission_asked(nodes: &[ScreenNode]) -> Option<&'static str> {
    let message = nodes
        .iter()
        .find(|n| n.id.ends_with(":id/permission_message"))?
        .text
        .to_lowercase();
    [
        ("take pictures", "camera"),
        ("record audio", "microphone"),
        ("location", "location"),
        ("calendar", "calendar"),
        ("contacts", "contacts"),
        ("nearby devices", "bluetooth"),
        ("send you notifications", "notifications"),
    ]
    .into_iter()
    .find(|(words, _)| message.contains(words))
    .map(|(_, name)| name)
}

/// Where the system's question has the button that grants, or denies: the
/// first of its buttons that does, as each version of it names them.
fn permission_button(nodes: &[ScreenNode], granted: bool) -> Option<(i64, i64)> {
    let ids: &[&str] = if granted {
        &[
            ":id/permission_allow_foreground_only_button",
            ":id/permission_allow_button",
        ]
    } else {
        &[
            ":id/permission_deny_button",
            ":id/permission_deny_and_dont_ask_again_button",
        ]
    };
    ids.iter().find_map(|id| {
        nodes
            .iter()
            .find(|n| n.id.ends_with(id) && n.enabled)
            .map(|n| n.at)
    })
}

/// The phone's shared Downloads, which its document picker offers.
const DOWNLOADS: &str = "/sdcard/Download";

/// Where `path` is in the Downloads, when it names something below them:
/// what a scenario puts there is removed again.
fn download_path(path: &str) -> Result<String> {
    let below = !path.contains(char::is_control)
        && path.split('/').all(|part| !matches!(part, "" | "." | ".."));
    if below {
        Ok(format!("{DOWNLOADS}/{path}"))
    } else {
        Err(BackendError::Failed(format!(
            "{path:?}: a download is named below the phone's Downloads"
        )))
    }
}

/// The name the scenario application (examples/android_scenarios) puts
/// its `ScenarioSecrets` in the root's scope by: a secret goes through the
/// store the way the application's own would. The application makes the
/// object itself, since compiled QML has no compiler to make one from
/// text.
const SECRETS: &str = "scenarioSecrets";

/// How long the system's store of secrets may take to answer: the Keystore
/// makes its key the first time.
const SECRET_WAIT: Duration = Duration::from_secs(20);

/// The script, run in the scene's root, that calls `method` of the
/// scenario application's secrets with `args`.
fn secrets_call(method: &str, args: &[&str]) -> String {
    let args: Vec<String> = args.iter().map(|a| Value::from(*a).to_string()).collect();
    format!("{SECRETS}.{method}({})", args.join(", "))
}

/// What the store answered, read from `said`, the reply to the poll:
/// `None` while a call is under way, and the failure it gave as an error.
fn secrets_answer(said: &Value) -> Option<Result<(bool, String)>> {
    // The inspector cuts a long reply, a long secret among it, and says
    // so: what is left is no secret the store kept.
    if said["truncated"] == Value::Bool(true) {
        return Some(Err(BackendError::Failed(
            "the system's store of secrets answered more than comes back whole".into(),
        )));
    }
    let state = &said["value"];
    if state["busy"] != Value::Bool(false) {
        return None;
    }
    Some(match state["error"].as_str().filter(|e| !e.is_empty()) {
        Some(why) => Err(BackendError::Failed(format!(
            "the system's store of secrets: {why}"
        ))),
        None => Ok((
            state["found"] == Value::Bool(true),
            state["secret"].as_str().unwrap_or_default().to_owned(),
        )),
    })
}

/// The name the scenario application (examples/android_scenarios) puts
/// its `ScenarioClipboard` in the root's scope by: what the runner copies
/// goes through the system's clipboard as another application's copy
/// does.
const CLIPBOARD: &str = "scenarioClipboard";

/// How long the application may take to hear that the clipboard changed:
/// the system tells it through its main thread a moment after the copy.
const CLIPBOARD_HEARD: Duration = Duration::from_secs(2);

/// The script, run in the scene's root, that calls `method` of the
/// scenario application's clipboard with `args`.
fn clipboard_call(method: &str, args: &[Value]) -> String {
    let args: Vec<String> = args.iter().map(Value::to_string).collect();
    format!("{CLIPBOARD}.{method}({})", args.join(", "))
}

/// The width and height in `said`, the scenario clipboard's "width
/// height"; `None` for the empty answer of a clipboard without a picture.
fn picture_size(said: &str) -> Result<Option<(u32, u32)>> {
    if said.is_empty() {
        return Ok(None);
    }
    let size = said
        .split_once(' ')
        .and_then(|(w, h)| Some((w.parse().ok()?, h.parse().ok()?)));
    size.map(Some).ok_or_else(|| {
        BackendError::Failed(format!(
            "the clipboard's picture was said to be {said:?}, not a width and a height"
        ))
    })
}

/// The documents and folders whose permission the system keeps for
/// `package` past its restarts, as `dumpsys activity permissions` lists
/// them: each `UriPermission{… <url> [user N]}` line is followed by one
/// naming its `targetPkg`, then one with its `persisted` modes.
fn kept_permissions(dump: &str, package: &str) -> Vec<String> {
    let mut kept = Vec::new();
    let mut lines = dump.lines().map(str::trim);
    while let Some(line) = lines.next() {
        let Some(rest) = line.strip_prefix("UriPermission{") else {
            continue;
        };
        let Some(url) = rest.split_whitespace().nth(1) else {
            continue;
        };
        let (Some(target), Some(modes)) = (lines.next(), lines.next()) else {
            break;
        };
        let ours = target
            .split_whitespace()
            .any(|w| w.strip_prefix("targetPkg=") == Some(package));
        let persisted = modes
            .split_whitespace()
            .find_map(|w| w.strip_prefix("persisted="))
            .is_some_and(|m| m != "0x0");
        if ours && persisted && !kept.iter().any(|k| k == url) {
            kept.push(url.to_owned());
        }
    }
    kept
}

/// `text` with each `%XX` its byte: a provider's URL names the same
/// document escaped or not.
fn percent_decoded(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let hex = |b: u8| char::from(b).to_digit(16);
        if let (b'%', Some(h), Some(l)) = (
            bytes[i],
            bytes.get(i + 1).copied().and_then(hex),
            bytes.get(i + 2).copied().and_then(hex),
        ) {
            out.push(u8::try_from(h * 16 + l).unwrap_or(b'%'));
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// How long the document picker may take to show what a step wants, and
/// the application to hear its answer: a picked document is copied first.
const PICKER: Duration = Duration::from_secs(20);
/// What dumps the screen's nodes and prints them. uiautomator can fail
/// and still exit with 0: an earlier screen's file mustn't be read for
/// this one's.
const SCREEN_READ: &str = "rm -f /data/local/tmp/ljos-screen.xml \
    && uiautomator dump /data/local/tmp/ljos-screen.xml >/dev/null \
    && cat /data/local/tmp/ljos-screen.xml";
/// The id of a row's name in the picker's lists, and of the name's field
/// when it saves.
const TITLE: &str = "android:id/title";
/// The end of the id of each crumb of the path the picker of a folder
/// shows: the picker is Google's or the open-source one, by phone.
const CRUMB: &str = "documentsui:id/breadcrumb_text";
/// The id of the picker's button that saves or takes a folder, and of the
/// button that then allows the folder.
const CONFIRM: &str = "android:id/button1";

/// How long a read that says what a failure saw may take: a phone that
/// doesn't answer it must not keep the failure from being told.
const TOLD_IN: Duration = Duration::from_secs(10);
/// How long an adb call may take: a phone whose shell has stopped
/// answering (a `uiautomator dump` that hangs, an emulator gone still)
/// fails the step as that call, and the step doesn't wait for the
/// scenario's watchdog to end the run. `dumpsys`, `uiautomator dump` and
/// `am start -W` take seconds on a busy emulator.
const ANSWERS_IN: Duration = Duration::from_secs(30);
/// The least a read in a wait is given, however little of the wait is
/// left: a wait ends a read after its own end, not before it could
/// answer.
const A_READ: Duration = Duration::from_secs(10);
/// How fast a push is taken to go at its slowest, past [`ANSWERS_IN`]:
/// a large file takes longer to push than `dumpsys` takes to print.
const PUSHED_PER_SECOND: u64 = 1 << 20;
/// How long `ljos android connect` and `disconnect` may take: each makes
/// adb calls of its own (the forward, its list, the phone's ports).
const CONNECTS_IN: Duration = Duration::from_secs(30);
/// How long before the scenario's watchdog an adb call gives up, so that
/// its step fails as itself, with time left to say what it saw.
const BEFORE_WATCHDOG: Duration = Duration::from_secs(5);
/// How long what a child started may keep its pipes open after the
/// child ended: what the child printed is what was read by then.
const HELD_OPEN: Duration = Duration::from_millis(500);
/// How often a child is asked whether it has ended.
const ENDED_POLL: Duration = Duration::from_millis(20);

/// How long a call given `within` has, with `left` of the scenario before
/// its watchdog fires: whether that is the scenario's time and not the
/// call's own.
fn deadline(within: Duration, left: Option<Duration>) -> (Duration, bool) {
    match left.map(|left| left.saturating_sub(BEFORE_WATCHDOG)) {
        Some(left) if left < within => (left, true),
        _ => (within, false),
    }
}

/// The failure of `what` that didn't end in `within`.
fn not_ended(what: &str, within: Duration, scenario_s: bool) -> String {
    let secs = if within.subsec_millis() == 0 {
        format!("{}", within.as_secs())
    } else {
        format!("{:.1}", within.as_secs_f64())
    };
    let whose = if scenario_s {
        ", what the scenario had left before its deadline"
    } else {
        ""
    };
    format!("{what} didn't end in {secs} s{whose}")
}

/// How long a push of `bytes` may take.
fn pushed_in(bytes: usize) -> Duration {
    let bytes = u64::try_from(bytes).unwrap_or(u64::MAX);
    ANSWERS_IN.saturating_add(Duration::from_secs(bytes / PUSHED_PER_SECOND))
}

/// What `command` printed, given `stdin`, once it ended; none when it
/// hasn't by `within`, after it is stopped and reaped. The one way the
/// backend runs adb, and `ljos android` that runs adb in turn.
fn ran_within(
    command: &mut Command,
    stdin: Option<&str>,
    within: Duration,
) -> std::io::Result<Option<std::process::Output>> {
    let child = command
        .stdin(if stdin.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    ended_within(child, stdin.map(|s| s.as_bytes().to_vec()), within)
}

/// What a child prints on one pipe, read as it prints: a child that fills
/// a pipe nobody reads never ends.
struct Printed {
    said: std::sync::Arc<std::sync::Mutex<Vec<u8>>>,
    /// Disconnects once the pipe is closed.
    closed: std::sync::mpsc::Receiver<()>,
}

impl Printed {
    fn read(pipe: Option<impl std::io::Read + Send + 'static>) -> Self {
        let said = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let (closes, closed) = std::sync::mpsc::channel();
        let into = std::sync::Arc::clone(&said);
        std::thread::spawn(move || {
            let _closes = closes;
            let Some(mut pipe) = pipe else { return };
            let mut chunk = [0; 8192];
            loop {
                match pipe.read(&mut chunk) {
                    Ok(0) => break,
                    Ok(n) => into
                        .lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner)
                        .extend_from_slice(&chunk[..n]),
                    Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
                    Err(_) => break,
                }
            }
        });
        Self { said, closed }
    }

    /// What was printed, once the pipe is closed or `by` has come.
    fn taken(&self, by: Instant) -> Vec<u8> {
        let _ = self
            .closed
            .recv_timeout(by.saturating_duration_since(Instant::now()));
        std::mem::take(
            &mut *self
                .said
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner),
        )
    }
}

/// What `child` printed once it ended, given `stdin`, or none when it
/// hasn't by `within`: it is stopped then, and reaped. No thread of its
/// keeps the caller waiting: one that writes stdin or reads a pipe that
/// something the child started holds open is left to end with it.
fn ended_within(
    mut child: std::process::Child,
    stdin: Option<Vec<u8>>,
    within: Duration,
) -> std::io::Result<Option<std::process::Output>> {
    let until = Instant::now() + within;
    // Written on a thread of its own: a child that reads none of it fills
    // the pipe, and the write would wait as long as it does.
    if let (Some(text), Some(mut pipe)) = (stdin, child.stdin.take()) {
        std::thread::spawn(move || {
            let _ = pipe.write_all(&text);
        });
    }
    let stdout = Printed::read(child.stdout.take());
    let stderr = Printed::read(child.stderr.take());
    loop {
        if let Some(status) = child.try_wait()? {
            // Past `until` too: a child that ended at its deadline has
            // what it printed still in the pipes.
            let by = Instant::now() + HELD_OPEN;
            return Ok(Some(std::process::Output {
                status,
                stdout: stdout.taken(by),
                stderr: stderr.taken(by),
            }));
        }
        let now = Instant::now();
        if now >= until {
            let _ = child.kill();
            child.wait()?;
            return Ok(None);
        }
        std::thread::sleep(ENDED_POLL.min(until - now));
    }
}

/// What `ljos android <verb>` (`command`) printed once it ended, within
/// [`CONNECTS_IN`]; its failure when it didn't end.
fn ljos_android(command: &mut Command, verb: &str) -> Result<std::process::Output> {
    let (within, scenario_s) = deadline(CONNECTS_IN, crate::watchdog::time_left());
    ran_within(command, None, within)?.ok_or_else(|| {
        BackendError::Failed(not_ended(
            &format!("`ljos android {verb}`"),
            within,
            scenario_s,
        ))
    })
}

/// The kind of dialog the document picker is, as the steps name it, when
/// it is in front in what `dumpsys activity activities` says.
fn picker_shown(activities: &str) -> Option<&'static str> {
    let front = activities.lines().any(|line| {
        (line.contains("topResumedActivity") || line.contains("ResumedActivity:"))
            && line.contains("documentsui/")
    });
    if !front {
        return None;
    }
    activities
        .lines()
        .filter(|line| line.contains("documentsui"))
        .find_map(|line| {
            let action = line.split_once("act=android.intent.action.")?.1;
            match action.split([' ', '}']).next()? {
                "OPEN_DOCUMENT" => Some("open file"),
                "CREATE_DOCUMENT" => Some("save file"),
                "OPEN_DOCUMENT_TREE" => Some("folder"),
                _ => None,
            }
        })
}

/// A node of the phone's screen, as `uiautomator dump` writes it.
#[derive(Debug)]
struct ScreenNode {
    text: String,
    id: String,
    class: String,
    desc: String,
    enabled: bool,
    /// Its middle, where it is tapped.
    at: (i64, i64),
}

fn screen_nodes(xml: &str) -> Vec<ScreenNode> {
    xml.split("<node ")
        .skip(1)
        .filter_map(|rest| {
            // An attribute's own `>` is written `&gt;`.
            let tag = format!(" {}", rest.split('>').next()?);
            let value = |name: &str| -> Option<String> {
                let (_, after) = tag.split_once(&format!(" {name}=\""))?;
                let raw = after.split('"').next()?;
                Some(
                    raw.replace("&quot;", "\"")
                        .replace("&apos;", "'")
                        .replace("&lt;", "<")
                        .replace("&gt;", ">")
                        .replace("&amp;", "&"),
                )
            };
            let bounds: Vec<i64> = value("bounds")?
                .split(['[', ']', ','])
                .filter_map(|n| n.parse().ok())
                .collect();
            let [left, top, right, bottom] = bounds[..] else {
                return None;
            };
            Some(ScreenNode {
                text: value("text").unwrap_or_default(),
                id: value("resource-id").unwrap_or_default(),
                class: value("class").unwrap_or_default(),
                desc: value("content-desc").unwrap_or_default(),
                enabled: value("enabled").as_deref() == Some("true"),
                at: ((left + right) / 2, (top + bottom) / 2),
            })
        })
        .collect()
}

/// How long the application has to give the system its accessibility tree
/// once a service asked for it.
const A11Y_TREE: Duration = Duration::from_secs(10);

/// The application's nodes of a UI Automator dump, as one window: what a
/// screen reader can read of the application. A node of another package
/// (the system's bars) is left out, and its children are lifted to its
/// parent.
fn screen_tree(xml: &str, package: &str) -> super::A11yNode {
    let mut open: Vec<Option<super::A11yNode>> = Vec::new();
    let mut window = super::A11yNode {
        role: "window".into(),
        ..super::A11yNode::default()
    };
    let mut rest = xml;
    loop {
        let opens = rest.find("<node ");
        let closes = rest.find("</node>");
        let node = match (opens, closes) {
            (Some(o), c) if c.is_none_or(|c| o < c) => {
                let after = &rest[o + "<node ".len()..];
                let end = after.find('>').unwrap_or(after.len());
                let tag = format!(" {}", &after[..end]);
                rest = after.get(end + 1..).unwrap_or_default();
                let node = (attribute(&tag, "package").as_deref() == Some(package))
                    .then(|| screen_node(&tag));
                if !tag.ends_with('/') {
                    open.push(node);
                    continue;
                }
                node
            }
            (_, Some(c)) => {
                rest = &rest[c + "</node>".len()..];
                match open.pop() {
                    Some(node) => node,
                    None => continue,
                }
            }
            _ => break,
        };
        let parent = open
            .iter_mut()
            .rev()
            .find_map(Option::as_mut)
            .unwrap_or(&mut window);
        parent.children.push(node.unwrap_or_default());
    }
    lift_empty(&mut window);
    window
}

/// Takes out the nodes left as `default()` for another package's, putting
/// their children in their place.
fn lift_empty(node: &mut super::A11yNode) {
    let children = std::mem::take(&mut node.children);
    for mut child in children {
        lift_empty(&mut child);
        if child.role.is_empty() {
            node.children.append(&mut child.children);
        } else {
            node.children.push(child);
        }
    }
}

/// Whether a node or one below it has a name: what a screen reader has to
/// read.
fn has_something(node: &super::A11yNode) -> bool {
    !node.name.is_empty() || node.children.iter().any(has_something)
}

/// An attribute of a dump's node tag, unescaped.
fn attribute(tag: &str, name: &str) -> Option<String> {
    let (_, after) = tag.split_once(&format!(" {name}=\""))?;
    let raw = after.split('"').next()?;
    Some(
        raw.replace("&quot;", "\"")
            .replace("&apos;", "'")
            .replace("&lt;", "<")
            .replace("&gt;", ">")
            .replace("&amp;", "&"),
    )
}

/// One node of the dump as an assistive technology's node: its role the
/// role whose Android class it was given, its name what it is described
/// as, and its text its value when it has a name besides.
fn screen_node(tag: &str) -> super::A11yNode {
    let at = |name| attribute(tag, name).unwrap_or_default();
    let yes = |name| attribute(tag, name).as_deref() == Some("true");
    let (desc, text) = (at("content-desc"), at("text"));
    let (name, value) = if desc.is_empty() {
        (text, String::new())
    } else {
        (desc, text)
    };
    let states = [
        ("checkable", yes("checkable")),
        ("checked", yes("checked")),
        ("selected", yes("selected")),
        ("disabled", !yes("enabled")),
    ]
    .into_iter()
    .filter(|(_, is)| *is)
    .map(|(state, _)| state.to_owned())
    .collect();
    super::A11yNode {
        role: role_of_class(&at("class")).to_owned(),
        name,
        value,
        focused: yes("focused"),
        states,
        ..super::A11yNode::default()
    }
}

/// The Android class AccessKit's Android adapter gives each role, by its
/// last part. A switch and a button that toggles are both a ToggleButton
/// there, read here as a switch.
const ROLE_CLASSES: &[(&str, &str)] = &[
    ("button", "Button"),
    ("switch", "ToggleButton"),
    ("checkbox", "CheckBox"),
    ("radiobutton", "RadioButton"),
    ("radiogroup", "RadioGroup"),
    ("textinput", "EditText"),
    ("slider", "SeekBar"),
    ("progressindicator", "ProgressBar"),
    ("combobox", "Spinner"),
    ("label", "TextView"),
    ("image", "ImageView"),
    ("list", "ListView"),
    ("grid", "GridView"),
    ("tablist", "TabWidget"),
    ("menuitem", "MenuItem"),
    ("dialog", "Dialog"),
    ("rootwebarea", "WebView"),
];

/// The role a node of the class `class` was ([`ROLE_CLASSES`]); a node of
/// no class of these is "generic", a view that only holds others.
fn role_of_class(class: &str) -> &'static str {
    let last = class.rsplit('.').next().unwrap_or_default();
    ROLE_CLASSES
        .iter()
        .find(|(_, c)| *c == last)
        .map_or("generic", |(role, _)| role)
}

/// The last part of the class a node of `role` has, by which the
/// scenarios' assistive technology finds it.
fn class_of_role(role: &str) -> Result<&'static str> {
    ROLE_CLASSES
        .iter()
        .find(|(r, _)| *r == role)
        .map(|(_, class)| *class)
        .ok_or_else(|| {
            BackendError::Failed(format!(
                "a node of the role {role:?} has no Android class to be found by"
            ))
        })
}

/// AccessibilityNodeInfo's actions, the ones AccessKit's Android adapter
/// takes.
const ACTION_FOCUS: i32 = 1;
const ACTION_CLICK: i32 = 1 << 4;
const ACTION_SCROLL_FORWARD: i32 = 1 << 12;
const ACTION_SCROLL_BACKWARD: i32 = 1 << 13;
const ACTION_SET_SELECTION: i32 = 1 << 17;
const ACTION_SET_PROGRESS: i32 = 0x0102_003d;

/// An argument of an action, as `am broadcast` passes an extra.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Argument {
    Int(i64),
    Float(f64),
}

/// The action AccessKit's Android adapter is asked for to do `action`,
/// with its arguments. Its scroll is a page's, forward down or right, so
/// a scroll by a step has none; nor have showing itself, expanding and
/// collapsing.
fn platform_action(action: super::A11yAction) -> Result<(i32, Vec<(&'static str, Argument)>)> {
    use super::A11yAction as A;
    Ok(match action {
        A::Press => (ACTION_CLICK, vec![]),
        A::Increase
        | A::Scroll {
            page: true,
            dx: 1..,
            ..
        }
        | A::Scroll {
            page: true,
            dy: 1..,
            ..
        } => (ACTION_SCROLL_FORWARD, vec![]),
        A::Decrease | A::Scroll { page: true, .. } => (ACTION_SCROLL_BACKWARD, vec![]),
        A::SetValue(to) => (
            ACTION_SET_PROGRESS,
            vec![(
                "android.view.accessibility.action.ARGUMENT_PROGRESS_VALUE",
                Argument::Float(to),
            )],
        ),
        A::Scroll { page: false, .. } => {
            return Err(not_yet(
                "a scroll by a step on the phone (its scroll is a page's)",
            ));
        }
        A::ShowOnScreen | A::Expand | A::Collapse => {
            return Err(not_yet(
                "showing, expanding and collapsing on the phone (AccessKit's adapter takes none)",
            ));
        }
    })
}

/// The extras of `am broadcast` that hand ScenarioAsk one request.
fn ask_extras(class: &str, name: &str, action: i32, arguments: &[(&str, Argument)]) -> String {
    let mut extras = format!(
        "--es class {} --es name {} --ei action {action}",
        quoted(class),
        quoted(name)
    );
    for (key, argument) in arguments {
        let (kind, value) = match argument {
            Argument::Int(n) => ("--ei", n.to_string()),
            Argument::Float(n) => ("--ef", n.to_string()),
        };
        extras.push_str(&format!(" {kind} {} {value}", quoted(key)));
    }
    extras
}

/// What came of a request to the scenarios' assistive technology, from
/// what `am broadcast` printed of ScenarioAsk's result.
#[derive(Debug, PartialEq, Eq)]
enum Asked {
    /// The service is not connected (yet, or again after UI Automator
    /// read the screen): no receiver set a result.
    NoService,
    /// The node did it, or refused: a node may refuse.
    Done,
    /// There is no such node; what the application's windows hold.
    NoNode(String),
}

fn asked(said: &str) -> Result<Asked> {
    let line = said
        .lines()
        .find_map(|l| l.trim().strip_prefix("Broadcast completed: "))
        .ok_or_else(|| {
            BackendError::Failed(format!(
                "the assistive technology was not asked: {}",
                said.trim()
            ))
        })?;
    let code = line
        .strip_prefix("result=")
        .map(|r| r.split(',').next().unwrap_or_default());
    match code {
        Some("0") => Ok(Asked::NoService),
        Some("1" | "2") => Ok(Asked::Done),
        Some("3") => {
            let data = line
                .split_once("data=\"")
                .map(|(_, d)| d.strip_suffix('"').unwrap_or(d))
                .unwrap_or_default();
            Ok(Asked::NoNode(data.to_owned()))
        }
        // Not an answer ScenarioAsk gives: say what `am` said rather than
        // wait for a service that is not the trouble.
        _ => Err(BackendError::Failed(format!(
            "the assistive technology answered what it does not answer: {}",
            said.trim()
        ))),
    }
}

/// The scenarios' assistive technology, as the secure settings name it.
const ACCESS_SERVICE: &str = "dev.ljos.scenarios.ScenarioAccess";
/// The receiver the runner asks it through.
const ACCESS_ASK: &str = "dev.ljos.scenarios.ScenarioAsk";
/// How long the system has to connect it, as it is turned on or after UI
/// Automator's read of the screen put it aside, and the application to
/// give the system its tree.
const ACCESS_CONNECTS: Duration = Duration::from_secs(15);
/// How long a node is looked for once the service sees the application's
/// nodes: what a step before showed is there after the pass `settle`
/// waited for, so a node still missing after this is not there.
const ACCESS_FINDS: Duration = Duration::from_secs(2);
/// How long the application has to run the pass that applies an action
/// the service asked of it: the node only queues it.
const ACCESS_APPLIES: Duration = Duration::from_secs(2);

/// Whether to ask for the node again, after `asked` came at `now`: until
/// the system connects the service and the application gives it its
/// tree, for [`ACCESS_CONNECTS`] from `began`; once the service sees the
/// application's nodes, for [`ACCESS_FINDS`] from then (`found`). A tree
/// the system hands over late, or in parts, still has that long to show
/// the node.
fn asks_again(asked: &Asked, began: Instant, found: &mut Option<Instant>, now: Instant) -> bool {
    let connecting = now < began + ACCESS_CONNECTS;
    match asked {
        Asked::Done => false,
        Asked::NoService => connecting,
        Asked::NoNode(seen) if seen.is_empty() => connecting,
        Asked::NoNode(_) => now < *found.get_or_insert(now) + ACCESS_FINDS,
    }
}

/// Whether the secure settings, as read, have the scenarios' assistive
/// technology `service` on. The system takes a service out of them when
/// its package is stopped, as a restart (`am start -S`) does.
fn access_is_on(services: &str, enabled: &str, service: &str) -> bool {
    enabled.trim() == "1" && services.trim().split(':').any(|s| s == service)
}

/// The device the scenarios run on, when there is one.
#[must_use]
pub fn device() -> Option<String> {
    std::env::var(ENV).ok().filter(|d| !d.is_empty())
}

/// adb, talking to the one device and the one application.
#[derive(Clone, Debug)]
struct Phone {
    serial: String,
    id: String,
    /// Where the application connects for the developer's saves
    /// (`ljos_dev::sources::ENV`), in a scenario that changes its files:
    /// every start of the scenario asks for it.
    sources: Option<String>,
    /// adb, as [`adb_program`](Self::adb_program) finds it.
    adb: PathBuf,
    /// What comes before adb's own words: nothing for adb, a script for
    /// a test's stand-in shell.
    adb_args: Vec<std::ffi::OsString>,
    /// How long each call may take: [`ANSWERS_IN`], or less for a read
    /// that tells a failure ([`telling`](Self::telling)) or one in a
    /// wait ([`by`](Self::by)).
    answers_in: Duration,
}

impl Phone {
    fn from_env() -> Result<Self> {
        let serial = device().ok_or_else(|| {
            BackendError::Failed(format!(
                "no phone ({ENV} is not set; `mise run features:android` names one)"
            ))
        })?;
        let id = std::env::var(ID_ENV)
            .ok()
            .filter(|i| !i.is_empty())
            .unwrap_or_else(|| DEFAULT_ID.to_owned());
        Ok(Self {
            serial,
            id,
            sources: None,
            adb: Self::adb_program(),
            adb_args: Vec::new(),
            answers_in: ANSWERS_IN,
        })
    }

    /// adb in the SDK the developer names, else the one on the path.
    fn adb_program() -> PathBuf {
        std::env::var_os("ANDROID_HOME")
            .or_else(|| std::env::var_os("ANDROID_SDK_ROOT"))
            .map(|sdk| PathBuf::from(sdk).join("platform-tools/adb"))
            .filter(|adb| adb.is_file())
            .unwrap_or_else(|| PathBuf::from("adb"))
    }

    /// This phone, for reads that say what a failure saw: each is given up
    /// on after [`TOLD_IN`], so a phone that doesn't answer them can't
    /// keep the failure from being told.
    fn telling(&self) -> Self {
        Self {
            answers_in: self.answers_in.min(TOLD_IN),
            ..self.clone()
        }
    }

    /// This phone, for a read in a wait that ends at `until`: a read that
    /// stalls ends the wait about when the wait would have ended, but no
    /// read is given less than [`A_READ`].
    fn by(&self, until: Instant) -> Self {
        Self {
            answers_in: until
                .saturating_duration_since(Instant::now())
                .max(A_READ)
                .min(self.answers_in),
            ..self.clone()
        }
    }

    fn adb(&self) -> Command {
        let mut command = Command::new(&self.adb);
        command.args(&self.adb_args).args(["-s", &self.serial]);
        command
    }

    /// What `command`, run on the phone's shell, printed; its failure with
    /// what it said.
    fn shell(&self, command: &str) -> Result<String> {
        self.output(
            self.adb().args(["shell", command]),
            command,
            None,
            self.answers_in,
        )
    }

    /// As [`shell`](Self::shell), as the application (`run-as`), in its
    /// data directory, with `stdin` given to it.
    fn as_app(&self, script: &str, stdin: Option<&str>) -> Result<String> {
        let command = format!("run-as {} sh -c {}", self.id, quoted(script));
        let mut adb = self.adb();
        // exec-in hands stdin over as it is; shell may not.
        adb.args([if stdin.is_some() { "exec-in" } else { "shell" }, &command]);
        self.output(&mut adb, script, stdin, self.answers_in)
    }

    /// What `command` printed, or its failure with what it said; its
    /// failure too when it hasn't ended `within` (or before the
    /// scenario's watchdog fires), after it is stopped.
    fn output(
        &self,
        command: &mut Command,
        what: &str,
        stdin: Option<&str>,
        within: Duration,
    ) -> Result<String> {
        let (within, scenario_s) = deadline(within, crate::watchdog::time_left());
        let out = ran_within(command, stdin, within)
            .map_err(|e| BackendError::Failed(format!("adb: {e}")))?
            .ok_or_else(|| {
                BackendError::Failed(not_ended(
                    &format!("adb -s {} ({what})", self.serial),
                    within,
                    scenario_s,
                ))
            })?;
        let said = String::from_utf8_lossy(&out.stdout).replace('\r', "");
        if out.status.success() {
            Ok(said)
        } else {
            Err(BackendError::Failed(format!(
                "adb -s {} ({what}) {}: {}{}",
                self.serial,
                out.status,
                said.trim(),
                String::from_utf8_lossy(&out.stderr).trim()
            )))
        }
    }

    /// Whether the phone's shell finds something at `path`.
    fn has(&self, path: &str) -> Result<bool> {
        let said = self.shell(&format!("if [ -e {} ]; then echo yes; fi", quoted(path)))?;
        Ok(said.trim() == "yes")
    }

    fn picker(&self) -> Result<Option<&'static str>> {
        Ok(picker_shown(&self.shell("dumpsys activity activities")?))
    }

    /// Waits for the document picker: its kind, or none within [`PICKER`].
    fn wait_picker(&self) -> Result<Option<&'static str>> {
        let until = Instant::now() + PICKER;
        loop {
            let shown = self.by(until).picker()?;
            if shown.is_some() || Instant::now() > until {
                return Ok(shown);
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    }

    fn screen(&self) -> Result<Vec<ScreenNode>> {
        self.shell(SCREEN_READ).map(|xml| screen_nodes(&xml))
    }

    /// Waits until the screen is as `find` wants it: where that says to tap.
    fn wait_screen(
        &self,
        what: &str,
        find: impl Fn(&[ScreenNode]) -> Option<(i64, i64)>,
    ) -> Result<(i64, i64)> {
        let until = Instant::now() + PICKER;
        loop {
            // A screen that is moving has no dump yet.
            let seen = self.by(until).screen();
            if let Some(at) = seen.as_deref().ok().and_then(&find) {
                return Ok(at);
            }
            if Instant::now() > until {
                return Err(BackendError::Failed(match seen {
                    Ok(nodes) => format!(
                        "the phone showed no {what}; its screen has {:?}",
                        nodes
                            .iter()
                            .map(|n| if n.text.is_empty() { &n.desc } else { &n.text })
                            .filter(|shown| !shown.is_empty())
                            .collect::<Vec<_>>()
                    ),
                    Err(e) => format!("looking for {what}, the screen was not read: {e}"),
                }));
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    }

    fn tap(&self, (x, y): (i64, i64)) -> Result<()> {
        self.shell(&format!("input tap {x} {y}")).map(drop)
    }

    /// Takes the picker to the Downloads, where the steps' files are; it
    /// opens where it was left.
    fn picker_to_downloads(&self) -> Result<()> {
        // The drawer's button has no id of its own, and English words.
        self.tap(self.wait_screen("button that shows the roots", |nodes| {
            nodes.iter().find(|n| n.desc == "Show roots").map(|n| n.at)
        })?)?;
        self.tap(self.wait_screen("Downloads among its roots", |nodes| {
            nodes
                .iter()
                .find(|n| n.id == TITLE && n.text == "Downloads")
                .map(|n| n.at)
        })?)
    }

    /// Goes to the Downloads in the picker of a folder. It shows no roots:
    /// it is in the phone's storage, or wherever it was left, and the
    /// Downloads there are the storage's folder "Download", since Android
    /// lets no application take the Downloads root itself as a folder.
    fn folder_picker_to_downloads(&self) -> Result<()> {
        // The first crumb of the path shown is the storage itself.
        self.tap(self.wait_screen("crumb of the phone's storage", |nodes| {
            nodes
                .iter()
                .filter(|n| n.id.ends_with(CRUMB))
                .min_by_key(|n| n.at.0)
                .map(|n| n.at)
        })?)?;
        self.tap(
            self.wait_screen("the storage's folder \"Download\"", |nodes| {
                nodes
                    .iter()
                    .find(|n| n.id == TITLE && n.text == "Download")
                    .map(|n| n.at)
            })?,
        )
    }

    /// Picks `name`, which is in the Downloads, in the picker of `kind`.
    fn pick(&self, kind: &str, name: &str) -> Result<()> {
        if kind == "folder" {
            self.folder_picker_to_downloads()?;
        } else {
            self.picker_to_downloads()?;
        }
        if kind == "save file" {
            // The name is the one the application suggested: none is typed.
            self.wait_screen(&format!("field with the name {name:?}"), |nodes| {
                nodes
                    .iter()
                    .find(|n| n.class.ends_with("EditText") && n.text == name)
                    .map(|n| n.at)
            })?;
            return self.tap(self.wait_screen("button that saves", |nodes| {
                nodes
                    .iter()
                    .find(|n| n.id == CONFIRM && n.enabled)
                    .map(|n| n.at)
            })?);
        }
        let row = |n: &ScreenNode| n.id == TITLE && n.text == name;
        self.tap(self.wait_screen(&format!("row {name:?}"), |nodes| {
            nodes.iter().find(|n| row(n)).map(|n| n.at)
        })?)?;
        if kind != "folder" {
            return Ok(());
        }
        // In the folder once its own row is gone: the button before that
        // would take the folder around it.
        self.tap(self.wait_screen("button that takes the folder", |nodes| {
            if nodes.iter().any(row) {
                return None;
            }
            nodes
                .iter()
                .find(|n| n.id == CONFIRM && n.enabled)
                .map(|n| n.at)
        })?)?;
        // The system then asks whether the application may have it.
        self.tap(
            self.wait_screen("question that allows the folder", |nodes| {
                if !nodes.iter().any(|n| n.id == "android:id/message") {
                    return None;
                }
                nodes.iter().find(|n| n.id == CONFIRM).map(|n| n.at)
            })?,
        )
    }

    /// Leaves the picker as the user does, by Back, which first leaves
    /// whatever is open in it.
    fn leave_picker(&self) -> Result<()> {
        let until = Instant::now() + PICKER;
        while self.picker()?.is_some() {
            if Instant::now() > until {
                return Err(BackendError::Failed(
                    "Back didn't leave the document picker".into(),
                ));
            }
            self.shell("input keyevent KEYCODE_BACK")?;
            // Another Back, once it is gone, would leave the application.
            if self.wait_front(true, Duration::from_secs(2))? {
                break;
            }
        }
        Ok(())
    }

    /// The application's process, when it runs.
    fn pid(&self) -> Result<Option<u32>> {
        // pidof says nothing, and fails, for a name nothing runs as.
        let said = self.shell(&format!("pidof {} || true", self.id))?;
        Ok(said.split_whitespace().next().and_then(|p| p.parse().ok()))
    }

    /// Starts the activity with the inspector; `anew` ends a running
    /// process first. The application reads the inspector's extra once,
    /// as its process starts.
    fn start(&self, anew: bool) -> Result<String> {
        let stop = if anew { "-S " } else { "" };
        let sources = self.sources.as_deref().map_or_else(String::new, |s| {
            format!("--es {SOURCES_EXTRA} {} ", quoted(s))
        });
        self.shell(&format!(
            "am start -W {stop}--es {MCP_EXTRA} {CAPS} {sources}-n {}/{ACTIVITY}",
            self.id
        ))
    }

    /// Opens `url` as any application on the phone would: a VIEW of it,
    /// to this application's package, which its activity takes by its
    /// filter, with the inspector asked for as [`start`](Self::start)
    /// does, for a link that starts the application.
    fn open_link(&self, url: &str) -> Result<String> {
        self.shell(&format!(
            "am start -W -a android.intent.action.VIEW -d {} --es {MCP_EXTRA} {CAPS} {}",
            quoted(url),
            self.id
        ))
    }

    /// Why the application went, since the scenario started (`since`, the
    /// phone's clock): its user's errors, and the system's word on its
    /// processes. Not before, where another scenario's are (#1422).
    fn endings_since(&self, since: Option<&str>) -> Result<Vec<String>> {
        let since = since
            .ok_or_else(|| BackendError::Failed("no scenario's application was started".into()))?;
        let uid = self.as_app("id -u", None)?.trim().to_owned();
        let not_a_time = || {
            BackendError::Failed(format!(
                "the application's user {uid:?} or the phone's clock {since:?} is not a number"
            ))
        };
        let errors = abort_query(&uid, since).ok_or_else(not_a_time)?;
        let deaths = since_query(since).ok_or_else(not_a_time)?;
        // Every tag's errors, not Ljós's alone: the runtime's (a Java
        // exception) and bionic's (a native abort) end it too.
        let errors = self.shell(&format!("{errors} '*:E'"))?;
        let deaths = self.shell(&format!("{deaths} -s ActivityManager:I"))?;
        Ok(endings(&errors, &deaths, &self.id, 20)
            .into_iter()
            .map(str::to_owned)
            .collect())
    }

    /// Why the application, started (`am start` said `started`), is not
    /// in front: what is, the application's records and process, the
    /// window with the focus and the end of logcat. Each part says its own
    /// failure rather than hide the rest.
    fn not_in_front(&self, started: &str, since: Option<&str>) -> String {
        let phone = self.telling();
        let said = |r: Result<String>| r.unwrap_or_else(|e| format!("(not known: {e})"));
        let activities = said(phone.shell("dumpsys activity activities"));
        let resumed: Vec<&str> = activities
            .lines()
            .filter(|l| l.contains("topResumedActivity") || l.contains("ResumedActivity:"))
            .map(str::trim)
            .collect();
        let records = about_package(&activities, &self.id, 12);
        let process = match phone.pid() {
            Ok(Some(pid)) => format!("runs as {pid}"),
            Ok(None) => "not running".to_owned(),
            Err(e) => format!("not known ({e})"),
        };
        let windows = said(phone.shell("dumpsys window"));
        let focus = focused_window(&windows).unwrap_or("nothing");
        let log = said(phone.shell("logcat -d -t 40"));
        // Logcat's end is the system's noise by the time the wait gives up:
        // why the application went (its own panic, the system's word on
        // its process) is further back (#1422).
        let ended = told_endings(phone.endings_since(since));
        format!(
            "am start said:\n{}\nin front: {}\nthe application's records:\n{}\n\
             its process: {process}\nthe focus: {focus}\nwhat the application \
             said wrong and how its processes ended:\n{}\nlogcat's last lines:\n{}",
            started.trim(),
            if resumed.is_empty() {
                "nothing resumed".to_owned()
            } else {
                resumed.join(" | ")
            },
            if records.is_empty() {
                "none".to_owned()
            } else {
                records.join("\n")
            },
            ended,
            log.trim_end()
        )
    }

    /// Whether the application is the one the user sees.
    fn in_front(&self) -> Result<bool> {
        let said = self.shell("dumpsys activity activities")?;
        Ok(said
            .lines()
            .filter(|l| l.contains("topResumedActivity") || l.contains("ResumedActivity:"))
            .any(|l| l.contains(&format!("{}/", self.id))))
    }

    /// What the user sees instead of the application, for a step that
    /// waited for it in vain: the activity in front and the words on its
    /// screen (a question the picker asks, a picker still saving).
    fn shown(&self) -> String {
        let phone = self.telling();
        let front = match phone.shell("dumpsys activity activities") {
            Ok(said) => format!(
                "in front is {}",
                said.lines()
                    .find(|l| l.contains("topResumedActivity") || l.contains("ResumedActivity:"))
                    .map_or("none", str::trim)
            ),
            Err(e) => format!("what is in front was not read: {e}"),
        };
        // Each read is told on its own: one that failed leaves the other's.
        let words = match phone.shell(SCREEN_READ) {
            Ok(xml) => format!(
                "the screen has {:?}",
                screen_nodes(&xml)
                    .iter()
                    .map(|n| if n.text.is_empty() { &n.desc } else { &n.text })
                    .filter(|shown| !shown.is_empty())
                    .collect::<Vec<_>>()
            ),
            Err(e) => format!("the screen was not read: {e}"),
        };
        format!("{front}, {words}")
    }

    /// Waits until the application is in front, or behind, as `front`
    /// says, or until `within` has passed: whether it was.
    fn wait_front(&self, front: bool, within: Duration) -> Result<bool> {
        let until = Instant::now() + within;
        loop {
            if self.by(until).in_front()? == front {
                return Ok(true);
            }
            if Instant::now() > until {
                return Ok(false);
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    }

    /// The directory the system keeps for the application alone.
    fn data_dir(&self) -> Result<String> {
        Ok(self.as_app("pwd", None)?.trim().to_owned())
    }
}

/// `text` as one word of a POSIX shell.
fn quoted(text: &str) -> String {
    format!("'{}'", text.replace('\'', r"'\''"))
}

/// The application's process on the phone, as `ljos attach` reaches it.
#[derive(Debug)]
struct OnPhone {
    phone: Phone,
    pid: u32,
}

impl Reached for OnPhone {
    fn state(&mut self) -> String {
        match self.phone.pid() {
            Ok(Some(pid)) if pid == self.pid => format!("runs on the phone as {pid}"),
            Ok(Some(pid)) => format!("ended on the phone; {pid} runs in its place"),
            Ok(None) => "ended on the phone".to_owned(),
            Err(e) => format!("not known ({e})"),
        }
    }

    fn end(&mut self) {
        // The next scenario starts it anew; the backend stops it on drop.
    }
}

/// A scenario's own directory in `parent`. `ljos android connect` puts
/// the inspector's token in it, and refuses one that others can enter.
fn scenario_dir(parent: &Path) -> std::io::Result<tempfile::TempDir> {
    let mut dir = tempfile::Builder::new();
    dir.prefix("android-");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        dir.permissions(std::fs::Permissions::from_mode(0o700));
    }
    dir.tempdir_in(parent)
}

#[derive(Debug, Default)]
pub struct AndroidBackend {
    phone: Option<Phone>,
    running: Option<Running<OnPhone>>,
    /// Where the token file `ljos android connect` writes is kept.
    dir: Option<tempfile::TempDir>,
    /// Whether the scenario's application may read local files.
    xhr_local_read: bool,
    /// The files this scenario made in the phone's Downloads, and
    /// `download_dirs` the folders, outer before inner.
    downloads: Vec<String>,
    download_dirs: Vec<String>,
    /// The count the application sets its badge to as it starts.
    badge: Option<u32>,
    /// The object the scenario last called `open` of: the dialog the
    /// picker answers.
    opened: Option<String>,
    /// The phone's clock as the scenario's application was started, in
    /// seconds: what its main and crash logs say after it is the
    /// scenario's.
    started_at: Option<String>,
    /// What the agent was last answered.
    seen: Seen,
    /// The phone's settings as the scenario found them, in the order it
    /// first changed them: put back, the last first, as it ends.
    saved: Vec<Setting>,
    /// The scenario left the developer option that ends every activity
    /// on: it is turned off as the scenario ends.
    finishing: bool,
    /// How many of the application's trims it had logged as the user
    /// last left it for the home screen.
    trims_before_home: usize,
    /// The port here the developer's last connect forwarded, as they
    /// disconnected or connected again to the application started anew.
    left_port: Option<u16>,
    /// `put_back` stopped the scenario's application: Drop, which can run
    /// as the next scenario runs the same application, does not again.
    stopped: bool,
    /// The scenario changes the application's files while it runs: they
    /// go as `ljos android run --watch` sends a developer's saves.
    follows_saves: bool,
    saves: Option<Saves>,
    /// The scenario's entry, which is `Main.qml` on the phone.
    entry: Option<String>,
    /// The reload generation before the first save since the last reload.
    saved_at: Option<u64>,
    /// The saves since the last reload, sent together as it waits, so the
    /// application's watcher takes them as one save.
    saving: Vec<ljos_dev::sources::Frame>,
}

/// The loopback port the developer's saves are served on, as `ljos
/// android run --watch` serves them; the phone's that leads there; and
/// the application's connection once it showed the token.
#[derive(Debug)]
struct Saves {
    listener: std::net::TcpListener,
    /// The phone's, not the listener's.
    port: u16,
    token: ljos_mcp_core::Token,
    application: Option<std::net::TcpStream>,
}

impl Drop for AndroidBackend {
    fn drop(&mut self) {
        self.running = None;
        // The phone is still here only if `put_back` never ran (no `after`
        // hook) or left something undone: it takes the phone once done.
        if let Some(phone) = self.phone.clone() {
            self.close_saves(&phone);
            let phone = &phone;
            if self.stops_on_drop() {
                let _ = phone.shell(&format!("am force-stop {}", phone.id));
            }
            // A scenario that ended on its way through `end_screen` would
            // leave every application's screen ending as it is hidden.
            if self.finishing {
                let _ = phone.always_finish(false);
            }
            for put in restored(&self.saved) {
                let _ = phone.shell(&put);
            }
            // Only what the scenario made: the Downloads are the user's.
            for file in &self.downloads {
                let _ = phone.shell(&format!("rm -f {}", quoted(file)));
            }
            for dir in self.download_dirs.iter().rev() {
                let _ = phone.shell(&format!("rmdir {}", quoted(dir)));
            }
            let _ = self.disconnect(phone);
        }
    }
}

impl AndroidBackend {
    /// Stops the application and puts back the settings the scenario
    /// changed, then reads them: an error says which read otherwise.
    fn left_as_found(&mut self, phone: &Phone) -> Result<()> {
        let mut failed = Vec::new();
        match phone.shell(&format!("am force-stop {}", phone.id)) {
            Ok(_) => self.stopped = true,
            Err(e) => failed.push(format!("the application was not stopped: {e}")),
        }
        let mut finish = || phone.always_finish(false);
        let left = tear_down(
            std::mem::take(&mut self.saved),
            self.finishing,
            &mut |command| phone.shell(command),
            &mut finish,
            &mut settles(),
        );
        self.saved = left.saved;
        self.finishing = left.finishing;
        failed.extend(left.failed);
        if failed.is_empty() {
            Ok(())
        } else {
            Err(BackendError::Failed(format!(
                "the phone was not left as the scenario found it: {}",
                failed.join("; ")
            )))
        }
    }

    /// Notes `key` as the scenario found it, unless it was noted already:
    /// called before the scenario first changes it.
    fn save(&mut self, phone: &Phone, namespace: &'static str, key: &'static str) -> Result<()> {
        if self
            .saved
            .iter()
            .any(|s| s.namespace == namespace && s.key == key)
        {
            return Ok(());
        }
        let was = phone.shell(&format!("settings get {namespace} {key}"))?;
        self.saved.push(Setting {
            namespace,
            key,
            was: was.trim().to_owned(),
        });
        Ok(())
    }

    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Waits until the application says it is in `state`
    /// (`Qt.application.state`), as the system told it.
    fn wait_state(&mut self, state: i64, what: &str) -> Result<()> {
        let running = self.running()?;
        let until = Instant::now() + SEEN;
        loop {
            let said = running.ask("app_eval", json!({"source": "Qt.application.state"}))?;
            if said["value"].as_i64() == Some(state) {
                return Ok(());
            }
            if Instant::now() > until {
                return Err(BackendError::Failed(format!(
                    "the application did not say it was {what} {} s after the system made it so; \
                     its Qt.application.state is {}",
                    SEEN.as_secs(),
                    said["value"]
                )));
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    }

    /// The bytes each of the application's trims gave back, as it logged
    /// them, oldest first. The shell logs them to the phone's log, not to
    /// the application's own (`app_logs`), which holds what its QML and
    /// scripts say.
    fn trims(&mut self) -> Result<Vec<usize>> {
        Ok(self.logged()?.lines().filter_map(trimmed_bytes).collect())
    }

    /// What the application's user logged in the phone's main and crash
    /// logs since the scenario loaded: what is before is not the
    /// scenario's. By the user, not the process, so that the lines of a
    /// process that is gone are there too; logcat keeps to one user's
    /// lines itself (`--uid`, Android 9).
    fn logged(&mut self) -> Result<String> {
        let phone = self.phone()?.clone();
        let uid = phone.as_app("id -u", None)?.trim().to_owned();
        let since = self
            .started_at
            .clone()
            .ok_or_else(|| BackendError::Failed("no scenario's application was started".into()))?;
        let query = abort_query(&uid, &since).ok_or_else(|| {
            BackendError::Failed(format!(
                "the application's user {uid:?} or the phone's clock {since:?} is not a number"
            ))
        })?;
        phone.shell(&query)
    }

    /// Fails unless the application rests with nothing to do and nothing
    /// wakes it: no wake asked for, no frame owed, nothing animating, and
    /// no pass run while it is watched. The watch waits on the
    /// inspector's thread, so it wakes the application for nothing.
    fn rests(&mut self) -> Result<()> {
        let running = self.running()?;
        // What leaving it set going (its surface going, the system's
        // trim) runs first.
        running.rest_until(Instant::now() + SEEN, |rest| not_idle(rest).is_none())?;
        stays_idle(running)
    }

    fn phone(&mut self) -> Result<&Phone> {
        if self.phone.is_none() {
            self.phone = Some(Phone::from_env()?);
        }
        Ok(self.phone.as_ref().expect("just set"))
    }

    fn running(&mut self) -> Result<&mut Running<OnPhone>> {
        self.running
            .as_mut()
            .ok_or_else(|| BackendError::Failed("no application is running".into()))
    }

    fn dir(&mut self) -> Result<PathBuf> {
        if self.dir.is_none() {
            let features = crate::runner::target_dir().join("features");
            std::fs::create_dir_all(&features)?;
            self.dir = Some(scenario_dir(&features)?);
        }
        Ok(self.dir.as_ref().expect("just made").path().to_owned())
    }

    /// The port here the developer's last connect forwarded, as its token
    /// file names it.
    fn connected_port(&mut self) -> Result<u16> {
        let token = self.dir()?.join("token.json");
        let text = std::fs::read_to_string(&token).map_err(|e| {
            BackendError::Failed(format!("no connect wrote {}: {e}", token.display()))
        })?;
        let body = ljos_mcp_core::protocol::TokenFileBody::parse(&text)
            .map_err(|e| BackendError::Failed(format!("{}: {e}", token.display())))?;
        url_port(&body.url).ok_or_else(|| {
            BackendError::Failed(format!("the connect's address {} has no port", body.url))
        })
    }

    /// What the application said of the scenario's files, when they did
    /// not compile.
    fn fault(&mut self) -> Result<Option<String>> {
        let said = self
            .phone()?
            .as_app(&format!("cat {FAULT} 2>/dev/null || true"), None)?;
        Ok(Some(said).filter(|s| !s.trim().is_empty()))
    }

    /// Reaches the inspector of the running application as `ljos android
    /// connect` does, and asks it through `ljos attach`.
    fn connect(&mut self) -> Result<()> {
        self.reach(false)
    }

    /// As [`connect`](Self::connect); `anew` when the application was
    /// just started anew, so starting it once more changes nothing the
    /// scenario did.
    fn reach(&mut self, anew: bool) -> Result<()> {
        self.running = None;
        let phone = self.phone()?.clone();
        let dir = self.dir()?;
        let token = dir.join("token.json");
        let ljos = super::testrun::ljos_bin()?;
        let deadline = Instant::now() + STARTUP;
        // The process serves its inspector a moment after it starts.
        let pid = loop {
            if let Some(fault) = self.fault()? {
                return Err(BackendError::Failed(format!(
                    "the scenario's files did not compile on the phone:\n{fault}"
                )));
            }
            let out = ljos_android(
                Command::new(&ljos)
                    .current_dir(&dir)
                    .args(["android", "connect", "--application-id", &phone.id])
                    .args(["--device", &phone.serial])
                    .arg("--out")
                    .arg(&token),
                "connect",
            )?;
            if out.status.success()
                && let Some(pid) = phone.pid()?
            {
                break pid;
            }
            // The inspector's port, chosen on the phone, must be the same
            // here, and here it is another's: another phone's forward, not
            // this scenario's to remove, or another program's. A new
            // process listens at another port.
            if anew && port_taken_here(&String::from_utf8_lossy(&out.stderr)) {
                self.start_anew()?;
            }
            if Instant::now() > deadline {
                return Err(BackendError::Failed(format!(
                    "the application on the phone served no inspector in {} s; \
                     `ljos android connect` said: {}",
                    STARTUP.as_secs(),
                    String::from_utf8_lossy(&out.stderr).trim()
                )));
            }
            std::thread::sleep(Duration::from_millis(250));
        };
        let mut running = Running::attach(&ljos, &token, OnPhone { phone, pid }, (0, 0, 0, 0))?;
        running.ask("app_eval", json!({"source": "true"}))?;
        // The window built in shows only while the scenario's is not there.
        if running
            .ask("app_eval", json!({"source": "true", "target": "#waiting"}))
            .is_ok()
        {
            return Err(BackendError::Failed(
                "the application on the phone shows its own window, not the scenario's: \
                 its Main.qml was not laid over it"
                    .into(),
            ));
        }
        self.running = Some(running);
        Ok(())
    }

    /// The application, started anew, with the scenario's files.
    fn start(&mut self) -> Result<()> {
        self.start_anew()?;
        self.reach(true)
    }

    /// Ends the application's process and starts another, which connects
    /// for the saves with a token of its own. Every start anew goes
    /// through here: the process before may have connected already.
    fn start_anew(&mut self) -> Result<()> {
        if self.follows_saves {
            let mut phone = self.phone()?.clone();
            self.open_saves(&mut phone)?;
            self.phone = Some(phone);
        }
        self.phone()?.start(true)?;
        Ok(())
    }

    /// Listens for the application's connection for the developer's
    /// saves and has adb lead a port of the phone's there, once a
    /// scenario; the application is started with where to connect and the
    /// token to show, a new one for each process. A connection waits at
    /// the listener after its process has ended, and only the token tells
    /// it from the running one's: saves sent to it end in a broken pipe
    /// (#2315).
    fn open_saves(&mut self, phone: &mut Phone) -> Result<()> {
        let token =
            ljos_mcp_core::Token::generate().map_err(|e| BackendError::Failed(e.to_string()))?;
        let saves = match self.saves.take() {
            Some(saves) => Saves {
                token,
                application: None,
                ..saves
            },
            None => {
                let listener = std::net::TcpListener::bind("127.0.0.1:0")?;
                let here = listener.local_addr()?.port();
                let printed = phone.output(
                    phone.adb().args(ljos_dev::sources::reverse_args(here)),
                    "adb reverse",
                    None,
                    phone.answers_in,
                )?;
                let port = ljos_dev::sources::reversed_port(&printed).ok_or_else(|| {
                    BackendError::Failed(format!(
                        "adb reverse did not say which port of the phone's it took: {printed:?}"
                    ))
                })?;
                Saves {
                    listener,
                    port,
                    token,
                    application: None,
                }
            }
        };
        phone.sources = Some(format!("{} {}", saves.port, saves.token.as_str()));
        self.saves = Some(saves);
        Ok(())
    }

    /// Takes the reverse away again.
    fn close_saves(&mut self, phone: &Phone) {
        if let Some(saves) = self.saves.take() {
            let _ = phone.output(
                phone
                    .adb()
                    .args(ljos_dev::sources::unreverse_args(saves.port)),
                "adb reverse --remove",
                None,
                phone.answers_in,
            );
        }
    }

    /// The running application's connection for the saves, once it
    /// connected and showed the token it was started with. One that does
    /// not, or that ends first, is another's or an ended process's.
    fn application_for_saves(&mut self) -> Result<&mut std::net::TcpStream> {
        let saves = self.saves.as_mut().ok_or_else(|| {
            BackendError::Failed("this scenario's application does not follow saves".into())
        })?;
        if saves.application.is_none() {
            saves.listener.set_nonblocking(true)?;
            let until = Instant::now() + SAVES;
            let connection = loop {
                match saves.listener.accept() {
                    Ok((connection, _)) => {
                        connection.set_nonblocking(false)?;
                        connection.set_read_timeout(Some(SAVES))?;
                        let mut shown = std::io::BufReader::new(connection.try_clone()?);
                        if ljos_dev::sources::shown(&mut shown, |t| saves.token.matches(t))
                            .unwrap_or(false)
                        {
                            break connection;
                        }
                    }
                    Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                        if Instant::now() > until {
                            return Err(BackendError::Failed(format!(
                                "the application did not connect for the developer's saves in {} s",
                                SAVES.as_secs()
                            )));
                        }
                        std::thread::sleep(Duration::from_millis(50));
                    }
                    Err(e) => return Err(e.into()),
                }
            };
            saves.application = Some(connection);
        }
        saves
            .application
            .as_mut()
            .ok_or_else(|| BackendError::Failed("no connection for the saves".into()))
    }

    /// Sends what was saved to the application.
    fn send_saves(&mut self, saving: &[ljos_dev::sources::Frame]) -> Result<()> {
        let application = self.application_for_saves()?;
        for frame in saving {
            ljos_dev::sources::write(application, frame)?;
        }
        Ok(())
    }

    /// `e`, which the saves ended with, and how the application is: the
    /// connection's error says neither whose it was nor whether its
    /// process went (#2315's `Broken pipe`).
    fn saves_failed(&mut self, e: &BackendError) -> BackendError {
        let process = self
            .running
            .as_mut()
            .map_or_else(|| "is not reached".to_owned(), |r| r.app.state());
        let since = self.started_at.clone();
        let ended = self
            .phone()
            .and_then(|p| p.telling().endings_since(since.as_deref()));
        gone_with(
            &BackendError::Failed(format!(
                "what was saved was not sent to the application: {e}; its process {process}"
            )),
            &told_endings(ended),
        )
    }

    /// The generation of what the application runs: it moves with each
    /// reload it applied.
    fn generation(&mut self) -> Result<u64> {
        let status = self.running()?.ask("app_status", json!({}));
        let status = status.map_err(|e| self.why_gone(e))?;
        status["reload_generation"].as_u64().ok_or_else(|| {
            BackendError::Failed(format!("app_status said no reload generation: {status}"))
        })
    }

    /// Whether Drop stops the application: only when `put_back` did not.
    fn stops_on_drop(&self) -> bool {
        !self.stopped
    }

    /// Whether the tidying left nothing for Drop to try again, the
    /// inspector's forward going as `forward` says: a forward left stays
    /// until adb restarts.
    fn nothing_left(&self, forward: &Result<()>) -> bool {
        self.saved.is_empty() && !self.finishing && forward.is_ok()
    }

    /// Undoes the developer's connect as `ljos android disconnect` does:
    /// the forward it made goes, unless another phone or application
    /// holds that port now.
    fn disconnect(&self, phone: &Phone) -> Result<()> {
        let Some(dir) = &self.dir else {
            return Ok(());
        };
        let token = dir.path().join("token.json");
        if !token.exists() {
            return Ok(());
        }
        let out = ljos_android(
            Command::new(super::testrun::ljos_bin()?)
                .current_dir(dir.path())
                .args(["android", "disconnect", "--device", &phone.serial])
                .arg("--out")
                .arg(&token),
            "disconnect",
        )?;
        if out.status.success() {
            Ok(())
        } else {
            Err(BackendError::Failed(format!(
                "`ljos android disconnect` said: {}",
                String::from_utf8_lossy(&out.stderr).trim()
            )))
        }
    }

    /// Waits until what was asked of the application has run.
    fn settle(&mut self) -> Result<()> {
        let settled = self.running()?.settle();
        settled.map_err(|e| self.why_gone(e))
    }

    fn eval(&mut self, object: &str, source: &str) -> Result<Value> {
        let value = self.running()?.eval(object, source);
        value.map_err(|e| self.why_gone(e))
    }

    /// `e`, and when the application's way in closed with it, why the
    /// application went: the error alone says only that it went (#1457:
    /// the phone job's `connection closed before message completed`).
    fn why_gone(&mut self, e: BackendError) -> BackendError {
        if !self.running.as_ref().is_some_and(Running::went) {
            return e;
        }
        let since = self.started_at.clone();
        let ended = self
            .phone()
            .and_then(|p| p.telling().endings_since(since.as_deref()));
        gone_with(&e, &told_endings(ended))
    }

    /// The handle of the scene's root, where the scenario application's
    /// own objects are in scope.
    fn root(&mut self) -> Result<String> {
        let roots = self
            .running()?
            .ask("app_objects", json!({"depth": 0, "max": 1}))?;
        roots["objects"][0]["handle"]
            .as_str()
            .map(str::to_owned)
            .ok_or_else(|| {
                BackendError::Failed(
                    "the scene has no root object to reach the scenario application's objects in"
                        .into(),
                )
            })
    }

    /// Calls `method` of the scenario application's secrets and waits
    /// for the store's answer: whether it found (or removed) one, and the
    /// secret it read.
    fn secrets(&mut self, method: &str, args: &[&str]) -> Result<(bool, String)> {
        let root = self.root()?;
        let running = self.running()?;
        running.ask(
            "app_eval",
            json!({"source": secrets_call(method, args), "target": root}),
        )?;
        let state = format!(
            "({{busy: {SECRETS}.busy, found: {SECRETS}.found, secret: {SECRETS}.secret, error: {SECRETS}.error}})"
        );
        let until = Instant::now() + SECRET_WAIT;
        loop {
            let said = running.ask("app_eval", json!({"source": state, "target": root}))?;
            if let Some(answer) = secrets_answer(&said) {
                return answer;
            }
            if Instant::now() > until {
                return Err(BackendError::Failed(format!(
                    "the system's store of secrets didn't answer {method}() in {} s",
                    SECRET_WAIT.as_secs()
                )));
            }
            std::thread::sleep(Duration::from_millis(50));
        }
    }

    /// Runs `source` in the scene's root, where the scenario
    /// application's own objects are in scope: the value, whole.
    fn in_root(&mut self, source: &str) -> Result<Value> {
        let root = self.root()?;
        let running = self.running()?;
        let said = running.ask("app_eval", json!({"source": source, "target": root}))?;
        if said["truncated"] == Value::Bool(true) {
            return Err(BackendError::Failed(format!(
                "the inspector cut the answer to {source}"
            )));
        }
        Ok(said["value"].clone())
    }

    /// Calls `method` of the scenario application's clipboard, which
    /// answers what went wrong, or nothing.
    fn clipboard_does(&mut self, method: &str, args: &[Value]) -> Result<()> {
        let said = self.in_root(&clipboard_call(method, args))?;
        match said.as_str() {
            Some("") => {}
            Some(why) => return Err(BackendError::Failed(format!("the clipboard: {why}"))),
            None => {
                return Err(BackendError::Failed(format!(
                    "the clipboard's {method}() answered {said}"
                )));
            }
        }
        // The system tells every application of a copy, this one too,
        // through its main thread a turn after the copy's; a step after
        // reads what it heard. Heard already, the wait is only longer.
        let until = Instant::now() + CLIPBOARD_HEARD;
        let turns = self.running()?.turns()?;
        self.running()?.turned_after(turns, until)?;
        self.settle()
    }

    /// Waits until the dialog has heard the picker: the picker is gone
    /// first, and a picked document is still copied then.
    fn heard(&mut self) -> Result<()> {
        let until = Instant::now() + PICKER;
        if !self.phone()?.wait_front(true, PICKER)? {
            return Err(BackendError::Failed(format!(
                "the application didn't come back from the document picker in {} s; {}",
                PICKER.as_secs(),
                self.phone()?.shown()
            )));
        }
        if let Some(dialog) = self.opened.take() {
            loop {
                // Counted before it is asked: an answer between the two
                // is a turn since.
                let turns = self.running()?.turns()?;
                if self.eval(&dialog, "visible")? != Value::Bool(true) {
                    break;
                }
                if Instant::now() > until {
                    return Err(BackendError::Failed(format!(
                        "the dialog {dialog:?} didn't hear the document picker's answer"
                    )));
                }
                self.running()?.turned_after(turns, until)?;
            }
        }
        self.settle()
    }
}

fn not_yet(what: &'static str) -> BackendError {
    BackendError::NotImplemented(what)
}

impl Backend for AndroidBackend {
    fn name(&self) -> &'static str {
        "android"
    }

    fn clock_is_real(&self) -> bool {
        true
    }

    /// All of the scenario's tidying is done here, at its end, and none
    /// is left to Drop: cucumber hands the finished world to its writer
    /// (`world.map(Arc::new)` in cucumber 0.23's runner), so Drop runs
    /// whenever the writer lets go of it, which can be while the next
    /// scenario turns the phone or runs the same application. The
    /// application is stopped first, so nothing it does on its way out
    /// comes after the settings are put back.
    fn put_back(&mut self) -> Result<()> {
        self.running = None;
        let Some(phone) = self.phone.clone() else {
            return Ok(());
        };
        self.close_saves(&phone);
        let left = self.left_as_found(&phone);
        // Every scenario has a token file of its own, so no later connect
        // removes this one's forward, and adb keeps it until it restarts:
        // a port forwarded here for any phone refuses the next scenario's
        // inspector there (#822).
        let forward = self.disconnect(&phone);
        let done = self.nothing_left(&forward);
        let left = match (left, forward) {
            (Ok(()), forward) => forward,
            (Err(BackendError::Failed(why)), Err(e)) => {
                Err(BackendError::Failed(format!("{why}; {e}")))
            }
            (left, _) => left,
        };
        // Only what the scenario made: the Downloads are the user's.
        for file in self.downloads.drain(..) {
            let _ = phone.shell(&format!("rm -f {}", quoted(&file)));
        }
        for dir in self.download_dirs.drain(..).rev() {
            let _ = phone.shell(&format!("rmdir {}", quoted(&dir)));
        }
        // What failed is tried once more by Drop, late as it may be: the
        // scenario has failed already, and a phone left changed is worse.
        if done {
            self.phone = None;
        }
        left
    }

    fn load(&mut self, files: &[QmlFile], entry: &str) -> Result<()> {
        self.running = None;
        self.entry = Some(entry.to_owned());
        let phone = self.phone()?.clone();
        phone.shell(&format!("am force-stop {}", phone.id))?;
        // Each scenario's application has never been asked for anything:
        // what an answer granted is taken back, and what it decided for
        // good is forgotten. An application that declares less has less
        // to take back.
        let forget: Vec<String> = DECLARED
            .iter()
            .map(|p| {
                format!(
                    "{{ pm revoke {id} {p}; pm clear-permission-flags {id} {p} user-set user-fixed; }} \
                     >/dev/null 2>&1",
                    id = phone.id
                )
            })
            .collect();
        phone.shell(&format!("{}; true", forget.join("; ")))?;
        phone.as_app(
            &format!("rm -rf {FILES} {FAULT} {XHR_LOCAL_READ} {BADGE} {ASKED} && mkdir -p {FILES}"),
            None,
        )?;
        if self.xhr_local_read {
            phone.as_app(&format!("touch {XHR_LOCAL_READ}"), None)?;
        }
        if let Some(count) = self.badge {
            phone.as_app(&format!("echo {count} > {BADGE}"), None)?;
        }
        for f in files {
            let name = if f.name == entry {
                "Main.qml"
            } else {
                f.name.as_str()
            };
            if Path::new(name)
                .components()
                .any(|c| !matches!(c, std::path::Component::Normal(_)))
            {
                return Err(BackendError::Failed(format!(
                    "{name}: a scenario's file is named below its directory"
                )));
            }
            let path = format!("{FILES}/{name}");
            phone.as_app(
                &format!("mkdir -p \"$(dirname {0})\" && cat > {0}", quoted(&path)),
                Some(&f.source),
            )?;
        }
        // What the system logged before is another scenario's. The events
        // log is cleared, as the lifecycle steps read it whole; the main
        // and crash logs are the whole phone's, another application's crash
        // or another run's on the same phone, and are read from now on.
        phone.shell(FORGET_EVENTS)?;
        self.started_at = Some(phone.shell("date +%s.%N")?.trim().to_owned());
        self.start()
    }

    fn set(&mut self, object: &str, property: &str, value: &Value) -> Result<()> {
        self.running()?
            .ask(
                "app_set_property",
                json!({"target": format!("#{object}"), "property": property, "value": value}),
            )
            .map(drop)
    }

    fn bind(&mut self, object: &str, property: &str, expression: &str) -> Result<()> {
        self.running()?
            .ask(
                "app_set_property",
                json!({"target": format!("#{object}"), "property": property, "binding": expression}),
            )
            .map(drop)
    }

    fn get(&mut self, object: &str, property: &str) -> Result<Value> {
        self.eval(object, property)
    }

    fn call(&mut self, object: &str, method: &str, args: &[Value]) -> Result<Value> {
        if method == "open" {
            self.opened = Some(object.to_owned());
        }
        let args: Vec<String> = args.iter().map(Value::to_string).collect();
        self.eval(object, &format!("{method}({})", args.join(", ")))
    }

    fn exists(&mut self, object: &str) -> Result<bool> {
        Ok(self.eval(object, "true").is_ok())
    }

    fn advance(&mut self, ms: u64) -> Result<()> {
        // The phone's clock is real, and the application is never alone on
        // it: the system's WebView, its dialogs and its services answer it
        // from other threads and processes, at times no rest of its own
        // tells. An application asleep with no wake due has not had the
        // time pass (#1440: a page's load came after a 2 s wait that took
        // 0.1 s), so the time is waited out in full, and then what came in
        // meanwhile is let run before the next step reads the scene.
        std::thread::sleep(Duration::from_millis(ms));
        self.settle()
    }

    fn click(&mut self, _: &str, _: &str) -> Result<()> {
        Err(not_yet("a click by role and name on the phone"))
    }

    fn key(&mut self, _: &str) -> Result<()> {
        Err(not_yet("keys on the phone"))
    }

    fn pointer(&mut self, _: PointerStep, _: f64, _: f64) -> Result<()> {
        Err(not_yet("the pointer on the phone"))
    }

    /// The tree the system's accessibility services read, TalkBack's, as
    /// UI Automator reads it: the application's nodes, with their Android
    /// classes as roles.
    fn a11y_tree(&mut self) -> Result<super::A11yNode> {
        // What a step before changed is in the tree the system reads once
        // the pass after it has run.
        self.settle()?;
        let phone = self.phone()?.clone();
        // The first service to read asks the application for its tree,
        // which it gives at its next pass: until then the system has the
        // screen's views and nothing of the application's.
        let until = Instant::now() + A11Y_TREE;
        loop {
            let xml = phone.by(until).shell(SCREEN_READ);
            let late = Instant::now() > until;
            match xml.map(|xml| screen_tree(&xml, &phone.id)) {
                Ok(tree) if late || tree.children.iter().any(has_something) => return Ok(tree),
                Err(e) if late => {
                    return Err(BackendError::Failed(format!(
                        "the system's accessibility tree was not read: {e}"
                    )));
                }
                _ => {}
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    }

    fn log(&mut self) -> Result<Vec<LogEntry>> {
        let told = self.running()?.ask("app_logs", json!({"level": "info"}))?;
        let entries = told["entries"].as_array().cloned().unwrap_or_default();
        Ok(entries
            .iter()
            .filter_map(|e| {
                let level = match e["level"].as_str()? {
                    "debug" => LogLevel::Debug,
                    "info" => LogLevel::Info,
                    "warning" => LogLevel::Warning,
                    _ => LogLevel::Critical,
                };
                Some(LogEntry {
                    level,
                    message: e["message"].as_str()?.to_owned(),
                })
            })
            .collect())
    }

    fn grab(&mut self) -> Result<Vec<u8>> {
        Err(not_yet("a picture of the phone's screen"))
    }

    fn as_device(&mut self) -> Option<&mut dyn Device> {
        Some(self)
    }

    fn as_platform(&mut self) -> Option<&mut dyn Platform> {
        Some(self)
    }

    fn as_tooling(&mut self) -> Option<&mut dyn Tooling> {
        Some(self)
    }

    fn as_reload(&mut self) -> Option<&mut dyn Reload> {
        Some(self)
    }

    fn as_assistive(&mut self) -> Option<&mut dyn Assistive> {
        Some(self)
    }
}

/// A file changed while the application runs goes to it as `ljos android
/// run --watch` sends a developer's save: over `adb reverse`, written
/// into the directory its user layer reads, which applies it with its
/// state kept.
impl Reload for AndroidBackend {
    fn watch_files(&mut self) {
        self.follows_saves = true;
    }

    fn change_file(&mut self, name: &str, source: Option<&str>) -> Result<()> {
        let path = if self.entry.as_deref() == Some(name) {
            "Main.qml"
        } else {
            name
        };
        let frame = match source {
            Some(text) => ljos_dev::sources::Frame::Put {
                path: path.to_owned(),
                bytes: text.as_bytes().to_vec(),
            },
            None => ljos_dev::sources::Frame::Gone {
                path: path.to_owned(),
            },
        };
        if self.saved_at.is_none() {
            self.saved_at = Some(self.generation()?);
        }
        self.saving.push(frame);
        Ok(())
    }

    /// Sends what was saved and waits for the application to apply all of
    /// it: its reload generation moves past the one before the first save
    /// and then holds for [`RELOAD_HOLDS`], longer than its watcher waits
    /// for a save's files to go quiet. The saves go together, so the
    /// watcher takes them as one; one it took apart moves the generation
    /// again within that time.
    fn reload(&mut self) -> Result<()> {
        let Some(before) = self.saved_at.take() else {
            return Ok(());
        };
        let saving = std::mem::take(&mut self.saving);
        self.send_saves(&saving)
            .map_err(|e| self.saves_failed(&e))?;
        let until = Instant::now() + SAVES;
        let mut moved: Option<(u64, Instant)> = None;
        loop {
            let now = self.generation()?;
            if now > before {
                match moved {
                    Some((at, since)) if at == now => {
                        if since.elapsed() >= RELOAD_HOLDS {
                            return self.settle();
                        }
                    }
                    _ => moved = Some((now, Instant::now())),
                }
            }
            if Instant::now() > until {
                let fault = self
                    .phone()?
                    .telling()
                    .as_app(&format!("cat {FAULT} 2>/dev/null || true"), None)
                    .unwrap_or_default();
                return Err(BackendError::Failed(format!(
                    "what was saved was not applied in {} s (the reload generation is still {now}){}",
                    SAVES.as_secs(),
                    if fault.trim().is_empty() {
                        String::new()
                    } else {
                        format!(": {}", fault.trim())
                    }
                )));
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    }

    fn reload_generation(&mut self) -> Result<u64> {
        self.generation()
    }
}

/// What a screen reader asks of the application, asked as TalkBack asks
/// it: by a service of the system's, here the scenario application's own
/// `ScenarioAccess`, which the system hands to the node.
impl Assistive for AndroidBackend {
    fn a11y_focus(&mut self, role: &str, name: &str) -> Result<()> {
        self.ask_node(role, name, ACTION_FOCUS, &[])
    }

    fn a11y_act(&mut self, role: &str, name: &str, action: super::A11yAction) -> Result<()> {
        let (action, arguments) = platform_action(action)?;
        self.ask_node(role, name, action, &arguments)
    }

    fn a11y_text(&mut self, role: &str, name: &str, action: super::A11yTextAction) -> Result<()> {
        match action {
            // Android counts in UTF-16 units: the same as characters in
            // the text the scenarios select in.
            super::A11yTextAction::Select(from, to) => self.ask_node(
                role,
                name,
                ACTION_SET_SELECTION,
                &[
                    (
                        "ACTION_ARGUMENT_SELECTION_START_INT",
                        Argument::Int(from as i64),
                    ),
                    (
                        "ACTION_ARGUMENT_SELECTION_END_INT",
                        Argument::Int(to as i64),
                    ),
                ],
            ),
            super::A11yTextAction::ReplaceSelection(_) | super::A11yTextAction::SetValue(_) => {
                Err(not_yet(
                    "changing text on the phone (AccessKit's adapter takes no ACTION_SET_TEXT)",
                ))
            }
        }
    }
}

impl AndroidBackend {
    /// Turns the scenarios' assistive technology on, as the only one,
    /// noting the settings first so they are put back as the scenario ends.
    /// Only while it is off: putting the settings again could have the
    /// system connect it again. It is off again after the application
    /// restarts, which stops its package, so what the settings say now is
    /// read, not what was noted.
    fn turn_access_on(&mut self, phone: &Phone) -> Result<()> {
        let service = format!("{}/{ACCESS_SERVICE}", phone.id);
        let services = phone.shell("settings get secure enabled_accessibility_services")?;
        let enabled = phone.shell("settings get secure accessibility_enabled")?;
        if access_is_on(&services, &enabled, &service) {
            return Ok(());
        }
        // Noted once a scenario: a restart's settings are this backend's.
        self.save(phone, "secure", "enabled_accessibility_services")?;
        self.save(phone, "secure", "accessibility_enabled")?;
        phone.shell(&format!(
            "settings put secure enabled_accessibility_services {}",
            quoted(&service)
        ))?;
        phone.shell("settings put secure accessibility_enabled 1")?;
        Ok(())
    }

    /// Asks the node with this role and name for `action`, then lets the
    /// application take it: a node that refuses is not an error, one that
    /// is not there is.
    fn ask_node(
        &mut self,
        role: &str,
        name: &str,
        action: i32,
        arguments: &[(&str, Argument)],
    ) -> Result<()> {
        let class = class_of_role(role)?;
        // What a step before changed is in the tree the system reads once
        // the pass after it has run.
        self.settle()?;
        let phone = self.phone()?.clone();
        self.turn_access_on(&phone)?;
        let command = format!(
            "am broadcast -n {} {}",
            quoted(&format!("{}/{ACCESS_ASK}", phone.id)),
            ask_extras(class, name, action, arguments)
        );
        let began = Instant::now();
        let mut found = None;
        loop {
            // Counted before the node is asked: the pass that applies the
            // action comes after it, and a rest from before it says nothing
            // of the action, so `settle` alone could take that one.
            let turns = self.running()?.turns()?;
            let answer = asked(&phone.shell(&command)?)?;
            // Until the application gave the system its tree, as a service
            // first asks for it, the node is not there.
            if asks_again(&answer, began, &mut found, Instant::now()) {
                std::thread::sleep(Duration::from_millis(100));
                continue;
            }
            match answer {
                Asked::Done => {
                    // An action that changes nothing may run no pass to
                    // see; the wait is then only longer.
                    let until = Instant::now() + ACCESS_APPLIES;
                    self.running()?.turned_after(turns, until)?;
                    return self.settle();
                }
                Asked::NoService => {
                    return Err(BackendError::Failed(format!(
                        "the system did not connect the scenarios' assistive technology in {ACCESS_CONNECTS:?}"
                    )));
                }
                Asked::NoNode(seen) => {
                    return Err(BackendError::Failed(format!(
                        "no {role:?} named {name:?} (the application's nodes: {seen})"
                    )));
                }
            }
        }
    }
}

impl Tooling for AndroidBackend {
    fn inspector(&mut self, ask: &Ask) -> Result<()> {
        match ask {
            Ask::Call { tool, args } => {
                let answer = self.running()?.call(tool, args.clone())?;
                self.seen.answer = Some(answer);
                Ok(())
            }
            Ask::Rests => self.rests(),
            _ => Err(BackendError::Unsupported {
                backend: "android",
                what: "an agent here only calls tools and sees the application rest",
            }),
        }
    }

    fn inspector_seen(&mut self) -> Result<Seen> {
        Ok(self.seen.clone())
    }
}

impl Platform for AndroidBackend {
    fn set_clipboard(&mut self, text: &str) -> Result<()> {
        self.clipboard_does("copyElsewhere", &[Value::from(text)])
    }

    fn clipboard(&mut self) -> Result<String> {
        match self.in_root(&clipboard_call("text", &[]))? {
            Value::String(text) => Ok(text),
            said => Err(BackendError::Failed(format!(
                "the system's clipboard could not be read: it answered {said}"
            ))),
        }
    }

    fn copy_picture(&mut self, width: u32, height: u32) -> Result<()> {
        self.clipboard_does("copyPicture", &[Value::from(width), Value::from(height)])
    }

    fn clipboard_picture(&mut self) -> Result<Option<(u32, u32)>> {
        match self.in_root(&clipboard_call("picture", &[]))? {
            Value::String(said) => picture_size(&said),
            said => Err(BackendError::Failed(format!(
                "the clipboard's picture() answered {said}"
            ))),
        }
    }

    fn open_link(&mut self, url: &str) -> Result<()> {
        let phone = self.phone()?.clone();
        let before = self.running.as_ref().map(|r| r.app.pid);
        let started = phone.open_link(url)?;
        if !phone.wait_front(true, STARTUP)? {
            return Err(BackendError::Failed(format!(
                "the application was not in front {} s after it was opened at {url}\n{}",
                STARTUP.as_secs(),
                phone.not_in_front(&started, self.started_at.as_deref())
            )));
        }
        // A link that started the application started a new inspector.
        if before.is_none() || phone.pid()? != before {
            self.connect()?;
        }
        self.wait_state(ACTIVE, "active")?;
        self.settle()
    }

    fn badge_at_start(&mut self, count: u32) -> Result<()> {
        if self.running.is_some() {
            // It reads the count once, as it starts.
            return Err(not_yet(
                "setting the badge of a running application on the phone",
            ));
        }
        self.badge = Some(count);
        Ok(())
    }

    fn badge_shown(&mut self) -> Result<u32> {
        let phone = self.phone()?.clone();
        // The application posts its notification from the main thread, a
        // moment after it sets the count; a count not there by then is
        // not shown.
        let shown = seen_until(
            Instant::now() + ASKING,
            ASKING,
            || phone.shell("dumpsys notification --noredact"),
            |dump: &String| Some(badge_in(dump, &phone.id)).filter(|n| *n != 0),
        )?;
        Ok(shown.unwrap_or(0))
    }

    fn xhr_local_read(&mut self) -> Result<()> {
        if self.running.is_some() {
            // It reads the word once, as it starts.
            return Err(not_yet(
                "letting a running application on the phone read local files",
            ));
        }
        self.xhr_local_read = true;
        Ok(())
    }

    fn system_dialogs(&mut self) -> Result<Vec<(String, String)>> {
        let phone = self.phone()?.clone();
        // A picker that was asked for takes a moment to come.
        let shown = if self.opened.is_some() {
            phone.wait_picker()?
        } else {
            phone.picker()?
        };
        // The picker shows no title.
        Ok(shown
            .map(|kind| (kind.to_owned(), String::new()))
            .into_iter()
            .collect())
    }

    fn answer_system_dialog(&mut self, answer: SystemDialogAnswer) -> Result<()> {
        let phone = self.phone()?.clone();
        let chosen = match &answer {
            SystemDialogAnswer::Button(_) => {
                return Err(not_yet("a button of the phone's own dialogs"));
            }
            SystemDialogAnswer::Dismiss => None,
            SystemDialogAnswer::Choose(paths) => match paths.as_slice() {
                [name] if !name.contains('/') => Some(name.as_str()),
                _ => {
                    return Err(not_yet(
                        "several documents, or a path, in the phone's picker",
                    ));
                }
            },
        };
        let kind = phone
            .wait_picker()?
            .ok_or_else(|| BackendError::Failed("the phone shows no document picker".into()))?;
        match chosen {
            None => phone.leave_picker()?,
            Some(name) => {
                if kind == "save file" {
                    let to = download_path(name)?;
                    if phone.has(&to)? {
                        return Err(BackendError::Failed(format!(
                            "the phone already holds {to}: the picker would save under another \
                             name, and finding that file would prove nothing"
                        )));
                    }
                    self.downloads.push(to);
                }
                phone.pick(kind, name)?;
            }
        }
        self.heard()
    }

    fn permissions_ask(&mut self) -> Result<()> {
        // A phone does.
        Ok(())
    }

    fn permission_requests(&mut self) -> Result<Vec<String>> {
        let phone = self.phone()?.clone();
        // The question is shown from the application's main thread, after
        // the request: a moment later.
        let asked = seen_until(
            Instant::now() + ASKING,
            ASKING,
            || phone.screen(),
            |nodes: &Vec<ScreenNode>| permission_asked(nodes),
        )?;
        Ok(asked.map(|name| vec![name.to_owned()]).unwrap_or_default())
    }

    fn answer_permission(&mut self, name: &str, granted: bool) -> Result<()> {
        let phone = self.phone()?.clone();
        let how = if granted { "grants" } else { "denies" };
        let shown = |phone: &Phone| -> Result<(Vec<ScreenNode>, String, String)> {
            let nodes = phone.screen()?;
            Ok((
                nodes,
                phone.shell("dumpsys activity activities")?,
                phone.shell("dumpsys window | grep mCurrentFocus")?,
            ))
        };
        // Where to tap and what was asked, from the one screen: read again
        // while it moves, as the answer's is after it. Only once the
        // question has the input focus: before, a tap goes to the window
        // under it, which takes none (the input dispatcher says "Not
        // sending touch gesture to … ActivityRecordInputSink").
        let found = seen_until(
            Instant::now() + PICKER,
            ASKING,
            || shown(&phone),
            |(nodes, activities, focus): &(Vec<ScreenNode>, String, String)| {
                (permission_asked(nodes) == Some(name)
                    && focused_window(focus).is_some_and(is_question))
                .then(|| permission_button(nodes, granted))
                .flatten()
                .map(|at| (at, Shown::of(nodes, activities)))
            },
        )?;
        let Some((at, asked)) = found else {
            return Err(BackendError::Failed(format!(
                "the phone showed no question of the {name:?} permission with a button that {how} it, \
                 and the input focus, within {} s",
                PICKER.as_secs()
            )));
        };
        let tapped_at = phone.shell("date +%s.%N")?.trim().to_owned();
        phone.tap(at)?;
        // The answer is taken once its question is gone. The application
        // need not be in front then: a request it queued behind this one
        // is asked next, with no frame of the application between them,
        // and may ask for the same permission.
        let answered = seen_until(
            Instant::now() + PICKER,
            ASKING,
            || shown(&phone),
            |(nodes, activities, _): &(Vec<ScreenNode>, String, String)| {
                Shown::of(nodes, activities).answers(&asked).then_some(())
            },
        )?;
        if answered.is_none() {
            let phone = phone.telling();
            let focus = phone
                .shell("dumpsys window | grep mCurrentFocus")
                .map(|f| focused_window(&f).unwrap_or("nothing").to_owned())
                .unwrap_or_else(|e| format!("unknown ({e})"));
            let dropped = match since_query(&tapped_at) {
                Some(query) => phone
                    .shell(&format!("{query} -b system -s InputDispatcher:W"))
                    .map(|log| dropped_touches(&log).join("; "))
                    .unwrap_or_else(|e| format!("unknown ({e})")),
                None => format!("unknown (the phone's clock read {tapped_at:?})"),
            };
            return Err(BackendError::Failed(format!(
                "the question of the {name:?} permission was still asked {} s after it was \
                 answered with a tap at {at:?}; the input focus is on {focus}, and the touches \
                 the system did not deliver since the tap: [{dropped}]",
                PICKER.as_secs()
            )));
        }
        // The system tells the application the answer before it resumes it,
        // and the application asks a question it queued only once it has
        // been told the one before: either says the answer is the
        // application's. Then it has taken it in once it settles.
        let told = seen_until(
            Instant::now() + PICKER,
            ASKING,
            || shown(&phone),
            |(nodes, activities, _): &(Vec<ScreenNode>, String, String)| {
                (package_in_front(activities, &phone.id)
                    || (permission_asked(nodes).is_some()
                        && Shown::of(nodes, activities).answers(&asked)))
                .then_some(())
            },
        )?;
        if told.is_none() {
            return Err(BackendError::Failed(format!(
                "the {name:?} permission's question is gone, but the application was not back in \
                 front, nor another question asked, {} s later: the answer did not reach it",
                PICKER.as_secs()
            )));
        }
        self.settle()
    }
}

/// What clears the system's events log as a scenario loads.
const FORGET_EVENTS: &str = "logcat -b events -c";

/// `logcat -d` of what was logged since `since`, the phone's clock in
/// seconds (`date +%s.%N`), to the millisecond; None for what is not a time.
fn since_query(since: &str) -> Option<String> {
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    let (seconds, fraction) = since.split_once('.').unwrap_or((since, ""));
    if !digits(seconds) || !(fraction.is_empty() || digits(fraction)) {
        return None;
    }
    let millis: String = fraction.chars().chain("000".chars()).take(3).collect();
    Some(format!("logcat -d -t {seconds}.{millis}"))
}

/// What [`Phone::endings_since`] found, as a failure tells it.
fn told_endings(ended: Result<Vec<String>>) -> String {
    match ended {
        Ok(ended) if ended.is_empty() => "nothing".to_owned(),
        Ok(ended) => ended.join("\n"),
        Err(e) => format!("(not known: {e})"),
    }
}

/// `e`, a call to an application that went, with why it went (`ended`).
fn gone_with(e: &BackendError, ended: &str) -> BackendError {
    BackendError::Failed(format!(
        "{e}\nwhat the application said wrong and how its processes ended:\n{ended}"
    ))
}

/// The logcat that reads what the application's user (`uid`) logged in the
/// main and crash logs since `since`, the phone's clock in seconds: to the
/// millisecond, as logcat takes it (`-t`, which implies `-d`). None for
/// what is not a user or a time, so that nothing else reaches the shell.
fn abort_query(uid: &str, since: &str) -> Option<String> {
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    if !digits(uid) {
        return None;
    }
    let (seconds, fraction) = since.split_once('.').unwrap_or((since, ""));
    if !digits(seconds) || !(fraction.is_empty() || digits(fraction)) {
        return None;
    }
    let millis: String = fraction.chars().chain("000".chars()).take(3).collect();
    Some(format!(
        "logcat -d -b main -b crash --uid={uid} -t {seconds}.{millis}"
    ))
}

/// What the system logs of a process that aborted: CheckJNI's refusal,
/// bionic's checks (`FORTIFY: pthread_mutex_lock called on a destroyed
/// mutex`), the signal it ended on, and the crash dump's message.
const ABORTED: [&str; 4] = [
    "JNI DETECTED ERROR",
    "FORTIFY:",
    "Fatal signal",
    "Abort message",
];

/// The developer option the system ends a hidden activity at once by
/// (`always_finish_activities`), as its Settings screen names it.
const DONT_KEEP: &str = "Don't keep activities";

/// Whether a node of the screen is the switch's row: the Settings
/// application writes the apostrophe as a typographer's.
fn is_dont_keep(node: &ScreenNode) -> bool {
    node.text.replace('\u{2019}', "'") == DONT_KEEP
}

/// How many of `package`'s activities the system still keeps a screen of,
/// in `dumpsys activity activities`: the records in its history (`Hist`)
/// not destroyed. A destroyed one stays listed until its task goes, with
/// no process (`app=null`) and `state=DESTROYED`.
fn screens_kept(activities: &str, package: &str) -> usize {
    let mut kept = 0;
    let mut record: Option<bool> = None;
    let theirs = format!(" {package}/");
    for line in activities.lines() {
        let trimmed = line.trim_start();
        if trimmed.starts_with("* ") {
            kept += usize::from(record.take().unwrap_or(false));
            if trimmed.starts_with("* Hist ") && trimmed.contains(&theirs) {
                record = Some(true);
            }
        } else if let Some(alive) = record.as_mut()
            && (trimmed.starts_with("app=null") || trimmed.starts_with("state=DESTROYED"))
        {
            *alive = false;
        }
    }
    kept + usize::from(record.unwrap_or(false))
}

/// One of the phone's settings as `settings get` read it before the
/// scenario changed it.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Setting {
    /// `system`, `secure` or `global`.
    namespace: &'static str,
    key: &'static str,
    was: String,
}

/// The commands that put `saved` back, the last changed first. A key that
/// was unset reads `null`, and is deleted again rather than set to that
/// word. The rotation is put back by the window manager, which writes both
/// of its settings itself: put through `settings`, its own record of the
/// lock it was turned with can be written back after the new value, as a
/// slow emulator showed (#823).
fn restored(saved: &[Setting]) -> Vec<String> {
    saved
        .iter()
        .rev()
        .map(
            |Setting {
                 namespace,
                 key,
                 was,
             }| match (*namespace, *key, was.as_str()) {
                (_, _, "null" | "") => format!("settings delete {namespace} {key}"),
                ("system", "user_rotation", turn @ ("0" | "1" | "2" | "3")) => {
                    format!("cmd window user-rotation lock {turn}")
                }
                ("system", "accelerometer_rotation", "1") => "cmd window user-rotation free".into(),
                ("system", "accelerometer_rotation", "0") => "cmd window user-rotation lock".into(),
                (_, _, was) => format!("settings put {namespace} {key} {}", quoted(was)),
            },
        )
        .collect()
}

/// How long a setting put back has to read as it was, and the display
/// to turn back to the lock put back: a slow emulator's turn takes
/// seconds.
const SETTLES_IN: Duration = Duration::from_secs(5);

/// [`tear_down`]'s pause on the phone: 50 ms at a time, [`SETTLES_IN`] in
/// all for each wait.
fn settles() -> impl FnMut(u32) -> bool {
    let mut until = Instant::now();
    move |tried| {
        if tried == 0 {
            until = Instant::now() + SETTLES_IN;
        }
        if Instant::now() >= until {
            return false;
        }
        std::thread::sleep(Duration::from_millis(50));
        true
    }
}

/// What a scenario's tidying could not do: the settings still to put
/// back, whether every activity still ends as it is left, and why.
#[derive(Debug, PartialEq, Eq)]
struct Left {
    saved: Vec<Setting>,
    finishing: bool,
    failed: Vec<String>,
}

/// Turns `always_finish` off (`finish_off`) when `finishing`, puts back
/// each of `saved`, the last changed first, and reads it back, through
/// `shell`. Each step is tried whatever an earlier one did: a switch the
/// Settings screen did not show still leaves the rotation put back. What
/// failed stays in [`Left`] for another try. Each is read back before the
/// next is put: the window manager turns a lock a moment after `cmd`
/// returns, and that late write would undo a `free` put after it.
/// A lock put back is also waited for until the display has turned to it,
/// since the window manager writes the lock again as the turn ends.
/// `pause(tried)` waits a moment more for the setting to read as it was put,
/// or the display to turn (`tried` 0 as it is first read again), false once
/// it is too late.
fn tear_down(
    saved: Vec<Setting>,
    finishing: bool,
    shell: &mut dyn FnMut(&str) -> Result<String>,
    finish_off: &mut dyn FnMut() -> Result<()>,
    pause: &mut dyn FnMut(u32) -> bool,
) -> Left {
    let mut failed = Vec::new();
    let mut finishing = finishing;
    if finishing {
        match finish_off() {
            Ok(()) => finishing = false,
            Err(e) => failed.push(e.to_string()),
        }
    }
    let mut undone = vec![false; saved.len()];
    for (at, setting) in saved.iter().enumerate().rev() {
        let command = restored(std::slice::from_ref(setting)).remove(0);
        if let Err(e) = shell(&command) {
            failed.push(format!("`{command}` failed: {e}"));
            undone[at] = true;
            continue;
        }
        let mut tried = 0;
        let off = loop {
            let read = |s: &Setting| shell(&format!("settings get {} {}", s.namespace, s.key));
            match not_put_back(std::slice::from_ref(setting), read) {
                Ok(Some(_)) if pause(tried) => tried += 1,
                Ok(off) => break off,
                Err(e) => {
                    break Some(format!(
                        "{} {} could not be read back: {e}",
                        setting.namespace, setting.key
                    ));
                }
            }
        };
        if let Some(why) = off {
            // A rotation that does not read as put back says what the
            // window manager holds and where the display is turned: a
            // late write of its own reads differently from a lost `cmd`.
            let why = if setting.namespace == "system" && ROTATION.contains(&setting.key) {
                format!("{why} ({})", rotation_now(shell))
            } else {
                why
            };
            failed.push(why);
            undone[at] = true;
        } else if let Some(turn) = locked_to(&command) {
            // The settings read as locked before the display has turned
            // back, and the window manager writes the lock again as the
            // turn ends: a `free` put before then is locked once more
            // (lifecycle.feature:65 after the landscape outline).
            // A dump that could not be read is waited through like one
            // still turning: taken as turned, it would free too early.
            let mut tried = 0;
            loop {
                let turned = shell("dumpsys display")
                    .is_ok_and(|dump| display_turn(&dump).is_none_or(|now| now == turn));
                if turned || !pause(tried) {
                    break;
                }
                tried += 1;
            }
        }
    }
    // Turning the switch off again turns the developer settings on, so a
    // retry of it needs every value, put back already or not. What is
    // kept keeps the order it was changed in, as `restored` takes it.
    let saved = saved
        .into_iter()
        .zip(undone)
        .filter(|(_, undone)| finishing || *undone)
        .map(|(setting, _)| setting)
        .collect();
    Left {
        saved,
        finishing,
        failed,
    }
}

/// The settings the window manager writes as the phone is locked or freed.
const ROTATION: [&str; 2] = ["accelerometer_rotation", "user_rotation"];

/// The turn `command` locks the phone to, if it is a lock to one.
fn locked_to(command: &str) -> Option<&str> {
    command
        .strip_prefix("cmd window user-rotation lock ")
        .filter(|turn| matches!(*turn, "0" | "1" | "2" | "3"))
}

/// The turn of the default display in `dumpsys display`, as the window
/// manager last gave it: the first logical display's `rotation`. `None`
/// when the dump says none, and nothing is waited for.
fn display_turn(dump: &str) -> Option<&str> {
    let (_, info) = dump.split_once("mOverrideDisplayInfo=DisplayInfo{")?;
    let line = info.lines().next()?;
    let (_, turn) = line.split_once(", rotation ")?;
    let end = turn
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(turn.len());
    (end > 0).then(|| &turn[..end])
}

/// What the window manager holds of the rotation and where the display
/// is turned, for a rotation that did not read as put back.
fn rotation_now(shell: &mut dyn FnMut(&str) -> Result<String>) -> String {
    let held = match shell("cmd window user-rotation") {
        Ok(out) => format!("the window manager holds `{}`", out.trim()),
        Err(e) => format!("the window manager's rotation could not be read: {e}"),
    };
    let turned = match shell("dumpsys display") {
        Ok(dump) => match display_turn(&dump) {
            Some(turn) => format!("the display is turned to {turn}"),
            None => "the display's turn is not in its dump".to_owned(),
        },
        Err(e) => format!("the display could not be read: {e}"),
    };
    format!("{held}, {turned}")
}

/// What `read` says of each of `saved` that is not what it was, as one
/// line per setting; `None` when all read back as they were.
fn not_put_back(
    saved: &[Setting],
    mut read: impl FnMut(&Setting) -> Result<String>,
) -> Result<Option<String>> {
    // An unset key reads `null`; what `restored` deleted reads so again.
    let unset = |v: &str| matches!(v, "null" | "");
    let mut off = Vec::new();
    for setting in saved {
        let now = read(setting)?;
        let now = now.trim();
        if now != setting.was && !(unset(now) && unset(&setting.was)) {
            off.push(format!(
                "{} {} reads {now}, was {}",
                setting.namespace, setting.key, setting.was
            ));
        }
    }
    Ok((!off.is_empty()).then(|| off.join("; ")))
}

/// The bytes one of the application's trims gave back, from the line the
/// shell logs for it (`short of memory: trimmed at …, N bytes given
/// back`), as logcat writes it after its time, process and tag; `None` for
/// any other line.
fn trimmed_bytes(line: &str) -> Option<usize> {
    let (_, rest) = line.split_once("short of memory: trimmed at ")?;
    let (_, freed) = rest.rsplit_once(", ")?;
    freed.strip_suffix(" bytes given back")?.parse().ok()
}

/// What in the UI thread's last rest (`app_watch`'s `rest`) is still to
/// be done, if anything: the pass of a reload or input that came after it,
/// a wake it asked for, a frame it owes, an animation under way.
fn not_idle(rest: &Value) -> Option<String> {
    if is_stale(rest) {
        return Some("the pass of its last reload or input has not ended".into());
    }
    if let Some(ms) = rest["wake_in_ms"].as_u64() {
        return Some(format!("it asks to be woken in {ms} ms"));
    }
    if rest["frame_owed"] == Value::Bool(true) {
        return Some("it owes its window a frame".into());
    }
    if rest["animating"] == Value::Bool(true) {
        return Some("an animation is under way".into());
    }
    None
}

/// How the UI thread's turns are watched: what [`Running`] asks the
/// inspector, apart so a test can turn the thread between the asks.
trait Watched {
    fn turns(&mut self) -> Result<(u64, u64)>;
    fn rest(&mut self) -> Result<(u64, Value)>;
    fn turned_after(&mut self, turns: (u64, u64), deadline: Instant) -> Result<bool>;
}

impl<P: Reached> Watched for Running<P> {
    fn turns(&mut self) -> Result<(u64, u64)> {
        Running::turns(self)
    }

    fn rest(&mut self) -> Result<(u64, Value)> {
        Running::rest(self)
    }

    fn turned_after(&mut self, turns: (u64, u64), deadline: Instant) -> Result<bool> {
        Running::turned_after(self, turns, deadline)
    }
}

/// Fails unless the rest the UI thread is in has nothing left to do and
/// it runs no pass while it is watched for [`IDLE_WATCH`].
fn stays_idle(running: &mut impl Watched) -> Result<()> {
    // Counted before the rest is read: a pass run between the two asks is
    // then seen by one or the other, never by neither.
    let turns = running.turns()?;
    let (rests, rest) = running.rest()?;
    if let Some(why) = not_idle(&rest) {
        return Err(BackendError::Failed(format!(
            "the application is not idle {} s after it was left: {why}",
            SEEN.as_secs()
        )));
    }
    if running.turned_after(turns, Instant::now() + IDLE_WATCH)? {
        let (now, _) = running.rest()?;
        return Err(BackendError::Failed(format!(
            "the application is not idle: it ran a pass within {} ms of resting \
             ({} rests since)",
            IDLE_WATCH.as_millis(),
            now.saturating_sub(rests)
        )));
    }
    Ok(())
}

/// How long an application at rest is watched for anything that wakes it.
const IDLE_WATCH: Duration = Duration::from_secs(1);

impl Phone {
    /// Sets the developer option that ends every activity the user leaves
    /// (`always_finish` on). The system follows the option only as its
    /// Settings application sets it: `settings put` alone changes what
    /// `settings get` says and not what the system does (Android 16), so
    /// the switch is tapped on that screen, as the developer sets it.
    fn always_finish(&self, on: bool) -> Result<()> {
        let want = if on { "1" } else { "0" };
        let setting = "settings get global always_finish_activities";
        // The switch shows the setting: written the other way first, the
        // tap turns it the way wanted whatever the system followed.
        let other = if on { "0" } else { "1" };
        self.shell(&format!(
            "settings put global always_finish_activities {other}"
        ))?;
        self.shell("settings put global development_settings_enabled 1")?;
        self.shell(
            "am start -W -a android.settings.APPLICATION_DEVELOPMENT_SETTINGS \
             --es :settings:fragment_args_key immediately_destroy_activities",
        )?;
        let at = self.wait_screen(&format!("developer option {DONT_KEEP:?}"), |nodes| {
            nodes.iter().find(|n| is_dont_keep(n)).map(|n| n.at)
        })?;
        self.tap(at)?;
        let until = Instant::now() + SEEN;
        while self.shell(setting)?.trim() != want {
            if Instant::now() > until {
                return Err(BackendError::Failed(format!(
                    "the developer option {DONT_KEEP:?} was not turned {} {} s after it was tapped",
                    if on { "on" } else { "off" },
                    SEEN.as_secs()
                )));
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        self.shell("input keyevent KEYCODE_HOME").map(drop)
    }
}

impl Device for AndroidBackend {
    fn leave_for_home(&mut self) -> Result<()> {
        let phone = self.phone()?.clone();
        if self.running.is_some() {
            self.trims_before_home = self.trims()?.len();
        }
        phone.shell("input keyevent KEYCODE_HOME")?;
        if !phone.wait_front(false, SEEN)? {
            return Err(BackendError::Failed(format!(
                "the application was still in front {} s after Home",
                SEEN.as_secs()
            )));
        }
        // The system puts another activity in front before it tells the
        // application it was stopped: what follows is for an application
        // that knows it is hidden.
        if self.running.is_some() {
            self.wait_state(HIDDEN, "hidden")?;
        }
        Ok(())
    }

    fn open_again(&mut self) -> Result<()> {
        let phone = self.phone()?.clone();
        let before = self.running.as_ref().map(|r| r.app.pid);
        let started = phone.start(false)?;
        if !phone.wait_front(true, STARTUP)? {
            return Err(BackendError::Failed(format!(
                "the application was not in front {} s after it was opened\n{}",
                STARTUP.as_secs(),
                phone.not_in_front(&started, self.started_at.as_deref())
            )));
        }
        // A new process is a new inspector; the one before went with the
        // process it was in.
        if before.is_none() || phone.pid()? != before {
            self.connect()?;
        }
        // In front once it has the keyboard, as the user sees it.
        self.wait_state(ACTIVE, "active")?;
        self.settle()
    }

    fn turn(&mut self, landscape: bool) -> Result<()> {
        let phone = self.phone()?.clone();
        let want = if landscape { "1" } else { "0" };
        self.save(&phone, "system", "accelerometer_rotation")?;
        self.save(&phone, "system", "user_rotation")?;
        // Turned by the user's own lock, not the sensor: an emulator's
        // sensor says the phone stands, whatever it was told before. The
        // window manager sets the lock, as the quick setting does, so its
        // record and the settings agree when they are put back.
        phone.shell(&format!("cmd window user-rotation lock {want}"))?;
        // Turned once the window the application sees is as wide as the
        // turn makes it: a frame drawn before that is of the old size.
        let until = Instant::now() + SEEN;
        loop {
            let status = self.running()?.ask("app_status", json!({}))?;
            let window = &status["windows"][0];
            let (w, h) = (window["width"].as_f64(), window["height"].as_f64());
            if let (Some(w), Some(h)) = (w, h)
                && (w > h) == landscape
                && w != h
            {
                break;
            }
            if Instant::now() > until {
                return Err(BackendError::Failed(format!(
                    "the application's window was {w:?} by {h:?} {} s after the phone turned to {}",
                    SEEN.as_secs(),
                    if landscape { "landscape" } else { "portrait" }
                )));
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        self.settle()
    }

    fn back(&mut self) -> Result<()> {
        self.phone()?.shell("input keyevent KEYCODE_BACK")?;
        // Back with nothing to go back to takes the application behind;
        // its inspector answers either way.
        self.settle()
    }

    fn end_screen(&mut self) -> Result<()> {
        // The system ends a hidden application's screen when it is short
        // of memory; told to end every screen it hides, it does so at
        // once. The application is hidden again the way the user hid it.
        let phone = self.phone()?.clone();
        // The option's screen is reached only with developer settings on,
        // which `always_finish` turns on and the tidying leaves on: turned
        // off, they take adb with them (the system turns its debugging off
        // too, for good, until the phone is wiped), and the runner reaches
        // the phone only through adb. A phone found with them off is an
        // emulator, whose adb works without them.
        self.finishing = true;
        phone.always_finish(true)?;
        let ended = (|| {
            let started = phone.start(false)?;
            if !phone.wait_front(true, STARTUP)? {
                return Err(BackendError::Failed(format!(
                    "the application was not in front {} s after it was opened\n{}",
                    STARTUP.as_secs(),
                    phone.not_in_front(&started, self.started_at.as_deref())
                )));
            }
            phone.shell("input keyevent KEYCODE_HOME")?;
            let until = Instant::now() + SEEN;
            loop {
                let said = phone.shell("dumpsys activity activities")?;
                let kept = screens_kept(&said, &phone.id);
                if kept == 0 {
                    return Ok(());
                }
                if Instant::now() > until {
                    return Err(BackendError::Failed(format!(
                        "the system kept {kept} of the application's screens {} s after it was hidden",
                        SEEN.as_secs()
                    )));
                }
                std::thread::sleep(Duration::from_millis(100));
            }
        })();
        phone.always_finish(false)?;
        self.finishing = false;
        ended
    }

    fn running(&mut self) -> Result<bool> {
        Ok(self.phone()?.pid()?.is_some())
    }

    fn in_front(&mut self) -> Result<bool> {
        self.phone()?.in_front()
    }

    fn not_responding(&mut self) -> Result<bool> {
        let phone = self.phone()?.clone();
        // The system logs each "not responding" as `am_anr`; the log was
        // cleared as the scenario's files were written.
        let said = phone.shell("logcat -d -b events -s am_anr")?;
        Ok(said.lines().any(|l| l.contains(&phone.id)))
    }

    fn aborts(&mut self) -> Result<Vec<String>> {
        // The process that aborted is gone. CheckJNI says what it refused
        // in the main log, bionic what it caught (`FORTIFY:`) and the
        // signal it ended on in the crash log, and the crash dump its
        // abort message there too.
        Ok(self
            .logged()?
            .lines()
            .filter(|l| ABORTED.iter().any(|said| l.contains(said)))
            .map(str::to_owned)
            .collect())
    }

    fn connect_inspector(&mut self) -> Result<()> {
        self.connect()
    }

    fn disconnect_inspector(&mut self) -> Result<()> {
        self.running = None;
        let phone = self.phone()?.clone();
        self.left_port = Some(self.connected_port()?);
        self.disconnect(&phone)
    }

    fn connect_inspector_anew(&mut self) -> Result<()> {
        let before = self.connected_port()?;
        // The inspector chooses its port on the phone: a process started
        // anew may get the last one's again, and then the connect keeps
        // the forward it made, rightly. Started once more, it gets
        // another; three alike say something keeps the port.
        for _ in 0..3 {
            self.start()?;
            if self.connected_port()? != before {
                self.left_port = Some(before);
                return Ok(());
            }
        }
        Err(BackendError::Failed(format!(
            "the application, started anew three times, served its inspector at port {before} \
             each time, the port of the connect before: no connect to another port replaced it"
        )))
    }

    fn inspector_forwarded(&mut self) -> Result<bool> {
        let phone = self.phone()?.clone();
        let port = self.left_port.ok_or_else(|| {
            BackendError::Failed(
                "the developer neither disconnected from the inspector nor connected to one \
                 started anew"
                    .into(),
            )
        })?;
        let listed = phone.output(
            phone.adb().args(["forward", "--list"]),
            "forward --list",
            None,
            phone.answers_in,
        )?;
        Ok(forwards_port(&listed, &phone.serial, port))
    }

    fn short_of_memory(&mut self) -> Result<()> {
        let phone = self.phone()?.clone();
        let before = self.trims()?.len();
        let pid = self.running()?.app.pid;
        // `RUNNING_LOW`, which the system sends a process in front or
        // behind; a background level it refuses for a process it still
        // counts as seen, as it does for a while after Home.
        phone.shell(&format!("am send-trim-memory {pid} RUNNING_LOW"))?;
        let until = Instant::now() + SEEN;
        while self.trims()?.len() <= before {
            if Instant::now() > until {
                return Err(BackendError::Failed(format!(
                    "the application logged no trim {} s after the system said it was short of memory",
                    SEEN.as_secs()
                )));
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        Ok(())
    }

    fn memory_given_back(&mut self) -> Result<usize> {
        // Hiding it is a trim of its own on a phone (`onTrimMemory` with
        // `TRIM_MEMORY_UI_HIDDEN`), which gives back what the trim the
        // scenario asked for then finds already given: all of them count.
        let trims = self.trims()?;
        Ok(trims.iter().skip(self.trims_before_home).sum())
    }

    fn end_process(&mut self) -> Result<()> {
        let phone = self.phone()?.clone();
        // `am kill` ends only a process the user does not see, as the
        // system does to save memory: the application goes behind the home
        // screen first, and is killed again until the system has stopped
        // counting it as seen.
        phone.shell("input keyevent KEYCODE_HOME")?;
        let until = Instant::now() + SEEN;
        while {
            phone.shell(&format!("am kill {}", phone.id))?;
            phone.pid()?.is_some()
        } {
            if Instant::now() > until {
                return Err(BackendError::Failed(format!(
                    "the application's process still ran {} s after the system ended it",
                    SEEN.as_secs()
                )));
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        self.running = None;
        Ok(())
    }

    fn own_directory(&mut self, path: &str) -> Result<bool> {
        let phone = self.phone()?.clone();
        let data = phone.data_dir()?;
        // The same directory by either of the names the system gives it.
        let own = [data.clone(), format!("/data/data/{}", phone.id)]
            .iter()
            .any(|d| path == d || path.starts_with(&format!("{d}/")));
        if !own {
            return Ok(false);
        }
        let said = phone.as_app(
            &format!("test -d {} && echo yes || true", quoted(path)),
            None,
        )?;
        Ok(said.trim() == "yes")
    }

    fn app_directory(&mut self, name: &str) -> Result<Vec<String>> {
        let phone = self.phone()?.clone();
        let data = phone.data_dir()?;
        Ok(vec![
            format!("{data}/{name}"),
            format!("/data/data/{}/{name}", phone.id),
        ])
    }

    fn broadcast(&mut self, action: &str) -> Result<()> {
        // To the package: since Android 8 a receiver the manifest declares
        // hears no broadcast that is not sent to its package.
        let phone = self.phone()?.clone();
        let said = phone.shell(&format!(
            "am broadcast -a {} -p {}",
            quoted(action),
            phone.id
        ))?;
        if said.contains("Broadcast completed") {
            Ok(())
        } else {
            Err(BackendError::Failed(format!(
                "the broadcast {action:?} was not delivered: {}",
                said.trim()
            )))
        }
    }

    fn files_hold(&mut self, text: &str) -> Result<bool> {
        let said = self.phone()?.as_app(
            &format!("grep -rlF -- {} . 2>/dev/null || true", quoted(text)),
            None,
        )?;
        Ok(!said.trim().is_empty())
    }

    fn keep_secret(&mut self, service: &str, key: &str, secret: &str) -> Result<()> {
        self.secrets("keep", &[service, key, secret]).map(drop)
    }

    fn remove_secret(&mut self, service: &str, key: &str) -> Result<()> {
        self.secrets("remove", &[service, key]).map(drop)
    }

    fn read_secret(&mut self, service: &str, key: &str) -> Result<Option<String>> {
        let (found, secret) = self.secrets("read", &[service, key])?;
        Ok(found.then_some(secret))
    }

    fn keeps_permission(&mut self, url: &str) -> Result<bool> {
        let phone = self.phone()?.clone();
        let dump = phone.shell("dumpsys activity permissions")?;
        let url = percent_decoded(url);
        Ok(kept_permissions(&dump, &phone.id)
            .iter()
            .any(|kept| percent_decoded(kept) == url))
    }

    fn put_download(&mut self, path: &str, text: &str) -> Result<()> {
        let to = download_path(path)?;
        let phone = self.phone()?.clone();
        if !self.downloads.contains(&to) && phone.has(&to)? {
            return Err(BackendError::Failed(format!(
                "the phone already holds {to}, and the runner replaces no file of the phone's: \
                 remove it to run this scenario"
            )));
        }
        for (at, _) in path.match_indices('/') {
            let dir = download_path(&path[..at])?;
            if !phone.has(&dir)? {
                phone.shell(&format!("mkdir {}", quoted(&dir)))?;
                self.download_dirs.push(dir);
            }
        }
        let from = self.dir()?.join("download");
        std::fs::write(&from, text)?;
        let mut push = phone.adb();
        push.arg("push").arg(&from).arg(&to);
        if !self.downloads.contains(&to) {
            self.downloads.push(to.clone());
        }
        phone
            .output(&mut push, "push", None, pushed_in(text.len()))
            .map(drop)
    }

    fn download_exists(&mut self, path: &str) -> Result<bool> {
        let at = download_path(path)?;
        self.phone()?.has(&at)
    }
}

/// Whether `ljos android connect` said the inspector's port here is
/// already forwarded, so its forward could not be made: its own words
/// (`connect` in crates/ljos_cli/src/android.rs, whose tests hold them).
fn port_taken_here(said: &str) -> bool {
    said.contains("could not be forwarded to the inspector")
}

/// The port of an `http://host:port/…` address.
fn url_port(url: &str) -> Option<u16> {
    let authority = url.strip_prefix("http://")?.split('/').next()?;
    authority.rsplit_once(':')?.1.parse().ok()
}

/// Whether `adb forward --list` says `serial` holds a forward from `port`
/// here.
fn forwards_port(listed: &str, serial: &str, port: u16) -> bool {
    let local = format!("tcp:{port}");
    listed.lines().any(|line| {
        let mut fields = line.split_whitespace();
        fields.next() == Some(serial) && fields.next() == Some(local.as_str())
    })
}

#[cfg(test)]
mod tests {
    use super::{
        A_READ, ACTION_SCROLL_BACKWARD, ACTION_SCROLL_FORWARD, ACTION_SET_SELECTION, ANSWERS_IN,
        AndroidBackend, Argument, Asked, BackendError, FORGET_EVENTS, Phone, ROLE_CLASSES, Setting,
        Shown, TOLD_IN, Watched, abort_query, about_package, access_is_on, ask_extras, asked,
        asks_again, badge_in, class_of_role, clipboard_call, deadline, display_turn, download_path,
        dropped_touches, ended_within, endings, focused_window, forwards_port, front_record,
        gone_with, is_dont_keep, is_question, kept_permissions, locked_to, not_ended, not_idle,
        not_put_back, package_in_front, percent_decoded, permission_asked, permission_button,
        picker_shown, picture_size, platform_action, port_taken_here, pushed_in, quoted, restored,
        role_of_class, scenario_dir, screen_nodes, screen_tree, screens_kept, secrets_answer,
        secrets_call, seen_until, since_query, stays_idle, tear_down, told_endings, trimmed_bytes,
        url_port,
    };
    use serde_json::{Value, json};
    use std::time::{Duration, Instant};

    /// A child of `sh -c script`, its pipes piped.
    #[cfg(unix)]
    fn sh(script: &str, stdin: bool) -> std::process::Child {
        std::process::Command::new("sh")
            .args(["-c", script])
            .stdin(if stdin {
                std::process::Stdio::piped()
            } else {
                std::process::Stdio::null()
            })
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .spawn()
            .unwrap()
    }

    /// Whether a process (a zombie too) has the id `pid`.
    #[cfg(unix)]
    fn is_there(pid: u32) -> bool {
        std::process::Command::new("kill")
            .args(["-0", &pid.to_string()])
            .stderr(std::process::Stdio::null())
            .status()
            .unwrap()
            .success()
    }

    /// A phone whose adb is `sh -c script`: the script's `$4` is the
    /// command given to the phone's shell.
    fn stand_in(script: &str, answers_in: Duration) -> Phone {
        Phone {
            serial: "emulator-5554".into(),
            id: "dev.ljos.scenarios".into(),
            sources: None,
            adb: "sh".into(),
            adb_args: vec!["-c".into(), script.into(), "adb".into()],
            answers_in,
        }
    }

    /// The issue repro (#1593's review): a read for a failure's message
    /// waited for adb with no end, so a phone that didn't answer kept the
    /// failure from being told.
    #[cfg(unix)]
    #[test]
    fn a_child_that_does_not_end_in_time_is_stopped_and_reaped() {
        let child = sh("echo started; exec sleep 30", false);
        let pid = child.id();
        let began = Instant::now();
        let out = ended_within(child, None, Duration::from_millis(300)).unwrap();
        assert!(out.is_none(), "{out:?}");
        assert!(
            began.elapsed() < Duration::from_secs(5),
            "{:?}",
            began.elapsed()
        );
        // Reaped: a zombie still answers `kill -0`.
        assert!(!is_there(pid), "{pid} is still there");
    }

    #[cfg(unix)]
    #[test]
    fn a_child_that_ends_in_time_gives_what_it_printed() {
        let child = sh("echo said; echo told >&2; exit 3", false);
        let out = ended_within(child, None, Duration::from_secs(10))
            .unwrap()
            .unwrap();
        assert_eq!(out.stdout, b"said\n");
        assert_eq!(out.stderr, b"told\n");
        assert_eq!(out.status.code(), Some(3));
    }

    #[cfg(unix)]
    #[test]
    fn a_child_is_given_its_stdin() {
        let child = sh("cat", true);
        let out = ended_within(child, Some(b"one\ntwo\n".to_vec()), Duration::from_secs(10))
            .unwrap()
            .unwrap();
        assert_eq!(out.stdout, b"one\ntwo\n");
        assert!(out.status.success());
    }

    /// More stdin than a pipe holds, to a child that reads none of it: the
    /// write mustn't keep the caller past the deadline.
    #[cfg(unix)]
    #[test]
    fn a_child_that_reads_none_of_its_stdin_is_still_stopped() {
        let child = sh("exec sleep 30", true);
        let pid = child.id();
        let began = Instant::now();
        let out = ended_within(child, Some(vec![b'x'; 1 << 20]), Duration::from_millis(300));
        assert!(out.unwrap().is_none());
        assert!(
            began.elapsed() < Duration::from_secs(5),
            "{:?}",
            began.elapsed()
        );
        assert!(!is_there(pid), "{pid} is still there");
    }

    /// adb starting its server is such a child: what the child started
    /// keeps its stdout open after the child ended.
    #[cfg(unix)]
    #[test]
    fn a_pipe_held_open_after_the_child_ended_does_not_hold_the_caller() {
        let child = sh("echo said; sleep 3 & exit 0", false);
        let began = Instant::now();
        let out = ended_within(child, None, Duration::from_secs(20))
            .unwrap()
            .unwrap();
        assert!(
            began.elapsed() < Duration::from_secs(2),
            "{:?}",
            began.elapsed()
        );
        assert_eq!(out.stdout, b"said\n");
        assert!(out.status.success());
    }

    #[test]
    fn a_call_ends_before_the_scenario_s_watchdog_fires() {
        let thirty = Duration::from_secs(30);
        assert_eq!(deadline(thirty, None), (thirty, false));
        assert_eq!(
            deadline(thirty, Some(Duration::from_secs(300))),
            (thirty, false)
        );
        assert_eq!(
            deadline(thirty, Some(Duration::from_secs(12))),
            (Duration::from_secs(7), true)
        );
        assert_eq!(
            deadline(thirty, Some(Duration::from_secs(2))),
            (Duration::ZERO, true)
        );
    }

    #[test]
    fn a_call_that_did_not_end_names_itself_and_its_deadline() {
        assert_eq!(
            not_ended("adb -s s (dumpsys)", Duration::from_secs(30), false),
            "adb -s s (dumpsys) didn't end in 30 s"
        );
        assert_eq!(
            not_ended("adb -s s (dumpsys)", Duration::from_millis(7300), true),
            "adb -s s (dumpsys) didn't end in 7.3 s, what the scenario had left before its deadline"
        );
        assert!(pushed_in(0) == ANSWERS_IN);
        assert!(pushed_in(64 << 20) > ANSWERS_IN + Duration::from_secs(60));
    }

    #[cfg(unix)]
    #[test]
    fn a_phone_call_that_does_not_end_fails_naming_its_command() {
        let phone = stand_in("exec sleep 30", Duration::from_millis(300));
        let began = Instant::now();
        let failed = phone.shell("dumpsys window").unwrap_err().to_string();
        assert!(
            failed.ends_with("adb -s emulator-5554 (dumpsys window) didn't end in 0.3 s"),
            "{failed}"
        );
        assert!(began.elapsed() < Duration::from_secs(5));
    }

    /// `wait_front`'s own deadline was only looked at between reads: one
    /// read that stalled outlasted it.
    #[cfg(unix)]
    #[test]
    fn a_wait_whose_read_stalls_ends() {
        let phone = stand_in("exec sleep 30", Duration::from_millis(300));
        let began = Instant::now();
        let failed = phone
            .wait_front(true, Duration::from_millis(100))
            .unwrap_err()
            .to_string();
        assert!(
            failed.contains("(dumpsys activity activities) didn't end in 0.3 s"),
            "{failed}"
        );
        assert!(began.elapsed() < Duration::from_secs(5));
    }

    /// A screen the stand-in's `uiautomator dump` prints.
    const ALLOW_SCREEN: &str = r#"<hierarchy rotation="0"><node text="Allow" resource-id="android:id/button1" class="android.widget.Button" content-desc="" enabled="true" bounds="[0,0][10,10]" /></hierarchy>"#;

    /// What `dumpsys activity activities` says with the picker in front.
    const PICKER_FRONT: &str =
        "  topResumedActivity=ActivityRecord{1 u0 com.android.documentsui/.picker.PickActivity t9}";

    /// CodeRabbit on #1593: an activity read that failed dropped the
    /// screen's words, though the screen was read.
    #[cfg(unix)]
    #[test]
    fn what_is_shown_tells_a_screen_read_when_the_activity_read_stalls() {
        let phone = stand_in(
            &format!(
                "case \"$4\" in dumpsys*) exec sleep 30;; *uiautomator*) printf '%s' '{ALLOW_SCREEN}';; esac"
            ),
            Duration::from_millis(300),
        );
        let began = Instant::now();
        assert_eq!(
            phone.shown(),
            "what is in front was not read: adb -s emulator-5554 (dumpsys activity activities) \
             didn't end in 0.3 s, the screen has [\"Allow\"]"
        );
        assert!(began.elapsed() < Duration::from_secs(5));
    }

    #[cfg(unix)]
    #[test]
    fn what_is_shown_tells_the_activity_when_the_screen_read_stalls() {
        let phone = stand_in(
            &format!(
                "case \"$4\" in dumpsys*) echo '{PICKER_FRONT}';; *uiautomator*) exec sleep 30;; esac"
            ),
            Duration::from_millis(300),
        );
        let shown = phone.shown();
        assert!(
            shown.starts_with(
                "in front is topResumedActivity=ActivityRecord{1 u0 \
                 com.android.documentsui/.picker.PickActivity t9}, the screen was not read: adb -s \
                 emulator-5554 (rm -f /data/local/tmp/ljos-screen.xml"
            ),
            "{shown}"
        );
        assert!(shown.ends_with("didn't end in 0.3 s"), "{shown}");
    }

    /// A read that tells a failure is given [`TOLD_IN`] at most, however
    /// long the phone's other calls may take.
    #[test]
    fn a_read_that_tells_a_failure_is_given_less() {
        let phone = stand_in("true", ANSWERS_IN);
        assert_eq!(phone.telling().answers_in, TOLD_IN);
        assert_eq!(phone.by(Instant::now()).answers_in, A_READ);
        let rest = phone
            .by(Instant::now() + Duration::from_secs(20))
            .answers_in;
        assert!(rest > A_READ && rest <= Duration::from_secs(20), "{rest:?}");
    }

    // Trimmed from Android 16's `dumpsys activity activities`, the
    // application's screen kept behind the home screen.
    const KEPT: &str = "\
  * Task{80cd59b #25 type=standard A=10216:dev.ljos.scenarios U=0 visible=false sz=1}
    mLastPausedActivity: ActivityRecord{144717226 u0 dev.ljos.scenarios/dev.ljos.LjosActivity t25}
    * Hist  #0: ActivityRecord{144717226 u0 dev.ljos.scenarios/dev.ljos.LjosActivity t25}
      packageName=dev.ljos.scenarios processName=dev.ljos.scenarios
      app=ProcessRecord{8d93077 7723:dev.ljos.scenarios/u0a216}
      state=STOPPED delayedResume=false finishing=false
  * Task{89217e2 #22 type=standard A=1000:com.android.settings U=0 visible=false sz=1}
    * Hist  #0: ActivityRecord{141659222 u0 com.android.settings/.Settings t22}
      app=ProcessRecord{b70751e 1319:com.android.settings/1000}
      state=STOPPED delayedResume=false finishing=false
      * Task{80cd59b #25 type=standard A=10216:dev.ljos.scenarios U=0 visible=false sz=1}
        * ActivityRecord{144717226 u0 dev.ljos.scenarios/dev.ljos.LjosActivity t25}
";

    #[test]
    fn a_screen_kept_behind_the_home_screen_is_counted() {
        assert_eq!(screens_kept(KEPT, "dev.ljos.scenarios"), 1);
        assert_eq!(screens_kept(KEPT, "com.android.settings"), 1);
        assert_eq!(screens_kept(KEPT, "dev.ljos.other"), 0);
    }

    #[test]
    fn a_destroyed_screen_still_listed_is_not_kept() {
        let destroyed = KEPT
            .replace(
                "app=ProcessRecord{8d93077 7723:dev.ljos.scenarios/u0a216}",
                "app=null",
            )
            .replacen("state=STOPPED", "state=DESTROYED", 1);
        assert_eq!(screens_kept(&destroyed, "dev.ljos.scenarios"), 0);
        assert_eq!(screens_kept(&destroyed, "com.android.settings"), 1);
    }

    #[test]
    fn a_trim_says_the_bytes_it_gave_back() {
        assert_eq!(
            trimmed_bytes("short of memory: trimmed at Critical, 232 bytes given back"),
            Some(232)
        );
        assert_eq!(
            trimmed_bytes("short of memory: trimmed at Moderate, 0 bytes given back"),
            Some(0)
        );
        assert_eq!(
            trimmed_bytes(
                "11-27 09:40:40.455  9684  9703 I ljos    : ljos_shell::android: \
                 short of memory: trimmed at Critical, 264432 bytes given back"
            ),
            Some(264_432)
        );
        assert_eq!(trimmed_bytes("touch slop 8 dp"), None);
        assert_eq!(trimmed_bytes("short of memory: trimmed at Critical"), None);
    }

    /// A UI thread at rest that runs one pass, which asks to be woken in
    /// 2 s, just after the first of the inspector's asks is answered.
    struct PassesAfterTheFirstAsk {
        asks: u32,
        rests: u64,
        rest: Value,
    }

    impl PassesAfterTheFirstAsk {
        fn ask(&mut self) {
            self.asks += 1;
            if self.asks == 2 {
                self.rests += 1;
                self.rest = json!({"wake_in_ms": 2000});
            }
        }
    }

    impl Watched for PassesAfterTheFirstAsk {
        fn turns(&mut self) -> super::Result<(u64, u64)> {
            self.ask();
            Ok((0, self.rests))
        }

        fn rest(&mut self) -> super::Result<(u64, Value)> {
            self.ask();
            Ok((self.rests, self.rest.clone()))
        }

        fn turned_after(&mut self, (_, rests): (u64, u64), _: Instant) -> super::Result<bool> {
            self.ask();
            Ok(self.rests > rests)
        }
    }

    #[test]
    fn a_pass_between_the_asks_is_not_taken_for_rest() {
        let mut thread = PassesAfterTheFirstAsk {
            asks: 0,
            rests: 5,
            rest: json!({}),
        };
        assert!(stays_idle(&mut thread).is_err());
    }

    fn setting(namespace: &'static str, key: &'static str, was: &str) -> Setting {
        Setting {
            namespace,
            key,
            was: was.to_owned(),
        }
    }

    #[test]
    fn a_role_is_found_by_the_class_it_is_read_from() {
        for (role, _) in ROLE_CLASSES {
            let class = class_of_role(role).unwrap();
            assert_eq!(role_of_class(&format!("android.widget.{class}")), *role);
        }
        assert!(class_of_role("generic").is_err());
    }

    #[test]
    fn what_came_of_a_request_is_read_from_the_broadcasts_result() {
        assert_eq!(
            asked("Broadcasting: Intent { … }\nBroadcast completed: result=1\n").unwrap(),
            Asked::Done
        );
        // A node may refuse.
        assert_eq!(asked("Broadcast completed: result=2").unwrap(), Asked::Done);
        assert_eq!(
            asked("Broadcast completed: result=0").unwrap(),
            Asked::NoService
        );
        // An answer it does not give says what `am` printed.
        let odd = asked("Broadcast completed: result=-1")
            .unwrap_err()
            .to_string();
        assert!(odd.contains("result=-1"), "{odd}");
        assert!(asked("Broadcast completed: ").is_err());
        assert_eq!(
            asked(r#"Broadcast completed: result=3, data="Button:Send, EditText:hello""#).unwrap(),
            Asked::NoNode("Button:Send, EditText:hello".into())
        );
        assert!(asked("Error: Bad component name").is_err());
    }

    #[test]
    fn a_node_is_looked_for_from_when_the_service_first_sees_the_application() {
        let began = Instant::now();
        let at = |s: u64| began + Duration::from_secs(s);
        let seen = || Asked::NoNode("Button:Send".into());
        let mut found = None;
        assert!(!asks_again(&Asked::Done, began, &mut found, at(0)));
        // Connecting, the service has the whole connect window.
        assert!(asks_again(&Asked::NoService, began, &mut found, at(14)));
        assert!(asks_again(
            &Asked::NoNode(String::new()),
            began,
            &mut found,
            at(14)
        ));
        assert!(!asks_again(&Asked::NoService, began, &mut found, at(15)));
        assert_eq!(found, None);
        // The first nodes it sees come late: the find window starts there,
        // not where the asking began.
        assert!(asks_again(&seen(), began, &mut found, at(5)));
        assert_eq!(found, Some(at(5)));
        assert!(asks_again(&seen(), began, &mut found, at(6)));
        assert!(!asks_again(&seen(), began, &mut found, at(7)));
        // Past the connect window, a tree still has its find window.
        let mut found = None;
        assert!(asks_again(&seen(), began, &mut found, at(16)));
        assert!(!asks_again(&seen(), began, &mut found, at(18)));
    }

    #[test]
    fn the_assistive_technology_is_on_only_as_the_settings_now_say() {
        let ours = "dev.ljos.scenarios/dev.ljos.scenarios.ScenarioAccess";
        assert!(access_is_on(&format!("{ours}\n"), "1\n", ours));
        assert!(access_is_on(&format!("other/.Talk:{ours}"), "1", ours));
        // A restart stops the package, and the system takes it out.
        assert!(!access_is_on("null", "1", ours));
        assert!(!access_is_on("", "1", ours));
        assert!(!access_is_on(ours, "0", ours));
        assert!(!access_is_on(&format!("{ours}x"), "1", ours));
    }

    #[test]
    fn a_request_is_handed_over_as_extras() {
        assert_eq!(
            ask_extras(
                "EditText",
                "Jo's note",
                ACTION_SET_SELECTION,
                &[
                    ("ACTION_ARGUMENT_SELECTION_START_INT", Argument::Int(1)),
                    ("ACTION_ARGUMENT_SELECTION_END_INT", Argument::Int(3)),
                ]
            ),
            "--es class 'EditText' --es name 'Jo'\\''s note' --ei action 131072 \
             --ei 'ACTION_ARGUMENT_SELECTION_START_INT' 1 --ei 'ACTION_ARGUMENT_SELECTION_END_INT' 3"
        );
    }

    #[test]
    fn a_scroll_by_a_page_goes_forward_down_or_right() {
        use super::super::A11yAction as A;
        let action = |a| platform_action(a).map(|(action, _)| action).ok();
        assert_eq!(action(A::Increase), Some(ACTION_SCROLL_FORWARD));
        assert_eq!(action(A::Decrease), Some(ACTION_SCROLL_BACKWARD));
        let page = |dx, dy| A::Scroll { dx, dy, page: true };
        assert_eq!(action(page(0, 1)), Some(ACTION_SCROLL_FORWARD));
        assert_eq!(action(page(1, 0)), Some(ACTION_SCROLL_FORWARD));
        assert_eq!(action(page(0, -1)), Some(ACTION_SCROLL_BACKWARD));
        assert_eq!(action(page(-1, 0)), Some(ACTION_SCROLL_BACKWARD));
        assert_eq!(
            action(A::Scroll {
                dx: 0,
                dy: 1,
                page: false
            }),
            None
        );
        assert_eq!(action(A::Expand), None);
    }

    #[test]
    fn a_setting_that_was_unset_is_deleted_again() {
        assert_eq!(
            restored(&[
                setting("system", "accelerometer_rotation", "null"),
                setting("system", "user_rotation", "1"),
            ]),
            [
                "cmd window user-rotation lock 1",
                "settings delete system accelerometer_rotation",
            ]
        );
    }

    #[test]
    fn the_rotation_is_put_back_by_the_window_manager() {
        // Put through `settings`, the window manager's own record of the
        // lock could write the old one back after the read.
        assert_eq!(
            restored(&[
                setting("system", "accelerometer_rotation", "1"),
                setting("system", "user_rotation", "0"),
            ]),
            [
                "cmd window user-rotation lock 0",
                "cmd window user-rotation free",
            ]
        );
        assert_eq!(
            restored(&[
                setting("system", "accelerometer_rotation", "0"),
                setting("system", "user_rotation", "3"),
            ]),
            [
                "cmd window user-rotation lock 3",
                "cmd window user-rotation lock",
            ]
        );
    }

    #[test]
    fn a_setting_read_back_otherwise_than_it_was_is_told() {
        let saved = [
            setting("system", "accelerometer_rotation", "null"),
            setting("system", "user_rotation", "0"),
            setting("global", "development_settings_enabled", "0"),
        ];
        let phone = |s: &Setting| {
            Ok(match s.key {
                "accelerometer_rotation" => "null\n",
                "user_rotation" => "1\n",
                _ => "0\n",
            }
            .to_owned())
        };
        assert_eq!(
            not_put_back(&saved, phone).unwrap(),
            Some("system user_rotation reads 1, was 0".to_owned())
        );
        assert_eq!(not_put_back(&saved, |s| Ok(s.was.clone())).unwrap(), None);
    }

    #[test]
    fn a_failed_step_of_the_tidying_leaves_the_others_done() {
        let saved = vec![
            setting("system", "accelerometer_rotation", "null"),
            setting("system", "user_rotation", "0"),
            setting("global", "development_settings_enabled", "0"),
        ];
        let mut ran = Vec::new();
        let mut shell = |command: &str| {
            ran.push(command.to_owned());
            match command {
                "cmd window user-rotation lock 0" => {
                    Err(BackendError::Failed("adb went away".into()))
                }
                "settings get system accelerometer_rotation" => Ok("null\n".to_owned()),
                _ => Ok("0\n".to_owned()),
            }
        };
        let mut finish_off = || Err(BackendError::Failed("no switch".into()));
        let left = tear_down(saved, true, &mut shell, &mut finish_off, &mut |_| false);
        assert!(left.finishing, "{left:?}");
        // Turning the switch off again turns the developer settings on:
        // the retry needs every value, put back already or not.
        assert_eq!(
            left.saved,
            [
                setting("system", "accelerometer_rotation", "null"),
                setting("system", "user_rotation", "0"),
                setting("global", "development_settings_enabled", "0"),
            ]
        );
        assert_eq!(left.failed.len(), 2, "{left:?}");
        assert!(
            ran.contains(&"settings put global development_settings_enabled '0'".to_owned()),
            "{ran:?}"
        );
        assert!(
            ran.contains(&"settings delete system accelerometer_rotation".to_owned()),
            "{ran:?}"
        );
    }

    #[test]
    fn what_the_tidying_left_undone_keeps_the_order_it_was_changed_in() {
        let saved = vec![
            setting("system", "accelerometer_rotation", "null"),
            setting("system", "user_rotation", "0"),
            setting("global", "development_settings_enabled", "0"),
        ];
        let mut shell = |command: &str| match command {
            "settings delete system accelerometer_rotation" => {
                Err(BackendError::Failed("adb went away".into()))
            }
            "settings get global development_settings_enabled" => Ok("1\n".to_owned()),
            _ => Ok("0\n".to_owned()),
        };
        let left = tear_down(saved, false, &mut shell, &mut || Ok(()), &mut |_| false);
        assert!(!left.finishing, "{left:?}");
        assert_eq!(
            left.saved,
            [
                setting("system", "accelerometer_rotation", "null"),
                setting("global", "development_settings_enabled", "0"),
            ]
        );
    }

    #[test]
    fn a_rotation_the_window_manager_locks_late_is_waited_for_before_it_is_freed() {
        // The phone as the landscape scenario leaves it. The window manager
        // turns its lock a moment after `cmd` returns while the display
        // still turns back, and its late write turned the `free` after it
        // back to locked (lifecycle.feature:65, reproduced on API 36).
        let saved = vec![
            setting("system", "accelerometer_rotation", "1"),
            setting("system", "user_rotation", "0"),
        ];
        let (mut user, mut accel) = ("1", "0");
        let mut late: Option<(u8, &str)> = None;
        let mut ran = Vec::new();
        let mut shell = |command: &str| {
            ran.push(command.to_owned());
            if let Some((calls, turn)) = late.as_mut() {
                *calls -= 1;
                if *calls == 0 {
                    (user, accel) = (turn, "0");
                    late = None;
                }
            }
            match command {
                "cmd window user-rotation lock 0" => late = Some((2, "0")),
                "cmd window user-rotation free" => accel = "1",
                "settings get system user_rotation" => return Ok(format!("{user}\n")),
                "settings get system accelerometer_rotation" => return Ok(format!("{accel}\n")),
                _ => {}
            }
            Ok(String::new())
        };
        let mut waited = 0;
        let mut pause = |_| {
            waited += 1;
            waited < 10
        };
        let left = tear_down(saved, false, &mut shell, &mut || Ok(()), &mut pause);
        assert!(left.failed.is_empty(), "{left:?} after {ran:?}");
        assert!(left.saved.is_empty(), "{left:?}");
        assert!(waited > 0, "the lock was not waited for: {ran:?}");
    }

    /// `dumpsys display`'s default display, turned to `turn`.
    fn display_dump(turn: &str) -> String {
        format!(
            "  mBaseDisplayInfo=DisplayInfo{{\"Built-in Screen\", displayId 0, real 1080 x 2400, rotation 0, state ON}}\n  mOverrideDisplayInfo=DisplayInfo{{\"Built-in Screen\", displayId 0, cutout DisplayCutout{{insets=Rect(0, 0 - 0, 0)}}, real 1080 x 2400, rotation {turn}, state ON}}\n"
        )
    }

    #[test]
    fn a_rotation_is_freed_only_once_the_display_has_turned_back() {
        // As the landscape outline leaves the phone: the settings read as
        // locked at once, the display turns back a moment later, and as it
        // does the window manager writes its lock again, over a `free` put
        // before then (lifecycle.feature:65, main run 46016933337).
        let saved = vec![
            setting("system", "accelerometer_rotation", "1"),
            setting("system", "user_rotation", "0"),
        ];
        let (mut user, mut accel, mut display) = ("1", "0", "1");
        let mut turning: Option<u8> = None;
        let mut dumped = false;
        let mut ran = Vec::new();
        let mut shell = |command: &str| {
            ran.push(command.to_owned());
            if let Some(left) = turning.as_mut() {
                *left -= 1;
                if *left == 0 {
                    (display, accel) = ("0", "0");
                    turning = None;
                }
            }
            match command {
                "cmd window user-rotation lock 0" => {
                    (user, accel) = ("0", "0");
                    turning = Some(3);
                }
                "cmd window user-rotation free" => accel = "1",
                "settings get system user_rotation" => return Ok(format!("{user}\n")),
                "settings get system accelerometer_rotation" => return Ok(format!("{accel}\n")),
                // adb drops the first dump: it is waited through.
                "dumpsys display" if !dumped => {
                    dumped = true;
                    return Err(BackendError::Failed("adb went away".into()));
                }
                "dumpsys display" => return Ok(display_dump(display)),
                _ => {}
            }
            Ok(String::new())
        };
        let left = tear_down(saved, false, &mut shell, &mut || Ok(()), &mut |tried| {
            tried < 10
        });
        assert!(left.failed.is_empty(), "{left:?} after {ran:?}");
        assert!(left.saved.is_empty(), "{left:?}");
        let free = ran
            .iter()
            .position(|c| c == "cmd window user-rotation free");
        let turned = ran.iter().rposition(|c| c == "dumpsys display");
        assert!(
            turned < free,
            "freed before the display turned back: {ran:?}"
        );
    }

    #[test]
    fn a_rotation_left_locked_says_what_the_window_manager_holds() {
        let saved = vec![setting("system", "accelerometer_rotation", "1")];
        let mut shell = |command: &str| {
            Ok(match command {
                "settings get system accelerometer_rotation" => "0\n".to_owned(),
                "cmd window user-rotation" => "lock 0\n".to_owned(),
                "dumpsys display" => display_dump("1"),
                _ => String::new(),
            })
        };
        let left = tear_down(saved, false, &mut shell, &mut || Ok(()), &mut |_| false);
        assert_eq!(
            left.failed,
            [
                "system accelerometer_rotation reads 0, was 1 (the window manager holds `lock 0`, the display is turned to 1)"
            ]
        );
    }

    #[test]
    fn the_display_s_turn_is_read_from_its_override() {
        assert_eq!(display_turn(&display_dump("3")), Some("3"));
        assert_eq!(display_turn("Display Devices: size=1"), None);
        assert_eq!(locked_to("cmd window user-rotation lock 2"), Some("2"));
        assert_eq!(locked_to("cmd window user-rotation lock"), None);
        assert_eq!(locked_to("cmd window user-rotation free"), None);
    }

    #[test]
    fn the_developer_settings_are_put_back_as_they_were() {
        assert_eq!(
            restored(&[setting("global", "development_settings_enabled", "0")]),
            ["settings put global development_settings_enabled '0'"]
        );
    }

    #[test]
    fn an_application_at_rest_has_nothing_left_to_do() {
        let rest = |wake: Value, owed: bool, animating: bool| json!({"wake_in_ms": wake, "frame_owed": owed, "animating": animating});
        assert_eq!(not_idle(&rest(Value::Null, false, false)), None);
        assert!(not_idle(&rest(json!(16), false, false)).is_some_and(|w| w.contains("16 ms")));
        assert!(not_idle(&rest(Value::Null, true, false)).is_some_and(|w| w.contains("frame")));
        assert!(not_idle(&rest(Value::Null, false, true)).is_some_and(|w| w.contains("animation")));
        let mut before = rest(Value::Null, false, false);
        before["stale"] = json!(true);
        assert!(not_idle(&before).is_some_and(|w| w.contains("pass")));
    }

    #[test]
    fn the_developer_option_is_found_by_its_words() {
        let shown = screen_nodes(
            r#"<node text="Don’t keep activities" resource-id="android:id/title" class="android.widget.TextView" content-desc="" enabled="true" bounds="[0,10][100,30]" /><node text="Keep activities" resource-id="" class="" content-desc="" enabled="true" bounds="[0,40][100,60]" />"#,
        );
        let found: Vec<_> = shown.iter().filter(|n| is_dont_keep(n)).collect();
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].at, (50, 20));
    }

    // Trimmed from Android 16's `dumpsys notification --noredact`.
    const NOTIFICATIONS: &str = "\
  Notification List:
    NotificationRecord(0x03c10bb5: pkg=dev.ljos.other user=UserHandle{0} id=1 tag=null importance=2 key=0|dev.ljos.other|1|null|10124: Notification(channel=ljos.badge shortcut=null flags=0 vis=PRIVATE))
      uid=10124 userId=0
      notification=
            number=9
      mShowBadge=true
    NotificationRecord(0x0656b7a8: pkg=dev.ljos.scenarios user=UserHandle{0} id=1818783603 tag=null importance=2 key=0|dev.ljos.scenarios|1818783603|null|10123: Notification(channel=ljos.badge shortcut=null flags=ONLY_ALERT_ONCE vis=PRIVATE))
      uid=10123 userId=0
      notification=
            fullscreenIntent=null
            number=3
            groupAlertBehavior=0
      mShowBadge=true
      effectiveNotificationChannel=NotificationChannel{mId='ljos.badge', mName=Badge, mShowBadge=true}
";

    #[test]
    fn the_badge_is_the_number_of_the_applications_badge_notification() {
        assert_eq!(badge_in(NOTIFICATIONS, "dev.ljos.scenarios"), 3);
        assert_eq!(badge_in(NOTIFICATIONS, "dev.ljos.other"), 9);
        assert_eq!(badge_in(NOTIFICATIONS, "dev.ljos.none"), 0);
        // A package whose name another's begins with is not that one.
        assert_eq!(badge_in(NOTIFICATIONS, "dev.ljos"), 0);
        assert_eq!(badge_in("", "dev.ljos.scenarios"), 0);
    }

    #[test]
    fn a_notification_that_may_show_no_badge_shows_none() {
        let hidden = NOTIFICATIONS.replace(
            "      mShowBadge=true\n    Notif",
            "      mShowBadge=false\n    Notif",
        );
        assert_eq!(badge_in(&hidden, "dev.ljos.other"), 0);
        let elsewhere = NOTIFICATIONS.replace(
            "channel=ljos.badge shortcut=null flags=ONLY",
            "channel=chat shortcut=null flags=ONLY",
        );
        assert_eq!(badge_in(&elsewhere, "dev.ljos.scenarios"), 0);
    }

    // The main and crash logs are the whole phone's: another application's
    // crash, or another run's scenario on the same phone, is not ours to
    // clear. The abort is read from the scenario's start instead.
    #[test]
    fn the_aborts_are_read_from_the_scenarios_start_not_cleared() {
        assert_eq!(FORGET_EVENTS, "logcat -b events -c");
        assert_eq!(
            abort_query("10123", "1795595685.807349043").as_deref(),
            Some("logcat -d -b main -b crash --uid=10123 -t 1795595685.807")
        );
        assert_eq!(
            abort_query("10123", "1795595685").as_deref(),
            Some("logcat -d -b main -b crash --uid=10123 -t 1795595685.000")
        );
        assert_eq!(abort_query("10123", "%s.%N"), None);
        assert_eq!(abort_query("10123", ""), None);
        assert_eq!(abort_query("10 23", "1795595685"), None);
    }

    #[test]
    fn a_screen_never_read_is_not_one_that_asks_nothing() {
        use std::time::{Duration, Instant};
        let none = Duration::ZERO;
        let asked = |nodes: &Vec<super::ScreenNode>| permission_asked(nodes);
        let unread = || -> super::Result<Vec<super::ScreenNode>> {
            Err(BackendError::Failed(
                "uiautomator: could not get idle state".into(),
            ))
        };
        assert!(
            seen_until(Instant::now(), none, unread, asked).is_err(),
            "an unread screen is an error"
        );
        let read = seen_until(Instant::now(), none, || Ok(screen_nodes("")), asked);
        assert!(matches!(read, Ok(None)), "a read screen with no question");
        let mut reads = 0;
        let late = seen_until(
            Instant::now() + Duration::from_secs(5),
            none,
            || {
                reads += 1;
                if reads < 3 {
                    Err(BackendError::Failed("not yet".into()))
                } else {
                    Ok(screen_nodes(""))
                }
            },
            |_| Some("camera"),
        );
        assert!(matches!(late, Ok(Some("camera"))), "read once it could be");
        assert_eq!(reads, 3);
        // An empty screen before the deadline says nothing of a question
        // that comes after it, when no screen could be read.
        let mut reads = 0;
        let early = seen_until(
            Instant::now() + Duration::from_millis(300),
            none,
            || {
                reads += 1;
                if reads == 1 {
                    Ok(screen_nodes(""))
                } else {
                    Err(BackendError::Failed("not now".into()))
                }
            },
            asked,
        );
        assert!(reads > 1);
        assert!(
            early.is_err(),
            "only a read before the deadline saw nothing"
        );
        // A read that fails at the deadline is tried again for the grace.
        let until = Instant::now() + Duration::from_millis(300);
        let mut failed = false;
        let again = seen_until(
            until,
            Duration::from_secs(5),
            || {
                if Instant::now() > until && !failed {
                    failed = true;
                    Err(BackendError::Failed("not now".into()))
                } else {
                    Ok(screen_nodes(""))
                }
            },
            asked,
        );
        assert!(failed);
        assert!(matches!(again, Ok(None)), "read again after the deadline");
        // A screen captured before the deadline, returned after it: read
        // once more, begun at the deadline or after it.
        let until = Instant::now() + Duration::from_millis(100);
        let mut reads = 0;
        let slow = seen_until(
            until,
            none,
            || {
                reads += 1;
                std::thread::sleep(Duration::from_millis(300));
                Ok(screen_nodes(""))
            },
            asked,
        );
        assert!(matches!(slow, Ok(None)));
        assert_eq!(reads, 2, "the first read began before the deadline");
    }

    #[test]
    fn a_question_asked_again_is_not_the_one_answered() {
        let shown = |message: Option<&str>, front: &str| Shown {
            message: message.map(str::to_owned),
            front: Some(front.to_owned()),
        };
        let camera = Some("Allow Ljós to take pictures and record video?");
        let asked = shown(camera, "1f2e");
        assert!(!shown(camera, "1f2e").answers(&asked), "still asked");
        assert!(shown(None, "9a0b").answers(&asked), "gone");
        assert!(
            shown(camera, "9a0b").answers(&asked),
            "asked again, for another"
        );
        let all_the_time = Some("Allow Ljós to access this device's location all the time?");
        assert!(
            shown(all_the_time, "1f2e").answers(&asked),
            "the next stage"
        );
        let activities = "  ResumedActivity: ActivityRecord{1f2e u0 \
             com.google.android.permissioncontroller/.GrantPermissionsActivity t12}\n";
        assert_eq!(front_record(activities), Some("1f2e"));
        assert_eq!(front_record("nothing resumed\n"), None);
    }

    // The shape of `dumpsys activity activities` with the launcher in
    // front and the application's record behind it, as a reopen that never
    // came to front would leave it (run 46894921593 said only the timeout).
    #[test]
    fn an_application_not_in_front_is_told_by_its_records() {
        let activities = "  ResumedActivity: ActivityRecord{77aa u0 \
             com.google.android.apps.nexuslauncher/.NexusLauncherActivity t2}\n\
             * Hist #1: ActivityRecord{1f2e u0 dev.ljos.app/dev.ljos.LjosActivity t31 f}\n\
             state=DESTROYING finishing=true\n\
             * Hist #0: ActivityRecord{9a0b u0 com.other/.Main t30}\n";
        assert_eq!(
            about_package(activities, "dev.ljos.app", 12),
            ["* Hist #1: ActivityRecord{1f2e u0 dev.ljos.app/dev.ljos.LjosActivity t31 f}"]
        );
        assert_eq!(
            about_package(activities, "dev.ljos.app", 0),
            Vec::<&str>::new()
        );
        assert!(about_package(activities, "dev.ljos", 12).is_empty());
    }

    // As run 49537254150's logcat told it: the application's thread
    // panicked making a surface, and its process died with it.
    #[test]
    fn an_application_that_went_is_told_by_its_errors_and_its_end() {
        let errors = "--------- beginning of main\n\
             12-15 12:31:40.157  8296  8314 E ljos    : ljos_shell::android: panicked at instance.rs:480:69:\n\
             12-15 12:31:40.157  8296  8314 E ljos    : AndroidSurface failed: ERROR_NATIVE_WINDOW_IN_USE_KHR\n";
        let deaths = "--------- beginning of system\n\
             12-15 12:31:38.753   663   696 I ActivityManager: Start proc 8296:dev.ljos.app/u0a216\n\
             12-15 12:31:40.300   663  1408 I ActivityManager: Process com.other (pid 77) has died: cch\n\
             12-15 12:31:40.327   663  1408 I ActivityManager: Process dev.ljos.app (pid 8296) has died: prcp CRE\n";
        assert_eq!(
            endings(errors, deaths, "dev.ljos.app", 20),
            [
                "12-15 12:31:40.157  8296  8314 E ljos    : ljos_shell::android: panicked at instance.rs:480:69:",
                "12-15 12:31:40.157  8296  8314 E ljos    : AndroidSurface failed: ERROR_NATIVE_WINDOW_IN_USE_KHR",
                "12-15 12:31:40.327   663  1408 I ActivityManager: Process dev.ljos.app (pid 8296) has died: prcp CRE",
            ]
        );
        // One the system was asked to stop, as #2315's runner asked.
        let killed = "01-02 10:57:24.728   658  1901 I ActivityManager: Killing 13839:dev.ljos.app/u0a216 (adj 0): stop dev.ljos.app due to from pid 13901";
        let other = "01-02 10:57:24.728   658  1901 I ActivityManager: Killing 77:dev.ljos.app.other/u0a217 (adj 900): empty";
        assert_eq!(
            endings("", &format!("{other}\n{killed}\n"), "dev.ljos.app", 20),
            [killed]
        );
        assert_eq!(endings(errors, deaths, "dev.ljos.app", 1).len(), 1);
        assert_eq!(endings(errors, deaths, "dev.ljos", 20).len(), 2);
        assert!(endings("", deaths, "dev.ljos.app", 20).len() == 1);
    }

    // An application the runtime ended on a Java exception, and one that
    // aborted in native code: neither says a word in Ljós's own tag.
    #[test]
    fn an_application_that_went_is_told_by_the_runtime_and_by_bionic() {
        let errors = "--------- beginning of crash\n\
             12-18 09:02:11.410  8296  8296 E AndroidRuntime: FATAL EXCEPTION: main\n\
             12-18 09:02:11.410  8296  8296 E AndroidRuntime: java.lang.IllegalStateException: no view\n\
             12-18 09:02:11.412  8296  8296 E Choreographer: skipped frames\n\
             12-18 09:02:12.001  8301  8320 F libc    : Fatal signal 6 (SIGABRT), code -1 (SI_QUEUE) in tid 8320 (ljos-ui)\n\
             12-18 09:02:12.090  8330  8330 F DEBUG   : Abort message: 'FORTIFY: pthread_mutex_lock called on a destroyed mutex'\n";
        let told = endings(errors, "", "dev.ljos.app", 20);
        assert_eq!(told.len(), 4, "{told:#?}");
        assert!(told[0].ends_with("FATAL EXCEPTION: main"), "{told:#?}");
        assert!(told[2].contains("Fatal signal 6"), "{told:#?}");
        assert!(told[3].contains("Abort message"), "{told:#?}");
    }

    /// A call that found the application gone says why it went, or that
    /// nothing said, or why that could not be read.
    #[test]
    fn a_call_to_an_application_that_went_says_why() {
        let e = BackendError::Failed("the application's inspector went away".into());
        let ended = told_endings(Ok(vec!["E ljos: panicked".into(), "has died".into()]));
        assert_eq!(
            gone_with(&e, &ended).to_string(),
            "the application's inspector went away\n\
             what the application said wrong and how its processes ended:\n\
             E ljos: panicked\nhas died"
        );
        assert_eq!(told_endings(Ok(Vec::new())), "nothing");
        assert_eq!(
            told_endings(Err(BackendError::Failed("no phone".into()))),
            "(not known: no phone)"
        );
    }

    #[test]
    fn the_picker_in_front_says_its_kind() {
        let picker = "com.google.android.documentsui/com.android.documentsui.picker.PickActivity";
        let app = "dev.ljos.app/dev.ljos.LjosActivity";
        let screen = |action: &str, front: &str| {
            format!(
                "  Intent {{ act=android.intent.action.{action} cmp={picker} (has extras) }}\n  \
                 topResumedActivity=ActivityRecord{{1f2e u0 {front} t12}}\n"
            )
        };
        for (action, kind) in [
            ("OPEN_DOCUMENT", "open file"),
            ("CREATE_DOCUMENT", "save file"),
            ("OPEN_DOCUMENT_TREE", "folder"),
        ] {
            assert_eq!(picker_shown(&screen(action, picker)), Some(kind));
            assert_eq!(
                picker_shown(&screen(action, app)),
                None,
                "the picker is behind"
            );
        }
        assert_eq!(
            picker_shown(&screen("MAIN", picker)),
            None,
            "the Files application"
        );
    }

    #[test]
    fn a_screen_s_nodes_are_found_by_what_they_show() {
        let nodes = screen_nodes(concat!(
            r#"<?xml version='1.0'?><hierarchy rotation="0">"#,
            r#"<node text="" resource-id="" class="android.widget.FrameLayout" "#,
            r#"content-desc="Show roots" enabled="true" bounds="[0,0][100,50]">"#,
            r#"<node text="Q&amp;A &lt;1&gt;.txt" resource-id="android:id/title" "#,
            r#"class="android.widget.TextView" content-desc="" enabled="false" "#,
            r#"bounds="[10,200][30,260]" /></node></hierarchy>"#,
        ));
        assert_eq!(nodes.len(), 2);
        assert_eq!(nodes[0].desc, "Show roots");
        assert!(nodes[0].enabled);
        assert_eq!(nodes[0].at, (50, 25));
        assert_eq!(nodes[1].text, "Q&A <1>.txt");
        assert_eq!(nodes[1].id, "android:id/title");
        assert_eq!(nodes[1].class, "android.widget.TextView");
        assert!(!nodes[1].enabled);
        assert_eq!(nodes[1].at, (20, 230));
    }

    #[test]
    fn the_systems_question_is_known_by_its_words_and_buttons() {
        let question = |message: &str, buttons: &[&str]| {
            let mut xml = format!(
                r#"<node text="{message}" resource-id="com.android.permissioncontroller:id/permission_message" class="android.widget.TextView" content-desc="" enabled="true" bounds="[0,0][10,10]" />"#
            );
            for (i, id) in buttons.iter().enumerate() {
                let top = 100 * (i + 1);
                xml.push_str(&format!(
                    r#"<node text="" resource-id="com.android.permissioncontroller:id/{id}" class="android.widget.Button" content-desc="" enabled="true" bounds="[0,{top}][100,{}]" />"#,
                    top + 50
                ));
            }
            screen_nodes(&xml)
        };
        let camera = question(
            "Allow ljos_example_android_scenarios to take pictures and record video?",
            &[
                "permission_allow_foreground_only_button",
                "permission_allow_one_time_button",
                "permission_deny_button",
            ],
        );
        assert_eq!(permission_asked(&camera), Some("camera"));
        assert_eq!(permission_button(&camera, true), Some((50, 125)));
        assert_eq!(permission_button(&camera, false), Some((50, 325)));
        let microphone = question(
            "Allow ljos_example_android_scenarios to record audio?",
            &[
                "permission_allow_button",
                "permission_deny_and_dont_ask_again_button",
            ],
        );
        assert_eq!(permission_asked(&microphone), Some("microphone"));
        assert_eq!(permission_button(&microphone, true), Some((50, 125)));
        assert_eq!(permission_button(&microphone, false), Some((50, 225)));
        let notifications = question(
            "Allow ljos_example_android_scenarios to send you notifications?",
            &["permission_allow_button", "permission_deny_button"],
        );
        assert_eq!(permission_asked(&notifications), Some("notifications"));
        assert_eq!(permission_asked(&screen_nodes("")), None);
    }

    #[test]
    fn a_download_is_named_below_the_downloads() {
        assert_eq!(
            download_path("letters/one.txt").expect("a file in a folder"),
            "/sdcard/Download/letters/one.txt"
        );
        for outside in [
            "",
            "/etc/hosts",
            "../DCIM",
            "a/../../b",
            "a//b",
            "a/",
            ".",
            "a\nb",
        ] {
            assert!(download_path(outside).is_err(), "{outside:?}");
        }
    }

    #[cfg(unix)]
    #[test]
    fn a_scenario_s_directory_is_the_user_s_alone() {
        use std::os::unix::fs::PermissionsExt as _;
        let parent = tempfile::tempdir().unwrap();
        let dir = scenario_dir(parent.path()).unwrap();
        let mode = std::fs::metadata(dir.path()).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o700, "mode {mode:o}");
    }

    #[test]
    fn a_quoted_word_keeps_its_quotes() {
        assert_eq!(quoted("plain"), "'plain'");
        assert_eq!(quoted("it's"), r"'it'\''s'");
    }

    #[test]
    fn a_secret_goes_through_the_scenario_applications_store() {
        assert_eq!(
            secrets_call("keep", &["accounts", "token", "it's \"s3cret\""]),
            "scenarioSecrets.keep(\"accounts\", \"token\", \"it's \\\"s3cret\\\"\")"
        );
    }

    #[test]
    fn the_stores_answer_is_read_once_it_is_not_busy() {
        use serde_json::json;
        let said = |value| json!({"value": value, "truncated": false});
        assert!(secrets_answer(&said(json!({"busy": true}))).is_none());
        let read = said(json!({"busy": false, "found": true, "secret": "s3cret", "error": ""}));
        assert_eq!(
            secrets_answer(&read).map(|a| a.ok()),
            Some(Some((true, "s3cret".to_owned())))
        );
        let failed = said(json!({"busy": false, "found": false, "secret": "", "error": "locked"}));
        assert!(matches!(
            secrets_answer(&failed),
            Some(Err(BackendError::Failed(why))) if why.contains("locked")
        ));
    }

    #[test]
    fn a_secret_too_long_to_come_back_whole_is_a_failure() {
        use serde_json::json;
        let cut = json!({
            "value": {"busy": false, "found": true, "secret": "s3c", "error": ""},
            "truncated": true,
        });
        assert!(matches!(
            secrets_answer(&cut),
            Some(Err(BackendError::Failed(why))) if why.contains("whole")
        ));
        let replaced = json!({"value": "<an object too large to show>", "truncated": true});
        assert!(matches!(secrets_answer(&replaced), Some(Err(_))));
    }

    #[test]
    fn a_clipboard_call_quotes_its_text() {
        assert_eq!(
            clipboard_call("copyElsewhere", &[Value::from("it's \"so\"")]),
            r#"scenarioClipboard.copyElsewhere("it's \"so\"")"#
        );
        assert_eq!(
            clipboard_call("copyPicture", &[Value::from(3), Value::from(2)]),
            "scenarioClipboard.copyPicture(3, 2)"
        );
    }

    #[test]
    fn a_picture_is_its_width_and_height_or_none() {
        assert_eq!(picture_size("3 2").ok(), Some(Some((3, 2))));
        assert_eq!(picture_size("").ok(), Some(None));
        assert!(picture_size("3").is_err());
        assert!(picture_size("wide 2").is_err());
    }

    // Trimmed from Android 16's `dumpsys activity permissions`.
    const PERMISSIONS: &str = "\
ACTIVITY MANAGER URI PERMISSIONS (dumpsys activity permissions)
  Granted Uri Permissions:
  * UID 1000 holds:
    UriPermission{9577ec8 content://downloads/all_downloads/1 [user 0]}
      targetUserId=0 sourcePkg=com.android.providers.downloads targetPkg=com.android.keychain
      mode=0x3 owned=0x0 global=0x3 persistable=0x0 persisted=0x0
  * UID 10217 holds:
    UriPermission{6712f86 content://com.android.externalstorage.documents/tree/primary%3ADownload%2Fletters [user 0]}
      targetUserId=0 sourcePkg=com.android.externalstorage targetPkg=dev.ljos.app
      mode=0x3 owned=0x0 global=0x0 persistable=0x3 persisted=0x3 persistedCreate=1795712187756
    UriPermission{10577a0 content://com.android.providers.downloads.documents/document/16 [user 0]}
      targetUserId=0 sourcePkg=com.android.providers.downloads targetPkg=dev.ljos.app
      mode=0x1 owned=0x0 global=0x0 persistable=0x3 persisted=0x0
";

    #[test]
    fn only_a_permission_the_system_keeps_for_the_application_is_kept() {
        assert_eq!(
            kept_permissions(PERMISSIONS, "dev.ljos.app"),
            ["content://com.android.externalstorage.documents/tree/primary%3ADownload%2Fletters"]
        );
        assert!(kept_permissions(PERMISSIONS, "com.android.keychain").is_empty());
    }

    #[test]
    fn a_url_escaped_or_not_names_the_same_document() {
        assert_eq!(
            percent_decoded("tree/primary%3ADownload%2Fletters"),
            "tree/primary:Download/letters"
        );
        assert_eq!(percent_decoded("100%"), "100%");
        assert_eq!(percent_decoded("%zz"), "%zz");
    }

    #[test]
    fn a_late_drop_leaves_the_next_scenarios_application_running() {
        // Cucumber keeps a finished world until the writer lets go of it,
        // which can be while the next scenario runs the same application:
        // a forward left to Drop must not take that application down.
        let mut backend = AndroidBackend::default();
        assert!(backend.stops_on_drop(), "no `put_back` stopped it");
        backend.stopped = true;
        assert!(!backend.stops_on_drop());
    }

    #[test]
    fn a_forward_the_tidying_could_not_remove_is_left_to_drop() {
        let backend = AndroidBackend::default();
        assert!(backend.nothing_left(&Ok(())));
        assert!(!backend.nothing_left(&Err(BackendError::Failed("adb went away".into()))));
    }

    /// #1898: a port that was free on the computer was taken on the
    /// phone, by a connection adb had made there a moment before.
    #[cfg(unix)]
    #[test]
    fn the_saves_come_through_a_port_the_phone_chose_and_it_is_given_back() {
        let dir = tempfile::tempdir().unwrap();
        let log = dir.path().join("log");
        let script = format!(
            r#"echo "$*" >> '{}'
case "$*" in
  "-s emulator-5554 reverse tcp:0 tcp:"*) echo 43011 ;;
  "-s emulator-5554 reverse --remove tcp:43011") ;;
  *) echo "adb: error: cannot bind listener: Address already in use" >&2; exit 1 ;;
esac"#,
            log.display()
        );
        let mut phone = stand_in(&script, ANSWERS_IN);
        let mut backend = AndroidBackend::default();
        backend.open_saves(&mut phone).unwrap();
        // The application started anew in the scenario connects there too.
        backend.open_saves(&mut phone).unwrap();
        let saves = backend.saves.as_ref().unwrap();
        let here = saves.listener.local_addr().unwrap().port();
        assert_eq!(
            phone.sources,
            Some(format!("43011 {}", saves.token.as_str()))
        );
        backend.close_saves(&phone);
        let asked = std::fs::read_to_string(&log).unwrap();
        assert_eq!(
            asked.lines().collect::<Vec<_>>(),
            [
                format!("-s emulator-5554 reverse tcp:0 tcp:{here}"),
                "-s emulator-5554 reverse --remove tcp:43011".to_owned(),
            ]
        );
    }

    /// A phone that takes the reverse and starts the application, and
    /// writes what it was asked to `log`.
    #[cfg(unix)]
    fn starting(log: &std::path::Path) -> AndroidBackend {
        let script = format!(
            r#"echo "$*" >> '{}'
case "$*" in *" reverse tcp:0 "*) echo 43011 ;; esac"#,
            log.display()
        );
        let mut backend = AndroidBackend::default();
        backend.phone = Some(stand_in(&script, ANSWERS_IN));
        backend.follows_saves = true;
        backend
    }

    /// An application's connection for the saves, which showed the token
    /// `backend`'s phone last started it with.
    #[cfg(unix)]
    fn connected(backend: &AndroidBackend) -> std::net::TcpStream {
        use std::io::Write as _;
        let started = backend.phone.as_ref().unwrap().sources.clone().unwrap();
        let (_, token) = ljos_dev::sources::parse_env(&started).unwrap();
        let here = backend.saves.as_ref().unwrap().listener.local_addr();
        let mut connection = std::net::TcpStream::connect(here.unwrap()).unwrap();
        writeln!(connection, "{token}").unwrap();
        connection
    }

    /// #2315: the inspector's port was taken here, so the application was
    /// started once more; the process before had connected already, and
    /// the saves went to its connection.
    #[cfg(unix)]
    #[test]
    fn the_saves_go_to_the_process_started_last_not_to_the_one_before() {
        let dir = tempfile::tempdir().unwrap();
        let log = dir.path().join("log");
        let mut backend = starting(&log);
        backend.start_anew().unwrap();
        drop(connected(&backend));
        backend.start_anew().unwrap();
        let running = connected(&backend);
        let frame = ljos_dev::sources::Frame::Put {
            path: "Badge.qml".into(),
            bytes: b"Item {}".to_vec(),
        };
        backend.send_saves(std::slice::from_ref(&frame)).unwrap();
        running
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        let sent = ljos_dev::sources::read(&mut std::io::BufReader::new(running)).unwrap();
        assert_eq!(sent, Some(frame));
        // Each process was told its own token, over the one reverse.
        let asked = std::fs::read_to_string(&log).unwrap();
        let started: Vec<_> = asked.lines().filter(|l| l.contains("am start")).collect();
        assert_eq!(started.len(), 2, "{asked}");
        assert_ne!(started[0], started[1]);
        assert_eq!(asked.matches(" reverse ").count(), 1, "{asked}");
    }

    /// The step said only `io: Broken pipe` (#2315).
    #[cfg(unix)]
    #[test]
    fn saves_that_were_not_sent_say_how_the_application_ended() {
        let killed = "I ActivityManager: Killing 13839:dev.ljos.scenarios/u0a216 (adj 0): stop";
        let script = format!(
            r#"case "$*" in
  *"id -u"*) echo 10216 ;;
  *ActivityManager:I*) echo '{killed}' ;;
esac"#
        );
        let mut backend = AndroidBackend::default();
        backend.phone = Some(stand_in(&script, ANSWERS_IN));
        backend.started_at = Some("1798887443.313".into());
        let pipe = BackendError::from(std::io::Error::from(std::io::ErrorKind::BrokenPipe));
        let said = backend.saves_failed(&pipe).to_string();
        assert!(said.contains("not sent to the application: "), "{said}");
        assert!(said.contains(&pipe.to_string()), "{said}");
        assert!(said.ends_with(killed), "{said}");
    }

    #[test]
    fn a_port_another_phone_holds_here_asks_for_a_new_process() {
        // What `ljos android connect` said in #822's run.
        let said = "ljos: port 34041 of this computer is emulator-5554's forward to its \
                    tcp:34041, so it could not be forwarded to the inspector: the inspector \
                    answers only at its own port, so that port must be free here: adb forward \
                    --no-rebind tcp:34041 tcp:34041: adb: error: cannot rebind existing socket";
        assert!(port_taken_here(said));
        // Not yet serving: the same process serves it a moment later.
        assert!(!port_taken_here(
            "ljos: dev.ljos.hello serves no inspector: start it with `ljos android run --mcp=inspect`"
        ));
    }

    #[test]
    fn a_forward_is_told_by_its_phone_and_its_port_here() {
        let listed = "emulator-5554 tcp:4410 tcp:4410\nemulator-5580 tcp:39001 tcp:39001\n";
        assert!(forwards_port(listed, "emulator-5580", 39001));
        assert!(!forwards_port(listed, "emulator-5580", 4410));
        assert!(!forwards_port(listed, "emulator-558", 39001));
        assert_eq!(url_port("http://127.0.0.1:39001/mcp"), Some(39001));
        assert_eq!(url_port("http://127.0.0.1/mcp"), None);
    }

    // As Android 16's `dumpsys window | grep mCurrentFocus` and logcat tell
    // them on the CI emulator, where a deny tap was swallowed (run
    // 46187660576).
    #[test]
    fn a_tap_waits_for_the_question_to_have_the_focus() {
        let question = "  mCurrentFocus=Window{40c654 u0 com.google.android.permissioncontroller/\
                        com.android.permissioncontroller.permission.ui.GrantPermissionsActivity}";
        assert!(focused_window(question).is_some_and(is_question));
        let app = "  mCurrentFocus=Window{4de71ef u0 dev.ljos.app/dev.ljos.LjosActivity}";
        assert!(!focused_window(app).is_some_and(is_question));
        assert_eq!(focused_window("  mCurrentFocus=null"), None);
        assert_eq!(focused_window(""), None);
    }

    #[test]
    fn a_swallowed_tap_is_told_by_the_window_that_took_it() {
        let log = "11-28 21:08:51.445   654   782 W InputDispatcher: Not sending touch gesture \
                   to 1fe6306 ActivityRecordInputSink com.google.android.permissioncontroller/\
                   com.android.permissioncontroller.permission.ui.GrantPermissionsActivity because \
                   it has config NO_INPUT_CHANNEL\n\
                   11-28 21:08:51.446   654   782 I InputDispatcher: something else";
        let dropped = dropped_touches(log);
        assert_eq!(dropped.len(), 1);
        assert!(dropped[0].contains("ActivityRecordInputSink"));
        assert!(dropped[0].contains("NO_INPUT_CHANNEL"));
        assert!(dropped_touches("").is_empty());
        assert_eq!(
            since_query("1764364131.445123456").as_deref(),
            Some("logcat -d -t 1764364131.445")
        );
        assert_eq!(since_query("now; reboot"), None);
    }

    #[test]
    fn the_answer_is_the_application_s_once_it_is_in_front() {
        let back = "  topResumedActivity=ActivityRecord{98820531 u0 dev.ljos.app/dev.ljos.LjosActivity t33}";
        assert!(package_in_front(back, "dev.ljos.app"));
        assert!(!package_in_front(back, "dev.ljos"));
        let asking = "  topResumedActivity=ActivityRecord{25250735 u0 com.google.android.permissioncontroller/\
                      com.android.permissioncontroller.permission.ui.GrantPermissionsActivity t33}";
        assert!(!package_in_front(asking, "dev.ljos.app"));
    }

    #[test]
    fn a_screen_reader_reads_the_application_nodes_by_class_and_description() {
        // As UI Automator dumps an application whose view AccessKit's
        // delegate answers for: the system's own nodes around it.
        let xml = concat!(
            r#"<hierarchy rotation="0">"#,
            r#"<node class="android.widget.FrameLayout" package="com.android.systemui" text="" content-desc="">"#,
            r#"<node class="android.widget.FrameLayout" package="dev.ljos.app" text="" content-desc="" enabled="true">"#,
            r#"<node class="android.view.View" package="dev.ljos.app" text="" content-desc="" enabled="true">"#,
            r#"<node class="android.widget.Button" package="dev.ljos.app" text="" content-desc="Send" checkable="false" checked="false" enabled="true" focused="true" />"#,
            r#"<node class="android.widget.CheckBox" package="dev.ljos.app" text="" content-desc="Subscribe" checkable="true" checked="true" enabled="true" />"#,
            r#"<node class="android.widget.EditText" package="dev.ljos.app" text="a &amp; b" content-desc="Message" enabled="true" />"#,
            r#"<node class="android.widget.TextView" package="dev.ljos.app" text="" content-desc="Hello" enabled="false" />"#,
            "</node></node></node></hierarchy>",
        );
        let window = screen_tree(xml, "dev.ljos.app");
        assert_eq!(window.role, "window");
        let send = window.find("button", "Send").unwrap();
        assert!(send.focused);
        assert!(send.states.is_empty(), "{:?}", send.states);
        let boxed = window.find("checkbox", "Subscribe").unwrap();
        assert_eq!(boxed.states, ["checkable", "checked"]);
        assert_eq!(window.find("textinput", "Message").unwrap().value, "a & b");
        assert_eq!(window.find("label", "Hello").unwrap().states, ["disabled"]);
        // The system's frame is left out; what it held is the window's.
        assert_eq!(window.children.len(), 1);
        assert_eq!(window.children[0].role, "generic");
        assert!(screen_tree(xml, "dev.ljos.other").children.is_empty());
    }
}
