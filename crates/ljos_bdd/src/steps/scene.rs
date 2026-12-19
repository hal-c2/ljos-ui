//! Loading files and what a scenario does to and reads from their objects:
//! properties, methods, time, signals and the log.

use std::time::Instant;

use cucumber::{then, when};
use regex::Regex;
use serde_json::Value;

use crate::backend::{Backend, BackendError, LogEntry, LogLevel};
use crate::value;
use crate::world::LjosWorld;

use super::{StepResult, expect_value};

#[when(regex = r#"^"([^"]+)" is loaded$"#)]
fn file_loaded(w: &mut LjosWorld, name: String) -> StepResult {
    w.load(&name)
}

#[when(regex = r#"^the property "([^"]+)" of "([^"]+)" is set to (.+)$"#)]
fn property_set(w: &mut LjosWorld, property: String, object: String, v: String) -> StepResult {
    let v = value::parse(&v)?;
    w.each(|b| b.set(&object, &property, &v))
}

#[when(regex = r#"^the property "([^"]+)" of "([^"]+)" is bound to "([^"]+)"$"#)]
fn property_bound(
    w: &mut LjosWorld,
    property: String,
    object: String,
    expression: String,
) -> StepResult {
    w.each(|b| b.bind(&object, &property, &expression))
}

#[when(regex = r#"^the method "([^"]+)" of "([^"]+)" is called$"#)]
fn method_called(w: &mut LjosWorld, method: String, object: String) -> StepResult {
    w.each(|b| b.call(&object, &method, &[]).map(drop))
}

#[when(regex = r#"^the method "([^"]+)" of "([^"]+)" is called with (.+)$"#)]
fn method_called_with(
    w: &mut LjosWorld,
    method: String,
    object: String,
    args: String,
) -> StepResult {
    let args = value::parse_list(&args)?;
    w.each(|b| b.call(&object, &method, &args).map(drop))
}

#[when(regex = r"^(\d+) milliseconds? pass(?:es)?$")]
fn milliseconds_pass(w: &mut LjosWorld, ms: u64) -> StepResult {
    time_passes(w, ms)
}

#[when(regex = r"^(\d+(?:\.\d+)?) seconds? pass(?:es)?$")]
fn seconds_pass(w: &mut LjosWorld, s: f64) -> StepResult {
    // Rounded to the millisecond; sub-millisecond time has no meaning to a UI.
    let ms = (s * 1000.0).round() as u64;
    time_passes(w, ms)
}

// A bound on the machine's time, not the application's: for work whose
// cost must stay in proportion to its size (a walk over a file's nodes,
// say), so the bound is set far above what the work takes and only one
// that grows out of hand passes it.
#[then(regex = r"^the scenario has taken less than (\d+) seconds of real time$")]
fn real_time_bound(w: &mut LjosWorld, s: u64) -> StepResult {
    let taken = w.real_time_taken();
    if taken.as_secs_f64() < s as f64 {
        return Ok(());
    }
    Err(format!(
        "the scenario has taken {:.1} s of real time so far, not less than {s} s",
        taken.as_secs_f64()
    ))
}

/// The backends' clocks move by `ms`. An application the author started
/// runs on the machine's clock, so that much of it goes by.
fn time_passes(w: &mut LjosWorld, ms: u64) -> StepResult {
    if w.author().0.started() {
        std::thread::sleep(std::time::Duration::from_millis(ms));
        return Ok(());
    }
    w.each(|b| b.advance(ms))
}

/// How much test time a bounded wait lets pass between two looks.
const LOOK_AGAIN_MS: u64 = 20;

/// `look` until it holds, letting time pass between looks, for at most
/// `ms` of the test's time. What another thread does (a worker's reply,
/// its heap measured after a message) lands when it lands: one read after
/// a guessed pause is either flaky or slower than it needs to be.
///
/// On a backend that runs everything again for each look (Qt's), every
/// look costs all the time waited before it, so looking each
/// [`LOOK_AGAIN_MS`] would cost the square of the bound and a late answer
/// could outlast the whole run. There the pause doubles after each look:
/// a few looks, and at most about twice the bound in all. So a look there
/// lands up to one pause after what it waits for: a step after it that
/// reads a passing state (a title before a timer grants) reads it late.
/// Such a scenario has the application note that state when it passes.
///
/// On a real clock (a phone's, an application the author started) each
/// look takes time of its own, a phone's a round trip paced to a few a
/// second: the bound is the clock's, not the pauses' sum, or a 20 s wait
/// that never comes true would give up after minutes.
pub(super) fn within(
    w: &mut LjosWorld,
    ms: u64,
    look: impl FnMut(&mut LjosWorld) -> StepResult,
) -> StepResult {
    wait_for(w, ms, look).map_err(|unmet| match unmet {
        Unmet::TimedOut(why) => format!("still, after {ms} ms: {why}"),
        Unmet::Failed(why) => why,
    })
}

