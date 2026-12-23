//! A worker end to end: a real thread, a real runtime, the real UI inbox.
//!
//! Each test waits for what it expects with a generous limit and says what
//! it had when the limit passed, so a failure carries its cause rather than
//! asking for a rerun.

use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use ljos_runtime::{DrainBudget, SystemClock, UiHandle, UiInbox};
use ljos_worker::{
    Api, Delivery, LogLevel, LoweredScript, Refused, Source, Worker, WorkerConfig, WorkerFault,
    WorkerId, WorkerLimits, WorkerValue,
};

const ID: WorkerId = WorkerId {
    owner: 7,
    generation: 1,
};

/// Long enough for a loaded CI machine; a test that passes does not wait it.
const PATIENCE: Duration = Duration::from_secs(10);

/// The UI's side: its inbox, and everything the worker said so far.
struct Owner {
    inbox: UiInbox<Delivery>,
    clock: SystemClock,
    got: Vec<Delivery>,
}

impl Owner {
    fn new(capacity: usize) -> (Self, UiHandle<Delivery>) {
        let (inbox, handle) = UiInbox::channel(capacity);
        let owner = Self {
            inbox,
            clock: SystemClock::new(),
            got: Vec::new(),
        };
        (owner, handle)
    }

    fn pump(&mut self) {
        let got = &mut self.got;
        let _report = self
            .inbox
            .drain(DrainBudget::UNLIMITED, &self.clock, |d| got.push(d));
    }

