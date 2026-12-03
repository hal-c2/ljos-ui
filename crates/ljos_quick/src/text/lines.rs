//! `Text.lineLaidOut`: a handler told of each line as it is laid out, which
//! may move it, give it more room, or give it the width it is broken at.
//!
//! The handler is script, so it never runs while the text engine is
//! borrowed: each line is laid out, the engine let go, the handler told,
//! and what it set read back before the next line. The lines and where
//! they go are then part of the text's inputs ([`super::TextInputs`]), so
//! what measures the text and what paints it see the same lines without
//! asking the handler again.
//!
//! Measured on Qt 6.12 (qml6): a line arrives at x 0, at y the height of
//! the lines above it, as wide as the item (8388607 when the text does not
//! wrap) and as high as its room (`lineHeight` of its whole-pixel height).
//! Its height is room the lines below make way for; its y moves it alone;
//! a line moved by a taller room sits at the bottom of it. A width given to
//! a line of a wrapped text is the width it is broken at, and the lines
//! after go back to the item's.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use ljos_engine::{Engine, LjosObject, ObjectId, QtObject, SignalIndex, Value};
use ljos_render::kurbo;
use ljos_text::{LayoutParams, LineHeight, TextLayout, WrapMode};

use super::{TextInputs, text_engine};

/// The `line` a `lineLaidOut` handler is given (Qt's `TextLine`, which no
/// file names).
#[derive(Debug, Default, LjosObject)]
#[ljos(name = "TextLine", extends = QtObject, uncreatable)]
pub struct TextLine {
    #[ljos(base)]
    pub object: QtObject,
    /// Which line it is, from 0.
    #[ljos(readonly)]
    pub number: i32,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    /// How wide the line's text is.
    #[ljos(readonly)]
    pub implicit_width: f64,
    /// Nothing of the text comes after it.
    #[ljos(readonly)]
    pub is_last: bool,
}

/// The width a line of a text that does not wrap is given (Qt's largest
/// width of a line, measured on qml6).
const UNBOUNDED: f64 = 8_388_607.0;

/// The width a line given no width (0 or less) is broken at: the narrowest
/// the text engine tells apart from none, so the line holds one word, or
/// one character where the text may wrap anywhere (Qt does the same).
const NARROWEST: f64 = 1.0 / 64.0;

thread_local! {
    /// The texts whose handlers are being told of their lines.
    static LAYING: RefCell<Vec<ObjectId>> = const { RefCell::new(Vec::new()) };
}

/// Whether the handlers of `obj` are being told of its lines: what lays it
/// out again from one of them (`forceLayout()`) would never end.
pub(crate) fn laying(obj: ObjectId) -> bool {
    LAYING.with(|l| l.borrow().contains(&obj))
}

/// Marks a text as being laid out until it is dropped.
struct Laying(ObjectId);

impl Laying {
    fn new(obj: ObjectId) -> Self {
        LAYING.with(|l| l.borrow_mut().push(obj));
        Laying(obj)
    }
}

impl Drop for Laying {
    fn drop(&mut self) {
        LAYING.with(|l| {
            let mut l = l.borrow_mut();
            if let Some(i) = l.iter().rposition(|o| *o == self.0) {
                l.remove(i);
            }
        });
    }
}

/// The lines a handler laid out, and how far each moved from where its
/// layout put it.
pub(crate) struct Placed {
    /// The lines, each from the layout it was broken in, and the sizes they
    /// make together.
    pub layout: Arc<TextLayout>,
    /// How far each line of [`Self::layout`] is drawn from where it is.
    pub shift: Vec<kurbo::Vec2>,
    /// What tells two apart: each line's text, place and width.
    key: Vec<f64>,
    /// The fonts it was laid out in: a font that arrives later (a
    /// `FontLoader` completed after the text) sets the same lines in
    /// another font.
    generation: u64,
}

impl PartialEq for Placed {
    fn eq(&self, other: &Self) -> bool {
        self.key == other.key && self.generation == other.generation
    }
}

impl std::fmt::Debug for Placed {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Placed")
            .field("lines", &self.layout.lines.len())
            .field("shift", &self.shift)
            .finish_non_exhaustive()
    }
}

/// The lines of the Text `obj` as its `lineLaidOut` handlers lay them out,
/// if it has one. Plain text only: a document lays itself out
/// ([`super::rich`]), and a font fitted to the room or set in small
/// capitals is laid out in pieces of its own. An empty text has one line,
/// which is told too.
pub(crate) fn lay(engine: &Engine, obj: ObjectId, t: &TextInputs) -> Option<Rc<Placed>> {
    if t.rich.is_some() || t.fit.is_some() || t.small_caps {
        return None;
    }
    // Most texts hear nothing: that is said without finding the signal by
    // its name, which every text read would pay for.
    if !engine.any_connection(obj) {
        return None;
    }
    let signal = engine.signal_index(obj, "lineLaidOut").ok()?;
    if !engine.signal_connected(obj, signal) {
        return None;
    }
    // The lines are kept, not asked of the text engine's cache when drawn,
    // so a font that arrives later (a `FontLoader` completed after the
    // text) lays them out again.
    crate::font_set::follow(engine);
    if laying(obj) {
        // Read again from one of its own handlers: the lines as the text
        // engine lays them, not a handler told again from inside itself.
        return None;
    }
    let _laying = Laying::new(obj);
    engine.untrack(|| place(engine, obj, signal, t))
}

/// The height of the room a line `natural` high is given.
fn room(line_height: LineHeight, natural: f64) -> f64 {
    let room = match line_height {
        LineHeight::Proportional(f) => natural * f,
        LineHeight::Fixed(px) => px,
    };
    if room.is_finite() && room >= 0.0 {
        room
    } else {
        natural
    }
}

