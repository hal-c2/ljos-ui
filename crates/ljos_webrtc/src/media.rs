//! Tracks and transceivers: what a connection sends and receives.
//!
//! `rtc` keeps the transceivers and negotiates them; this keeps their
//! objects (`RtpTransceiver`, `RtpSender`, `RtpReceiver` and the received
//! `MediaTrack`) and moves media between them and the codecs.
//!
//! Encoding and decoding never happen on the Engine thread. A sending
//! track has a worker thread of its own ([`Worker`]); so does a receiving
//! one. The Engine thread only hands them what they work on and stamps and
//! writes the packets they give back:
//!
//! - video: a camera tap keeps the newest picture and asks the Engine
//!   thread to pass it on; one picture is encoded at a time, and pictures
//!   that come while one is are dropped but for the newest;
//! - audio: an Engine timer every 20 ms asks the worker to read and encode
//!   what the source made since the last tick;
//! - receiving: packets that arrived in a drive go to the worker in one
//!   batch, and a video track's worker shows what it decodes through a
//!   `VideoFrameInput` itself.
//!
//! Each answer comes back as a [`ljos_platform::Reply`], so a scenario's
//! clock waits for it, and is dropped if what asked for it has stopped
//! since (its id no longer matches).
//!
//! Nothing runs while nothing is sent: no tap, timer or thread exists
//! until a connected connection's negotiated direction sends a live track,
//! and closing the connection takes them all away.

use std::cell::RefCell;
use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use ljos_engine::{Atom, Engine, LjosList, ObjectId, Prop, Value};
use ljos_media::{
    CameraTap, LiveFeed, LiveSound, MicrophoneTap, VideoFrame, VideoFrameInput, play_live,
    tap_camera, tap_microphone,
};
use ljos_platform::{Platform, Reply};
use ljos_runtime::{Time, TimerId};
use rtc::media_stream::MediaStreamTrack;
use rtc::peer_connection::RTCPeerConnection;
use rtc::peer_connection::configuration::media_engine::{
    MIME_TYPE_H264, MIME_TYPE_OPUS, MediaEngine,
};
use rtc::rtp_transceiver::rtp_sender::{
    RTCRtpCodec, RTCRtpCodecParameters, RTCRtpEncodingParameters, RtpCodecKind,
};
use rtc::rtp_transceiver::{
    RTCRtpReceiverId, RTCRtpSenderId, RTCRtpTransceiverDirection, RTCRtpTransceiverInit,
};

use crate::audio::{AudioSource, Heard, MicrophoneSource, RATE, Tone};
use crate::codec::{
    AudioDecode, AudioEncode, AudioTap, Encoded, VIDEO_KBPS, VideoDecode, VideoEncode, Worker,
};
use crate::driver;
use crate::errors::{self, Refusal};
use crate::types::{MediaTrack, RtpReceiver, RtpSender, RtpTransceiver};

/// Opus's payload type: Chromium's, so an offer from either reads alike.
const OPUS_PT: u8 = 111;
/// H.264's payload type.
const H264_PT: u8 = 102;

/// How often an audio sender reads its source: one Opus frame's time.
const AUDIO_TICK: Duration = Duration::from_millis(20);

/// How often a pattern makes a picture: 30 a second, as a camera.
const PATTERN_TICK: Duration = Duration::from_micros(33_333);

/// A pattern's size: small enough to encode in a few milliseconds.
const PATTERN_SIZE: (u32, u32) = (320, 240);

/// Packets a receiver keeps while its worker is busy; the oldest go
/// first beyond it (seconds of video at the rates sent here).
const INBOUND_MOST: usize = 1000;

/// The codecs a connection offers and accepts: Opus, and H.264 Constrained
/// Baseline (RFC 7742) in packetization mode 1.
///
/// The level is 3.0 (`1e`, up to 640×480 at 30 a second), not the 3.1
/// (`1f`) browsers name: the encoder makes Constrained Baseline at level
/// 3.0 and an answer may only narrow what was offered. No RTCP feedback is
/// offered: there are no NACK or PLI handlers yet.
pub(crate) fn media_engine() -> MediaEngine {
    let mut me = MediaEngine::default();
    let codecs = [
        (
            RtpCodecKind::Audio,
            MIME_TYPE_OPUS,
            48_000,
            2,
            "minptime=10;useinbandfec=1",
            OPUS_PT,
        ),
        (
            RtpCodecKind::Video,
            MIME_TYPE_H264,
            90_000,
            0,
            "level-asymmetry-allowed=1;packetization-mode=1;profile-level-id=42c01e",
            H264_PT,
        ),
    ];
    for (kind, mime, clock_rate, channels, fmtp, pt) in codecs {
        let codec = RTCRtpCodecParameters {
            rtp_codec: RTCRtpCodec {
                mime_type: mime.to_owned(),
                clock_rate,
                channels,
                sdp_fmtp_line: fmtp.to_owned(),
                rtcp_feedback: Vec::new(),
            },
            payload_type: pt,
        };
        if let Err(err) = me.register_codec(codec, kind) {
            eprintln!("Ljos.WebRtc: {mime} is not registered: {err}");
        }
    }
    me
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Kind {
    Audio,
    Video,
}

impl Kind {
    fn of(s: &str) -> Option<Kind> {
        match s {
            "audio" => Some(Kind::Audio),
            "video" => Some(Kind::Video),
            _ => None,
        }
    }

    fn as_str(self) -> &'static str {
        match self {
            Kind::Audio => "audio",
            Kind::Video => "video",
        }
    }

    fn rtc(self) -> RtpCodecKind {
        match self {
            Kind::Audio => RtpCodecKind::Audio,
            Kind::Video => RtpCodecKind::Video,
        }
    }

    fn from_rtc(k: RtpCodecKind) -> Option<Kind> {
        match k {
            RtpCodecKind::Audio => Some(Kind::Audio),
            RtpCodecKind::Video => Some(Kind::Video),
            _ => None,
        }
    }
}

/// The media of one connection.
#[derive(Default)]
pub(crate) struct Media {
    /// The transceivers changed in a way QML has not heard of yet.
    pub(crate) dirty: bool,
    /// The connection is connected: media may flow.
    pub(crate) connected: bool,
    /// One for each of `rtc`'s transceivers, in its order, once
    /// [`ensure`] made its objects.
    txs: Vec<Tx>,
    /// The kind and track of a transceiver made here whose objects are
    /// not made yet, by its index.
    hints: HashMap<usize, (Kind, Option<ObjectId>)>,
    /// The last id given to a sender's or receiver's work.
    next: u64,
}

struct Tx {
    kind: Kind,
    transceiver: ObjectId,
    sender: ObjectId,
    receiver: ObjectId,
    /// The receiver's track.
    remote: ObjectId,
    /// The track sent, if any.
    local: Option<ObjectId>,
    stopped: bool,
    /// `track` was told for what the other end sends now.
    told: bool,
    send: Option<Sending>,
    recv: Option<Receiving>,
    inbound: VecDeque<rtc::rtp::Packet>,
    /// Where the received pictures are shown.
    out: Option<VideoFrameInput>,
    /// Where the received sound plays: the Engine's side, and the feed
    /// the receiver's worker hands it to.
    speaker: Option<(LiveSound, LiveFeed)>,
    /// Taps waiting for the receiver's worker.
    taps: Vec<Tap>,
    stats: Stats,
    /// An error was printed: one is enough.
    warned: bool,
    /// Its encoder's thread ended (it panicked, or none could be
    /// started): nothing is sent again rather than a thread a picture.
    send_failed: bool,
    /// The same for its decoder: what arrives is counted and dropped.
    recv_failed: bool,
}

#[derive(Default, Clone, Copy)]
struct Stats {
    packets_sent: u64,
    bytes_sent: u64,
    frames_encoded: u64,
    packets_received: u64,
    bytes_received: u64,
    frames_decoded: u64,
    level: f64,
}

struct Sending {
    id: u64,
    /// A job is on the worker: what comes meanwhile waits.
    busy: bool,
    how: How,
}

