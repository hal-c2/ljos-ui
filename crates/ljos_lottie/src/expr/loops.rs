//! `loopOut` and `loopIn`, written back as the property's own keyframes
//! repeated over the frames its layer can show.
//!
//! A loop repeats a span of the keyframes: all of them, or the last (for
//! `loopOut`) or first (`loopIn`) few that its second argument counts.
//! `cycle` starts the span again, `pingpong` plays it backwards and then
//! forwards, `offset` starts it again from where the last repeat ended,
//! and `continue` goes on at the speed the keyframes ended (or began)
//! with. `loopOutDuration` and `loopInDuration` measure the span in
//! seconds instead.

use serde_json::{Map, Value, json};

use crate::anim::{Anim, Blend, Ease, Key};
use crate::model::{Bez, bez_prop, prop};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    Cycle,
    PingPong,
    Offset,
    Continue,
}

/// A loop expression, read.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Loop {
    /// `loopOut`, after the last key; otherwise `loopIn`, before the first.
    pub out: bool,
    pub kind: Kind,
    pub span: Span,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Span {
    /// How many keyframe intervals from the end (or start); 0 is all.
    Keys(usize),
    /// How many seconds from the end (or start); 0 is all.
    Seconds(f64),
}

/// Reads `source` as one loop and nothing else, in the forms exporters
/// write: `var $bm_rt; $bm_rt = loopOut('cycle');`, `loopOut()`,
/// `thisProperty.loopIn("pingpong", 2)`, `loopOut(type = "offset")`.
pub(crate) fn parse(source: &str) -> Option<Loop> {
    let mut s = strip_comments(source);
    s.retain(|c| !c.is_whitespace());
    let mut s = s.as_str();
    s = s.strip_prefix("var$bm_rt;").unwrap_or(s);
    if let Some(rest) = s.strip_prefix("$bm_rt=") {
        s = rest;
    }
    while let Some(rest) = s.strip_suffix(';') {
        s = rest;
    }
    s = s.strip_prefix("thisProperty.").unwrap_or(s);
    let open = s.find('(')?;
    let (name, args) = (&s[..open], s[open + 1..].strip_suffix(')')?);
    let (out, seconds) = match name {
        "loopOut" => (true, false),
        "loopIn" => (false, false),
        "loopOutDuration" => (true, true),
        "loopInDuration" => (false, true),
        _ => return None,
    };
    let mut args = args.split(',');
    let kind = match args.next().filter(|a| !a.is_empty()) {
        None => Kind::Cycle,
        Some(a) => {
            let a = a.strip_prefix("type=").unwrap_or(a);
            let text = a
                .strip_prefix('\'')
                .and_then(|a| a.strip_suffix('\''))
                .or_else(|| a.strip_prefix('"').and_then(|a| a.strip_suffix('"')))?;
            match text {
                "cycle" => Kind::Cycle,
                "pingpong" => Kind::PingPong,
                "offset" => Kind::Offset,
                "continue" => Kind::Continue,
                _ => return None,
            }
        }
    };
    let amount = match args.next() {
        None => 0.0,
        Some(a) => {
            let a = a
                .strip_prefix("numKeyframes=")
                .or_else(|| a.strip_prefix("duration="))
                .unwrap_or(a);
            a.parse::<f64>()
                .ok()
                .filter(|n| n.is_finite() && *n >= 0.0)?
        }
    };
    if args.next().is_some() {
        return None;
    }
    let span = if seconds {
        Span::Seconds(amount)
    } else {
        Span::Keys(amount as usize)
    };
    Some(Loop { out, kind, span })
}

/// Whether `l` repeats whole segments of `prop_json`'s keyframes: a
/// span in seconds whose edge falls between two keys does not.
pub(crate) fn on_keys(prop_json: &Value, closed: Option<bool>, l: &Loop, frame_rate: f64) -> bool {
    let Span::Seconds(s) = l.span else {
        return true;
    };
    if s <= 0.0 || l.kind == Kind::Continue {
        return true;
    }
    let times: Vec<f64> = match prop_json.as_object() {
        Some(o) if is_path(o) => match bez_prop(prop_json, closed) {
            Anim::Keyed(keys) => keys.iter().map(|k| k.t).collect(),
            Anim::Static(_) => Vec::new(),
        },
        _ => match prop(prop_json) {
            Anim::Keyed(keys) => keys.iter().map(|k| k.t).collect(),
            Anim::Static(_) => Vec::new(),
        },
    };
    let (Some(&first), Some(&last)) = (times.first(), times.last()) else {
        return true;
    };
    let edge = if l.out {
        last - s * frame_rate
    } else {
        first + s * frame_rate
    };
    edge <= first + 1e-6 || edge >= last - 1e-6 || times.iter().any(|t| (t - edge).abs() <= 1e-6)
}

