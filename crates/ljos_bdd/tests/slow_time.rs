// Kept out of tests/it: the watchdog that ends the run is one per process.
//! A step that lets time pass on a scene whose every frame is slow fails
//! as itself before the scenario's deadline, saying how far it got.
//!
//! The scene never hangs, so before this the watchdog ended the run naming
//! only the step: a timeout with no cause. Its own file, as the deadline
//! watchdog is one per process.

use std::time::{Duration, Instant};

use ljos_bdd::backend::ljos::{LjosBackend, TIME_PASSING_GIVES_UP};
use ljos_bdd::backend::{Backend as _, BackendError, QmlFile};
use ljos_bdd::watchdog::Watchdog;

/// Each frame counts a while: far too slow for ten simulated minutes to
/// pass in the two seconds the scenario has left.
const SLOW: &str = r#"
import QtQuick

Item {
    id: slow
    property real sum: 0
    FrameAnimation {
        running: true
        onTriggered: {
            // Not Date.now(): the clock is virtual and stands still here.
            let s = 0
            for (let i = 0; i < 1000000; i += 1)
                s += i % 7
            slow.sum = s
        }
    }
}
"#;

#[test]
fn time_passing_too_slowly_fails_as_itself_with_how_far_it_got() {
    let root = tempfile::tempdir().unwrap();
    let dog = Watchdog::start(Duration::from_secs(3600), root.path());
    let mut backend = LjosBackend::new();
    backend
        .load(
            &[QmlFile {
                name: "Slow.qml".into(),
                source: SLOW.into(),
            }],
            "Slow.qml",
        )
        .unwrap();
    // Were it not to give up, the watchdog would end this test's process.
    dog.phase("slow time", TIME_PASSING_GIVES_UP + Duration::from_secs(2));
    let started = Instant::now();
    let err = backend
        .advance(600_000)
        .expect_err("ten minutes cannot pass");
    dog.idle();
    let BackendError::Failed(said) = err else {
        panic!("{err:?}")
    };
    assert!(
        said.starts_with("time passes too slowly to finish before the scenario's deadline: "),
        "{said}"
    );
    assert!(
        said.contains(" of the 600000 ms asked passed in "),
        "{said}"
    );
    assert!(said.contains(" stops (frames and timers), "), "{said}");
    assert!(
        started.elapsed() < Duration::from_secs(8),
        "it gave up well before the deadline"
    );
}
