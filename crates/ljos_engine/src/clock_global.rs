//! `Clock` and `Instant` of `Ljos.Core` (docs/DIALECT.md §4.3, §4.15):
//! the time as a reactive value, and a point in time as a number of UTC
//! milliseconds with methods.
//!
//! `Clock.now(r)` is one signal per resolution. A binding that reads it
//! depends on that signal, and the read arms one timer for the next time
//! the value can change: the next second, minute, hour or local midnight.
//! When that timer fires the signal moves only if something still reads
//! it, and those readers arm the next. With no reader there is no timer
//! (ARCHITECTURE.md rule 6): nothing polls.

use alloc::vec;
use alloc::vec::Vec;
use core::cell::Cell;
#[cfg(feature = "js")]
use core::time::Duration;

#[cfg(feature = "js")]
use ljos_js::{HostError, HostFn, JsValue};
use ljos_runtime::TimerId;

use crate::engine::Engine;
#[cfg(feature = "js")]
use crate::error::EngineError;
#[cfg(feature = "js")]
use crate::js::JsState;
use crate::value::Value;
use crate::{LjosObject, NodeId, WriteKind};

/// `Clock`, for its `Resolution` enum and its `now`; never made.
#[derive(Debug, Default, LjosObject)]
#[ljos(module = "Ljos.Core", name = "Clock", uncreatable, enums = clock_enums)]
pub struct ClockType {}

/// `Instant`, for `Instant.parseIso`, `Instant.parseRfc2822` and
/// `Instant.of`; an instant itself is a value, never an object of this
/// type.
#[derive(Debug, Default, LjosObject)]
#[ljos(module = "Ljos.Core", name = "Instant", uncreatable)]
pub struct InstantType {}

/// How often `Clock.now` changes. DECISION: `Hour` and `Day` join the
/// `Second` and `Minute` DIALECT.md names: a date picker's "today" moves at
/// local midnight, and waking it every minute for that would be waste.
fn clock_enums() -> Vec<(&'static str, Vec<(&'static str, i64)>)> {
    vec![(
        "Resolution",
        vec![("Second", 0), ("Minute", 1), ("Hour", 2), ("Day", 3)],
    )]
}

const RESOLUTIONS: usize = 4;

/// One signal and one armed timer per resolution, kept as an
/// [`Engine::extension`].
#[derive(Default)]
struct ClockState {
    nodes: [Cell<Option<NodeId>>; RESOLUTIONS],
    armed: [Cell<Option<TimerId>>; RESOLUTIONS],
}

impl Engine {
    #[cfg(feature = "js")]
    /// The running binding reads the clock at resolution `r`, whose value
    /// next changes in `delay_ms`: it depends on that resolution's signal,
    /// and a timer is armed for the change unless one already is.
    fn clock_track(&self, r: usize, delay_ms: f64) {
        let st = self.extension::<ClockState>();
        let g = &self.inner.graph;
        let n = match st.nodes[r].get() {
            Some(n) => n,
            None => {
                let n = g
                    .property(g.root(), Value::Int(0))
                    .expect("the root scope is always alive");
                st.nodes[r].set(Some(n));
                n
            }
        };
        let _ = g.try_get(n);
        if st.armed[r].get().is_some() {
            return;
        }
        let delay = Duration::from_secs_f64(delay_ms.max(0.0) / 1000.0);
        let id = self.call_at(self.now() + delay, move |e| e.clock_tick(r));
        st.armed[r].set(Some(id));
    }

    /// The clock at resolution `r` reached its next value. Only a signal
    /// something still reads moves: its readers then arm the next timer.
    fn clock_tick(&self, r: usize) {
        let st = self.extension::<ClockState>();
        st.armed[r].set(None);
        let Some(n) = st.nodes[r].get() else {
            return;
        };
        let g = &self.inner.graph;
        if !g.has_observers(n) {
            return;
        }
        let next = match g.untrack(|| g.try_get(n)) {
            Some(Value::Int(i)) => i.wrapping_add(1),
            _ => 1,
        };
        let _ = g.write(n, Value::Int(next), WriteKind::Initial);
    }

    /// The wall clock jumped (a host pinned it, or let it go): every
    /// armed timer was for a time that may no longer be next, so each is
    /// dropped and its readers asked again.
    pub(crate) fn clock_jumped(&self) {
        let st = self.extension::<ClockState>();
        for r in 0..RESOLUTIONS {
            if let Some(id) = st.armed[r].take() {
                self.cancel_call(id);
                self.clock_tick(r);
            }
        }
    }

