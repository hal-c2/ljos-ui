//! Sound that comes as it happens, played on an `AudioOutput`: what a
//! call receives. The Engine side ([`LiveSound`]) holds the voice and
//! follows the output's volume and mute; the feed ([`LiveFeed`]) goes to
//! whichever thread decodes, and hands the device what it is given,
//! resampled to the device's rate and copied to its channels.
//!
//! Live sound is never waited for: what comes before the device has
//! opened is dropped, and what is more than [`LIVE_AHEAD`] behind the
//! device is dropped, oldest first, so a call's delay stays bounded
//! however its sender's clock and the device's drift apart.

use std::cell::{Cell, RefCell};
use std::sync::{Arc, Mutex, Weak};

use ljos_engine::{Engine, NodeId, ObjectId, WeakEngine};

use crate::devices::gain_of;
use crate::lock;
use crate::sink::{Audio, Format, Soon, Voice};

/// How far live sound may run ahead of the device, in seconds, before
/// the oldest is dropped.
pub const LIVE_AHEAD: f64 = 0.2;

/// Why live sound cannot be played.
#[derive(Debug, thiserror::Error)]
pub enum LiveSoundError {
    #[error("the output is not an AudioOutput")]
    NotAnOutput,
}

/// Live sound playing on an `AudioOutput`, on the Engine thread: it
/// stops when this is dropped.
pub struct LiveSound {
    voice: Arc<Voice>,
    gain: Option<NodeId>,
    engine: WeakEngine,
}

impl std::fmt::Debug for LiveSound {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LiveSound").finish_non_exhaustive()
    }
}

impl Drop for LiveSound {
    fn drop(&mut self) {
        self.voice.stop();
        if let Some(engine) = self.engine.upgrade() {
            if let Some(gain) = self.gain {
                engine.stop_effect(gain);
            }
            Audio::of(&engine).remove(&self.voice);
        }
    }
}

/// The live voices playing on each output. The effect that follows an
/// output's volume dies with it, and a voice left playing would go on at
/// its last volume on an output that is gone, so a destroyed output's
/// voices stop.
#[derive(Default)]
struct Playing {
    on: RefCell<Vec<(ObjectId, Weak<Voice>)>>,
    listening: Cell<bool>,
}

fn outputs_destroyed(e: &Engine, gone: &[ObjectId]) {
    e.extension::<Playing>()
        .on
        .borrow_mut()
        .retain(|(output, voice)| {
            if !gone.contains(output) {
                return voice.strong_count() > 0;
            }
            if let Some(v) = voice.upgrade() {
                v.stop();
            }
            false
        });
}

/// Where live sound is handed in, from any thread. Clones feed the same
/// sound.
#[derive(Clone)]
pub struct LiveFeed(Arc<Feed>);

impl std::fmt::Debug for LiveFeed {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LiveFeed")
            .field("rate", &self.0.rate)
            .finish_non_exhaustive()
    }
}

struct Feed {
    voice: Arc<Voice>,
    /// The device's format once it is open; `None` for the null sink,
    /// where everything is dropped.
    soon: Option<Soon>,
    rate: u32,
    resample: Mutex<Resample>,
}

/// Linear interpolation from the feed's rate to the device's, carried
/// across blocks so that a tone stays one tone.
struct Resample {
    /// The last sample of the block before.
    prev: f32,
    /// Where the next output falls: 0 is `prev`, 1 the block's first.
    at: f64,
    out: Vec<f32>,
}

/// Plays live sound of one channel at `rate` on `output` (an
/// `AudioOutput`), at its volume and silent while it is muted.
pub fn play_live(
    engine: &Engine,
    output: ObjectId,
    rate: u32,
) -> Result<(LiveSound, LiveFeed), LiveSoundError> {
    if engine.get(output, crate::AudioOutput::VOLUME).is_err() {
        return Err(LiveSoundError::NotAnOutput);
    }
    let audio = Audio::of(engine);
    let voice = Voice::stream(engine.untrack(|| gain_of(engine, Some(output))));
    let soon = audio.soon();
    audio.play(&voice);
    let playing = engine.extension::<Playing>();
    if !playing.listening.replace(true) {
        engine.on_destroyed(outputs_destroyed);
    }
    let mut on = playing.on.borrow_mut();
    on.retain(|(_, v)| v.strong_count() > 0);
    on.push((output, Arc::downgrade(&voice)));
    drop(on);
    let weak = Arc::downgrade(&voice);
    let gain = engine
        .effect_in(output, move |e| {
            let gain = gain_of(e, Some(output));
            if let Some(v) = weak.upgrade() {
                v.set_gain(gain);
            }
        })
        .ok();
    let feed = LiveFeed(Arc::new(Feed {
        voice: Arc::clone(&voice),
        soon,
        rate: rate.max(1),
        resample: Mutex::new(Resample {
            prev: 0.0,
            at: 1.0,
            out: Vec::new(),
        }),
    }));
    let sound = LiveSound {
        voice,
        gain,
        engine: engine.downgrade(),
    };
    Ok((sound, feed))
}