/// Why a bounded wait ended without what it waited for.
enum Unmet {
    /// The bound passed: what the last look said.
    TimedOut(String),
    /// Time could not pass: why, as the backends said.
    Failed(String),
}

/// [`within`], telling a wait that ran out from one that could not go on.
fn wait_for(
    w: &mut LjosWorld,
    ms: u64,
    mut look: impl FnMut(&mut LjosWorld) -> StepResult,
) -> Result<(), Unmet> {
    let grows = w.replays();
    let started = w.clock_is_real().then(Instant::now);
    let mut paused = 0;
    let mut pause = LOOK_AGAIN_MS;
    loop {
        let why = match look(w) {
            Ok(()) => return Ok(()),
            Err(why) => why,
        };
        let passed = started.map_or(paused, |started| {
            u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX)
        });
        if passed >= ms {
            return Err(Unmet::TimedOut(why));
        }
        let slice = pause.min(ms - passed);
        time_passes(w, slice).map_err(Unmet::Failed)?;
        paused += slice;
        if grows {
            pause = pause.saturating_mul(2);
        }
    }
}

#[then(regex = r#"^the property "([^"]+)" of "([^"]+)" becomes (.+) within (\d+) milliseconds$"#)]
fn property_becomes(
    w: &mut LjosWorld,
    property: String,
    object: String,
    expected: String,
    ms: u64,
) -> StepResult {
    let expected = value::parse(&expected)?;
    let waited = wait_for(w, ms, |w| {
        expect_value(w, &object, &property, |actual| {
            if value::same(&expected, actual) {
                Ok(())
            } else {
                Err(format!("expected {expected}, found {actual}"))
            }
        })
    });
    match waited {
        Ok(()) => Ok(()),
        // A value that never came is as often the end of something the
        // scene logged as one read at once: the last look carries the
        // log's tail, as `property_is` does (#1415).
        Err(Unmet::TimedOut(why)) => {
            let last = w
                .each(|b| property_holds(b, &object, &property, &expected))
                .err()
                .unwrap_or(why);
            Err(format!("still, after {ms} ms: {last}"))
        }
        // Time that could not pass is its own cause, said as it was.
        Err(Unmet::Failed(why)) => Err(why),
    }
}

// The value must look like JSON so that `is not …`, `is at least …` stay unambiguous.
#[then(regex = r#"^the property "([^"]+)" of "([^"]+)" is (true|false|null|[-0-9"\[{].*)$"#)]
fn property_is(
    w: &mut LjosWorld,
    property: String,
    object: String,
    expected: String,
) -> StepResult {
    let expected = value::parse(&expected)?;
    w.each(|b| property_holds(b, &object, &property, &expected))
}

/// Whether `object`'s `property` is `expected`. A value that is not what a
/// scenario waited for is often the end of something the scene logged on
/// the way (a page Chromium answered, a binding that broke): the log's last
/// lines go with the failure, so a failure seen once carries its cause and
/// is not rerun to find it.
fn property_holds(
    b: &mut dyn Backend,
    object: &str,
    property: &str,
    expected: &Value,
) -> Result<(), BackendError> {
    let actual = b.get(object, property)?;
    if value::same(expected, &actual) {
        return Ok(());
    }
    let log = b.log().unwrap_or_default();
    Err(BackendError::Failed(format!(
        "property {property:?} of {object:?}: expected {expected}, found {actual}{}",
        log_tail(&log)
    )))
}

/// How many of the log's last lines a failed property step shows.
const LOG_TAIL: usize = 40;

/// The log's last [`LOG_TAIL`] lines, after a line saying how many there
/// are; nothing for an empty log.
fn log_tail(log: &[LogEntry]) -> String {
    if log.is_empty() {
        return String::new();
    }
    let shown = &log[log.len().saturating_sub(LOG_TAIL)..];
    let mut text = if shown.len() == log.len() {
        "; log was:".to_owned()
    } else {
        format!(
            "; the log's last {} of {} lines were:",
            shown.len(),
            log.len()
        )
    };
    for e in shown {
        text.push_str(&format!("\n  {}: {}", e.level, e.message));
    }
    text
}

