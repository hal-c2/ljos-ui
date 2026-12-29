//! Where sound goes: the system's default output through cpal, or a null
//! sink. A voice is one sound playing (a `SoundEffect`'s clip, a
//! `MediaPlayer`'s stream). The device's callback mixes the voices and
//! counts the frames each has played, which is the media clock while a
//! device plays (ARCHITECTURE.md §7.6).
//!
//! The stream runs only while a voice is in it: the last voice to go
//! pauses it, or closes it where it cannot be paused, so a silent
//! application leaves the device alone.

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, VecDeque};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, PoisonError, Weak, mpsc};

use ljos_engine::Engine;

use crate::lock;

/// What the device plays, in its own rate and channel count.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Format {
    pub rate: u32,
    pub channels: u16,
}

/// A sound decoded whole for the device, interleaved. In a `Vec`, so that
/// a `Weak` to it holds a few bytes, not the sound, once the last user
/// has let it go.
pub(crate) type Clip = Arc<Vec<f32>>;

/// One sound playing.
#[derive(Debug)]
pub(crate) struct Voice {
    gain: AtomicU32,
    /// Frames played (silence while starved not counted).
    played: AtomicU64,
    done: AtomicBool,
    data: Mutex<VoiceData>,
}

// Only a device mixes; the null sink counts no frames.
#[cfg_attr(not(feature = "audio"), allow(dead_code))]
#[derive(Debug)]
enum VoiceData {
    /// A whole clip, played `loops` more times after this one (`-1`:
    /// for ever).
    Clip {
        samples: Clip,
        at: usize,
        loops: i32,
    },
    /// What a decoder feeds, interleaved.
    Stream { ring: VecDeque<f32> },
}

/// How much a stream voice holds before its feeder waits, in seconds.
pub(crate) const STREAM_AHEAD: f64 = 0.4;

impl Voice {
    pub(crate) fn clip(samples: Clip, loops: i32, gain: f32) -> Arc<Voice> {
        Arc::new(Voice {
            gain: AtomicU32::new(gain.to_bits()),
            played: AtomicU64::new(0),
            done: AtomicBool::new(false),
            data: Mutex::new(VoiceData::Clip {
                samples,
                at: 0,
                loops,
            }),
        })
    }

    pub(crate) fn stream(gain: f32) -> Arc<Voice> {
        Arc::new(Voice {
            gain: AtomicU32::new(gain.to_bits()),
            played: AtomicU64::new(0),
            done: AtomicBool::new(false),
            data: Mutex::new(VoiceData::Stream {
                ring: VecDeque::new(),
            }),
        })
    }

    pub(crate) fn set_gain(&self, gain: f32) {
        self.gain.store(gain.to_bits(), Ordering::Relaxed);
    }

    /// Frames the device has played of this voice.
    pub(crate) fn played(&self) -> u64 {
        self.played.load(Ordering::Relaxed)
    }

    pub(crate) fn stop(&self) {
        self.done.store(true, Ordering::Relaxed);
    }

    pub(crate) fn is_done(&self) -> bool {
        self.done.load(Ordering::Relaxed)
    }

    /// Samples (not frames) waiting in a stream voice.
    pub(crate) fn queued(&self) -> usize {
        match &*lock(&self.data) {
            VoiceData::Stream { ring } => ring.len(),
            VoiceData::Clip { .. } => 0,
        }
    }

    pub(crate) fn push(&self, interleaved: &[f32]) {
        if let VoiceData::Stream { ring } = &mut *lock(&self.data) {
            ring.extend(interleaved.iter().copied());
        }
    }

    /// [`Voice::push`] for sound that comes as it happens (a call): what
    /// is more than `most` samples behind is dropped, oldest first, so a
    /// sender a little faster than the device never builds up a delay.
    pub(crate) fn push_live(&self, interleaved: &[f32], most: usize) {
        if let VoiceData::Stream { ring } = &mut *lock(&self.data) {
            ring.extend(interleaved.iter().copied());
            let over = ring.len().saturating_sub(most);
            ring.drain(..over);
        }
    }

