//! What the test cases of one engine share while a test file runs: the
//! scene and the virtual clock they drive, the report they write to, and
//! what the running test function has said it expects.

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use ljos_drive::{Advance, DriveError, DriveState, Settling, WorkerTime};
use ljos_engine::{Engine, EngineError, LogEntry, LogLevel, ObjectId, Value};
use ljos_quick::{DOUBLE_CLICK_INTERVAL, QuickScene};
use ljos_runtime::{Clock as _, Time, VirtualClock};

use super::report::{LineSink, Message, MessageKind, Reporter};

/// What a failed check throws to leave the test function, and what `skip`
/// throws. They are Qt's words, so a test that catches an exception and
/// looks at its message sees what it saw there.
pub(crate) const FAIL_MARKER: &str = "QtQuickTest::fail";
pub(crate) const SKIP_MARKER: &str = "QtQuickTest::skip";

/// How the engine's message about a property an object's type does not
/// have begins.
const REFUSED: &str = "Cannot assign to non-existent property";

/// The scene of the test file and the clock it runs on.
pub(crate) struct Rig {
    pub(crate) clock: Arc<VirtualClock>,
    pub(crate) scene: QuickScene,
    /// When the scene next asks to be woken, how many frames showed
    /// something new, and the mouse buttons a test holds down.
    pub(crate) drive: DriveState,
    /// How far the time on pointer events is ahead of the clock. Presses
    /// are told apart by their time, and two clicks a test makes one after
    /// the other are not a double click in Qt; see `input.rs`.
    pub(crate) lead: Duration,
}

impl Rig {
    /// The time an event made now carries.
    pub(crate) fn event_time(&self) -> Time {
        self.clock.now() + self.lead
    }

    /// The time a mouse event made now carries. qmltestrunner stamps each
    /// mouse event a millisecond after its delay: moves 16 ms apart are 17
    /// ms apart to what measures their speed (a fling).
    pub(crate) fn mouse_time(&mut self) -> Time {
        let t = self.event_time();
        self.lead += Duration::from_millis(1);
        t
    }

    /// The next press is too late to be the second of a double click.
    pub(crate) fn fresh_press(&mut self) {
        self.lead += DOUBLE_CLICK_INTERVAL + Duration::from_millis(1);
    }
}

const REGEXP_SOURCE: &str = "(function (v) { return v instanceof RegExp ? v.source : undefined; })";
// From the start each time: a `g` regular expression remembers where it was.
const REGEXP_FINDS: &str = "(function (r, s) { r.lastIndex = 0; return r.test(s); })";

/// What `expectFail` said about the next check.
pub(crate) struct Expect {
    pub(crate) message: String,
    /// Whether the test function ends at the expected failure.
    pub(crate) abort: bool,
}

/// What `ignoreWarning` and `failOnWarning` were told to look for.
pub(crate) enum WarningPattern {
    /// The whole text of the warning.
    Text(String),
    /// A regular expression, and its source for the report.
    RegExp(Value, String),
}

/// An exception that left a test function.
pub(crate) struct Uncaught {
    pub(crate) message: String,
    pub(crate) place: Option<(String, u32)>,
}

/// What [`Host::advance_to_next`] came to, and whether a Worker was still
/// at work after the time it was given.
pub(crate) enum Next {
    /// Something was due, or what was waited for holds.
    Came { working: bool },
    /// Nothing is due any more.
    Nothing { working: bool },
}

/// What a check that fails after a wait of `ms` says when a Worker was
/// still at work then.
pub(crate) fn still_at_work(ms: u64) -> Message {
    let said = format!("A Worker was still at work after the {ms} ms waited");
    Message::new(MessageKind::Note, said)
}