#[then(regex = r#"^the property "([^"]+)" of "([^"]+)" is not (.+)$"#)]
fn property_is_not(
    w: &mut LjosWorld,
    property: String,
    object: String,
    unwanted: String,
) -> StepResult {
    let unwanted = value::parse(&unwanted)?;
    expect_value(w, &object, &property, |actual| {
        if value::same(&unwanted, actual) {
            Err(format!("expected anything but {unwanted}"))
        } else {
            Ok(())
        }
    })
}

#[then(regex = r#"^the property "([^"]+)" of "([^"]+)" is at (least|most) (-?\d+(?:\.\d+)?)$"#)]
fn property_bound_check(
    w: &mut LjosWorld,
    property: String,
    object: String,
    which: String,
    limit: f64,
) -> StepResult {
    let least = which == "least";
    expect_value(w, &object, &property, |actual| {
        let n = value::number(actual).ok_or_else(|| format!("{actual} is not a number"))?;
        let ok = if least { n >= limit } else { n <= limit };
        if ok {
            Ok(())
        } else {
            Err(format!("expected at {which} {limit}, found {n}"))
        }
    })
}

// For values an easing curve computes: the two toolkits agree to rounding, not bit for bit.
#[then(regex = r#"^the property "([^"]+)" of "([^"]+)" is within ([\d.]+) of (-?[\d.]+)$"#)]
fn property_within(
    w: &mut LjosWorld,
    property: String,
    object: String,
    tolerance: f64,
    expected: f64,
) -> StepResult {
    expect_value(w, &object, &property, |actual| {
        let n = value::number(actual).ok_or_else(|| format!("{actual} is not a number"))?;
        if (n - expected).abs() <= tolerance {
            Ok(())
        } else {
            Err(format!(
                "expected {expected} give or take {tolerance}, found {n}"
            ))
        }
    })
}

#[then(regex = r#"^setting the property "([^"]+)" of "([^"]+)" to (.+) is rejected$"#)]
fn set_rejected(w: &mut LjosWorld, property: String, object: String, v: String) -> StepResult {
    let v = value::parse(&v)?;
    w.each(|b| match b.set(&object, &property, &v) {
        Err(BackendError::Failed(_)) => Ok(()),
        Err(other) => Err(other),
        Ok(()) => Err(BackendError::Failed(format!(
            "setting {property:?} of {object:?} was accepted"
        ))),
    })
}

#[then(regex = r#"^loading "([^"]+)" is rejected$"#)]
fn load_rejected(w: &mut LjosWorld, name: String) -> StepResult {
    w.load_rejected(&name)
}

#[then(regex = r#"^the object "([^"]+)" (exists|does not exist)$"#)]
fn object_exists(w: &mut LjosWorld, object: String, which: String) -> StepResult {
    let want = which == "exists";
    w.each(|b| {
        if b.exists(&object)? == want {
            Ok(())
        } else {
            Err(BackendError::Failed(format!(
                "object {object:?} {}",
                if want { "is missing" } else { "exists" }
            )))
        }
    })
}

#[when(regex = r#"^the object "([^"]+)" is destroyed$"#)]
fn object_destroyed(w: &mut LjosWorld, object: String) -> StepResult {
    w.each(|b| {
        if b.call(&object, "destroy", &[]).is_err() {
            b.bind(&object, "visible", "(destroy(), false)")?;
        }
        b.advance(16)?;
        if b.exists(&object)? {
            Err(BackendError::Failed(format!(
                "object {object:?} was not destroyed"
            )))
        } else {
            Ok(())
        }
    })
}

#[then(regex = r#"^the signal "([^"]+)" of "([^"]+)" has fired once$"#)]
fn signal_fired_once(w: &mut LjosWorld, signal: String, object: String) -> StepResult {
    let candidates = [
        format!("{signal}Count"),
        format!("{signal}Fired"),
        format!("{signal}_count"),
        format!("{signal}_fired"),
        signal.clone(),
    ];
    w.each(|b| {
        let mut count = None;
        for prop in &candidates {
            if let Ok(v) = b.get(&object, prop)
                && let Some(n) = v.as_i64().or_else(|| v.as_f64().map(|f| f as i64))
            {
                count = Some(n);
                break;
            }
        }
        if count == Some(1) {
            Ok(())
        } else if let Some(n) = count {
            Err(BackendError::Failed(format!(
                "signal {signal:?} of {object:?} has fired {n} times, expected 1"
            )))
        } else {
            Err(BackendError::Failed(format!(
                "cannot determine if signal {signal:?} of {object:?} fired (checked properties: {candidates:?})"
            )))
        }
    })
}