    /// Takes what the worker says until `done` holds of it.
    fn until(&mut self, what: &str, done: impl Fn(&[Delivery]) -> bool) {
        let give_up = Instant::now() + PATIENCE;
        loop {
            self.pump();
            if done(&self.got) {
                return;
            }
            assert!(
                Instant::now() < give_up,
                "{what}: not within {PATIENCE:?}; the worker said {:#?}",
                self.got
            );
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    fn ready(&mut self) {
        self.until("ready", |got| {
            got.iter().any(|d| matches!(d, Delivery::Ready { .. }))
        });
    }

    fn replies(&self) -> Vec<WorkerValue> {
        replies(&self.got)
    }

    fn warnings(&self) -> Vec<String> {
        self.got
            .iter()
            .filter_map(|d| match d {
                Delivery::Warning { text, .. } => Some(text.clone()),
                _ => None,
            })
            .collect()
    }

    fn faults(&self) -> Vec<WorkerFault> {
        self.got
            .iter()
            .filter_map(|d| match d {
                Delivery::Fault { fault, .. } => Some(fault.clone()),
                _ => None,
            })
            .collect()
    }
}

fn replies(got: &[Delivery]) -> Vec<WorkerValue> {
    got.iter()
        .filter_map(|d| match d {
            Delivery::Reply { value, .. } => Some(value.clone()),
            _ => None,
        })
        .collect()
}

fn count_replies(got: &[Delivery]) -> usize {
    got.iter()
        .filter(|d| matches!(d, Delivery::Reply { .. }))
        .count()
}

fn script(name: &str, text: &str) -> Source {
    Source::Text {
        name: name.to_owned(),
        text: text.to_owned(),
    }
}

fn start(ui: UiHandle<Delivery>, source: Source, config: WorkerConfig) -> Worker {
    Worker::spawn(config, source, ID, ui, |d| d).expect("a worker's thread")
}

fn s(text: &str) -> WorkerValue {
    WorkerValue::String(text.to_owned())
}

fn n(number: f64) -> WorkerValue {
    WorkerValue::Number(number)
}

fn object(fields: &[(&str, WorkerValue)]) -> WorkerValue {
    WorkerValue::Object(
        fields
            .iter()
            .map(|(k, v)| ((*k).to_owned(), v.clone()))
            .collect(),
    )
}

/// Waits until `worker` is inside a message.
fn running(worker: &Worker) {
    let give_up = Instant::now() + PATIENCE;
    while !worker.stats().running {
        assert!(Instant::now() < give_up, "the worker never ran the message");
        std::thread::sleep(Duration::from_millis(1));
    }
}

/// A directory of its own under the temporary directory, for files a test
/// writes.
fn scratch(name: &str) -> PathBuf {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("ljos-worker-{}-{name}-{n}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("a scratch directory");
    dir
}

const ECHO: &str = "WorkerScript.onMessage = function (m) { WorkerScript.sendMessage(m) }";

#[test]
fn a_value_sent_comes_back_the_same() {
    let (mut owner, ui) = Owner::new(64);
    let worker = start(ui, script("echo.js", ECHO), WorkerConfig::default());
    let sent = vec![
        WorkerValue::Undefined,
        WorkerValue::Null,
        WorkerValue::Bool(true),
        n(1.5),
        n(-3.0),
        s("text with ünïcode"),
        WorkerValue::Date(1_700_000_000_000.0),
        WorkerValue::RegExp {
            source: "a+b".to_owned(),
            flags: "gi".to_owned(),
        },
        WorkerValue::Array(vec![n(1.0), WorkerValue::Undefined, s("x")]),
        object(&[
            ("b", n(1.0)),
            (
                "a",
                WorkerValue::Array(vec![object(&[("deep", WorkerValue::Null)])]),
            ),
        ]),
    ];
    for value in &sent {
        worker.send(value.clone()).expect("room in the inbox");
    }
    let want = sent.len();
    owner.until("every value back", |got| count_replies(got) == want);
    assert_eq!(owner.replies(), sent);
    assert!(owner.warnings().is_empty(), "{:?}", owner.warnings());
}

#[test]
fn a_value_the_script_makes_is_copied_by_qts_rules() {
    let (mut owner, ui) = Owner::new(64);
    let worker = start(
        ui,
        script(
            "describe.js",
            "WorkerScript.onMessage = function (m) { WorkerScript.sendMessage(eval('(' + m + ')')) }",
        ),
        WorkerConfig::default(),
    );
    let cases: Vec<(&str, WorkerValue)> = vec![
        ("undefined", WorkerValue::Undefined),
        ("null", WorkerValue::Null),
        ("1", n(1.0)),
        ("0.5", n(0.5)),
        ("'x'", s("x")),
        (
            "[1, , 3]",
            WorkerValue::Array(vec![n(1.0), WorkerValue::Undefined, n(3.0)]),
        ),
        // Index keys first, then the rest in the order they were made.
        (
            "{b: 1, a: 2, 1: 3}",
            object(&[("1", n(3.0)), ("b", n(1.0)), ("a", n(2.0))]),
        ),
        ("new Date(5)", WorkerValue::Date(5.0)),
        (
            "/a+/gi",
            WorkerValue::RegExp {
                source: "a+".to_owned(),
                flags: "gi".to_owned(),
            },
        ),
        ("new Map([[1, 2]])", object(&[])),
        ("new Set([1])", object(&[])),
        ("function () {}", WorkerValue::Undefined),
        ("Symbol('s')", WorkerValue::Undefined),
        ("10n", WorkerValue::Undefined),
        ("new Number(3)", object(&[])),
        ("new String('ab')", object(&[])),
        ("new Boolean(true)", object(&[])),
        (
            "Object.defineProperty({}, 'hidden', {value: 1, enumerable: false})",
            object(&[("hidden", n(1.0))]),
        ),
        ("{get g() { return 7 }}", object(&[("g", n(7.0))])),
        (
            "new Uint8Array([4, 5])",
            object(&[("0", n(4.0)), ("1", n(5.0))]),
        ),
        (
            "{f: function () {}, y: 2}",
            object(&[("f", WorkerValue::Undefined), ("y", n(2.0))]),
        ),
        (
            "(function () { var o = {}; return [o, o] })()",
            WorkerValue::Array(vec![object(&[]), object(&[])]),
        ),
    ];
    for (expression, _) in &cases {
        worker.send(s(expression)).expect("room in the inbox");
    }
    let want = cases.len();
    owner.until("every copy", |got| count_replies(got) == want);
    for ((expression, expected), got) in cases.iter().zip(owner.replies()) {
        assert_eq!(&got, expected, "{expression}");
    }

    // Kept apart: NaN is not equal to itself, and -0 equals 0.
    worker.send(s("[NaN, -0]")).expect("room in the inbox");
    owner.until("NaN and -0", |got| count_replies(got) == want + 1);
    let reply = owner.replies().pop().expect("a reply");
    let WorkerValue::Array(items) = &reply else {
        panic!("not an array");
    };
    assert!(matches!(items[0], WorkerValue::Number(x) if x.is_nan()));
    assert!(matches!(items[1], WorkerValue::Number(x) if x == 0.0 && x.is_sign_negative()));
}

#[test]
fn a_value_that_cannot_be_copied_is_a_warning_and_the_worker_goes_on() {
    let (mut owner, ui) = Owner::new(64);
    let text = "WorkerScript.onMessage = function (m) {
    if (m === 'cycle') { var a = {}; a.self = a; WorkerScript.sendMessage(a) }
    else if (m === 'deep') { var d = {}; for (var i = 0; i < 600; i++) d = {d: d}; WorkerScript.sendMessage(d) }
    else if (m === 'getter') WorkerScript.sendMessage({get bad() { throw new Error('read me not') }})
    else WorkerScript.sendMessage(m)
}";
    let worker = start(ui, script("bad.js", text), WorkerConfig::default());
    for m in ["cycle", "deep", "getter", "after"] {
        worker.send(s(m)).expect("room in the inbox");
    }
    owner.until("the answer after", |got| count_replies(got) == 1);
    owner.until("three warnings", |got| {
        got.iter()
            .filter(|d| matches!(d, Delivery::Warning { .. }))
            .count()
            == 3
    });
    assert_eq!(owner.replies(), vec![s("after")]);
    let warnings = owner.warnings();
    assert!(warnings[0].contains("holds itself"), "{warnings:?}");
    assert!(warnings[1].contains("deeper than 512"), "{warnings:?}");
    assert!(warnings[2].contains("read me not"), "{warnings:?}");
    assert!(
        warnings.iter().all(|w| w.starts_with("bad.js")),
        "{warnings:?}"
    );
}

#[test]
fn answers_come_back_in_the_order_sent() {
    // Refusals, wakes, faults and the heap are counted only while observed.
    let _observed = ljos_runtime::observe::enable();
    let (mut owner, ui) = Owner::new(512);
    let worker = start(ui, script("echo.js", ECHO), WorkerConfig::default());
    for i in 0..200 {
        worker.send(n(f64::from(i))).expect("room in the inbox");
    }
    owner.until("every answer", |got| count_replies(got) == 200);
    let want: Vec<_> = (0..200).map(|i| n(f64::from(i))).collect();
    assert_eq!(owner.replies(), want);
    let stats = worker.stats();
    assert_eq!(stats.sent, 200);
    assert_eq!(stats.refused, 0);
}

#[test]
fn an_exception_is_a_warning_and_the_next_message_is_answered() {
    // Refusals, wakes, faults and the heap are counted only while observed.
    let _observed = ljos_runtime::observe::enable();
    let (mut owner, ui) = Owner::new(64);
    let text = "WorkerScript.onMessage = function (message) {
    if (message === \"boom\") throw new Error(\"boom\")
    WorkerScript.sendMessage(\"ok \" + message)
}";
    let worker = start(ui, script("throws.js", text), WorkerConfig::default());
    worker.send(s("boom")).expect("room");
    worker.send(s("after")).expect("room");
    owner.until("the answer after", |got| count_replies(got) == 1);
    assert_eq!(owner.replies(), vec![s("ok after")]);
    assert_eq!(
        owner.warnings(),
        vec!["throws.js:2: Error: boom".to_owned()]
    );
    assert!(owner.faults().is_empty());
    assert_eq!(worker.stats().faults, 0);
}

#[test]
fn a_script_with_a_syntax_error_warns_is_ready_and_answers_nothing() {
    let (mut owner, ui) = Owner::new(64);
    let text = "var x = (1\nWorkerScript.onMessage = function (m) { WorkerScript.sendMessage('answered') }";
    let worker = start(ui, script("broken.js", text), WorkerConfig::default());
    owner.ready();
    worker
        .send(s("hello"))
        .expect("a ready worker takes messages");
    owner.until("the message taken", |_| worker.stats().drained == 1);
    std::thread::sleep(Duration::from_millis(100));
    owner.pump();
    let warnings = owner.warnings();
    assert_eq!(warnings.len(), 1, "{warnings:?}");
    assert!(warnings[0].starts_with("broken.js:2:"), "{warnings:?}");
    assert!(warnings[0].contains("SyntaxError"), "{warnings:?}");
    assert!(owner.replies().is_empty());
}

#[test]
fn a_missing_file_warns_and_the_worker_is_ready() {
    let (mut owner, ui) = Owner::new(64);
    let missing = scratch("missing").join("missing.js");
    let _worker = start(ui, Source::File(missing), WorkerConfig::default());
    owner.ready();
    let warnings = owner.warnings();
    assert_eq!(warnings.len(), 1, "{warnings:?}");
    assert!(warnings[0].contains("missing.js"), "{warnings:?}");
}

#[test]
fn running_out_of_heap_is_a_fault_and_the_worker_answers_the_next_message() {
    // Refusals, wakes, faults and the heap are counted only while observed.
    let _observed = ljos_runtime::observe::enable();
    let (mut owner, ui) = Owner::new(64);
    let text = "WorkerScript.onMessage = function (m) {
    if (m === 'hog') { var a = []; while (true) a.push(new Array(100000).fill(m)) }
    WorkerScript.sendMessage('ok ' + m)
}";
    let config = WorkerConfig {
        limits: WorkerLimits {
            memory_limit: Some(32 * 1024 * 1024),
            ..WorkerLimits::default()
        },
        ..WorkerConfig::default()
    };
    let worker = start(ui, script("hog.js", text), config);
    worker.send(s("hog")).expect("room");
    worker.send(s("after")).expect("room");
    owner.until("the answer after", |got| count_replies(got) == 1);
    assert_eq!(owner.replies(), vec![s("ok after")]);
    let faults = owner.faults();
    assert_eq!(faults.len(), 1, "{faults:?}");
    assert_eq!(faults[0].kind(), "JsOutOfMemory");
    assert_eq!(faults[0].label(), "hog.js");
    assert_eq!(worker.stats().faults, 1);
}

#[test]
fn a_message_past_the_time_limit_is_interrupted_and_the_next_is_answered() {
    let (mut owner, ui) = Owner::new(64);
    let text = "WorkerScript.onMessage = function (m) {
    if (m === 'spin') while (true) {}
    WorkerScript.sendMessage('ok ' + m)
}";
    let config = WorkerConfig {
        limits: WorkerLimits {
            deadline: Some(Duration::from_millis(100)),
            ..WorkerLimits::default()
        },
        ..WorkerConfig::default()
    };
    let worker = start(ui, script("spin.js", text), config);
    worker.send(s("spin")).expect("room");
    worker.send(s("after")).expect("room");
    owner.until("the answer after", |got| count_replies(got) == 1);
    assert_eq!(owner.replies(), vec![s("ok after")]);
    let faults = owner.faults();
    assert_eq!(faults.len(), 1, "{faults:?}");
    assert_eq!(faults[0].kind(), "JsInterrupted");
    assert!(owner.warnings().is_empty(), "{:?}", owner.warnings());
}

#[test]
fn dropping_a_worker_stops_a_script_that_never_returns() {
    let (mut owner, ui) = Owner::new(64);
    let worker = start(
        ui,
        script(
            "forever.js",
            "WorkerScript.onMessage = function () { while (true) {} }",
        ),
        WorkerConfig::default(),
    );
    let probe = worker.probe();
    worker.send(s("go")).expect("room");
    running(&worker);
    let began = Instant::now();
    drop(worker);
    let took = began.elapsed();
    assert!(took < Duration::from_secs(2), "the drop took {took:?}");
    assert!(!probe.stats().alive);
    owner.pump();
    // A stopped worker says nothing more than that it ended.
    assert!(owner.replies().is_empty());
    assert!(owner.warnings().is_empty(), "{:?}", owner.warnings());
    assert!(owner.faults().is_empty(), "{:?}", owner.faults());
}

#[test]
fn a_retired_worker_cuts_what_runs_and_answers_what_was_queued() {
    let (mut owner, ui) = Owner::new(64);
    let text = "WorkerScript.onMessage = function (m) {
    if (m === 'spin') while (true) {}
    WorkerScript.sendMessage('old ' + m)
}";
    let worker = start(ui, script("old.js", text), WorkerConfig::default());
    worker.send(s("spin")).expect("room");
    running(&worker);
    worker.send(s("a")).expect("room");
    worker.send(s("b")).expect("room");
    let retired = worker.retire();
    owner.until("the worker ended", |got| {
        got.iter().any(|d| matches!(d, Delivery::Ended { .. }))
    });
    assert_eq!(owner.replies(), vec![s("old a"), s("old b")]);
    assert!(owner.warnings().is_empty(), "{:?}", owner.warnings());
    assert!(owner.faults().is_empty(), "{:?}", owner.faults());
    let give_up = Instant::now() + PATIENCE;
    while !retired.is_finished() {
        assert!(
            Instant::now() < give_up,
            "the retired worker's thread never ended"
        );
        std::thread::sleep(Duration::from_millis(1));
    }
}