    /// Adds this voice into `out` (interleaved, `channels` wide). Never
    /// waits: a voice its feeder holds is skipped for this buffer.
    #[cfg_attr(not(feature = "audio"), allow(dead_code))]
    fn mix_into(&self, out: &mut [f32], channels: usize) {
        if self.is_done() {
            return;
        }
        let Ok(mut data) = self.data.try_lock() else {
            return;
        };
        self.mix_held(&mut data, out, channels);
    }

    fn mix_held(&self, data: &mut VoiceData, out: &mut [f32], channels: usize) {
        let gain = f32::from_bits(self.gain.load(Ordering::Relaxed));
        let mut frames = 0u64;
        match data {
            VoiceData::Clip { samples, at, loops } => {
                for frame in out.chunks_mut(channels) {
                    if *at >= samples.len() {
                        if *loops == 0 {
                            self.done.store(true, Ordering::Relaxed);
                            break;
                        }
                        if *loops > 0 {
                            *loops -= 1;
                        }
                        *at = 0;
                    }
                    for s in frame.iter_mut() {
                        *s += samples.get(*at).copied().unwrap_or(0.0) * gain;
                        *at += 1;
                    }
                    frames += 1;
                }
            }
            VoiceData::Stream { ring } => {
                for frame in out.chunks_mut(channels) {
                    if ring.len() < channels {
                        break;
                    }
                    for s in frame.iter_mut() {
                        *s += ring.pop_front().unwrap_or(0.0) * gain;
                    }
                    frames += 1;
                }
            }
        }
        self.played.fetch_add(frames, Ordering::Relaxed);
    }
}

/// The voices one device mixes.
#[cfg_attr(not(feature = "audio"), allow(dead_code))]
#[derive(Debug, Default)]
pub(crate) struct Mixer {
    voices: Mutex<Vec<Arc<Voice>>>,
}

#[cfg_attr(not(feature = "audio"), allow(dead_code))]
impl Mixer {
    fn fill(&self, out: &mut [f32], channels: usize) {
        out.fill(0.0);
        let Ok(mut voices) = self.voices.try_lock() else {
            return;
        };
        voices.retain(|v| !v.is_done());
        for v in voices.iter() {
            v.mix_into(out, channels);
        }
    }

    /// Mixes every stream voice's waiting sound, as much as the fullest
    /// has, waiting for the feeders: a test's speaker
    /// ([`FakeSpeaker::drain`]), which no device paces.
    fn drain(&self, channels: usize) -> Vec<f32> {
        let mut voices = lock(&self.voices);
        voices.retain(|v| !v.is_done());
        let frames = voices.iter().map(|v| v.queued()).max().unwrap_or(0) / channels;
        let mut out = vec![0.0; frames * channels];
        for v in voices.iter() {
            let mut data = lock(&v.data);
            if matches!(*data, VoiceData::Stream { .. }) {
                v.mix_held(&mut data, &mut out, channels);
            }
        }
        out
    }
}

/// A speaker a test listens to ([`crate::use_fake_speaker`]): the
/// engine's output, which plays what is mixed for it only when the test
/// takes it.
///
/// It hears sound that comes as it happens (a call's, a decoder's
/// stream), as much as has come since it was last drained. A clip that
/// is all there from the start (a `SoundEffect`'s) has no such amount:
/// only a device's clock says how much of it has played, and this
/// speaker has none, so clips are left out rather than heard all at once.
#[derive(Clone)]
pub struct FakeSpeaker {
    mixer: Arc<Mixer>,
    format: Format,
}

impl std::fmt::Debug for FakeSpeaker {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FakeSpeaker")
            .field("rate", &self.format.rate)
            .field("channels", &self.format.channels)
            .finish()
    }
}

