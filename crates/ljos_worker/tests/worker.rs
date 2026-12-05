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
    Api, Delivery, LogLevel, Refused, Source, Worker, WorkerConfig, WorkerFault, WorkerId,
    WorkerLimits, WorkerValue,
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
fn a_panic_ends_the_worker_and_what_is_sent_after_is_refused() {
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
/// in its inbox's `recv`, after the idle work is done.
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
                (found.trim() == comm).then(|| std::fs::read_to_string(path.join("stat")).ok())?
            })
            .next()
            .unwrap_or_else(|| panic!("no thread named {comm}"));
        // `pid (comm) state ...`: the state follows the last `)`.
        let state = state[state.rfind(')').expect("a stat line") + 1..].trim_start();
        if state.starts_with('S') {
            return;
        }
        assert!(Instant::now() < give_up, "{comm} never slept: {state}");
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
    assert!(heap < (limit / 2) as u64, "{heap} bytes after the fault");
}