fn strip_comments(source: &str) -> String {
    source
        .lines()
        .map(|l| match l.find("//") {
            // Outside any string: an even number of each quote before it.
            Some(i)
                if l[..i].matches('\'').count() % 2 == 0
                    && l[..i].matches('"').count() % 2 == 0 =>
            {
                &l[..i]
            }
            _ => l,
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// The most keyframes a loop writes back: a loop over a long layer of
/// short keys is drawn up to here and holds after.
const MAX_KEYS: usize = 20_000;

/// `prop` with `l` written into its keyframes over `range`, the frames
/// of its layer's time that can be shown; `None` when there is nothing
/// to repeat (a value with one key or none stays as it is). `closed` is
/// what the property's owner says of an outline that does not say
/// itself, so the keys written keep it.
pub(crate) fn bake(
    prop_json: &Value,
    closed: Option<bool>,
    l: &Loop,
    range: (f64, f64),
    frame_rate: f64,
) -> Option<Value> {
    let o = prop_json.as_object()?;
    let keys = if is_path(o) {
        let Anim::Keyed(keys) = bez_prop(prop_json, closed) else {
            return None;
        };
        repeat(&keys, l, range, frame_rate)?
    } else {
        let Anim::Keyed(keys) = prop(prop_json) else {
            return None;
        };
        repeat(&keys, l, range, frame_rate)?
    };
    let mut out = o.clone();
    out.insert("a".to_owned(), json!(1));
    out.insert("k".to_owned(), Value::Array(keys));
    out.remove("x");
    Some(Value::Object(out))
}

/// Whether a property's values are outlines.
pub(crate) fn is_path(o: &Map<String, Value>) -> bool {
    match o.get("k") {
        Some(Value::Object(k)) => k.contains_key("v"),
        Some(Value::Array(a)) => a.first().is_some_and(|k| {
            k.get("v").is_some()
                || k.get("s")
                    .and_then(Value::as_array)
                    .and_then(|s| s.first())
                    .is_some_and(|s| s.get("v").is_some())
        }),
        _ => false,
    }
}

/// What a loop needs of a value beyond blending: writing it back, and the
/// arithmetic `offset` and `continue` do.
pub(crate) trait LoopValue: Blend {
    fn to_json(&self) -> Value;
    /// `self + (to - from) * times`; a value with no arithmetic (an
    /// outline) stays itself.
    fn moved(&self, from: &Self, to: &Self, times: f64) -> Self;
    /// Whether `continue` can go on from it.
    const SLOPED: bool;
    /// Whether every number in it is finite: JSON has no infinity, and
    /// writes one as `null`.
    fn is_finite(&self) -> bool;
}

impl LoopValue for Vec<f64> {
    fn to_json(&self) -> Value {
        json!(self)
    }
    fn moved(&self, from: &Self, to: &Self, times: f64) -> Self {
        self.iter()
            .enumerate()
            .map(|(c, v)| {
                let d = to.get(c).copied().unwrap_or(0.0) - from.get(c).copied().unwrap_or(0.0);
                v + d * times
            })
            .collect()
    }
    const SLOPED: bool = true;
    fn is_finite(&self) -> bool {
        self.iter().all(|v| v.is_finite())
    }
}

impl LoopValue for Bez {
    fn to_json(&self) -> Value {
        json!([{
            "c": self.closed,
            "v": self.vertices,
            "i": self.in_tangents,
            "o": self.out_tangents,
        }])
    }
    fn moved(&self, _: &Self, _: &Self, _: f64) -> Self {
        self.clone()
    }
    const SLOPED: bool = false;
    fn is_finite(&self) -> bool {
        // `continue` never moves an outline.
        true
    }
}

/// The way from one key to the next.
#[derive(Clone, Debug)]
struct Seg<T> {
    dur: f64,
    from: T,
    to: T,
    hold: bool,
    out_ease: Ease,
    in_ease: Ease,
    spatial: Option<([f64; 2], [f64; 2])>,
}

impl<T: LoopValue> Seg<T> {
    /// The same way, travelled backwards: the easing turned about the
    /// curve's middle, a held value held from the other end.
    fn reversed(&self) -> Self {
        let flip = |e: &Ease| Ease {
            x: e.x.iter().map(|x| 1.0 - x).collect(),
            y: e.y.iter().map(|y| 1.0 - y).collect(),
        };
        Seg {
            dur: self.dur,
            from: if self.hold {
                self.from.clone()
            } else {
                self.to.clone()
            },
            to: self.from.clone(),
            hold: self.hold,
            out_ease: flip(&self.in_ease),
            in_ease: flip(&self.out_ease),
            spatial: self.spatial.map(|(to, ti)| (ti, to)),
        }
    }

    fn moved(&self, from: &T, to: &T, times: f64) -> Self {
        Seg {
            from: self.from.moved(from, to, times),
            to: self.to.moved(from, to, times),
            ..self.clone()
        }
    }
}

fn ease_json(e: &Ease) -> Option<Value> {
    (!e.x.is_empty() && !e.y.is_empty()).then(|| json!({"x": e.x, "y": e.y}))
}

/// Writes segments one after the other from `t`, then `last` where they
/// end; none when a number in them is past what an f64 holds, since JSON
/// would write it as `null` and the property would lose its value. Every
/// loop goes through here, so `offset`, `pingpong` and `continue` are
/// guarded alike.
fn emit<T: LoopValue>(t: f64, segs: &[Seg<T>], last: &T) -> Option<Vec<Value>> {
    let finite = t.is_finite()
        && last.is_finite()
        && segs
            .iter()
            .all(|s| s.dur.is_finite() && s.from.is_finite() && s.to.is_finite());
    if !finite {
        return None;
    }
    let mut out = Vec::with_capacity(segs.len() + 1);
    let mut t = t;
    for s in segs {
        let mut k = Map::new();
        k.insert("t".to_owned(), json!(t));
        k.insert("s".to_owned(), s.from.to_json());
        k.insert("e".to_owned(), s.to.to_json());
        if s.hold {
            k.insert("h".to_owned(), json!(1));
        }
        if let Some(e) = ease_json(&s.out_ease) {
            k.insert("o".to_owned(), e);
        }
        if let Some(e) = ease_json(&s.in_ease) {
            k.insert("i".to_owned(), e);
        }
        if let Some((to, ti)) = s.spatial {
            k.insert("to".to_owned(), json!(to));
            k.insert("ti".to_owned(), json!(ti));
        }
        out.push(Value::Object(k));
        t += s.dur;
    }
    out.push(json!({"t": t, "s": last.to_json()}));
    t.is_finite().then_some(out)
}

fn segments<T: LoopValue>(keys: &[Key<T>]) -> Vec<Seg<T>> {
    keys.windows(2)
        .map(|w| {
            let (k, next) = (&w[0], &w[1]);
            Seg {
                dur: (next.t - k.t).max(0.0),
                from: k.start.clone(),
                to: k.end.clone().unwrap_or_else(|| next.start.clone()),
                hold: k.hold,
                out_ease: k.out_ease.clone(),
                // The segment's in tangent is on its first key, or else on
                // the next, as `Anim::at` reads it.
                in_ease: if k.in_ease.x.is_empty() {
                    next.in_ease.clone()
                } else {
                    k.in_ease.clone()
                },
                spatial: k.spatial,
            }
        })
        .collect()
}

/// The step, in frames, `continue` measures the speed at an end key
/// over, or the end segment's length when that is shorter.
const SLOPE_STEP: f64 = 1e-3;

/// The keyframes of `keys` with the loop written in, as JSON. `None` also
/// when the loop would go past what an `f64` holds (`continue` to a layer
/// that ends near `f64::MAX`, `offset` over keys near it): the property
/// keeps its own value.
fn repeat<T: LoopValue>(
    keys: &[Key<T>],
    l: &Loop,
    range: (f64, f64),
    frame_rate: f64,
) -> Option<Vec<Value>> {
    if keys.len() < 2 {
        return None;
    }
    let n = keys.len();
    let segs = segments(keys);
    let (first, last) = (&keys[0], &keys[n - 1]);
    let anim = Anim::Keyed(keys.to_vec());
    if l.out {
        // The span: keys `a` to the last.
        let a = match l.span {
            Span::Keys(0) => 0,
            Span::Keys(k) => (n - 1).saturating_sub(k),
            Span::Seconds(s) if s <= 0.0 => 0,
            Span::Seconds(s) => {
                let from = last.t - s * frame_rate;
                keys.iter().position(|k| k.t >= from - 1e-6).unwrap_or(0)
            }
        }
        .min(n - 2);
        let span = &segs[a..];
        let period = last.t - keys[a].t;
        if range.1 <= last.t || period <= 0.0 {
            return None;
        }
        if l.kind == Kind::Continue {
            if !T::SLOPED {
                return None;
            }
            let end = range.1.max(last.t + 1.0);
            // The speed is the last segment's, so the step stays inside it.
            let h = SLOPE_STEP.min(last.t - keys[n - 2].t);
            if h <= 0.0 {
                return None;
            }
            let before = anim.at(last.t - h).into_owned();
            let to = last.start.moved(&before, &last.start, (end - last.t) / h);
            let mut all = segs.clone();
            all.push(linear(end - last.t, last.start.clone(), to.clone()));
            return emit(first.t, &all, &to);
        }
        let room = MAX_KEYS.saturating_sub(segs.len()) / span.len().max(1);
        let times = (((range.1 - last.t) / period).ceil() as usize).clamp(1, room.max(1));
        let (from, to) = (&keys[a].start, &last.start);
        let mut all = segs.clone();
        let mut end = last.start.clone();
        for m in 1..=times {
            match l.kind {
                Kind::PingPong if m % 2 == 1 => {
                    all.extend(span.iter().rev().map(Seg::reversed));
                    end = from.clone();
                }
                Kind::Offset => {
                    all.extend(span.iter().map(|s| s.moved(from, to, m as f64)));
                    end = to.moved(from, to, m as f64);
                }
                _ => {
                    all.extend_from_slice(span);
                    end = to.clone();
                }
            }
        }
        return emit(first.t, &all, &end);
    }
    // The span: the first key to key `b`.
    let b = match l.span {
        Span::Keys(0) => n - 1,
        Span::Keys(k) => k.min(n - 1),
        Span::Seconds(s) if s <= 0.0 => n - 1,
        Span::Seconds(s) => {
            let to = first.t + s * frame_rate;
            keys.iter().rposition(|k| k.t <= to + 1e-6).unwrap_or(n - 1)
        }
    }
    .max(1);
    let span = &segs[..b];
    let period = keys[b].t - first.t;
    if range.0 >= first.t || period <= 0.0 {
        return None;
    }
    if l.kind == Kind::Continue {
        if !T::SLOPED {
            return None;
        }
        let start = range.0.min(first.t - 1.0);
        let h = SLOPE_STEP.min(keys[1].t - first.t);
        if h <= 0.0 {
            return None;
        }
        let after = anim.at(first.t + h).into_owned();
        let from = first
            .start
            .moved(&first.start, &after, -(first.t - start) / h);
        let mut all = vec![linear(first.t - start, from, first.start.clone())];
        all.extend(segs);
        return emit(start, &all, &last.start);
    }
    let room = MAX_KEYS.saturating_sub(segs.len()) / span.len().max(1);
    let times = (((first.t - range.0) / period).ceil() as usize).clamp(1, room.max(1));
    let (from, to) = (&first.start, &keys[b].start);
    let mut all = Vec::new();
    for m in (1..=times).rev() {
        match l.kind {
            Kind::PingPong if m % 2 == 1 => all.extend(span.iter().rev().map(Seg::reversed)),
            Kind::Offset => all.extend(span.iter().map(|s| s.moved(from, to, -(m as f64)))),
            _ => all.extend_from_slice(span),
        }
    }
    all.extend(segs);
    emit(first.t - times as f64 * period, &all, &last.start)
}

fn linear<T: LoopValue>(dur: f64, from: T, to: T) -> Seg<T> {
    Seg {
        dur,
        from,
        to,
        hold: false,
        out_ease: Ease::default(),
        in_ease: Ease::default(),
        spatial: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(source: &str) -> Loop {
        parse(source).unwrap_or_else(|| panic!("{source:?} is a loop"))
    }

    #[test]
    fn the_forms_exporters_write_are_read() {
        let cycle = Loop {
            out: true,
            kind: Kind::Cycle,
            span: Span::Keys(0),
        };
        assert_eq!(read("var $bm_rt;\n$bm_rt = loopOut('cycle');"), cycle);
        assert_eq!(read("loopOut()"), cycle);
        assert_eq!(read("loopOut(type = \"cycle\", 0) // repeat"), cycle);
        assert_eq!(
            read("$bm_rt = thisProperty.loopIn(\"pingpong\", 2);"),
            Loop {
                out: false,
                kind: Kind::PingPong,
                span: Span::Keys(2),
            }
        );
        assert_eq!(
            read("loopOutDuration('offset', 1.5)"),
            Loop {
                out: true,
                kind: Kind::Offset,
                span: Span::Seconds(1.5),
            }
        );
    }

    #[test]
    fn anything_more_is_not_a_loop() {
        for source in [
            "loopOut('cycle') + 1",
            "wiggle(2, 10)",
            "loopOut('bounce')",
            "x = loopOut('cycle')",
            "loopOut('cycle', 1, 2)",
        ] {
            assert_eq!(parse(source), None, "{source}");
        }
    }

    fn baked(keys: Value, source: &str, range: (f64, f64)) -> crate::model::Prop {
        let p = json!({"a": 1, "k": keys, "x": source});
        let out = bake(&p, None, &read(source), range, 10.0).expect("a loop to write");
        assert!(out.get("x").is_none());
        prop(&out)
    }

    fn linear_keys(points: &[(f64, f64)]) -> Value {
        Value::Array(
            points
                .iter()
                .map(|(t, v)| json!({"t": t, "s": [v], "o": {"x": [0], "y": [0]}, "i": {"x": [1], "y": [1]}}))
                .collect(),
        )
    }

    // A linear key is still a bezier easing, solved to 1e-7 of its x, and
    // `continue` stretches a 1e-3-frame difference over many frames: a
    // thousandth of a unit is what that leaves, and nothing draws it.
    fn close(a: f64, b: f64) {
        assert!((a - b).abs() < 1e-3, "{a} is not {b}");
    }

    #[test]
    fn a_cycle_repeats_the_keyframes() {
        let p = baked(
            linear_keys(&[(0.0, 10.0), (10.0, 40.0)]),
            "loopOut('cycle')",
            (0.0, 40.0),
        );
        close(p.num(5.0, 0, 0.0), 25.0);
        close(p.num(13.0, 0, 0.0), 19.0);
        close(p.num(37.0, 0, 0.0), 31.0);
    }

    #[test]
    fn a_pingpong_goes_back_then_forth() {
        let p = baked(
            linear_keys(&[(0.0, 10.0), (10.0, 40.0)]),
            "loopOut('pingpong')",
            (0.0, 40.0),
        );
        close(p.num(13.0, 0, 0.0), 31.0);
        close(p.num(20.0, 0, 0.0), 10.0);
        close(p.num(23.0, 0, 0.0), 19.0);
    }

    #[test]
    fn a_pingpong_runs_an_easing_backwards() {
        let keys = json!([
            {"t": 0, "s": [0], "o": {"x": [0.8], "y": [0]}, "i": {"x": [0.9], "y": [1]}},
            {"t": 10, "s": [100]}
        ]);
        let p = baked(keys.clone(), "loopOut('pingpong')", (0.0, 20.0));
        let plain = prop(&json!({"a": 1, "k": keys}));
        for u in [1.0, 2.5, 7.0, 9.0] {
            close(p.num(10.0 + u, 0, 0.0), plain.num(10.0 - u, 0, 0.0));
        }
    }

    #[test]
    fn an_offset_adds_what_each_repeat_travelled() {
        let p = baked(
            linear_keys(&[(0.0, 10.0), (10.0, 40.0)]),
            "loopOut('offset')",
            (0.0, 40.0),
        );
        close(p.num(13.0, 0, 0.0), 49.0);
        close(p.num(25.0, 0, 0.0), 85.0);
    }

    #[test]
    fn continue_goes_on_at_the_last_speed() {
        let p = baked(
            linear_keys(&[(0.0, 10.0), (5.0, 40.0), (10.0, 50.0)]),
            "loopOut('continue')",
            (0.0, 40.0),
        );
        close(p.num(15.0, 0, 0.0), 60.0);
        close(p.num(40.0, 0, 0.0), 110.0);
    }

    #[test]
    fn a_count_loops_only_the_last_keys() {
        let p = baked(
            linear_keys(&[(0.0, 10.0), (5.0, 40.0), (10.0, 70.0)]),
            "loopOut('cycle', 1)",
            (0.0, 40.0),
        );
        close(p.num(3.0, 0, 0.0), 28.0);
        close(p.num(13.0, 0, 0.0), 58.0);
    }

    #[test]
    fn loop_in_repeats_before_the_first_key() {
        let cycle = baked(
            linear_keys(&[(10.0, 10.0), (20.0, 40.0)]),
            "loopIn('cycle')",
            (0.0, 40.0),
        );
        close(cycle.num(3.0, 0, 0.0), 19.0);
        close(cycle.num(15.0, 0, 0.0), 25.0);
        let pingpong = baked(
            linear_keys(&[(10.0, 10.0), (20.0, 40.0)]),
            "loopIn('pingpong')",
            (0.0, 40.0),
        );
        close(pingpong.num(7.0, 0, 0.0), 19.0);
        let offset = baked(
            linear_keys(&[(10.0, 10.0), (20.0, 40.0)]),
            "loopIn('offset')",
            (0.0, 40.0),
        );
        close(offset.num(3.0, 0, 0.0), -11.0);
        let cont = baked(
            linear_keys(&[(10.0, 10.0), (20.0, 40.0)]),
            "loopIn('continue')",
            (0.0, 40.0),
        );
        close(cont.num(5.0, 0, 0.0), -5.0);
    }

    #[test]
    fn a_held_key_holds_in_every_direction() {
        let keys = json!([
            {"t": 0, "s": [0], "h": 1},
            {"t": 10, "s": [100], "h": 1},
            {"t": 20, "s": [50]}
        ]);
        let p = baked(keys, "loopOut('pingpong')", (0.0, 60.0));
        // Backwards from 20: 100 held from 10 to 20 shows as 100 from 20
        // to 30, then 0 from 30 to 40.
        close(p.num(25.0, 0, 0.0), 100.0);
        close(p.num(35.0, 0, 0.0), 0.0);
    }

    #[test]
    fn an_outline_cycles() {
        let shape = |x: f64| json!([{"c": true, "v": [[x, 0], [x, 10], [x + 10.0, 10]], "i": [[0,0],[0,0],[0,0]], "o": [[0,0],[0,0],[0,0]]}]);
        let p = json!({"a": 1, "k": [
            {"t": 0, "s": shape(0.0), "o": {"x": 0, "y": 0}, "i": {"x": 1, "y": 1}},
            {"t": 10, "s": shape(20.0)}
        ], "x": "loopOut('cycle')"});
        let out = bake(&p, None, &read("loopOut('cycle')"), (0.0, 30.0), 10.0).unwrap();
        let path = bez_prop(&out, None);
        close(path.at(15.0).vertices[0][0], 10.0);
    }

    #[test]
    fn a_single_key_stays_as_it_is() {
        let p = json!({"a": 1, "k": [{"t": 0, "s": [5]}], "x": "loopOut('cycle')"});
        assert_eq!(
            bake(&p, None, &read("loopOut('cycle')"), (0.0, 30.0), 10.0),
            None
        );
    }

    #[test]
    fn a_duration_loops_the_last_seconds() {
        // At ten frames a second, half a second is the last key interval.
        let p = baked(
            linear_keys(&[(0.0, 10.0), (5.0, 40.0), (10.0, 70.0)]),
            "loopOutDuration('cycle', 0.5)",
            (0.0, 40.0),
        );
        close(p.num(13.0, 0, 0.0), 58.0);
        close(p.num(19.0, 0, 0.0), 64.0);
        let whole = baked(
            linear_keys(&[(0.0, 10.0), (5.0, 40.0), (10.0, 70.0)]),
            "loopOutDuration('cycle')",
            (0.0, 40.0),
        );
        close(whole.num(13.0, 0, 0.0), 28.0);
    }

    #[test]
    fn a_duration_in_loops_the_first_seconds() {
        let p = baked(
            linear_keys(&[(10.0, 10.0), (15.0, 40.0), (20.0, 70.0)]),
            "loopInDuration('cycle', 0.5)",
            (0.0, 40.0),
        );
        close(p.num(7.0, 0, 0.0), 22.0);
        close(p.num(3.0, 0, 0.0), 28.0);
        let whole = baked(
            linear_keys(&[(10.0, 10.0), (15.0, 40.0), (20.0, 70.0)]),
            "loopInDuration('cycle', 0)",
            (0.0, 40.0),
        );
        close(whole.num(7.0, 0, 0.0), 52.0);
    }

    #[test]
    fn a_duration_between_keys_is_not_whole_segments() {
        let keys = json!({"a": 1, "k": linear_keys(&[(0.0, 10.0), (5.0, 40.0), (10.0, 70.0)])});
        let on = |source: &str| on_keys(&keys, None, &read(source), 10.0);
        assert!(on("loopOutDuration('cycle', 0.5)"));
        assert!(!on("loopOutDuration('cycle', 0.3)"));
        assert!(!on("loopInDuration('pingpong', 0.7)"));
        assert!(
            on("loopInDuration('cycle', 2)"),
            "past the last key: all of them"
        );
        assert!(
            on("loopOutDuration('continue', 0.3)"),
            "continue repeats nothing"
        );
        assert!(on("loopOut('cycle', 1)"));
    }

    #[test]
    fn continue_measures_the_speed_on_a_short_end_segment() {
        // The last segment is shorter than the step the speed is measured
        // over: 0.5 up in 5e-4 frames is 1000 a frame, not the half of it
        // a step reaching into the segment before measures.
        let p = baked(
            linear_keys(&[(0.0, 10.0), (9.9995, 39.9985), (10.0, 40.4985)]),
            "loopOut('continue')",
            (0.0, 11.0),
        );
        assert!(p.num(10.5, 0, 0.0) > 400.0, "{}", p.num(10.5, 0, 0.0));
        let p = baked(
            linear_keys(&[(10.0, 10.0), (10.0005, 10.5), (20.0, 40.0)]),
            "loopIn('continue')",
            (9.0, 40.0),
        );
        assert!(p.num(9.5, 0, 0.0) < -400.0, "{}", p.num(9.5, 0, 0.0));
    }

    #[test]
    fn continue_past_what_a_number_holds_keeps_the_property_s_own_value() {
        let keys = linear_keys(&[(0.0, 10.0), (10.0, 40.0)]);
        for (source, range) in [
            ("loopOut('continue')", (0.0, f64::MAX)),
            ("loopIn('continue')", (-f64::MAX, 40.0)),
        ] {
            let p = json!({"a": 1, "k": keys.clone(), "x": source});
            assert_eq!(bake(&p, None, &read(source), range, 10.0), None, "{source}");
        }
    }

    #[test]
    fn offset_past_what_a_number_holds_keeps_the_property_s_own_value() {
        // Each repeat adds the span's change once more, so the third copy
        // of a change of 1e308 is past f64::MAX either way.
        for (keys, source, range) in [
            (
                linear_keys(&[(0.0, 0.0), (10.0, 1e308)]),
                "loopOut('offset')",
                (0.0, 40.0),
            ),
            (
                linear_keys(&[(10.0, 0.0), (20.0, 1e308)]),
                "loopIn('offset')",
                (-20.0, 20.0),
            ),
        ] {
            let p = json!({"a": 1, "k": keys, "x": source});
            assert_eq!(bake(&p, None, &read(source), range, 10.0), None, "{source}");
        }
    }
}