#[derive(Default)]
pub(crate) struct State {
    reporter: Option<Rc<RefCell<Reporter>>>,
    /// Where what the file says while it loads goes: it is no part of the
    /// report, as in Qt.
    diagnostics: Option<Rc<RefCell<LineSink>>>,
    pub(crate) loading: bool,
    /// The tag of the row the running function was given.
    pub(crate) tag: Option<String>,
    pub(crate) expect: Option<Expect>,
    /// How long the last wait was, in milliseconds, if a Worker was still
    /// at work when it ran out: a check that fails after it says so.
    pub(crate) outrun: Option<u64>,
    /// What `ignoreWarning` said is coming and has not come yet.
    pub(crate) ignored: Vec<WarningPattern>,
    /// What `failOnWarning` said must not come.
    pub(crate) refused_warnings: Vec<WarningPattern>,
    /// A check failed (or `skip` was called) in JS whose exception was not
    /// the caller's to see: a signal handler, a `tryVerify` function.
    pub(crate) marked: bool,
    /// The runner is inside a function it called.
    pub(crate) top_level: bool,
    /// A function a check called (`tryVerify`) is running: what it throws
    /// is the test function's, although JS is still running around it.
    capture: bool,
    pub(crate) uncaught: Option<Uncaught>,
    /// The file was made although something written in it cannot be: the
    /// first such thing.
    refused: Option<Uncaught>,
    /// Objects made by `createTemporaryObject` and its kin: by the running
    /// test function, and by `initTestCase`.
    pub(crate) temporaries: Vec<ObjectId>,
    pub(crate) case_temporaries: Vec<ObjectId>,
    /// Whether what is made now lives until the case ends.
    pub(crate) in_case_scope: bool,
    /// Where `save` puts a picture whose path is relative.
    pub(crate) save_dir: PathBuf,
}

/// The per-engine test state.
#[derive(Default)]
pub(crate) struct Host {
    rig: RefCell<Option<Rig>>,
    pub(crate) state: RefCell<State>,
    helpers: RefCell<Vec<(&'static str, Value)>>,
}

fn drive_error(e: DriveError) -> EngineError {
    EngineError::from(e.to_string())
}

impl Host {
    pub(crate) fn of(engine: &Engine) -> Rc<Host> {
        engine.extension::<Host>()
    }

    // ----------------------------------------------------------- set-up

    pub(crate) fn install(
        &self,
        clock: Arc<VirtualClock>,
        scene: QuickScene,
        reporter: Rc<RefCell<Reporter>>,
        diagnostics: Rc<RefCell<LineSink>>,
        save_dir: PathBuf,
    ) {
        *self.rig.borrow_mut() = Some(Rig {
            clock,
            scene,
            drive: DriveState::default(),
            lead: Duration::ZERO,
        });
        let mut state = self.state.borrow_mut();
        *state = State {
            reporter: Some(reporter),
            diagnostics: Some(diagnostics),
            loading: true,
            save_dir,
            ..State::default()
        };
    }

    /// Lets go of everything that keeps the engine alive: the scene, the
    /// JS functions, the report.
    pub(crate) fn uninstall(&self) {
        self.rig.borrow_mut().take();
        self.helpers.borrow_mut().clear();
        *self.state.borrow_mut() = State::default();
    }

    // ------------------------------------------------------------ scene

    /// Works on the scene. An error when no test file is running, and when
    /// the scene is in the middle of an event or a frame: a handler that
    /// sends input from inside the delivery of input.
    pub(crate) fn with_rig<R>(&self, f: impl FnOnce(&mut Rig) -> R) -> Result<R, EngineError> {
        let mut rig = self.rig.try_borrow_mut().map_err(|_| {
            EngineError::from("a test cannot send input or wait from inside a frame or an event")
        })?;
        let rig = rig
            .as_mut()
            .ok_or_else(|| EngineError::from("no test run is in progress: use `ljos test`"))?;
        Ok(f(rig))
    }

    pub(crate) fn clock(&self) -> Result<Arc<VirtualClock>, EngineError> {
        self.with_rig(|rig| rig.clock.clone())
    }

    /// Frames until the scene is at rest, as the scene driver settles it
    /// ([`ljos_drive::Driver::settle`]). The scene is let go of between
    /// frames, for what `Qt.callLater` put off to run outside them: a test
    /// function it calls may send input.
    pub(crate) fn settle(&self, engine: &Engine) -> Result<(), EngineError> {
        let mut settling = self.with_rig(|rig| Settling::new(&*rig.clock))?;
        loop {
            if engine.has_due_calls() {
                engine.run_pending_calls();
            }
            let rest = self.with_rig(|rig| {
                settling.frame(engine, &mut rig.scene, &*rig.clock, &mut rig.drive)
            })?;
            if rest.map_err(drive_error)? {
                return Ok(());
            }
        }
    }

