// Kept out of tests/it: the watchdog that ends the run is one per process.
//! Time a test lets pass with a live source (an open WebSocket) is given
//! to the source in real time, but only up to the next stop that is due,
//! a timer started by what the source said included, and never past the
//! scenario's deadline.
//!
//! Before this, a timer started while the source was given its time did
//! not shorten the wait: each round waited the rest of the advance in
//! real time. And an idle open socket made a long advance wait all of it,
//! so the watchdog ended the run naming only the step.

use std::sync::{LazyLock, Mutex};
use std::time::{Duration, Instant};

use ljos_bdd::backend::ljos::{LjosBackend, TIME_PASSING_GIVES_UP};
use ljos_bdd::backend::{Backend as _, BackendError, QmlFile};
use ljos_bdd::watchdog::Watchdog;
use ljos_bdd::web::{WS_PLACEHOLDER, WebServer};

/// The process's watchdog: only the first started tells a step its time
/// left, so the tests share it, and take turns with it.
static DOG: LazyLock<Mutex<Watchdog>> = LazyLock::new(|| {
    Mutex::new(Watchdog::start(
        Duration::from_secs(3600),
        &std::env::temp_dir(),
    ))
});

fn load(backend: &mut LjosBackend, server: &WebServer, source: &str) {
    backend
        .load(
            &[QmlFile {
                name: "Live.qml".into(),
                source: source.replace(WS_PLACEHOLDER, &server.ws_address()),
            }],
            "Live.qml",
        )
        .unwrap();
}

/// Each echo starts a short timer that sends the next message; after
/// `rounds` echoes the socket closes, so nothing is live any more.
const PING_PONG: &str = r#"
import QtQuick
import QtWebSockets

Item {
    id: root
    objectName: "root"
    property int rounds: 0
    WebSocket {
        id: ws
        url: "$WS_SERVER/echo"
        active: true
        onStatusChanged: if (status === WebSocket.Open) sendTextMessage("ping")
        onTextMessageReceived: {
            root.rounds += 1
            if (root.rounds === 20)
                active = false
            else
                again.start()
        }
    }
    Timer { id: again; interval: 20; onTriggered: ws.sendTextMessage("ping") }
}
"#;

#[test]
fn a_timer_started_by_an_answer_ends_the_wait_at_its_own_deadline() {
    let dog = DOG.lock().unwrap_or_else(|e| e.into_inner());
    let server = WebServer::start().unwrap();
    let mut backend = LjosBackend::new();
    load(&mut backend, &server, PING_PONG);
    // Twenty rounds of 20 ms; waiting the rest of the ten seconds at each
    // would take minutes, and the watchdog would end this test's process.
    dog.phase("ping-pong", Duration::from_secs(30));
    let started = Instant::now();
    backend.advance(10_000).unwrap();
    dog.idle();
    assert_eq!(
        backend.get("root", "rounds").unwrap(),
        serde_json::json!(20)
    );
    assert!(
        started.elapsed() < Duration::from_secs(5),
        "each round waited only for its timer: {:?}",
        started.elapsed()
    );
}

const IDLE: &str = r#"
import QtQuick
import QtWebSockets

WebSocket { url: "$WS_SERVER/echo"; active: true }
"#;

#[test]
fn an_idle_open_socket_gives_up_before_the_deadline_as_itself() {
    let dog = DOG.lock().unwrap_or_else(|e| e.into_inner());
    let server = WebServer::start().unwrap();
    let mut backend = LjosBackend::new();
    load(&mut backend, &server, IDLE);
    // Were it not to give up, the watchdog would end this test's process.
    dog.phase(
        "idle socket",
        TIME_PASSING_GIVES_UP + Duration::from_secs(2),
    );
    let started = Instant::now();
    let err = backend
        .advance(600_000)
        .expect_err("ten minutes of real time cannot pass");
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
    assert!(
        started.elapsed() < Duration::from_secs(8),
        "it gave up well before the deadline: {:?}",
        started.elapsed()
    );
}
