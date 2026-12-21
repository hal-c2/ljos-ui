//! Anchor layout, as the desktop's `ljos_quick` does it: an item with an
//! anchor line has one effect from when it completes, which reads its
//! `anchors.*` and the geometry of what it is anchored to and holds the
//! anchored `x`/`y`/`width`/`height` in an override layer, which a
//! script's write does not move. Items anchored by nothing cost nothing.
//!
//! A device shows one scene and reloads nothing, so the desktop's scene
//! counts and reload restores are not here.

use alloc::boxed::Box;
use alloc::format;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;
use core::cell::{Cell, RefCell};

use crate::FxHashMap;
use ljos_engine::{
    Cx, Engine, EngineError, LogLevel, ObjectFlags, ObjectId, OverrideContent, OverrideId,
    PropIndex, RestoreMode, Value, WriteKind,
};

use crate::item::{AnchorLine, AnchorProps, Edge, Item, effective_margin, num};

/// Log category for anchor warnings, the desktop's.
pub const CATEGORY: &str = "qt.quick.anchors";

#[derive(Debug, Default)]
struct AnchorState {
    x: Cell<Option<OverrideId>>,
    y: Cell<Option<OverrideId>>,
    w: Cell<Option<OverrideId>>,
    h: Cell<Option<OverrideId>>,
    running: Cell<bool>,
    reentered: Cell<bool>,
    warned: RefCell<Box<[String]>>,
}

impl AnchorState {
    fn release(&self, engine: &Engine, obj: ObjectId) {
        for (p, slot) in [
            (Item::X.index, &self.x),
            (Item::Y.index, &self.y),
            (Item::WIDTH.index, &self.w),
            (Item::HEIGHT.index, &self.h),
        ] {
            if let Some(id) = slot.take() {
                let _ = engine.remove_override(obj, p, id, RestoreMode::None);
            }
        }
    }
}

/// The items followed, and items completed before their parent, waiting
/// for it: a component completes its children first, and an anchor to the
/// parent read sooner would find a line not there yet.
#[derive(Default)]
struct Followed {
    items: RefCell<FxHashMap<ObjectId, Option<ljos_engine::NodeId>>>,
    waiting: RefCell<FxHashMap<ObjectId, Vec<ObjectId>>>,
}

/// How many items the anchors follow or hold for their parent. For tests
/// and tools: a program that makes and destroys items holds it steady.
pub fn followed(engine: &Engine) -> usize {
    let followed = engine.extension::<Followed>();
    let waiting: usize = followed.waiting.borrow().values().map(Vec::len).sum();
    followed.items.borrow().len() + waiting
}

/// [`Engine::on_destroyed`]: a destroyed item is followed no more, and
/// nothing waits for it; its effect went with it. Kept, the two maps would
/// grow for as long as a device runs a program that makes and destroys
/// anchored items, as the desktop's `anchors::destroyed` keeps them from.
pub(crate) fn destroyed(engine: &Engine, gone: &[ObjectId]) {
    let followed = engine.extension::<Followed>();
    let mut items = followed.items.borrow_mut();
    let mut waiting = followed.waiting.borrow_mut();
    for o in gone {
        items.remove(o);
        waiting.remove(o);
    }
    if !waiting.is_empty() {
        for children in waiting.values_mut() {
            children.retain(|c| !gone.contains(c));
        }
        waiting.retain(|_, children| !children.is_empty());
    }
}

/// `width` or `height` of `cx.this` was written (its change hook): where
/// its anchors read it (`anchors.right` places it by its width), they
/// settle now, before the item's own change handler runs, as on the
/// desktop. The handler reads the `x` the new width gives, not the old.
pub(crate) fn size_changed(cx: &Cx<'_>, _: PropIndex) {
    let engine = cx.engine;
    let effect = engine
        .extension::<Followed>()
        .items
        .borrow()
        .get(&cx.this)
        .copied()
        .flatten();
    if let Some(effect) = effect {
        engine.graph().run_if_due(effect);
    }
}

