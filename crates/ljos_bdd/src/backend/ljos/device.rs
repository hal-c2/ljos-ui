//! A scenario drawn again as a device draws it, for the step that holds
//! the device to the desktop's own picture of the same scenario.
//!
//! What the scenario did is noted as it goes: the files it loaded and
//! when, the wall clock and zone then, and each press, move and release
//! of the pointer and when. The device's run is made from that alone, as
//! a device's build makes it: a fresh engine with no JavaScript engine,
//! `ljos_bare_ui`'s types and screen, the glyphs the files reach baked as
//! a build bakes them, and the same IR the desktop runs (with the code
//! compiled ahead of time when the scenario has it). Time passes a frame
//! at a time to the desktop's now, the pointer's steps are given when
//! they were, and the panel is drawn in bands of 32 lines.
//!
//! Only what a device has is played: one program, the pointer (as a
//! finger on its panel) and time. A step that sets a property, presses a
//! key or gives the window anything else is the desktop's alone: the
//! backend notes the first one a scenario takes ([`Trace::cannot_follow`])
//! and the device's picture is refused, naming it, rather than drawn
//! without it. So is a run in which the device's engine refused to run
//! something for want of JavaScript ([`ljos_engine::NEEDS_JS`]): its
//! picture would be of a program that did less than the desktop's.

use std::cell::RefCell;
use std::collections::{BTreeMap, HashSet};
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

// The device's loop guards its mailbox with a critical section; on a
// host that is std's, linked here.
use critical_section as _;
use ljos_bare::{Band, Input, Phase, Program, TouchEvent};
use ljos_compiler::reach::{self, ReachFile};
use ljos_engine::{ComponentSource, Engine};
use ljos_ir::CompiledFile;
use ljos_render::RgbaImage;
use ljos_runtime::{Time, VirtualClock};

use super::{DRIVER, key_of, qmldir_of};
use ljos_front::project::{is_script, is_shader};

/// A frame, as a 60 Hz panel asks for one.
const FRAME: Duration = Duration::from_millis(16);
/// Lines a band has: a device draws a few at a time.
const BAND_ROWS: u16 = 32;

/// What a device is to play of the scenario so far.
#[derive(Default)]
pub(super) struct Trace {
    loaded: Option<Loaded>,
    /// How many programs the scenario loaded: a device runs one.
    loads: usize,
    /// Each step of the pointer, and when.
    inputs: Vec<(Time, Input)>,
    /// The first step the scenario took that a device cannot follow.
    unfollowed: Option<String>,
}

struct Loaded {
    entry: String,
    /// The clock when it was loaded.
    at: Time,
    /// The wall clock pinned then, and its zone.
    wall: Option<f64>,
    offset: Option<i32>,
    /// The scenario's files, by name, and what the desktop compiled of
    /// them.
    files: BTreeMap<String, String>,
    source: Rc<dyn ComponentSource>,
    ahead: bool,
}

/// The desktop's compiled files, read by the device's engine as its own.
struct Shared(Rc<dyn ComponentSource>);

impl ComponentSource for Shared {
    fn load(&self, key: &str) -> Option<Arc<CompiledFile>> {
        self.0.load(key)
    }

    fn contains(&self, key: &str) -> bool {
        self.0.contains(key)
    }

    fn failure(&self, key: &str) -> Option<String> {
        self.0.failure(key)
    }

    fn release(&self, key: &str) {
        self.0.release(key);
    }

    fn url(&self, key: &str) -> String {
        self.0.url(key)
    }

    fn key(&self, url: &str) -> String {
        self.0.key(url)
    }

    // Neither `bytecode` nor `on_disk`: a device runs no JavaScript and
    // reads no disk.

    fn refuse_step_up(&self, base: &str, rel: &str) -> Option<String> {
        self.0.refuse_step_up(base, rel)
    }
}

/// A pointer's step, as a device's touch panel reads it.
#[derive(Clone, Copy, Debug)]
pub(super) enum Touch {
    Down,
    Move,
    Up,
}

impl Trace {
    /// `entry` was loaded on `engine` from `files`, at `at`.
    pub(super) fn loaded(
        &mut self,
        engine: &Engine,
        at: Time,
        entry: &str,
        files: &BTreeMap<String, String>,
        ahead: bool,
    ) {
        self.loads += 1;
        if self.loaded.is_some() {
            return;
        }
        let Some(source) = engine.component_source() else {
            return;
        };
        let wall = engine.wall_clock_ms();
        self.loaded = Some(Loaded {
            entry: entry.to_owned(),
            at,
            wall,
            offset: wall.map(|ms| engine.utc_offset_at(ms)),
            files: files.clone(),
            source,
            ahead,
        });
    }

