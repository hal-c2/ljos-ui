//! A camera's pictures and a 1 kHz tone from one connection to another in
//! one engine, over real UDP sockets on 127.0.0.1 and the real clock, with
//! the encoders and decoders on their own threads: what arrives is
//! compared with what was sent. `features/webrtc/media-loopback.feature`
//! runs the same on the memory network and a virtual clock.

use std::net::{IpAddr, Ipv4Addr};
use std::rc::Rc;
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use ljos::prelude::{Engine, ObjectId, Platform, Value};
use ljos_media::{FakeCameras, MOVING_SIZE, VideoFrame};
use ljos_webrtc::audio::{RATE, Tone};

const MAIN: &str = r#"
import QtQuick
import QtMultimedia
import Ljos.WebRtc
Item {
    component Peer: PeerConnection {
        property PeerConnection other
        property int offer: -1
        property int answer: -1
        property var audio: null
        property var video: null
        function call(tracks) {
            for (const t of tracks) addTrack(t, ["call"])
            offer = createOffer({})
        }
        onTrack: (receiver, track) => { if (track.kind === "audio") audio = track; else video = track }
        onIceCandidate: (candidate) => other.addIceCandidate(candidate)
        onResolved: (request, value) => {
            if (request === offer) { setLocalDescription(value); other.setRemoteDescription(value); other.answer = other.createAnswer({}) }
            if (request === answer) { setLocalDescription(value); other.setRemoteDescription(value) }
        }
        onRejected: (request, name, message) => console.warn(name + ": " + message)
    }
    Camera { id: lens; active: true }
    MediaTrack { id: picture; camera: lens }
    MediaTrack { id: voice; tone: 1000 }
    function start() { alice.call([voice, picture]) }
    Peer { id: alice; objectName: "alice"; other: bob }
    Peer { id: bob; objectName: "bob"; other: alice }
}
"#;

const W: u32 = 320;
const H: u32 = 240;

struct Host {
    e: Engine,
    cameras: FakeCameras,
    woken: mpsc::Receiver<()>,
}

impl Host {
    fn new(network: ljos_webrtc::Network) -> Self {
        let e = ljos::engine();
        ljos_media::register(&e);
        let cameras = FakeCameras::default();
        cameras.add("lens");
        ljos_media::set_cameras(&e, Rc::new(cameras.clone()));
        ljos_webrtc::register(&e);
        ljos_webrtc::set_network(&e, network);
        let (woke, woken) = mpsc::channel::<()>();
        let woke = Mutex::new(woke);
        Platform::of(&e).set_waker(move || {
            let _ = woke.lock().map(|w| w.send(()));
        });
        Host { e, cameras, woken }
    }

    /// Runs the engine as a shell would until `done` or `limit`, calling
    /// `each` every turn (the test's camera).
    fn run_until(
        &self,
        limit: Duration,
        mut each: impl FnMut(&Self),
        mut done: impl FnMut(&Engine) -> bool,
    ) -> bool {
        let end = Instant::now() + limit;
        loop {
            each(self);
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
            let mut wait = (end - now).min(Duration::from_millis(10));
            if let Some(due) = self.e.next_timer_deadline() {
                wait = wait.min(due.saturating_since(self.e.now()));
            }
            let _ = self
                .woken
                .recv_timeout(wait.max(Duration::from_micros(100)));
        }
    }
}

