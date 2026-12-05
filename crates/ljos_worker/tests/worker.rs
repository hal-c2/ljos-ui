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
    let WorkerValue::Array(items) = owner.replies().pop().expect("a reply") else {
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
    let (mut owner, ui) = Owner::new(1024);
    let text = "WorkerScript.onMessage = function (m) {
    if (m === 'wait') { var end = Date.now() + 300; while (Date.now() < end) {} }
    WorkerScript.sendMessage(m)
}";
    let worker = start(ui, script("slow.js", text), WorkerConfig::default());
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
    // Let it reach the inbox's `recv` and sleep there.
    std::thread::sleep(Duration::from_millis(100));
    let before = switches_of(worker.thread_name());
    let wakes = worker.stats().wakes;
    std::thread::sleep(Duration::from_millis(300));
    let after = switches_of(worker.thread_name());
    assert_eq!(before, after, "the idle worker's thread was switched in");
    assert_eq!(worker.stats().wakes, wakes);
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
    let give_up = Instant::now() + PATIENCE;
    while probe.stats().heap_bytes == 0 {
        assert!(Instant::now() < give_up, "the heap was never measured");
        std::thread::sleep(Duration::from_millis(1));
    }
    let stats = probe.stats();
    assert_eq!(stats.capacity, 256);
    assert_eq!(stats.depth, 0);
    assert!(stats.ready && stats.alive && !stats.running);
    assert!(owner.got.iter().all(|d| d.id() == ID));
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
    assert!(sample(name).is_none(), "an ended worker's inbox is not listed");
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
    assert!(recorded.longest_script >= Duration::from_millis(30));
    assert!(recorded.script >= Duration::from_millis(35));
    // Recording again starts afresh.
    probe.set_profiled(false);
    probe.set_profiled(true);
    assert_eq!(probe.stats().script_runs, 0);
}
