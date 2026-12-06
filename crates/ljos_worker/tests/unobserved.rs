//! A worker nobody observes: what only an observer reads stays still.
//!
//! A test binary of its own, because observing is process-wide
//! ([`ljos_runtime::observe::enable`]) and the other tests turn it on.

use std::time::{Duration, Instant};

use ljos_runtime::{DrainBudget, SystemClock, UiInbox, observe};
use ljos_worker::{
    Delivery, Refused, Source, Worker, WorkerConfig, WorkerId, WorkerLimits, WorkerValue,
};

/// Long enough for a loaded CI machine; a test that passes does not wait it.
const PATIENCE: Duration = Duration::from_secs(10);

#[test]
fn nothing_only_an_observer_reads_moves_while_nobody_observes() {
    assert!(!observe::is_enabled(), "something in this binary observes");
    // Room for one delivery: the hog's fault takes it and the busy
    // message's answer waits for it, so the worker holds still until the
    // burst below is sent, however the threads are scheduled.
    let (inbox, ui) = UiInbox::channel(1);
    let clock = SystemClock::new();
    let text = "WorkerScript.onMessage = function (m) {
    if (m === 'hog') { var a = []; while (true) a.push(new Array(100000).fill(m)) }
    if (m === 'busy') { var end = Date.now() + 200; while (Date.now() < end) {} }
    WorkerScript.sendMessage(m)
}";
    let config = WorkerConfig {
        limits: WorkerLimits {
            memory_limit: Some(32 * 1024 * 1024),
            ..WorkerLimits::default()
        },
        ..WorkerConfig::default()
    };
    let id = WorkerId {
        owner: 7,
        generation: 1,
    };
    let source = Source::Text {
        name: "unobserved.js".to_owned(),
        text: text.to_owned(),
    };
    let worker = Worker::spawn(config, source, id, ui, |d| d).expect("a worker's thread");

    // A fault, a worker held at the full UI inbox, and the refusals past
    // its own.
    let word = |w: &str| WorkerValue::String(w.to_owned());
    worker.send(word("hog")).expect("room");
    worker.send(word("busy")).expect("room");
    let (mut taken, mut refused) = (2_u64, 0);
    for i in 0..300 {
        match worker.send(WorkerValue::Number(f64::from(i))) {
            Ok(()) => taken += 1,
            Err(Refused::Full { .. }) => refused += 1,
            Err(why) => panic!("refused for {why:?}"),
        }
    }
    assert!(refused > 0, "the busy worker's inbox never filled");

    // Every message but the hog is answered.
    let mut got = Vec::new();
    let give_up = Instant::now() + PATIENCE;
    loop {
        let _report = inbox.drain(DrainBudget::UNLIMITED, &clock, |d| got.push(d));
        let replies = got
            .iter()
            .filter(|d| matches!(d, Delivery::Reply { .. }))
            .count();
        if replies as u64 == taken - 1 && worker.probe().at_rest() {
            break;
        }
        assert!(
            Instant::now() < give_up,
            "not every answer within {PATIENCE:?}: {replies} of {}, {:?}",
            taken - 1,
            worker.stats()
        );
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(
        got.iter().any(|d| matches!(d, Delivery::Fault { .. })),
        "the hog did not fault"
    );

    let stats = worker.stats();
    // What the worker's own rest is judged by moves always.
    assert_eq!((stats.sent, stats.drained), (taken, taken));
    // What only an observer reads does not.
    assert_eq!(
        (stats.refused, stats.wakes, stats.faults, stats.heap_bytes),
        (0, 0, 0, 0),
        "{stats:?}"
    );
}