#[test]
fn a_worker_retired_with_grace_answers_what_runs_and_cuts_what_outlasts_it() {
    let (mut owner, ui) = Owner::new(64);
    let text = "WorkerScript.onMessage = function (m) {
    if (m === 'spin') while (true) {}
    var end = Date.now() + 50
    while (Date.now() < end) {}
    WorkerScript.sendMessage('old ' + m)
}";
    let worker = start(ui, script("old.js", text), WorkerConfig::default());
    worker.send(s("slow")).expect("room");
    running(&worker);
    worker.send(s("spin")).expect("room");
    // Retired while "slow" runs: a plain retirement would cut its answer.
    let retired = worker.retire_within(Duration::from_millis(200));
    owner.until("the worker ended", |got| {
        got.iter().any(|d| matches!(d, Delivery::Ended { .. }))
    });
    assert_eq!(owner.replies(), vec![s("old slow")]);
    assert!(owner.warnings().is_empty(), "{:?}", owner.warnings());
    assert!(owner.faults().is_empty(), "{:?}", owner.faults());
    let give_up = Instant::now() + PATIENCE;
    while !retired.is_finished() {
        assert!(
            Instant::now() < give_up,
            "the retired worker's thread never ended"
        );
        std::thread::sleep(Duration::from_millis(1));
    }
}

#[test]
fn a_panic_ends_the_worker_and_what_is_sent_after_is_refused() {
    // Refusals, wakes, faults and the heap are counted only while observed.
    let _observed = ljos_runtime::observe::enable();
    let (mut owner, ui) = Owner::new(64);
    let worker = start(ui, script("echo.js", ECHO), WorkerConfig::default());
    owner.ready();
    worker.panic("boom").expect("room");
    owner.until("the worker ended", |got| {
        got.iter().any(|d| matches!(d, Delivery::Ended { .. }))
    });
    let faults = owner.faults();
    assert_eq!(faults.len(), 1, "{faults:?}");
    assert_eq!(faults[0].kind(), "Panic");
    assert!(faults[0].to_string().contains("boom"));
    assert_eq!(worker.send(s("after")), Err(Refused::Stopped));
    let stats = worker.stats();
    assert!(!stats.alive && !stats.ready);
    assert_eq!(stats.faults, 1);
}

#[test]
fn a_full_inbox_refuses_and_says_so_once() {
    // Refusals, wakes, faults and the heap are counted only while observed.
    let _observed = ljos_runtime::observe::enable();
    // The UI inbox holds one delivery, and `Ready` fills it: the worker's
    // answer to the first message waits for room the owner does not make
    // until every message is sent, so the worker takes nothing meanwhile.
    let (mut owner, ui) = Owner::new(1);
    let worker = start(ui, script("echo.js", ECHO), WorkerConfig::default());
    worker.send(s("wait")).expect("room");
    running(&worker);
    let mut refused = Vec::new();
    for i in 0..300 {
        if let Err(why) = worker.send(n(f64::from(i))) {
            refused.push(why);
        }
    }
    assert_eq!(refused.len(), 44);
    assert_eq!(
        refused[0],
        Refused::Full {
            capacity: 256,
            first: true
        }
    );
    assert!(refused[1..].iter().all(|r| *r
        == Refused::Full {
            capacity: 256,
            first: false
        }));
    owner.until("every message taken answered", |got| {
        count_replies(got) == 257
    });
    let stats = worker.stats();
    assert_eq!((stats.sent, stats.refused), (257, 44));
}

#[test]
fn a_flood_of_answers_through_a_small_ui_inbox_arrives_in_order() {
    // The UI inbox holds 4: the worker waits for room again and again.
    let (mut owner, ui) = Owner::new(4);
    let worker = start(ui, script("echo.js", ECHO), WorkerConfig::default());
    let mut next = 0u32;
    let give_up = Instant::now() + PATIENCE;
    while next < 1000 {
        match worker.send(n(f64::from(next))) {
            Ok(()) => next += 1,
            Err(Refused::Full { .. }) => owner.pump(),
            Err(Refused::Stopped) => panic!("the worker stopped"),
        }
        assert!(Instant::now() < give_up, "sent {next} of 1000");
    }
    owner.until("every answer", |got| count_replies(got) == 1000);
    let want: Vec<_> = (0..1000).map(|i| n(f64::from(i))).collect();
    assert_eq!(owner.replies(), want);
}

#[test]
fn dropping_a_worker_that_waits_for_room_in_the_ui_inbox_does_not_hang() {
    // Never drained: `Ready` fills it, and the first answer waits.
    let (_owner, ui) = Owner::new(1);
    let worker = start(ui, script("echo.js", ECHO), WorkerConfig::default());
    worker.send(s("one")).expect("room");
    let give_up = Instant::now() + PATIENCE;
    while worker.stats().drained == 0 {
        assert!(
            Instant::now() < give_up,
            "the worker never took the message"
        );
        std::thread::sleep(Duration::from_millis(1));
    }
    std::thread::sleep(Duration::from_millis(50));
    let began = Instant::now();
    drop(worker);
    let took = began.elapsed();
    assert!(took < Duration::from_secs(2), "the drop took {took:?}");
}

#[cfg(target_os = "linux")]
#[test]
fn an_idle_worker_thread_does_not_wake() {
    // Refusals, wakes, faults and the heap are counted only while observed.
    let _observed = ljos_runtime::observe::enable();
    let (mut owner, ui) = Owner::new(64);
    let worker = start(ui, script("echo.js", ECHO), WorkerConfig::default());
    worker.send(s("one")).expect("room");
    owner.until("the answer", |got| count_replies(got) == 1);
    asleep(worker.thread_name());
    let before = switches_of(worker.thread_name());
    let wakes = worker.stats().wakes;
    std::thread::sleep(Duration::from_millis(300));
    let after = switches_of(worker.thread_name());
    assert_eq!(before, after, "the idle worker's thread was switched in");
    assert_eq!(worker.stats().wakes, wakes);
}

/// Waits until the thread named `name` sleeps: an idle worker sleeps only
/// in its inbox's `recv`, after the idle work is done. Its state in `stat`
/// says so a moment before it leaves its processor, which is the switch
/// that has to be counted by then; `syscall` says `running` until it has.
#[cfg(target_os = "linux")]
fn asleep(name: &str) {
    let comm: String = name.chars().take(15).collect();
    let give_up = Instant::now() + PATIENCE;
    loop {
        let state = std::fs::read_dir("/proc/self/task")
            .expect("/proc/self/task")
            .filter_map(|task| {
                let path = task.ok()?.path();
                let found = std::fs::read_to_string(path.join("comm")).ok()?;
                (found.trim() == comm)
                    .then(|| std::fs::read_to_string(path.join("syscall")).ok())?
            })
            .next()
            .unwrap_or_else(|| panic!("no thread named {comm}"));
        if state.trim_end() != "running" {
            return;
        }
        assert!(Instant::now() < give_up, "{comm} never slept");
        std::thread::sleep(Duration::from_millis(1));
    }
}

/// The context switches of the thread named `name`, as the kernel counts
/// them (its `comm` is cut to 15 bytes).
#[cfg(target_os = "linux")]
fn switches_of(name: &str) -> u64 {
    let comm: String = name.chars().take(15).collect();
    for task in std::fs::read_dir("/proc/self/task").expect("/proc/self/task") {
        let task = task.expect("a thread");
        let read = |file: &str| std::fs::read_to_string(task.path().join(file));
        let (Ok(found), Ok(status)) = (read("comm"), read("status")) else {
            continue;
        };
        if found.trim() != comm {
            continue;
        }
        return status
            .lines()
            .filter_map(|l| {
                l.strip_prefix("voluntary_ctxt_switches:")
                    .or_else(|| l.strip_prefix("nonvoluntary_ctxt_switches:"))
            })
            .filter_map(|v| v.trim().parse::<u64>().ok())
            .sum();
    }
    panic!("no thread named {comm}");
}