impl FakeSpeaker {
    /// What the speaker has been given since it was last drained, mixed
    /// and interleaved; empty when nothing plays.
    pub fn drain(&self) -> Vec<f32> {
        self.mixer.drain(usize::from(self.format.channels))
    }

    /// Frames a second.
    pub fn rate(&self) -> u32 {
        self.format.rate
    }

    /// Interleaved channels.
    pub fn channels(&self) -> usize {
        usize::from(self.format.channels)
    }
}

/// The engine's sound output: an extension, one per engine.
///
/// The device is opened on a thread of its own, which keeps the stream
/// for as long as the engine has it: opening asks the sound server and
/// takes milliseconds, which the user interface would show as a hitch the
/// first time something makes a sound. A decoder that needs the device's
/// format waits for it on its own thread.
pub(crate) struct Audio {
    null: Cell<bool>,
    /// What `MediaDevices` lists for a test's speaker.
    fake: RefCell<Option<Description>>,
    opener: Option<Opener>,
    device: RefCell<Device>,
    /// The sounds decoded, by source: every instance of a component with
    /// a `SoundEffect` in it would otherwise keep its own copy.
    clips: RefCell<HashMap<String, Weak<Vec<f32>>>>,
}

impl Default for Audio {
    fn default() -> Self {
        #[cfg(feature = "audio")]
        let opener: Option<Opener> = Some(cpal_device::default_output);
        #[cfg(not(feature = "audio"))]
        let opener = None;
        Audio {
            null: Cell::new(false),
            fake: RefCell::default(),
            opener,
            device: RefCell::default(),
            clips: RefCell::default(),
        }
    }
}

/// Finds the default output, for what `Mixer` holds, on the audio thread:
/// its format, and what opens a stream to it there.
pub(crate) type Opener = fn(Arc<Mixer>) -> Option<(Format, Box<dyn Speaker>)>;

/// An output the audio thread opens streams to.
pub(crate) trait Speaker {
    /// A stream that has not started; `None` when the device refuses.
    fn open(&self) -> Option<Box<dyn Playback>>;
}

/// A stream the audio thread owns.
pub(crate) trait Playback {
    fn play(&self);
    /// Whether the stream is paused now. One that says no may go on
    /// asking for sound for as long as it is open.
    fn pause(&self) -> bool;
}

#[derive(Default)]
enum Device {
    #[default]
    Untried,
    Absent,
    Output(Output),
}

/// The device as the Engine thread sees it, open or still opening.
struct Output {
    told: Soon,
    mixer: Arc<Mixer>,
    commands: mpsc::Sender<Command>,
    running: Cell<bool>,
}

enum Command {
    Play,
    Pause,
}

/// The device's format, once the audio thread has tried to open it:
/// `None` when there is no device.
#[derive(Clone, Default)]
pub(crate) struct Soon(Arc<(Mutex<Option<Option<Format>>>, Condvar)>);

impl Soon {
    fn tell(&self, format: Option<Format>) {
        let (slot, ready) = &*self.0;
        *lock(slot) = Some(format);
        ready.notify_all();
    }

    /// The format, waiting for the device to be tried.
    pub(crate) fn wait(&self) -> Option<Format> {
        let (slot, ready) = &*self.0;
        let mut told = lock(slot);
        loop {
            if let Some(format) = *told {
                return format;
            }
            told = ready.wait(told).unwrap_or_else(PoisonError::into_inner);
        }
    }

    /// The format if the device has been tried.
    pub(crate) fn known(&self) -> Option<Format> {
        let (slot, _) = &*self.0;
        lock(slot).flatten()
    }
}

/// What `MediaDevices` reports of the output.
#[derive(Clone, Debug, Default)]
pub(crate) struct Description {
    pub id: String,
    pub description: String,
}

impl Audio {
    pub(crate) fn of(engine: &Engine) -> Rc<Audio> {
        engine.extension::<Audio>()
    }