enum How {
    Video {
        camera: ObjectId,
        /// Dropped first: the camera stops handing pictures over.
        _tap: CameraTap,
        slot: Arc<Mutex<Slot>>,
        worker: Worker<VideoEncode>,
    },
    Audio {
        /// The `AudioInput` sent, if any: another is another start.
        microphone: Option<ObjectId>,
        /// Dropped with the sender: the microphone stops capturing.
        _tap: Option<MicrophoneTap>,
        worker: Worker<Option<AudioEncode>>,
        timer: Option<TimerId>,
        /// When the source was last read.
        last: Time,
    },
    /// A video track with no camera sends its `pattern`.
    Pattern {
        worker: Worker<VideoEncode>,
        timer: Option<TimerId>,
        /// Pictures made so far: where the stripe is.
        made: u64,
    },
}

impl How {
    fn timer(&self) -> Option<TimerId> {
        match self {
            How::Audio { timer, .. } | How::Pattern { timer, .. } => *timer,
            How::Video { .. } => None,
        }
    }
}

/// The newest picture a camera gave, waiting to be encoded.
#[derive(Default)]
struct Slot {
    frame: Option<VideoFrame>,
    /// A job is on its way to the Engine thread to take it.
    posted: bool,
}

struct Receiving {
    id: u64,
    busy: bool,
    worker: Worker<Option<Decode>>,
}

/// A worker's answer to the Engine thread, which comes even when the
/// job never ends: a job that panics, or that is dropped with its
/// thread, answers `None`. A worker that answered nothing would leave
/// its track busy for good.
struct Answer<T: Send + 'static> {
    to: Option<(Reply, Then<T>)>,
}

/// What the Engine thread does with an [`Answer`].
type Then<T> = Box<dyn FnOnce(&Engine, Option<T>) + Send>;

impl<T: Send + 'static> Answer<T> {
    fn new(reply: Reply, then: impl FnOnce(&Engine, Option<T>) + Send + 'static) -> Self {
        Answer {
            to: Some((reply, Box::new(then))),
        }
    }

    fn send(mut self, value: T) {
        if let Some((reply, then)) = self.to.take() {
            reply.send(move |e| then(e, Some(value)));
        }
    }
}

impl<T: Send + 'static> Drop for Answer<T> {
    fn drop(&mut self) {
        if let Some((reply, then)) = self.to.take() {
            reply.send(move |e| then(e, None));
        }
    }
}

enum Decode {
    // Boxed, both: Opus's decoder state is some kilobytes, H.264's some
    // hundred bytes, and the worker keeps one of them.
    Video(Box<VideoDecode>, Vec<VideoTap>),
    Audio(Box<AudioDecode>),
}

/// What a received video track's pictures are given to, on the receiver's
/// thread, as they are decoded: [`tap_video`].
pub type VideoTap = Box<dyn FnMut(&VideoFrame) + Send>;

enum Tap {
    Audio(AudioTap),
    Video(VideoTap),
}

impl Tap {
    /// Gives the tap to the decoder it is for, on the receiver's thread.
    fn attach(self, d: &mut Option<Decode>) {
        match (self, d) {
            (Tap::Audio(t), Some(Decode::Audio(a))) => a.tap(t),
            (Tap::Video(t), Some(Decode::Video(_, taps))) => taps.push(t),
            _ => {}
        }
    }
}

/// Which connection and transceiver an object of one is, for the calls
/// made on the object (`RtpTransceiver.stop()`, [`tap_audio`]).
#[derive(Default)]
struct Owners {
    of: RefCell<HashMap<ObjectId, (ObjectId, usize)>>,
}