#[test]
fn an_mjs_source_is_a_module_that_imports_the_file_beside_it() {
    let (mut owner, ui) = Owner::new(64);
    let dir = scratch("module");
    std::fs::write(
        dir.join("helper.mjs"),
        "export function twice(x) { return x * 2 }",
    )
    .expect("helper.mjs");
    std::fs::write(
        dir.join("doubler.mjs"),
        "import { twice } from \"./helper.mjs\"\n\
         WorkerScript.onMessage = function (message) { WorkerScript.sendMessage(twice(message)) }",
    )
    .expect("doubler.mjs");
    let worker = start(
        ui,
        Source::File(dir.join("doubler.mjs")),
        WorkerConfig::default(),
    );
    worker.send(n(21.0)).expect("room");
    owner.until("the answer", |got| count_replies(got) == 1);
    assert_eq!(owner.replies(), vec![n(42.0)]);
    assert!(owner.warnings().is_empty(), "{:?}", owner.warnings());
}

#[test]
fn a_module_worker_posts_what_on_message_returns() {
    let (mut owner, ui) = Owner::new(64);
    let dir = scratch("api");
    let text = "export function onMessage(m) {
    if (m === 'later') return Promise.resolve('settled ' + m)
    if (m === 'quiet') return undefined
    postMessage('posted ' + m)
    return 'returned ' + m
}";
    let config = WorkerConfig {
        api: Api::Module,
        ..WorkerConfig::default()
    };
    let name = dir.join("worker.mjs").to_string_lossy().into_owned();
    let worker = start(ui, script(&name, text), config);
    for m in ["now", "quiet", "later"] {
        worker.send(s(m)).expect("room");
    }
    owner.until("three answers", |got| count_replies(got) == 3);
    assert_eq!(
        owner.replies(),
        vec![s("posted now"), s("returned now"), s("settled later")]
    );
    assert!(owner.warnings().is_empty(), "{:?}", owner.warnings());
}

/// A module as the compiler ships it: a function of its URL and what it
/// imports, that gives back what it exports.
fn lowered(key: &str, body: &str, exports: &[&str], imports: &[&str]) -> LoweredScript {
    let members: Vec<String> = exports
        .iter()
        .map(|name| format!("get {name}() {{ return {name}; }}"))
        .collect();
    LoweredScript {
        key: key.to_owned(),
        name: format!("file:///app/{key}"),
        source: format!(
            "(function (__ljos_url, __ljos_imports) {{\"use strict\";{body}\n;return {{ {} }};\n}})",
            members.join(", ")
        ),
        imports: imports.iter().map(|k| (*k).to_owned()).collect(),
    }
}

#[test]
fn a_shipped_module_imports_what_was_shipped_with_it_and_answers() {
    let (mut owner, ui) = Owner::new(64);
    let maths = lowered(
        "maths.lts",
        "function square(n) { return n * n }",
        &["square"],
        &[],
    );
    let squares = lowered(
        "squares.lts",
        "const { square } = __ljos_imports[0];\nfunction onMessage(n) {\n  if (n < 0) throw new RangeError('no negative numbers')\n  postMessage('squaring')\n  return square(n)\n}",
        &["onMessage"],
        &["maths.lts"],
    );
    let source = Source::Lowered {
        entry: "squares.lts".to_owned(),
        scripts: vec![squares, maths],
    };
    let config = WorkerConfig {
        api: Api::Module,
        ..WorkerConfig::default()
    };
    let worker = start(ui, source, config);
    worker.send(n(-1.0)).expect("room");
    worker.send(n(7.0)).expect("room");
    owner.until("two answers", |got| count_replies(got) == 2);
    assert_eq!(owner.replies(), vec![s("squaring"), n(49.0)]);
    // The line is the module's own: the wrapper keeps its lines.
    assert_eq!(
        owner.warnings(),
        vec!["file:///app/squares.lts:3: RangeError: no negative numbers".to_owned()]
    );
}

/// [`lowered`] for a module that awaits at its top level, as the compiler
/// ships one: an `async` function.
fn lowered_async(key: &str, body: &str, exports: &[&str], imports: &[&str]) -> LoweredScript {
    let mut script = lowered(key, body, exports, imports);
    script.source = script.source.replacen("(function", "(async function", 1);
    script
}

#[test]
fn a_shipped_module_that_awaits_answers_once_its_imports_are_done() {
    let (mut owner, ui) = Owner::new(64);
    let maths = lowered_async(
        "maths.lts",
        "const factor = await Promise.resolve(3);\nfunction times(n) { return n * factor }",
        &["times"],
        &[],
    );
    let entry = lowered_async(
        "entry.lts",
        "const { times } = __ljos_imports[0];\nconst here = await Promise.resolve(__ljos_url);\nfunction onMessage(n) { return `${times(n)} ${here}` }",
        &["onMessage"],
        &["maths.lts"],
    );
    let source = Source::Lowered {
        entry: "entry.lts".to_owned(),
        scripts: vec![entry, maths],
    };
    let config = WorkerConfig {
        api: Api::Module,
        ..WorkerConfig::default()
    };
    let worker = start(ui, source, config);
    worker.send(n(7.0)).expect("room");
    owner.until("an answer", |got| count_replies(got) == 1);
    assert_eq!(owner.replies(), vec![s("21 file:///app/entry.lts")]);
    assert!(owner.warnings().is_empty(), "{:?}", owner.warnings());
}

#[test]
fn a_shipped_module_whose_top_level_throws_after_an_await_warns() {
    let (mut owner, ui) = Owner::new(64);
    let entry = lowered_async(
        "broken.lts",
        "await 0;\nthrow new Error('no answer');\nfunction onMessage(n) { return n }",
        &["onMessage"],
        &[],
    );
    let source = Source::Lowered {
        entry: "broken.lts".to_owned(),
        scripts: vec![entry],
    };
    let config = WorkerConfig {
        api: Api::Module,
        ..WorkerConfig::default()
    };
    let _worker = start(ui, source, config);
    owner.until("the warning", |got| {
        got.iter().any(|d| matches!(d, Delivery::Warning { .. }))
    });
    assert!(
        owner.warnings()[0].contains("no answer"),
        "{:?}",
        owner.warnings()
    );
}

#[test]
fn a_shipped_module_missing_an_import_warns_and_answers_nothing() {
    let (mut owner, ui) = Owner::new(64);
    let alone = lowered(
        "alone.lts",
        "const { square } = __ljos_imports[0];\nfunction onMessage(n) { return square(n) }",
        &["onMessage"],
        &["maths.lts"],
    );
    let source = Source::Lowered {
        entry: "alone.lts".to_owned(),
        scripts: vec![alone],
    };
    let config = WorkerConfig {
        api: Api::Module,
        ..WorkerConfig::default()
    };
    let worker = start(ui, source, config);
    owner.until("the warning", |got| {
        got.iter().any(|d| matches!(d, Delivery::Warning { .. }))
    });
    worker.send(n(2.0)).expect("room");
    assert!(
        owner.warnings()[0].contains("maths.lts was not shipped"),
        "{:?}",
        owner.warnings()
    );
}

#[test]
fn a_module_two_shipped_modules_import_is_made_once() {
    // Left and right both import base: base is made once and both are
    // given that one, as an ECMAScript module is.
    let (mut owner, ui) = Owner::new(64);
    let base = lowered(
        "base.lts",
        "globalThis.made = (globalThis.made ?? 0) + 1;\nconst shared = {}",
        &["shared"],
        &[],
    );
    let left = lowered(
        "left.lts",
        "const { shared } = __ljos_imports[0]",
        &["shared"],
        &["base.lts"],
    );
    let right = lowered(
        "right.lts",
        "const { shared } = __ljos_imports[0]",
        &["shared"],
        &["base.lts"],
    );
    let entry = lowered(
        "entry.lts",
        "const [left, right] = __ljos_imports;\nfunction onMessage() {\n  return `${globalThis.made} ${left.shared === right.shared}`\n}",
        &["onMessage"],
        &["left.lts", "right.lts"],
    );
    let source = Source::Lowered {
        entry: "entry.lts".to_owned(),
        scripts: vec![entry, left, right, base],
    };
    let config = WorkerConfig {
        api: Api::Module,
        ..WorkerConfig::default()
    };
    let worker = start(ui, source, config);
    worker.send(n(1.0)).expect("room");
    owner.until("an answer", |got| count_replies(got) == 1);
    assert_eq!(owner.replies(), vec![s("1 true")]);
    assert_eq!(owner.warnings(), Vec::<String>::new());
}

