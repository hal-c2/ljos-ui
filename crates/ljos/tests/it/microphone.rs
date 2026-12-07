//! What a microphone captures reaches Rust through a tap, as samples, and
//! `MediaDevices` lists the system's microphones.

use crate::common;

use std::rc::Rc;
use std::sync::{Arc, Mutex};

use ljos::media::{FakeMicrophones, set_microphones, tap_microphone};
use ljos::prelude::*;
use ljos_runtime::{Clock as _, VirtualClock};

const MAIN: &str = r#"
import QtQuick
import QtMultimedia
Item {
    property alias input: input
    MediaDevices { id: devices }
    readonly property string listed: devices.audioInputs.map(d => d.description + (d.isDefault ? "*" : "")).join(",")
    readonly property bool usesDefault: input.device === devices.defaultAudioInput
    AudioInput { id: input }
    CaptureSession { audioInput: input }
    function useSecond() { input.setDevice(devices.audioInputs[1]) }
}
"#;

/// What a tap has heard: frames, and the loudest sample.
#[derive(Debug, Default, Clone, Copy, PartialEq)]
struct Heard {
    frames: usize,
    loudest: f32,
}

struct Rig {
    engine: Engine,
    clock: Arc<VirtualClock>,
    microphones: FakeMicrophones,
    root: ObjectId,
    input: ObjectId,
}

impl Rig {
    fn new() -> Self {
        let engine = ljos::engine();
        let clock = Arc::new(VirtualClock::new());
        engine.set_clock(Rc::new(Arc::clone(&clock)));
        let microphones = FakeMicrophones::default();
        microphones.add("Desk microphone", 440.0, 0.5);
        microphones.add("Headset", 220.0, 0.8);
        set_microphones(&engine, Rc::new(microphones.clone()));
        let root = common::create_main(&engine, MAIN);
        let input = engine.read_by_name(root, "input").as_object().unwrap();
        Self {
            engine,
            clock,
            microphones,
            root,
            input,
        }
    }

    fn pass(&self, ms: u64) {
        self.clock.advance_ms(ms);
        self.engine.advance_timers(self.clock.now());
        Platform::of(&self.engine).deliver(&self.engine);
    }

    fn tap(&self) -> (ljos::media::MicrophoneTap, Arc<Mutex<Heard>>) {
        let heard = Arc::new(Mutex::new(Heard::default()));
        let log = Arc::clone(&heard);
        let tap = tap_microphone(&self.engine, self.input, move |frame| {
            assert_eq!((frame.channels(), frame.sample_rate()), (1, 48_000));
            let mut heard = log.lock().unwrap();
            heard.frames += frame.frames();
            for s in frame.samples() {
                heard.loudest = heard.loudest.max(s.abs());
            }
        })
        .unwrap();
        (tap, heard)
    }
}

fn near(a: f32, b: f32) -> bool {
    (a - b).abs() < 0.005
}

#[test]
fn media_devices_lists_the_microphones_and_an_input_uses_the_default() {
    let rig = Rig::new();
    assert_eq!(
        rig.engine.read_by_name(rig.root, "listed").to_js_string(),
        "Desk microphone*,Headset"
    );
    assert_eq!(
        rig.engine.read_by_name(rig.root, "usesDefault"),
        Value::Bool(true)
    );
}

#[test]
fn volume_and_mute_change_what_the_tap_hears() {
    let rig = Rig::new();
    let (_tap, heard) = rig.tap();
    rig.pass(100);
    {
        let h = *heard.lock().unwrap();
        assert_eq!(h.frames, 4_800);
        assert!(near(h.loudest, 0.5), "{h:?}");
    }

    rig.engine
        .write_by_name(rig.input, "volume", Value::Real(0.5))
        .unwrap();
    *heard.lock().unwrap() = Heard::default();
    rig.pass(50);
    assert!(near(heard.lock().unwrap().loudest, 0.25));

    rig.engine
        .write_by_name(rig.input, "muted", Value::Bool(true))
        .unwrap();
    *heard.lock().unwrap() = Heard::default();
    rig.pass(50);
    // Muted is silence, still counted: the capture goes on.
    assert_eq!(
        *heard.lock().unwrap(),
        Heard {
            frames: 2_400,
            loudest: 0.0
        }
    );

    rig.engine
        .invoke_by_name(rig.input, "setMuted", &[Value::Bool(false)])
        .unwrap();
    *heard.lock().unwrap() = Heard::default();
    rig.pass(50);
    assert!(near(heard.lock().unwrap().loudest, 0.25));
}

#[test]
fn the_microphone_captures_only_while_tapped() {
    let rig = Rig::new();
    rig.pass(50);
    assert!(rig.microphones.capturing().is_empty());
    let (tap, heard) = rig.tap();
    assert_eq!(rig.microphones.capturing(), ["Desk microphone"]);
    drop(tap);
    rig.pass(50);
    assert!(rig.microphones.capturing().is_empty());
    assert_eq!(heard.lock().unwrap().frames, 0);
}

#[test]
fn a_changed_device_is_captured_from_instead() {
    let rig = Rig::new();
    let (_tap, heard) = rig.tap();
    rig.pass(20);
    rig.engine
        .invoke_by_name(rig.root, "useSecond", &[])
        .unwrap();
    assert_eq!(rig.microphones.capturing(), ["Headset"]);
    *heard.lock().unwrap() = Heard::default();
    rig.pass(50);
    assert!(near(heard.lock().unwrap().loudest, 0.8));
}

#[test]
fn only_an_audio_input_can_be_tapped() {
    let rig = Rig::new();
    assert!(tap_microphone(&rig.engine, rig.root, |_| {}).is_err());
}