    #[cfg(feature = "js")]
    /// Puts `Clock` and `Instant` behind `__ljos_typeStatics` into a new JS
    /// host: what reads the time is `Date`'s, so a pinned wall clock pins
    /// the clock too.
    pub(crate) fn install_clock_globals(&self, js: &JsState) -> Result<(), EngineError> {
        let weak = alloc::rc::Rc::downgrade(&self.inner);
        let track: HostFn = alloc::rc::Rc::new(move |_scope, args| {
            let Some(inner) = weak.upgrade() else {
                return Ok::<_, HostError>(JsValue::Undefined);
            };
            let r = match args.first() {
                Some(JsValue::Number(r)) if (0.0..RESOLUTIONS as f64).contains(r) => *r as usize,
                _ => return Ok(JsValue::Undefined),
            };
            let delay = match args.get(1) {
                Some(JsValue::Number(d)) if d.is_finite() => *d,
                _ => return Ok(JsValue::Undefined),
            };
            Engine::from_inner(inner).clock_track(r, delay);
            Ok(JsValue::Undefined)
        });
        js.host
            .set_global_function("__ljos_clockTrack", track)
            .map_err(EngineError::js)?;
        js.host
            .eval_script("clock", PRELUDE)
            .map_err(EngineError::js)?;
        Ok(())
    }
}

#[cfg(feature = "js")]
/// `Instant`, `Duration` and `Clock.now`. An instant's own fields are
/// frozen; `valueOf` is its milliseconds, so `<`, `-`, `new Date(i)` and
/// `Locale.current.formatDate(i, …)` take it as they take a number.
const PRELUDE: &str = r#"
(() => {
  const g = globalThis;
  const track = g.__ljos_clockTrack;
  delete g.__ljos_clockTrack;
  const duration = (ms) => Object.freeze({
    ms,
    seconds: Math.trunc(ms / 1000),
    minutes: Math.trunc(ms / 60000),
    hours: Math.trunc(ms / 3600000),
    days: Math.trunc(ms / 86400000),
  });
  const proto = Object.freeze({
    valueOf() { return this.ms; },
    toString() { return new Date(this.ms).toISOString(); },
    toJSON() { return new Date(this.ms).toISOString(); },
    since(other) { return duration(this.ms - Number(other)); },
    get local() {
      const d = new Date(this.ms);
      return Object.freeze({
        year: d.getFullYear(), month: d.getMonth(), day: d.getDate(),
        hours: d.getHours(), minutes: d.getMinutes(), seconds: d.getSeconds(),
        dayOfWeek: d.getDay(),
      });
    },
  });
  const instant = (ms) => Object.freeze(Object.create(proto, {
    ms: { value: ms, enumerable: true },
  }));
  const valid = (ms) => Number.isFinite(ms) ? instant(ms) : undefined;
  // The start of the step `ms` is in, and the start of the next: whole
  // seconds and minutes in UTC, hours and days on the local clock.
  const start = (ms, r) => {
    if (r === 0) return Math.floor(ms / 1000) * 1000;
    if (r === 1) return Math.floor(ms / 60000) * 60000;
    const d = new Date(ms);
    return r === 2
      ? new Date(d.getFullYear(), d.getMonth(), d.getDate(), d.getHours()).getTime()
      : new Date(d.getFullYear(), d.getMonth(), d.getDate()).getTime();
  };
  const next = (ms, r) => {
    if (r === 0) return start(ms, r) + 1000;
    if (r === 1) return start(ms, r) + 60000;
    const d = new Date(start(ms, r));
    return r === 2
      ? new Date(d.getFullYear(), d.getMonth(), d.getDate(), d.getHours() + 1).getTime()
      : new Date(d.getFullYear(), d.getMonth(), d.getDate() + 1).getTime();
  };
  g.__ljos_clockStatics = Object.freeze({
    // The time at the start of the step it is in: every reader of one
    // resolution sees one value until the next step.
    now(resolution) {
      const r = resolution ?? 0;
      if (r !== 0 && r !== 1 && r !== 2 && r !== 3)
        throw new TypeError("Clock.now: the resolution is not a Clock.Resolution");
      const ms = Date.now();
      track(r, next(ms, r) - ms);
      return instant(start(ms, r));
    },
  });
  g.__ljos_instantStatics = Object.freeze({
    // An instant of milliseconds is always one, as the checker types it:
    // what is no finite number is a mistake in the file, not an answer.
    of: (ms) => {
      const n = Number(ms);
      if (!Number.isFinite(n))
        throw new RangeError("Instant.of: the milliseconds are not a finite number");
      return instant(n);
    },
    parseIso: (text) => typeof text === "string" && /^\d{4}-\d\d-\d\d/.test(text)
      ? valid(Date.parse(text)) : undefined,
    // `Date.parse` reads RFC 2822's form, a day name, a zone name or an
    // offset; anything else is no instant.
    parseRfc2822: (text) => typeof text === "string"
      && /^\s*(?:[A-Za-z]{3},\s*)?\d{1,2}\s+[A-Za-z]{3}\s+\d{2,4}\s+\d\d:\d\d(?::\d\d)?\s*(?:[+-]\d{4}|[A-Za-z]{1,5})?\s*$/.test(text)
      ? valid(Date.parse(text)) : undefined,
  });
})();
"#;