#[test]
fn shipped_modules_whose_imports_go_round_are_warned_of() {
    // The compiler refuses such imports; a list made by hand still ends.
    let (mut owner, ui) = Owner::new(64);
    let first = lowered(
        "first.lts",
        "const { second } = __ljos_imports[0];\nfunction onMessage(n) { return n }",
        &["onMessage"],
        &["second.lts"],
    );
    let second = lowered(
        "second.lts",
        "function second() { return 2 }",
        &["second"],
        &["first.lts"],
    );
    let source = Source::Lowered {
        entry: "first.lts".to_owned(),
        scripts: vec![first, second],
    };
    let config = WorkerConfig {
        api: Api::Module,
        ..WorkerConfig::default()
    };
    let worker = start(ui, source, config);
    owner.until("the warning", |got| {
        got.iter().any(|d| matches!(d, Delivery::Warning { .. }))
    });
    assert_eq!(
        owner.warnings(),
        vec![
            "file:///app/first.lts: its imports go round: first.lts -> second.lts -> first.lts"
                .to_owned()
        ]
    );
    drop(worker);
}

#[test]
fn a_shipped_module_that_names_a_qt_maker_still_answers() {
    // The compiler opens a module that writes `resolvedUrl` anywhere, a
    // string included, with the line that asks for the file's `Qt`. A
    // worker has no `Qt` (the checker holds the module to that), so the
    // line gives nothing rather than stopping the module.
    let (mut owner, ui) = Owner::new(64);
    let named = lowered(
        "named.lts",
        "const Qt = globalThis.__ljos_qt(__ljos_url);function onMessage(n) { return `resolvedUrl ${n}` }",
        &["onMessage"],
        &[],
    );
    let source = Source::Lowered {
        entry: "named.lts".to_owned(),
        scripts: vec![named],
    };
    let config = WorkerConfig {
        api: Api::Module,
        ..WorkerConfig::default()
    };
    let worker = start(ui, source, config);
    worker.send(n(3.0)).expect("room");
    owner.until("an answer", |got| count_replies(got) == 1);
    assert_eq!(owner.replies(), vec![s("resolvedUrl 3")]);
    assert_eq!(owner.warnings(), Vec::<String>::new());
}

#[test]
fn the_script_logs_through_its_owner() {
    let (mut owner, ui) = Owner::new(64);
    let text =
        "WorkerScript.onMessage = function (m) { console.log('got', m); console.warn('careful') }";
    let worker = start(ui, script("logs.js", text), WorkerConfig::default());
    worker.send(n(1.0)).expect("room");
    owner.until("two lines", |got| {
        got.iter()
            .filter(|d| matches!(d, Delivery::Log { .. }))
            .count()
            == 2
    });
    let lines: Vec<_> = owner
        .got
        .iter()
        .filter_map(|d| match d {
            Delivery::Log { level, text, .. } => Some((*level, text.clone())),
            _ => None,
        })
        .collect();
    assert_eq!(
        lines,
        vec![
            (LogLevel::Debug, "got 1".to_owned()),
            (LogLevel::Warning, "careful".to_owned())
        ]
    );
}

#[test]
fn the_heap_is_measured_once_the_worker_is_idle() {
    // Refusals, wakes, faults and the heap are counted only while observed.
    let _observed = ljos_runtime::observe::enable();
    let (mut owner, ui) = Owner::new(64);
    let worker = start(ui, script("echo.js", ECHO), WorkerConfig::default());
    let probe = worker.probe();
    assert_eq!(probe.thread_name(), worker.thread_name());
    assert!(worker.thread_name().starts_with("ljos-worker-"));
    worker.send(s("one")).expect("room");
    owner.until("the answer", |got| count_replies(got) == 1);
    // The answer can come before the worker has left the message: one
    // reading has to show it measured and out of it.
    let give_up = Instant::now() + PATIENCE;
    let stats = loop {
        let stats = probe.stats();
        if stats.heap_bytes != 0 && !stats.running {
            break stats;
        }
        assert!(
            Instant::now() < give_up,
            "the heap was never measured with the message done: {stats:?}"
        );
        std::thread::sleep(Duration::from_millis(1));
    };
    assert_eq!(stats.capacity, 256);
    assert_eq!(stats.depth, 0);
    assert!(stats.ready && stats.alive && !stats.running);
    assert!(owner.got.iter().all(|d| d.id() == ID));
}

fn with_deadline(deadline: Duration) -> WorkerConfig {
    WorkerConfig {
        limits: WorkerLimits {
            deadline: Some(deadline),
            ..WorkerLimits::default()
        },
        ..WorkerConfig::default()
    }
}

#[test]
fn an_array_longer_than_the_heap_holds_is_refused_not_copied() {
    // A sparse array costs the script's heap nothing for its holes, but a
    // copy would hold every one of them: 4 Mi of them is 128 MiB.
    let (mut owner, ui) = Owner::new(64);
    let text = "WorkerScript.onMessage = function (m) {
    if (m === 'sparse') { var a = []; a.length = 4194304; WorkerScript.sendMessage(a) }
    else WorkerScript.sendMessage(m)
}";
    let config = WorkerConfig {
        limits: WorkerLimits {
            memory_limit: Some(32 * 1024 * 1024),
            ..WorkerLimits::default()
        },
        ..WorkerConfig::default()
    };
    let worker = start(ui, script("sparse.js", text), config);
    worker.send(s("sparse")).expect("room");
    worker.send(s("after")).expect("room");
    owner.until("the answer after", |got| {
        replies(got).iter().any(|r| *r == s("after"))
    });
    let replies = owner.replies();
    // Not printed whole: the copy, if made, has four million items.
    assert_eq!(replies.len(), 1, "{} replies", replies.len());
    let warnings = owner.warnings();
    assert_eq!(warnings.len(), 1, "{warnings:?}");
    assert!(warnings[0].starts_with("sparse.js: "), "{warnings:?}");
    assert!(warnings[0].contains("larger than"), "{warnings:?}");
}

#[test]
fn a_time_limit_too_far_off_to_reach_is_no_limit() {
    let (mut owner, ui) = Owner::new(64);
    let worker = start(ui, script("echo.js", ECHO), with_deadline(Duration::MAX));
    worker.send(s("one")).expect("room");
    owner.until("the answer", |got| count_replies(got) == 1);
    assert_eq!(owner.replies(), vec![s("one")]);
    assert!(owner.faults().is_empty(), "{:?}", owner.faults());
}

#[test]
fn an_async_handler_past_the_time_limit_is_one_fault_and_no_warning() {
    let (mut owner, ui) = Owner::new(64);
    let text = "export async function onMessage(m) {
    if (m === 'spin') { await null; while (true) {} }
    return 'ok ' + m
}";
    let config = WorkerConfig {
        api: Api::Module,
        ..with_deadline(Duration::from_millis(100))
    };
    let dir = scratch("async-spin");
    let name = dir.join("spin.mjs").to_string_lossy().into_owned();
    let worker = start(ui, script(&name, text), config);
    worker.send(s("spin")).expect("room");
    worker.send(s("after")).expect("room");
    owner.until("the answer after", |got| count_replies(got) == 1);
    assert_eq!(owner.replies(), vec![s("ok after")]);
    let faults = owner.faults();
    assert_eq!(faults.len(), 1, "{faults:?}");
    assert_eq!(faults[0].kind(), "JsInterrupted");
    assert!(owner.warnings().is_empty(), "{:?}", owner.warnings());
}

#[test]
fn a_getter_past_the_time_limit_interrupts_the_message_that_sends_it() {
    let (mut owner, ui) = Owner::new(64);
    let text = "WorkerScript.onMessage = function (m) {
    if (m === 'slow') WorkerScript.sendMessage({ get late() { while (true) {} } })
    WorkerScript.sendMessage('ok ' + m)
}";
    let worker = start(
        ui,
        script("getter.js", text),
        with_deadline(Duration::from_millis(100)),
    );
    worker.send(s("slow")).expect("room");
    worker.send(s("after")).expect("room");
    owner.until("the answer after", |got| {
        replies(got).iter().any(|r| *r == s("ok after"))
    });
    // The interrupt is not the value's fault: the script stops there.
    assert_eq!(owner.replies(), vec![s("ok after")]);
    let faults = owner.faults();
    assert_eq!(faults.len(), 1, "{faults:?}");
    assert_eq!(faults[0].kind(), "JsInterrupted");
    assert!(owner.warnings().is_empty(), "{:?}", owner.warnings());
}

