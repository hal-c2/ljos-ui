//! Text layers laid out and drawn.
//!
//! The document in force is split into characters, each given its glyph
//! from the composition's table ([`crate::glyphs`]); a paragraph box wraps
//! them at its width; lines are aligned; then every character is moved,
//! turned, scaled and coloured by the animators whose selectors pick it,
//! and drawn as its glyph's outline, filled and stroked. The arithmetic
//! is the one lottie-web's text layers use, so files look as they were
//! made to.

use std::sync::Arc;

use ljos::item::kurbo::{
    self, Affine, BezPath, Cap, Join, ParamCurve, ParamCurveArclen, ParamCurveDeriv, PathSeg,
    Point, Vec2,
};
use ljos::item::{Brush, FillRule, Rgba, ShapeStyle};

use crate::anim::bezier_ease;
use crate::glyphs::{Face, Glyph};
use crate::model::{Composition, Layer};
use crate::render::Op;
use crate::text::{Animator, Document, Selector, TextLayer, TextPath};

/// How much smaller than a capital a small capital is.
const SMALL_CAPS: f64 = 0.7;

/// Whether a character ends a line.
pub fn is_break(c: &str) -> bool {
    matches!(c, "\r" | "\n" | "\u{3}" | "\r\n")
}

/// `text` split into the characters a text layer places one by one: a
/// code point with the marks, joiners and selectors that hang on it, and
/// `\r\n` as one line break.
pub fn clusters(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut join_next = false;
    for c in text.chars() {
        let attaches = join_next
            || matches!(c,
                '\u{200d}'
                | '\u{fe00}'..='\u{fe0f}'
                | '\u{300}'..='\u{36f}'
                | '\u{1ab0}'..='\u{1aff}'
                | '\u{20d0}'..='\u{20ff}'
                | '\u{1f3fb}'..='\u{1f3ff}'
                | '\u{e0020}'..='\u{e007f}'
                | '\u{900}'..='\u{903}'
                | '\u{93a}'..='\u{94f}'
                | '\u{951}'..='\u{957}'
                | '\u{962}'..='\u{963}')
            || (c == '\n' && out.last().is_some_and(|l| l == "\r"));
        join_next = c == '\u{200d}';
        match out.last_mut() {
            Some(last) if attaches => last.push(c),
            _ => out.push(c.to_string()),
        }
    }
    out
}

/// One character as laid out.
#[derive(Clone, Debug)]
struct Letter<'a> {
    glyph: Option<&'a Glyph>,
    /// Its size in pixels: the document's, or less for a small capital.
    size: f64,
    advance: f64,
    /// A line break, drawn as nothing; `soft` when wrapping made it.
    brk: bool,
    soft: bool,
    space: bool,
    line: usize,
    /// Width of the group its anchor is the middle of, and of the
    /// letters before it in that group.
    group: f64,
    before: f64,
    /// Width of the space or break that ends its group.
    extra: f64,
    /// Which group it is in, counted from the first.
    ind: usize,
}

impl<'a> Letter<'a> {
    fn line_break(soft: bool) -> Self {
        Letter {
            glyph: None,
            size: 0.0,
            advance: 0.0,
            brk: true,
            soft,
            space: false,
            line: 0,
            group: 0.0,
            before: 0.0,
            extra: 0.0,
            ind: 0,
        }
    }
}

/// A document's characters placed in lines, before animators.
struct Lines<'a> {
    letters: Vec<Letter<'a>>,
    widths: Vec<f64>,
    /// The width lines are aligned in: the box's, or the widest line's.
    box_width: f64,
    /// Where an aligned line starts, beside its own share.
    justify_offset: f64,
    tracking: f64,
    /// Distance from one baseline to the next.
    line_step: f64,
    ascent: f64,
}

fn letters<'a>(doc: &Document, face: Option<&'a Face>) -> Vec<Letter<'a>> {
    let mut out = Vec::new();
    for c in clusters(&doc.text) {
        if is_break(&c) {
            out.push(Letter::line_break(false));
            continue;
        }
        let (shown, size) = match doc.caps {
            0 => (c, doc.size),
            1 => (c.to_uppercase(), doc.size),
            _ => {
                let upper = c.to_uppercase();
                let size = if upper == c {
                    doc.size
                } else {
                    doc.size * SMALL_CAPS
                };
                (upper, size)
            }
        };
        let glyph = face.and_then(|f| f.glyphs.get(&shown));
        out.push(Letter {
            glyph,
            size,
            advance: glyph.map_or(0.0, |g| g.advance * size / 100.0),
            brk: false,
            soft: false,
            space: shown == " " || shown == "\u{a0}",
            line: 0,
            group: 0.0,
            before: 0.0,
            extra: 0.0,
            ind: 0,
        });
    }
    out
}

/// Breaks lines that pass the box's width, at the last space before the
/// letter that passes it, else before that letter.
fn wrap(letters: &mut Vec<Letter<'_>>, width: f64, tracking: f64) {
    let mut line = 0.0;
    let mut last_space: Option<usize> = None;
    let mut i = 0;
    while i < letters.len() {
        let l = &letters[i];
        if l.space {
            last_space = Some(i);
        } else if l.brk {
            line = 0.0;
            last_space = None;
        }
        // A letter alone on its line stays there, however wide.
        if !l.brk && !l.space && line > 0.0 && line + l.advance > width {
            match last_space {
                Some(s) => {
                    letters[s] = Letter::line_break(true);
                    i = s;
                }
                None => letters.insert(i, Letter::line_break(true)),
            }
            last_space = None;
            line = 0.0;
        } else if !l.brk {
            line += l.advance + tracking;
        }
        i += 1;
    }
}

