//! Sound a track sends: where it comes from ([`AudioSource`], [`Tone`])
//! and how it is cut into what Opus encodes ([`Reblocker`]): 20 ms
//! frames of one channel at 48 kHz, whatever the source's rate, channels
//! and block size.
//!
//! No echo cancellation: a microphone's sound goes as it is (a
//! follow-up).

/// Opus's rate in WebRTC (RFC 7587): what every frame is resampled to.
pub const RATE: u32 = 48_000;

/// Samples in one 20 ms frame at [`RATE`], the frame size WebRTC
/// endpoints send by default (RFC 7587 §4.2's `ptime` of 20).
pub const FRAME: usize = 960;

/// Sound for an audio track to send: a microphone, a file, a generator.
///
/// The sending thread asks for 20 ms at a time, every 20 ms of the
/// Engine's clock. A live source gives what it has (more, less or
/// nothing); a generator gives what is asked.
pub trait AudioSource: Send + 'static {
    /// Frames a second (one sample of each channel is a frame).
    fn rate(&self) -> u32;
    /// Interleaved channels.
    fn channels(&self) -> usize;
    /// Appends up to `frames` frames, interleaved, to `out`.
    fn read(&mut self, frames: usize, out: &mut Vec<f32>);
}

/// A sine wave: a track's `tone`, and the test signal.
#[derive(Debug, Clone)]
pub struct Tone {
    hz: f64,
    amplitude: f32,
    rate: u32,
    channels: usize,
    /// Frames made so far: the phase is computed from it, not summed, so
    /// it does not drift over a long call.
    made: u64,
}

impl Tone {
    /// `hz` at half of full scale, one channel at 48 kHz.
    pub fn new(hz: f64) -> Self {
        Tone {
            hz,
            amplitude: 0.5,
            rate: RATE,
            channels: 1,
            made: 0,
        }
    }

    /// The same tone at another rate and channel count, every channel
    /// alike.
    pub fn at(mut self, rate: u32, channels: usize) -> Self {
        self.rate = rate;
        self.channels = channels.max(1);
        self
    }

    /// The sample at frame `n`.
    pub fn sample(&self, n: u64) -> f32 {
        let t = n as f64 / f64::from(self.rate);
        self.amplitude * (std::f64::consts::TAU * self.hz * t).sin() as f32
    }
}

impl AudioSource for Tone {
    fn rate(&self) -> u32 {
        self.rate
    }

    fn channels(&self) -> usize {
        self.channels
    }

    fn read(&mut self, frames: usize, out: &mut Vec<f32>) {
        out.reserve(frames * self.channels);
        for _ in 0..frames {
            let s = self.sample(self.made);
            out.extend(std::iter::repeat_n(s, self.channels));
            self.made += 1;
        }
    }
}

/// Turns a source's blocks, of any size, rate and channel count, into
/// 20 ms frames of one channel at 48 kHz.
///
/// Channels are averaged. The rate is changed by Catmull-Rom cubic
/// interpolation, which keeps a voice's band (below 8 kHz) to within a
/// fraction of a decibel and costs a few multiplications a sample; it is
/// not band-limited, so a source above 48 kHz folds what is over 24 kHz
/// back (a microphone has next to nothing there).
#[derive(Debug)]
pub struct Reblocker {
    channels: usize,
    /// Input frames per output frame.
    step: f64,
    /// Downmixed input not yet used up; `mono[0]` is the frame before
    /// the next one interpolated from.
    mono: Vec<f32>,
    /// Where in `mono` the next output frame falls.
    at: f64,
    /// Output waiting to fill a frame.
    out: Vec<f32>,
}

impl Reblocker {
    pub fn new(rate: u32, channels: usize) -> Self {
        Reblocker {
            channels: channels.max(1),
            step: f64::from(rate.max(1)) / f64::from(RATE),
            // A silent frame before the first: the curve starts from rest.
            mono: vec![0.0],
            at: 1.0,
            out: Vec::with_capacity(FRAME * 2),
        }
    }

