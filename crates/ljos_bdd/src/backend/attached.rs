//! The inspector of a running application, reached through `ljos attach`
//! (ARCHITECTURE.md §19.4): what the `@desktop` and `@android` backends ask
//! the application, and how they wait for it to rest. The application is a
//! process of this computer or of a phone; either says how it is when the
//! way in to it ends.

use std::collections::{BTreeMap, VecDeque};
use std::io::{BufRead as _, BufReader, Write as _};
use std::path::Path;
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use ljos_child::Reaped;
use serde_json::{Value, json};

use super::inspector::{Answer, Refusal};
use super::{BackendError, Result};

/// The longest the application may take to see input, or to come to rest
/// before what one reading of it costs is measured.
pub(super) const SEEN: Duration = Duration::from_secs(10);
/// How long a watch gathers the rests of a busy application: at most ten
/// watches a second, half of what the inspector answers.
const BURST_MS: u64 = 100;
/// The most calls sent in any second: the inspector answers twenty and
/// refuses the rest for a second; two spare cover the time to deliver one.
const CALLS_PER_SECOND: usize = 18;
/// How much of a child's stderr is kept to say why it ended.
const STDERR_TAIL: usize = 8 * 1024;

/// The process an inspector is served from, as far as the way in to it
/// can tell.
pub(crate) trait Reached: std::fmt::Debug {
    /// How it is: running, or how it ended.
    fn state(&mut self) -> String;
    /// Ends it, when it is the backend's to end.
    fn end(&mut self);
}

impl Reached for Reaped {
    fn state(&mut self) -> String {
        match self.try_wait() {
            Ok(Some(status)) => format!("ended ({status})"),
            Ok(None) => "still running".to_owned(),
            Err(e) => format!("not known ({e})"),
        }
    }

    fn end(&mut self) {
        let _ = self.stop();
    }
}

/// Who answers `app_watch`: the inspector, apart so a test can answer in
/// the order it wants.
trait Watches {
    fn watch(&mut self, arguments: Value) -> Result<Value>;
}

impl<P: Reached> Watches for Running<P> {
    fn watch(&mut self, arguments: Value) -> Result<Value> {
        self.ask("app_watch", arguments)
    }
}

/// Watches until the UI thread rests as `done` wants, or until
/// `deadline`: whether it did, and the last answer. A rest from before a
/// reload or input a tool sent (`stale`) is never the one wanted: both
/// are told while their pass still runs, and the window shows the picture
/// from before it until that pass ends.
fn rest_until(
    app: &mut impl Watches,
    deadline: Instant,
    done: impl Fn(&Value) -> bool,
) -> Result<(bool, Value)> {
    let mut told = app.watch(json!({"topics": ["rests"]}))?;
    let mut settle_ms = 0;
    loop {
        if !is_stale(&told["rest"]) && done(&told["rest"]) {
            return Ok((true, told));
        }
        let left = deadline.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Ok((false, told));
        }
        let count = told["counts"]["rests"].as_u64().unwrap_or(0);
        let wait_ms = u64::try_from(left.as_millis()).unwrap_or(u64::MAX).max(1);
        told = app.watch(json!({
            "since": {"rests": count}, "topics": ["rests"],
            "wait_ms": wait_ms, "settle_ms": settle_ms,
        }))?;
        // An animating application rests every frame. Once a rest has
        // not been the one wanted, the rests of a burst are gathered so
        // the watches stay under the inspector's calls per second.
        settle_ms = BURST_MS;
    }
}

/// Waits until the application rests with its window's last frame
/// presented, and gives the counts it was told with. One that keeps
/// drawing is taken as it goes; one whose pass has not ended by `deadline`
/// still shows the picture from before it, which is nobody's to read.
fn presented(app: &mut impl Watches, deadline: Instant) -> Result<Value> {
    let (_, told) = rest_until(app, deadline, |rest| {
        rest["wake_in_ms"].as_u64() != Some(0) && rest["frame_owed"] == Value::Bool(false)
    })?;
    if is_stale(&told["rest"]) {
        return Err(BackendError::Failed(format!(
            "the application has not ended the pass of its last reload or input: its window \
             still shows the frame from before it ({})",
            counted(&told["counts"])
        )));
    }
    Ok(told["counts"].clone())
}

/// Whether a rest is from before a reload or input a tool sent, whose
/// pass has not ended.
pub(super) fn is_stale(rest: &Value) -> bool {
    rest["stale"] == Value::Bool(true)
}

/// Which frame `counts` (`app_watch`'s) were told at.
pub(super) fn counted(counts: &Value) -> String {
    let n = |k: &str| counts[k].as_u64().unwrap_or(0);
    format!(
        "frame {}, paint {}, reload {}",
        n("frames"),
        n("paints"),
        n("reloads")
    )
}