/// The widths of lines: each letter's advance and the tracking between
/// letters, trailing spaces left out.
fn line_widths(letters: &mut [Letter<'_>], tracking: f64) -> Vec<f64> {
    let mut widths = Vec::new();
    let (mut width, mut spaces, mut line) = (-tracking, 0.0, 0);
    for l in letters.iter_mut() {
        if l.brk {
            widths.push(width);
            width = -tracking;
            spaces = 0.0;
            line += 1;
            l.line = line;
            continue;
        }
        l.line = line;
        if l.space {
            spaces += l.advance + tracking;
        } else {
            width += l.advance + tracking + spaces;
            spaces = 0.0;
        }
    }
    widths.push(width);
    widths
}

/// Gives each letter the group its anchor is the middle of: itself, its
/// word or its line (`m.g` 1, 2, 3). The whole text (4) is grouped by
/// line here: on a path its lines are the groups, and off one [`draw`]
/// takes the block's middle instead.
fn group(letters: &mut [Letter<'_>], grouping: u8) {
    let grouping = if grouping == 4 { 3 } else { grouping };
    if grouping != 2 && grouping != 3 {
        for (i, l) in letters.iter_mut().enumerate() {
            (l.group, l.before, l.extra, l.ind) = (l.advance, 0.0, 0.0, i);
        }
        return;
    }
    let len = letters.len();
    let mut start = 0;
    let mut ind = 0;
    let mut width = 0.0;
    for i in 0..len {
        let l = &letters[i];
        let ends = l.brk || (grouping == 2 && l.space);
        if !ends {
            width += l.advance;
        }
        if ends || i == len - 1 {
            let extra = if ends { l.advance } else { 0.0 };
            let mut before = 0.0;
            for g in &mut letters[start..=i] {
                g.group = width;
                g.before = before;
                g.extra = extra;
                g.ind = ind;
                before += g.advance;
            }
            ind += 1;
            start = i + 1;
            width = 0.0;
        }
    }
}

fn lines<'a>(doc: &Document, face: Option<&'a Face>, ascent: f64, grouping: u8) -> Lines<'a> {
    let tracking = doc.tracking / 1000.0 * doc.size;
    let mut letters = letters(doc, face);
    if let Some([w, _]) = doc.box_size {
        wrap(&mut letters, w, tracking);
    }
    let widths = line_widths(&mut letters, tracking);
    group(&mut letters, grouping);
    let widest = widths.iter().copied().fold(0.0, f64::max);
    let (box_width, justify_offset) = match doc.box_size {
        Some([w, _]) => (w, 0.0),
        None => match doc.justify {
            1 | 4 => (widest, -widest),
            2 | 5 => (widest, -widest / 2.0),
            _ => (widest, 0.0),
        },
    };
    Lines {
        letters,
        widths,
        box_width,
        justify_offset,
        tracking,
        line_step: if doc.line_height != 0.0 {
            doc.line_height
        } else {
            doc.size * 1.2
        },
        ascent: ascent * doc.size / 100.0,
    }
}

/// Which share of the box line `line` takes from the start: 0 at the
/// start, 1 at the end, 0.5 in the middle; with the space each of its
/// word gaps gets when it is stretched to the box.
fn alignment(doc: &Document, lines: &Lines<'_>, line: usize) -> (f64, f64) {
    // Justified text: lines a wrap ended fill the box; the last of a
    // paragraph is aligned as the mode says.
    let wrapped = lines
        .letters
        .iter()
        .any(|l| l.brk && l.soft && l.line == line + 1);
    let last: f64 = match doc.justify {
        3 => 0.0,
        4 => 1.0,
        5 => 0.5,
        6 => -1.0,
        1 => return (1.0, 0.0),
        2 => return (0.5, 0.0),
        _ => return (0.0, 0.0),
    };
    if doc.box_size.is_none() {
        return (last.max(0.0), 0.0);
    }
    if !wrapped && last >= 0.0 {
        return (last, 0.0);
    }
    let gaps = lines
        .letters
        .iter()
        .filter(|l| l.space && l.line == line)
        .count();
    let free = lines.box_width - lines.widths.get(line).copied().unwrap_or(0.0);
    if gaps == 0 || free <= 0.0 {
        return (0.0, 0.0);
    }
    (0.0, free / gaps as f64)
}