/// `obj` completed: its anchors are followed from now.
pub(crate) fn completed(engine: &Engine, obj: ObjectId) -> Result<(), EngineError> {
    let followed = engine.extension::<Followed>();
    let waiting = followed.waiting.borrow_mut().remove(&obj);
    for child in waiting.into_iter().flatten().rev() {
        if engine.is_alive(child) {
            start(engine, child, &followed)?;
        }
    }
    if !anchored(engine, obj) || followed.items.borrow().contains_key(&obj) {
        return Ok(());
    }
    followed.items.borrow_mut().insert(obj, None);
    let parent = engine.visual_parent(obj).filter(|p| {
        engine
            .flags(*p)
            .is_some_and(|f| !f.contains(ObjectFlags::COMPLETED))
    });
    if let Some(p) = parent {
        followed
            .waiting
            .borrow_mut()
            .entry(p)
            .or_default()
            .push(obj);
        return Ok(());
    }
    start(engine, obj, &followed)
}

/// An anchor line of `cx.this` was given after it completed: it is
/// followed from now.
pub(crate) fn line_given(cx: &Cx<'_>, _line: PropIndex) {
    let (engine, obj) = (cx.engine, cx.this);
    let followed = engine.extension::<Followed>();
    if followed.items.borrow().contains_key(&obj) {
        return;
    }
    let done = engine
        .flags(obj)
        .is_some_and(|f| f.contains(ObjectFlags::COMPLETED));
    if done && let Err(e) = completed(engine, obj) {
        engine.log(LogLevel::Warning, CATEGORY, format!("anchors: {e}"));
    }
}

fn anchored(engine: &Engine, obj: ObjectId) -> bool {
    let a = AnchorProps::get();
    let lines = [
        a.fill,
        a.center_in,
        a.left,
        a.right,
        a.horizontal_center,
        a.top,
        a.bottom,
        a.vertical_center,
        a.baseline,
    ];
    engine.authored(obj, &lines, (1 << lines.len()) - 1) != 0
}

fn start(engine: &Engine, obj: ObjectId, followed: &Followed) -> Result<(), EngineError> {
    if matches!(followed.items.borrow().get(&obj), Some(Some(_))) {
        return Ok(());
    }
    let state = Rc::new(AnchorState::default());
    let effect = engine.effect_in(obj, move |e| run(e, obj, &state))?;
    followed.items.borrow_mut().insert(obj, Some(effect));
    Ok(())
}

struct Ctx<'a> {
    engine: &'a Engine,
    obj: ObjectId,
    parent: Option<ObjectId>,
    lines: [Value; 9],
    warnings: Vec<String>,
}

const FILL: usize = 0;
const CENTER_IN: usize = 1;
const LEFT: usize = 2;
const RIGHT: usize = 3;
const H_CENTER: usize = 4;
const TOP: usize = 5;
const BOTTOM: usize = 6;
const V_CENTER: usize = 7;
const BASELINE: usize = 8;

fn read_lines(engine: &Engine, obj: ObjectId) -> [Value; 9] {
    let a = AnchorProps::get();
    engine.read_values(
        obj,
        [
            a.fill,
            a.center_in,
            a.left,
            a.right,
            a.horizontal_center,
            a.top,
            a.bottom,
            a.vertical_center,
            a.baseline,
        ],
    )
}