fn load(e: &Engine, main: &str) -> ObjectId {
    use ljos_compiler::{Project, compile_file};
    let mut project = Project::new(ljos::dev::EngineOracle::from_engine(e));
    project.add("Main", main);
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

fn object(e: &Engine, o: ObjectId, prop: &str) -> Option<ObjectId> {
    match e.read_by_name(o, prop) {
        Value::Object(id) => Some(id),
        _ => None,
    }
}

/// A picture with something in every part of it: a gradient across, a
/// gradient down, and a block that is neither.
fn pattern() -> VideoFrame {
    let mut px = Vec::with_capacity((W * H * 4) as usize);
    for y in 0..H {
        for x in 0..W {
            let block = (x / 40 + y / 40) % 2 == 0;
            px.extend([
                (x * 255 / W) as u8,
                (y * 255 / H) as u8,
                if block { 200 } else { 60 },
                255,
            ]);
        }
    }
    VideoFrame::rgba(W, H, px).unwrap()
}

fn psnr(a: &[u8], b: &[u8]) -> f64 {
    let n = a.len().min(b.len());
    let mse: f64 = a[..n]
        .iter()
        .zip(&b[..n])
        .map(|(x, y)| (f64::from(*x) - f64::from(*y)).powi(2))
        .sum::<f64>()
        / n as f64;
    10.0 * (255.0f64.powi(2) / mse.max(f64::MIN_POSITIVE)).log10()
}

/// The SNR of `got` as a 1 kHz tone at 48 kHz.
fn tone_snr(got: &[f32]) -> f64 {
    snr_at(got, 1000.0, RATE)
}

/// The SNR of `got` as a tone of `hertz` at `rate`: the least-squares
/// sine of any phase at that pitch is the signal, what is left the noise.
/// Phase-free, so neither the network's nor the codec's delay matters.
fn snr_at(got: &[f32], hertz: f64, rate: u32) -> f64 {
    let w = std::f64::consts::TAU * hertz / f64::from(rate);
    let (mut ss, mut cc, mut sc, mut ys, mut yc) = (0.0, 0.0, 0.0, 0.0, 0.0);
    for (n, y) in got.iter().enumerate() {
        let (s, c) = (w * n as f64).sin_cos();
        let y = f64::from(*y);
        ss += s * s;
        cc += c * c;
        sc += s * c;
        ys += y * s;
        yc += y * c;
    }
    let det = ss * cc - sc * sc;
    let a = (ys * cc - yc * sc) / det;
    let b = (yc * ss - ys * sc) / det;
    let (mut signal, mut noise) = (0.0, 0.0);
    for (n, y) in got.iter().enumerate() {
        let (s, c) = (w * n as f64).sin_cos();
        let fit = a * s + b * c;
        signal += fit * fit;
        noise += (f64::from(*y) - fit).powi(2);
    }
    10.0 * (signal / noise.max(f64::MIN_POSITIVE)).log10()
}

/// [`snr_at`] over windows of 2048 samples, the median of them. Live
/// sound drops what is more than `LIVE_AHEAD` behind its speaker, and a
/// fake speaker is behind whenever the test drains it late (a loaded CI
/// runner drained it every half second); each drop shifts the tone's
/// phase, which one fit over the whole would count as noise although
/// every window is the tone.
fn snr_in_windows(got: &[f32], hertz: f64, rate: u32) -> f64 {
    let mut each: Vec<f64> = got
        .as_chunks::<2048>()
        .0
        .iter()
        .map(|w| snr_at(w, hertz, rate))
        .collect();
    assert!(!each.is_empty(), "too little sound to judge");
    each.sort_by(f64::total_cmp);
    each[each.len() / 2]
}

// Measured on this machine (2026-12-06, debug build): 33 pictures, the
// worst 46.1 dB PSNR; the tone at 18.1 dB SNR and level 0.356 (sent at
// 0.354). The bounds are
// what the codecs keep on their own (`codec`'s tests: 35.4 dB for a
// moving picture, 18.2 dB for the tone at 32 kbit/s) less a margin: the
// network adds nothing on the loopback address, so what is lost here is
// the codecs' own.
#[test]
fn a_camera_and_a_tone_arrive_over_udp_close_to_what_was_sent() {
    let host = Host::new(ljos_webrtc::Network::Udp {
        addresses: vec![IpAddr::V4(Ipv4Addr::LOCALHOST)],
    });
    let e = &host.e;
    let root = load(e, MAIN);
    let bob = find(e, root, "bob");
    let sent = pattern();
    let want = sent.clone().into_rgba().unwrap();

    let _ = e
        .invoke_by_name(root, "start", &[])
        .unwrap_or_else(|err| panic!("start: {err}"));

    let pictures: Arc<Mutex<Vec<VideoFrame>>> = Arc::default();
    let sound: Arc<Mutex<Vec<f32>>> = Arc::default();
    let (mut tapped_video, mut tapped_audio) = (false, false);
    let mut last_capture = Instant::now() - Duration::from_secs(1);
    let enough = host.run_until(
        Duration::from_secs(20),
        |h| {
            // 30 pictures a second, as a camera gives them.
            if last_capture.elapsed() >= Duration::from_millis(33) {
                last_capture = Instant::now();
                h.cameras.capture("lens", &sent);
            }
        },
        |e| {
            if !tapped_video && let Some(t) = object(e, bob, "video") {
                let p = Arc::clone(&pictures);
                tapped_video = ljos_webrtc::tap_video(
                    e,
                    t,
                    Box::new(move |f| p.lock().unwrap().push(f.clone())),
                );
                assert!(tapped_video, "the received video track takes a tap");
            }
            if !tapped_audio && let Some(t) = object(e, bob, "audio") {
                let s = Arc::clone(&sound);
                tapped_audio = ljos_webrtc::tap_audio(
                    e,
                    t,
                    Box::new(move |pcm| s.lock().unwrap().extend_from_slice(pcm)),
                );
                assert!(tapped_audio, "the received audio track takes a tap");
            }
            pictures.lock().unwrap().len() >= 30 && sound.lock().unwrap().len() >= 2 * RATE as usize
        },
    );
    let pictures = std::mem::take(&mut *pictures.lock().unwrap());
    let sound = std::mem::take(&mut *sound.lock().unwrap());
    assert!(
        enough,
        "30 pictures and 2 s of sound arrive: {} pictures, {} samples; bob {}; warnings {:?}",
        pictures.len(),
        sound.len(),
        e.read_by_name(bob, "connectionState").to_js_string(),
        e.take_warnings()
    );

    let worst = pictures
        .iter()
        .map(|f| {
            assert_eq!((f.width(), f.height()), (W, H));
            psnr(&want, &f.clone().into_rgba().unwrap())
        })
        .fold(f64::INFINITY, f64::min);
    // The first 100 ms of sound are the decoder settling.
    let heard = &sound[RATE as usize / 10..];
    let snr = tone_snr(heard);
    let level = ljos_webrtc::audio::rms(heard);
    let want_level = f64::from(Tone::new(1000.0).sample(12)) / 2f64.sqrt();
    eprintln!(
        "UDP loopback: {} pictures, worst PSNR {worst:.1} dB; {} samples, SNR {snr:.1} dB, level {level:.3}",
        pictures.len(),
        sound.len()
    );
    assert!(worst > 30.0, "{worst} dB");
    assert!(snr > 15.0, "{snr} dB");
    assert!((level - want_level).abs() < 0.05, "{level}");

    for name in ["alice", "bob"] {
        let pc = find(e, root, name);
        let _ = e.invoke_by_name(pc, "close", &[]);
    }
    host.run_until(Duration::from_millis(300), |_| {}, |_| false);
    assert_eq!(
        e.next_timer_deadline(),
        None,
        "nothing is scheduled once both are closed"
    );
}

const SDP: &str = r#"
import QtQuick
import Ljos.WebRtc
Item {
    id: root
    property string offered: ""
    property string answered: ""
    property string failed: ""
    MediaTrack { id: voice; tone: 1000 }
    MediaTrack { id: picture; pattern: "bars" }
    function start(browser) {
        alice.addTrack(voice, ["call"])
        alice.addTrack(picture, ["call"])
        alice.offer = alice.createOffer({})
        bob.remote = bob.setRemoteDescription({ type: "offer", sdp: browser })
    }
    PeerConnection {
        id: alice
        property int offer: -1
        onResolved: (request, value) => { if (request === offer) root.offered = value.sdp }
        onRejected: (request, name, message) => root.failed += name + ": " + message + "; "
    }
    PeerConnection {
        id: bob
        property int remote: -1
        property int answer: -1
        onResolved: (request, value) => {
            if (request === remote) answer = createAnswer({})
            else if (request === answer) root.answered = value.sdp
        }
        onRejected: (request, name, message) => root.failed += name + ": " + message + "; "
    }
}
"#;

/// The lines of the media section of `kind` in `sdp`.
fn section<'a>(sdp: &'a str, kind: &str) -> Vec<&'a str> {
    let mut lines = sdp
        .lines()
        .skip_while(|l| !l.starts_with(&format!("m={kind} ")));
    let first = lines.next().into_iter();
    first
        .chain(lines.take_while(|l| !l.starts_with("m=")))
        .collect()
}