    /// Takes interleaved frames; a trailing part frame is ignored.
    pub fn push(&mut self, interleaved: &[f32]) {
        let c = self.channels;
        let scale = 1.0 / c as f32;
        self.mono.extend(
            interleaved
                .chunks_exact(c)
                .map(|f| f.iter().sum::<f32>() * scale),
        );
        if self.step == 1.0 {
            // 48 kHz already: nothing to interpolate.
            self.out.extend(self.mono.drain(1..));
            return;
        }
        let x = &self.mono;
        // Each output needs the frames either side of it and one more
        // each way.
        while (self.at as usize) + 2 < x.len() {
            let i = self.at as usize;
            let t = (self.at - i as f64) as f32;
            let (p0, p1, p2, p3) = (x[i - 1], x[i], x[i + 1], x[i + 2]);
            let a = -0.5 * p0 + 1.5 * p1 - 1.5 * p2 + 0.5 * p3;
            let b = p0 - 2.5 * p1 + 2.0 * p2 - 0.5 * p3;
            let c = -0.5 * p0 + 0.5 * p2;
            self.out.push(((a * t + b) * t + c) * t + p1);
            self.at += self.step;
        }
        // Keep the frame before the next output's and everything after.
        let keep = (self.at as usize).saturating_sub(1);
        self.mono.drain(..keep);
        self.at -= keep as f64;
    }

    /// The next whole 20 ms frame, if there is one.
    pub fn pop(&mut self) -> Option<Vec<f32>> {
        (self.out.len() >= FRAME).then(|| self.out.drain(..FRAME).collect())
    }

    /// Frames' worth of output waiting.
    pub fn waiting(&self) -> usize {
        self.out.len()
    }
}

/// What a microphone hands over, as it comes: blocks of any rate and
/// channel count, from the capture's thread. Clones are the same queue.
///
/// At most [`HEARD_MOST`] waits: a sender that has stopped reading (its
/// worker is busy, or gone) drops the oldest rather than build up a delay.
#[derive(Clone, Default)]
pub struct Heard(std::sync::Arc<std::sync::Mutex<HeardQueue>>);

/// How much a microphone's sound may wait for its sender.
pub const HEARD_MOST: std::time::Duration = std::time::Duration::from_millis(500);

#[derive(Default)]
struct HeardQueue {
    blocks: std::collections::VecDeque<(u32, usize, Vec<f32>)>,
    /// Nanoseconds waiting: whole numbers, so that blocks add up exactly.
    held: u128,
}

impl std::fmt::Debug for Heard {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Heard").finish_non_exhaustive()
    }
}

fn nanos(rate: u32, channels: usize, samples: usize) -> u128 {
    (samples / channels.max(1)) as u128 * 1_000_000_000 / u128::from(rate.max(1))
}

impl Heard {
    fn queue(&self) -> std::sync::MutexGuard<'_, HeardQueue> {
        self.0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Keeps a block of `channels` interleaved at `rate`: its newest
    /// [`HEARD_MOST`] when it is longer, as a late microphone hands over
    /// every block it missed at once.
    pub fn hear(&self, rate: u32, channels: usize, samples: &[f32]) {
        let channels = channels.max(1);
        let most = (u128::from(rate) * HEARD_MOST.as_nanos() / 1_000_000_000) as usize;
        let skip = (samples.len() / channels).saturating_sub(most) * channels;
        let samples = &samples[skip..];
        if samples.is_empty() {
            return;
        }
        let mut q = self.queue();
        q.held += nanos(rate, channels, samples.len());
        q.blocks.push_back((rate, channels, samples.to_vec()));
        while q.held > HEARD_MOST.as_nanos() {
            let Some((r, c, old)) = q.blocks.pop_front() else {
                break;
            };
            q.held -= nanos(r, c, old.len());
        }
    }

    fn take(&self) -> Vec<(u32, usize, Vec<f32>)> {
        let mut q = self.queue();
        q.held = 0;
        q.blocks.drain(..).collect()
    }
}

/// A microphone as a track's source: what it has heard since the last
/// read, at 48 kHz in one channel, whatever it captures in.
#[derive(Debug)]
pub struct MicrophoneSource {
    heard: Heard,
    /// The microphone's format and the reblocker for it: a new one when
    /// the format changes (another device).
    reblocker: Option<((u32, usize), Reblocker)>,
}