#[test]
fn a_deep_value_sent_with_the_script_stack_full_is_copied_or_refused() {
    // The script recurses until QuickJS refuses another call, and the
    // deepest call that can still send sends a value nested 500 levels:
    // the copy has only the stack QuickJS keeps for native code.
    let (mut owner, ui) = Owner::new(64);
    let text = "function deep(n) { var d = {}; for (var i = 0; i < n; i++) d = {d: d}; return d }
var value = deep(500)
var sent = false
function down() {
    try { return down() + 1 }
    catch (e) { if (!sent) { sent = true; WorkerScript.sendMessage(value) } return 0 }
}
WorkerScript.onMessage = function (m) { sent = false; down(); WorkerScript.sendMessage('ok ' + m) }";
    let worker = start(ui, script("stack.js", text), WorkerConfig::default());
    worker.send(s("one")).expect("room");
    owner.until("the answer", |got| {
        replies(got).iter().any(|r| *r == s("ok one"))
    });
    assert!(owner.faults().is_empty(), "{:?}", owner.faults());
    // Copied whole, or refused as too deep: never a thread out of stack.
    let warnings = owner.warnings();
    assert!(
        warnings.iter().all(|w| w.contains("nested deeper")),
        "{warnings:?}"
    );
    assert_eq!(owner.replies().len() + warnings.len(), 2, "{warnings:?}");
}

#[test]
fn promise_jobs_a_timed_out_message_left_are_not_a_second_fault() {
    // A worker counts its faults only while it is observed.
    let _observed = ljos_runtime::observe::enable();
    let (mut owner, ui) = Owner::new(64);
    let text = "WorkerScript.onMessage = function (m) {
    if (m === 'spin') { Promise.resolve().then(function () { while (true) {} }); while (true) {} }
    WorkerScript.sendMessage('ok ' + m)
}";
    let worker = start(
        ui,
        script("jobs.js", text),
        with_deadline(Duration::from_millis(100)),
    );
    worker.send(s("spin")).expect("room");
    worker.send(s("after")).expect("room");
    owner.until("the answer after", |got| count_replies(got) == 1);
    assert_eq!(owner.replies(), vec![s("ok after")]);
    let faults = owner.faults();
    assert_eq!(faults.len(), 1, "{faults:?}");
    assert_eq!(faults[0].kind(), "JsInterrupted");
    assert!(owner.warnings().is_empty(), "{:?}", owner.warnings());
    assert_eq!(worker.stats().faults, 1);
}

// Linux only: it waits for the worker's thread to sleep, which is read
// from /proc.
#[cfg(target_os = "linux")]
#[test]
fn a_module_answer_out_of_heap_is_collected_after() {
    // Garbage that holds itself is freed only by a collection: after the
    // fault the heap is back to what the script keeps.
    // The heap is measured only while the worker is observed.
    let _observed = ljos_runtime::observe::enable();
    let (mut owner, ui) = Owner::new(64);
    let limit = 16 * 1024 * 1024;
    let text = "export async function onMessage(m) {
    await null
    var keep = []
    while (true) { var o = { pad: [1, 2, 3, 4, 5, 6, 7, 8] }; o.self = o; keep.push(o) }
}";
    let config = WorkerConfig {
        api: Api::Module,
        limits: WorkerLimits {
            memory_limit: Some(limit),
            ..WorkerLimits::default()
        },
        ..WorkerConfig::default()
    };
    let dir = scratch("oom-answer");
    let name = dir.join("fill.mjs").to_string_lossy().into_owned();
    let worker = start(ui, script(&name, text), config);
    worker.send(s("fill")).expect("room");
    owner.until("the fault", |got| {
        got.iter().any(|d| matches!(d, Delivery::Fault { .. }))
    });
    assert_eq!(owner.faults()[0].kind(), "JsOutOfMemory");
    asleep(worker.thread_name());
    let heap = worker.stats().heap_bytes;
    assert!(heap > 0, "the heap was not measured after the fault");
    assert!(heap < (limit / 2) as u64, "{heap} bytes after the fault");
}

#[test]
fn an_error_is_copied_as_qt_copies_it() {
    let (mut owner, ui) = Owner::new(64);
    let dir = scratch("error");
    let path = dir.join("throws.js");
    std::fs::write(
        &path,
        "WorkerScript.onMessage = function () {\n\
         \x20   var e = new Error('boom'); e.code = 7\n\
         \x20   WorkerScript.sendMessage(e)\n\
         }\n",
    )
    .expect("the script");
    let worker = start(ui, Source::File(path.clone()), WorkerConfig::default());
    worker.send(n(0.0)).expect("room");
    owner.until("the error", |got| count_replies(got) == 1);
    let WorkerValue::Object(fields) = &owner.replies()[0] else {
        panic!("not an object: {:?}", owner.replies());
    };
    let keys: Vec<&str> = fields.iter().map(|(k, _)| k.as_str()).collect();
    assert_eq!(keys, ["stack", "fileName", "lineNumber", "message", "code"]);
    let field = |key: &str| {
        fields
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.clone())
    };
    assert_eq!(
        field("fileName"),
        Some(s(&format!("file://{}", path.display())))
    );
    assert_eq!(field("lineNumber"), Some(n(2.0)));
    assert_eq!(field("message"), Some(s("boom")));
    assert_eq!(field("code"), Some(n(7.0)));
}

#[test]
fn the_scripts_qt_makes_values_of_their_fields() {
    let (mut owner, ui) = Owner::new(64);
    let text = "WorkerScript.onMessage = function () {
    WorkerScript.sendMessage([JSON.stringify(Qt.point(1, 2)), JSON.stringify(Qt.size(3, 4)),
        JSON.stringify(Qt.rect(1, 2, 3, 4)), String(Qt.rect(1.5, 2, 3, 4)), typeof Qt.formatDate])
    try { Qt.point(1) } catch (e) { WorkerScript.sendMessage(e.message) }
}";
    let worker = start(ui, script("qt.js", text), WorkerConfig::default());
    worker.send(n(0.0)).expect("room");
    owner.until("the values", |got| count_replies(got) == 2);
    assert_eq!(
        owner.replies(),
        vec![
            WorkerValue::Array(vec![
                s(r#"{"x":1,"y":2}"#),
                s(r#"{"width":3,"height":4}"#),
                s(r#"{"x":1,"y":2,"width":3,"height":4,"left":1,"right":4,"top":2,"bottom":6}"#),
                s("QRectF(1.5, 2, 3, 4)"),
                s("undefined"),
            ]),
            s("Insufficient arguments"),
        ]
    );
}

#[test]
fn a_worker_says_when_it_comes_to_rest() {
    let (mut owner, ui) = Owner::new(64);
    let rests = std::sync::Arc::new(AtomicU64::new(0));
    let counted = rests.clone();
    let config = WorkerConfig {
        on_rest: Some(std::sync::Arc::new(move || {
            counted.fetch_add(1, Ordering::Relaxed);
        })),
        ..WorkerConfig::default()
    };
    let worker = start(ui, script("echo.js", ECHO), config);
    owner.ready();
    let probe = worker.probe();
    let give_up = Instant::now() + PATIENCE;
    while !probe.at_rest() {
        assert!(
            Instant::now() < give_up,
            "never at rest: {:?}",
            worker.stats()
        );
        std::thread::sleep(Duration::from_millis(1));
    }
    let before = rests.load(Ordering::Relaxed);
    assert!(before >= 1, "the first rest was not told");
    worker.send(s("one")).expect("room");
    owner.until("the answer", |got| count_replies(got) == 1);
    while !probe.at_rest() {
        assert!(
            Instant::now() < give_up,
            "never at rest again: {:?}",
            worker.stats()
        );
        std::thread::sleep(Duration::from_millis(1));
    }
    assert!(
        rests.load(Ordering::Relaxed) > before,
        "the second rest was not told"
    );
    drop(worker);
    assert!(probe.at_rest(), "an ended worker is at rest");
}

#[test]
fn a_reply_a_retirement_cut_off_while_it_waited_for_room_is_dropped() {
    // `Ready` fills the UI inbox, so the answer to "a" waits for room. The
    // retirement cuts "a" off: its answer is not given once room is made.
    let (mut owner, ui) = Owner::new(1);
    let worker = start(ui, script("echo.js", ECHO), WorkerConfig::default());
    owner.inbox.observe_as("ljos_worker.test.cut-reply", None);
    worker.send(s("a")).expect("room");
    running(&worker);
    // Retired only once the answer waits for room, so that the cut is the
    // one this test is about.
    let give_up = Instant::now() + PATIENCE;
    loop {
        let waiting = ljos_runtime::observe::mailboxes(0)
            .into_iter()
            .find(|m| m.name == "ljos_worker.test.cut-reply")
            .map(|m| m.waiting);
        if waiting == Some(1) {
            break;
        }
        assert!(
            Instant::now() < give_up,
            "the answer never waited for room ({waiting:?} waiting); the worker said {:#?}",
            owner.got
        );
        std::thread::sleep(Duration::from_millis(1));
    }
    let retired = worker.retire();
    let give_up = Instant::now() + PATIENCE;
    while !retired.is_finished() {
        // The thread ends only once `Ended` has room: let `Ready` go only
        // after the cut, so that the wait it ends is the cut answer's.
        owner.pump();
        assert!(
            Instant::now() < give_up,
            "the retired worker never ended; it said {:#?}",
            owner.got
        );
        std::thread::sleep(Duration::from_millis(1));
    }
    owner.pump();
    assert!(owner.replies().is_empty(), "{:?}", owner.replies());
    assert!(
        owner
            .got
            .iter()
            .any(|d| matches!(d, Delivery::Ended { .. })),
        "{:#?}",
        owner.got
    );
}

#[test]
fn a_worker_whose_ui_has_gone_ends_while_its_owner_holds_it() {
    let (mut owner, ui) = Owner::new(64);
    let worker = start(ui, script("echo.js", ECHO), WorkerConfig::default());
    let probe = worker.probe();
    owner.ready();
    drop(owner);
    worker.send(s("nobody hears this")).expect("room");
    let give_up = Instant::now() + PATIENCE;
    while probe.stats().alive {
        assert!(
            Instant::now() < give_up,
            "the worker waited on with nobody to answer: {:?}",
            probe.stats()
        );
        std::thread::sleep(Duration::from_millis(1));
    }
}

#[cfg(unix)]
#[test]
fn a_source_that_is_not_a_file_warns_and_stopping_does_not_wait_for_it() {
    // A named pipe that nobody writes: opening it to read waits for a writer.
    let (mut owner, ui) = Owner::new(64);
    let pipe = scratch("fifo").join("worker.js");
    let made = std::process::Command::new("mkfifo")
        .arg(&pipe)
        .status()
        .expect("mkfifo");
    assert!(made.success());
    let worker = start(ui, Source::File(pipe), WorkerConfig::default());
    owner.ready();
    let warnings = owner.warnings();
    assert_eq!(warnings.len(), 1, "{warnings:?}");
    assert!(warnings[0].contains("worker.js"), "{warnings:?}");
    let (done, stopped) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        worker.stop();
        let _ = done.send(());
    });
    assert!(
        stopped.recv_timeout(PATIENCE).is_ok(),
        "stopping waited for the pipe"
    );
}