pub(super) fn log_matches(
    w: &mut LjosWorld,
    pattern: &str,
    level: LogLevel,
    want: bool,
) -> StepResult {
    let re = Regex::new(pattern).map_err(|e| format!("bad pattern {pattern:?}: {e}"))?;
    w.each(|b| {
        let log = b.log()?;
        let hit = log
            .iter()
            .any(|e| e.level == level && re.is_match(&e.message));
        if hit == want {
            return Ok(());
        }
        let seen: Vec<String> = log
            .iter()
            .map(|e| format!("  {}: {}", e.level, e.message))
            .collect();
        Err(BackendError::Failed(format!(
            "expected {} {level} matching {pattern:?}; log was:\n{}",
            if want { "a" } else { "no" },
            seen.join("\n")
        )))
    })
}

#[then(regex = r#"^the log has a warning matching "([^"]+)"$"#)]
fn log_has_warning(w: &mut LjosWorld, pattern: String) -> StepResult {
    log_matches(w, &pattern, LogLevel::Warning, true)
}

#[then(regex = r#"^the log has an info matching "([^"]+)"$"#)]
fn log_has_info(w: &mut LjosWorld, pattern: String) -> StepResult {
    log_matches(w, &pattern, LogLevel::Info, true)
}

#[then(regex = r#"^the log has no info matching "([^"]+)"$"#)]
fn log_has_no_info(w: &mut LjosWorld, pattern: String) -> StepResult {
    log_matches(w, &pattern, LogLevel::Info, false)
}

#[then(regex = r#"^the log has (\d+) (infos?|warnings?) matching "([^"]+)"$"#)]
fn log_has_infos(w: &mut LjosWorld, count: usize, kind: String, pattern: String) -> StepResult {
    let re = Regex::new(&pattern).map_err(|e| format!("bad pattern {pattern:?}: {e}"))?;
    let level = if kind.starts_with("info") {
        LogLevel::Info
    } else {
        LogLevel::Warning
    };
    w.each(|b| {
        let log = b.log()?;
        let hits = log
            .iter()
            .filter(|e| e.level == level && re.is_match(&e.message))
            .count();
        if hits == count {
            return Ok(());
        }
        let seen: Vec<String> = log
            .iter()
            .map(|e| format!("  {}: {}", e.level, e.message))
            .collect();
        Err(BackendError::Failed(format!(
            "expected {count} {kind} matching {pattern:?}, found {hits}; log was:\n{}",
            seen.join("\n")
        )))
    })
}

#[then(regex = r#"^the log has no warning matching "([^"]+)"$"#)]
fn log_has_no_warning(w: &mut LjosWorld, pattern: String) -> StepResult {
    log_matches(w, &pattern, LogLevel::Warning, false)
}

#[then("the log has no warnings")]
fn log_clean(w: &mut LjosWorld) -> StepResult {
    log_matches(w, ".*", LogLevel::Warning, false)
}

#[when(regex = r#"^the method "([^"]+)" of "([^"]+)" is called (\d+) times$"#)]
fn method_called_often(
    w: &mut LjosWorld,
    method: String,
    object: String,
    times: u32,
) -> StepResult {
    w.each(|b| (0..times).try_for_each(|_| b.call(&object, &method, &[]).map(drop)))
}

#[cfg(test)]
mod tests {
    use super::{LOG_TAIL, LogEntry, LogLevel, log_tail, property_becomes, property_holds};
    use crate::backend::ljos::LjosBackend;
    use crate::backend::{A11yNode, Backend, BackendError, PointerStep, QmlFile};
    use crate::world::LjosWorld;
    use serde_json::Value;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::Duration;

    fn entry(n: usize) -> LogEntry {
        LogEntry {
            level: LogLevel::Info,
            message: format!("line {n}"),
        }
    }

