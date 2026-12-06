//! What turns pictures and sound into RTP packets and back, and the
//! threads that do it.
//!
//! The Engine's thread never encodes or decodes: it hands a picture, a
//! tick or a packet to a [`Worker`] and is answered with what came of it
//! (packets to send, a picture to show, a level). Each sending and each
//! receiving track has a worker of its own, so a slow encoder holds up
//! its own track and nothing else.
//!
//! Video is H.264 Constrained Baseline (RFC 7742), packetization mode 1
//! (RFC 6184): FilmCraft's encoder, which writes profile-level-id 42c01e,
//! and FilmCraft's decoder through `ljos_media`. Audio is Opus (RFC 7587)
//! in 20 ms frames of one channel at 48 kHz: libopus encodes it and
//! FilmCraft's decoder decodes it.

use std::sync::mpsc;
use std::time::{Duration, Instant};

use bytes::Bytes;
use rtc::rtp;
use rtc::rtp::packetizer::{Depacketizer, Packetizer};

use crate::audio::{AudioSource, FRAME, RATE, Reblocker, rms};
use ljos_media::{Decoder, PixelFormat, StreamFormat, VideoFrame};

/// The largest RTP packet sent: the header and payload, under the 1280
/// bytes an IPv6 path carries with room for the UDP, SRTP and TURN
/// headers around it.
pub const MTU: usize = 1200;

/// H.264's RTP clock (RFC 6184 §8.2.1).
pub const VIDEO_CLOCK: u32 = 90_000;

/// What the video encoder aims for: a 640 by 480 call at 30 pictures a
/// second. FilmCraft's rate control overshoots it, by 57–69 % in M2a's
/// measurements at this rate.
pub const VIDEO_KBPS: u32 = 500;

/// What the Opus encoder aims for: a voice in one channel, wide band.
pub const AUDIO_BITS: i32 = 32_000;