    /// `samples`, decoded from `url`, or the same sound already held for
    /// that source. Only an equal sound is shared, so a file changed
    /// between loads is heard as it is now.
    pub(crate) fn share(&self, url: &str, samples: Clip) -> Clip {
        let mut clips = self.clips.borrow_mut();
        clips.retain(|_, held| held.strong_count() > 0);
        if let Some(held) = clips.get(url).and_then(Weak::upgrade)
            && held == samples
        {
            return held;
        }
        clips.insert(url.to_owned(), Arc::downgrade(&samples));
        samples
    }

    pub(crate) fn force_null(&self) {
        self.null.set(true);
        *self.device.borrow_mut() = Device::Absent;
    }

    /// Puts a speaker a test listens to where the device is, whatever it
    /// was: open at once in `format`, with nothing that plays it.
    pub(crate) fn force_fake(&self, format: Format) -> FakeSpeaker {
        let mixer = Arc::new(Mixer::default());
        let told = Soon::default();
        told.tell(Some(format));
        // Nobody hears the commands: there is no stream to play or pause.
        let (commands, _) = mpsc::channel();
        *self.device.borrow_mut() = Device::Output(Output {
            told,
            mixer: Arc::clone(&mixer),
            commands,
            running: Cell::new(false),
        });
        self.null.set(false);
        *self.fake.borrow_mut() = Some(Description {
            id: "fake-speaker".to_owned(),
            description: "Fake Speaker".to_owned(),
        });
        FakeSpeaker { mixer, format }
    }

    /// Whether nothing has asked for the device yet.
    #[cfg(test)]
    pub(crate) fn is_untried(&self) -> bool {
        matches!(*self.device.borrow(), Device::Untried)
    }

    /// Whether the host sent all sound nowhere ([`crate::use_null_audio`]).
    pub(crate) fn is_forced_null(&self) -> bool {
        self.null.get()
    }

    /// The device's format, to be known off the Engine thread; `None` for
    /// the null sink. Starts opening the device the first time.
    pub(crate) fn soon(&self) -> Option<Soon> {
        self.open();
        match &*self.device.borrow() {
            Device::Output(out) => Some(out.told.clone()),
            _ => None,
        }
    }

    /// The device's format, waiting for it to open the first time; `None`
    /// for the null sink.
    pub(crate) fn format(&self) -> Option<Format> {
        self.soon().and_then(|s| s.wait())
    }

    /// The device's format if it is open, never waiting.
    pub(crate) fn known(&self) -> Option<Format> {
        match &*self.device.borrow() {
            Device::Output(out) => out.told.known(),
            _ => None,
        }
    }

    /// The default output, as the system names it; `None` without one.
    pub(crate) fn describe(&self) -> Option<Description> {
        if self.null.get() {
            return None;
        }
        if let Some(fake) = &*self.fake.borrow() {
            return Some(fake.clone());
        }
        #[cfg(feature = "audio")]
        {
            cpal_device::describe()
        }
        #[cfg(not(feature = "audio"))]
        {
            None
        }
    }

    /// Starts `voice` on the device. With the null sink nothing happens:
    /// the caller's clock is the engine's.
    pub(crate) fn play(&self, voice: &Arc<Voice>) {
        if let Device::Output(out) = &*self.device.borrow() {
            lock(&out.mixer.voices).push(Arc::clone(voice));
            if !out.running.get() && out.commands.send(Command::Play).is_ok() {
                out.running.set(true);
            }
        }
    }

    /// Ends `voice`, pausing the stream when it was the last.
    pub(crate) fn remove(&self, voice: &Arc<Voice>) {
        voice.stop();
        if let Device::Output(out) = &*self.device.borrow() {
            let empty = {
                let mut voices = lock(&out.mixer.voices);
                voices.retain(|v| !v.is_done());
                voices.is_empty()
            };
            if empty && out.running.get() && out.commands.send(Command::Pause).is_ok() {
                out.running.set(false);
            }
        }
    }