    /// The pointer went `touch` at `x`, `y` at `at`. A panel reads only
    /// its own pixels: a point off it is read at its edge.
    pub(super) fn touched(&mut self, at: Time, touch: Touch, x: f64, y: f64) {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let on = |v: f64| v.round().clamp(0.0, f64::from(u16::MAX)) as u16;
        let phase = match touch {
            Touch::Down => Phase::Down,
            Touch::Move => Phase::Move,
            Touch::Up => Phase::Up,
        };
        self.inputs.push((
            at,
            Input::Touch(TouchEvent {
                phase,
                x: on(x),
                y: on(y),
            }),
        ));
    }

    /// How many steps of the pointer it noted.
    #[cfg(test)]
    pub(super) fn noted(&self) -> usize {
        self.inputs.len()
    }

    /// The scenario took a step a device cannot follow: one that
    /// `step` says what it did ("sets a property"). The first is kept.
    pub(super) fn cannot_follow(&mut self, step: &str) {
        if self.loaded.is_some() && self.unfollowed.is_none() {
            self.unfollowed = Some(step.to_owned());
        }
    }

    /// The panel `width` by `height` as a device shows it at `now`.
    pub(super) fn draw(&self, now: Time, width: u16, height: u16) -> Result<RgbaImage, String> {
        let loaded = self
            .loaded
            .as_ref()
            .ok_or("nothing was loaded for a device to draw")?;
        if let Some(step) = &self.unfollowed {
            return Err(format!(
                "the scenario took a step that {step}, which a device, with only a finger on its \
                 panel and time, cannot follow"
            ));
        }
        if self.loads > 1 {
            return Err(format!(
                "a device runs one program, and the scenario loaded {}",
                self.loads
            ));
        }
        let clock = Arc::new(VirtualClock::new());
        clock.set(loaded.at);
        let engine = Engine::new();
        engine.set_clock(Rc::new(clock.clone()));
        engine
            .set_without_js()
            .map_err(|e| format!("a device's engine: {e}"))?;
        ljos_bare_ui::register(&engine);
        let needs_js = refusals_for_want_of_js(&engine);
        engine.set_wall_clock_origin(loaded.wall);
        engine.set_utc_offset(loaded.offset);
        let glyphs = bake(loaded)?;
        ljos_bare_ui::text::set_glyphs(&engine, glyphs)
            .map_err(|e| format!("the device's glyphs: {e}"))?;
        if loaded.ahead {
            engine
                .register_compiled(super::compiled::COMPILED)
                .map_err(|e| format!("the code compiled ahead of time: {e}"))?;
        }
        engine.set_component_source(Shared(Rc::clone(&loaded.source)));
        let entry = &loaded.entry;
        let root = engine
            .create_from_url(key_of(entry), None, Vec::new())
            .map_err(|e| {
                let why = e.to_string();
                if why.contains(ljos_engine::NEEDS_JS) {
                    format!("a device, which has no JavaScript engine, cannot load {entry}: {why}")
                } else {
                    format!("a device cannot load {entry}: {why}")
                }
            })?;
        let mut screen = ljos_bare_ui::Screen::new(engine, root, glyphs, width, height, loaded.at)
            .map_err(|e| format!("a device cannot show {entry}: {e}"))?;
        let mut t = loaded.at;
        let run_to = |screen: &mut ljos_bare_ui::Screen, t: &mut Time, end: Time| {
            while *t < end {
                // A frame at a time, stopping where a timer is due as the
                // desktop's clock does, so its handler reads that time.
                let frame = t.saturating_add(FRAME);
                let due = screen.next_deadline().filter(|d| *d > *t);
                *t = due.map_or(frame, |d| d.min(frame)).min(end);
                clock.set(*t);
                screen.advance(*t);
                // A host draws after each frame; what it finds changed is
                // what the frame laid out.
                let mut damage = ljos_bare::LineDamage::new();
                screen.damage(&mut damage);
            }
        };
        for (at, input) in &self.inputs {
            let end = (*at).max(t);
            run_to(&mut screen, &mut t, end);
            screen.input(t, *input);
        }
        let end = now.max(t);
        run_to(&mut screen, &mut t, end);
        let mut damage = ljos_bare::LineDamage::new();
        screen.damage(&mut damage);
        let w = usize::from(width);
        let mut pixels = vec![0u16; w * usize::from(height)];
        let mut top = 0;
        while top < height {
            let rows = BAND_ROWS.min(height - top);
            let start = usize::from(top) * w;
            let band = &mut pixels[start..start + usize::from(rows) * w];
            screen.draw(Band { top, rows }, width, band);
            top += rows;
        }
        let refused = screen.drawn().refused;
        if refused > 0 {
            return Err(format!(
                "the device's renderer refused {refused} of the panel's bands"
            ));
        }
        if let Some(refusal) = needs_js.borrow_mut().take() {
            return Err(format!(
                "a device, which has no JavaScript engine, refused to run part of {entry}: \
                 {refusal}"
            ));
        }
        Ok(RgbaImage {
            width: u32::from(width),
            height: u32::from(height),
            data: pixels.iter().flat_map(|p| rgba(*p)).collect(),
        })
    }
}