    /// The step's own check, on a scene that logged before it was asked:
    /// a wrong value carries the log, a right one passes.
    #[test]
    fn a_property_that_is_not_what_was_waited_for_fails_with_the_scene_s_log() {
        let mut b = LjosBackend::new();
        b.load(
            &[QmlFile {
                name: "Main.qml".into(),
                source: "import QtQuick\nItem { objectName: \"o\"; property int p: 1; \
                         Component.onCompleted: console.log(\"seeded before the check\") }\n"
                    .into(),
            }],
            "Main.qml",
        )
        .expect("Main.qml loads");
        let failed = property_holds(&mut b, "o", "p", &serde_json::json!(2))
            .expect_err("p is 1, not 2")
            .to_string();
        assert!(failed.contains("expected 2, found 1"), "{failed}");
        assert!(failed.contains("seeded before the check"), "{failed}");
        property_holds(&mut b, "o", "p", &serde_json::json!(1)).expect("p is 1");
    }

    #[test]
    fn a_property_that_never_becomes_what_was_waited_for_fails_with_the_scene_s_log() {
        let mut b = LjosBackend::new();
        b.load(
            &[QmlFile {
                name: "Main.qml".into(),
                source: "import QtQuick\nItem { objectName: \"o\"; property int p: 1; \
                         Component.onCompleted: console.log(\"seeded before the wait\") }\n"
                    .into(),
            }],
            "Main.qml",
        )
        .expect("Main.qml loads");
        let mut w = LjosWorld::with_backend(Box::new(b));
        let failed = property_becomes(&mut w, "p".into(), "o".into(), "2".into(), 40)
            .expect_err("p stays 1");
        assert!(failed.starts_with("still, after 40 ms: "), "{failed}");
        assert!(failed.contains("expected 2, found 1"), "{failed}");
        assert!(failed.contains("seeded before the wait"), "{failed}");
        property_becomes(&mut w, "p".into(), "o".into(), "1".into(), 40).expect("p is 1");
    }

    /// A scene whose clock cannot move: `p` reads 1, and the log has a line.
    #[derive(Debug)]
    struct StoppedClock;