// What Ljós offers is what a browser is given: `chromium-offer.sdp` is
// what Chromium offered for a fake camera and microphone (Playwright's
// Chromium, 2026-12-06), and the offer printed here was given to the same
// Chromium: it applied it, answered recvonly with Opus on 111 and H.264 on
// 102 as its own Constrained Baseline (`profile-level-id=42e01f`, which
// `level-asymmetry-allowed` permits), and fired `track` for each section
// with the offer's track ids and stream.
#[test]
fn an_offer_says_h264_constrained_baseline_and_opus_and_a_browser_offer_is_answered() {
    let host = Host::new(ljos_webrtc::Network::Memory);
    let e = &host.e;
    let root = load(e, SDP);
    // Git keeps the file with LF; a browser's SDP ends its lines with CRLF.
    let browser = include_str!("chromium-offer.sdp")
        .replace("\r\n", "\n")
        .replace('\n', "\r\n");
    let _ = e
        .invoke_by_name(root, "start", &[Value::String(browser.into())])
        .unwrap_or_else(|err| panic!("start: {err}"));
    let read = |name: &str| {
        e.read_by_name(root, name)
            .to_js_string()
            .as_str()
            .to_owned()
    };
    host.run_until(
        Duration::from_secs(5),
        |_| {},
        |_| {
            (!read("offered").is_empty() && !read("answered").is_empty())
                || !read("failed").is_empty()
        },
    );
    let (offered, answered) = (read("offered"), read("answered"));
    eprintln!("--- Ljós's offer\n{offered}--- Ljós's answer to Chromium\n{answered}---");
    assert_eq!(read("failed"), "", "{:?}", e.take_warnings());

    let audio = section(&offered, "audio");
    let video = section(&offered, "video");
    assert!(audio.contains(&"a=rtpmap:111 opus/48000/2"), "{audio:#?}");
    assert!(video.contains(&"a=rtpmap:102 H264/90000"), "{video:#?}");
    assert!(
        video.contains(
            &"a=fmtp:102 level-asymmetry-allowed=1;packetization-mode=1;profile-level-id=42c01e"
        ),
        "{video:#?}"
    );
    assert!(
        !offered.contains("42e01f"),
        "what the encoder makes is 42c01e, and only that is claimed"
    );

    let audio = section(&answered, "audio");
    let video = section(&answered, "video");
    assert!(audio.contains(&"a=rtpmap:111 opus/48000/2"), "{audio:#?}");
    assert!(audio.contains(&"a=recvonly"), "{audio:#?}");
    assert!(video.contains(&"a=recvonly"), "{video:#?}");
    // What the decoder takes first: Chromium's own first H.264, Baseline
    // in packetization mode 1. rtc answers each H.264 of the offer by its
    // name alone, so the profiles it cannot decode are answered too (the
    // PR's follow-ups).
    assert!(
        video[0].starts_with("m=video 9 UDP/TLS/RTP/SAVPF 102 "),
        "{video:#?}"
    );
    assert!(
        video.contains(
            &"a=fmtp:102 level-asymmetry-allowed=1;packetization-mode=1;profile-level-id=42001f"
        ),
        "{video:#?}"
    );
}