impl Ctx<'_> {
    fn warn(&mut self, msg: &str) {
        let ty = self
            .engine
            .meta_of(self.obj)
            .map_or_else(|| String::from("Item"), |m| String::from(&*m.name));
        self.warnings.push(format!("QML {ty}: {msg}"));
    }

    /// The position of `edge` of `target` in the anchored item's parent's
    /// coordinates. Only the parent and siblings can be anchored to.
    fn edge(&mut self, target: ObjectId, edge: Edge) -> Option<f64> {
        let e = self.engine;
        if target == self.obj {
            self.warn("Cannot anchor item to self.");
            return None;
        }
        if !e.is_alive(target) {
            self.warn("Cannot anchor to a null item.");
            return None;
        }
        let (bx, by) = if Some(target) == self.parent {
            (0.0, 0.0)
        } else if e.visual_parent(target) == self.parent {
            (num(e, target, Item::X.index), num(e, target, Item::Y.index))
        } else {
            self.warn("Cannot anchor to an item that isn't a parent or sibling.");
            return None;
        };
        let half = |p| libm::round(num(e, target, p) / 2.0);
        Some(match edge {
            Edge::Left => bx,
            Edge::Right => bx + num(e, target, Item::WIDTH.index),
            // Qt rounds the target's half size (seen on qml6: a 41-wide
            // sibling at x 3 has its centre line at 24).
            Edge::HorizontalCenter => bx + half(Item::WIDTH.index),
            Edge::Top => by,
            Edge::Bottom => by + num(e, target, Item::HEIGHT.index),
            Edge::VerticalCenter => by + half(Item::HEIGHT.index),
            Edge::Baseline => by + num(e, target, Item::BASELINE_OFFSET.index),
        })
    }

    fn line(&mut self, i: usize, horizontal: bool) -> Option<AnchorLine> {
        let v = &self.lines[i];
        if v.is_nullish() {
            return None;
        }
        let Some(l) = AnchorLine::from_value(v) else {
            self.warn("Unable to assign a non-anchor value to an anchor.");
            return None;
        };
        if l.edge.is_horizontal() != horizontal {
            self.warn(if horizontal {
                "Cannot anchor a horizontal edge to a vertical edge."
            } else {
                "Cannot anchor a vertical edge to a horizontal edge."
            });
            return None;
        }
        Some(l)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Span {
    pos: Option<f64>,
    len: Option<f64>,
}

fn run(engine: &Engine, obj: ObjectId, state: &AnchorState) {
    if !engine.is_alive(obj) {
        return;
    }
    if state.running.get() {
        state.reentered.set(true);
        // A nested run still follows what the new values depend on; the
        // outer pass applies the settled geometry.
        let _ = compute(engine, obj);
        return;
    }
    state.running.set(true);
    let mut settled = false;
    for _ in 0..32 {
        state.reentered.set(false);
        if let Some((mut cx, h, v, lines_alone)) = compute(engine, obj) {
            let result = engine.batch(|| -> Result<(), EngineError> {
                let at = |prop, slot: &Cell<Option<OverrideId>>, v| {
                    apply(engine, obj, prop, slot, v, lines_alone)
                };
                at(Item::WIDTH.index, &state.w, h.len)?;
                at(Item::X.index, &state.x, h.pos)?;
                at(Item::HEIGHT.index, &state.h, v.len)?;
                at(Item::Y.index, &state.y, v.pos)
            });
            if let Err(e) = result {
                cx.warnings.push(format!("anchors: {e}"));
            }
            let previous = state.warned.borrow();
            if cx.warnings.as_slice() != previous.as_ref() {
                let new: Vec<String> = cx
                    .warnings
                    .iter()
                    .filter(|w| !previous.contains(*w))
                    .cloned()
                    .collect();
                drop(previous);
                for w in new {
                    engine.log(LogLevel::Warning, CATEGORY, w);
                }
                *state.warned.borrow_mut() = cx.warnings.into_boxed_slice();
            }
        } else {
            engine.batch(|| state.release(engine, obj));
            *state.warned.borrow_mut() = Box::default();
        }
        if !state.reentered.get() {
            settled = true;
            break;
        }
    }
    state.running.set(false);
    if !settled {
        engine.warn_binding_loop(obj, Item::WIDTH.index);
    }
}

/// The anchored geometry, and whether lines alone give it (no `fill` or
/// `centerIn`), which leave NaN alone.
fn compute(engine: &Engine, obj: ObjectId) -> Option<(Ctx<'_>, Span, Span, bool)> {
    let lines = read_lines(engine, obj);
    if lines.iter().all(Value::is_nullish) {
        return None;
    }
    let (fill, center_in) = (lines[FILL].as_object(), lines[CENTER_IN].as_object());
    let mut cx = Ctx {
        engine,
        obj,
        parent: engine.visual_parent(obj),
        lines,
        warnings: Vec::new(),
    };
    let h = horizontal(&mut cx, fill, center_in);
    let v = vertical(&mut cx, fill, center_in);
    Some((cx, h, v, fill.is_none() && center_in.is_none()))
}

fn horizontal(cx: &mut Ctx<'_>, fill: Option<ObjectId>, center_in: Option<ObjectId>) -> Span {
    let a = AnchorProps::get();
    let e = cx.engine;
    let obj = cx.obj;
    if let Some(t) = fill {
        let l = cx.edge(t, Edge::Left);
        let r = cx.edge(t, Edge::Right);
        return match (l, r) {
            (Some(l), Some(r)) => {
                let l = l + effective_margin(e, obj, a.left_margin);
                let r = r - effective_margin(e, obj, a.right_margin);
                Span {
                    pos: Some(l),
                    len: Some(r - l),
                }
            }
            _ => Span::default(),
        };
    }
    let (left, right) = if center_in.is_some() {
        (None, None)
    } else {
        (cx.line(LEFT, true), cx.line(RIGHT, true))
    };
    let mut hcenter = cx.line(H_CENTER, true);
    if hcenter.is_none()
        && let Some(t) = center_in
    {
        hcenter = Some(AnchorLine {
            item: t,
            edge: Edge::HorizontalCenter,
        });
    }
    if left.is_some() && right.is_some() && hcenter.is_some() {
        cx.warn("Cannot specify left, right, and horizontalCenter anchors at the same time.");
        hcenter = None;
    }
    let l = left
        .and_then(|l| cx.edge(l.item, l.edge))
        .map(|p| p + effective_margin(e, obj, a.left_margin));
    let r = right
        .and_then(|l| cx.edge(l.item, l.edge))
        .map(|p| p - effective_margin(e, obj, a.right_margin));
    let c = hcenter
        .and_then(|l| cx.edge(l.item, l.edge))
        .map(|p| p + num(e, obj, a.horizontal_center_offset));
    let align = e.read(obj, a.align_when_centered).to_boolean();
    span(cx, Item::WIDTH.index, l, r, c, align)
}

fn vertical(cx: &mut Ctx<'_>, fill: Option<ObjectId>, center_in: Option<ObjectId>) -> Span {
    let a = AnchorProps::get();
    let e = cx.engine;
    let obj = cx.obj;
    if let Some(t) = fill {
        let top = cx.edge(t, Edge::Top);
        let bottom = cx.edge(t, Edge::Bottom);
        return match (top, bottom) {
            (Some(t), Some(b)) => {
                let t = t + effective_margin(e, obj, a.top_margin);
                let b = b - effective_margin(e, obj, a.bottom_margin);
                Span {
                    pos: Some(t),
                    len: Some(b - t),
                }
            }
            _ => Span::default(),
        };
    }
    let (top, bottom) = if center_in.is_some() {
        (None, None)
    } else {
        (cx.line(TOP, false), cx.line(BOTTOM, false))
    };
    let mut vcenter = cx.line(V_CENTER, false);
    let baseline = cx.line(BASELINE, false);
    if vcenter.is_none()
        && let Some(t) = center_in
    {
        vcenter = Some(AnchorLine {
            item: t,
            edge: Edge::VerticalCenter,
        });
    }
    if baseline.is_some() && (top.is_some() || bottom.is_some() || vcenter.is_some()) {
        cx.warn(
            "Baseline anchor cannot be used in conjunction with top, bottom, or verticalCenter anchors.",
        );
    } else if baseline.is_some() {
        let pos = baseline
            .and_then(|l| cx.edge(l.item, l.edge))
            .map(|p| p + num(e, obj, a.baseline_offset) - num(e, obj, Item::BASELINE_OFFSET.index));
        return Span { pos, len: None };
    }
    if top.is_some() && bottom.is_some() && vcenter.is_some() {
        cx.warn("Cannot specify top, bottom, and verticalCenter anchors at the same time.");
        vcenter = None;
    }
    let t = top
        .and_then(|l| cx.edge(l.item, l.edge))
        .map(|p| p + effective_margin(e, obj, a.top_margin));
    let b = bottom
        .and_then(|l| cx.edge(l.item, l.edge))
        .map(|p| p - effective_margin(e, obj, a.bottom_margin));
    let c = vcenter
        .and_then(|l| cx.edge(l.item, l.edge))
        .map(|p| p + num(e, obj, a.vertical_center_offset));
    let align = e.read(obj, a.align_when_centered).to_boolean();
    span(cx, Item::HEIGHT.index, t, b, c, align)
}

fn span(
    cx: &mut Ctx<'_>,
    len_prop: PropIndex,
    start: Option<f64>,
    end: Option<f64>,
    center: Option<f64>,
    align_centered: bool,
) -> Span {
    let own = |cx: &mut Ctx<'_>| num(cx.engine, cx.obj, len_prop);
    match (start, end, center) {
        (Some(s), Some(t), _) => Span {
            pos: Some(s),
            len: Some(t - s),
        },
        (Some(s), None, Some(c)) => Span {
            pos: Some(s),
            len: Some((c - s) * 2.0),
        },
        (None, Some(t), Some(c)) => {
            let len = (t - c) * 2.0;
            Span {
                pos: Some(t - len),
                len: Some(len),
            }
        }
        (Some(s), None, None) => Span {
            pos: Some(s),
            len: None,
        },
        (None, Some(t), None) => Span {
            pos: Some(t - own(cx)),
            len: None,
        },
        (None, None, Some(c)) => {
            // `alignWhenCentered` rounds the half size, not the position:
            // a 51-wide item centred on 100 lands on 74 (qml6).
            let half = own(cx) / 2.0;
            Span {
                pos: Some(
                    c - if align_centered {
                        libm::round(half)
                    } else {
                        half
                    },
                ),
                len: None,
            }
        }
        (None, None, None) => Span::default(),
    }
}

fn apply(
    engine: &Engine,
    obj: ObjectId,
    prop: PropIndex,
    slot: &Cell<Option<OverrideId>>,
    v: Option<f64>,
    ignore_nan: bool,
) -> Result<(), EngineError> {
    if ignore_nan && v.is_some_and(f64::is_nan) {
        return Ok(());
    }
    let hold = |v| engine.push_hold(obj, prop, OverrideContent::Value(Value::Real(v)));
    match (v, slot.get()) {
        (None, None) => Ok(()),
        (None, Some(id)) => {
            slot.set(None);
            engine.remove_override(obj, prop, id, RestoreMode::None)
        }
        (Some(v), None) => {
            slot.set(Some(hold(v)?));
            Ok(())
        }
        (Some(v), Some(id)) => {
            let cur = engine.untrack(|| engine.read(obj, prop)).to_number();
            if cur == v || (cur.is_nan() && v.is_nan()) {
                return Ok(());
            }
            if v.is_nan() {
                engine.remove_override(obj, prop, id, RestoreMode::None)?;
                slot.set(Some(hold(v)?));
                return Ok(());
            }
            if engine
                .write_internal(obj, prop, Value::Real(v), WriteKind::Override(id))
                .is_err()
            {
                // Someone removed the layer; start a new one.
                slot.set(Some(hold(v)?));
            }
            Ok(())
        }
    }
}
