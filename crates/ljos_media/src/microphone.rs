//! `AudioInput` and the system's microphones: sound captured from one of
//! them and handed to the program's Rust ([`tap_microphone`]) as it is
//! captured.
//!
//! The system's microphones are a [`MicrophoneService`]'s, installed per
//! engine with [`set_microphones`]. Without one the host's own is used:
//! cpal's input devices (the `audio` feature), or none when the host
//! sends sound nowhere ([`crate::use_null_audio`]) or has no audio
//! ([`NoMicrophones`]). A test installs [`FakeMicrophones`], whose
//! microphones hear a tone, paced by the engine's clock.
//!
//! Nothing records yet, so an `AudioInput` captures only while the
//! program taps it: the first tap opens its device, and dropping the last
//! closes it, so a microphone nobody listens to costs nothing. The
//! capture runs on the service's thread (cpal's, for the system's), and
//! each block of samples goes, on that thread, to every tap, scaled by
//! the input's `volume` and silent while it is `muted`. No sample
//! crosses to the Engine thread; a microphone lost while it captures says
//! so through the platform's inbox.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::{Rc, Weak};
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use ljos_engine::{
    Atom, Cx, Engine, EngineError, LjosObject, LogLevel, ObjectId, QtObject, Value, WeakEngine,
    ljos_impl,
};
use ljos_platform::{Permission, PermissionStatus, Platform, Post};
use ljos_runtime::{Time, TimerId};

use crate::camera::Capture;
use crate::devices::{AudioDevice, mode};
use crate::lock;

/// One of the system's microphones, as its service names it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MicrophoneInfo {
    /// What the service opens it by; unique among its microphones.
    pub id: String,
    pub description: String,
    /// The microphone an `AudioInput` uses unless told otherwise.
    pub is_default: bool,
}

/// The system's microphones. Asked on the Engine thread; a capture hands
/// its samples to [`MicrophoneSamples`] from any thread.
pub trait MicrophoneService {
    /// The microphones there are now.
    fn microphones(&self) -> Vec<MicrophoneInfo>;

    /// Starts capturing from `microphone`, until the [`Capture`] is
    /// dropped. `engine` is the one that asked, for a service paced by
    /// its clock; a real one captures on a thread of its own.
    ///
    /// # Errors
    /// Why the microphone cannot capture.
    fn open(
        &self,
        engine: &Engine,
        microphone: &MicrophoneInfo,
        samples: MicrophoneSamples,
    ) -> Result<Capture, String>;
}

/// A system with no microphones.
#[derive(Clone, Copy, Debug, Default)]
pub struct NoMicrophones;

impl MicrophoneService for NoMicrophones {
    fn microphones(&self) -> Vec<MicrophoneInfo> {
        Vec::new()
    }

    fn open(
        &self,
        _engine: &Engine,
        _microphone: &MicrophoneInfo,
        _samples: MicrophoneSamples,
    ) -> Result<Capture, String> {
        Err(NO_MICROPHONE.to_owned())
    }
}

const NO_MICROPHONE: &str = "No microphone detected";
const DISCONNECTED: &str = "The microphone was disconnected";

#[derive(Default)]
struct Installed(RefCell<Option<Rc<dyn MicrophoneService>>>);

/// Installs the system's microphones for `engine`, before anything that
/// uses them is loaded: an input made before keeps the device it chose,
/// but the new service opens it, by its id.
pub fn set_microphones(engine: &Engine, service: Rc<dyn MicrophoneService>) {
    *engine.extension::<Installed>().0.borrow_mut() = Some(service);
}

/// The microphones of `engine`: those installed, or the host's own.
pub fn microphones(engine: &Engine) -> Rc<dyn MicrophoneService> {
    let installed = engine.extension::<Installed>();
    let mut slot = installed.0.borrow_mut();
    Rc::clone(slot.get_or_insert_with(|| host_microphones(engine)))
}

fn host_microphones(engine: &Engine) -> Rc<dyn MicrophoneService> {
    // A host that sends sound nowhere runs on a clock of its own, which
    // a real microphone would not keep.
    if crate::sink::Audio::of(engine).is_forced_null() {
        return Rc::new(NoMicrophones);
    }
    #[cfg(feature = "audio")]
    return Rc::new(cpal_input::CpalMicrophones);
    #[cfg(not(feature = "audio"))]
    Rc::new(NoMicrophones)
}

// ------------------------------------------------------------ samples

/// A block of sound a microphone captured, as a tap is given it.
#[derive(Clone, Copy, Debug)]
pub struct AudioFrame<'a> {
    samples: &'a [f32],
    channels: u16,
    sample_rate: u32,
    position: u64,
}