    /// [`settle`](Self::settle), if there is something to settle.
    fn settle_work(&self, engine: &Engine) -> Result<(), EngineError> {
        if self.with_rig(|rig| ljos_drive::has_work(engine, &rig.scene))? {
            self.settle(engine)?;
        }
        Ok(())
    }

    /// How many frames have shown something new so far.
    pub(crate) fn frames(&self) -> Result<u64, EngineError> {
        self.with_rig(|rig| rig.drive.shown)
    }

    /// Lets `ms` of the application's time pass: every timer fires at its
    /// own time and every frame an animation asks for is made, as a host
    /// woken at each of them would do it.
    pub(crate) fn advance(&self, engine: &Engine, ms: u64) -> Result<(), EngineError> {
        self.advance_while(engine, ms, &mut || Ok(false))
            .map(|_| ())
    }

    /// Lets up to `ms` pass, looking after every timer and frame whether
    /// `done` holds. Whether it came to hold.
    pub(crate) fn advance_until(
        &self,
        engine: &Engine,
        ms: u64,
        mut done: impl FnMut() -> Result<bool, EngineError>,
    ) -> Result<bool, EngineError> {
        self.settle(engine)?;
        if done()? {
            return Ok(true);
        }
        self.advance_while(engine, ms, &mut done)
    }

    /// The scene driver's advance ([`ljos_drive::Driver::advance`]), one
    /// stop at a time with the scene let go of in between.
    ///
    /// A Worker's thread runs on the machine's time, not the
    /// application's. So the clock stands still while one has something to
    /// answer, for as long as the whole wait at most, and before every
    /// stop: a timer may have sent it something at the last one. A server
    /// does too, and may speak at any moment: with a connection open the
    /// clock keeps to the machine's time.
    fn advance_while(
        &self,
        engine: &Engine,
        ms: u64,
        done: &mut dyn FnMut() -> Result<bool, EngineError>,
    ) -> Result<bool, EngineError> {
        let clock = self.clock()?;
        let mut advance = Advance::new(&*clock, ms).map_err(drive_error)?;
        // Told of the wait once it is over: what `done` checks as it runs is
        // no check after it.
        let mut outrun = None;
        self.state.borrow_mut().outrun = None;
        self.settle(engine)?;
        self.finish_promised(engine)?;
        loop {
            let wake = self.with_rig(|rig| rig.drive.wake)?;
            if advance.next(engine, wake, None).is_some() {
                let ran = self.let_workers_run(engine, advance.real_time_left(), done)?;
                outrun = (ran == WorkerTime::StillAtWork).then_some(ms);
                if ran == WorkerTime::Done {
                    return Ok(true);
                }
                let next = |wake| advance.next(engine, wake, None);
                if self.let_live_sources_run(engine, &next, done)? {
                    return Ok(true);
                }
            }
            // An answer may have started an animation.
            let wake = self.with_rig(|rig| rig.drive.wake)?;
            let stop = advance
                .stop(engine, &*clock, wake, None)
                .map_err(drive_error)?;
            if stop.is_none() {
                self.state.borrow_mut().outrun = outrun;
                return Ok(false);
            }
            self.finish_promised(engine)?;
            self.settle(engine)?;
            if done()? {
                return Ok(true);
            }
        }
    }

    /// Pictures that were being read, and what was fetched, have arrived,
    /// whatever the disk or the network took: the application's time is
    /// not the machine's.
    fn finish_promised(&self, engine: &Engine) -> Result<(), EngineError> {
        ljos_drive::finish_promised(engine, None, || self.settle(engine))
    }

    /// Gives the Workers up to `budget` of real time, until each has
    /// answered or `done` holds with what they said shown.
    fn let_workers_run(
        &self,
        engine: &Engine,
        budget: Duration,
        done: &mut dyn FnMut() -> Result<bool, EngineError>,
    ) -> Result<WorkerTime, EngineError> {
        ljos_drive::let_workers_run(engine, budget, || {
            self.settle_work(engine)?;
            done()
        })
    }