/// The running application and the ways in to it.
#[derive(Debug)]
pub(crate) struct Running<P: Reached = Reaped> {
    pub(super) app: P,
    attach: Reaped,
    /// The last of what `ljos attach` wrote to its stderr, kept so that
    /// its end can say why.
    attach_stderr: Arc<Mutex<Vec<u8>>>,
    to_app: ChildStdin,
    from_app: BufReader<ChildStdout>,
    next_id: u64,
    /// When the calls of the last second were sent.
    sent: VecDeque<Instant>,
    /// Where its window's content is, in the layout's pixels.
    pub(super) rect: (i32, i32, i32, i32),
    /// Whether the way in has closed: a call's error is then the
    /// application gone, not a tool's answer.
    went: bool,
}

impl<P: Reached> Running<P> {
    /// Talks to the inspector of `app` through `ljos attach`.
    pub(crate) fn attach(
        ljos: &Path,
        token: &Path,
        app: P,
        rect: (i32, i32, i32, i32),
    ) -> Result<Self> {
        let mut attach = Reaped::spawn(
            Command::new(ljos)
                .args(["attach".as_ref(), token.as_os_str()])
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped()),
        )?;
        let attach_stderr = Arc::new(Mutex::new(Vec::new()));
        // Drained as it comes, so the pipe never fills, and bounded.
        if let Some(mut stderr) = attach.stderr.take() {
            let tail = Arc::clone(&attach_stderr);
            std::thread::spawn(move || {
                let mut chunk = [0u8; 1024];
                while let Ok(n) = std::io::Read::read(&mut stderr, &mut chunk) {
                    if n == 0 {
                        break;
                    }
                    let mut tail = tail.lock().unwrap_or_else(|e| e.into_inner());
                    tail.extend_from_slice(&chunk[..n]);
                    let over = tail.len().saturating_sub(STDERR_TAIL);
                    tail.drain(..over);
                }
            });
        }
        let to_app = attach.stdin.take().expect("piped");
        let from_app = BufReader::new(attach.stdout.take().expect("piped"));
        Ok(Running {
            app,
            attach,
            attach_stderr,
            to_app,
            from_app,
            next_id: 0,
            sent: VecDeque::new(),
            rect,
            went: false,
        })
    }

    /// What the process has done so far, by kind: its window's passes and
    /// frames, its jobs and messages (`app_metrics`), and what was sent to
    /// each of its mailboxes (`app_processes`).
    pub(super) fn work(&mut self) -> Result<BTreeMap<String, u64>> {
        let metrics = self.ask("app_metrics", json!({}))?;
        let n = |v: &Value| v.as_u64().unwrap_or(0);
        let paint = &metrics["paint"];
        let mut work = BTreeMap::from([
            ("frames".to_owned(), n(&metrics["frames"]["count"])),
            (
                "passes".to_owned(),
                n(&paint["presented"]) + n(&paint["unchanged"]) + n(&paint["lost"]),
            ),
            ("jobs".to_owned(), n(&metrics["jobs"]["polled"])),
            ("messages".to_owned(), n(&metrics["messages"]["drained"])),
        ]);
        let processes = self.ask("app_processes", json!({"kind": "mailbox"}))?;
        for mailbox in processes["mailboxes"].as_array().into_iter().flatten() {
            let name = mailbox["name"].as_str().unwrap_or("?");
            work.insert(format!("sent to {name}"), n(&mailbox["sent"]));
        }
        Ok(work)
    }

    pub(crate) fn ask(&mut self, tool: &str, arguments: Value) -> Result<Value> {
        let answer = self.call(tool, arguments)?;
        match answer.refusal {
            Some(r) => Err(BackendError::Failed(format!("{tool}: {}", r.message))),
            None => Ok(answer.structured),
        }
    }

    /// Waits until a call more keeps to the inspector's calls per second.
    /// Steps that no longer wait for a while send them faster than that.
    pub(super) fn pace(&mut self) {
        let second = Duration::from_secs(1);
        if self.sent.len() >= CALLS_PER_SECOND
            && let Some(first) = self.sent.pop_front()
        {
            std::thread::sleep((first + second).saturating_duration_since(Instant::now()));
        }
        let now = Instant::now();
        while self
            .sent
            .front()
            .is_some_and(|t| now.duration_since(*t) >= second)
        {
            self.sent.pop_front();
        }
        self.sent.push_back(now);
    }

    /// A tool's answer as an agent sees it, a refusal among them.
    pub(super) fn call(&mut self, tool: &str, arguments: Value) -> Result<Answer> {
        self.pace();
        self.next_id += 1;
        let id = self.next_id;
        let message = json!({
            "jsonrpc": "2.0", "id": id, "method": "tools/call",
            "params": {"name": tool, "arguments": arguments},
        });
        let sent = writeln!(self.to_app, "{message}").and_then(|()| self.to_app.flush());
        if let Err(e) = sent {
            return Err(self.cut_off(&e));
        }
        let mut line = String::new();
        loop {
            line.clear();
            match self.from_app.read_line(&mut line) {
                Ok(0) => {
                    self.went = true;
                    return Err(BackendError::Failed(self.went_away()));
                }
                Ok(_) => {}
                Err(e) => return Err(self.cut_off(&e)),
            }
            let answer: Value = serde_json::from_str(&line)
                .map_err(|e| BackendError::Failed(format!("the inspector said {line:?}: {e}")))?;
            if answer["id"] != id {
                continue;
            }
            if let Some(error) = answer.get("error") {
                return Err(BackendError::Failed(format!(
                    "{tool}: {}",
                    error["message"]
                )));
            }
            let result = &answer["result"];
            let text = result["content"][0]["text"]
                .as_str()
                .unwrap_or_default()
                .to_owned();
            if result["isError"] == true {
                let error = &result["structuredContent"]["error"];
                return Ok(Answer {
                    refusal: Some(Refusal {
                        code: error["code"].as_str().unwrap_or_default().to_owned(),
                        message: error["message"].as_str().unwrap_or(&text).to_owned(),
                        details: error["details"].clone(),
                    }),
                    text,
                    ..Answer::default()
                });
            }
            let picture = result["content"].as_array().and_then(|content| {
                content
                    .iter()
                    .find(|c| c["type"] == "image")
                    .and_then(|c| ljos_mcp_core::base64_decode(c["data"].as_str()?))
            });
            return Ok(Answer {
                structured: result["structuredContent"].clone(),
                text,
                picture,
                ..Answer::default()
            });
        }
    }

    /// The way in closed with `e` in the middle of a call: the pipe's
    /// error alone names neither attach nor the process behind it.
    fn cut_off(&mut self, e: &std::io::Error) -> BackendError {
        self.went = true;
        BackendError::Failed(format!("{e}: {}", self.went_away()))
    }

    /// Whether the way in has closed, the application with it, as far as
    /// a call has found.
    pub(super) fn went(&self) -> bool {
        self.went
    }

    /// Why the way in ended: how `ljos attach` and the process behind it
    /// ended, and what attach said last.
    pub(super) fn went_away(&mut self) -> String {
        let mut said = String::from("the application's inspector went away");
        let ended = |child: &mut Child| match child.try_wait() {
            Ok(Some(status)) => format!("ended ({status})"),
            Ok(None) => "still running".to_owned(),
            Err(e) => format!("not known ({e})"),
        };
        // Attach is given a moment to be reaped: its pipe closed first.
        let until = Instant::now() + Duration::from_secs(1);
        while matches!(self.attach.try_wait(), Ok(None)) && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(10));
        }
        let attach = ended(&mut self.attach);
        said.push_str(&format!(
            ": `ljos attach` {attach}; the process it reaches {}",
            self.app.state()
        ));
        let tail = self.attach_stderr.lock().unwrap_or_else(|e| e.into_inner());
        let tail = String::from_utf8_lossy(&tail);
        if tail.trim().is_empty() {
            said.push_str("; attach said nothing");
        } else {
            said.push_str(&format!("; attach said:\n{}", tail.trim_end()));
        }
        said
    }

    /// How many frames the UI thread has run and how many times it has
    /// rested, to wait from with [`Running::turned_after`].
    pub(super) fn turns(&mut self) -> Result<(u64, u64)> {
        let told = self.ask("app_watch", json!({"topics": ["frames", "rests"]}))?;
        let count = |k: &str| told["counts"][k].as_u64().unwrap_or(0);
        Ok((count("frames"), count("rests")))
    }

    /// Waits until the UI thread has run a frame or rested anew since
    /// `turns`, or until `deadline`: whether it did. A rest is counted
    /// only when it says something new, and a window told of the focus
    /// can go back to the same rest it had, so the frame it ran for it
    /// counts too.
    pub(super) fn turned_after(
        &mut self,
        (frames, rests): (u64, u64),
        deadline: Instant,
    ) -> Result<bool> {
        let left = deadline.saturating_duration_since(Instant::now());
        let wait_ms = u64::try_from(left.as_millis()).unwrap_or(u64::MAX).max(1);
        let told = self.ask(
            "app_watch",
            json!({
                "since": {"frames": frames, "rests": rests},
                "topics": ["frames", "rests"], "wait_ms": wait_ms,
            }),
        )?;
        let past = |k: &str, was: u64| told["counts"][k].as_u64().is_some_and(|n| n > was);
        Ok(past("frames", frames) || past("rests", rests))
    }

    /// The UI thread's last rest (`app_watch`'s `rest`), and the count of
    /// rests to wait from.
    pub(super) fn rest(&mut self) -> Result<(u64, Value)> {
        let told = self.ask("app_watch", json!({"topics": ["rests"]}))?;
        Ok((
            told["counts"]["rests"].as_u64().unwrap_or(0),
            told["rest"].clone(),
        ))
    }

    /// Waits until the UI thread rests as `done` wants, or until
    /// `deadline`: whether it did ([`rest_until`]). The watch waits on the
    /// inspector's thread, so the application runs no pass for it.
    pub(super) fn rest_until(
        &mut self,
        deadline: Instant,
        done: impl Fn(&Value) -> bool,
    ) -> Result<bool> {
        Ok(rest_until(self, deadline, done)?.0)
    }

    /// Waits until no pass of the UI thread is due: what was asked of it
    /// has run, and what that asked for after.
    pub(super) fn settle(&mut self) -> Result<()> {
        self.rest_until(Instant::now() + SEEN, |rest| {
            rest["wake_in_ms"].as_u64() != Some(0)
        })?;
        // An application that keeps animating never rests; what it costs
        // is then measured as it goes.
        Ok(())
    }

    /// Waits until the application rests with its window's last frame
    /// presented: no pass due, and none owed to the window. Under load
    /// the window system lets a window draw late, and the thread rests
    /// meanwhile with only that stall's wake due, so a rest alone can
    /// come before the frame (`features/window/cpu-drawing.feature`). The
    /// counts told with that rest say which frame it was.
    ///
    /// # Errors
    /// The pass of the last reload or input has not ended by `deadline`.
    /// A window that keeps drawing is no error: it owes a frame at every
    /// rest, and the compositor's picture is then never still, which
    /// `grab` says.
    pub(super) fn presented(&mut self, deadline: Instant) -> Result<Value> {
        presented(self, deadline)
    }

    pub(super) fn eval(&mut self, object: &str, source: &str) -> Result<Value> {
        let answer = self.ask(
            "app_eval",
            json!({"source": source, "target": format!("#{object}")}),
        )?;
        Ok(answer["value"].clone())
    }
}

