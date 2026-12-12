//! The `QtMultimedia` module for Ljós: `MediaPlayer`, `AudioOutput`,
//! `AudioInput`, `VideoOutput`, `Video`, `SoundEffect`, `MediaDevices`
//! and the `MediaMetaData` and `AudioDevice` types they hand out.
//!
//! A host registers it beside the standard modules:
//!
//! ```ignore
//! let engine = ljos::engine();
//! ljos_media::register(&engine);
//! ```
//!
//! ARCHITECTURE.md §7.6 is the design. In short:
//!
//! - **Opening** happens on a thread of its own, reading a local file,
//!   a resource the host registered or what the platform fetched, and
//!   the answer comes back as a platform reply. A source that cannot be
//!   opened is `MediaPlayer.ResourceError` and `InvalidMedia`, as in Qt.
//! - **Decoding** is FilmCraft's pure-Rust demuxers and codecs (the
//!   `decode` feature, on by default). Without it every source is a
//!   `FormatError` and every `SoundEffect` an `Error`, and nothing else
//!   changes: the types still load.
//! - **Sound** goes to the system's default output through cpal (the
//!   `audio` feature). With no device, without the feature, or when the
//!   host asks for it ([`use_null_audio`]), it goes to a null sink and the
//!   engine's clock is the media clock, so a test's virtual clock plays
//!   a clip in exactly its duration.
//! - **Pacing** is deadlines on the engine's timer service
//!   ([`ljos_engine::Engine::call_at`]): the next position report (every
//!   50 ms, as Qt's FFmpeg backend reports), the next video frame, the
//!   end of the stream. A paused or stopped player, a `SoundEffect` that
//!   is not playing and a `VideoOutput` that cannot be seen arm nothing.
//! - **Frames** are decoded and converted to RGBA on the player's decode
//!   thread, one request at a time (a newer request replaces one not yet
//!   started, so a frame the clock has passed is never decoded), and
//!   reach the screen through the render tree's image path
//!   ([`ljos_quick::register_paint_item`]).
//!
//! - **Sinks**: every frame goes through a `VideoSink`, a `VideoOutput`'s
//!   own or one of the program's. A program hands in frames of its own,
//!   from any thread, through a [`VideoFrameInput`].
//! - **Streams**: a player plays bytes a program writes as they come
//!   ([`MediaStream`]), paced or live, and MJPEG or H.264 from a web
//!   server as it arrives. A program that wants the pictures itself
//!   decodes with the same [`Decoder`] on a thread of its own, and
//!   converts the pictures it keeps with [`VideoFrame::into_rgba`].
//!
//! - **Cameras**: a `Camera` captures from one of the system's cameras
//!   (a [`CameraService`]: V4L2 on Linux, or one the host installs with
//!   [`set_cameras`]), a `CaptureSession` shows what it captures in a
//!   `VideoOutput`, and the program's Rust is handed every picture on
//!   the capture's thread through [`tap_camera`].
//!
//! - **Microphones**: an `AudioInput` captures from one of the system's
//!   microphones (a [`MicrophoneService`]: cpal's input devices with the
//!   `audio` feature, or one the host installs with [`set_microphones`]),
//!   and the program's Rust is handed every block of samples on the
//!   capture's thread through [`tap_microphone`], scaled by its `volume`
//!   and silent while `muted`. Nothing records yet, so it captures only
//!   while it is tapped; a `CaptureSession` holds it (`audioInput`) and
//!   does nothing with it.
//!
//! - **Live sound**: what comes as it happens (a call's received audio)
//!   plays on an `AudioOutput` through [`play_live`], at its volume, with
//!   what is late dropped rather than waited for.
//!
//! - **Fake devices**, for tests and CI on a machine with none:
//!   [`use_fake_devices`] puts a camera whose picture moves and three
//!   microphones that hear tones where the system's are, named as
//!   Chromium's `--use-fake-device-for-media-stream` names them, and
//!   [`use_fake_speaker`] a speaker the test listens to.
//!
//! MediaRecorder, ImageCapture, ScreenCapture, WindowCapture, a session's
//! `audioOutput` (hearing the input as it is captured) and subtitles are
//! not built.

// Without a decoder no frame, sample or metadata is ever made, so the
// paths that carry them are unreachable but kept, to keep one shape.
#![cfg_attr(not(feature = "decode"), allow(dead_code))]

mod camera;
mod container_bytes;
mod devices;
mod frame_input;
mod live;
mod meta;
mod microphone;
mod open;
mod player;
mod sink;
mod sound;
mod stream;
mod stream_decoder;
mod units;
mod video;
mod video_sink;

#[cfg(target_os = "android")]
mod android_camera;
#[cfg(any(test, target_os = "android"))]
mod android_camera_list;
#[cfg(all(feature = "v4l2", target_os = "linux", target_pointer_width = "64"))]
mod v4l2;

#[cfg(feature = "decode")]
mod decoder;
#[cfg(feature = "decode")]
mod mp4_video;

use ljos_engine::Engine;