/// Sources given to tracks by [`set_audio_source`], each taken by the
/// first sender of its track.
#[derive(Default)]
struct Sources {
    of: RefCell<HashMap<ObjectId, Box<dyn AudioSource>>>,
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// A random UUID (version 4), a new track's id as a browser makes it.
pub(crate) fn uuid() -> String {
    let mut b = [0u8; 16];
    if getrandom::fill(&mut b).is_err() {
        // No randomness: unique within the process is what ids need.
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
        let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        b[8..].copy_from_slice(&n.to_be_bytes());
    }
    b[6] = (b[6] & 0x0f) | 0x40;
    b[8] = (b[8] & 0x3f) | 0x80;
    let h: String = b.iter().map(|x| format!("{x:02x}")).collect();
    format!(
        "{}-{}-{}-{}-{}",
        &h[0..8],
        &h[8..12],
        &h[12..16],
        &h[16..20],
        &h[20..32]
    )
}

/// Sends `source` from `track` (an audio `MediaTrack`) instead of its
/// `tone`, from the next time a connection starts sending it. It is taken
/// by that connection: a track sent again, or on a second connection,
/// needs another. A track with a `microphone` sends that instead, and
/// makes its source afresh each time it starts.
///
/// DECISION: one connection, one start. An `AudioSource` is read by one
/// encoder's thread and keeps where it is; two readers would each hear
/// half of it, and a source the sender let go may have been read to its
/// end. What a program wants sent more than once it hands over again.
pub fn set_audio_source(engine: &Engine, track: ObjectId, source: Box<dyn AudioSource>) {
    engine
        .extension::<Sources>()
        .of
        .borrow_mut()
        .insert(track, source);
}

/// Gives the sound `track` (a received audio `MediaTrack`) decodes to
/// `tap`, 48 kHz in one channel, on the receiver's thread, as it is
/// decoded. False when `track` is not a received track.
pub fn tap_audio(engine: &Engine, track: ObjectId, tap: AudioTap) -> bool {
    add_tap(engine, track, Tap::Audio(tap))
}

/// Gives the pictures `track` (a received video `MediaTrack`) decodes to
/// `tap`, on the receiver's thread, as they are decoded: to record them,
/// say, or look at them. False when `track` is not a received track.
pub fn tap_video(engine: &Engine, track: ObjectId, tap: VideoTap) -> bool {
    add_tap(engine, track, Tap::Video(tap))
}

fn add_tap(engine: &Engine, track: ObjectId, tap: Tap) -> bool {
    let Some((pc, idx)) = engine
        .extension::<Owners>()
        .of
        .borrow()
        .get(&track)
        .copied()
    else {
        return false;
    };
    driver::media_of(engine, pc, move |a| {
        let Some(tx) = a.media.txs.get_mut(idx).filter(|t| t.remote == track) else {
            return false;
        };
        let fits = matches!(
            (&tap, tx.kind),
            (Tap::Audio(_), Kind::Audio) | (Tap::Video(_), Kind::Video)
        );
        if !fits {
            return false;
        }
        match &tx.recv {
            Some(r) => {
                r.worker.run(move |d| tap.attach(d));
            }
            None => tx.taps.push(tap),
        }
        true
    })
    .unwrap_or(false)
}

// ---------------------------------------------------------------- objects

/// The kind of `rtc`'s transceiver `i`: what a script said, else its
/// tracks', else its media section's.
fn kind_of(pc: &mut RTCPeerConnection, media: &Media, i: usize) -> Kind {
    if let Some((k, _)) = media.hints.get(&i) {
        return *k;
    }
    if let Some(k) = pc
        .rtp_sender(RTCRtpSenderId::from(i))
        .and_then(|s| Kind::from_rtc(s.track().kind()))
    {
        return k;
    }
    if let Some(k) = pc
        .rtp_receiver(RTCRtpReceiverId::from(i))
        .and_then(|r| Kind::from_rtc(r.track().kind()))
    {
        return k;
    }
    let mid = pc.rtp_transceiver(i).and_then(|t| t.mid().clone());
    let sdps = [
        pc.remote_description().map(|d| d.sdp.clone()),
        pc.local_description().map(|d| d.sdp),
    ];
    mid.and_then(|mid| {
        sdps.iter()
            .flatten()
            .flat_map(|s| sections(s))
            .find(|s| s.mid.as_deref() == Some(mid.as_str()))
            .and_then(|s| Kind::of(&s.kind))
    })
    .unwrap_or(Kind::Audio)
}

/// Makes the objects of every transceiver `rtc` has and this has not.
fn ensure(e: &Engine, pc: ObjectId) {
    let need: Vec<(usize, Kind, Option<ObjectId>)> = driver::media_of(e, pc, |a| {
        let count = a.pc.get_transceivers().count();
        (a.media.txs.len()..count)
            .map(|i| {
                let kind = kind_of(a.pc, a.media, i);
                let local = a.media.hints.remove(&i).and_then(|(_, l)| l);
                (i, kind, local)
            })
            .collect()
    })
    .unwrap_or_default();
    for (i, kind, local) in need {
        let Some(tx) = make(e, pc, kind, local) else {
            return;
        };
        let (transceiver, remote) = (tx.transceiver, tx.remote);
        let kept = driver::media_of(e, pc, |a| {
            if a.media.txs.len() != i {
                return false;
            }
            a.media.txs.push(tx);
            true
        });
        if kept != Some(true) {
            return;
        }
        {
            let owners = e.extension::<Owners>();
            let mut of = owners.of.borrow_mut();
            of.insert(transceiver, (pc, i));
            of.insert(remote, (pc, i));
        }
        let _ = e.watch(transceiver, RtpTransceiver::DIRECTION.index, move |e, v| {
            direction_set(e, pc, i, v);
        });
        let _ = e.watch(remote, MediaTrack::VIDEO_OUTPUT.index, move |e, _| {
            output_set(e, pc, i);
        });
        let _ = e.watch(remote, MediaTrack::AUDIO_OUTPUT.index, move |e, _| {
            audio_output_set(e, pc, i);
        });
        if let Some(track) = local {
            watch_local(e, pc, track);
        }
    }
}

fn make(e: &Engine, pc: ObjectId, kind: Kind, local: Option<ObjectId>) -> Option<Tx> {
    let transceiver = e.create_native(RtpTransceiver::default(), Some(pc)).ok()?;
    let sender = e
        .create_native(
            RtpSender {
                track: local,
                ..RtpSender::default()
            },
            Some(transceiver),
        )
        .ok()?;
    let receiver = e
        .create_native(RtpReceiver::default(), Some(transceiver))
        .ok()?;
    let remote = e
        .create_native(
            MediaTrack {
                kind: Atom::from(kind.as_str()),
                muted: true,
                remote: true,
                ..MediaTrack::default()
            },
            Some(receiver),
        )
        .ok()?;
    let _ = e.set_internal(receiver, RtpReceiver::TRACK, Some(remote));
    let _ = e.set_internal(transceiver, RtpTransceiver::SENDER, Some(sender));
    let _ = e.set_internal(transceiver, RtpTransceiver::RECEIVER, Some(receiver));
    Some(Tx {
        kind,
        transceiver,
        sender,
        receiver,
        remote,
        local,
        stopped: false,
        told: false,
        send: None,
        recv: None,
        inbound: VecDeque::new(),
        out: None,
        speaker: None,
        taps: Vec::new(),
        stats: Stats::default(),
        warned: false,
        send_failed: false,
        recv_failed: false,
    })
}

/// A sent track's state decides whether it is sent: hear of it.
fn watch_local(e: &Engine, pc: ObjectId, track: ObjectId) {
    for p in [
        MediaTrack::ENABLED.index,
        MediaTrack::READY_STATE.index,
        MediaTrack::CAMERA.index,
        MediaTrack::MICROPHONE.index,
        MediaTrack::TONE.index,
        MediaTrack::PATTERN.index,
    ] {
        let _ = e.watch(track, p, move |e, _| touch(e, pc));
    }
}

/// Something sending depends on changed: look again at the next drive.
fn touch(e: &Engine, pc: ObjectId) {
    if driver::media_of(e, pc, |a| a.media.dirty = true).is_some() {
        driver::kick(e, pc);
    }
}

/// A script set a transceiver's `direction`: `rtc` renegotiates it.
fn direction_set(e: &Engine, pc: ObjectId, idx: usize, v: &Value) {
    let Value::String(s) = v else {
        return;
    };
    let d = RTCRtpTransceiverDirection::from(s.as_str());
    if d == RTCRtpTransceiverDirection::Unspecified {
        return;
    }
    let changed = driver::media_of(e, pc, |a| {
        if a.closed || a.media.txs.get(idx).is_none_or(|t| t.stopped) {
            return false;
        }
        let Some(mut t) = a.pc.rtp_transceiver(idx) else {
            return false;
        };
        if t.direction() == d {
            return false;
        }
        t.set_direction(d);
        a.media.dirty = true;
        true
    });
    if changed == Some(true) {
        driver::kick(e, pc);
    }
}

/// A received track's `videoOutput` changed: show its pictures there.
fn output_set(e: &Engine, pc: ObjectId, idx: usize) {
    let remote = driver::media_of(e, pc, |a| a.media.txs.get(idx).map(|t| t.remote)).flatten();
    let Some(remote) = remote else {
        return;
    };
    let target = e
        .untrack(|| e.get(remote, MediaTrack::VIDEO_OUTPUT))
        .ok()
        .flatten();
    let input = target.and_then(|t| VideoFrameInput::new(e, t).ok());
    driver::media_of(e, pc, |a| {
        if let Some(tx) = a.media.txs.get_mut(idx) {
            if let Some(old) = tx.out.take() {
                old.close();
            }
            tx.out = input;
        }
    });
}

/// A received track's `audioOutput` changed: play its sound there.
fn audio_output_set(e: &Engine, pc: ObjectId, idx: usize) {
    let remote = driver::media_of(e, pc, |a| {
        a.media
            .txs
            .get(idx)
            .filter(|t| t.kind == Kind::Audio)
            .map(|t| t.remote)
    })
    .flatten();
    let Some(remote) = remote else {
        return;
    };
    let target = e
        .untrack(|| e.get(remote, MediaTrack::AUDIO_OUTPUT))
        .ok()
        .flatten();
    let speaker = target.and_then(|t| {
        play_live(e, t, RATE)
            .inspect_err(|err| eprintln!("Ljos.WebRtc: audioOutput: {err}"))
            .ok()
    });
    // The old one stops once it is out of the connection's state.
    let old = driver::media_of(e, pc, |a| {
        let tx = a.media.txs.get_mut(idx)?;
        std::mem::replace(&mut tx.speaker, speaker)
    })
    .flatten();
    drop(old);
}

// ------------------------------------------------------------ the calls

/// What a script passed as a track: its object and what `rtc` needs.
struct Given {
    obj: ObjectId,
    kind: Kind,
    id: String,
    label: String,
}

fn given_track(e: &Engine, v: &Value) -> Result<Given, Refusal> {
    let not = || errors::type_error("a MediaTrack is needed");
    let Value::Object(obj) = v else {
        return Err(not());
    };
    let (kind, id, label, ended) = e
        .untrack(|| {
            e.with::<MediaTrack, _>(*obj, |t| {
                (
                    t.kind.to_string(),
                    t.track_id.to_string(),
                    t.label.to_string(),
                    t.ready_state.as_str() == "ended",
                )
            })
        })
        .map_err(|_| not())?;
    if ended {
        return Err(Refusal::new(errors::INVALID_STATE, "the track has ended"));
    }
    let kind = Kind::of(&kind).ok_or_else(|| errors::type_error("a track is audio or video"))?;
    Ok(Given {
        obj: *obj,
        kind,
        id,
        label,
    })
}

/// The strings of an array from a script.
fn strings(e: &Engine, v: &Value) -> Vec<String> {
    match v {
        Value::List(items) => items.iter().map(|i| driver::text(e, i)).collect(),
        Value::Js(_) => {
            let n = e
                .js_member(v, "length")
                .and_then(|n| n.as_number())
                .unwrap_or(0.0) as usize;
            (0..n)
                .filter_map(|i| e.js_member(v, &i.to_string()))
                .map(|i| driver::text(e, &i))
                .collect()
        }
        Value::String(s) => vec![s.to_string()],
        _ => Vec::new(),
    }
}

/// `rtc`'s track for `g`, in the first of `streams` (`-`, no stream, as
/// JSEP writes it, for none).
fn rtc_track(g: &Given, streams: &[String]) -> MediaStreamTrack {
    MediaStreamTrack::new(
        streams.first().cloned().unwrap_or_else(|| "-".to_owned()),
        g.id.clone(),
        g.label.clone(),
        g.kind.rtc(),
        vec![RTCRtpEncodingParameters {
            active: true,
            ..RTCRtpEncodingParameters::default()
        }],
    )
}

fn already_sent(media: &Media, track: ObjectId) -> bool {
    media
        .txs
        .iter()
        .any(|t| t.local == Some(track) && !t.stopped)
        || media.hints.values().any(|(_, l)| *l == Some(track))
}

pub(crate) fn add_track(
    e: &Engine,
    pc: ObjectId,
    track: &Value,
    streams: &Value,
) -> Result<ObjectId, Refusal> {
    let g = given_track(e, track)?;
    let streams = strings(e, streams);
    let idx = driver::media_make(e, pc, |a| {
        if a.closed {
            return Err(Refusal::closed());
        }
        if already_sent(a.media, g.obj) {
            return Err(Refusal::new(
                errors::INVALID_ACCESS,
                "the track is already sent on this connection",
            ));
        }
        let id = a.pc.add_track(rtc_track(&g, &streams))?;
        if streams.len() > 1
            && let Some(mut s) = a.pc.rtp_sender(id)
        {
            s.set_streams(streams.clone());
        }
        let idx = usize::from(id);
        match a.media.txs.get_mut(idx) {
            Some(tx) => tx.local = Some(g.obj),
            None => {
                a.media.hints.insert(idx, (g.kind, Some(g.obj)));
            }
        }
        a.media.dirty = true;
        Ok(idx)
    })??;
    ensure(e, pc);
    let sender = driver::media_of(e, pc, |a| a.media.txs.get(idx).map(|t| t.sender)).flatten();
    let sender = sender.ok_or_else(|| Refusal::new(errors::OPERATION, "no sender was made"))?;
    // A transceiver taken over has its objects already.
    if e.untrack(|| e.get(sender, RtpSender::TRACK)).ok().flatten() != Some(g.obj) {
        let _ = e.set_internal(sender, RtpSender::TRACK, Some(g.obj));
        watch_local(e, pc, g.obj);
    }
    sync(e, pc);
    driver::kick(e, pc);
    Ok(sender)
}

pub(crate) fn add_transceiver(
    e: &Engine,
    pc: ObjectId,
    what: &Value,
    init: &Value,
) -> Result<ObjectId, Refusal> {
    let direction = match driver::member(e, init, "direction") {
        Some(d) => {
            let d = RTCRtpTransceiverDirection::from(driver::text(e, &d).as_str());
            if d == RTCRtpTransceiverDirection::Unspecified {
                return Err(errors::type_error("not a transceiver's direction"));
            }
            d
        }
        None => RTCRtpTransceiverDirection::Sendrecv,
    };
    let streams = driver::member(e, init, "streams")
        .map(|s| strings(e, &s))
        .unwrap_or_default();
    let given = match what {
        Value::Object(_) => Some(given_track(e, what)?),
        _ => None,
    };
    let kind = match &given {
        Some(g) => g.kind,
        None => Kind::of(&driver::text(e, what))
            .ok_or_else(|| errors::type_error("a transceiver is for \"audio\" or \"video\""))?,
    };
    let encoding = || {
        vec![RTCRtpEncodingParameters {
            active: true,
            ..RTCRtpEncodingParameters::default()
        }]
    };
    let idx = driver::media_make(e, pc, |a| {
        if a.closed {
            return Err(Refusal::closed());
        }
        let idx = match &given {
            Some(g) => {
                if already_sent(a.media, g.obj) {
                    return Err(Refusal::new(
                        errors::INVALID_ACCESS,
                        "the track is already sent on this connection",
                    ));
                }
                // `rtc` makes a transceiver of a track only to send it.
                let made = if direction.has_send() {
                    direction
                } else {
                    RTCRtpTransceiverDirection::Sendrecv
                };
                a.pc.add_transceiver_from_track(
                    rtc_track(g, &streams),
                    Some(RTCRtpTransceiverInit {
                        direction: made,
                        streams: streams.clone(),
                        send_encodings: encoding(),
                    }),
                )?
            }
            // One that sends with no track yet. `rtc` would make its
            // sender a track of its own, in a stream of a random id, and
            // the offer's `a=msid` would name that stream: the other end
            // would hear of a stream the page never gave (JSEP §5.2.1:
            // the page's streams, or `-` for none). So it is made with a
            // track that stands in, in the page's first stream.
            None if direction.has_send() => {
                let id = uuid();
                a.pc.add_transceiver_from_track(
                    MediaStreamTrack::new(
                        streams.first().cloned().unwrap_or_else(|| "-".to_owned()),
                        id.clone(),
                        id,
                        kind.rtc(),
                        encoding(),
                    ),
                    Some(RTCRtpTransceiverInit {
                        direction,
                        streams: streams.clone(),
                        send_encodings: encoding(),
                    }),
                )?
            }
            None => a.pc.add_transceiver_from_kind(kind.rtc(), None)?,
        };
        if let Some(mut t) = a.pc.rtp_transceiver(idx)
            && t.direction() != direction
        {
            t.set_direction(direction);
        }
        a.media
            .hints
            .insert(idx, (kind, given.as_ref().map(|g| g.obj)));
        a.media.dirty = true;
        Ok(idx)
    })??;
    ensure(e, pc);
    let transceiver =
        driver::media_of(e, pc, |a| a.media.txs.get(idx).map(|t| t.transceiver)).flatten();
    let transceiver =
        transceiver.ok_or_else(|| Refusal::new(errors::OPERATION, "no transceiver was made"))?;
    sync(e, pc);
    driver::kick(e, pc);
    Ok(transceiver)
}

#[derive(Clone, Copy)]
pub(crate) enum Part {
    Transceiver,
    Sender,
    Receiver,
}

/// `getTransceivers()`, `getSenders()`, `getReceivers()`: a stopped
/// transceiver's sender and receiver are not listed.
pub(crate) fn list(e: &Engine, pc: ObjectId, part: Part) -> LjosList {
    ensure(e, pc);
    let objs = driver::media_of(e, pc, |a| {
        a.media
            .txs
            .iter()
            .filter_map(|t| match part {
                Part::Transceiver => Some(t.transceiver),
                Part::Sender => (!t.stopped).then_some(t.sender),
                Part::Receiver => (!t.stopped).then_some(t.receiver),
            })
            .collect::<Vec<_>>()
    })
    .unwrap_or_default();
    objs.into_iter().collect()
}

/// `RtpTransceiver.stop()`.
pub(crate) fn stop_transceiver(e: &Engine, transceiver: ObjectId) {
    let Some((pc, idx)) = e
        .extension::<Owners>()
        .of
        .borrow()
        .get(&transceiver)
        .copied()
    else {
        return;
    };
    let stopped = driver::media_of(e, pc, |a| {
        let tx = a.media.txs.get_mut(idx)?;
        if tx.stopped {
            return None;
        }
        tx.stopped = true;
        if let Some(mut t) = a.pc.rtp_transceiver(idx) {
            let _ = t.stop();
        }
        a.media.dirty = true;
        Some(tx.remote)
    })
    .flatten();
    if let Some(remote) = stopped {
        driver::set_text(e, remote, MediaTrack::READY_STATE, "ended");
        sync(e, pc);
        driver::kick(e, pc);
    }
}

// ------------------------------------------------------------------ sync

/// A media section of a description, as far as tracks need it.
#[derive(Debug, Default)]
struct Section {
    kind: String,
    mid: Option<String>,
    direction: String,
    rejected: bool,
    streams: Vec<String>,
    track: Option<String>,
}

impl Section {
    fn sends(&self) -> bool {
        !self.rejected && matches!(self.direction.as_str(), "sendrecv" | "sendonly")
    }
}

fn sections(sdp: &str) -> Vec<Section> {
    let mut out: Vec<Section> = Vec::new();
    for line in sdp.lines() {
        let l = line.trim_end();
        if let Some(m) = l.strip_prefix("m=") {
            let mut parts = m.split(' ');
            let kind = parts.next().unwrap_or_default().to_owned();
            let rejected = parts.next() == Some("0");
            out.push(Section {
                kind,
                direction: "sendrecv".to_owned(),
                rejected,
                ..Section::default()
            });
            continue;
        }
        let Some(s) = out.last_mut() else {
            continue;
        };
        if let Some(d) = l
            .strip_prefix("a=")
            .filter(|d| matches!(*d, "sendrecv" | "sendonly" | "recvonly" | "inactive"))
        {
            s.direction = d.to_owned();
        } else if let Some(mid) = l.strip_prefix("a=mid:") {
            s.mid = Some(mid.to_owned());
        } else if let Some(msid) = l.strip_prefix("a=msid:") {
            let mut parts = msid.split_whitespace();
            if let Some(stream) = parts.next()
                && stream != "-"
                && !s.streams.iter().any(|x| x == stream)
            {
                s.streams.push(stream.to_owned());
            }
            if let Some(track) = parts.next() {
                s.track = Some(track.to_owned());
            }
        }
    }
    out
}

/// What QML is to hear of one transceiver.
struct View {
    transceiver: ObjectId,
    receiver: ObjectId,
    remote: ObjectId,
    mid: Value,
    direction: String,
    current: Value,
    /// `track` is to be told, with the sent track's id and its streams.
    announce: Option<(Option<String>, Vec<String>)>,
}

/// What a sent track's object says of sending it.
#[derive(Clone, Copy)]
struct Local {
    live: bool,
    camera: Option<ObjectId>,
    microphone: Option<ObjectId>,
    tone: f64,
    pattern: bool,
}

fn local_state(e: &Engine, track: ObjectId) -> Local {
    e.untrack(|| {
        e.with::<MediaTrack, _>(track, |t| Local {
            live: t.enabled && t.ready_state.as_str() == "live",
            camera: t.camera,
            microphone: t.microphone,
            tone: t.tone,
            pattern: t.pattern.as_str() == "bars",
        })
    })
    .unwrap_or(Local {
        live: false,
        camera: None,
        microphone: None,
        tone: 0.0,
        pattern: false,
    })
}

/// Tells QML what the transceivers are now: their `mid`, directions and
/// received tracks, and `track` for each the other end began sending;
/// then starts and stops sending to match. Run by a drive whose
/// descriptions or connection state changed, before the requests it
/// settles, and by the calls that make transceivers.
pub(crate) fn sync(e: &Engine, pc: ObjectId) {
    ensure(e, pc);
    let locals: Vec<(usize, ObjectId)> = driver::media_of(e, pc, |a| {
        a.media
            .txs
            .iter()
            .enumerate()
            .filter_map(|(i, t)| Some((i, t.local?)))
            .collect()
    })
    .unwrap_or_default();
    let locals: HashMap<usize, Local> = locals
        .into_iter()
        .map(|(i, t)| (i, local_state(e, t)))
        .collect();
    let Some((views, stops, starts)) = driver::media_of(e, pc, |a| {
        let local_sdp = a.pc.local_description().map(|d| d.sdp);
        let remote_sdp = a.pc.remote_description().map(|d| d.sdp.clone());
        let local = local_sdp.as_deref().map(sections).unwrap_or_default();
        let remote = remote_sdp.as_deref().map(sections).unwrap_or_default();
        let mut views = Vec::new();
        let mut stops = Vec::new();
        let mut starts = Vec::new();
        for (i, tx) in a.media.txs.iter_mut().enumerate() {
            let Some(t) = a.pc.rtp_transceiver(i) else {
                continue;
            };
            let rtc_mid = t.mid().clone();
            let direction = t.direction();
            let current = t.current_direction();
            // A mid is the transceiver's once a description that has it
            // is applied.
            let applied = |m: &String| {
                local
                    .iter()
                    .chain(&remote)
                    .any(|s| s.mid.as_ref() == Some(m))
            };
            let mid = rtc_mid.filter(applied);
            let theirs = mid
                .as_ref()
                .and_then(|m| remote.iter().find(|s| s.mid.as_ref() == Some(m)));
            let announce = match theirs {
                Some(s) if s.sends() && !tx.stopped => (!std::mem::replace(&mut tx.told, true))
                    .then(|| (s.track.clone(), s.streams.clone())),
                _ => {
                    tx.told = false;
                    None
                }
            };
            let current_v = if tx.stopped || current == RTCRtpTransceiverDirection::Unspecified {
                Value::Null
            } else {
                Value::String(Atom::from(current.to_string().as_str()))
            };
            views.push(View {
                transceiver: tx.transceiver,
                receiver: tx.receiver,
                remote: tx.remote,
                mid: mid.map_or(Value::Null, |m| Value::String(Atom::from(m.as_str()))),
                direction: if tx.stopped {
                    "stopped".to_owned()
                } else {
                    direction.to_string()
                },
                current: current_v,
                announce,
            });
            // Whether it sends, and what.
            let local = locals.get(&i).copied();
            let want = local.filter(|l| {
                a.media.connected
                    && !a.closed
                    && !tx.stopped
                    && !tx.send_failed
                    && current.has_send()
                    && l.live
                    && (tx.kind == Kind::Audio || l.camera.is_some() || l.pattern)
            });
            let same = match (&tx.send, want) {
                (
                    Some(Sending {
                        how: How::Video { camera, .. },
                        ..
                    }),
                    Some(l),
                ) => Some(*camera) == l.camera,
                (
                    Some(Sending {
                        how: How::Pattern { .. },
                        ..
                    }),
                    Some(l),
                ) => l.camera.is_none(),
                (
                    Some(Sending {
                        how: How::Audio { microphone, .. },
                        ..
                    }),
                    Some(l),
                ) => *microphone == l.microphone,
                (None, None) => true,
                _ => false,
            };
            if !same {
                if let Some(s) = tx.send.take() {
                    stops.push(s);
                }
                if want.is_some() {
                    a.media.next += 1;
                    starts.push((i, tx.kind, tx.local, a.media.next));
                }
            }
        }
        (views, stops, (starts, a.now))
    }) else {
        return;
    };
    for s in stops {
        if let Some(t) = s.how.timer() {
            e.cancel_call(t);
        }
    }
    for v in &views {
        set_value(e, v.transceiver, RtpTransceiver::MID, v.mid.clone());
        driver::set_text(e, v.transceiver, RtpTransceiver::DIRECTION, &v.direction);
        set_value(
            e,
            v.transceiver,
            RtpTransceiver::CURRENT_DIRECTION,
            v.current.clone(),
        );
        if let Some((Some(id), _)) = &v.announce {
            driver::set_text(e, v.remote, MediaTrack::TRACK_ID, id);
        }
    }
    for v in views {
        let Some((_, streams)) = v.announce else {
            continue;
        };
        if !e.is_alive(pc) {
            return;
        }
        let streams = streams
            .into_iter()
            .map(|s| Value::String(Atom::from(s.as_str())))
            .collect();
        let _ = e.emit_by_name(
            pc,
            "track",
            &[
                Value::Object(v.receiver),
                Value::Object(v.remote),
                Value::Object(v.transceiver),
                Value::List(Arc::new(streams)),
            ],
        );
    }
    let (starts, now) = starts;
    for (idx, kind, track, id) in starts {
        // The `track` handlers above may have changed what is sent.
        let Some(local) = still_wanted(e, pc, idx, kind, track) else {
            continue;
        };
        let how = match kind {
            Kind::Video => match local.camera {
                Some(c) => start_video(e, pc, idx, id, c, now),
                None => start_pattern(e, pc, idx, id, now),
            },
            Kind::Audio => start_audio(e, pc, idx, id, track, local, now),
        };
        let how = match how {
            Ok(Some(how)) => how,
            // A camera that is no longer one: there is nothing to send.
            Ok(None) => continue,
            Err(err) => {
                // Tried once, as a receiver's thread is: the track is sent
                // no more, and the next sync does not try again.
                driver::media_of(e, pc, |a| {
                    let Some(tx) = a.media.txs.get_mut(idx) else {
                        return;
                    };
                    tx.send_failed = true;
                    if !std::mem::replace(&mut tx.warned, true) {
                        let what = match kind {
                            Kind::Video => "video",
                            Kind::Audio => "audio",
                        };
                        eprintln!(
                            "Ljos.WebRtc: no thread to encode {what} on: {err}; the track is sent no more"
                        );
                    }
                });
                continue;
            }
        };
        let extra = driver::media_of(e, pc, |a| {
            let Some(tx) = a.media.txs.get_mut(idx) else {
                return Some(Sending {
                    id,
                    busy: false,
                    how,
                });
            };
            if tx.send.is_some() || a.closed || tx.stopped {
                // Started meanwhile, by a handler that called back in, or
                // closed or stopped while it was being started.
                return Some(Sending {
                    id,
                    busy: false,
                    how,
                });
            }
            tx.send = Some(Sending {
                id,
                busy: false,
                how,
            });
            None
        })
        .flatten();
        if let Some(t) = extra.and_then(|s| s.how.timer()) {
            e.cancel_call(t);
        }
    }
}

/// What a start that was decided before the `track` handlers ran should
/// send now, read again: a handler may have closed the connection, stopped
/// the transceiver, started it from a sync of its own, or given the track
/// another camera or microphone. `None` when nothing should start; any
/// change a handler made to the track marks the connection for another
/// sync, which starts what is wanted then.
fn still_wanted(
    e: &Engine,
    pc: ObjectId,
    idx: usize,
    kind: Kind,
    track: Option<ObjectId>,
) -> Option<Local> {
    let local = local_state(e, track?);
    driver::media_of(e, pc, |a| {
        let tx = a.media.txs.get(idx)?;
        let sends =
            a.pc.rtp_transceiver(idx)
                .is_some_and(|t| t.current_direction().has_send());
        (a.media.connected
            && !a.closed
            && tx.local == track
            && !tx.stopped
            && !tx.send_failed
            && tx.send.is_none()
            && sends
            && local.live
            && (kind == Kind::Audio || local.camera.is_some() || local.pattern))
            .then_some(local)
    })
    .flatten()
}

fn set_value(e: &Engine, obj: ObjectId, p: Prop<Value>, v: Value) {
    let same = e
        .untrack(|| e.get(obj, p))
        .is_ok_and(|old| match (&old, &v) {
            (Value::Null, Value::Null) => true,
            (Value::String(a), Value::String(b)) => a == b,
            _ => false,
        });
    if !same {
        let _ = e.set_internal(obj, p, v);
    }
}

// -------------------------------------------------------------- sending

fn start_video(
    e: &Engine,
    pc: ObjectId,
    idx: usize,
    id: u64,
    camera: ObjectId,
    now: Instant,
) -> std::io::Result<Option<How>> {
    let worker = Worker::spawn("ljos-webrtc-h264", move || {
        VideoEncode::new(now, VIDEO_KBPS)
    })?;
    let slot = Arc::new(Mutex::new(Slot::default()));
    let post = Platform::of(e).poster();
    let shared = Arc::clone(&slot);
    let Ok(tap) = tap_camera(e, camera, move |frame| {
        let first = {
            let mut s = lock(&shared);
            s.frame = Some(frame.clone());
            !std::mem::replace(&mut s.posted, true)
        };
        if first {
            post.send(move |e| frame_ready(e, pc, idx, id));
        }
    }) else {
        return Ok(None);
    };
    Ok(Some(How::Video {
        camera,
        _tap: tap,
        slot,
        worker,
    }))
}

fn start_audio(
    e: &Engine,
    pc: ObjectId,
    idx: usize,
    id: u64,
    track: Option<ObjectId>,
    local: Local,
    now: Instant,
) -> std::io::Result<Option<How>> {
    let (source, tap) = match local.microphone {
        Some(input) => microphone_source(e, pc, idx, input),
        None => {
            let given = track.and_then(|t| e.extension::<Sources>().of.borrow_mut().remove(&t));
            let source = given.unwrap_or_else(|| Box::new(Tone::new(local.tone)));
            (source, None)
        }
    };
    let worker = Worker::spawn("ljos-webrtc-opus", move || {
        AudioEncode::new(now, source)
            .inspect_err(|err| eprintln!("Ljos.WebRtc: no Opus encoder: {err}"))
            .ok()
    })?;
    let at = e.now();
    let timer = e.call_at(at.saturating_add(AUDIO_TICK), move |e| {
        audio_tick(e, pc, idx, id);
    });
    Ok(Some(How::Audio {
        microphone: local.microphone,
        _tap: tap,
        worker,
        timer: Some(timer),
        last: at,
    }))
}

/// What `input`'s microphone hears, as a sender's source; silence, said
/// once, when the program may not hear it.
fn microphone_source(
    e: &Engine,
    pc: ObjectId,
    idx: usize,
    input: ObjectId,
) -> (Box<dyn AudioSource>, Option<MicrophoneTap>) {
    let heard = Heard::default();
    let keep = heard.clone();
    match tap_microphone(e, input, move |f| {
        keep.hear(f.sample_rate(), usize::from(f.channels()), f.samples());
    }) {
        Ok(tap) => (Box::new(MicrophoneSource::new(heard)), Some(tap)),
        Err(err) => {
            driver::media_of(e, pc, |a| {
                if let Some(tx) = a.media.txs.get_mut(idx)
                    && !std::mem::replace(&mut tx.warned, true)
                {
                    eprintln!("Ljos.WebRtc: the microphone is not sent: {err}; silence is");
                }
            });
            (Box::new(Tone::new(0.0)), None)
        }
    }
}

fn start_pattern(
    e: &Engine,
    pc: ObjectId,
    idx: usize,
    id: u64,
    now: Instant,
) -> std::io::Result<Option<How>> {
    let worker = Worker::spawn("ljos-webrtc-h264", move || {
        VideoEncode::new(now, VIDEO_KBPS)
    })?;
    let timer = e.call_at(e.now(), move |e| pattern_tick(e, pc, idx, id));
    Ok(Some(How::Pattern {
        worker,
        timer: Some(timer),
        made: 0,
    }))
}

/// Colour bars at three quarters, as a test card has them, and a stripe
/// of white that crosses them once every four seconds.
fn bars(n: u64) -> VideoFrame {
    const BARS: [[u8; 3]; 7] = [
        [191, 191, 191],
        [191, 191, 0],
        [0, 191, 191],
        [0, 191, 0],
        [191, 0, 191],
        [191, 0, 0],
        [0, 0, 191],
    ];
    let (w, h) = PATTERN_SIZE;
    let stripe = (n * u64::from(w) / 120 % u64::from(w)) as u32;
    let mut px = Vec::with_capacity((w * h * 4) as usize);
    for _ in 0..h {
        for x in 0..w {
            let [r, g, b] = if x.abs_diff(stripe) < 4 {
                [255, 255, 255]
            } else {
                BARS[(x * 7 / w) as usize]
            };
            px.extend([r, g, b, 255]);
        }
    }
    VideoFrame::rgba(w, h, px).unwrap_or_else(|_| unreachable!("the size and the pixels agree"))
}

fn pattern_tick(e: &Engine, pc: ObjectId, idx: usize, id: u64) {
    let now_t = e.now();
    sending(e, pc, idx, id, |s, now| {
        let busy = s.busy;
        let How::Pattern {
            worker,
            timer,
            made,
        } = &mut s.how
        else {
            return;
        };
        *timer = Some(e.call_at(now_t.saturating_add(PATTERN_TICK), move |e| {
            pattern_tick(e, pc, idx, id);
        }));
        if busy {
            // A picture is skipped, as a slow encoder drops one.
            return;
        }
        let n = *made;
        *made += 1;
        let answer = Answer::new(
            Platform::of(e).expect_for("WebRTC video encode", Some(pc)),
            move |e, r| encoded(e, pc, idx, id, r),
        );
        // A thread that has ended answers `None`, which stops the sender.
        s.busy = worker.run(move |enc| {
            answer.send(enc.encode(&bars(n), now).map_err(|err| err.to_string()));
        });
    });
}

/// A sending transceiver `idx` of `pc` whose work is `id`, and what to do
/// with it, with the hub held.
fn sending<R>(
    e: &Engine,
    pc: ObjectId,
    idx: usize,
    id: u64,
    f: impl FnOnce(&mut Sending, Instant) -> R,
) -> Option<R> {
    driver::media_of(e, pc, |a| {
        let s = a
            .media
            .txs
            .get_mut(idx)?
            .send
            .as_mut()
            .filter(|s| s.id == id)?;
        Some(f(s, a.now))
    })
    .flatten()
}

/// A picture is waiting: encode it unless one is being encoded.
fn frame_ready(e: &Engine, pc: ObjectId, idx: usize, id: u64) {
    sending(e, pc, idx, id, |s, now| {
        let How::Video { slot, worker, .. } = &s.how else {
            return;
        };
        let frame = {
            let mut slot = lock(slot);
            slot.posted = false;
            if s.busy {
                return;
            }
            slot.frame.take()
        };
        let Some(frame) = frame else {
            return;
        };
        let answer = Answer::new(
            Platform::of(e).expect_for("WebRTC video encode", Some(pc)),
            move |e, r| encoded(e, pc, idx, id, r),
        );
        s.busy = worker.run(move |enc| {
            answer.send(enc.encode(&frame, now).map_err(|err| err.to_string()));
        });
    });
}

fn audio_tick(e: &Engine, pc: ObjectId, idx: usize, id: u64) {
    let now_t = e.now();
    sending(e, pc, idx, id, |s, now| {
        let busy = s.busy;
        let How::Audio {
            worker,
            timer,
            last,
            ..
        } = &mut s.how
        else {
            return;
        };
        *timer = Some(e.call_at(now_t.saturating_add(AUDIO_TICK), move |e| {
            audio_tick(e, pc, idx, id);
        }));
        if busy {
            // What the source makes meanwhile is read at the next tick.
            return;
        }
        let elapsed = now_t.saturating_since(*last);
        *last = now_t;
        let answer = Answer::new(
            Platform::of(e).expect_for("WebRTC audio encode", Some(pc)),
            move |e, r| encoded(e, pc, idx, id, r),
        );
        s.busy = worker.run(move |enc| {
            answer.send(match enc {
                Some(enc) => enc.tick(elapsed, now).map_err(|err| err.to_string()),
                None => Ok(Encoded::default()),
            });
        });
    });
}

/// A worker encoded something: stamp it with what negotiation settled,
/// give it to `rtc`, and count it. `None` when its thread has ended: the
/// sender stops, its timer with it, and is not started again.
fn encoded(e: &Engine, pc: ObjectId, idx: usize, id: u64, r: Option<Result<Encoded, String>>) {
    let Some(r) = r else {
        let gone = driver::media_of(e, pc, |a| {
            let tx = a.media.txs.get_mut(idx)?;
            tx.send.as_ref().filter(|s| s.id == id)?;
            tx.send_failed = true;
            if !std::mem::replace(&mut tx.warned, true) {
                eprintln!("Ljos.WebRtc: the encoder's thread ended; the track is sent no more");
            }
            tx.send.take()
        })
        .flatten();
        if let Some(t) = gone.and_then(|s| s.how.timer()) {
            e.cancel_call(t);
        }
        return;
    };
    let done = driver::media_of(e, pc, |a| {
        let tx = a.media.txs.get_mut(idx)?;
        let s = tx.send.as_mut().filter(|s| s.id == id)?;
        s.busy = false;
        let more = match &s.how {
            How::Video { slot, .. } => lock(slot).frame.is_some(),
            How::Audio { .. } | How::Pattern { .. } => false,
        };
        match r {
            Ok(enc) if !enc.packets.is_empty() => {
                if let Some(mut sender) = a.pc.rtp_sender(RTCRtpSenderId::from(idx)) {
                    let ssrc = sender.track().ssrcs().next();
                    let pt = sender
                        .get_parameters()
                        .rtp_parameters
                        .codecs
                        .first()
                        .map(|c| c.payload_type);
                    if let (Some(ssrc), Some(pt)) = (ssrc, pt) {
                        for mut p in enc.packets {
                            p.header.ssrc = ssrc;
                            p.header.payload_type = pt;
                            match sender.write_rtp(a.now, p) {
                                Ok(()) => tx.stats.packets_sent += 1,
                                Err(err) if !tx.warned => {
                                    tx.warned = true;
                                    eprintln!("Ljos.WebRtc: a packet was not sent: {err}");
                                }
                                Err(_) => {}
                            }
                        }
                        tx.stats.bytes_sent += enc.bytes as u64;
                        tx.stats.frames_encoded += u64::from(enc.frames);
                    }
                }
            }
            Ok(_) => {}
            Err(err) => {
                if !std::mem::replace(&mut tx.warned, true) {
                    eprintln!("Ljos.WebRtc: encoding failed: {err}");
                }
            }
        }
        Some((tx.sender, tx.stats, more))
    })
    .flatten();
    let Some((sender, stats, more)) = done else {
        return;
    };
    driver::kick(e, pc);
    set_count(e, sender, RtpSender::PACKETS_SENT, stats.packets_sent);
    set_number(e, sender, RtpSender::BYTES_SENT, stats.bytes_sent as f64);
    set_count(e, sender, RtpSender::FRAMES_ENCODED, stats.frames_encoded);
    if more {
        frame_ready(e, pc, idx, id);
    }
}

fn set_count(e: &Engine, obj: ObjectId, p: Prop<i32>, v: u64) {
    driver::set_int(e, obj, p, i32::try_from(v).unwrap_or(i32::MAX));
}

fn set_number(e: &Engine, obj: ObjectId, p: Prop<f64>, v: f64) {
    if e.untrack(|| e.get(obj, p)) != Ok(v) {
        let _ = e.set_internal(obj, p, v);
    }
}

// ------------------------------------------------------------ receiving

/// A packet `rtc` received for the track `track`: kept for its receiver's
/// worker, which [`dispatch`] hands it to once the drive is done.
pub(crate) fn inbound(
    pc: &mut RTCPeerConnection,
    media: &mut Media,
    track: &str,
    packet: rtc::rtp::Packet,
) {
    for (i, tx) in media.txs.iter_mut().enumerate() {
        let ours = pc
            .rtp_receiver(RTCRtpReceiverId::from(i))
            .is_some_and(|r| r.track().track_id() == track);
        if !ours {
            continue;
        }
        tx.stats.packets_received += 1;
        tx.stats.bytes_received += packet.payload.len() as u64;
        if tx.recv_failed {
            return;
        }
        if tx.inbound.len() >= INBOUND_MOST {
            tx.inbound.pop_front();
        }
        tx.inbound.push_back(packet);
        return;
    }
}

/// What a receiver's worker made of a batch.
#[derive(Default)]
struct Decoded {
    frames: u64,
    /// The sum of the squares of the samples, and how many: the batch's
    /// level.
    squares: f64,
    samples: usize,
    error: Option<String>,
}

/// Hands each receiver with packets waiting and an idle worker its
/// packets, starting the worker the first time.
pub(crate) fn dispatch(e: &Engine, pc: ObjectId, media: &mut Media) {
    for (idx, tx) in media.txs.iter_mut().enumerate() {
        if tx.inbound.is_empty() || tx.recv.as_ref().is_some_and(|r| r.busy) {
            continue;
        }
        if tx.recv.is_none() {
            let kind = tx.kind;
            let worker = Worker::spawn("ljos-webrtc-decode", move || {
                let d = match kind {
                    Kind::Video => {
                        VideoDecode::new().map(|v| Decode::Video(Box::new(v), Vec::new()))
                    }
                    Kind::Audio => AudioDecode::new().map(|a| Decode::Audio(Box::new(a))),
                };
                d.inspect_err(|err| eprintln!("Ljos.WebRtc: no decoder: {err}"))
                    .ok()
            });
            let worker = match worker {
                Ok(worker) => worker,
                Err(err) => {
                    // Tried once: what arrives from now on is dropped.
                    tx.recv_failed = true;
                    tx.inbound.clear();
                    if !std::mem::replace(&mut tx.warned, true) {
                        eprintln!("Ljos.WebRtc: no thread to decode on: {err}");
                    }
                    continue;
                }
            };
            for tap in tx.taps.drain(..) {
                worker.run(move |d| tap.attach(d));
            }
            media.next += 1;
            tx.recv = Some(Receiving {
                id: media.next,
                busy: false,
                worker,
            });
        }
        let Some(r) = tx.recv.as_mut() else {
            continue;
        };
        let batch: Vec<rtc::rtp::Packet> = tx.inbound.drain(..).collect();
        let out = tx.out.clone();
        let speaker = tx.speaker.as_ref().map(|(_, feed)| feed.clone());
        let id = r.id;
        let answer = Answer::new(
            Platform::of(e).expect_for("WebRTC decode", Some(pc)),
            move |e, got| decoded(e, pc, idx, id, got),
        );
        r.busy = r.worker.run(move |d| {
            let mut got = Decoded::default();
            match d {
                Some(Decode::Video(v, taps)) => {
                    for p in &batch {
                        match v.push(p) {
                            Ok(frames) => {
                                for f in frames {
                                    got.frames += 1;
                                    for tap in taps.iter_mut() {
                                        tap(&f);
                                    }
                                    if let Some(out) = &out {
                                        let _ = out.send(f);
                                    }
                                }
                            }
                            Err(err) => got.error = Some(err.to_string()),
                        }
                    }
                }
                Some(Decode::Audio(a)) => {
                    for p in &batch {
                        match a.push(p) {
                            Ok(pcm) => {
                                if let Some(speaker) = &speaker {
                                    speaker.push(pcm);
                                }
                                got.frames += 1;
                                got.squares +=
                                    pcm.iter().map(|s| f64::from(*s).powi(2)).sum::<f64>();
                                got.samples += pcm.len();
                            }
                            Err(err) => got.error = Some(err.to_string()),
                        }
                    }
                }
                None => {}
            }
            answer.send(got);
        });
    }
}

/// A worker decoded a batch: show and count it. `None` when its thread
/// has ended: what arrives from then on is counted and dropped.
fn decoded(e: &Engine, pc: ObjectId, idx: usize, id: u64, got: Option<Decoded>) {
    let Some(got) = got else {
        driver::media_of(e, pc, |a| {
            let tx = a.media.txs.get_mut(idx)?;
            tx.recv.take_if(|r| r.id == id)?;
            tx.recv_failed = true;
            tx.inbound.clear();
            if !std::mem::replace(&mut tx.warned, true) {
                eprintln!("Ljos.WebRtc: the decoder's thread ended; what arrives is dropped");
            }
            Some(())
        });
        return;
    };
    let done = driver::media_of(e, pc, |a| {
        let tx = a.media.txs.get_mut(idx)?;
        let r = tx.recv.as_mut().filter(|r| r.id == id)?;
        r.busy = false;
        tx.stats.frames_decoded += got.frames;
        if got.samples > 0 {
            tx.stats.level = (got.squares / got.samples as f64).sqrt();
        }
        if let Some(err) = &got.error
            && !std::mem::replace(&mut tx.warned, true)
        {
            eprintln!("Ljos.WebRtc: decoding failed: {err}");
        }
        let more = !tx.inbound.is_empty();
        if more {
            dispatch(e, pc, a.media);
        }
        let tx = &a.media.txs[idx];
        Some((tx.receiver, tx.remote, tx.kind, tx.stats))
    })
    .flatten();
    let Some((receiver, remote, kind, stats)) = done else {
        return;
    };
    set_count(
        e,
        receiver,
        RtpReceiver::PACKETS_RECEIVED,
        stats.packets_received,
    );
    set_number(
        e,
        receiver,
        RtpReceiver::BYTES_RECEIVED,
        stats.bytes_received as f64,
    );
    set_count(
        e,
        receiver,
        RtpReceiver::FRAMES_DECODED,
        stats.frames_decoded,
    );
    if kind == Kind::Audio {
        set_number(e, receiver, RtpReceiver::AUDIO_LEVEL, stats.level);
    }
    if stats.frames_decoded > 0 && e.untrack(|| e.get(remote, MediaTrack::MUTED)) == Ok(true) {
        let _ = e.set_internal(remote, MediaTrack::MUTED, false);
    }
}

// ----------------------------------------------------------------- ends

/// Stops everything `media` sends and receives: its taps, timers and
/// threads. What a worker is doing still answers, and is dropped.
pub(crate) fn halt(e: &Engine, media: &mut Media) {
    media.connected = false;
    for tx in &mut media.txs {
        if let Some(t) = tx.send.take().and_then(|s| s.how.timer()) {
            e.cancel_call(t);
        }
        tx.recv = None;
        tx.taps.clear();
        tx.inbound.clear();
        if let Some(out) = tx.out.take() {
            out.close();
        }
        tx.speaker = None;
    }
}

/// `pc` was closed: its transceivers are stopped and the tracks it
/// received end, without their signals, as W3C `close()` has it.
pub(crate) fn closed(e: &Engine, pc: ObjectId) {
    let objs: Vec<(ObjectId, ObjectId)> = driver::media_of(e, pc, |a| {
        a.media
            .txs
            .iter_mut()
            .map(|t| {
                t.stopped = true;
                (t.transceiver, t.remote)
            })
            .collect()
    })
    .unwrap_or_default();
    for (transceiver, remote) in objs {
        driver::set_text(e, transceiver, RtpTransceiver::DIRECTION, "stopped");
        set_value(
            e,
            transceiver,
            RtpTransceiver::CURRENT_DIRECTION,
            Value::Null,
        );
        driver::set_text(e, remote, MediaTrack::READY_STATE, "ended");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Runs the engine's inbox until `got` has `n` answers, or 5 s pass.
    fn answers(e: &Engine, got: &Mutex<Vec<Option<u32>>>, n: usize) -> Vec<Option<u32>> {
        let end = Instant::now() + Duration::from_secs(5);
        while lock(got).len() < n && Instant::now() < end {
            Platform::of(e).deliver(e);
            std::thread::sleep(Duration::from_millis(1));
        }
        lock(got).clone()
    }

    #[test]
    fn a_worker_answers_with_what_its_job_sent_and_with_none_when_the_job_panics() {
        let e = ljos::engine();
        let got = Arc::new(Mutex::new(Vec::new()));
        let answer = |e: &Engine| {
            let got = Arc::clone(&got);
            Answer::new(Platform::of(e).expect_for("a test", None), move |_, v| {
                lock(&got).push(v);
            })
        };
        let worker = Worker::spawn("ljos-webrtc-test", || ()).expect("a thread");
        let sent = answer(&e);
        assert!(worker.run(move |()| sent.send(7)));
        assert_eq!(answers(&e, &got, 1), [Some(7)]);
        let lost = answer(&e);
        worker.run(move |()| {
            let _lost = lost;
            panic!("a codec broke");
        });
        assert_eq!(answers(&e, &got, 2), [Some(7), None]);
    }

    #[test]
    fn a_uuid_is_version_4() {
        let u = uuid();
        assert_eq!(u.len(), 36);
        assert_eq!(&u[14..15], "4");
        assert!(matches!(&u[19..20], "8" | "9" | "a" | "b"), "{u}");
        assert_ne!(u, uuid());
    }

    #[test]
    fn bars_have_their_colours_and_a_stripe_that_moves() {
        let at = |f: &VideoFrame, x: u32| {
            let px = f.clone().into_rgba().unwrap();
            let i = (x * 4) as usize;
            [px[i], px[i + 1], px[i + 2]]
        };
        let first = bars(0);
        assert_eq!(at(&first, 0), [255, 255, 255]);
        assert_eq!(at(&first, 30), [191, 191, 191]);
        assert_eq!(at(&first, 319), [0, 0, 191]);
        let later = bars(60);
        assert_eq!(at(&later, 0), [191, 191, 191]);
        assert_eq!(at(&later, 160), [255, 255, 255]);
    }

    #[test]
    fn sections_say_what_they_send_and_in_what_streams() {
        let sdp = "v=0\r\nm=audio 9 UDP/TLS/RTP/SAVPF 111\r\na=mid:0\r\na=sendonly\r\na=msid:call t1\r\n\
                   m=video 9 UDP/TLS/RTP/SAVPF 102\r\na=mid:1\r\na=recvonly\r\n\
                   m=video 0 UDP/TLS/RTP/SAVPF 102\r\na=mid:2\r\na=msid:- t3\r\n";
        let s = sections(sdp);
        assert_eq!(s.len(), 3);
        assert_eq!(s[0].kind, "audio");
        assert!(s[0].sends());
        assert_eq!(s[0].streams, ["call"]);
        assert_eq!(s[0].track.as_deref(), Some("t1"));
        assert!(!s[1].sends());
        assert!(s[2].rejected && !s[2].sends());
        assert!(s[2].streams.is_empty());
    }
}