    fn open(&self) {
        if !matches!(*self.device.borrow(), Device::Untried) {
            return;
        }
        let device = match self.opener.filter(|_| !self.null.get()) {
            Some(opener) => spawn_output(opener).map_or(Device::Absent, Device::Output),
            None => Device::Absent,
        };
        *self.device.borrow_mut() = device;
    }
}

/// Starts the audio thread: it opens the device, says its format, and
/// then plays and pauses it as told until the engine lets it go.
///
/// A stream that cannot be paused is closed, and opened again for the next
/// sound: the sound server would wake the program for each of its buffers,
/// silent ones too. ALSA pauses no stream that has yet to start, so there
/// the one opened first only shows that the device takes one.
fn spawn_output(opener: Opener) -> Option<Output> {
    let told = Soon::default();
    let mixer = Arc::new(Mixer::default());
    let (commands, heard) = mpsc::channel();
    let (tell, feed) = (told.clone(), Arc::clone(&mixer));
    std::thread::Builder::new()
        .name("ljos-audio".to_owned())
        .spawn(move || {
            let opened = opener(feed).and_then(|(format, speaker)| {
                let stream = speaker.open()?;
                Some((format, speaker, stream))
            });
            tell.tell(opened.as_ref().map(|(format, ..)| *format));
            let Some((_, speaker, stream)) = opened else {
                return;
            };
            // Built streams may start on their own; this one waits for a
            // voice.
            let mut stream = Some(stream).filter(|s| s.pause());
            while let Ok(command) = heard.recv() {
                match command {
                    Command::Play => {
                        stream = stream.or_else(|| speaker.open());
                        if let Some(stream) = &stream {
                            stream.play();
                        }
                    }
                    Command::Pause => stream = stream.filter(|s| s.pause()),
                }
            }
        })
        .ok()?;
    Some(Output {
        told,
        mixer,
        commands,
        running: Cell::new(false),
    })
}

#[cfg(feature = "audio")]
mod cpal_device {
    use std::sync::Arc;

    use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};

    use super::{Description, Format, Mixer, Playback, Speaker};

    impl Playback for cpal::Stream {
        fn play(&self) {
            let _ = StreamTrait::play(self);
        }

        fn pause(&self) -> bool {
            StreamTrait::pause(self).is_ok()
        }
    }

    struct Output {
        device: cpal::Device,
        config: cpal::StreamConfig,
        mixer: Arc<Mixer>,
    }

    impl Speaker for Output {
        fn open(&self) -> Option<Box<dyn Playback>> {
            let channels = usize::from(self.config.channels.max(1));
            let mixer = Arc::clone(&self.mixer);
            let stream = self
                .device
                .build_output_stream::<f32, _, _>(
                    self.config,
                    move |out: &mut [f32], _| mixer.fill(out, channels),
                    |_err| {},
                    None,
                )
                .ok()?;
            Some(Box::new(stream))
        }
    }

    pub(super) fn describe() -> Option<Description> {
        let device = cpal::default_host().default_output_device()?;
        let description = device
            .description()
            .map(|d| d.name().to_owned())
            .unwrap_or_default();
        let id = device
            .id()
            .map(|id| id.to_string())
            .unwrap_or_else(|_| description.clone());
        Some(Description { id, description })
    }

    /// The default device and the format it plays; `None` when there is
    /// none.
    pub(super) fn default_output(mixer: Arc<Mixer>) -> Option<(Format, Box<dyn Speaker>)> {
        let device = cpal::default_host().default_output_device()?;
        let config = device.default_output_config().ok()?.config();
        let format = Format {
            rate: config.sample_rate,
            channels: config.channels.max(1),
        };
        let output = Output {
            device,
            config,
            mixer,
        };
        Some((format, Box::new(output)))
    }
}