impl<P: Reached> Drop for Running<P> {
    fn drop(&mut self) {
        // Only the two processes this backend started.
        // The way in before what it leads to.
        let _ = self.attach.stop();
        self.app.end();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An inspector that gives `answers` in their order and keeps what it
    /// was asked.
    struct Scripted {
        answers: VecDeque<Value>,
        asked: Vec<Value>,
    }

    impl Watches for Scripted {
        fn watch(&mut self, arguments: Value) -> Result<Value> {
            self.asked.push(arguments);
            Ok(self.answers.pop_front().expect("one watch too many"))
        }
    }

    fn answers(answers: &[Value]) -> Scripted {
        Scripted {
            answers: answers.iter().cloned().collect(),
            asked: Vec::new(),
        }
    }

    /// The UI thread at rest with its window's frame presented; `stale`
    /// while the pass that comes after that rest still runs.
    fn told(rests: u64, paints: u64, stale: bool) -> Value {
        json!({
            "counts": {"frames": paints, "paints": paints, "reloads": 1, "rests": rests},
            "rest": {"wake_in_ms": null, "frame_owed": false, "animating": false, "stale": stale},
        })
    }

    /// A reload is counted as its pass starts, so the first answer after
    /// it is the rest of the root before it.
    #[test]
    fn the_rest_from_before_a_reload_is_not_its_frame_presented() {
        let mut app = answers(&[told(4, 7, true), told(5, 8, false)]);
        let counts = presented(&mut app, Instant::now() + SEEN).unwrap();
        assert_eq!(counts["paints"], json!(8), "the frame of the new root");
        assert_eq!(app.asked.len(), 2);
        assert_eq!(app.asked[1]["since"], json!({"rests": 4}));
    }

    #[test]
    fn a_reload_whose_pass_does_not_end_in_time_is_said_with_the_frame_still_shown() {
        let mut app = answers(&[told(4, 7, true)]);
        let why = presented(&mut app, Instant::now()).unwrap_err().to_string();
        assert!(why.contains("the frame from before it"), "{why}");
        assert!(why.contains("frame 7, paint 7, reload 1"), "{why}");
    }

    /// `grab` finds that its picture is never still, and says so.
    #[test]
    fn a_window_that_keeps_drawing_is_read_as_it_goes() {
        let mut drawing = told(4, 7, false);
        drawing["rest"]["frame_owed"] = json!(true);
        let mut app = answers(&[drawing]);
        presented(&mut app, Instant::now()).unwrap();
    }
}