/// Why a picture, a frame or a packet came to nothing.
#[derive(Debug, thiserror::Error)]
pub enum CodecError {
    #[error("H.264 encoder: {0}")]
    Encode(#[from] filmcraft_h264enc::Error),
    #[error("H.264 decoder: {0}")]
    Decode(#[from] ljos_media::DecodeError),
    #[error("Opus encoder: {0}")]
    Opus(#[from] opus::Error),
    #[error("Opus decoder: {0}")]
    OpusDecode(#[from] filmcraft_opus::Error),
    #[error("RTP: {0}")]
    Rtp(#[from] rtc::shared::error::Error),
    #[error("a picture: {0}")]
    Frame(#[from] ljos_media::FrameError),
}

type Job<S> = Box<dyn FnOnce(&mut S) + Send>;

/// A thread that owns `S` and runs the jobs sent to it, one after
/// another, in the order sent. It ends when the worker is dropped, once
/// the job it is on is done: dropping does not wait for that.
pub struct Worker<S> {
    jobs: mpsc::Sender<Job<S>>,
}

impl<S> std::fmt::Debug for Worker<S> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Worker").finish_non_exhaustive()
    }
}

impl<S: 'static> Worker<S> {
    /// Starts the thread, which makes its state with `init` first: a
    /// codec that is not `Send` is made where it is used.
    pub fn spawn(name: &str, init: impl FnOnce() -> S + Send + 'static) -> std::io::Result<Self> {
        let (jobs, inbox) = mpsc::channel::<Job<S>>();
        std::thread::Builder::new()
            .name(name.to_owned())
            .spawn(move || {
                let mut state = init();
                while let Ok(job) = inbox.recv() {
                    job(&mut state);
                }
            })?;
        Ok(Worker { jobs })
    }

    /// Queues `job`; false when the thread has ended (its state panicked).
    pub fn run(&self, job: impl FnOnce(&mut S) + Send + 'static) -> bool {
        self.jobs.send(Box::new(job)).is_ok()
    }
}

/// A packetizer whose packets the Engine's thread stamps with the
/// sender's SSRC and payload type, which are settled only by
/// negotiation.
fn packetizer(
    now: Instant,
    payloader: Box<dyn rtp::packetizer::Payloader>,
    clock: u32,
) -> Box<dyn Packetizer> {
    Box::new(rtp::packetizer::new_packetizer(
        now,
        MTU,
        0,
        0,
        payloader,
        Box::new(rtp::sequence::new_random_sequencer()),
        clock,
    ))
}

/// Packets that came of one picture or one 20 ms of sound.
#[derive(Debug, Default)]
pub struct Encoded {
    pub packets: Vec<rtp::Packet>,
    /// Payload bytes, without the RTP headers.
    pub bytes: usize,
    /// Pictures or Opus frames encoded.
    pub frames: u32,
}

/// Y'CbCr 4:2:0 planes of even size, as the encoder takes them.
#[derive(Debug, Clone, PartialEq)]
pub struct I420 {
    pub width: u32,
    pub height: u32,
    pub y: Vec<u8>,
    pub u: Vec<u8>,
    pub v: Vec<u8>,
}

/// BT.709's luma weights for red and blue (green is the rest).
const KR: f32 = 0.2126;
const KB: f32 = 0.0722;

impl I420 {
    /// `frame` as limited-range BT.709 Y'CbCr, what the encoder's VUI
    /// says the stream is, so a receiver converts it back to the same
    /// colours. An odd last row or column is cut off: 4:2:0 needs pairs.
    /// None for a picture under 2 by 2.
    pub fn from_frame(frame: &VideoFrame) -> Result<Option<I420>, CodecError> {
        let (w, h) = (frame.width() & !1, frame.height() & !1);
        if w < 2 || h < 2 {
            return Ok(None);
        }
        if frame.format() == PixelFormat::Yuv420P8 {
            let planes = frame.planes();
            let crop = |p: &ljos_media::Plane<'_>, w: usize, h: usize| {
                p.data
                    .chunks(p.stride)
                    .take(h)
                    .flat_map(|row| &row[..w])
                    .copied()
                    .collect::<Vec<u8>>()
            };
            let (w, h) = (w as usize, h as usize);
            return Ok(Some(I420 {
                width: w as u32,
                height: h as u32,
                y: crop(&planes[0], w, h),
                u: crop(&planes[1], w / 2, h / 2),
                v: crop(&planes[2], w / 2, h / 2),
            }));
        }
        let stride = frame.width() as usize * 4;
        let rgba = frame.clone().into_rgba()?;
        Ok(Some(I420::from_rgba(&rgba, stride, w, h)))
    }

    /// Straight-alpha RGBA rows `stride` bytes apart, `width` by `height`
    /// of them (both even), alpha ignored.
    pub fn from_rgba(rgba: &[u8], stride: usize, width: u32, height: u32) -> I420 {
        let (w, h) = (width as usize, height as usize);
        let mut y = vec![0u8; w * h];
        let mut u = vec![0u8; w * h / 4];
        let mut v = vec![0u8; w * h / 4];
        let kg = 1.0 - KR - KB;
        for cy in 0..h / 2 {
            for cx in 0..w / 2 {
                let (mut cb, mut cr) = (0.0f32, 0.0f32);
                for (dy, dx) in [(0, 0), (0, 1), (1, 0), (1, 1)] {
                    let (py, px) = (cy * 2 + dy, cx * 2 + dx);
                    let p = &rgba[py * stride + px * 4..][..3];
                    let (r, g, b) = (f32::from(p[0]), f32::from(p[1]), f32::from(p[2]));
                    let luma = KR * r + kg * g + KB * b;
                    y[py * w + px] = (16.0 + luma * 219.0 / 255.0).round() as u8;
                    cb += (b - luma) / (2.0 * (1.0 - KB));
                    cr += (r - luma) / (2.0 * (1.0 - KR));
                }
                let chroma =
                    |c: f32| (128.0 + c / 4.0 * 224.0 / 255.0).round().clamp(0.0, 255.0) as u8;
                u[cy * w / 2 + cx] = chroma(cb);
                v[cy * w / 2 + cx] = chroma(cr);
            }
        }
        I420 {
            width,
            height,
            y,
            u,
            v,
        }
    }
}

/// Pictures to H.264 to RTP packets, on a sending video track's worker.
pub struct VideoEncode {
    kbps: u32,
    /// Remade when the picture's size changes, which starts a new
    /// keyframe.
    encoder: Option<(u32, u32, filmcraft_h264enc::Encoder)>,
    packetizer: Box<dyn Packetizer>,
    /// When the last picture was taken, on the Engine's clock: the next
    /// one's RTP timestamp is that much later.
    last: Option<Instant>,
    pictures: i64,
}

impl std::fmt::Debug for VideoEncode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("VideoEncode")
            .field("kbps", &self.kbps)
            .field("pictures", &self.pictures)
            .finish_non_exhaustive()
    }
}