impl<'a> AudioFrame<'a> {
    /// The samples, interleaved by channel, from -1 to 1, with the input's
    /// volume applied: all 0 while it is muted.
    pub fn samples(&self) -> &'a [f32] {
        self.samples
    }

    pub fn channels(&self) -> u16 {
        self.channels
    }

    /// Frames (one sample of every channel) a second.
    pub fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    /// How many frames the block holds.
    pub fn frames(&self) -> usize {
        self.samples.len() / usize::from(self.channels.max(1))
    }

    /// The frames the capture gave before this block: where it starts, on
    /// the capture's own clock.
    pub fn position(&self) -> u64 {
        self.position
    }

    /// How long the block lasts.
    pub fn duration(&self) -> Duration {
        let rate = u64::from(self.sample_rate.max(1));
        Duration::from_nanos(self.frames() as u64 * 1_000_000_000 / rate)
    }
}

/// A tap of Rust's, and the number its [`MicrophoneTap`] takes it away by.
type Tap = (u64, Box<dyn FnMut(&AudioFrame<'_>) + Send>);

#[derive(Default)]
struct Taps {
    list: Vec<Tap>,
    /// The samples with the gain applied, kept between blocks so a block
    /// allocates nothing once the first has been seen.
    scaled: Vec<f32>,
    /// The capture `position` counts for, and its frames so far.
    capture: u64,
    position: u64,
}

/// What an input shares with the threads its captures run on.
struct Shared {
    /// The capture whose samples are wanted; 0 while none is.
    current: AtomicU64,
    /// The gain the input asks for, as `f32` bits: 0 when muted.
    gain: AtomicU32,
    taps: Mutex<Taps>,
}

impl Default for Shared {
    fn default() -> Self {
        Shared {
            current: AtomicU64::new(0),
            gain: AtomicU32::new(1.0f32.to_bits()),
            taps: Mutex::default(),
        }
    }
}

static NEXT: AtomicU64 = AtomicU64::new(1);

/// Where one capture hands its samples, from any thread. Clones hand them
/// to the same place. Samples of a capture that was stopped go nowhere.
#[derive(Clone)]
pub struct MicrophoneSamples {
    shared: Arc<Shared>,
    capture: u64,
    input: ObjectId,
    post: Post,
}

impl std::fmt::Debug for MicrophoneSamples {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MicrophoneSamples")
            .field("input", &self.input)
            .field("live", &self.is_live())
            .finish()
    }
}

impl MicrophoneSamples {
    /// Whether the input still wants this capture's samples: a service may
    /// stop once it does not.
    pub fn is_live(&self) -> bool {
        self.shared.current.load(Ordering::Acquire) == self.capture
    }

    /// Hands `samples` (interleaved by `channels`, at `sample_rate`
    /// frames a second) to the input's taps, here on the calling thread.
    pub fn deliver(&self, samples: &[f32], channels: u16, sample_rate: u32) {
        if channels == 0 {
            return;
        }
        // Asked under the lock: cpal's last callback for a stopped capture
        // can still run beside the next capture's first, and one let in
        // after the next began would start its count over.
        let mut taps = lock(&self.shared.taps);
        if !self.is_live() {
            return;
        }
        let gain = f32::from_bits(self.shared.gain.load(Ordering::Relaxed));
        if taps.capture != self.capture {
            taps.capture = self.capture;
            taps.position = 0;
        }
        let Taps {
            list,
            scaled,
            position,
            ..
        } = &mut *taps;
        let block = if gain == 1.0 {
            samples
        } else {
            scaled.clear();
            scaled.extend(samples.iter().map(|s| s * gain));
            scaled.as_slice()
        };
        let frame = AudioFrame {
            samples: block,
            channels,
            sample_rate,
            position: *position,
        };
        for (_, tap) in list.iter_mut() {
            tap(&frame);
        }
        *position += frame.frames() as u64;
    }

    /// The microphone stopped capturing by itself (unplugged, taken by
    /// another application); `why` is said in the log.
    pub fn fail(&self, why: impl Into<String>) {
        if !self.is_live() {
            return;
        }
        let why = why.into();
        let (input, capture) = (self.input, self.capture);
        self.post
            .send(move |e: &Engine| lost(e, input, capture, &why));
    }
}

/// A tap on an input's samples, given each block on the thread that
/// captured it, until the tap is dropped.
pub struct MicrophoneTap {
    shared: std::sync::Weak<Shared>,
    id: u64,
    input: ObjectId,
    post: Post,
}

impl std::fmt::Debug for MicrophoneTap {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MicrophoneTap")
            .field("input", &self.input)
            .field("id", &self.id)
            .finish()
    }
}

impl Drop for MicrophoneTap {
    fn drop(&mut self) {
        let Some(shared) = self.shared.upgrade() else {
            return;
        };
        // Dropped once the lock is let go: a tap may own another
        // `MicrophoneTap` of this input, whose drop takes the lock too.
        let (removed, none_left) = {
            let mut taps = lock(&shared.taps);
            let removed = taps
                .list
                .iter()
                .position(|(id, _)| *id == self.id)
                .map(|at| taps.list.remove(at));
            (removed, taps.list.is_empty())
        };
        drop(removed);
        if none_left {
            // The capture is the Engine thread's to stop: this may be
            // dropped on any thread.
            let input = self.input;
            self.post.send(move |e: &Engine| {
                if !tapped(e, input) {
                    halt(e, input);
                }
            });
        }
    }
}