/// For each way of counting (characters, characters but spaces, words,
/// lines), every letter's index and how many there are.
fn indices(letters: &[Letter<'_>]) -> [(Vec<f64>, f64); 4] {
    std::array::from_fn(|k| {
        let based = k as u8 + 1;
        let len = letters.len();
        let mut out = vec![0.0; len];
        let mut n = 0.0;
        for (i, l) in letters.iter().enumerate() {
            out[i] = n;
            let counted = match based {
                1 => !l.brk,
                2 => !l.brk && !l.space,
                3 => l.brk || l.space || i == len - 1,
                _ => l.brk || i == len - 1,
            };
            if counted {
                n += 1.0;
            }
        }
        (out, n)
    })
}

/// The share of selector `s` at index `ind` of `total`, eased and
/// scaled by its amount.
fn share(s: &Selector, t: f64, ind: f64, total: f64) -> f64 {
    let divisor = if s.units == 2 {
        1.0
    } else if total > 0.0 {
        100.0 / total
    } else {
        1.0
    };
    let o = s.offset.num(t, 0, 0.0) / divisor;
    let (mut a, mut b) = (
        s.start.num(t, 0, 0.0) / divisor + o,
        s.end.num(t, 0, 100.0) / divisor + o,
    );
    if a > b {
        std::mem::swap(&mut a, &mut b);
    }
    let ramp = || ((0.5 / (b - a)) + (ind - a) / (b - a)).clamp(0.0, 1.0);
    let mult = match s.shape {
        2 if a == b => f64::from(u8::from(ind >= b)),
        2 => ramp(),
        3 if a == b => f64::from(u8::from(ind < b)),
        3 => 1.0 - ramp(),
        4 if a == b => 0.0,
        4 => {
            let m = ramp();
            if m < 0.5 {
                2.0 * m
            } else {
                1.0 - 2.0 * (m - 0.5)
            }
        }
        5 if a == b => 0.0,
        5 => {
            let tot = b - a;
            let i = (ind + 0.5 - a).max(0.0).min(tot);
            let x = -tot / 2.0 + i;
            let r = tot / 2.0;
            (1.0 - x * x / (r * r)).max(0.0).sqrt()
        }
        6 if a == b => 0.0,
        6 => {
            let i = (ind + 0.5 - a).max(0.0).min(b - a);
            (1.0 + (std::f64::consts::PI + std::f64::consts::TAU * i / (b - a)).cos()) / 2.0
        }
        _ => {
            if ind >= a.floor() {
                if ind - a < 0.0 {
                    (b.min(1.0) - (a - ind)).clamp(0.0, 1.0)
                } else {
                    (b - ind).clamp(0.0, 1.0)
                }
            } else {
                0.0
            }
        }
    };
    let (ne, xe) = (s.ease_low.num(t, 0, 0.0), s.ease_high.num(t, 0, 0.0));
    let mut mult = if ne == 0.0 && xe == 0.0 {
        mult
    } else {
        let (x1, y1) = if ne > 0.0 {
            (ne / 100.0, 0.0)
        } else {
            (0.0, -ne / 100.0)
        };
        let (x2, y2) = if xe > 0.0 {
            (1.0 - xe / 100.0, 1.0)
        } else {
            (1.0, 1.0 + xe / 100.0)
        };
        bezier_ease(x1, y1, x2, y2, mult)
    };
    let smooth = s.smoothness.num(t, 0, 100.0);
    if smooth != 100.0 {
        let smoothness = (smooth / 100.0).max(1e-8);
        let threshold = 0.5 - smoothness * 0.5;
        mult = if mult < threshold {
            0.0
        } else {
            ((mult - threshold) / smoothness).min(1.0)
        };
    }
    mult * s.amount.num(t, 0, 100.0) / 100.0
}

/// A stable shuffle of `0..n`, for selectors that pick letters in a
/// random order: the same order every frame and every run.
fn shuffled(n: usize, seed: u64) -> Vec<f64> {
    let mut order: Vec<f64> = (0..n).map(|i| i as f64).collect();
    let mut state = seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1;
    for i in (1..n).rev() {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        let j = (state % (i as u64 + 1)) as usize;
        order.swap(i, j);
    }
    order
}

/// How much each animator applies to each letter.
fn shares(text: &TextLayer, t: f64, letters: &[Letter<'_>]) -> Vec<Vec<f64>> {
    let counts = indices(letters);
    text.animators
        .iter()
        .enumerate()
        .map(|(k, animator)| {
            let mut out = vec![0.0; letters.len()];
            for (j, s) in animator.selectors.iter().enumerate() {
                let (index, total) = &counts[usize::from(s.based_on.clamp(1, 4)) - 1];
                let order = s
                    .randomize
                    .then(|| shuffled(*total as usize, (k * 31 + j) as u64 + 1));
                for (i, m) in out.iter_mut().enumerate() {
                    let mut ind = index[i];
                    if let Some(order) = &order {
                        ind = order.get(ind as usize).copied().unwrap_or(ind);
                    }
                    let v = share(s, t, ind, *total);
                    *m = if j == 0 {
                        v
                    } else {
                        match s.mode {
                            2 => *m - v,
                            3 => *m * v,
                            4 => m.min(v),
                            5 => m.max(v),
                            6 => (*m - v).abs(),
                            _ => *m + v,
                        }
                        .clamp(-1.0, 1.0)
                    };
                }
            }
            out
        })
        .collect()
}

/// What the animators make of one letter.
struct Look {
    /// Moves the letter's glyph, sized, to where it is drawn in the layer.
    matrix: Affine,
    opacity: f64,
    fill: Option<[f64; 4]>,
    stroke: Option<[f64; 4]>,
    stroke_width: f64,
}

fn num(p: &Option<crate::model::Prop>, t: f64, c: usize, or: f64) -> Option<f64> {
    p.as_ref().map(|p| p.num(t, c, or))
}

/// The turns, scales and slants of the animators, in the order they apply:
/// anchors, then scales, then each animator's skew and turns.
fn shape_animators(animators: &[Animator], mults: &[f64], t: f64, mut m: Affine) -> Affine {
    for (a, mult) in animators.iter().zip(mults) {
        if let Some(p) = &a.props.anchor {
            let v = p.at(t);
            let c = |k: usize| v.get(k).copied().unwrap_or(0.0) * mult;
            m = Affine::translate((-c(0), -c(1))) * m;
        }
    }
    for (a, mult) in animators.iter().zip(mults) {
        if let Some(p) = &a.props.scale {
            let sx = p.num(t, 0, 100.0) / 100.0;
            let sy = p.num(t, 1, sx * 100.0) / 100.0;
            m = Affine::scale_non_uniform(1.0 + (sx - 1.0) * mult, 1.0 + (sy - 1.0) * mult) * m;
        }
    }
    for (a, mult) in animators.iter().zip(mults) {
        let p = &a.props;
        if let Some(skew) = num(&p.skew, t, 0, 0.0) {
            // As a layer's skew: turned by the axis, slanted, turned back.
            let axis = num(&p.skew_axis, t, 0, 0.0).unwrap_or(0.0) * mult;
            let axis = axis.to_radians();
            m = Affine::rotate(-axis)
                * Affine::skew((-(skew * mult).to_radians()).tan(), 0.0)
                * Affine::rotate(axis)
                * m;
        }
        if let Some(r) = num(&p.rotation, t, 0, 0.0) {
            m = Affine::rotate((r * mult).to_radians()) * m;
        }
        // Turns about y and x, seen flat: the letter narrows.
        if let Some(r) = num(&p.rotation_y, t, 0, 0.0) {
            m = Affine::scale_non_uniform((r * mult).to_radians().cos(), 1.0) * m;
        }
        if let Some(r) = num(&p.rotation_x, t, 0, 0.0) {
            m = Affine::scale_non_uniform(1.0, (r * mult).to_radians().cos()) * m;
        }
    }
    m
}

/// The paint of a letter: the document's colours, opacity and stroke
/// width as the animators change them.
fn paint(doc: &Document, animators: &[Animator], mults: &[f64], t: f64) -> Look {
    let mut opacity = 1.0;
    let mut fill = doc.fill;
    let mut stroke = doc.stroke;
    let mut width = doc.stroke_width;
    for (a, mult) in animators.iter().zip(mults) {
        let p = &a.props;
        if let Some(o) = num(&p.opacity, t, 0, 100.0) {
            opacity += (o / 100.0 * mult - opacity) * mult;
        }
        if let (Some(c), Some(fill)) = (&p.fill_color, fill.as_mut()) {
            lerp(fill, &c.at(t), *mult);
        }
        if let Some(fill) = fill.as_mut() {
            let hsv = |p: &Option<crate::model::Prop>| num(p, t, 0, 0.0).map(|v| v * mult);
            if let Some(h) = hsv(&p.fill_hue) {
                shift_hsv(fill, 0, h / 360.0);
            }
            if let Some(s) = hsv(&p.fill_saturation) {
                shift_hsv(fill, 1, s / 100.0);
            }
            if let Some(b) = hsv(&p.fill_brightness) {
                shift_hsv(fill, 2, b / 100.0);
            }
            if let Some(o) = num(&p.fill_opacity, t, 0, 100.0) {
                fill[3] *= 1.0 + (o / 100.0 - 1.0) * mult;
            }
        }
        if let (Some(c), Some(stroke)) = (&p.stroke_color, stroke.as_mut()) {
            lerp(stroke, &c.at(t), *mult);
        }
        if let (Some(o), Some(stroke)) = (num(&p.stroke_opacity, t, 0, 100.0), stroke.as_mut()) {
            stroke[3] *= 1.0 + (o / 100.0 - 1.0) * mult;
        }
        if let Some(w) = num(&p.stroke_width, t, 0, 0.0) {
            width += w * mult;
        }
    }
    Look {
        matrix: Affine::IDENTITY,
        opacity,
        fill,
        stroke,
        stroke_width: width.max(0.0),
    }
}

/// Moves `c`'s red, green and blue towards `to`'s by `mult`; its alpha
/// stays, as lottie-web's animators colour letters by red, green and blue.
fn lerp(c: &mut [f64; 4], to: &[f64], mult: f64) {
    let scale = crate::text::colour_scale(to);
    for (k, v) in c.iter_mut().take(3).enumerate() {
        let target = to.get(k).copied().unwrap_or(*v) / scale;
        *v += (target - *v) * mult;
    }
}

/// Moves one of hue, saturation and value (0, 1, 2) of `c` by `by`: hue
/// around the wheel, the others within 0 to 1.
fn shift_hsv(c: &mut [f64; 4], which: usize, by: f64) {
    let [r, g, b, _] = *c;
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let d = max - min;
    let mut h = if d == 0.0 {
        0.0
    } else if max == r {
        ((g - b) / d).rem_euclid(6.0) / 6.0
    } else if max == g {
        ((b - r) / d + 2.0) / 6.0
    } else {
        ((r - g) / d + 4.0) / 6.0
    };
    let mut s = if max == 0.0 { 0.0 } else { d / max };
    let mut v = max;
    match which {
        0 => h = (h + by).rem_euclid(1.0),
        1 => s = (s + by).clamp(0.0, 1.0),
        _ => v = (v + by).clamp(0.0, 1.0),
    }
    let i = (h * 6.0).floor();
    let f = h * 6.0 - i;
    let (p, q, u) = (v * (1.0 - s), v * (1.0 - f * s), v * (1.0 - (1.0 - f) * s));
    let (r, g, b) = match i as i64 % 6 {
        0 => (v, u, p),
        1 => (q, v, p),
        2 => (p, v, u),
        3 => (p, q, v),
        4 => (u, p, v),
        _ => (v, p, q),
    };
    c[0] = r;
    c[1] = g;
    c[2] = b;
}

/// A path's segments and where along it each starts, for placing letters
/// on it.
struct Track {
    segments: Vec<(f64, PathSeg)>,
    length: f64,
    /// A closed path goes round again past its end.
    closed: bool,
}

impl Track {
    fn new(path: &BezPath, closed: bool) -> Self {
        let mut segments = Vec::new();
        let mut length = 0.0;
        for seg in path.segments() {
            let l = seg.arclen(1e-3);
            segments.push((length, seg));
            length += l;
        }
        Track {
            segments,
            length,
            closed,
        }
    }

    /// The point `d` along the track and the direction there: round again
    /// on a closed track, and past an open one's end along the end's
    /// tangent.
    fn at(&self, d: f64) -> Option<(Point, Vec2)> {
        let d = if self.closed && self.length > 0.0 {
            d.rem_euclid(self.length)
        } else {
            d
        };
        let i = self
            .segments
            .partition_point(|(start, _)| *start <= d)
            .saturating_sub(1);
        let (start, seg) = self.segments.get(i)?;
        let len = seg.arclen(1e-3);
        let local = d - start;
        let (u, beyond) = if local < 0.0 {
            (0.0, local)
        } else if local > len && i + 1 == self.segments.len() {
            (1.0, local - len)
        } else {
            (seg.inv_arclen(local.min(len), 1e-3), 0.0)
        };
        let tangent = match seg {
            PathSeg::Line(l) => l.deriv().eval(u).to_vec2(),
            PathSeg::Quad(q) => q.deriv().eval(u).to_vec2(),
            PathSeg::Cubic(c) => c.deriv().eval(u).to_vec2(),
        };
        let tangent = if tangent.hypot() > 1e-9 {
            tangent.normalize()
        } else {
            let chord = seg.end() - seg.start();
            if chord.hypot() > 1e-9 {
                chord.normalize()
            } else {
                Vec2::new(1.0, 0.0)
            }
        };
        Some((seg.eval(u) + tangent * beyond, tangent))
    }
}

fn path_track(path: &TextPath, t: f64) -> Track {
    let shape = path.shape.at(t);
    let mut p = crate::render::bez_path(&shape);
    if path.reversed.num(t, 0, 0.0) != 0.0 {
        p = p.reverse_subpaths();
    }
    Track::new(&p, shape.closed)
}

/// Draws a glyph that is a composition of its own: the layer, through a
/// matrix (glyph at size 100 to frame), at an opacity.
pub type DrawGlyph<'a> = dyn FnMut(&Layer, Affine, f64, &mut Vec<Op>) + 'a;

/// Draws a text layer at time `t` (its composition's), through `m` (layer
/// to frame) at opacity `alpha`.
pub fn draw(
    comp: &Composition,
    text: &TextLayer,
    t: f64,
    m: Affine,
    alpha: f64,
    glyph: &mut DrawGlyph<'_>,
    out: &mut Vec<Op>,
) {
    let Some(doc) = text.document(t) else {
        return;
    };
    let font = comp.text.font(&doc.font);
    let face = font.and_then(|f| comp.text.face(f));
    let ascent = font.and_then(|f| f.ascent).unwrap_or(75.0);
    let lines = lines(doc, face, ascent, text.grouping);
    let mults = shares(text, t, &lines.letters);
    let align = text.alignment.at(t);
    let align = |k: usize| align.get(k).copied().unwrap_or(0.0);
    // How far a group's middle sits below its baseline, for `m.a`.
    let y_off = doc.size * 1.2 * 0.714;
    let track = text.path.as_ref().map(|p| (p, path_track(p, t)));
    let animators = &text.animators;
    let tracking_by = |i: usize| -> f64 {
        animators
            .iter()
            .enumerate()
            .filter_map(|(k, a)| num(&a.props.tracking, t, 0, 0.0).map(|v| v * mults[k][i]))
            .sum()
    };
    // What animated tracking adds to each line, which centred and right
    // aligned lines give back to stay in place.
    let mut line_tracking = vec![0.0; lines.widths.len()];
    if matches!(doc.justify, 1 | 2) {
        let share = if doc.justify == 2 { -0.5 } else { -1.0 };
        for (i, l) in lines.letters.iter().enumerate() {
            if !l.brk
                && let Some(v) = line_tracking.get_mut(l.line)
            {
                *v += tracking_by(i) * share;
            }
        }
    }
    // Where each line starts, and the room each of its word gaps gets.
    let starts: Vec<(f64, f64)> = (0..lines.widths.len())
        .map(|line| {
            let (share, spread) = alignment(doc, &lines, line);
            let width = lines.widths[line];
            let start = match doc.justify {
                1 | 2 => {
                    let mult = if doc.justify == 2 { 0.5 } else { 1.0 };
                    line_tracking[line] + lines.justify_offset + (lines.box_width - width) * mult
                }
                _ if doc.box_size.is_some() => (lines.box_width - width) * share,
                _ => {
                    lines.justify_offset * if share > 0.0 { 1.0 } else { 0.0 }
                        + (lines.box_width - width) * share
                }
            };
            (start, spread)
        })
        .collect();
    // Grouped as a whole (`m.g` 4), every letter turns and scales about
    // the block's middle: across from its leftmost line start to its
    // rightmost line end, down halfway from the first baseline to the
    // last. One line is grouped as its line is.
    let block = (text.grouping == 4).then(|| {
        let (mut left, mut right) = (f64::INFINITY, f64::NEG_INFINITY);
        for (line, (start, gap)) in starts.iter().enumerate() {
            let gaps = lines
                .letters
                .iter()
                .filter(|l| l.space && l.line == line)
                .count() as f64;
            left = left.min(*start);
            right = right.max(start + lines.widths[line] + gap * gaps);
        }
        let last = lines.letters.last().map_or(0, |l| l.line) as f64;
        (
            Vec2::new((left + right) / 2.0, last * lines.line_step / 2.0),
            (right - left).max(0.0),
        )
    });
    let (mut x, mut y) = (0.0, 0.0);
    let mut line = usize::MAX;
    let mut gap = 0.0;
    let mut start = 0.0;
    // On a path, how far along it the current group's middle is, as
    // lottie-web walks it: each line from the first margin, each group
    // half its width past the last one's end, tracking once per group.
    let along_start = track
        .as_ref()
        .map_or(0.0, |(p, _)| p.first_margin.num(t, 0, 0.0));
    let mut along = along_start;
    let mut ind = usize::MAX;
    let mut extra = 0.0;
    for (i, l) in lines.letters.iter().enumerate() {
        if l.brk {
            x = 0.0;
            y += lines.line_step;
            along = along_start;
            extra = 0.0;
            continue;
        }
        if l.line != line {
            line = l.line;
            if let Some((_, track)) = &track {
                let width = lines.widths.get(line).copied().unwrap_or(0.0);
                along += match doc.justify {
                    1 => track.length - width,
                    2 => (track.length - width) / 2.0,
                    _ => 0.0,
                };
            }
            (start, gap) = starts.get(line).copied().unwrap_or((0.0, 0.0));
        }
        let mult: Vec<f64> = mults.iter().map(|m| m[i]).collect();
        // Animated tracking moves the letters after this one; off a path
        // this one too, unless it starts its line.
        let tracked = if x != 0.0 || doc.justify != 0 {
            tracking_by(i)
        } else {
            0.0
        };
        if track.is_none() {
            x += tracked;
        }
        let at = Vec2::new(x + start + gap * space_count(&lines, i), y);
        // The letter's anchor, from its origin, and the width `m.a` is a
        // share of.
        let (centre, group_width) = match (block, &track) {
            (Some((middle, width)), None) => (middle - at, width),
            _ => (Vec2::new(l.group / 2.0 - l.before, 0.0), l.group),
        };
        let mut look = paint(doc, animators, &mult, t);
        let mut matrix = Affine::translate(-centre);
        matrix =
            Affine::translate((-align(0) * group_width * 0.005, -align(1) * y_off * 0.01)) * matrix;
        matrix = shape_animators(animators, &mult, t, matrix);
        let mut moved = Vec2::ZERO;
        for (a, mult) in animators.iter().zip(&mult) {
            if let Some(p) = &a.props.position {
                moved += Vec2::new(p.num(t, 0, 0.0), p.num(t, 1, 0.0)) * *mult;
            }
        }
        match &track {
            Some((path, track)) => {
                if l.ind != ind {
                    along += extra + l.group / 2.0;
                    (ind, extra) = (l.ind, l.extra);
                }
                // Animated anchors move along the path as positions do.
                let mut offset = moved.x;
                for (a, mult) in animators.iter().zip(&mult) {
                    if let Some(p) = &a.props.anchor {
                        offset += p.num(t, 0, 0.0) * *mult;
                    }
                }
                let at_along =
                    if path.force_alignment.num(t, 0, 0.0) != 0.0 && lines.widths.len() == 1 {
                        let first = path.first_margin.num(t, 0, 0.0);
                        let last = path.last_margin.num(t, 0, 0.0);
                        let visible: Vec<&Letter<'_>> =
                            lines.letters.iter().filter(|l| !l.brk).collect();
                        let n = visible.len();
                        let (a0, an) = (
                            visible.first().map_or(0.0, |l| l.group),
                            visible.last().map_or(0.0, |l| l.group),
                        );
                        let k = lines.letters[..i].iter().filter(|l| !l.brk).count();
                        let room = track.length - first - last - a0 / 2.0 - an / 2.0;
                        first
                            + a0 / 2.0
                            + if n > 1 {
                                room * k as f64 / (n - 1) as f64
                            } else {
                                0.0
                            }
                    } else {
                        along
                    };
                // That is the group's middle: the letter's own place in it
                // is the shift by `centre` its matrix starts with.
                if lines
                    .letters
                    .get(i + 1)
                    .is_some_and(|n| n.ind != l.ind && !n.brk)
                {
                    along += l.group / 2.0 + lines.tracking;
                }
                if doc.justify != 0 {
                    along += tracked;
                }
                let along = at_along + align(0) * l.group * 0.005 + offset;
                let Some((at, tangent)) = track.at(along) else {
                    continue;
                };
                matrix = Affine::translate((0.0, moved.y)) * matrix;
                matrix = Affine::translate((0.0, -doc.baseline_shift)) * matrix;
                matrix = Affine::translate((0.0, align(1) * y_off * 0.01 + y)) * matrix;
                if path.perpendicular.num(t, 0, 0.0) != 0.0 {
                    matrix = Affine::rotate(tangent.atan2()) * matrix;
                }
                matrix = Affine::translate(at.to_vec2()) * matrix;
            }
            None => {
                matrix = Affine::translate(moved) * matrix;
                matrix = Affine::translate(at) * matrix;
                if let Some([px, py]) = doc.box_position {
                    matrix = Affine::translate((px, py + lines.ascent)) * matrix;
                }
                matrix = Affine::translate((0.0, -doc.baseline_shift)) * matrix;
                matrix = Affine::translate(centre) * matrix;
                matrix =
                    Affine::translate((align(0) * group_width * 0.005, align(1) * y_off * 0.01))
                        * matrix;
            }
        }
        x += l.advance + lines.tracking;
        look.matrix = m * matrix;
        letter(l, &look, doc, alpha, glyph, out);
    }
}

/// How many word gaps of its line come before letter `i`.
fn space_count(lines: &Lines<'_>, i: usize) -> f64 {
    let line = lines.letters[i].line;
    lines.letters[..i]
        .iter()
        .filter(|l| l.space && l.line == line)
        .count() as f64
}

fn rgba(c: [f64; 4], alpha: f64) -> Brush {
    Brush::Solid(Rgba::from_straight(
        c[0] as f32,
        c[1] as f32,
        c[2] as f32,
        (c[3] * alpha) as f32,
    ))
}

/// Draws one letter's glyph: its fill, and its stroke over or under it;
/// or the composition it is, in that composition's own colours.
fn letter(
    l: &Letter<'_>,
    look: &Look,
    doc: &Document,
    alpha: f64,
    draw_glyph: &mut DrawGlyph<'_>,
    out: &mut Vec<Op>,
) {
    let Some(glyph) = l.glyph else {
        return;
    };
    let alpha = alpha * look.opacity.clamp(0.0, 1.0);
    if alpha <= 0.0 {
        return;
    }
    if let Some(layer) = &glyph.layer {
        draw_glyph(
            layer,
            look.matrix * Affine::scale(l.size / 100.0),
            alpha,
            out,
        );
        return;
    }
    if glyph.path.is_empty() {
        return;
    }
    let mut path = (*glyph.path).clone();
    path.apply_affine(look.matrix * Affine::scale(l.size / 100.0));
    let path = Arc::new(path);
    let fill = look.fill.map(|c| Op {
        path: path.clone(),
        style: ShapeStyle::Fill(FillRule::NonZero),
        brush: rgba(c, alpha),
        groups: Vec::new(),
    });
    let width = look.stroke_width * look.matrix.determinant().abs().sqrt();
    let stroke = look.stroke.filter(|_| width > 0.0).map(|c| Op {
        path: path.clone(),
        style: ShapeStyle::Stroke(Arc::new(
            kurbo::Stroke::new(width)
                .with_join(match doc.line_join {
                    1 => Join::Miter,
                    3 => Join::Bevel,
                    _ => Join::Round,
                })
                .with_miter_limit(4.0)
                .with_caps(Cap::Butt),
        )),
        brush: rgba(c, alpha),
        groups: Vec::new(),
    });
    let (under, over) = if doc.stroke_over_fill {
        (fill, stroke)
    } else {
        (stroke, fill)
    };
    out.extend(under);
    out.extend(over);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn marks_and_joiners_stay_with_their_letter() {
        assert_eq!(clusters("ab"), ["a", "b"]);
        assert_eq!(clusters("e\u{301}x"), ["e\u{301}", "x"]);
        assert_eq!(clusters("a\r\nb"), ["a", "\r\n", "b"]);
        assert_eq!(
            clusters("\u{1f468}\u{200d}\u{1f469}!"),
            ["\u{1f468}\u{200d}\u{1f469}", "!"]
        );
    }

    #[test]
    fn hue_turns_and_value_dims() {
        let mut c = [1.0, 0.0, 0.0, 1.0];
        shift_hsv(&mut c, 0, 1.0 / 3.0);
        assert!((c[1] - 1.0).abs() < 1e-9 && c[0].abs() < 1e-9, "{c:?}");
        shift_hsv(&mut c, 2, -0.5);
        assert!((c[1] - 0.5).abs() < 1e-9, "{c:?}");
    }

    /// No animators, each letter grouped alone, aligned at its middle.
    const PLAIN: &str = r#""a":[],"m":{"g":1,"a":{"k":[0,0]}}"#;

    /// A file whose one glyph, `a`, is a 10 by 10 square standing on the
    /// baseline, and whose layer shows `text` with `t` (the text data
    /// beside the document), `masks`, and `more`: its animators (`a`) and
    /// how they group letters (`m`).
    fn text_file(
        text: &str,
        t: &str,
        masks: &str,
        assets: &str,
        glyph_b: &str,
        more: &str,
    ) -> String {
        let square = r#"{"ty":"gr","it":[{"ty":"sh","ks":{"a":0,"k":{"c":true,
            "v":[[0,-10],[10,-10],[10,0],[0,0]],"i":[[0,0],[0,0],[0,0],[0,0]],
            "o":[[0,0],[0,0],[0,0],[0,0]]}}}]}"#;
        format!(
            r#"{{"fr":10,"ip":0,"op":10,"w":200,"h":200,"assets":[{assets}],
            "fonts":{{"list":[{{"fName":"F","fFamily":"F","fStyle":"R","ascent":75}}]}},
            "chars":[{{"ch":"a","fFamily":"F","style":"R","size":100,"w":10,
                "data":{{"shapes":[{square}]}}}}{glyph_b}],
            "layers":[{{"ty":5,"ip":0,"op":10,"st":0,"ks":{{}},"masksProperties":[{masks}],
                "t":{{"d":{{"k":[{{"t":0,"s":{{"t":"{text}","f":"F","s":100,"j":0,
                    "fc":[1,0,0]}}}}]}},{more},{t}}}}}]}}"#
        )
    }

    fn bounds(ops: &[Op]) -> kurbo::Rect {
        use kurbo::Shape as _;
        ops.iter()
            .map(|o| o.path.bounding_box())
            .reduce(|a, b| a.union(b))
            .expect("something is drawn")
    }

    #[test]
    fn text_on_a_closed_path_goes_round_again() {
        // A square of side 100 is 400 round: a letter whose middle is 455
        // along stands 55 along its top edge. The mask is the text's path
        // only (mode None), so it cuts nothing away.
        let mask = r#"{"mode":"n","pt":{"a":0,"k":{"c":true,"v":[[0,0],[100,0],[100,100],[0,100]],
            "i":[[0,0],[0,0],[0,0],[0,0]],"o":[[0,0],[0,0],[0,0],[0,0]]}}}"#;
        let json = text_file("a", r#""p":{"m":0,"f":{"k":450}}"#, mask, "", "", PLAIN);
        let c = crate::model::parse(json.as_bytes()).unwrap();
        let b = bounds(&crate::render::render(&c, 0.0, Affine::IDENTITY));
        assert!(
            (b.x0 - 50.0).abs() < 1e-6 && (b.y1 - 0.0).abs() < 1e-6,
            "{b:?}"
        );
    }

    #[test]
    fn a_glyph_that_is_a_composition_draws_it() {
        // `b` is a precomp of a 10 by 10 green solid, moved up by its own
        // transform so it stands on the baseline, at size 100 drawn 1:1.
        let assets = r##"{"id":"g","layers":[{"ty":1,"sc":"#00ff00","sw":10,"sh":10,
            "ip":0,"op":10,"st":0,"ks":{}}]}"##;
        let b = r#",{"ch":"b","fFamily":"F","style":"R","size":100,"w":10,"t":1,
            "data":{"refId":"g","ip":0,"op":99999,"st":0,"sr":1,
                "ks":{"p":{"k":[0,-10]}}}}"#;
        let json = text_file("b", r#""p":{}"#, "", assets, b, PLAIN);
        let c = crate::model::parse(json.as_bytes()).unwrap();
        let ops = crate::render::render(&c, 0.0, Affine::IDENTITY);
        assert_eq!(bounds(&ops), kurbo::Rect::new(0.0, -10.0, 10.0, 0.0));
        // In its own colour, not the document's red.
        assert!(
            matches!(ops[0].brush, Brush::Solid(c) if c.g > 0.5 && c.r < 0.5),
            "{:?}",
            ops[0].brush
        );
    }

    #[test]
    fn a_shuffle_keeps_every_index() {
        let mut s = shuffled(10, 3);
        s.sort_by(f64::total_cmp);
        assert_eq!(s, (0..10).map(f64::from).collect::<Vec<_>>());
    }

    /// The bounds of "aa aa" over "a", every letter doubled in size about
    /// its group's anchor, grouped by `grouping` and aligned at `align`.
    fn grouped(grouping: u8, align: f64) -> kurbo::Rect {
        let space = r#",{"ch":" ","fFamily":"F","style":"R","size":100,"w":10,"data":{}}"#;
        let more = format!(
            r#""a":[{{"s":{{"t":0,"r":1}},"a":{{"s":{{"a":0,"k":[200,200,100]}}}}}}],
            "m":{{"g":{grouping},"a":{{"k":[{align},0]}}}}"#
        );
        let json = text_file("aa aa\\ra", r#""p":{}"#, "", "", space, &more);
        let c = crate::model::parse(json.as_bytes()).unwrap();
        bounds(&crate::render::render(&c, 0.0, Affine::IDENTITY))
    }

    #[test]
    fn letters_scale_about_their_letter_word_line_or_whole_text() {
        use kurbo::Rect;
        // Line one: letters at 0, 10, 30 and 40, 50 wide; line two: one
        // letter, its baseline 120 lower. Each letter is 10 by 10.
        assert_eq!(grouped(1, 0.0), Rect::new(-5.0, -20.0, 55.0, 120.0));
        // Words "aa" turn about 10 and 40.
        assert_eq!(grouped(2, 0.0), Rect::new(-10.0, -20.0, 60.0, 120.0));
        // Lines about 25 and 5, on their baselines.
        assert_eq!(grouped(3, 0.0), Rect::new(-25.0, -20.0, 75.0, 120.0));
        // The whole text about the block's middle: 25 across, 60 down.
        assert_eq!(grouped(4, 0.0), Rect::new(-25.0, -80.0, 75.0, 180.0));
        // `m.a` 100 moves each anchor half its group's width to the right:
        // a letter's 5, a word's 10, a line's its own half, the block's 25.
        assert_eq!(grouped(1, 100.0), Rect::new(-10.0, -20.0, 50.0, 120.0));
        assert_eq!(grouped(2, 100.0), Rect::new(-20.0, -20.0, 50.0, 120.0));
        assert_eq!(grouped(3, 100.0), Rect::new(-50.0, -20.0, 50.0, 120.0));
        assert_eq!(grouped(4, 100.0), Rect::new(-50.0, -80.0, 50.0, 180.0));
    }
}