    impl Backend for StoppedClock {
        fn name(&self) -> &'static str {
            "stopped"
        }
        fn load(&mut self, _: &[QmlFile], _: &str) -> Result<(), BackendError> {
            Ok(())
        }
        fn set(&mut self, _: &str, _: &str, _: &Value) -> Result<(), BackendError> {
            Err(BackendError::NotImplemented("set"))
        }
        fn bind(&mut self, _: &str, _: &str, _: &str) -> Result<(), BackendError> {
            Err(BackendError::NotImplemented("bind"))
        }
        fn get(&mut self, _: &str, _: &str) -> Result<Value, BackendError> {
            Ok(serde_json::json!(1))
        }
        fn call(&mut self, _: &str, _: &str, _: &[Value]) -> Result<Value, BackendError> {
            Err(BackendError::NotImplemented("call"))
        }
        fn exists(&mut self, _: &str) -> Result<bool, BackendError> {
            Ok(true)
        }
        fn advance(&mut self, _: u64) -> Result<(), BackendError> {
            Err(BackendError::Failed("the clock stopped".into()))
        }
        fn click(&mut self, _: &str, _: &str) -> Result<(), BackendError> {
            Err(BackendError::NotImplemented("click"))
        }
        fn key(&mut self, _: &str) -> Result<(), BackendError> {
            Err(BackendError::NotImplemented("key"))
        }
        fn pointer(&mut self, _: PointerStep, _: f64, _: f64) -> Result<(), BackendError> {
            Err(BackendError::NotImplemented("pointer"))
        }
        fn a11y_tree(&mut self) -> Result<A11yNode, BackendError> {
            Err(BackendError::NotImplemented("a11y_tree"))
        }
        fn log(&mut self) -> Result<Vec<LogEntry>, BackendError> {
            Ok(vec![entry(1)])
        }
        fn grab(&mut self) -> Result<Vec<u8>, BackendError> {
            Err(BackendError::NotImplemented("grab"))
        }
    }

    /// A wait that cannot let time pass fails with why, as it was said:
    /// it did not run out, and the value it read on the way is not the
    /// cause.
    #[test]
    fn a_wait_whose_time_cannot_pass_fails_with_why_and_not_as_run_out() {
        let mut w = LjosWorld::with_backend(Box::new(StoppedClock));
        let failed = property_becomes(&mut w, "p".into(), "o".into(), "2".into(), 40)
            .expect_err("time cannot pass for p to become 2");
        assert_eq!(failed, "[stopped] FAILED: the clock stopped");
        property_becomes(&mut w, "p".into(), "o".into(), "1".into(), 40).expect("p is 1");
    }

    /// A scene on the machine's clock whose every look takes
    /// [`LOOK_TAKES_MS`], as a phone's round trip does: `p` reads 1.
    #[derive(Debug)]
    struct SlowLooks(Arc<AtomicUsize>);

    const LOOK_TAKES_MS: u64 = 60;

    impl Backend for SlowLooks {
        fn name(&self) -> &'static str {
            "slow"
        }
        fn clock_is_real(&self) -> bool {
            true
        }
        fn load(&mut self, _: &[QmlFile], _: &str) -> Result<(), BackendError> {
            Ok(())
        }
        fn set(&mut self, _: &str, _: &str, _: &Value) -> Result<(), BackendError> {
            Err(BackendError::NotImplemented("set"))
        }
        fn bind(&mut self, _: &str, _: &str, _: &str) -> Result<(), BackendError> {
            Err(BackendError::NotImplemented("bind"))
        }
        fn get(&mut self, _: &str, _: &str) -> Result<Value, BackendError> {
            self.0.fetch_add(1, Ordering::Relaxed);
            std::thread::sleep(Duration::from_millis(LOOK_TAKES_MS));
            Ok(serde_json::json!(1))
        }
        fn call(&mut self, _: &str, _: &str, _: &[Value]) -> Result<Value, BackendError> {
            Err(BackendError::NotImplemented("call"))
        }
        fn exists(&mut self, _: &str) -> Result<bool, BackendError> {
            Ok(true)
        }
        fn advance(&mut self, ms: u64) -> Result<(), BackendError> {
            std::thread::sleep(Duration::from_millis(ms));
            Ok(())
        }
        fn click(&mut self, _: &str, _: &str) -> Result<(), BackendError> {
            Err(BackendError::NotImplemented("click"))
        }
        fn key(&mut self, _: &str) -> Result<(), BackendError> {
            Err(BackendError::NotImplemented("key"))
        }
        fn pointer(&mut self, _: PointerStep, _: f64, _: f64) -> Result<(), BackendError> {
            Err(BackendError::NotImplemented("pointer"))
        }
        fn a11y_tree(&mut self) -> Result<A11yNode, BackendError> {
            Err(BackendError::NotImplemented("a11y_tree"))
        }
        fn log(&mut self) -> Result<Vec<LogEntry>, BackendError> {
            Ok(Vec::new())
        }
        fn grab(&mut self) -> Result<Vec<u8>, BackendError> {
            Err(BackendError::NotImplemented("grab"))
        }
    }

    /// On a real clock the looks' own time counts against the bound: a
    /// wait of 200 ms whose looks take 60 ms each gives up after three or
    /// so, not after the eleven its 20 ms pauses alone would allow. A busy
    /// machine only makes each look longer, and so fewer.
    #[test]
    fn a_wait_on_a_real_clock_ends_when_the_clock_says() {
        let looks = Arc::new(AtomicUsize::new(0));
        let mut w = LjosWorld::with_backend(Box::new(SlowLooks(Arc::clone(&looks))));
        let failed = property_becomes(&mut w, "p".into(), "o".into(), "2".into(), 200)
            .expect_err("p stays 1");
        assert!(failed.starts_with("still, after 200 ms: "), "{failed}");
        let looks = looks.load(Ordering::Relaxed);
        assert!(looks <= 5, "{looks} looks in 200 ms");
    }

    #[test]
    fn a_failed_property_step_shows_a_short_log_whole() {
        let log = [entry(1), entry(2)];
        assert_eq!(log_tail(&log), "; log was:\n  info: line 1\n  info: line 2");
        assert_eq!(log_tail(&[]), "");
    }

    #[test]
    fn a_failed_property_step_shows_a_long_log_s_last_lines() {
        let log: Vec<LogEntry> = (0..LOG_TAIL + 5).map(entry).collect();
        let tail = log_tail(&log);
        assert!(tail.starts_with(&format!(
            "; the log's last {LOG_TAIL} of {} lines were:",
            LOG_TAIL + 5
        )));
        assert!(!tail.contains("line 4\n"), "{tail}");
        assert!(
            tail.ends_with(&format!("info: line {}", LOG_TAIL + 4)),
            "{tail}"
        );
        assert_eq!(tail.lines().count(), LOG_TAIL + 1);
    }
}