    /// Gives the application's live sources (a server's connection) the
    /// real time until what `next` says is due, given the scene's wake, or
    /// until `done` holds with what they said shown. Whether it does.
    /// `next` is asked again after each delivery, which may have started a
    /// timer. A scene without a live source is left as it is.
    fn let_live_sources_run(
        &self,
        engine: &Engine,
        next: &dyn Fn(Option<Time>) -> Option<Time>,
        done: &mut dyn FnMut() -> Result<bool, EngineError>,
    ) -> Result<bool, EngineError> {
        let ran = ljos_drive::let_live_sources_run(engine, self.clock()?.now(), || {
            self.settle_work(engine)?;
            if done()? {
                return Ok(None);
            }
            self.with_rig(|rig| rig.drive.wake).map(next)
        })?;
        if !ran {
            return Ok(false);
        }
        // The last source to close ends it without asking.
        self.settle_work(engine)?;
        done()
    }

    // ----------------------------------------------------------- report

    /// Where the JS that called into the test module was written: a path
    /// and a line.
    pub(crate) fn place(&self, engine: &Engine) -> Option<(String, u32)> {
        let at = engine.js_origin()?;
        Some((path_of(&at.file), at.line))
    }

    /// Says `message` about the running test function. Without a run
    /// (a `TestCase` in a program that is not being tested) it is a
    /// warning of the engine.
    pub(crate) fn say(&self, engine: &Engine, message: Message) {
        let reporter = self.state.borrow().reporter.clone();
        match reporter {
            Some(reporter) => reporter.borrow_mut().say(message),
            None => engine.log(LogLevel::Warning, "qml", message.message),
        }
    }

    /// One check of a test: `ok` is whether it held. A failed check is
    /// reported and ends the test function by throwing; `expectFail`
    /// turns the next one around.
    pub(crate) fn check(
        &self,
        engine: &Engine,
        ok: bool,
        failure: impl FnOnce() -> Message,
        unexpected: impl FnOnce() -> String,
    ) -> Result<(), EngineError> {
        let place = self.place(engine);
        let (expect, outrun) = {
            let mut state = self.state.borrow_mut();
            (state.expect.take(), state.outrun.take())
        };
        match (expect, ok) {
            (None, true) => Ok(()),
            (None, false) => {
                self.say(engine, failure().at(place));
                if let Some(ms) = outrun {
                    self.say(engine, still_at_work(ms));
                }
                Err(EngineError::from(FAIL_MARKER))
            }
            (Some(expect), false) => {
                self.say(
                    engine,
                    Message::new(MessageKind::ExpectedFail, expect.message).at(place),
                );
                if expect.abort {
                    Err(EngineError::from(FAIL_MARKER))
                } else {
                    Ok(())
                }
            }
            (Some(_), true) => {
                self.say(
                    engine,
                    Message::new(MessageKind::UnexpectedPass, unexpected()).at(place),
                );
                Err(EngineError::from(FAIL_MARKER))
            }
        }
    }

    /// A check that says `text` did not hold, in the words of Qt's
    /// `QVERIFY`.
    pub(crate) fn verify(&self, engine: &Engine, ok: bool, text: &str) -> Result<(), EngineError> {
        self.check(
            engine,
            ok,
            || Message::new(MessageKind::Fail, format!("'{text}' returned FALSE. ()")),
            || format!("'{text}' returned TRUE unexpectedly. ()"),
        )
    }