/// Why an input could not be tapped.
#[derive(Debug, thiserror::Error)]
pub enum MicrophoneTapError {
    #[error("{0:?} is no AudioInput")]
    NotAudioInput(ObjectId),
    #[error("the microphone permission is not granted")]
    NotPermitted,
}

/// Gives every block of sound `input` (an `AudioInput`) captures to
/// `tap`, on the capture's thread, for as long as the returned
/// [`MicrophoneTap`] lives; across a change of `device` too. The first
/// tap opens the input's device and dropping the last closes it.
///
/// A tap runs on the audio system's own thread, which must not wait: one
/// that does more than copy (encoding, say) hands the samples to a thread
/// of its own. A tap must not drop a [`MicrophoneTap`] of the same input
/// from inside. A microphone that cannot capture, or is lost, says why in
/// the log under `qt.multimedia`, and the tap hears nothing until the
/// input's device changes.
///
/// # Errors
/// `input` is not an `AudioInput`, or the system has not granted the
/// microphone permission ([`Permission::Microphone`]). Its status is only
/// read here, never asked for: a program requests `MicrophonePermission`
/// and taps once it is granted.
pub fn tap_microphone(
    engine: &Engine,
    input: ObjectId,
    tap: impl FnMut(&AudioFrame<'_>) + Send + 'static,
) -> Result<MicrophoneTap, MicrophoneTapError> {
    let (shared, completed) = engine
        .with::<AudioInput, _>(input, |a| {
            (Arc::clone(&a.run.shared), a.run.completed.get())
        })
        .map_err(|_| MicrophoneTapError::NotAudioInput(input))?;
    let platform = Platform::of(engine);
    if platform.permissions().status(Permission::Microphone) != PermissionStatus::Granted {
        return Err(MicrophoneTapError::NotPermitted);
    }
    let id = NEXT.fetch_add(1, Ordering::Relaxed);
    lock(&shared.taps).list.push((id, Box::new(tap)));
    if completed && !capturing(engine, input) {
        begin(engine, input);
    }
    Ok(MicrophoneTap {
        shared: Arc::downgrade(&shared),
        id,
        input,
        post: platform.poster(),
    })
}

// ------------------------------------------------------------ devices

/// The input devices this engine has handed out, by microphone id, with
/// what the service said of the microphone then: what an input opens is
/// looked up here by its device's id, so `AudioDevice` keeps only Qt's
/// fields.
#[derive(Default)]
struct Known(RefCell<HashMap<String, (ObjectId, MicrophoneInfo)>>);

fn device_of(e: &Engine, info: Option<&MicrophoneInfo>) -> Option<ObjectId> {
    let Some(info) = info else {
        return crate::devices::null_input(e);
    };
    let known = e.extension::<Known>();
    // A device's properties are constant, so a microphone the service now
    // describes otherwise (the default since the one before it went) is
    // a new device.
    let cached = known
        .0
        .borrow()
        .get(&info.id)
        .filter(|(id, was)| e.is_alive(*id) && was == info)
        .map(|(id, _)| *id);
    if cached.is_some() {
        return cached;
    }
    let device = AudioDevice {
        object: QtObject::default(),
        id: Atom::from(info.id.as_str()),
        description: Atom::from(info.description.as_str()),
        is_default: info.is_default,
        mode: mode::INPUT,
    };
    let id = e.create_native_incomplete(device, None).ok()?;
    let _ = e.complete(id);
    known
        .0
        .borrow_mut()
        .insert(info.id.clone(), (id, info.clone()));
    Some(id)
}

/// The system's microphones as devices, and the default among them (the
/// null device when there is none): the first listed when the system
/// names no default, as Qt has it.
pub(crate) fn audio_inputs(e: &Engine) -> (Vec<Value>, Option<ObjectId>) {
    let all = microphones(e).microphones();
    let inputs = all
        .iter()
        .filter_map(|i| device_of(e, Some(i)))
        .map(Value::Object)
        .collect();
    let default = all.iter().find(|i| i.is_default).or(all.first());
    (inputs, device_of(e, default))
}

// ------------------------------------------------------------ AudioInput

/// `AudioInput` (QtMultimedia): the device sound is captured from, and
/// the volume it is captured at.
#[derive(Debug, LjosObject)]
#[ljos(module = "QtMultimedia", name = "AudioInput", extends = QtObject)]
pub struct AudioInput {
    #[ljos(base)]
    pub object: QtObject,
    /// An input device opens the microphone with its id: one listed by
    /// `MediaDevices`, or one made elsewhere naming a microphone the
    /// service lists. One that names none captures nothing, and a tap
    /// says why in the log, naming the id.
    #[ljos(notify, object = "AudioDevice")]
    pub device: Option<ObjectId>,
    /// Linear, from 0 to 1; what is written outside is brought inside,
    /// a binding's results too, and the binding stays.
    #[ljos(notify, write = Self::volume_written)]
    pub volume: f64,
    #[ljos(notify)]
    pub muted: bool,
    #[ljos(skip)]
    run: Run,
}

impl Default for AudioInput {
    fn default() -> Self {
        AudioInput {
            object: QtObject::default(),
            device: None,
            volume: 1.0,
            muted: false,
            run: Run::default(),
        }
    }
}

#[derive(Default)]
struct Run {
    shared: Arc<Shared>,
    capture: Option<Capture>,
    completed: Cell<bool>,
}

impl std::fmt::Debug for Run {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Run")
            .field("capturing", &self.capture.is_some())
            .finish_non_exhaustive()
    }
}

