//! Two connections in one engine, over real UDP sockets on 127.0.0.1 with
//! host candidates, on the real clock: the offer, the answer and the
//! candidates go across, the channel opens, and text and bytes arrive
//! both ways, and the SCTP transport goes from connecting to connected
//! and, at close, to closed. `features/webrtc/` runs the same on the memory network and a
//! virtual clock, which cannot see a socket or a thread.

use std::net::{IpAddr, Ipv4Addr};
use std::sync::Mutex;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use ljos::prelude::{Engine, ObjectId, Platform, Value};

const MAIN: &str = r#"
import QtQuick
import Ljos.WebRtc
Item {
    component Peer: PeerConnection {
        property PeerConnection other
        property var channel: null
        property int offer: -1
        property int answer: -1
        property string got: ""
        property string sctp: ""
        property string state: channel ? channel.readyState : "none"
        function call(label) { channel = createDataChannel(label, {}); listen(channel); offer = createOffer({}) }
        function listen(c) {
            c.message.connect((data, binary) => got += binary ? "[" + new Uint8Array(data).join(",") + "]" : data)
        }
        onSctpStateChanged: sctp += (sctp === "" ? "" : ",") + sctpState
        onIceCandidate: (candidate) => other.addIceCandidate(candidate)
        onDataChannel: (c) => { channel = c; listen(c) }
        onResolved: (request, value) => {
            if (request === offer) { setLocalDescription(value); other.setRemoteDescription(value); other.answer = other.createAnswer({}) }
            if (request === answer) { setLocalDescription(value); other.setRemoteDescription(value) }
        }
        onRejected: (request, name, message) => console.warn(name + ": " + message)
    }
    Peer { id: alice; objectName: "alice"; other: bob }
    Peer { id: bob; objectName: "bob"; other: alice }
}
"#;

struct Host {
    e: Engine,
    woken: mpsc::Receiver<()>,
}

impl Host {
    fn new() -> Self {
        let e = ljos::engine();
        ljos_webrtc::register(&e);
        ljos_webrtc::set_network(
            &e,
            ljos_webrtc::Network::Udp {
                addresses: vec![IpAddr::V4(Ipv4Addr::LOCALHOST)],
            },
        );
        let (woke, woken) = mpsc::channel::<()>();
        let woke = Mutex::new(woke);
        Platform::of(&e).set_waker(move || {
            let _ = woke.lock().map(|w| w.send(()));
        });
        Host { e, woken }
    }

    /// Runs the engine as a shell would, until `done` or `limit`: the
    /// socket threads' posts, then the timers that are due, sleeping in
    /// between until the next deadline or the next post.
    fn run_until(&self, limit: Duration, mut done: impl FnMut(&Engine) -> bool) -> bool {
        let end = Instant::now() + limit;
        loop {
            Platform::of(&self.e).deliver(&self.e);
            self.e.run_pending_calls();
            self.e.advance_timers(self.e.now());
            self.e.run_pending_calls();
            if done(&self.e) {
                return true;
            }
            let now = Instant::now();
            if now >= end {
                return false;
            }
            let mut wait = end - now;
            if let Some(due) = self.e.next_timer_deadline() {
                wait = wait.min(due.saturating_since(self.e.now()));
            }
            let _ = self
                .woken
                .recv_timeout(wait.max(Duration::from_micros(100)));
        }
    }
}

fn load(e: &Engine) -> ObjectId {
    use ljos_compiler::{Project, compile_file};
    let mut project = Project::new(ljos::dev::EngineOracle::from_engine(e));
    project.add("Main", MAIN);
    let compiled = compile_file(&project, "Main").unwrap_or_else(|d| panic!("{d:?}"));
    assert!(!compiled.has_errors(), "{:?}", compiled.diagnostics);
    let mut source = ljos::MapSource::new();
    source.insert("Main", compiled.file);
    e.set_component_source(source);
    e.create_from_url("Main", None, Vec::new())
        .unwrap_or_else(|err| panic!("Main.qml: {err}"))
}

fn find(e: &Engine, root: ObjectId, name: &str) -> ObjectId {
    let mut stack = vec![root];
    while let Some(o) = stack.pop() {
        if e.read_by_name(o, "objectName").to_js_string().as_str() == name {
            return o;
        }
        stack.extend(e.children(o));
    }
    panic!("no object named {name}")
}

fn text(e: &Engine, o: ObjectId, prop: &str) -> String {
    e.read_by_name(o, prop).to_js_string().to_string()
}

fn call(e: &Engine, o: ObjectId, method: &str, args: &[Value]) {
    let _ = e
        .invoke_by_name(o, method, args)
        .unwrap_or_else(|err| panic!("{method}: {err}"));
}

#[test]
fn two_connections_talk_over_udp_on_the_loopback_address() {
    let host = Host::new();
    let e = &host.e;
    let root = load(e);
    let (alice, bob) = (find(e, root, "alice"), find(e, root, "bob"));

    call(e, alice, "call", &[Value::String("chat".into())]);
    let open = host.run_until(Duration::from_secs(10), |e| {
        text(e, alice, "state") == "open" && text(e, bob, "state") == "open"
    });
    assert!(
        open,
        "the channel opens: alice {} ({}), bob {} ({}); warnings {:?}",
        text(e, alice, "connectionState"),
        text(e, alice, "state"),
        text(e, bob, "connectionState"),
        text(e, bob, "state"),
        e.take_warnings()
    );
    assert_eq!(text(e, alice, "connectionState"), "connected");
    assert_eq!(text(e, bob, "connectionState"), "connected");
    let alice_channel = e.read_by_name(alice, "channel");
    let bob_channel = e.read_by_name(bob, "channel");
    let (Value::Object(ac), Value::Object(bc)) = (alice_channel, bob_channel) else {
        panic!("both ends have their channel");
    };
    call(e, ac, "send", &[Value::String("hello, bob".into())]);
    call(e, bc, "send", &[Value::String("hi, alice".into())]);
    let bytes = e.js_array_buffer(vec![0, 1, 255]).expect("an ArrayBuffer");
    call(e, ac, "sendBinary", &[bytes]);
    let arrived = host.run_until(Duration::from_secs(10), |e| {
        text(e, bob, "got") == "hello, bob[0,1,255]" && text(e, alice, "got") == "hi, alice"
    });
    assert!(
        arrived,
        "messages arrive: bob got {:?}, alice got {:?}",
        text(e, bob, "got"),
        text(e, alice, "got")
    );

    // Never closed on the way: closed is final.
    assert_eq!(text(e, alice, "sctp"), "connecting,connected");
    assert_eq!(text(e, bob, "sctp"), "connecting,connected");

    // Closing lets go of the sockets and every timer of both.
    call(e, alice, "close", &[]);
    assert_eq!(text(e, alice, "sctp"), "connecting,connected,closed");
    call(e, bob, "close", &[]);
    host.run_until(Duration::from_millis(200), |_| false);
    assert_eq!(text(e, alice, "connectionState"), "closed");
    assert_eq!(text(e, bob, "sctp"), "connecting,connected,closed");
    assert_eq!(
        e.next_timer_deadline(),
        None,
        "nothing is scheduled once both are closed"
    );
}