impl LiveFeed {
    /// Hands over `mono`, one channel at the feed's rate. Never waits.
    pub fn push(&self, mono: &[f32]) {
        let feed = &*self.0;
        if feed.voice.is_done() || mono.is_empty() {
            return;
        }
        let Some(Format { rate, channels }) = feed.soon.as_ref().and_then(Soon::known) else {
            return;
        };
        let channels = usize::from(channels.max(1));
        let mut r = lock(&feed.resample);
        let r = &mut *r;
        r.out.clear();
        let step = f64::from(feed.rate) / f64::from(rate.max(1));
        // `prev` then `mono`: position `i` is `mono[i - 1]`.
        let prev = r.prev;
        let sample = |i: usize| if i == 0 { prev } else { mono[i - 1] };
        let last = mono.len() as f64;
        let mut at = r.at;
        while at <= last {
            let i = at as usize;
            let t = (at - i as f64) as f32;
            let a = sample(i);
            let s = if t == 0.0 {
                a
            } else {
                a + (sample(i + 1) - a) * t
            };
            r.out.extend(std::iter::repeat_n(s, channels));
            at += step;
        }
        r.at = at - last;
        r.prev = mono[mono.len() - 1];
        let most = (LIVE_AHEAD * f64::from(rate)) as usize * channels;
        feed.voice.push_live(&r.out, most);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sink::FakeSpeaker;

    fn engine_with_speaker(rate: u32, channels: u16) -> (Engine, FakeSpeaker) {
        let engine = ljos_engine::Engine::new();
        crate::register(&engine);
        let speaker = crate::use_fake_speaker(&engine, rate, channels.into());
        (engine, speaker)
    }

    fn output(engine: &Engine) -> ObjectId {
        let id = engine
            .create_native_incomplete(crate::AudioOutput::default(), None)
            .unwrap();
        engine.complete(id).unwrap();
        id
    }

    fn tone(hz: f64, rate: u32, from: usize, n: usize) -> Vec<f32> {
        (from..from + n)
            .map(|i| 0.5 * (std::f64::consts::TAU * hz * i as f64 / f64::from(rate)).sin() as f32)
            .collect()
    }

    fn rms(s: &[f32]) -> f64 {
        (s.iter().map(|x| f64::from(*x).powi(2)).sum::<f64>() / s.len() as f64).sqrt()
    }

    #[test]
    fn what_is_fed_is_heard_in_every_channel_at_the_speakers_rate() {
        let (engine, speaker) = engine_with_speaker(44_100, 2);
        let out = output(&engine);
        let (_sound, feed) = play_live(&engine, out, 48_000).unwrap();
        // 100 ms in 20 ms blocks, as a call hands it over.
        for b in 0..5 {
            feed.push(&tone(440.0, 48_000, b * 960, 960));
        }
        let heard = speaker.drain();
        let frames = heard.len() / 2;
        assert!((4409..=4411).contains(&frames), "{frames}");
        assert!(heard.as_chunks::<2>().0.iter().all(|[l, r]| l == r));
        let left: Vec<f32> = heard.iter().step_by(2).copied().collect();
        let want = tone(440.0, 44_100, 0, frames);
        // From rest, then the tone: linear interpolation of a 440 Hz tone
        // at 48 kHz is within a thousandth of it.
        let worst = left[1..]
            .iter()
            .zip(&want[1..])
            .map(|(a, b)| (a - b).abs())
            .fold(0.0, f32::max);
        assert!(worst < 1e-3, "{worst}");
        assert!(speaker.drain().is_empty());
    }

    #[test]
    fn a_muted_output_is_silent_and_its_volume_scales() {
        let (engine, speaker) = engine_with_speaker(48_000, 1);
        let out = output(&engine);
        let (_sound, feed) = play_live(&engine, out, 48_000).unwrap();
        feed.push(&tone(440.0, 48_000, 0, 4800));
        assert!((rms(&speaker.drain()) - 0.354).abs() < 0.01);
        engine.set(out, crate::AudioOutput::VOLUME, 0.5).unwrap();
        feed.push(&tone(440.0, 48_000, 4800, 4800));
        assert!((rms(&speaker.drain()) - 0.177).abs() < 0.01);
        engine.set(out, crate::AudioOutput::MUTED, true).unwrap();
        feed.push(&tone(440.0, 48_000, 9600, 4800));
        let heard = speaker.drain();
        assert_eq!(heard.len(), 4800);
        assert_eq!(rms(&heard), 0.0);
    }

    #[test]
    fn live_sound_never_runs_far_ahead_of_the_speaker() {
        let (engine, speaker) = engine_with_speaker(48_000, 2);
        let out = output(&engine);
        let (_sound, feed) = play_live(&engine, out, 48_000).unwrap();
        for b in 0..100 {
            feed.push(&tone(440.0, 48_000, b * 960, 960));
        }
        assert_eq!(speaker.drain().len(), (LIVE_AHEAD * 48_000.0) as usize * 2);
    }

    #[test]
    fn sound_that_is_dropped_plays_no_more() {
        let (engine, speaker) = engine_with_speaker(48_000, 1);
        let out = output(&engine);
        let (sound, feed) = play_live(&engine, out, 48_000).unwrap();
        drop(sound);
        feed.push(&tone(440.0, 48_000, 0, 960));
        assert!(speaker.drain().is_empty());
    }

    #[test]
    fn an_output_that_is_destroyed_plays_no_more() {
        let (engine, speaker) = engine_with_speaker(48_000, 1);
        let out = output(&engine);
        let (_sound, feed) = play_live(&engine, out, 48_000).unwrap();
        feed.push(&tone(440.0, 48_000, 0, 960));
        assert_eq!(speaker.drain().len(), 960);
        assert!(engine.destroy_now(out));
        feed.push(&tone(440.0, 48_000, 960, 960));
        assert!(speaker.drain().is_empty());
    }

    #[test]
    fn with_the_null_sink_live_sound_goes_nowhere() {
        let engine = ljos_engine::Engine::new();
        crate::register(&engine);
        crate::use_null_audio(&engine);
        let out = output(&engine);
        let (_sound, feed) = play_live(&engine, out, 48_000).unwrap();
        feed.push(&tone(440.0, 48_000, 0, 960));
    }
}