#[ljos_impl]
impl AudioInput {
    #[ljos(invokable, name = "setVolume")]
    fn set_volume_js(cx: &Cx, volume: f64) -> Result<(), EngineError> {
        cx.set(AudioInput::VOLUME, volume)
    }

    #[ljos(invokable, name = "setMuted")]
    fn set_muted_js(cx: &Cx, muted: bool) -> Result<(), EngineError> {
        cx.set(AudioInput::MUTED, muted)
    }

    #[ljos(invokable, name = "setDevice")]
    fn set_device_js(cx: &Cx, device: Option<ObjectId>) -> Result<(), EngineError> {
        cx.set(AudioInput::DEVICE, device)
    }

    #[ljos(on_complete)]
    fn completed(cx: &Cx) -> Result<(), EngineError> {
        let (e, me) = (cx.engine, cx.this);
        // A binding that gives no device yet is kept: what it gives later
        // is captured from.
        if cx.get(AudioInput::DEVICE)?.is_none() && !e.is_bound(me, AudioInput::DEVICE.index) {
            cx.set(AudioInput::DEVICE, audio_inputs(e).1)?;
        }
        set_gain(e, me);
        e.watch(me, AudioInput::VOLUME.index, move |e, _| set_gain(e, me))?;
        e.watch(me, AudioInput::MUTED.index, move |e, _| set_gain(e, me))?;
        e.watch(me, AudioInput::DEVICE.index, move |e, _| {
            // The last tap's halt may still be on its way: a device given
            // in between is not opened for nobody.
            halt(e, me);
            if tapped(e, me) {
                begin(e, me);
            }
        })?;
        cx.with::<AudioInput, _>(|a| a.run.completed.set(true))?;
        if tapped(e, me) {
            begin(e, me);
        }
        Ok(())
    }
}

impl AudioInput {
    fn volume_written(&self, v: f64) -> Option<f64> {
        Some(if v.is_nan() { 0.0 } else { v.clamp(0.0, 1.0) })
    }
}

impl Drop for AudioInput {
    fn drop(&mut self) {
        set_current(&self.run.shared, 0);
    }
}

/// Hands the gain `volume` and `muted` ask for to the capture's thread.
fn set_gain(e: &Engine, me: ObjectId) {
    let muted = e.untrack(|| e.get(me, AudioInput::MUTED)).unwrap_or(false);
    let volume = e.untrack(|| e.get(me, AudioInput::VOLUME)).unwrap_or(1.0);
    let gain = if muted { 0.0 } else { volume as f32 };
    let _ = e.with::<AudioInput, _>(me, |a| {
        a.run.shared.gain.store(gain.to_bits(), Ordering::Relaxed);
    });
}

/// Says which capture the input wants samples from (0 for none), under
/// the taps' lock: a block `deliver` is handing over finishes first, and
/// none of a capture this stops gets in after.
fn set_current(shared: &Shared, capture: u64) {
    let _taps = lock(&shared.taps);
    shared.current.store(capture, Ordering::Release);
}

fn tapped(e: &Engine, me: ObjectId) -> bool {
    e.with::<AudioInput, _>(me, |a| !lock(&a.run.shared.taps).list.is_empty())
        .unwrap_or(false)
}

fn capturing(e: &Engine, me: ObjectId) -> bool {
    e.with::<AudioInput, _>(me, |a| a.run.capture.is_some())
        .unwrap_or(false)
}

/// The microphone the input's device names: the one this engine handed
/// the device out for, else (a device made elsewhere) the one the
/// service lists by its id now. Why there is none otherwise.
fn chosen(e: &Engine, me: ObjectId) -> Result<MicrophoneInfo, String> {
    let id = e
        .untrack(|| e.get(me, AudioInput::DEVICE))
        .ok()
        .flatten()
        .and_then(|device| {
            e.with::<AudioDevice, _>(device, |d| (d.mode == mode::INPUT).then(|| d.id.clone()))
                .ok()
                .flatten()
        })
        .ok_or_else(|| NO_MICROPHONE.to_owned())?;
    if let Some((_, info)) = e.extension::<Known>().0.borrow().get(id.as_str()) {
        return Ok(info.clone());
    }
    microphones(e)
        .microphones()
        .into_iter()
        .find(|m| m.id == id.as_str())
        .ok_or_else(|| format!("no microphone has the id \"{}\"", id.as_str()))
}