    /// What the engine and the program log while a test file runs.
    pub(crate) fn on_log(&self, engine: &Engine, entry: &LogEntry) {
        let first = entry.message.lines().next().unwrap_or_default();
        // The exception a failed check threw was caught by nobody: the
        // failure itself has been reported already.
        if entry.level == LogLevel::Warning
            && (first.contains(FAIL_MARKER) || first.contains(SKIP_MARKER))
        {
            self.state.borrow_mut().marked = true;
            return;
        }
        let (loading, top_level, capture, diagnostics) = {
            let state = self.state.borrow();
            (
                state.loading,
                state.top_level,
                state.capture,
                state.diagnostics.clone(),
            )
        };
        if loading {
            // The engine makes a compiled file without a property its
            // type does not have, and says so. Qt refuses such a file,
            // and a test that ran without what it wrote would mislead.
            if entry.level == LogLevel::Warning
                && let Some((file, line, message)) = split_place(first)
                && message.starts_with(REFUSED)
            {
                self.state.borrow_mut().refused.get_or_insert(Uncaught {
                    message: message.to_owned(),
                    place: Some((path_of(file), line)),
                });
                return;
            }
            if let Some(sink) = diagnostics {
                (sink.borrow_mut())(&entry.to_string());
            }
            return;
        }
        // An exception is logged where it stops. With no JS running that
        // is the function the runner called, so the function threw it.
        let thrown = entry.level == LogLevel::Warning
            && (capture || (top_level && engine.js_origin().is_none()));
        if thrown && let Some((file, line, message)) = split_place(first) {
            // The message whole, as Qt prints it: `Qt.createQmlObject` puts
            // what is wrong with the text on the lines after the first.
            let mut message = exception_message(message).to_owned();
            if let Some((_, rest)) = entry.message.split_once('\n') {
                message.push('\n');
                message.push_str(rest);
            }
            self.state.borrow_mut().uncaught = Some(Uncaught {
                message,
                place: Some((path_of(file), line)),
            });
            return;
        }
        if entry.level == LogLevel::Warning && self.warning_handled(engine, entry, first) {
            return;
        }
        let kind = match entry.level {
            LogLevel::Debug => MessageKind::Debug,
            LogLevel::Info => MessageKind::Info,
            LogLevel::Warning => MessageKind::Warn,
            LogLevel::Critical => MessageKind::Critical,
        };
        // Qt prints what `console` wrote under its category and what the
        // engine warns of, which starts with its place, as it is.
        let text = if entry.category != "qml" {
            entry.to_string()
        } else if split_place(first).is_some() {
            entry.message.clone()
        } else {
            format!("qml: {}", entry.message)
        };
        self.say(engine, Message::new(kind, text));
    }

    /// What `message` is as something to look for in warnings.
    pub(crate) fn warning_pattern(&self, engine: &Engine, message: &Value) -> WarningPattern {
        match self.call(engine, REGEXP_SOURCE, std::slice::from_ref(message)) {
            Some(Value::String(source)) => {
                WarningPattern::RegExp(message.clone(), source.to_string())
            }
            // `ignoreWarning()` waits for an empty text.
            _ => WarningPattern::Text(match message {
                Value::Undefined => String::new(),
                message => engine.to_js_string(message).to_string(),
            }),
        }
    }

    fn warning_matches(
        &self,
        engine: &Engine,
        pattern: &WarningPattern,
        message: &str,
        first: &str,
    ) -> bool {
        match pattern {
            // The engine's own warnings carry the stack below their first
            // line, which Qt's do not have.
            WarningPattern::Text(text) => {
                text == message || (split_place(first).is_some() && text == first)
            }
            WarningPattern::RegExp(regexp, _) => {
                let text = Value::from(message);
                self.call(engine, REGEXP_FINDS, &[regexp.clone(), text])
                    .is_some_and(|found| matches!(found, Value::Bool(true)))
            }
        }
    }

    /// Whether `ignoreWarning` or `failOnWarning` took this warning, which
    /// is then not printed.
    fn warning_handled(&self, engine: &Engine, entry: &LogEntry, first: &str) -> bool {
        // Taken out while the patterns run: a regular expression is JS.
        let mut ignored = std::mem::take(&mut self.state.borrow_mut().ignored);
        let expected = ignored
            .iter()
            .position(|p| self.warning_matches(engine, p, &entry.message, first));
        if let Some(at) = expected {
            ignored.remove(at);
        }
        self.state.borrow_mut().ignored = ignored;
        if expected.is_some() {
            return true;
        }
        let refused = std::mem::take(&mut self.state.borrow_mut().refused_warnings);
        let found = refused
            .iter()
            .any(|p| self.warning_matches(engine, p, &entry.message, first));
        self.state.borrow_mut().refused_warnings = refused;
        if found {
            // Qt places this one by the warning's own URL.
            let place = engine
                .js_origin()
                .map(|at| (format!("file://{}", path_of(&at.file)), at.line));
            let said = format!(
                "Received a warning that resulted in a failure:\n{}",
                entry.message
            );
            self.say(engine, Message::new(MessageKind::Fail, said).at(place));
        }
        found
    }