impl VideoEncode {
    pub fn new(now: Instant, kbps: u32) -> Self {
        VideoEncode {
            kbps,
            encoder: None,
            packetizer: packetizer(
                now,
                Box::<rtp::codec::h264::H264Payloader>::default(),
                VIDEO_CLOCK,
            ),
            last: None,
            pictures: 0,
        }
    }

    fn encoder(&mut self, w: u32, h: u32) -> Result<&mut filmcraft_h264enc::Encoder, CodecError> {
        use filmcraft_h264enc::{Encoder, EncoderConfig, Preset, Profile, RateControl};
        if !matches!(&self.encoder, Some((ew, eh, _)) if (*ew, *eh) == (w, h)) {
            let mut cfg = EncoderConfig::new(w, h, 30, 1);
            cfg.profile = Profile::Baseline;
            // 12–14 ms a 640 by 480 picture on one core (M2a): a call's
            // 30 a second fits on its thread.
            cfg.preset = Preset::Speed;
            cfg.rate = RateControl::Cbr { kbps: self.kbps };
            cfg.bframes = 0;
            // A keyframe every 2 s at 30 a second: what a receiver that
            // joined late or lost a packet waits at most, until a
            // receiver can ask for one (PLI, a follow-up).
            cfg.keyint = 60;
            cfg.scenecut = false;
            cfg.threads = 1;
            cfg.aud = false;
            self.encoder = Some((w, h, Encoder::new(cfg)?));
        }
        Ok(&mut self.encoder.as_mut().expect("made above").2)
    }

    /// Encodes one picture, taken at `at`, into packets.
    pub fn encode(&mut self, frame: &VideoFrame, at: Instant) -> Result<Encoded, CodecError> {
        let Some(pic) = I420::from_frame(frame)? else {
            return Ok(Encoded::default());
        };
        let pts = self.pictures;
        self.pictures += 1;
        let coded = self.encoder(pic.width, pic.height)?.encode(
            &filmcraft_h264enc::YuvFrame {
                y: &pic.y,
                u: &pic.u,
                v: &pic.v,
                y_stride: pic.width as usize,
                uv_stride: pic.width as usize / 2,
            },
            pts,
        )?;
        if let Some(last) = self.last {
            let gap = at.saturating_duration_since(last);
            self.packetizer.skip_samples(ticks(gap, VIDEO_CLOCK));
        }
        self.last = Some(at);
        let mut out = Encoded::default();
        for unit in coded {
            out.bytes += unit.data.len();
            out.frames += 1;
            out.packets
                .extend(self.packetizer.packetize(at, &Bytes::from(unit.data), 0)?);
        }
        Ok(out)
    }
}

/// `d` in a clock of `rate` ticks a second.
fn ticks(d: Duration, rate: u32) -> u32 {
    (d.as_secs_f64() * f64::from(rate)).round() as u32
}

/// The largest access unit a receiver puts together: what `rtc`'s
/// depacketizer allows one fragmented NAL unit. A peer that never sets the
/// marker bit would otherwise grow one without end.
const UNIT_MOST: usize = rtp::codec::MAX_REASSEMBLED_UNIT_SIZE;