pub use camera::{
    Camera, CameraDevice, CameraFrames, CameraInfo, CameraPosition, CameraService, CameraTap,
    CameraTapError, Capture, CaptureSession, FakeCameras, MOVING_SIZE, NoCameras, cameras,
    moving_picture, set_cameras, tap_camera,
};
pub use devices::{AudioDevice, AudioOutput, MediaDevices};
pub use frame_input::{
    FrameError, PixelFormat, Plane, StridedPlane, VideoFrame, VideoFrameInput, YuvColour, YuvMatrix,
};
pub use live::{LIVE_AHEAD, LiveFeed, LiveSound, LiveSoundError, play_live};
pub use meta::MediaMetaData;
pub use microphone::{
    AudioFrame, AudioInput, FakeMicrophones, MicrophoneInfo, MicrophoneSamples, MicrophoneService,
    MicrophoneTap, MicrophoneTapError, NoMicrophones, microphones, set_microphones, tap_microphone,
};
pub use player::MediaPlayer;
pub use sink::FakeSpeaker;
pub use sound::SoundEffect;
pub use stream::{MediaStream, StreamError, StreamFormat, StreamOptions};
pub use stream_decoder::{DecodeError, Decoder};
pub use video::{Video, VideoOutput};
pub use video_sink::VideoSink;

/// The logging category of every warning this module gives.
const CATEGORY: &str = "qt.multimedia";

/// Registers `QtMultimedia` on `engine`, and Ljós's own name for it,
/// `Ljos.Media` (docs/DIALECT.md §4.1): the one seam a host calls.
pub fn register(engine: &Engine) {
    engine.register_module(ljos_engine::module!("QtMultimedia" 6.0 => [
        MediaPlayer,
        AudioOutput,
        AudioInput,
        AudioDevice,
        MediaDevices,
        MediaMetaData,
        VideoOutput,
        Video,
        VideoSink,
        SoundEffect,
        Camera,
        CameraDevice,
        CaptureSession,
    ]));
    engine.register_module(ljos_engine::module!("Ljos.Media" 1.0 => [
        MediaPlayer,
        AudioOutput,
        AudioInput,
        AudioDevice,
        MediaDevices,
        MediaMetaData,
        VideoOutput,
        Video,
        VideoSink,
        SoundEffect,
        Camera,
        CameraDevice,
        CaptureSession,
    ]));
    video::register_paint(engine);
    engine.add_memory_owner(decoded_media);
}

/// The pictures outputs show and players hold decoded, with what
/// FilmCraft keeps of the media it decoded: its sources' frame caches
/// (files `mp4_video` does not read) and the planes it keeps to reuse.
fn decoded_media() -> ljos_engine::OwnerMemory {
    let (shown, shown_frames) = video::on_screen();
    #[cfg(feature = "decode")]
    let (decoded, frames) = {
        let (held, frames) = mp4_video::held();
        let pool = filmcraft_frame::pool::stats();
        (
            held + filmcraft_codecs::cached_bytes() + pool.idle_bytes,
            frames,
        )
    };
    #[cfg(not(feature = "decode"))]
    let (decoded, frames) = (0, 0);
    ljos_engine::OwnerMemory {
        key: "media",
        label: "decoded media",
        bytes: shown + decoded,
        count: shown_frames + frames,
        of: "frames",
    }
}

/// Sends all sound to the null sink, whatever devices the system has: for
/// a host whose clock is not the wall clock (a test, a renderer), where
/// sound would play at the wrong pace or not at all. The engine's clock is
/// then the media clock. Call it before anything plays.
pub fn use_null_audio(engine: &Engine) {
    sink::Audio::of(engine).force_null();
}

/// Puts fake devices where the system's cameras and microphones are, as
/// Chromium's `--use-fake-device-for-media-stream` does: one camera,
/// `fake_device_0`, whose picture moves ([`FakeCameras::add_moving`]),
/// and three microphones, `Fake Default Audio Input` (id `default`,
/// 440 Hz), `Fake Audio Input 1` (id `1`, 660 Hz) and `Fake Audio Input 2`
/// (id `2`, 880 Hz), each at half of full scale. For tests and CI on a
/// machine with no camera and no microphone; a host calls it only when
/// asked to, before anything captures. The outputs stay the system's.
pub fn use_fake_devices(engine: &Engine) -> (FakeCameras, FakeMicrophones) {
    let cameras = FakeCameras::default();
    cameras.add_moving(engine, "fake_device_0");
    let microphones = FakeMicrophones::default();
    microphones.add_with_id("default", "Fake Default Audio Input", 440.0, 0.5);
    microphones.add_with_id("1", "Fake Audio Input 1", 660.0, 0.5);
    microphones.add_with_id("2", "Fake Audio Input 2", 880.0, 0.5);
    set_cameras(engine, std::rc::Rc::new(cameras.clone()));
    set_microphones(engine, std::rc::Rc::new(microphones.clone()));
    (cameras, microphones)
}

/// Puts a speaker the test listens to where the system's output is, in
/// place of the null sink or the device: what plays is mixed for it,
/// `rate` frames a second in `channels` channels, and handed to the test
/// when it asks ([`FakeSpeaker::drain`]); clips such as a `SoundEffect`'s
/// are not heard (see [`FakeSpeaker`]). Call it before anything plays.
pub fn use_fake_speaker(engine: &Engine, rate: u32, channels: usize) -> FakeSpeaker {
    let channels = u16::try_from(channels.clamp(1, 8)).unwrap_or(1);
    sink::Audio::of(engine).force_fake(sink::Format {
        rate: rate.max(1),
        channels,
    })
}

/// A lock that a thread which panicked holding it does not poison: what
/// it guards is kept whole by every holder, and a player outlives the
/// thread that panicked.
fn lock<T>(m: &std::sync::Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}