#[test]
fn a_module_whose_top_level_never_finishes_warns_rather_than_drop_messages() {
    let (mut owner, ui) = Owner::new(64);
    let text = "await new Promise(function () {})
WorkerScript.onMessage = function (m) { WorkerScript.sendMessage(m) }";
    let _worker = start(ui, script("stuck.mjs", text), WorkerConfig::default());
    owner.ready();
    let warnings = owner.warnings();
    assert_eq!(warnings.len(), 1, "{warnings:?}");
    assert!(warnings[0].starts_with("stuck.mjs: "), "{warnings:?}");
}

#[test]
fn running_out_of_heap_while_a_reply_is_copied_is_a_fault() {
    let (mut owner, ui) = Owner::new(64);
    let text = "WorkerScript.onMessage = function (m) {
    if (m === 'hog') WorkerScript.sendMessage({ get big() { var a = []; while (true) a.push(new Array(100000).fill(m)) } })
    else WorkerScript.sendMessage('ok ' + m)
}";
    let config = WorkerConfig {
        limits: WorkerLimits {
            memory_limit: Some(32 * 1024 * 1024),
            ..WorkerLimits::default()
        },
        ..WorkerConfig::default()
    };
    let worker = start(ui, script("hog.js", text), config);
    worker.send(s("hog")).expect("room");
    worker.send(s("after")).expect("room");
    owner.until("the answer after", |got| count_replies(got) == 1);
    assert_eq!(owner.replies(), vec![s("ok after")]);
    assert!(owner.warnings().is_empty(), "{:?}", owner.warnings());
    let faults = owner.faults();
    assert_eq!(faults.len(), 1, "{faults:?}");
    assert_eq!(faults[0].kind(), "JsOutOfMemory");
}

#[test]
fn a_module_that_imports_itself_runs_once() {
    // Named with a `.` in its path: the import names it without one.
    let (mut owner, ui) = Owner::new(64);
    let dir = scratch("self-import");
    std::fs::write(
        dir.join("main.mjs"),
        "import './main.mjs'\nconsole.log('top')\n",
    )
    .expect("main.mjs");
    let _worker = start(
        ui,
        Source::File(dir.join(".").join("main.mjs")),
        WorkerConfig::default(),
    );
    owner.ready();
    let runs = owner
        .got
        .iter()
        .filter(|d| matches!(d, Delivery::Log { text, .. } if text == "top"))
        .count();
    assert_eq!(runs, 1, "{:#?}", owner.got);
}

#[test]
fn an_on_message_that_throws_when_read_is_a_warning() {
    let (mut owner, ui) = Owner::new(64);
    let text = "Object.defineProperty(WorkerScript, 'onMessage', { get: function () { throw new Error('no handler here') } })";
    let worker = start(ui, script("getter.js", text), WorkerConfig::default());
    owner.ready();
    worker.send(s("a")).expect("room");
    owner.until("the warning", |got| {
        got.iter().any(|d| matches!(d, Delivery::Warning { .. }))
    });
    let warnings = owner.warnings();
    assert_eq!(warnings.len(), 1, "{warnings:?}");
    assert!(warnings[0].contains("no handler here"), "{warnings:?}");
}

#[test]
fn a_value_sent_nested_deeper_than_a_copy_may_be_is_a_warning() {
    // A script's copy refuses such a value; its owner's is refused too,
    // rather than made on the worker's stack without a bound.
    let (mut owner, ui) = Owner::new(64);
    let text = "WorkerScript.onMessage = function (m) { WorkerScript.sendMessage(m === 'after' ? m : 'got') }";
    let worker = start(ui, script("deep.js", text), WorkerConfig::default());
    let mut deep = WorkerValue::Null;
    for _ in 0..=ljos_worker::MAX_DEPTH {
        deep = WorkerValue::Array(vec![deep]);
    }
    worker.send(deep).expect("room");
    worker.send(s("after")).expect("room");
    owner.until("the answer after", |got| count_replies(got) == 1);
    assert_eq!(owner.replies(), vec![s("after")]);
    let warnings = owner.warnings();
    assert_eq!(warnings.len(), 1, "{warnings:?}");
    assert!(warnings[0].contains("nested deeper"), "{warnings:?}");
}

/// A million arrays, one in the other: deeper than any stack could drop
/// by recursion.
fn a_million_deep() -> WorkerValue {
    let mut deep = WorkerValue::Null;
    for _ in 0..1_000_000 {
        deep = WorkerValue::Array(vec![deep]);
    }
    deep
}

/// Runs `test` on a thread with the default 2 MiB stack.
fn on_a_normal_thread(test: impl FnOnce() + Send + 'static) {
    std::thread::Builder::new()
        .stack_size(2 * 1024 * 1024)
        .spawn(test)
        .expect("a thread")
        .join()
        .expect("the test's thread ended without a panic");
}

#[test]
fn a_value_deeper_than_the_stack_is_dropped() {
    on_a_normal_thread(|| {
        drop(a_million_deep());
        let mut object = WorkerValue::Null;
        for i in 0..1_000_000 {
            object = WorkerValue::Object(vec![(format!("k{}", i % 3), object)]);
        }
        drop(object);
    });
}

#[test]
fn a_value_deeper_than_the_stack_sent_to_a_worker_is_refused_and_dropped() {
    on_a_normal_thread(|| {
        let (mut owner, ui) = Owner::new(64);
        let text = "WorkerScript.onMessage = function (m) { WorkerScript.sendMessage(m === 'after' ? m : 'got') }";
        let worker = start(ui, script("deeper.js", text), WorkerConfig::default());
        worker.send(a_million_deep()).expect("room");
        worker.send(s("after")).expect("room");
        owner.until("the answer after", |got| count_replies(got) == 1);
        assert_eq!(owner.replies(), vec![s("after")]);
        let warnings = owner.warnings();
        assert_eq!(warnings.len(), 1, "{warnings:?}");
        assert!(warnings[0].contains("nested deeper"), "{warnings:?}");
    });
}