/// RTP packets to H.264 to pictures, on a receiving video track's
/// worker.
pub struct VideoDecode {
    depacketizer: rtp::codec::h264::H264Packet,
    /// The access unit being put together, as Annex B.
    unit: Vec<u8>,
    timestamp: Option<u32>,
    next: Option<u16>,
    /// After a lost packet, and at the start, what comes is useless until
    /// a keyframe: pictures predicted from one the decoder lacks.
    want_key: bool,
    decoder: Decoder,
}

impl std::fmt::Debug for VideoDecode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("VideoDecode")
            .field("want_key", &self.want_key)
            .finish_non_exhaustive()
    }
}

impl VideoDecode {
    pub fn new() -> Result<Self, CodecError> {
        Ok(VideoDecode {
            depacketizer: Default::default(),
            unit: Vec::new(),
            timestamp: None,
            next: None,
            want_key: true,
            decoder: Decoder::live(&StreamFormat::H264AnnexB)?,
        })
    }

    fn restart(&mut self) {
        self.depacketizer = Default::default();
        self.unit.clear();
        self.want_key = true;
    }

    /// Takes the next packet, in the order it came; the pictures it
    /// finishes.
    pub fn push(&mut self, packet: &rtp::Packet) -> Result<Vec<VideoFrame>, CodecError> {
        let h = &packet.header;
        if self.next.is_some_and(|n| n != h.sequence_number) {
            self.restart();
        }
        self.next = Some(h.sequence_number.wrapping_add(1));
        if self.timestamp != Some(h.timestamp) {
            if !self.unit.is_empty() {
                // The last one's marker was lost.
                self.restart();
            }
            self.timestamp = Some(h.timestamp);
        }
        match self.depacketizer.depacketize(&packet.payload) {
            Ok(nals) if self.unit.len() + nals.len() <= UNIT_MOST => {
                self.unit.extend_from_slice(&nals);
            }
            // Too large to be a picture: dropped, as a lost one is.
            _ => {
                self.restart();
                return Ok(Vec::new());
            }
        }
        if !h.marker {
            return Ok(Vec::new());
        }
        let unit = std::mem::take(&mut self.unit);
        if self.want_key {
            if !starts_picture(&unit) {
                return Ok(Vec::new());
            }
            self.want_key = false;
        }
        Ok(self.decoder.push(&unit)?)
    }
}

/// Whether an Annex B access unit can be decoded on its own: it carries
/// a sequence parameter set or an IDR slice.
fn starts_picture(unit: &[u8]) -> bool {
    unit.windows(4)
        .filter(|w| w[..3] == [0, 0, 1])
        .any(|w| matches!(w[3] & 0x1f, 5 | 7))
}

/// A source's sound to Opus to RTP packets, on a sending audio track's
/// worker, every 20 ms of the Engine's clock.
pub struct AudioEncode {
    source: Box<dyn AudioSource>,
    reblocker: Reblocker,
    encoder: opus::Encoder,
    packetizer: Box<dyn Packetizer>,
    /// Source frames owed: a tick's share of a rate that is not a whole
    /// number of frames in it.
    owed: f64,
    read: Vec<f32>,
}

impl std::fmt::Debug for AudioEncode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AudioEncode")
            .field("reblocker", &self.reblocker)
            .finish_non_exhaustive()
    }
}

/// The longest stretch one tick reads: after the Engine's thread was
/// held up, the sound from before is not caught up on.
const MOST: Duration = Duration::from_millis(200);

impl AudioEncode {
    pub fn new(now: Instant, source: Box<dyn AudioSource>) -> Result<Self, CodecError> {
        let mut encoder = opus::Encoder::new(RATE, opus::Channels::Mono, opus::Application::Voip)?;
        encoder.set_bitrate(opus::Bitrate::Bits(AUDIO_BITS))?;
        Ok(AudioEncode {
            reblocker: Reblocker::new(source.rate(), source.channels()),
            source,
            encoder,
            packetizer: packetizer(now, Box::<rtp::codec::opus::OpusPayloader>::default(), RATE),
            owed: 0.0,
            read: Vec::new(),
        })
    }