    /// The running function is over. What it expected and never came is
    /// said here; a function that failed already is not told.
    pub(crate) fn finish_warnings(&self) {
        let (ignored, reporter) = {
            let mut state = self.state.borrow_mut();
            state.refused_warnings.clear();
            (std::mem::take(&mut state.ignored), state.reporter.clone())
        };
        let Some(reporter) = reporter else {
            return;
        };
        let mut reporter = reporter.borrow_mut();
        if ignored.is_empty() || reporter.has_failed() {
            return;
        }
        for pattern in &ignored {
            let said = match pattern {
                WarningPattern::Text(text) => format!("Did not receive message: \"{text}\""),
                WarningPattern::RegExp(_, source) => {
                    format!("Did not receive any message matching: \"{source}\"")
                }
            };
            reporter.say(Message::new(MessageKind::Note, said));
        }
        reporter.fail_unless_skipped(Message::new(
            MessageKind::Fail,
            "Not all expected messages were received",
        ));
    }

    /// A new function starts: nothing is expected of it yet.
    pub(crate) fn forget_warnings(&self) {
        let mut state = self.state.borrow_mut();
        state.ignored.clear();
        state.refused_warnings.clear();
    }

    // --------------------------------------------------------------- JS

    /// A function written in JS, made once per engine.
    fn js(&self, engine: &Engine, source: &'static str) -> Result<Value, EngineError> {
        let known = self
            .helpers
            .borrow()
            .iter()
            .find(|(s, _)| *s == source)
            .map(|(_, f)| f.clone());
        if let Some(f) = known {
            return Ok(f);
        }
        let f = engine.eval_js(source)?;
        self.helpers.borrow_mut().push((source, f.clone()));
        Ok(f)
    }

    /// Calls the JS function `source` is. `None` when it threw.
    pub(crate) fn call(
        &self,
        engine: &Engine,
        source: &'static str,
        args: &[Value],
    ) -> Option<Value> {
        let f = self.js(engine, source).ok()?;
        engine.call_js(&f, args)
    }

    /// Calls a function a test gave to a check. What it throws ends the
    /// test function: a failed check in it has been reported already, and
    /// anything else is reported by the runner as the exception it is.
    pub(crate) fn called(&self, engine: &Engine, function: &Value) -> Result<Value, EngineError> {
        {
            let mut state = self.state.borrow_mut();
            state.marked = false;
            state.capture = true;
        }
        let out = engine.call_js(function, &[]);
        self.state.borrow_mut().capture = false;
        out.ok_or_else(|| EngineError::from(FAIL_MARKER))
    }

    // ------------------------------------------------------------ runner

    /// What made the file one Qt would not have loaded, if anything did.
    pub(crate) fn refused(&self) -> Option<Uncaught> {
        self.state.borrow_mut().refused.take()
    }

    /// The file has been made: what is logged from now on is a test's.
    pub(crate) fn loaded(&self) {
        self.state.borrow_mut().loading = false;
    }

    /// Lets the application's time pass up to the next thing that is due:
    /// a timer, a frame of an animation. The Workers are given the real
    /// time until then first, `most` when nothing is due and never more
    /// than `for_workers`, what is left to them of the whole wait. So is a
    /// server the application has a connection open to. `done` may come to
    /// hold with what they say.
    pub(crate) fn advance_to_next(
        &self,
        engine: &Engine,
        most: Duration,
        for_workers: Duration,
        done: &mut dyn FnMut() -> Result<bool, EngineError>,
    ) -> Result<Next, EngineError> {
        let clock = self.clock()?;
        self.finish_promised(engine)?;
        let budget = self
            .next_due(engine)?
            .map_or(most, |due| due.saturating_since(clock.now()).min(most));
        let ran = self.let_workers_run(engine, budget.min(for_workers), done)?;
        if ran == WorkerTime::Done {
            return Ok(Next::Came { working: false });
        }
        let working = ran == WorkerTime::StillAtWork;
        let end = clock.now() + most;
        let next = |wake: Option<Time>| {
            let due = engine.next_timer_deadline().into_iter().chain(wake).min();
            Some(due.map_or(end, |due| due.min(end)))
        };
        if self.let_live_sources_run(engine, &next, done)? {
            return Ok(Next::Came { working });
        }
        let Some(next) = self.next_due(engine)? else {
            return Ok(Next::Nothing { working });
        };
        clock.set(next);
        engine.advance_timers(clock.now());
        self.settle(engine)?;
        self.finish_promised(engine)?;
        Ok(Next::Came { working })
    }