#[test]
fn negative_zero_crosses_both_ways() {
    let (mut owner, ui) = Owner::new(64);
    let text =
        "WorkerScript.onMessage = function (m) { WorkerScript.sendMessage([Object.is(m, -0), m]) }";
    let worker = start(ui, script("zero.js", text), WorkerConfig::default());
    worker.send(n(-0.0)).expect("room");
    owner.until("the answer", |got| count_replies(got) == 1);
    let reply = owner.replies().remove(0);
    let WorkerValue::Array(items) = &reply else {
        panic!("{reply:?}");
    };
    assert_eq!(items[0], WorkerValue::Bool(true), "{reply:?}");
    assert!(
        matches!(items[1], WorkerValue::Number(z) if z == 0.0 && z.is_sign_negative()),
        "{reply:?}"
    );
}

#[test]
fn a_proto_key_sets_the_prototype_as_qt_does() {
    // Qt 6.11: an own `__proto__` key of a message becomes the copy's
    // prototype, both ways (qml6, offscreen).
    let (mut owner, ui) = Owner::new(64);
    let text = "WorkerScript.onMessage = function (m) { WorkerScript.sendMessage([Object.getOwnPropertyNames(m), m.x]) }";
    let worker = start(ui, script("proto.js", text), WorkerConfig::default());
    worker
        .send(object(&[
            ("__proto__", object(&[("x", n(1.0))])),
            ("y", n(2.0)),
        ]))
        .expect("room");
    owner.until("the answer", |got| count_replies(got) == 1);
    assert_eq!(
        owner.replies(),
        vec![WorkerValue::Array(vec![
            WorkerValue::Array(vec![s("y")]),
            n(1.0)
        ])]
    );
}

#[test]
fn a_lone_surrogate_is_sent_as_a_replacement_character() {
    let (mut owner, ui) = Owner::new(64);
    let text = "WorkerScript.onMessage = function (m) { WorkerScript.sendMessage('a\\ud800b') }";
    let worker = start(ui, script("half.js", text), WorkerConfig::default());
    worker.send(s("go")).expect("room");
    owner.until("the answer", |got| count_replies(got) == 1);
    assert_eq!(owner.replies(), vec![s("a\u{FFFD}b")]);
}

#[test]
fn a_lone_surrogate_is_replaced_whatever_the_script_made_of_to_well_formed() {
    let (mut owner, ui) = Owner::new(64);
    let text = "String.prototype.toWellFormed = function () { throw new Error('replaced') }
WorkerScript.onMessage = function (m) { WorkerScript.sendMessage('\\ud800') }";
    let worker = start(ui, script("replaced.js", text), WorkerConfig::default());
    worker.send(s("go")).expect("room");
    owner.until("the answer", |got| count_replies(got) == 1);
    assert_eq!(owner.replies(), vec![s("\u{FFFD}")]);
    assert!(owner.warnings().is_empty(), "{:?}", owner.warnings());
    assert!(owner.faults().is_empty(), "{:?}", owner.faults());
}

#[test]
fn a_worker_is_listed_among_the_mailboxes_by_its_name() {
    let _observed = ljos_runtime::observe::enable();
    let (mut owner, ui) = Owner::new(64);
    let name = "Owner#listed (echo.js)";
    let config = WorkerConfig {
        name: Some(name.to_owned()),
        ..WorkerConfig::default()
    };
    let worker = start(ui, script("echo.js", ECHO), config);
    owner.ready();
    worker.send(s("one")).expect("room");
    owner.until("the answer", |got| count_replies(got) == 1);
    let sample = |name: &str| {
        ljos_runtime::observe::mailboxes(4)
            .into_iter()
            .find(|m| m.name == name)
    };
    let listed = sample(name).expect("the worker's inbox is listed");
    assert_eq!(listed.kind, ljos_runtime::MailboxKind::Inbox);
    assert_eq!(listed.capacity, 256);
    assert_eq!(listed.sent, 1);
    assert_eq!(listed.senders, 1);
    assert_eq!(listed.thread.as_deref(), Some(worker.thread_name()));
    assert_eq!(worker.probe().mailbox(), name);
    drop(worker);
    assert!(
        sample(name).is_none(),
        "an ended worker's inbox is not listed"
    );
}

#[test]
fn a_recorded_worker_counts_the_time_its_script_takes() {
    let (mut owner, ui) = Owner::new(64);
    let text = "WorkerScript.onMessage = function (m) {
    var end = Date.now() + m; while (Date.now() < end) {}
    WorkerScript.sendMessage(m)
}";
    let worker = start(ui, script("busy.js", text), WorkerConfig::default());
    owner.ready();
    let probe = worker.probe();
    worker.send(n(5.0)).expect("room");
    owner.until("the first answer", |got| count_replies(got) == 1);
    let unrecorded = probe.stats();
    assert!(!unrecorded.profiled);
    assert_eq!(unrecorded.script_runs, 0, "counted while nobody recorded");
    probe.set_profiled(true);
    worker.send(n(30.0)).expect("room");
    worker.send(n(5.0)).expect("room");
    owner.until("the answers", |got| count_replies(got) == 3);
    let give_up = Instant::now() + PATIENCE;
    while !probe.at_rest() {
        assert!(Instant::now() < give_up, "never at rest");
        std::thread::sleep(Duration::from_millis(1));
    }
    let recorded = probe.stats();
    assert_eq!(recorded.script_runs, 2);
    // `Date.now()` counts whole milliseconds, so a loop that starts just
    // before a tick ends up to a millisecond short of what it was sent.
    assert!(
        recorded.longest_script >= Duration::from_millis(29),
        "the 30 ms message took {:?} in script",
        recorded.longest_script
    );
    assert!(
        recorded.script >= Duration::from_millis(33),
        "the 30 ms and 5 ms messages took {:?} in script",
        recorded.script
    );
    // Recording again starts afresh.
    probe.set_profiled(false);
    probe.set_profiled(true);
    assert_eq!(probe.stats().script_runs, 0);
}

/// Waits until `probe` says `what`, failing with its counters if it never does.
fn until_probe(
    probe: &ljos_worker::WorkerProbe,
    what: &str,
    ok: impl Fn(&ljos_worker::WorkerProbe) -> bool,
) {
    let give_up = Instant::now() + PATIENCE;
    while !ok(probe) {
        assert!(
            Instant::now() < give_up,
            "never {what}: {:?}",
            probe.stats()
        );
        std::thread::sleep(Duration::from_millis(1));
    }
}

#[test]
fn a_message_open_when_the_recording_changes_is_not_counted() {
    // As the engine's own recording: a run open when it starts or stops
    // ends unseen, so a window holds only what ran inside it.
    let (mut owner, ui) = Owner::new(64);
    let text = "WorkerScript.onMessage = function (m) {
    var end = Date.now() + m; while (Date.now() < end) {}
    WorkerScript.sendMessage(m)
}";
    let worker = start(ui, script("busy.js", text), WorkerConfig::default());
    owner.ready();
    let probe = worker.probe();
    probe.set_profiled(true);
    worker.send(n(1.0)).expect("room");
    owner.until("the first answer", |got| count_replies(got) == 1);
    until_probe(&probe, "at rest", ljos_worker::WorkerProbe::at_rest);
    assert_eq!(probe.stats().script_runs, 1);

    // Stopped while a message runs: what was counted stays, the open
    // message is not added after the stop.
    worker.send(n(300.0)).expect("room");
    until_probe(&probe, "running", |p| p.stats().running);
    probe.set_profiled(false);
    owner.until("the second answer", |got| count_replies(got) == 2);
    until_probe(&probe, "at rest", ljos_worker::WorkerProbe::at_rest);
    assert_eq!(
        probe.stats().script_runs,
        1,
        "a message open at the stop was counted after it"
    );

    // Restarted while a message runs: the new window does not take a
    // message that began before it. This sees only the outcome: the
    // recording is read long before this thread sees the message running.
    // That it is read before the message is said to run is held in place
    // by `thread::tests::a_message_reads_the_recording_before_it_is_said_to_run`.
    probe.set_profiled(true);
    worker.send(n(300.0)).expect("room");
    until_probe(&probe, "running", |p| p.stats().running);
    probe.set_profiled(false);
    probe.set_profiled(true);
    owner.until("the third answer", |got| count_replies(got) == 3);
    until_probe(&probe, "at rest", ljos_worker::WorkerProbe::at_rest);
    let s = probe.stats();
    assert_eq!(
        (s.script_runs, s.script),
        (0, Duration::ZERO),
        "a message begun before the recording restarted was counted in it"
    );
}