    /// Reads what the source made in the `elapsed` since the last tick
    /// and encodes each whole 20 ms of it.
    pub fn tick(&mut self, elapsed: Duration, now: Instant) -> Result<Encoded, CodecError> {
        self.owed += elapsed.min(MOST).as_secs_f64() * f64::from(self.source.rate());
        let frames = self.owed.floor();
        self.owed -= frames;
        self.read.clear();
        self.source.read(frames as usize, &mut self.read);
        self.reblocker.push(&self.read);
        let mut out = Encoded::default();
        while let Some(frame) = self.reblocker.pop() {
            // 4000 bytes: libopus's own bound for one packet's worth.
            let data = self.encoder.encode_vec_float(&frame, 4000)?;
            out.bytes += data.len();
            out.frames += 1;
            out.packets.extend(
                self.packetizer
                    .packetize(now, &Bytes::from(data), FRAME as u32)?,
            );
        }
        Ok(out)
    }
}

/// What a receiver does with the sound it decodes, besides measuring it.
pub type AudioTap = Box<dyn FnMut(&[f32]) + Send>;

/// RTP packets to Opus to sound, on a receiving audio track's worker.
pub struct AudioDecode {
    decoder: filmcraft_opus::StreamDecoder,
    next: Option<u16>,
    pcm: Vec<f32>,
    taps: Vec<AudioTap>,
}

impl std::fmt::Debug for AudioDecode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AudioDecode")
            .field("taps", &self.taps.len())
            .finish_non_exhaustive()
    }
}

/// The most lost packets made up for: beyond it the gap is a silence,
/// not a guess at what was said.
const CONCEAL: u16 = 5;

impl AudioDecode {
    pub fn new() -> Result<Self, CodecError> {
        Ok(AudioDecode {
            decoder: filmcraft_opus::StreamDecoder::new(RATE, 1)?,
            next: None,
            pcm: Vec::new(),
            taps: Vec::new(),
        })
    }

    pub fn tap(&mut self, tap: AudioTap) {
        self.taps.push(tap);
    }

    /// Decodes the next packet, in the order it came, after making up
    /// for a few lost before it; the sound, one channel at 48 kHz.
    pub fn push(&mut self, packet: &rtp::Packet) -> Result<&[f32], CodecError> {
        self.pcm.clear();
        let seq = packet.header.sequence_number;
        if let Some(next) = self.next {
            let lost = seq.wrapping_sub(next);
            if lost > 0 && lost <= CONCEAL {
                for _ in 0..lost {
                    self.decoder.decode_interleaved(None, &mut self.pcm)?;
                }
            }
        }
        self.next = Some(seq.wrapping_add(1));
        self.decoder
            .decode_interleaved(Some(&packet.payload), &mut self.pcm)?;
        for tap in &mut self.taps {
            tap(&self.pcm);
        }
        Ok(&self.pcm)
    }