impl MicrophoneSource {
    pub fn new(heard: Heard) -> Self {
        MicrophoneSource {
            heard,
            reblocker: None,
        }
    }
}

impl AudioSource for MicrophoneSource {
    fn rate(&self) -> u32 {
        RATE
    }

    fn channels(&self) -> usize {
        1
    }

    /// All it has, however much is asked: a live source.
    fn read(&mut self, _frames: usize, out: &mut Vec<f32>) {
        for (rate, channels, block) in self.heard.take() {
            let format = (rate, channels);
            let r = match &mut self.reblocker {
                Some((f, r)) if *f == format => r,
                slot => &mut slot.insert((format, Reblocker::new(rate, channels))).1,
            };
            r.push(&block);
            while let Some(frame) = r.pop() {
                out.extend(frame);
            }
        }
    }
}

/// The root mean square of `samples`: a track's level, 0 for none.
pub fn rms(samples: &[f32]) -> f64 {
    if samples.is_empty() {
        return 0.0;
    }
    let sum: f64 = samples.iter().map(|s| f64::from(*s).powi(2)).sum();
    (sum / samples.len() as f64).sqrt()
}

/// The signal-to-noise ratio, in decibels, of `got` against `want`:
/// how far below the signal what differs between them lies.
pub fn snr_db(want: &[f32], got: &[f32]) -> f64 {
    let n = want.len().min(got.len());
    let signal: f64 = want[..n].iter().map(|s| f64::from(*s).powi(2)).sum();
    let noise: f64 = want[..n]
        .iter()
        .zip(&got[..n])
        .map(|(a, b)| f64::from(a - b).powi(2))
        .sum();
    10.0 * (signal / noise.max(f64::MIN_POSITIVE)).log10()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frames(r: &mut Reblocker) -> Vec<Vec<f32>> {
        std::iter::from_fn(|| r.pop()).collect()
    }

    #[test]
    fn a_tone_is_the_sine_it_says() {
        let mut tone = Tone::new(1000.0);
        let mut out = Vec::new();
        tone.read(48, &mut out);
        assert_eq!(out.len(), 48);
        // A whole period in 48 samples: starts at 0, peaks a quarter in.
        assert!(out[0].abs() < 1e-6);
        assert!((out[12] - 0.5).abs() < 1e-6);
        assert!((out[36] + 0.5).abs() < 1e-6);
        assert!((rms(&out) - 0.5 / 2f64.sqrt()).abs() < 1e-6);
    }

    #[test]
    fn a_stereo_tone_has_both_channels_alike() {
        let mut tone = Tone::new(440.0).at(44_100, 2);
        let mut out = Vec::new();
        tone.read(441, &mut out);
        assert_eq!(out.len(), 882);
        assert!(out.as_chunks::<2>().0.iter().all(|[l, r]| l == r));
    }

    #[test]
    fn sound_at_48_khz_in_one_channel_is_cut_into_frames_as_it_is() {
        let mut tone = Tone::new(1000.0);
        let mut r = Reblocker::new(RATE, 1);
        let mut block = Vec::new();
        tone.read(FRAME + 100, &mut block);
        r.push(&block);
        let got = frames(&mut r);
        assert_eq!(got.len(), 1);
        assert_eq!(got[0], block[..FRAME]);
        assert_eq!(r.waiting(), 100);
    }

    #[test]
    fn channels_are_averaged() {
        let mut r = Reblocker::new(RATE, 2);
        let block: Vec<f32> = (0..FRAME).flat_map(|_| [0.25, 0.75]).collect();
        r.push(&block);
        let got = frames(&mut r);
        assert_eq!(got.len(), 1);
        assert!(got[0].iter().all(|s| (s - 0.5).abs() < 1e-6));
    }

    #[test]
    fn a_second_at_44_1_khz_in_10_ms_blocks_is_fifty_frames() {
        let mut tone = Tone::new(1000.0).at(44_100, 2);
        let mut r = Reblocker::new(44_100, 2);
        let mut made = Vec::new();
        for _ in 0..100 {
            let mut block = Vec::new();
            tone.read(441, &mut block);
            r.push(&block);
            made.extend(frames(&mut r));
        }
        // The last two input frames wait for the ones after them.
        assert_eq!(made.len(), 49);
        assert!(r.waiting() >= FRAME - 5, "{}", r.waiting());
    }

    // The resampled tone against the tone made at 48 kHz: what differs is
    // the interpolation's error, measured at 1 kHz from 44.1 kHz
    // (89.4 dB on this machine) and asserted with room to spare.
    #[test]
    fn a_tone_resampled_from_44_1_khz_is_the_tone_at_48_khz() {
        let mut tone = Tone::new(1000.0).at(44_100, 1);
        let mut r = Reblocker::new(44_100, 1);
        let mut got = Vec::new();
        for _ in 0..50 {
            let mut block = Vec::new();
            // Uneven blocks, as a device gives them.
            tone.read(882 + 17, &mut block);
            r.push(&block);
            got.extend(frames(&mut r).into_iter().flatten());
        }
        let want: Vec<f32> = (0..got.len() as u64)
            .map(|n| Tone::new(1000.0).sample(n))
            .collect();
        // The first frame rises from the silence before the source.
        let snr = snr_db(&want[FRAME..], &got[FRAME..]);
        eprintln!("1 kHz from 44.1 kHz: SNR {snr:.1} dB");
        assert!(snr > 50.0, "{snr} dB");
    }

    #[test]
    fn a_microphone_is_read_at_48_khz_in_one_channel_whatever_it_hears_in() {
        let heard = Heard::default();
        let mut mic = MicrophoneSource::new(heard.clone());
        let mut tone = Tone::new(1000.0).at(44_100, 2);
        let mut out = Vec::new();
        for _ in 0..10 {
            let mut block = Vec::new();
            tone.read(441, &mut block);
            heard.hear(44_100, 2, &block);
        }
        mic.read(FRAME, &mut out);
        // 100 ms less the frames the interpolation waits for.
        assert_eq!(out.len(), 4 * FRAME);
        assert!((rms(&out[FRAME..]) - 0.5 / 2f64.sqrt()).abs() < 0.01);
        out.clear();
        mic.read(FRAME, &mut out);
        assert!(out.is_empty());
    }

    #[test]
    fn a_microphone_nobody_reads_keeps_half_a_second() {
        let heard = Heard::default();
        let mut mic = MicrophoneSource::new(heard.clone());
        for _ in 0..200 {
            heard.hear(RATE, 1, &[0.25; 480]);
        }
        let mut out = Vec::new();
        mic.read(FRAME, &mut out);
        assert_eq!(out.len(), 25 * FRAME);
    }

    #[test]
    fn a_block_longer_than_half_a_second_keeps_its_newest_half_second() {
        let heard = Heard::default();
        let mut mic = MicrophoneSource::new(heard.clone());
        // Two seconds at once: silence, then the newest half second loud.
        let mut block = vec![0.0; 3 * RATE as usize / 2];
        block.extend(std::iter::repeat_n(0.25, RATE as usize / 2));
        heard.hear(RATE, 1, &block);
        let mut out = Vec::new();
        mic.read(FRAME, &mut out);
        assert_eq!(out.len(), 25 * FRAME);
        assert!(out.iter().all(|s| (s - 0.25).abs() < 1e-6));
    }

    #[test]
    fn a_tone_resampled_from_16_khz_keeps_its_level() {
        let mut tone = Tone::new(1000.0).at(16_000, 1);
        let mut r = Reblocker::new(16_000, 1);
        let mut block = Vec::new();
        tone.read(16_000, &mut block);
        r.push(&block);
        let got: Vec<f32> = frames(&mut r).into_iter().flatten().collect();
        assert_eq!(got.len(), 49 * FRAME);
        let level = rms(&got[FRAME..]);
        assert!((level - 0.5 / 2f64.sqrt()).abs() < 0.01, "{level}");
    }
}