fn warn(e: &Engine, why: &str) {
    e.log(
        LogLevel::Warning,
        crate::CATEGORY,
        format!("AudioInput: {why}"),
    );
}

/// Starts capturing; whether it did. One that cannot says why in the log.
fn begin(e: &Engine, me: ObjectId) -> bool {
    let info = match chosen(e, me) {
        Ok(info) => info,
        Err(why) => {
            warn(e, &why);
            return false;
        }
    };
    let Ok(shared) = e.with::<AudioInput, _>(me, |a| Arc::clone(&a.run.shared)) else {
        return false;
    };
    let capture = NEXT.fetch_add(1, Ordering::Relaxed);
    set_current(&shared, capture);
    let samples = MicrophoneSamples {
        shared: Arc::clone(&shared),
        capture,
        input: me,
        post: Platform::of(e).poster(),
    };
    match microphones(e).open(e, &info, samples) {
        Ok(running) => {
            let _ = e.with_mut::<AudioInput, _>(me, |a| a.run.capture = Some(running));
            true
        }
        Err(why) => {
            set_current(&shared, 0);
            warn(e, &format!("{}: {why}", info.description));
            false
        }
    }
}

/// Stops capturing; whether it was.
fn halt(e: &Engine, me: ObjectId) -> bool {
    let capture = e
        .with_mut::<AudioInput, _>(me, |a| {
            set_current(&a.run.shared, 0);
            a.run.capture.take()
        })
        .ok()
        .flatten();
    // Dropped outside the borrow: a service may join its thread.
    capture.is_some()
}

/// A capture's microphone was lost.
fn lost(e: &Engine, me: ObjectId, capture: u64, why: &str) {
    let live = e
        .with::<AudioInput, _>(me, |a| {
            a.run.shared.current.load(Ordering::Acquire) == capture
        })
        .unwrap_or(false);
    if live {
        halt(e, me);
        warn(e, why);
    }
}

// ------------------------------------------------------------ FakeMicrophones

/// The rate a fake microphone captures at, and how often it hands over
/// what it heard: 10 ms blocks of 48 kHz, as WebRTC's audio is framed.
const FAKE_RATE: u32 = 48_000;
const FAKE_BLOCK: Duration = Duration::from_millis(10);

/// Microphones a test gives the system, each hearing a steady tone, mono
/// at 48 kHz. A capture hands over what was heard every 10 ms of the
/// engine's clock, on the Engine thread, so a test's virtual clock says
/// exactly how much is heard. Clones are the same microphones.
#[derive(Clone, Default)]
pub struct FakeMicrophones(Rc<FakeState>);

struct FakeMicrophone {
    info: MicrophoneInfo,
    hertz: f64,
    level: f32,
}

#[derive(Default)]
struct FakeState {
    microphones: RefCell<Vec<FakeMicrophone>>,
    open: RefCell<Vec<FakeRun>>,
    next: Cell<u64>,
}

struct FakeRun {
    n: u64,
    name: String,
    samples: MicrophoneSamples,
    started: Time,
    heard: u64,
    timer: Option<TimerId>,
}

impl std::fmt::Debug for FakeMicrophones {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FakeMicrophones")
            .field("microphones", &self.0.microphones.borrow().len())
            .field("open", &self.0.open.borrow().len())
            .finish()
    }
}

struct FakeCapture {
    state: Weak<FakeState>,
    n: u64,
    engine: WeakEngine,
}

impl Drop for FakeCapture {
    fn drop(&mut self) {
        let Some(state) = self.state.upgrade() else {
            return;
        };
        let gone: Vec<FakeRun> = state
            .open
            .borrow_mut()
            .extract_if(.., |r| r.n == self.n)
            .collect();
        if let Some(engine) = self.engine.upgrade() {
            for timer in gone.iter().filter_map(|r| r.timer) {
                engine.cancel_call(timer);
            }
        }
    }
}

impl FakeMicrophones {
    /// The system has a microphone called `name` that hears a tone of
    /// `hertz` at `level` (its peak, from 0 to 1); the first is the
    /// default.
    pub fn add(&self, name: &str, hertz: f64, level: f32) {
        self.add_with_id(name, name, hertz, level);
    }

    /// As [`FakeMicrophones::add`], with an id other than its name: the
    /// id a test names it by, the name (description) it is listed with.
    pub fn add_with_id(&self, id: &str, name: &str, hertz: f64, level: f32) {
        let mut microphones = self.0.microphones.borrow_mut();
        let is_default = microphones.is_empty();
        microphones.push(FakeMicrophone {
            info: MicrophoneInfo {
                id: id.to_owned(),
                description: name.to_owned(),
                is_default,
            },
            hertz,
            level,
        });
    }