fn place(
    engine: &Engine,
    obj: ObjectId,
    signal: SignalIndex,
    t: &TextInputs,
) -> Option<Rc<Placed>> {
    let te = text_engine();
    let generation = te.try_borrow().ok()?.generation();
    let text = t.text.as_str();
    // The text a line may still come from: a line break that ends the
    // text starts no line of its own.
    let shown = text.strip_suffix('\n').unwrap_or(text).len();
    let p = &t.params;
    let usable = p.width.filter(|w| w.is_finite() && *w > 0.0);
    let wraps = usable.is_some() && p.wrap != WrapMode::NoWrap;
    let given = usable.filter(|_| wraps).unwrap_or(UNBOUNDED);
    let laid = |from: usize, width: Option<f64>, done: usize| -> Option<Arc<TextLayout>> {
        let params = LayoutParams {
            width,
            max_lines: match p.max_lines {
                0 => 0,
                n => (n as usize).checked_sub(done).filter(|n| *n > 0)? as u32,
            },
            ..*p
        };
        let mut te = te.try_borrow_mut().ok()?;
        Some(te.layout(text.get(from..)?, &t.style, &params))
    };
    let first = laid(0, p.width, 0)?;
    let mut layout = Arc::clone(&first);
    // Where `layout`'s text starts in the whole, which of its lines is
    // next, and the width it was broken at.
    let (mut from, mut next, mut broken_at) = (0, 0, given);
    let line_obj = engine
        .create_native_incomplete(TextLine::default(), Some(obj))
        .ok()?;
    let mut lines = Vec::new();
    let (mut shift, mut key) = (Vec::new(), Vec::new());
    let (mut tops, mut xs) = (Vec::new(), Vec::new());
    let mut above = 0.0;
    loop {
        let number = lines.len();
        if p.max_lines != 0 && number >= p.max_lines as usize {
            break;
        }
        let Some(mut line) = layout.lines.get(next).cloned() else {
            break;
        };
        let natural = line.height.round();
        let height = room(p.line_height, natural);
        // Measured on qml6: a line in a taller room is told it is at the
        // bottom of it.
        let y = above + height - natural;
        let set = engine.with_mut(line_obj, |l: &mut TextLine| {
            l.number = number as i32;
            l.x = 0.0;
            l.y = y;
            l.width = given;
            l.height = height;
            l.implicit_width = line.width;
            l.is_last = from + line.range.end >= shown;
        });
        if set.is_err()
            || engine
                .emit(obj, signal, &[Value::Object(line_obj)])
                .is_err()
        {
            break;
        }
        // Qt 6.11: a size that is not a number (NaN, Infinity) is kept and
        // spoils the text's (an implicitHeight of NaN, measured on qml6
        // 6.12); here the line keeps what it was told instead.
        let read = |prop: ljos_engine::PropIndex, was: f64| {
            let v = engine.read(line_obj, prop).to_number();
            if v.is_finite() { v } else { was }
        };
        let to_x = read(TextLine::X.index, 0.0);
        let to_y = read(TextLine::Y.index, y);
        // A width of 0 or less is no width: the line is broken as narrow as
        // it can be (measured on qml6).
        let to_width = read(TextLine::WIDTH.index, given).max(0.0);
        // A height of 0 is the line's own height, not its room; one below
        // 0 is room the lines below take back (measured on qml6).
        let to_height = Some(read(TextLine::HEIGHT.index, height))
            .filter(|h| *h != 0.0)
            .unwrap_or(natural);
        if wraps && (to_width - broken_at).abs() > 1e-9 {
            // Broken again at the line's own width, from where it starts.
            let start = from + line.range.start;
            let Some(again) = laid(start, Some(to_width.max(NARROWEST)), number) else {
                break;
            };
            let Some(l) = again.lines.first().cloned() else {
                break;
            };
            (layout, from, next, broken_at) = (again, start, 0, to_width);
            line = l;
        }
        // Where the layout put it, and where it goes: where the handler
        // moved it, at the bottom of its room as the handler left it (a
        // room grown by 24 moves the line down by 24, as on qml6).
        let top = to_y + (to_height - height);
        shift.push(kurbo::Vec2::new(to_x, top - line.top));
        key.extend([to_x, top, line.width, (from + line.range.end) as f64]);
        tops.push(top);
        xs.push(if wraps { to_x } else { 0.0 });
        let end = from + line.range.end;
        lines.push(line);
        above += to_height;
        if end >= shown {
            break;
        }
        if (broken_at - given).abs() > 1e-9 {
            // The lines after go back to the item's width.
            let Some(again) = laid(end, p.width, number + 1) else {
                break;
            };
            (layout, from, next, broken_at) = (again, end, 0, given);
        } else {
            next += 1;
        }
    }
    engine.destroy_now(line_obj);
    let (mut low, mut high, mut wide) = (f64::INFINITY, f64::NEG_INFINITY, 0.0_f64);
    for ((line, top), x) in lines.iter().zip(&tops).zip(&xs) {
        low = low.min(*top);
        high = high.max(top + line.height);
        wide = wide.max(x + line.width);
    }
    let baseline = match (lines.first(), tops.first()) {
        (Some(l), Some(top)) => top + l.baseline - l.top,
        _ => 0.0,
    };
    let placed = TextLayout {
        advance: first.advance,
        natural_width: first.natural_width,
        content_width: wide,
        content_height: if lines.is_empty() { 0.0 } else { high - low },
        implicit_height: above,
        truncated: layout.truncated || first.truncated,
        baseline,
        rtl: first.rtl,
        lines,
    };
    Some(Rc::new(Placed {
        layout: Arc::new(placed),
        shift,
        key,
        generation,
    }))
}