const FAKES: &str = r#"
import QtQuick
import QtMultimedia
import Ljos.WebRtc
Item {
    component Peer: PeerConnection {
        property PeerConnection other
        property int offer: -1
        property int answer: -1
        property var video: null
        property AudioOutput speaker: null
        property RtpSender showed: null
        property RtpReceiver seen: null
        function call(tracks) {
            for (const t of tracks) { const s = addTrack(t, ["call"]); if (t.kind === "video") showed = s }
            offer = createOffer({})
        }
        onTrack: (receiver, track) => { if (track.kind === "audio") track.audioOutput = speaker; else { video = track; seen = receiver } }
        onIceCandidate: (candidate) => other.addIceCandidate(candidate)
        onResolved: (request, value) => {
            if (request === offer) { setLocalDescription(value); other.setRemoteDescription(value); other.answer = other.createAnswer({}) }
            if (request === answer) { setLocalDescription(value); other.setRemoteDescription(value) }
        }
        onRejected: (request, name, message) => console.warn(name + ": " + message)
    }
    Camera { id: lens; active: true }
    AudioInput { id: mic }
    AudioOutput { id: out }
    MediaTrack { id: picture; camera: lens }
    MediaTrack { id: voice; microphone: mic }
    function start() { alice.call([voice, picture]) }
    Peer { id: alice; objectName: "alice"; other: bob }
    Peer { id: bob; objectName: "bob"; other: alice; speaker: out }
}
"#;

/// The number a moving fake picture says along its bottom, read from its
/// sixteen cells.
fn picture_number(f: &VideoFrame) -> u64 {
    let (w, h) = (f.width(), f.height());
    let rgba = f.clone().into_rgba().unwrap();
    let y = h - h / 20;
    (0..16u32).fold(0, |n, cell| {
        let x = cell * w / 16 + w / 32;
        let at = ((y * w + x) * 4) as usize;
        (n << 1) | u64::from(rgba[at + 1] > 128)
    })
}