    /// The microphone `name` is unplugged: it is no longer listed, and
    /// its captures stop; the first left is the default. Whether there
    /// was such a microphone.
    pub fn disconnect(&self, name: &str) -> bool {
        let mut microphones = self.0.microphones.borrow_mut();
        let before = microphones.len();
        microphones.retain(|m| m.info.id != name);
        let found = microphones.len() != before;
        if !microphones.iter().any(|m| m.info.is_default)
            && let Some(first) = microphones.first_mut()
        {
            first.info.is_default = true;
        }
        drop(microphones);
        // The timers stay armed until the input drops the capture, and
        // hear nothing: the run is gone from `open`.
        let open: Vec<FakeRun> = self
            .0
            .open
            .borrow_mut()
            .extract_if(.., |r| r.name == name)
            .collect();
        for run in open {
            run.samples.fail(DISCONNECTED);
        }
        found
    }

    /// The names of the microphones capturing now, once for each capture.
    pub fn capturing(&self) -> Vec<String> {
        self.0
            .open
            .borrow()
            .iter()
            .map(|r| r.name.clone())
            .collect()
    }

    /// Hands a run what its microphone heard up to now, and wakes it again
    /// a block later.
    fn hear(state: &Rc<FakeState>, n: u64, e: &Engine) {
        let now = e.now();
        let block = {
            let mut open = state.open.borrow_mut();
            let Some(run) = open.iter_mut().find(|r| r.n == n) else {
                return;
            };
            let Some(tone) = state
                .microphones
                .borrow()
                .iter()
                .find(|m| m.info.id == run.name)
                .map(|m| (m.hertz, m.level))
            else {
                return;
            };
            // Whole blocks only, however late the timer fires, as a device
            // hands its sound over: a tap is never more than one behind.
            let blocks = now.saturating_since(run.started).as_micros() / FAKE_BLOCK.as_micros();
            let per_block = u128::from(FAKE_RATE) * FAKE_BLOCK.as_micros() / 1_000_000;
            let due = (blocks * per_block) as u64;
            let block = tone_block(tone, run.heard, due);
            run.heard = due;
            let weak = Rc::downgrade(state);
            run.timer = Some(e.call_at(now.saturating_add(FAKE_BLOCK), move |e| {
                if let Some(state) = weak.upgrade() {
                    FakeMicrophones::hear(&state, n, e);
                }
            }));
            (block, run.samples.clone())
        };
        // Delivered with `open` let go: a tap may look at the microphones.
        let (block, samples) = block;
        if !block.is_empty() {
            samples.deliver(&block, 1, FAKE_RATE);
        }
    }
}

/// Frames `from..to` of a sine of `hertz` peaking at `level`, at
/// [`FAKE_RATE`]: continuous across blocks, as it is counted from the
/// capture's start.
fn tone_block((hertz, level): (f64, f32), from: u64, to: u64) -> Vec<f32> {
    let step = std::f64::consts::TAU * hertz / f64::from(FAKE_RATE);
    (from..to)
        .map(|i| ((i as f64 * step).sin() as f32) * level)
        .collect()
}

impl MicrophoneService for FakeMicrophones {
    fn microphones(&self) -> Vec<MicrophoneInfo> {
        self.0
            .microphones
            .borrow()
            .iter()
            .map(|m| m.info.clone())
            .collect()
    }

    fn open(
        &self,
        engine: &Engine,
        microphone: &MicrophoneInfo,
        samples: MicrophoneSamples,
    ) -> Result<Capture, String> {
        if !self
            .0
            .microphones
            .borrow()
            .iter()
            .any(|m| m.info.id == microphone.id)
        {
            return Err(NO_MICROPHONE.to_owned());
        }
        let n = self.0.next.get() + 1;
        self.0.next.set(n);
        let started = engine.now();
        let weak = Rc::downgrade(&self.0);
        let timer = engine.call_at(started.saturating_add(FAKE_BLOCK), move |e| {
            if let Some(state) = weak.upgrade() {
                FakeMicrophones::hear(&state, n, e);
            }
        });
        self.0.open.borrow_mut().push(FakeRun {
            n,
            name: microphone.id.clone(),
            samples,
            started,
            heard: 0,
            timer: Some(timer),
        });
        Ok(Capture::new(FakeCapture {
            state: Rc::downgrade(&self.0),
            n,
            engine: engine.downgrade(),
        }))
    }
}

// ------------------------------------------------------------ cpal

#[cfg(feature = "audio")]
mod cpal_input {
    use std::sync::mpsc;

    use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
    use cpal::{FromSample, SampleFormat, SizedSample};

    use super::{Capture, MicrophoneInfo, MicrophoneSamples, MicrophoneService};
    use ljos_engine::Engine;

    /// The rate asked for when the device has it: what WebRTC's audio
    /// runs at, so nothing between here and an encoder resamples.
    const PREFERRED_RATE: u32 = 48_000;

    /// cpal's input devices on its default host.
    pub(super) struct CpalMicrophones;