/// The first thing `engine` refuses to run for want of JavaScript as it
/// runs, not only as it loads: what it logs with [`ljos_engine::NEEDS_JS`].
fn refusals_for_want_of_js(engine: &Engine) -> Rc<RefCell<Option<String>>> {
    let first: Rc<RefCell<Option<String>>> = Rc::default();
    let heard = Rc::clone(&first);
    engine.add_log_listener(move |entry| {
        if entry.message.contains(ljos_engine::NEEDS_JS) {
            heard.borrow_mut().get_or_insert_with(|| entry.to_string());
        }
    });
    first
}

/// A 16-bit pixel as a panel shows it: each channel's high bits again in
/// its low bits, so full white is white.
fn rgba(pixel: u16) -> [u8; 4] {
    let widen = |v: u16, bits: u32| {
        #[allow(clippy::cast_possible_truncation)]
        let c = ((u32::from(v) * 255 + (1 << (bits - 1))) / ((1 << bits) - 1)) as u8;
        c
    };
    [
        widen(pixel >> 11, 5),
        widen((pixel >> 5) & 0x3f, 6),
        widen(pixel & 0x1f, 5),
        255,
    ]
}

/// The glyphs the files reach, baked as a device's build bakes them. The
/// blob lives as long as the run, as a device's lives in its flash: each
/// blob once, however many scenarios bake the same glyphs.
fn bake(loaded: &Loaded) -> Result<&'static [u8], String> {
    let names: Vec<&String> = loaded
        .files
        .keys()
        .filter(|name| {
            qmldir_of(name).is_none()
                && !is_script(name)
                && !is_shader(name)
                && key_of(name) != DRIVER
                && !ljos_compiler::is_declarations(name)
        })
        .collect();
    let compiled: Vec<(&str, Arc<CompiledFile>, &str)> = names
        .iter()
        .filter_map(|name| {
            let key = key_of(name);
            let file = loaded.source.load(key)?;
            Some((key, file, loaded.files[*name].as_str()))
        })
        .collect();
    let files: Vec<ReachFile<'_>> = compiled
        .iter()
        .map(|(key, file, text)| ReachFile {
            key,
            compiled: file,
            source: Some(text),
        })
        .collect();
    let found = reach::analyse(&files, Some(key_of(&loaded.entry)), &super::oracle()).reach;
    let (request, diagnostics) =
        ljos_glyphs_bake::Request::from_reach(&found, found.kept_characters([]), &[]);
    if let Some(d) = diagnostics
        .iter()
        .find(|d| d.severity == ljos_glyphs_bake::Severity::Error)
    {
        return Err(format!("the device's glyphs: {}", d.message));
    }
    let baked =
        ljos_glyphs_bake::bake(&request).map_err(|e| format!("the device's glyphs: {e}"))?;
    if !baked.report.unbaked.is_empty() {
        let missing: String = baked.report.unbaked.iter().collect();
        return Err(format!(
            "the device's glyphs: no font has {missing:?}, which the files draw"
        ));
    }
    Ok(kept(baked.bytes))
}

/// `bytes` for the rest of the run: the blob already kept when one with
/// the same bytes is, else this one.
fn kept(bytes: Vec<u8>) -> &'static [u8] {
    thread_local! {
        static KEPT: RefCell<HashSet<&'static [u8]>> = RefCell::default();
    }
    KEPT.with_borrow_mut(|kept| {
        if let Some(blob) = kept.get(bytes.as_slice()) {
            return *blob;
        }
        let blob: &'static [u8] = Box::leak(bytes.into_boxed_slice());
        kept.insert(blob);
        blob
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use ljos_engine::LogLevel;

    #[test]
    fn a_refusal_for_want_of_javascript_as_it_runs_is_heard() {
        let engine = Engine::new();
        let heard = refusals_for_want_of_js(&engine);
        engine.log(LogLevel::Warning, "qml", "a binding went wrong");
        assert!(heard.borrow().is_none(), "only a refusal for want of JS");
        let refusal = format!("eval_js(\"1 + 1\") {}", ljos_engine::NEEDS_JS);
        engine.log(LogLevel::Warning, "qml", refusal.clone());
        engine.log(
            LogLevel::Warning,
            "qml",
            format!("later {}", ljos_engine::NEEDS_JS),
        );
        assert_eq!(
            heard.borrow().as_deref(),
            Some(format!("qml: {refusal}").as_str())
        );
    }

    #[test]
    fn a_step_a_device_cannot_follow_is_kept_once_loaded() {
        let mut trace = Trace::default();
        trace.cannot_follow("presses a key");
        assert!(trace.unfollowed.is_none(), "before a load there is no run");
    }

    #[test]
    fn glyphs_baked_alike_are_kept_once() {
        let a = kept(vec![1, 2, 3]);
        let b = kept(vec![1, 2, 3]);
        assert_eq!(a.as_ptr(), b.as_ptr());
        assert_ne!(kept(vec![4]).as_ptr(), a.as_ptr());
    }
}