    /// The level of what [`AudioDecode::push`] last gave: its RMS, on the
    /// scale where 1 is full scale (RFC 6464's dBov, made linear).
    pub fn level(&self) -> f64 {
        rms(&self.pcm)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::{Tone, snr_db};

    fn solid(w: u32, h: u32, rgb: [u8; 3]) -> VideoFrame {
        let px: Vec<u8> = (0..w * h)
            .flat_map(|_| [rgb[0], rgb[1], rgb[2], 255])
            .collect();
        VideoFrame::rgba(w, h, px).unwrap()
    }

    /// A picture that moves: gradients and diagonal bands shifted by
    /// `n`. The bands ramp up and down rather than jump, as most of what
    /// a camera sees does; a sawtooth's edge every 64 pixels is mostly
    /// lost to 4:2:0 before the encoder sees it.
    fn moving(w: u32, h: u32, n: u32) -> VideoFrame {
        let px: Vec<u8> = (0..h)
            .flat_map(|y| {
                (0..w).flat_map(move |x| {
                    let t = (x + y + n) % 128;
                    [
                        ((x + n) * 255 / w) as u8,
                        (y * 255 / h) as u8,
                        (if t < 64 { t * 4 } else { (127 - t) * 4 }) as u8,
                        255,
                    ]
                })
            })
            .collect();
        VideoFrame::rgba(w, h, px).unwrap()
    }

    fn psnr(a: &[u8], b: &[u8]) -> f64 {
        let (mut sum, mut n) = (0.0, 0usize);
        for (pa, pb) in a.as_chunks::<4>().0.iter().zip(b.as_chunks::<4>().0) {
            for c in 0..3 {
                sum += (f64::from(pa[c]) - f64::from(pb[c])).powi(2);
                n += 1;
            }
        }
        10.0 * (255.0f64.powi(2) / (sum / n as f64).max(1e-9)).log10()
    }

    #[test]
    fn rgba_is_limited_range_bt709() {
        let white = I420::from_rgba(&[255; 16], 8, 2, 2);
        assert_eq!((white.y[0], white.u[0], white.v[0]), (235, 128, 128));
        let black = I420::from_rgba(&[0, 0, 0, 255].repeat(4), 8, 2, 2);
        assert_eq!((black.y[0], black.u[0], black.v[0]), (16, 128, 128));
        let red = I420::from_rgba(&[255, 0, 0, 255].repeat(4), 8, 2, 2);
        // BT.709: R' = 1 is Y' 63, Cb 102, Cr 240.
        assert_eq!((red.y[0], red.u[0], red.v[0]), (63, 102, 240));
    }

    #[test]
    fn an_odd_picture_loses_its_last_row_and_column() {
        let pic = I420::from_frame(&solid(5, 3, [0, 0, 0])).unwrap().unwrap();
        assert_eq!(
            (pic.width, pic.height, pic.y.len(), pic.u.len()),
            (4, 2, 8, 2)
        );
        assert!(I420::from_frame(&solid(1, 7, [0, 0, 0])).unwrap().is_none());
    }

    fn round_trip(frames: &[VideoFrame]) -> (Vec<VideoFrame>, usize, usize) {
        let t0 = Instant::now();
        let mut enc = VideoEncode::new(t0, VIDEO_KBPS);
        let mut dec = VideoDecode::new().unwrap();
        let (mut got, mut bytes, mut packets) = (Vec::new(), 0, 0);
        for (i, f) in frames.iter().enumerate() {
            let at = t0 + Duration::from_millis(33 * i as u64);
            let e = enc.encode(f, at).unwrap();
            bytes += e.bytes;
            for p in &e.packets {
                packets += 1;
                assert!(p.payload.len() + 12 <= MTU, "{}", p.payload.len());
                got.extend(dec.push(p).unwrap());
            }
        }
        (got, bytes, packets)
    }

    // A flat colour comes back within a step or two of each channel:
    // what limited range and 4:2:0 round to, nothing the encoder loses.
    #[test]
    fn a_solid_picture_comes_back_its_colour() {
        let (got, ..) = round_trip(&[solid(64, 48, [0x20, 0x80, 0xe0])]);
        assert_eq!(got.len(), 1);
        let rgba = got[0].clone().into_rgba().unwrap();
        assert_eq!((got[0].width(), got[0].height()), (64, 48));
        let p = &rgba[(24 * 64 + 32) * 4..][..3];
        eprintln!("#2080e0 came back as {p:?}");
        for (c, want) in p.iter().zip([0x20, 0x80, 0xe0]) {
            assert!(c.abs_diff(want) <= 4, "{p:?}");
        }
    }

    // Moving pictures at 640 by 480 for 2 s: each one decoded, in order,
    // its PSNR (luma and chroma together, in RGB) measured against what
    // was sent, the rate measured against the target. Measured on this
    // machine: worst 35.4 dB, 433 kbit/s for 500, 11.8 s in a debug build
    // (the Speed preset; a release build is the 12–14 ms a picture M2a
    // measured). The smooth gradients here sit under the target; M2a's
    // camera-like content went 57–69 % over it, so the bound is that.
    #[test]
    fn a_moving_picture_comes_back_close_and_near_its_rate() {
        let sent: Vec<VideoFrame> = (0..60).map(|n| moving(640, 480, n * 3)).collect();
        let started = std::time::Instant::now();
        let (got, bytes, packets) = round_trip(&sent);
        let took = started.elapsed();
        assert_eq!(got.len(), sent.len());
        let worst = sent
            .iter()
            .zip(&got)
            .map(|(a, b)| {
                psnr(
                    &a.clone().into_rgba().unwrap(),
                    &b.clone().into_rgba().unwrap(),
                )
            })
            .fold(f64::INFINITY, f64::min);
        let kbps = bytes as f64 * 8.0 / 2.0 / 1000.0;
        eprintln!(
            "640x480, 60 pictures: worst PSNR {worst:.1} dB, {kbps:.0} kbit/s for {VIDEO_KBPS}, {packets} packets, {took:?}"
        );
        assert!(worst > 30.0, "{worst} dB");
        assert!(kbps < f64::from(VIDEO_KBPS) * 2.5, "{kbps} kbit/s");
    }

    #[test]
    fn a_lost_packet_waits_for_the_next_keyframe() {
        let t0 = Instant::now();
        let mut enc = VideoEncode::new(t0, VIDEO_KBPS);
        let mut dec = VideoDecode::new().unwrap();
        let mut shown = Vec::new();
        for i in 0..70u32 {
            let e = enc
                .encode(
                    &moving(64, 48, i),
                    t0 + Duration::from_millis(33 * u64::from(i)),
                )
                .unwrap();
            for (k, p) in e.packets.iter().enumerate() {
                // Picture 10's first packet is lost.
                if i == 10 && k == 0 {
                    continue;
                }
                if !dec.push(p).unwrap().is_empty() {
                    shown.push(i);
                }
            }
        }
        // Up to 9, then nothing until the keyframe at 60.
        assert_eq!(shown, (0..10).chain(60..70).collect::<Vec<_>>());
    }

    #[test]
    fn an_access_unit_that_never_ends_is_dropped_at_its_limit() {
        let mut dec = VideoDecode::new().unwrap();
        // A non-IDR slice in one packet, never marked as the last of its
        // picture, in order and at one timestamp.
        let mut payload = vec![0u8; MTU - 12];
        payload[0] = 0x41;
        let payload = Bytes::from(payload);
        let packets = UNIT_MOST / payload.len() + 10;
        for i in 0..packets {
            let p = rtp::Packet {
                header: rtp::header::Header {
                    sequence_number: i as u16,
                    timestamp: 3000,
                    ..Default::default()
                },
                payload: payload.clone(),
            };
            assert!(dec.push(&p).unwrap().is_empty());
            assert!(dec.unit.len() <= UNIT_MOST, "{} bytes", dec.unit.len());
        }
        assert!(dec.want_key);
    }

    #[test]
    fn video_timestamps_follow_the_clock() {
        let t0 = Instant::now();
        let mut enc = VideoEncode::new(t0, VIDEO_KBPS);
        let a = enc.encode(&solid(16, 16, [1, 2, 3]), t0).unwrap();
        let b = enc
            .encode(&solid(16, 16, [1, 2, 3]), t0 + Duration::from_millis(100))
            .unwrap();
        let (ta, tb) = (a.packets[0].header.timestamp, b.packets[0].header.timestamp);
        assert_eq!(tb.wrapping_sub(ta), 9000);
        assert!(a.packets.last().unwrap().header.marker);
    }

    fn sound(
        seconds: u32,
        mut decode: impl FnMut(&rtp::Packet) -> Vec<f32>,
    ) -> (Vec<f32>, usize, usize) {
        let t0 = Instant::now();
        let mut enc = AudioEncode::new(t0, Box::new(Tone::new(1000.0))).unwrap();
        let (mut got, mut bytes, mut packets) = (Vec::new(), 0, 0);
        for i in 0..50 * seconds {
            let e = enc
                .tick(
                    Duration::from_millis(20),
                    t0 + Duration::from_millis(20 * u64::from(i)),
                )
                .unwrap();
            bytes += e.bytes;
            for p in &e.packets {
                packets += 1;
                got.extend(decode(p));
            }
        }
        (got, bytes, packets)
    }

    /// The SNR of `got` against the tone, at the delay that fits best
    /// (the codec's look-ahead), skipping the first 100 ms the encoder
    /// settles in.
    fn tone_snr(got: &[f32]) -> (f64, usize) {
        let want: Vec<f32> = (0..got.len() as u64)
            .map(|n| Tone::new(1000.0).sample(n))
            .collect();
        let skip = RATE as usize / 10;
        (0..480)
            .map(|d| (snr_db(&want[skip..got.len() - d], &got[skip + d..]), d))
            .fold((f64::NEG_INFINITY, 0), |a, b| if b.0 > a.0 { b } else { a })
    }

    // 1 kHz at half scale, 32 kbit/s, 2 s, decoded both ways. Measured on
    // this machine: FilmCraft 18.2 dB, libopus 18.4 dB, level 0.356,
    // 32.1 kbit/s, and FilmCraft against libopus 48.7 dB (they are not
    // bit-exact). Opus is a
    // perceptual codec: the SNR of a pure tone at 32 kbit/s is low
    // against a PCM codec's, high for what a voice needs.
    #[test]
    fn a_tone_through_opus_comes_back_at_its_level() {
        let mut fc = AudioDecode::new().unwrap();
        let (got, bytes, packets) = sound(2, |p| fc.push(p).unwrap().to_vec());
        let mut lib = opus::Decoder::new(RATE, opus::Channels::Mono).unwrap();
        let (libs, ..) = sound(2, |p| {
            let mut out = vec![0.0; FRAME];
            let n = lib.decode_float(&p.payload, &mut out, false).unwrap();
            out.truncate(n);
            out
        });
        assert_eq!(packets, 100);
        assert_eq!(got.len(), 100 * FRAME);
        let (snr, delay) = tone_snr(&got);
        let (lib_snr, lib_delay) = tone_snr(&libs);
        let level = rms(&got[RATE as usize / 10..]);
        let kbps = bytes as f64 * 8.0 / 2.0 / 1000.0;
        eprintln!(
            "Opus 1 kHz: FilmCraft SNR {snr:.1} dB at {delay}, libopus {lib_snr:.1} dB at {lib_delay}, level {level:.3}, {kbps:.1} kbit/s; FilmCraft against libopus {:.1} dB",
            snr_db(&libs, &got)
        );
        assert!(snr > 15.0, "{snr} dB");
        assert!((level - 0.354).abs() < 0.03, "{level}");
        assert!(kbps < 40.0, "{kbps}");
        assert!((fc.level() - 0.354).abs() < 0.03, "{}", fc.level());
    }

    #[test]
    fn a_lost_opus_packet_is_made_up_for() {
        let mut fc = AudioDecode::new().unwrap();
        let mut n = 0;
        let (got, ..) = sound(1, |p| {
            n += 1;
            if n == 20 {
                return Vec::new();
            }
            fc.push(p).unwrap().to_vec()
        });
        // The lost packet's 20 ms are concealed with the next one's.
        assert_eq!(got.len(), 50 * FRAME);
    }

    #[test]
    fn a_tone_at_44_1_khz_in_stereo_is_sent_as_48_khz_frames() {
        let t0 = Instant::now();
        let mut enc = AudioEncode::new(t0, Box::new(Tone::new(1000.0).at(44_100, 2))).unwrap();
        let mut frames = 0;
        for i in 0..50 {
            frames += enc
                .tick(
                    Duration::from_millis(20),
                    t0 + Duration::from_millis(20 * i),
                )
                .unwrap()
                .frames;
        }
        // One 20 ms frame waits on the source frames after it.
        assert_eq!(frames, 49);
    }

    #[test]
    fn a_worker_runs_jobs_in_order_on_its_thread() {
        let worker = Worker::spawn("test", Vec::<u32>::new).unwrap();
        let (tx, rx) = mpsc::channel();
        for n in 0..3 {
            worker.run(move |s: &mut Vec<u32>| s.push(n));
        }
        let here = std::thread::current().id();
        worker.run(move |s| tx.send((s.clone(), std::thread::current().id())).unwrap());
        let (seen, there) = rx.recv().unwrap();
        assert_eq!(seen, [0, 1, 2]);
        assert_ne!(here, there);
    }
}