// Ljós's fake devices end to end, as `--fake-media-devices` gives them:
// the camera's moving picture and the default microphone's 440 Hz tone
// go over UDP, and the sound comes out of a speaker at 44.1 kHz.
#[test]
fn the_fake_camera_and_microphone_are_seen_and_heard_at_the_other_end() {
    let host = Host::new(ljos_webrtc::Network::Udp {
        addresses: vec![IpAddr::V4(Ipv4Addr::LOCALHOST)],
    });
    let e = &host.e;
    let _fakes = ljos_media::use_fake_devices(e);
    let speaker = ljos_media::use_fake_speaker(e, 44_100, 2);
    let root = load(e, FAKES);
    let alice = find(e, root, "alice");
    let bob = find(e, root, "bob");
    let started = Instant::now();
    let _ = e
        .invoke_by_name(root, "start", &[])
        .unwrap_or_else(|err| panic!("start: {err}"));

    // Each picture with when it arrived: a slow encoder shows as pictures
    // far apart whose numbers skip, a lost packet as no picture at all
    // while the sender's count goes on (the decoder waits for a keyframe).
    let pictures: Arc<Mutex<Vec<(Instant, VideoFrame)>>> = Arc::default();
    let mut played: Vec<f32> = Vec::new();
    let mut tapped = false;
    // What it is judged on is how many arrive, not how fast: on a runner
    // busy with other tests the encoder falls behind the camera and
    // skips pictures (#1108). The deadline is only for a call that never
    // works.
    let enough = host.run_until(
        Duration::from_secs(90),
        |_| {},
        |e| {
            played.extend(speaker.drain().into_iter().step_by(2));
            if !tapped && let Some(t) = object(e, bob, "video") {
                let p = Arc::clone(&pictures);
                tapped = ljos_webrtc::tap_video(
                    e,
                    t,
                    Box::new(move |f| p.lock().unwrap().push((Instant::now(), f.clone()))),
                );
            }
            pictures.lock().unwrap().len() >= 20 && played.len() >= 44_100 * 3 / 2
        },
    );
    let arrived = std::mem::take(&mut *pictures.lock().unwrap());
    let when: Vec<String> = arrived
        .iter()
        .map(|(at, f)| {
            format!(
                "{}@{}ms",
                picture_number(f),
                at.duration_since(started).as_millis()
            )
        })
        .collect();
    let count = |o: ObjectId, path: [&str; 2]| match object(e, o, path[0]) {
        Some(s) => e
            .read_by_name(s, path[1])
            .to_js_string()
            .as_str()
            .to_owned(),
        None => "none".to_owned(),
    };
    let ends = format!(
        "alice sent {} pictures in {} packets, bob received {} packets and decoded {} pictures",
        count(alice, ["showed", "framesEncoded"]),
        count(alice, ["showed", "packetsSent"]),
        count(bob, ["seen", "packetsReceived"]),
        count(bob, ["seen", "framesDecoded"]),
    );
    let pictures: Vec<VideoFrame> = arrived.into_iter().map(|(_, f)| f).collect();
    assert!(
        enough,
        "20 pictures and 1.5 s of sound arrive: {} pictures, {} samples after {:?}; \
         {ends}; pictures (number@arrival) {when:?}; warnings {:?}",
        pictures.len(),
        played.len(),
        started.elapsed(),
        e.take_warnings()
    );
    eprintln!(
        "fake devices: {ends} in {:?}; pictures (number@arrival) {when:?}",
        started.elapsed()
    );
    for f in &pictures {
        assert_eq!((f.width(), f.height()), MOVING_SIZE);
    }
    let numbers: Vec<u64> = pictures.iter().map(picture_number).collect();
    assert!(
        numbers.windows(2).all(|n| n[0] < n[1]),
        "the pictures arrive in order and none twice: {numbers:?}"
    );
    // What starts playing is the decoder settling, from rest.
    let heard = &played[44_100 / 2..];
    let snr = snr_in_windows(heard, 440.0, 44_100);
    let whole = snr_at(heard, 440.0, 44_100);
    let level = ljos_webrtc::audio::rms(heard);
    eprintln!(
        "fake devices: {} samples played, median SNR {snr:.1} dB \
         (over the whole {whole:.1} dB), level {level:.3}",
        played.len()
    );
    assert!(snr > 15.0, "{snr} dB");
    assert!((level - 0.354).abs() < 0.05, "{level}");

    for name in ["alice", "bob"] {
        let pc = find(e, root, name);
        let _ = e.invoke_by_name(pc, "close", &[]);
    }
    host.run_until(Duration::from_millis(300), |_| {}, |_| false);
    assert!(
        speaker.drain().is_empty(),
        "nothing plays once the call is closed"
    );
}