/// Interleaves `channels` (one buffer per channel) for a device with
/// `out` channels: mono goes to every channel, more than the device has
/// are dropped, fewer are filled with the last.
pub(crate) fn interleave(channels: &[Vec<f32>], out: u16) -> Vec<f32> {
    let frames = channels.first().map_or(0, Vec::len);
    let out = usize::from(out.max(1));
    let mut v = Vec::with_capacity(frames * out);
    for i in 0..frames {
        for c in 0..out {
            let src = channels.get(c).or_else(|| channels.last());
            v.push(src.and_then(|s| s.get(i)).copied().unwrap_or(0.0));
        }
    }
    v
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::AtomicUsize;

    use super::*;

    /// Held shut until the test has seen the Engine thread go on.
    static GATE: (Mutex<bool>, Condvar) = (Mutex::new(false), Condvar::new());
    static OPENED_ON: Mutex<Option<String>> = Mutex::new(None);
    static PLAYS: AtomicUsize = AtomicUsize::new(0);
    static PAUSES: AtomicUsize = AtomicUsize::new(0);

    struct Counted;

    impl Speaker for Counted {
        fn open(&self) -> Option<Box<dyn Playback>> {
            Some(Box::new(Counted))
        }
    }

    impl Playback for Counted {
        fn play(&self) {
            PLAYS.fetch_add(1, Ordering::SeqCst);
        }

        fn pause(&self) -> bool {
            PAUSES.fetch_add(1, Ordering::SeqCst);
            true
        }
    }

    fn slow_device(_: Arc<Mixer>) -> Option<(Format, Box<dyn Speaker>)> {
        let (open, shut) = &GATE;
        let mut open = open.lock().unwrap();
        while !*open {
            open = shut.wait(open).unwrap();
        }
        *OPENED_ON.lock().unwrap() = std::thread::current().name().map(str::to_owned);
        let format = Format {
            rate: 48_000,
            channels: 2,
        };
        Some((format, Box::new(Counted)))
    }

    #[test]
    fn the_device_is_opened_on_a_thread_of_its_own() {
        let audio = Audio {
            null: Cell::new(false),
            fake: RefCell::default(),
            opener: Some(slow_device),
            device: RefCell::default(),
            clips: RefCell::default(),
        };
        // The device cannot open yet, and asking for its format does not
        // wait for it.
        let soon = audio.soon().expect("a device is being opened");
        assert_eq!(audio.known(), None);
        let voice = Voice::clip(Arc::new(vec![0.0; 4]), 0, 1.0);
        audio.play(&voice);

        *GATE.0.lock().unwrap() = true;
        GATE.1.notify_all();
        let format = Some(Format {
            rate: 48_000,
            channels: 2,
        });
        assert_eq!(soon.wait(), format);
        assert_eq!(audio.format(), format);
        assert_eq!(OPENED_ON.lock().unwrap().as_deref(), Some("ljos-audio"));

        // What was asked while it opened is done once it has.
        audio.remove(&voice);
        drop(audio);
        let waited = std::time::Instant::now();
        // Paused as it was opened, and when the voice went.
        while PAUSES.load(Ordering::SeqCst) < 2 && waited.elapsed().as_secs() < 10 {
            std::thread::yield_now();
        }
        assert_eq!(PLAYS.load(Ordering::SeqCst), 1);
        assert_eq!(PAUSES.load(Ordering::SeqCst), 2);
    }

    /// What was done with a device whose streams pause only while they
    /// run, as ALSA's do.
    static DONE: Mutex<Vec<&str>> = Mutex::new(Vec::new());

    struct PausesOnceStarted;

    struct Started(Cell<bool>);

    impl Speaker for PausesOnceStarted {
        fn open(&self) -> Option<Box<dyn Playback>> {
            lock(&DONE).push("open");
            Some(Box::new(Started(Cell::new(false))))
        }
    }

    impl Playback for Started {
        fn play(&self) {
            lock(&DONE).push("play");
            self.0.set(true);
        }

        fn pause(&self) -> bool {
            lock(&DONE).push("pause");
            self.0.get()
        }
    }

    impl Drop for Started {
        fn drop(&mut self) {
            lock(&DONE).push("close");
        }
    }

    #[test]
    fn a_stream_that_cannot_be_paused_is_closed_until_a_sound_plays() {
        let audio = Audio {
            null: Cell::new(false),
            fake: RefCell::default(),
            opener: Some(|_| {
                let format = Format {
                    rate: 48_000,
                    channels: 2,
                };
                Some((format, Box::new(PausesOnceStarted)))
            }),
            device: RefCell::default(),
            clips: RefCell::default(),
        };
        let until = |count: usize| {
            let waited = std::time::Instant::now();
            while lock(&DONE).len() < count && waited.elapsed().as_secs() < 10 {
                std::thread::yield_now();
            }
            lock(&DONE).clone()
        };
        assert!(audio.format().is_some());
        // Loaded, and nothing has played: no stream is left open.
        assert_eq!(until(3), ["open", "pause", "close"]);
        // The first sound opens one, which pauses and is kept for the next.
        for _ in 0..2 {
            let voice = Voice::clip(Arc::new(vec![0.0; 4]), 0, 1.0);
            audio.play(&voice);
            audio.remove(&voice);
        }
        let played = ["open", "play", "pause", "play", "pause"];
        assert_eq!(until(8)[3..], played);
    }

    #[test]
    fn the_null_sink_opens_nothing() {
        let audio = Audio {
            null: Cell::new(true),
            fake: RefCell::default(),
            opener: Some(|_| panic!("opened")),
            device: RefCell::default(),
            clips: RefCell::default(),
        };
        assert!(audio.soon().is_none());
        assert_eq!(audio.format(), None);
    }

    /// A clip has no clock here to say how much of it has played, so the
    /// fake speaker leaves it out rather than hand it all over at once.
    #[test]
    fn the_fake_speaker_hears_streams_and_leaves_clips_out() {
        let engine = ljos_engine::Engine::new();
        crate::register(&engine);
        let speaker = crate::use_fake_speaker(&engine, 48_000, 1);
        let audio = Audio::of(&engine);
        let clip = Voice::clip(Arc::new(vec![0.5; 4800]), -1, 1.0);
        audio.play(&clip);
        assert!(speaker.drain().is_empty());
        let stream = Voice::stream(1.0);
        audio.play(&stream);
        stream.push_live(&[0.25; 480], 48_000);
        let heard = speaker.drain();
        assert_eq!(heard.len(), 480);
        assert!(heard.iter().all(|s| (s - 0.25).abs() < 1e-6), "{heard:?}");
    }

    #[test]
    fn one_sound_decoded_twice_is_held_once() {
        let audio = Audio::default();
        let first = audio.share("file:///a.wav", Arc::new(vec![0.5; 4800]));
        let again = audio.share("file:///a.wav", Arc::new(vec![0.5; 4800]));
        assert!(Arc::ptr_eq(&first, &again));
        // Another source, or the same one changed, is its own sound.
        let other = audio.share("file:///b.wav", Arc::new(vec![0.5; 4800]));
        assert!(!Arc::ptr_eq(&first, &other));
        let changed = audio.share("file:///a.wav", Arc::new(vec![0.25; 4800]));
        assert!(!Arc::ptr_eq(&first, &changed));
        // The last user gone, nothing keeps the sound.
        let held = Arc::downgrade(&other);
        drop((first, again, other, changed));
        audio.share("file:///c.wav", Arc::new(vec![0.0; 4]));
        assert_eq!(held.strong_count(), 0);
        assert_eq!(audio.clips.borrow().len(), 1);
    }
}
