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
    CameraTapError, Capture, CaptureSession, FakeCameras, NoCameras, cameras, set_cameras,
    tap_camera,
};
pub use devices::{AudioDevice, AudioOutput, MediaDevices};
pub use frame_input::{
    FrameError, PixelFormat, Plane, StridedPlane, VideoFrame, VideoFrameInput, YuvColour, YuvMatrix,
};
pub use meta::MediaMetaData;
pub use microphone::{
    AudioFrame, AudioInput, FakeMicrophones, MicrophoneInfo, MicrophoneSamples, MicrophoneService,
    MicrophoneTap, MicrophoneTapError, NoMicrophones, microphones, set_microphones, tap_microphone,
};
pub use player::MediaPlayer;
pub use sound::SoundEffect;
pub use stream::{MediaStream, StreamError, StreamFormat, StreamOptions};
pub use stream_decoder::{DecodeError, Decoder};
pub use video::{Video, VideoOutput};
pub use video_sink::VideoSink;

/// The logging category of every warning this module gives.
const CATEGORY: &str = "qt.multimedia";

/// Registers `QtMultimedia` on `engine`: the one seam a host calls.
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

/// A lock that a thread which panicked holding it does not poison: what
/// it guards is kept whole by every holder, and a player outlives the
/// thread that panicked.
fn lock<T>(m: &std::sync::Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}