    /// When the next timer fires or the scene wants its next frame.
    fn next_due(&self, engine: &Engine) -> Result<Option<Time>, EngineError> {
        let wake = self.with_rig(|rig| rig.drive.wake)?;
        Ok(engine.next_timer_deadline().into_iter().chain(wake).min())
    }

    // -------------------------------------------------------- temporaries

    /// `obj` lives until the running test function is over (until the case
    /// is, for one made in `initTestCase`).
    pub(crate) fn keep_temporary(&self, obj: ObjectId) {
        let mut state = self.state.borrow_mut();
        if state.in_case_scope {
            state.case_temporaries.push(obj);
        } else {
            state.temporaries.push(obj);
        }
    }

    /// `obj` lives until the case is over: a test may keep a picture from
    /// one function to compare it in the next.
    pub(crate) fn keep_for_case(&self, obj: ObjectId) {
        self.state.borrow_mut().case_temporaries.push(obj);
    }

    /// Destroys what the test function made (and what the case made, when
    /// the case is over).
    pub(crate) fn drop_temporaries(&self, engine: &Engine, case_too: bool) {
        let gone = {
            let mut state = self.state.borrow_mut();
            let mut gone = std::mem::take(&mut state.temporaries);
            if case_too {
                gone.append(&mut state.case_temporaries);
            }
            gone
        };
        for obj in gone {
            if engine.is_alive(obj) {
                engine.destroy_now(obj);
            }
        }
    }
}

/// A file URL as the path a report names.
pub(crate) fn path_of(url: &str) -> String {
    url.strip_prefix("file://").unwrap_or(url).to_owned()
}

/// Splits `file:line: message`, the shape the engine logs an exception
/// and its own warnings in. The file may have colons of its own (a URL).
pub(crate) fn split_place(text: &str) -> Option<(&str, u32, &str)> {
    let mut from = 0;
    while let Some(at) = text[from..].find(':') {
        let colon = from + at;
        let rest = &text[colon + 1..];
        let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
        if digits > 0 && colon > 0 {
            // A column may follow the line (`file:5:3: message`).
            let after = &rest[digits..];
            let after = match after.strip_prefix(':') {
                Some(column) => match column.bytes().take_while(u8::is_ascii_digit).count() {
                    0 => after,
                    n => &column[n..],
                },
                None => after,
            };
            if let Some(message) = after.strip_prefix(": ")
                && let Ok(line) = rest[..digits].parse()
            {
                return Some((&text[..colon], line, message));
            }
        }
        from = colon + 1;
    }
    None
}

/// The message of an exception without the name of its kind in front:
/// `Error: boom` is `boom`, as `e.message` is.
pub(crate) fn exception_message(text: &str) -> &str {
    match text.split_once(": ") {
        Some((kind, message))
            if kind.ends_with("Error") && kind.chars().all(|c| c.is_ascii_alphabetic()) =>
        {
            message
        }
        _ => text,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_logged_exception_is_split_into_its_place_and_its_message() {
        assert_eq!(
            split_place("file:///dir/tst_a.qml:12: Error: boom"),
            Some(("file:///dir/tst_a.qml", 12, "Error: boom"))
        );
        assert_eq!(
            split_place("tst_a.qml:3: a: b: c"),
            Some(("tst_a.qml", 3, "a: b: c"))
        );
        assert_eq!(
            split_place("file:///dir/tst_a.qml:5:3: Cannot assign"),
            Some(("file:///dir/tst_a.qml", 5, "Cannot assign")),
            "a column after the line is not the line"
        );
        assert_eq!(split_place("just words: 12"), None);
        assert_eq!(split_place(":3: nothing in front"), None);
        assert_eq!(split_place(""), None);
    }

    #[test]
    fn the_kind_of_an_exception_is_not_part_of_its_message() {
        assert_eq!(exception_message("Error: boom"), "boom");
        assert_eq!(
            exception_message("ReferenceError: nothing is not defined"),
            "nothing is not defined"
        );
        assert_eq!(exception_message("the answer: 42"), "the answer: 42");
        assert_eq!(exception_message("plain"), "plain");
    }

    #[test]
    fn a_file_url_is_reported_as_a_path() {
        assert_eq!(path_of("file:///dir/tst_a.qml"), "/dir/tst_a.qml");
        assert_eq!(path_of("tst_a.qml"), "tst_a.qml");
    }
}