    impl MicrophoneService for CpalMicrophones {
        fn microphones(&self) -> Vec<MicrophoneInfo> {
            let host = cpal::default_host();
            let default = host
                .default_input_device()
                .and_then(|d| d.id().ok())
                .map(|id| id.to_string());
            let Ok(devices) = host.input_devices() else {
                return Vec::new();
            };
            devices
                .filter_map(|d| {
                    let id = d.id().ok()?.to_string();
                    if !is_microphone(&id) {
                        return None;
                    }
                    let description = d
                        .description()
                        .map(|d| d.name().to_owned())
                        .unwrap_or_else(|_| id.clone());
                    Some(MicrophoneInfo {
                        is_default: default.as_deref() == Some(id.as_str()),
                        id,
                        description,
                    })
                })
                .collect()
        }

        fn open(
            &self,
            _engine: &Engine,
            microphone: &MicrophoneInfo,
            samples: MicrophoneSamples,
        ) -> Result<Capture, String> {
            let id: cpal::DeviceId = microphone
                .id
                .parse()
                .map_err(|_| super::NO_MICROPHONE.to_owned())?;
            let (stop, stopped) = mpsc::channel::<()>();
            // The stream lives on a thread of its own, as the output's
            // does: dropping the capture's sender ends it. Opening happens
            // there too, so a slow device keeps the Engine thread waiting
            // for nothing; one that cannot open says so through `fail`.
            std::thread::Builder::new()
                .name("ljos-microphone".to_owned())
                .spawn(move || {
                    // The last tap may have let go while this thread was
                    // starting or the device opening: a capture stopped
                    // by then is never played.
                    let stopped_now = || {
                        !samples.is_live()
                            || matches!(stopped.try_recv(), Err(mpsc::TryRecvError::Disconnected))
                    };
                    if stopped_now() {
                        return;
                    }
                    let stream = match build(&id, samples.clone()) {
                        Ok(stream) => stream,
                        Err(why) => return samples.fail(why),
                    };
                    if stopped_now() {
                        return;
                    }
                    if let Err(why) = stream.play() {
                        return samples.fail(why.to_string());
                    }
                    // Woken only when the capture is dropped.
                    let _ = stopped.recv();
                })
                .map_err(|e| e.to_string())?;
            Ok(Capture::new(stop))
        }
    }

    /// Whether a device cpal lists for input is one a person would call a
    /// microphone. ALSA lists every PCM it can open for capture: plugins
    /// (`null`, `jack`, rate converters) and each card several times over
    /// (`front`, `hw`, `plughw`, `usbstream`). Its `default` (on most
    /// desktops the sound server's choice) and one `sysdefault` a card
    /// stand for them all. Other hosts list sources and keep them all.
    pub(super) fn is_microphone(id: &str) -> bool {
        match id.strip_prefix("alsa:") {
            Some(pcm) => pcm == "default" || pcm.starts_with("sysdefault:"),
            None => true,
        }
    }

    /// The device listed under `id`. ALSA's own lookup adds `,DEV=0` to a
    /// card's id before comparing, which the id it listed may not have, so
    /// the listed id is looked for first.
    fn device(id: &cpal::DeviceId) -> Option<cpal::Device> {
        let host = cpal::default_host();
        host.input_devices()
            .ok()
            .and_then(|mut all| all.find(|d| d.id().ok().as_ref() == Some(id)))
            .or_else(|| host.device_by_id(id))
    }

    /// The sample formats converted to `f32` here.
    fn converted(format: SampleFormat) -> bool {
        matches!(
            format,
            SampleFormat::F32
                | SampleFormat::I16
                | SampleFormat::U16
                | SampleFormat::I32
                | SampleFormat::I8
                | SampleFormat::U8
        )
    }

    fn build(id: &cpal::DeviceId, samples: MicrophoneSamples) -> Result<cpal::Stream, String> {
        let device = device(id).ok_or_else(|| super::NO_MICROPHONE.to_owned())?;
        let default = device.default_input_config().map_err(|e| e.to_string())?;
        let all: Vec<_> = device
            .supported_input_configs()
            .map(Iterator::collect)
            .unwrap_or_default();
        let at_preferred = |c: &&cpal::SupportedStreamConfigRange| {
            (c.min_sample_rate()..=c.max_sample_rate()).contains(&PREFERRED_RATE)
        };
        // The device's own format and channels at 48 kHz; else any format
        // converted here, at 48 kHz when it has it. A default in a format
        // not converted (24-bit, say) does not leave a device that also
        // gives one without sound.
        let chosen = all
            .iter()
            .filter(at_preferred)
            .find(|c| {
                c.sample_format() == default.sample_format() && c.channels() == default.channels()
            })
            .map(|c| c.with_sample_rate(PREFERRED_RATE))
            .filter(|c| converted(c.sample_format()))
            .or_else(|| converted(default.sample_format()).then_some(default))
            .or_else(|| {
                all.iter()
                    .filter(|c| converted(c.sample_format()))
                    .find(at_preferred)
                    .map(|c| c.with_sample_rate(PREFERRED_RATE))
            })
            .or_else(|| {
                all.iter()
                    .find(|c| converted(c.sample_format()))
                    .map(|c| c.with_max_sample_rate())
            })
            .ok_or_else(|| {
                format!(
                    "no sample format it can give is read (it gives {})",
                    default.sample_format()
                )
            })?;
        let format = chosen.sample_format();
        let config = chosen.config();
        match format {
            SampleFormat::F32 => stream::<f32>(&device, config, samples),
            SampleFormat::I16 => stream::<i16>(&device, config, samples),
            SampleFormat::U16 => stream::<u16>(&device, config, samples),
            SampleFormat::I32 => stream::<i32>(&device, config, samples),
            SampleFormat::I8 => stream::<i8>(&device, config, samples),
            SampleFormat::U8 => stream::<u8>(&device, config, samples),
            other => Err(format!("unsupported sample format {other}")),
        }
    }

    fn stream<T>(
        device: &cpal::Device,
        config: cpal::StreamConfig,
        samples: MicrophoneSamples,
    ) -> Result<cpal::Stream, String>
    where
        T: SizedSample,
        f32: FromSample<T>,
    {
        let (channels, rate) = (config.channels, config.sample_rate);
        let lost = samples.clone();
        // Converted into a buffer kept across callbacks: the audio thread
        // allocates only while blocks grow.
        let mut floats: Vec<f32> = Vec::new();
        device
            .build_input_stream::<T, _, _>(
                config,
                move |data: &[T], _| {
                    floats.clear();
                    floats.extend(data.iter().map(|s| s.to_sample::<f32>()));
                    samples.deliver(&floats, channels, rate);
                },
                move |err: cpal::Error| {
                    if err.kind() == cpal::ErrorKind::DeviceNotAvailable {
                        lost.fail(super::DISCONNECTED);
                    }
                },
                None,
            )
            .map_err(|e| e.to_string())
    }

    #[cfg(test)]
    mod tests {
        use super::is_microphone;

        #[test]
        fn alsa_lists_its_default_and_one_device_a_card() {
            let listed: Vec<&str> = [
                "alsa:null",
                "alsa:jack",
                "alsa:speexrate",
                "alsa:pipewire",
                "alsa:default",
                "alsa:usbstream:CARD=Generic",
                "alsa:sysdefault:CARD=Generic_1",
                "alsa:front:CARD=Generic_1,DEV=0",
                "alsa:hw:CARD=1,DEV=0",
                "alsa:plughw:CARD=1,DEV=0",
                "coreaudio:BuiltInMicrophoneDevice",
            ]
            .into_iter()
            .filter(|id| is_microphone(id))
            .collect();
            assert_eq!(
                listed,
                [
                    "alsa:default",
                    "alsa:sysdefault:CARD=Generic_1",
                    "coreaudio:BuiltInMicrophoneDevice"
                ]
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Rig {
        engine: Engine,
        microphones: FakeMicrophones,
        input: ObjectId,
        warned: Rc<RefCell<Vec<String>>>,
    }

    impl Rig {
        fn new() -> Self {
            let engine = Engine::new();
            ljos_quick::register(&engine);
            crate::register(&engine);
            let microphones = FakeMicrophones::default();
            microphones.add("Desk microphone", 440.0, 0.5);
            microphones.add("Headset", 220.0, 0.8);
            set_microphones(&engine, Rc::new(microphones.clone()));
            let warned = Rc::new(RefCell::new(Vec::new()));
            let log = Rc::clone(&warned);
            engine.set_log_handler(move |entry| log.borrow_mut().push(entry.message.clone()));
            let input = engine
                .create_native_incomplete(AudioInput::default(), None)
                .unwrap();
            engine.complete(input).unwrap();
            Self {
                engine,
                microphones,
                input,
                warned,
            }
        }

        /// An input device made here rather than handed out by
        /// `MediaDevices`, as a program may make one.
        fn choose(&self, id: &str) {
            let device = AudioDevice {
                id: Atom::from(id),
                description: Atom::from(id),
                mode: mode::INPUT,
                ..AudioDevice::default()
            };
            let device = self.engine.create_native_incomplete(device, None).unwrap();
            self.engine.complete(device).unwrap();
            self.engine
                .set(self.input, AudioInput::DEVICE, Some(device))
                .unwrap();
        }
    }

    #[test]
    fn a_device_made_elsewhere_opens_the_microphone_its_id_names() {
        let rig = Rig::new();
        rig.choose("Headset");
        let _tap = tap_microphone(&rig.engine, rig.input, |_| {}).unwrap();
        assert_eq!(rig.microphones.capturing(), ["Headset"]);
    }

    #[test]
    fn a_device_naming_no_microphone_says_which_id_it_named() {
        let rig = Rig::new();
        rig.choose("Gone");
        let _tap = tap_microphone(&rig.engine, rig.input, |_| {}).unwrap();
        assert!(rig.microphones.capturing().is_empty());
        assert_eq!(
            *rig.warned.borrow(),
            ["AudioInput: no microphone has the id \"Gone\""]
        );
    }
}
