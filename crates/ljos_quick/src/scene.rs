//! `QuickScene`: an item tree mirrored into a [`RenderTree`].
//!
//! The scene adopts a root item and everything under it. Change hooks
//! mark what changed of an item (structure, place, geometry, what it
//! inherits) on its record, and a few small effects do so for what they
//! follow (polish inputs, paint inputs, a `transform` list); either wakes
//! the host on the clean-to-dirty edge.
//! Nothing polls: [`QuickScene::frame`] only drains those marks
//! (ARCHITECTURE §6, steps 3-9), and an idle frame returns the previous
//! snapshot with `next_wake: None`.
//!
//! Paint inputs are pulled only for items in the composed snapshot: an
//! item that is hidden or outside the viewport never evaluates its
//! `color` binding.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

mod picture;
mod records;

pub use picture::{Picture, PictureMade, register_picture_made};
use records::Records;

thread_local! {
    static POLISHES: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
    static POLISHING: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    static STEPPING: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Whether a view that a change reaches lays its rows out when the scene
/// polishes, not at once: the scene steps its animations, which polish
/// next (a width that moves wraps the texts in the rows again), or lays
/// its items out, whose lengths change one at a time.
pub(crate) fn views_wait() -> bool {
    POLISHING.get() || STEPPING.get()
}

/// Whether a scene of this thread is laying its items out: an item's
/// length may still change as the items in it are laid out.
pub(crate) fn polishing() -> bool {
    POLISHING.get()
}

/// How many times a scene of this thread polished: what was made before
/// a later count has had its length from what is in it.
pub(crate) fn polishes() -> u64 {
    POLISHES.get()
}

use ljos_engine::{
    Engine, EngineError, JournalKind, LjosType, LogLevel, MetaObject, NodeId as GraphNode,
    ObjectId, OverrideContent, OverrideId, PropIndex, Provenance, RestoreMode, Value,
};
use ljos_render::{
    ClipSpec, DisplayList, FrameSnapshot, ImageHandle, NodeId, RenderTree, hit_test_beyond,
    hit_test_seen, kurbo,
};
use ljos_runtime::{FrameBudget, Scheduler, Time};
use rustc_hash::{FxHashMap, FxHashSet};
use slotmap::SecondaryMap;
use smallvec::SmallVec;

use crate::accessible::A11yPass;
use crate::anchors;
use crate::animation::shown::Shown;
use crate::containment::{contains_point, takes_pointer};
use crate::enums::gesture_policy;
use crate::handlers::{grab_transition, point_state};
use crate::input::{
    MouseArea, MouseButtons, MouseEvent, PointerEvent, PointerKind, PointerSource, TapHandler,
};
use crate::item::{Item, init_item, is_a, is_item, num, scene_transform, write_computed};
use crate::item_picture::PictureArea;
use crate::loader::{Loader, shown_children};
#[allow(deprecated)]
use crate::positioners::{self, Column, Row, Which};
use crate::rectangle::{Rectangle, RectanglePaint};
use crate::text::{self, SharedTextEngine, Text, TextInputs};
use crate::tree::resources_in;

/// Log category for polish warnings.
pub const POLISH_CATEGORY: &str = "qt.quick.polish";
/// Log category for scene errors (failed effects, bad trees).
pub const SCENE_CATEGORY: &str = "qt.quick.scene";
/// Polish passes per frame before the scene gives up and warns. A child
/// whose implicit size follows the size its layout gives it (a `Column`
/// whose last item fills what is left of it) moves part of the way to where it
/// settles each pass, and Qt lets it get there within the frame; a loop
/// that never settles stops here, where Qt would spin on.
pub const MAX_POLISH_PASSES: usize = 100;
/// Passes per frame in which views lay out the rows they just made, before
/// those count as passes too.
pub const MAX_ROW_PASSES: usize = 1024;
/// Rounds [`inherit`] goes for one item before it gives up, beside four
/// per ancestor. A round is asked for by a change in the flush the last
/// one caused (an ancestor shown, the item's own value written), and each
/// ancestor can change `visible` and `enabled` once or twice in a change;
/// what goes on past that is a loop.
pub const MAX_INHERIT_ROUNDS: usize = 64;
/// Time per frame for making the items of asynchronous Loaders
/// (ARCHITECTURE §6.3).
pub const INCUBATION_BUDGET: Duration = Duration::from_millis(3);
/// Qt's default `QStyleHints::mouseDoubleClickInterval`.
pub const DOUBLE_CLICK_INTERVAL: Duration = Duration::from_millis(400);
/// The default of `Qt.styleHints.startDragDistance`, in logical pixels.
/// What decides at an event asks [`crate::system_prefs::start_drag_distance`],
/// which a host may change.
pub const DRAG_THRESHOLD: f64 = crate::system_prefs::START_DRAG_DISTANCE as f64;

/// Extra host work for pipeline step 3: it advances whatever the host
/// animates itself at `now` and returns when it next needs a frame.
///
/// QML `Timer`s and `Qt.callLater` do not need one: [`QuickScene::frame`]
/// runs the engine's timers itself and folds their deadline into
/// [`FrameOutput::next_wake`].
pub type TimerHook = Box<dyn FnMut(&Engine, Time) -> Option<Time>>;

/// What [`QuickScene::frame`] produced.
#[derive(Clone, Debug)]
pub struct FrameOutput {
    pub snapshot: Arc<FrameSnapshot>,
    /// False when `snapshot` is the previous frame's (same `Arc`).
    pub changed: bool,
    /// When the scene next needs a frame; `None` when it is idle.
    pub next_wake: Option<Time>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Item,
    Rectangle,
    Text,
    /// An `Image` or `BorderImage`.
    Image,
    Row,
    Column,
    /// A layout, `Grid` or `Flow`: polished by `crate::layouts`.
    Managed,
    /// A `TextInput` or `TextEdit`: lays itself out, the scene paints it.
    Editor,
    /// A `Shape`: paints the paths declared in it.
    Shape,
    /// A `Canvas`: paints in its polish, shows the picture.
    Canvas,
    /// A `MultiEffect`: paints its source with its mask applied.
    MultiEffect,
    /// A `ShaderEffect`: its programs, or its `source` with none.
    Shader,
    /// A `ShaderEffectSource`: a picture of its source item.
    Source,
    /// An item of another crate that paints itself
    /// (`crate::register_paint_item`).
    External,
}

/// What the scene asks of an item's type, worked out once per type
/// ([`MetaObject::class`]): asking the type's bases again for each new item
/// was a dozen walks up its chain an item.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct ItemClass {
    kind: Kind,
    /// It is an `Item`: the scene shows it.
    item: bool,
    /// A `Loader`, whose item is shown only once it is made.
    loader: bool,
    /// A `MouseArea`, whose `enabled` neither follows a disabled ancestor
    /// nor disables what is inside it.
    mouse_area: bool,
    /// A `Flickable`, whose content item may scroll.
    flickable: bool,
}

impl ItemClass {
    fn of_type(m: &MetaObject) -> ItemClass {
        let is = |t: &MetaObject| m.inherits(t);
        let kind = if is(crate::text_input::TextEditor::static_meta()) {
            Kind::Editor
        } else if is(Text::static_meta()) {
            Kind::Text
        } else if is(Rectangle::static_meta()) {
            Kind::Rectangle
        } else if is(crate::image::ImageBase::static_meta()) {
            Kind::Image
        } else if is(Row::static_meta()) {
            Kind::Row
        } else if is(Column::static_meta()) {
            Kind::Column
        } else if crate::layouts::managed_type(m) {
            Kind::Managed
        } else if is(crate::shapes::Shape::static_meta()) {
            Kind::Shape
        } else if is(crate::canvas::Canvas::static_meta()) {
            Kind::Canvas
        } else if is(crate::effects::MultiEffect::static_meta()) {
            Kind::MultiEffect
        } else if is(crate::shader_effect::ShaderEffect::static_meta())
            || is(crate::shader_effect::ShaderItem::static_meta())
        {
            Kind::Shader
        } else if is(crate::shader_effect::ShaderEffectSource::static_meta())
            || is(crate::shader_effect::Capture::static_meta())
        {
            Kind::Source
        } else {
            Kind::Item
        };
        ItemClass {
            kind,
            item: is(Item::static_meta()),
            loader: is(Loader::static_meta()),
            mouse_area: is(MouseArea::static_meta()),
            flickable: is(crate::flickable::Flickable::static_meta()),
        }
    }

    /// The class of `obj`, `None` once it is gone. Whether a type of
    /// another crate paints itself is the engine's to say
    /// (`crate::register_paint_item`), not the type's: asked of what is
    /// no other kind.
    fn of(engine: &Engine, obj: ObjectId) -> Option<ItemClass> {
        let mut c = engine.class_of(obj, ItemClass::of_type)?;
        if c.kind == Kind::Item && crate::paint_item::paint_item(engine, obj).is_some() {
            c.kind = Kind::External;
        }
        Some(c)
    }
}

/// Whether `obj` is an item the scene shows, by its class.
fn shows(engine: &Engine, obj: ObjectId) -> bool {
    engine
        .class_of(obj, ItemClass::of_type)
        .is_some_and(|c| c.item)
}

impl Kind {
    fn paints(self) -> bool {
        matches!(
            self,
            Kind::Rectangle
                | Kind::Text
                | Kind::Image
                | Kind::Editor
                | Kind::Shape
                | Kind::Canvas
                | Kind::MultiEffect
                | Kind::Shader
                | Kind::Source
                | Kind::External
        )
    }

    fn polishes(self) -> bool {
        matches!(
            self,
            Kind::Text | Kind::Row | Kind::Column | Kind::Managed | Kind::Canvas
        )
    }
}

/// Whether an item's node is in the tree: `visible`, or reading false
/// only because a parent is hidden (`covered`), facing the viewer, and
/// not waiting in a view's pool.
fn shown(g: &Geom, covered: bool, pooled: bool) -> bool {
    (g.visible || covered) && !g.faces_away && !pooled
}

/// The geometry of one item, as its render node needs it, but for where
/// it is (`Place`): an item that only moves, as an animated or flicked one
/// does, reads two properties a frame instead of all of these.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Geom {
    z: f64,
    w: f64,
    h: f64,
    visible: bool,
    /// A `Flipable` face turned away.
    faces_away: bool,
    opacity: f64,
    clip: bool,
    rotation: f64,
    scale: f64,
    /// A `TransformOrigin`, in a byte so that the flags fit beside it.
    origin: i8,
    /// The item's `transform` list has entries. What they make is followed
    /// by an effect of its own ([`list_effect`]), so an entry that moves
    /// (a `Rotation`'s angle) does not read all of the above again.
    listed: bool,
    /// The item has a `containmentMask`, which may take the pointer beyond
    /// its bounds.
    masked: bool,
}

/// What an item with geometry `g` and `size` clips what is in it to: its
/// box, or for a rectangle with rounded corners the rounded shape, so
/// what is in a card stays inside the card.
// Qt 6.11: `clip` is the item's bounding rectangle, also for a rounded
// rectangle; Qt's documentation says it does no other shape.
fn clip_of(g: &Geom, size: kurbo::Size, paint: Option<&Paint>) -> Option<ClipSpec> {
    if !g.clip {
        return None;
    }
    let mut spec = ClipSpec::bounds(size);
    if let Some(Paint::Rect(r)) = paint {
        spec.radii = r.corner_radii(size);
    }
    Some(spec)
}

/// The transform of an item at `place` with geometry `g` and the map of
/// its `transform` list, on a display of `scale` device pixels a point.
fn local_transform(
    place: Place,
    g: &Geom,
    list: &crate::transform::Projective,
    scale: f32,
) -> kurbo::Affine {
    let (mut x, mut y, whole) = place;
    if whole {
        let s = f64::from(scale);
        (x, y) = ((x * s).round() / s, (y * s).round() / s);
    }
    crate::transform::compose(
        x,
        y,
        g.w,
        g.h,
        g.rotation,
        g.scale,
        i32::from(g.origin),
        list,
    )
}

impl Geom {
    fn read(e: &Engine, obj: ObjectId, shown: &Shown) -> Geom {
        // In two goes rather than eleven: each new item runs this.
        let [z, w, h, opacity, rotation, scale, origin] = e
            .read_numbers(
                obj,
                [
                    Item::Z.index,
                    Item::WIDTH.index,
                    Item::HEIGHT.index,
                    Item::OPACITY.index,
                    Item::ROTATION.index,
                    Item::SCALE.index,
                    Item::TRANSFORM_ORIGIN.index,
                ],
            )
            .unwrap_or_default();
        let [visible, clip, transform, mask] = e.read_values(
            obj,
            [
                Item::VISIBLE.index,
                Item::CLIP.index,
                Item::TRANSFORM.index,
                Item::CONTAINMENT_MASK.index,
            ],
        );
        let shown = |p: PropIndex, v: f64| shown.get(obj, p).unwrap_or(v);
        Geom {
            z,
            w,
            h,
            visible: visible.to_boolean(),
            faces_away: crate::flipable::faces_away(e, obj),
            opacity: shown(Item::OPACITY.index, opacity),
            clip: clip.to_boolean(),
            rotation: shown(Item::ROTATION.index, rotation),
            scale: shown(Item::SCALE.index, scale),
            origin: origin as i8,
            listed: matches!(transform, Value::List(l) if !l.is_empty()),
            masked: mask.as_object().is_some(),
        }
    }
}

/// What an item is drawn from. Every item it paints keeps one in its
/// record, so the rare large kinds are held behind a pointer and the
/// common ones (a rectangle) set its size. A text's inputs are shared
/// with its marks ([`Marks::text`]), not copied into each.
#[derive(Clone, Debug)]
enum Paint {
    Rect(RectanglePaint),
    Text(Rc<TextInputs>),
    Image(crate::image::ImagePaint),
    Editor(Box<crate::text_input::EditorPaint>),
    Shape(crate::shapes::ShapePaint),
    Canvas(crate::canvas::CanvasPicture),
    MultiEffect(crate::effects::EffectPaint),
    Shader(crate::shader_effect::ShaderEffectPaint),
    Source(crate::shader_effect::SourcePaint),
    External(Rc<dyn crate::paint_item::ItemPaint>),
}

impl Paint {
    /// The ShaderEffectSources and layered items whose pictures it paints
    /// with: a ShaderEffect's samplers, a Shape's fill items.
    fn picture_sources(&self) -> impl Iterator<Item = ObjectId> + '_ {
        let (fx, shape) = match self {
            Self::Shader(fx) => (Some(fx), None),
            Self::Shape(s) => (None, Some(s)),
            _ => (None, None),
        };
        (fx.into_iter().flat_map(|f| f.sources()))
            .chain(shape.into_iter().flat_map(|s| s.sources()))
    }

    /// The items whose layer it paints with, and how each is taken.
    fn picture_layers(
        &self,
    ) -> impl Iterator<Item = (ObjectId, &crate::shader_effect::SourcePaint)> + '_ {
        let (fx, shape) = match self {
            Self::Shader(fx) => (Some(fx), None),
            Self::Shape(s) => (None, Some(s)),
            _ => (None, None),
        };
        (fx.into_iter().flat_map(|f| f.layers())).chain(shape.into_iter().flat_map(|s| s.layers()))
    }
}

bitflags::bitflags! {
    /// What of an item waits for the frame ([`Marks`]).
    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
    struct Dirty: u8 {
        /// Its geometry ([`Geom`]), read at the frame: told by the change
        /// hooks of what it reads ([`reshaped`]).
        const GEOM = 1;
        /// The map of its `transform` list.
        const LIST = 1 << 1;
        const CONTENT = 1 << 2;
        /// Its children.
        const STRUCTURE = 1 << 3;
        const POLISH = 1 << 4;
    }
}

impl Dirty {
    const KINDS: usize = 5;

    /// The queue of a single mark.
    fn slot(self) -> usize {
        self.bits().trailing_zeros() as usize
    }
}

/// What the effects and change hooks of one item tell the scene, until
/// the frame takes it. A value is read only while its mark is set.
struct Marks {
    dirty: Dirty,
    /// What a Text's follow effect last read of it: its paint and its
    /// polish take it from here, so a text's inputs are read once a change
    /// and not by each. Shared with its paint, and only a Text has one, so
    /// the marks of every other item do not hold room for it.
    text: Option<Rc<TextInputs>>,
    /// A Text with a content effect: its follow effect gives it its paint.
    text_shown: bool,
    inherit: Inherit,
    /// A Row's or Column's polish effect runs again only to read the
    /// inputs once more after a polish, and marks nothing
    /// (`QuickScene::polish`).
    retrack: bool,
}

impl Marks {
    fn new() -> Marks {
        Marks {
            dirty: Dirty::empty(),
            text: None,
            text_shown: false,
            inherit: Inherit::default(),
            retrack: false,
        }
    }
}

/// Dirty state written by change hooks and effects and drained by `frame`.
#[derive(Default)]
struct Shared {
    /// One for each item the scene shows or is creating under an item it
    /// shows, made before its effects are, so a mark for anything else is
    /// nothing.
    marks: Records<Marks>,
    /// What the marks `LIST` and `CONTENT` carry, beside the marks: few
    /// items have either at once, and each is large. Kept only for an item
    /// with marks, and taken with the mark.
    lists: FxHashMap<ObjectId, crate::transform::Projective>,
    contents: FxHashMap<ObjectId, Paint>,
    /// The items with each mark set, in the order marked. An item joins on
    /// the edge from clear to set, so it is in each queue once: a set per
    /// mark cost each item marked a hash insert.
    queued: [Vec<ObjectId>; Dirty::KINDS],
    /// Items whose place may have changed, read at the frame: told by the
    /// change hooks of `x` and `y` ([`moved`]). An item is here once for
    /// each change told, read once ([`Record::place_read`]): a set cost
    /// each item that moved a hash insert every frame.
    placed: Vec<ObjectId>,
    /// Windows put in a container or taken out of one
    /// ([`contained_changed`]).
    contained: Vec<ObjectId>,
    dead: Vec<ObjectId>,
    /// A ShaderEffectSource inside its own source took a picture that
    /// differs from the last, so the next frame takes another.
    pictures: bool,
    /// Input posted to a window the scene shows ([`crate::post_input`]),
    /// for the next frame to hand it.
    posted: Vec<(ObjectId, crate::live_input::Input)>,
    /// Set from the first mark until the frame that drains it.
    dirty: bool,
    waker: Option<Rc<dyn Fn()>>,
}

impl Shared {
    fn pending(&self) -> bool {
        self.queued.iter().any(|q| !q.is_empty())
            || !self.placed.is_empty()
            || !self.contained.is_empty()
            || !self.dead.is_empty()
            || self.pictures
            || !self.posted.is_empty()
    }

    /// Sets the mark `what` of `obj`, after `f` gave it its value.
    fn set(&mut self, obj: ObjectId, what: Dirty, f: impl FnOnce(&mut Marks)) {
        let Some(m) = self.marks.get_mut(obj) else {
            return;
        };
        f(m);
        if !m.dirty.contains(what) {
            m.dirty.insert(what);
            self.queued[what.slot()].push(obj);
        }
    }

    fn is_set(&self, obj: ObjectId, what: Dirty) -> bool {
        self.marks.get(obj).is_some_and(|m| m.dirty.contains(what))
    }

    /// Clears the mark `what` of `obj`, and gives what `f` takes of it
    /// if it was set.
    fn clear<T>(
        &mut self,
        obj: ObjectId,
        what: Dirty,
        f: impl FnOnce(&mut Marks) -> T,
    ) -> Option<T> {
        let m = self.marks.get_mut(obj)?;
        if !m.dirty.contains(what) {
            return None;
        }
        m.dirty.remove(what);
        let q = &mut self.queued[what.slot()];
        if let Some(i) = q.iter().position(|o| *o == obj) {
            q.swap_remove(i);
        }
        Some(f(m))
    }

    /// Marks `obj` to be drawn again from `p`.
    fn paint(&mut self, obj: ObjectId, p: Paint) {
        if self.marks.contains(obj) {
            self.contents.insert(obj, p);
            self.set(obj, Dirty::CONTENT, |_| ());
        }
    }

    /// Marks `obj`'s `transform` list as making `list`.
    fn list(&mut self, obj: ObjectId, list: crate::transform::Projective) {
        if self.marks.contains(obj) {
            self.lists.insert(obj, list);
            self.set(obj, Dirty::LIST, |_| ());
        }
    }

    fn any(&self, what: Dirty) -> bool {
        !self.queued[what.slot()].is_empty()
    }

    /// Takes the items marked `what` and what `f` takes of each, clearing
    /// the mark. The queue keeps its room for the next frame.
    fn take<T>(&mut self, what: Dirty, mut f: impl FnMut(&mut Marks) -> T) -> Vec<(ObjectId, T)> {
        let (marks, q) = (&mut self.marks, &mut self.queued[what.slot()]);
        q.drain(..)
            .filter_map(|o| {
                let m = marks.get_mut(o)?;
                m.dirty.remove(what);
                Some((o, f(m)))
            })
            .collect()
    }

    /// Forgets `obj`'s marks: it left the scene.
    fn forget(&mut self, obj: ObjectId) -> Option<Marks> {
        let m = self.marks.remove(obj)?;
        // Most items that go were drawn and have no mark left.
        for what in m.dirty.iter() {
            self.queued[what.slot()].retain(|o| *o != obj);
        }
        if m.dirty.contains(Dirty::LIST) {
            self.lists.remove(&obj);
        }
        if m.dirty.contains(Dirty::CONTENT) {
            self.contents.remove(&obj);
        }
        Some(m)
    }
}

type SharedRc = Rc<RefCell<Shared>>;

/// The scenes showing an engine's items, for the change hooks of what
/// they read ([`moved`], [`reshaped`]). A scene that goes is let go. The
/// pending records hold inherited state before a root's first scene exists.
#[derive(Default)]
pub(crate) struct Scenes {
    all: RefCell<Vec<std::rc::Weak<RefCell<Shared>>>>,
    pending: RefCell<Option<SharedRc>>,
    /// The root each scene shows: the windows there are. Read without
    /// borrowing a scene, which may be at work.
    roots: RefCell<Vec<(std::rc::Weak<RefCell<Shared>>, ObjectId)>>,
    /// The engine, once a grab was asked for ([`crate::grab`]): a scene
    /// that is dropped, which has no engine of its own, settles with it the
    /// grabs it would have taken.
    engine: RefCell<Option<ljos_engine::WeakEngine>>,
}

impl Scenes {
    fn add(&self, shared: &SharedRc) {
        let mut all = self.all.borrow_mut();
        if all
            .iter()
            .any(|w| std::ptr::eq(w.as_ptr(), Rc::as_ptr(shared)))
        {
            return;
        }
        all.retain(|w| w.strong_count() > 0);
        all.push(Rc::downgrade(shared));
    }

    /// The scenes still there, taken out of the list: a mark wakes the
    /// host, which may make or drop a scene.
    fn live(&self) -> SmallVec<[SharedRc; 2]> {
        self.all
            .borrow()
            .iter()
            .filter_map(std::rc::Weak::upgrade)
            .collect()
    }

    fn pending(&self) -> Option<SharedRc> {
        self.pending.borrow().clone()
    }

    /// `shared`'s scene shows `root` now, or nothing.
    fn set_root(&self, shared: &SharedRc, root: Option<ObjectId>) {
        let mut roots = self.roots.borrow_mut();
        roots
            .retain(|(w, _)| w.strong_count() > 0 && !std::ptr::eq(w.as_ptr(), Rc::as_ptr(shared)));
        if let Some(root) = root {
            roots.push((Rc::downgrade(shared), root));
        }
    }

    /// Whether a scene there still is shows `item`.
    pub(crate) fn shows(&self, engine: &Engine, item: ObjectId) -> bool {
        self.roots.borrow().iter().any(|(scene, root)| {
            scene.strong_count() > 0 && crate::live_input::is_in(engine, item, *root)
        })
    }

    /// `shared`'s scene is dropped: it shows no window from now on, and a
    /// grab of an item it showed that no scene shows now is settled empty,
    /// as no frame of it will. Its callback is queued for the engine's
    /// next turn, which wakes the host; no script runs in the drop.
    fn closed(&self, shared: &SharedRc, showed: impl Fn(ObjectId) -> bool) {
        self.set_root(shared, None);
        let engine = self.engine.borrow().as_ref().and_then(|w| w.upgrade());
        if let Some(engine) = engine {
            crate::grab::settle_unshown(&engine, showed);
        }
    }

    /// Queues `input` in the scene that shows `window`, which wakes its
    /// host. Whether one does.
    pub(crate) fn post(
        &self,
        engine: &Engine,
        window: ObjectId,
        input: crate::live_input::Input,
    ) -> bool {
        let shared = self.roots.borrow().iter().find_map(|(w, root)| {
            crate::live_input::is_in(engine, window, *root)
                .then(|| w.upgrade())
                .flatten()
        });
        let Some(shared) = shared else {
            return false;
        };
        mark(&shared, |s| s.posted.push((window, input)));
        true
    }

    fn pending_for_creation(&self) -> SharedRc {
        self.pending
            .borrow_mut()
            .get_or_insert_with(SharedRc::default)
            .clone()
    }

    fn take(&self, obj: ObjectId) -> Option<Marks> {
        let mut marks = self
            .pending
            .borrow_mut()
            .as_mut()?
            .borrow_mut()
            .forget(obj)?;
        // The pending queue this bit belonged to is gone. Adoption must
        // queue the scene's work instead of suppressing it as already done.
        marks.dirty = Dirty::empty();
        Some(marks)
    }

    fn forget_pending(&self, gone: &[ObjectId]) {
        let mut pending = self.pending.borrow_mut();
        if let Some(pending) = pending.as_mut() {
            for obj in gone {
                pending.borrow_mut().forget(*obj);
            }
        }
    }
}

/// An item's picture is wanted that was not ([`crate::item_picture`]):
/// each scene looks at its next frame whether it shows the reader. One at
/// work now sees the want as its frame ends.
pub(crate) fn pictures_wanted(e: &Engine) {
    for s in e.extension::<Scenes>().live() {
        let waker = {
            let Ok(mut s) = s.try_borrow_mut() else {
                continue;
            };
            s.pictures = true;
            if std::mem::replace(&mut s.dirty, true) {
                None
            } else {
                s.waker.clone()
            }
        };
        if let Some(w) = waker {
            w();
        }
    }
}

/// A Controller's host changed ([`crate::controller`]): its `updated`
/// runs in the next frame of every live scene. One at work now sees it as
/// its frame ends.
pub(crate) fn updates_wanted(e: &Engine) {
    for s in e.extension::<Scenes>().live() {
        let waker = {
            let Ok(mut s) = s.try_borrow_mut() else {
                continue;
            };
            if std::mem::replace(&mut s.dirty, true) {
                None
            } else {
                s.waker.clone()
            }
        };
        if let Some(w) = waker {
            w();
        }
    }
}

/// A grab of `item` is asked for ([`crate::grab`]): the scenes that show
/// it, and no other, take it at their next frame. One at work now sees
/// the grab as its frame ends; one that shows the item only once its
/// frame syncs it is dirty already.
pub(crate) fn grab_wanted(e: &Engine, item: ObjectId) {
    let scenes = e.extension::<Scenes>();
    scenes
        .engine
        .borrow_mut()
        .get_or_insert_with(|| e.downgrade());
    for s in scenes.live() {
        let shows = s.try_borrow().is_ok_and(|s| s.marks.contains(item));
        if shows {
            mark(&s, |_| {});
        }
    }
}

/// Whether a scene shows `top` as its root: the window an item under it
/// is in ([`crate::layer::window_item`]) is there.
pub(crate) fn shows_window(e: &Engine, top: ObjectId) -> bool {
    e.extension::<Scenes>()
        .roots
        .borrow()
        .iter()
        .any(|(w, r)| *r == top && w.strong_count() > 0)
}

/// Marks `obj` with `f` in each scene that shows it.
fn mark_shown(e: &Engine, obj: ObjectId, f: impl Fn(&mut Shared)) {
    for s in e.extension::<Scenes>().live() {
        if s.borrow().marks.contains(obj) {
            mark(&s, &f);
        }
    }
}

/// The change hook of an item's `children`, and of a Loader's `item` and
/// `status` (its item is shown only once it is made, `shown_children`):
/// what it shows is matched to them at the frame. A mark where an effect
/// cost each item a node and a run as it was made.
pub(crate) fn restructured(cx: &ljos_engine::Cx<'_>, _: PropIndex) {
    let obj = cx.this;
    mark_shown(cx.engine, obj, |s| s.set(obj, Dirty::STRUCTURE, |_| ()));
}

/// [`Engine::on_destroyed`]: a scene forgets the marks of each of `gone`
/// now, and the rest of what it showed of them before it adopts anything.
/// The engine may give a dead item's slot to a new item before the next
/// frame, and a record kept under the old id would then sit in the new
/// one's place. An item given marks as it was made under a shown parent
/// may die before it is ever adopted, and only this forgets it.
pub(crate) fn destroyed(e: &Engine, gone: &[ObjectId]) {
    let scenes = e.extension::<Scenes>();
    scenes.forget_pending(gone);
    for s in scenes.live() {
        let had = {
            let mut sh = s.borrow_mut();
            let before = sh.dead.len();
            for o in gone {
                if sh.forget(*o).is_some() {
                    sh.dead.push(*o);
                }
            }
            sh.dead.len() > before
        };
        if had {
            mark(&s, |_| ());
        }
    }
}

/// The children of `item` are as they were, but in another order to
/// read: a view's rows renumbered by a move. What shows them, and what
/// describes them, take them again at the frame.
pub(crate) fn reordered(e: &Engine, item: ObjectId) {
    mark_shown(e, item, |s| s.set(item, Dirty::STRUCTURE, |_| ()));
}

/// Per scene of the engine, whether its last step 7 left creation jobs
/// for a later frame. Each scene holds its own flag; a scene dropped
/// takes its share with it.
#[derive(Default)]
struct IncubationLeft(RefCell<Vec<std::rc::Weak<Cell<bool>>>>);

/// Whether something asked to be made is not made yet: a job waiting for
/// a scene's next step 7, or one a scene's step began and left for a
/// later frame. Not tracked: a frame runs while it is true.
pub fn incubating(engine: &Engine) -> bool {
    engine.has_incubations()
        || engine
            .extension::<IncubationLeft>()
            .0
            .borrow()
            .iter()
            .any(|left| left.upgrade().is_some_and(|left| left.get()))
}

/// [`Engine::on_incubated`]: the item an incubation made, left out of its
/// parent while it was half made, is shown now.
pub(crate) fn incubated(e: &Engine, made: ObjectId) {
    if let Some(p) = e.visual_parent(made) {
        mark_shown(e, p, |s| s.set(p, Dirty::STRUCTURE, |_| ()));
    }
}

/// `item` is described to assistive technology now, or no longer
/// ([`crate::first_read`]): its parent's list of children is read again.
pub(crate) fn described(e: &Engine, item: ObjectId) {
    if e.is_alive(item) {
        e.untrack(|| incubated(e, item));
    }
}

/// The change hook of an item's `x` and `y`: its place is read at the
/// frame. A mark where an effect each item cost a node and, as it moved,
/// a run.
pub(crate) fn moved(cx: &ljos_engine::Cx<'_>, _: PropIndex) {
    let obj = cx.this;
    mark_shown(cx.engine, obj, |s| s.placed.push(obj));
}

/// How many times a `cursorShape` has changed: a scene whose pointer is
/// still works its cursor out again at the frame when this moved on.
#[derive(Default)]
struct CursorShapes(std::cell::Cell<u64>);

/// The change hook of a MouseArea's or a pointer handler's `cursorShape`:
/// a shape that changes under a pointer that stays shows at once, as on
/// qml6. Every scene is woken; it looks again only if its pointer is in it.
pub(crate) fn cursor_shape_changed(cx: &ljos_engine::Cx<'_>, _: PropIndex) {
    let changes = cx.engine.extension::<CursorShapes>();
    changes.0.set(changes.0.get() + 1);
    for s in cx.engine.extension::<Scenes>().live() {
        wake(&s);
    }
}

/// The hook of a Rectangle's border, whose width and alignment its paint
/// does not follow by a graph value each: it is read again in each scene
/// that shows the rectangle.
pub(crate) fn border_changed(cx: &ljos_engine::Cx<'_>, _: PropIndex) {
    let (e, obj) = (cx.engine, cx.this);
    for s in e.extension::<Scenes>().live() {
        if s.borrow().marks.contains(obj) {
            e.untrack(|| content_effect(e, obj, Kind::Rectangle, &s));
        }
    }
}

/// The change hook of what an item's [`Geom`] reads: it is read again at
/// the frame.
pub(crate) fn reshaped(cx: &ljos_engine::Cx<'_>, p: PropIndex) {
    let obj = cx.this;
    mark_shown(cx.engine, obj, |s| s.set(obj, Dirty::GEOM, |_| ()));
    if p == crate::item::Item::WIDTH.index || p == crate::item::Item::HEIGHT.index {
        crate::anchors::size_changed(cx.engine, obj, p);
    }
}

/// The change hook of an item's `visible`: its geometry is read again at
/// the frame, and what it inherits is passed on at once. A script that
/// hides an item and reads a child's `visible` next reads false, as on
/// Qt, so this cannot wait for the frame.
pub(crate) fn visible_changed(cx: &ljos_engine::Cx<'_>, p: PropIndex) {
    let _hold = cx.engine.hold_change_observers(cx.this, p);
    crate::item::window_visible_changed(cx.engine, cx.this);
    reshaped(cx, p);
    told_inherited(cx.engine, cx.this, p);
    if cx.engine.peek(cx.this, p).to_boolean()
        && let Err(err) = crate::item::shown(cx.engine, cx.this)
    {
        cx.engine.log(
            LogLevel::Warning,
            SCENE_CATEGORY,
            format!("cannot follow the visible children: {err}"),
        );
    }
}

/// The change hook of an item's `enabled`: passed on at once, as
/// [`visible_changed`] is.
pub(crate) fn enabled_changed(cx: &ljos_engine::Cx<'_>, p: PropIndex) {
    told_inherited(cx.engine, cx.this, p);
}

/// A completed item takes what its parent passes on before its QML
/// completion handlers and its owner's delegate-added signal run.
pub(crate) fn completed(e: &Engine, obj: ObjectId) {
    let needed = e.untrack(|| {
        let mut at = Some(obj);
        while let Some(o) = at {
            if !e.read(o, Item::VISIBLE.index).to_boolean()
                || !e.read(o, Item::ENABLED.index).to_boolean()
            {
                return true;
            }
            at = e.visual_parent(o);
        }
        false
    });
    if needed {
        inherited(e, obj, true, true);
    }
}

/// [`inherited`] from `p`'s change hook.
fn told_inherited(e: &Engine, obj: ObjectId, p: PropIndex) {
    if !recorded(e, obj) && is_completed(e, obj) {
        // An item no scene has a record of yet, made by a script that goes
        // on reading it, turned off: it is prepared as it would have been
        // had it completed off, or a child recorded under it, whose own
        // change took a cover from it, would never be told it turned on.
        // One still being made is prepared as it completes, once what
        // listens to its children is connected and can be told.
        completed(e, obj);
        return;
    }
    inherited_as(e, obj, true, false, Some(p));
}

pub(crate) fn is_completed(e: &Engine, obj: ObjectId) -> bool {
    e.flags(obj)
        .is_some_and(|f| f.contains(ljos_engine::ObjectFlags::COMPLETED))
}

/// The `visible` an item was given, which a hidden ancestor's cover keeps
/// unseen ([`inherit`]). A positioner or a layout goes by it, so one out
/// of sight measures what it would shown (Qt documents `visible` as both
/// the item's own and inherited; its positioners leave out the former).
pub(crate) fn own_visible(e: &Engine, obj: ObjectId) -> bool {
    if let Some(v) = e.covered_value(obj, Item::VISIBLE.index) {
        return v.to_boolean();
    }
    // A covered binding does not run, so the value it had as the cover
    // went on stands for it.
    let scenes = e.extension::<Scenes>();
    let covered = |s: &SharedRc| {
        s.borrow()
            .marks
            .get(obj)
            .and_then(|m| m.inherit.visible.map(|_| m.inherit.own_visible))
    };
    let pending = scenes.pending().and_then(|s| covered(&s));
    pending
        .or_else(|| scenes.live().iter().find_map(covered))
        .unwrap_or_else(|| e.read(obj, Item::VISIBLE.index).to_boolean())
}

/// Whether a scene, or the pending records, keep inherited state of `obj`.
fn recorded(e: &Engine, obj: ObjectId) -> bool {
    let scenes = e.extension::<Scenes>();
    scenes
        .pending()
        .is_some_and(|s| s.borrow().marks.contains(obj))
        || scenes.live().iter().any(|s| s.borrow().marks.contains(obj))
}

/// `obj` was given another visual parent: it takes what the new one
/// passes on, before whoever moved it reads it.
pub(crate) fn reparented(e: &Engine, obj: ObjectId) {
    if e.flags(obj)
        .is_some_and(|f| f.contains(ljos_engine::ObjectFlags::DESTRUCTION_TOLD))
    {
        return;
    }
    // One that no scene has yet, shown nowhere before, is hidden by a
    // parent that is, before that counts it among its visible children. One
    // still being made is hidden as it completes ([`completed`]). The
    // parent's `visible` is taken as it stands, so none of its bindings
    // runs for this.
    let hidden = |p| {
        shows(e, p) && !e.peek(p, Item::VISIBLE.index).to_boolean() && !crate::item::is_window(e, p)
    };
    let new = is_completed(e, obj) && e.visual_parent(obj).is_some_and(hidden) && !recorded(e, obj);
    inherited(e, obj, new, new);
}

/// A container took the window `win`, or gave it back
/// ([`crate::item::window_contained_changed`]).
pub(crate) fn contained_changed(e: &Engine, win: ObjectId) {
    mark_shown(e, win, |s| s.contained.push(win));
    reparented(e, win);
}

/// In each scene that shows `obj`, it takes again what its parent passes
/// on: its own value may have changed under a hidden parent, or the parent
/// may be another. With `down`, so do its children, and what is under them
/// as far as a value changes ([`pass_down`]).
fn inherited(e: &Engine, obj: ObjectId, down: bool, prepare: bool) {
    inherited_as(e, obj, down, prepare, None);
}

/// [`inherited`]; `told` is the property whose change hook asks. A change
/// [`pass_down`] made it passes on itself, so that hook only asks for the
/// item's stack to be looked at again, as any hook does of a busy item.
fn inherited_as(e: &Engine, obj: ObjectId, down: bool, prepare: bool, told: Option<PropIndex>) {
    let _phase = e.enter_phase(ljos_engine::Phase::Inherit);
    let scenes = e.extension::<Scenes>();
    let run = |shared: &RefCell<Shared>, pending: bool| {
        if told.is_some_and(|p| took_passing_on(obj, p, shared)) {
            return;
        }
        inherit(e, obj, shared);
        if down {
            pass_down(e, obj, shared, prepare, pending);
        }
    };
    let pending = scenes.pending();
    let pending_has = pending
        .as_ref()
        .is_some_and(|s| s.borrow().marks.contains(obj));
    if prepare && pending_has {
        run(pending.as_ref().unwrap(), true);
        return;
    }
    let mut live = scenes.live();
    live.retain(|s| {
        if prepare {
            prepare_inherited(e, obj, s, false)
        } else {
            s.borrow().marks.contains(obj)
        }
    });
    for s in &live {
        run(s, false);
    }
    if prepare {
        if live.is_empty() {
            let pending = scenes.pending_for_creation();
            if prepare_inherited(e, obj, &pending, true) {
                run(&pending, true);
            }
        }
    } else if let Some(pending) = pending.as_ref() {
        // A child completes before its parent, so it may have a pending
        // record beside the one a scene prepared, until adoption merges
        // them. Its own change reaches only the scene's: a cover it put
        // in the pending record would be one no pass of the scene takes
        // off, and adoption would carry it there. A reparent still sets
        // both right, so neither carries a cover the new parent lifts.
        if pending_has && (live.is_empty() || told.is_none()) {
            run(pending, true);
        } else if down && !live.is_empty() && holds_a_child(e, obj, pending) {
            // Its children's pending records may hold a cover it gave them
            // before a scene had it; only a pass there takes that off.
            pass_down(e, obj, pending, false, true);
        }
    }
}

/// Whether `shared` has a record of one of `obj`'s visual children.
fn holds_a_child(e: &Engine, obj: ObjectId, shared: &RefCell<Shared>) -> bool {
    let s = shared.borrow();
    e.visual_children(obj).iter().any(|&c| s.marks.contains(c))
}

/// Gives an item under an adopted parent its inheritance state before the
/// render tree adopts it, so creation and delegate signals read it too.
/// Before the first scene exists, pending records follow the real parent
/// chain even when the parent has not completed yet.
fn prepare_inherited(e: &Engine, obj: ObjectId, shared: &RefCell<Shared>, pending: bool) -> bool {
    let mut s = shared.borrow_mut();
    if s.marks.contains(obj) {
        return true;
    }
    let parent = e.visual_parent(obj);
    if (!pending && !parent.is_some_and(|p| s.marks.contains(p))) || !shows(e, obj) {
        return false;
    }
    let mut marks = Marks::new();
    marks.inherit.mouse_area = ItemClass::of(e, obj).is_some_and(|c| c.mouse_area);
    s.marks.insert(obj, marks);
    true
}

/// Whether [`pass_down`] is passing on the change of `p` of `obj`.
fn took_passing_on(obj: ObjectId, p: PropIndex, shared: &RefCell<Shared>) -> bool {
    let mut s = shared.borrow_mut();
    let Some(i) = s.marks.get_mut(obj).map(|m| &mut m.inherit) else {
        return false;
    };
    let passing = if p == Item::VISIBLE.index {
        &mut i.passing_visible
    } else {
        &mut i.passing_enabled
    };
    if !std::mem::take(passing) {
        return false;
    }
    i.again = true;
    true
}

/// Where [`pass_down`] is with one item.
#[derive(Clone, Copy, PartialEq)]
enum PassStep {
    /// What it was called for: its change is its caller's to tell.
    Top,
    Visible,
    Enabled,
    /// Its children, whether or not it changed: new ones are being
    /// prepared, or it is a `MouseArea`, whose `enabled` they skip.
    Below,
    Settle,
}

/// One level of [`pass_down`], in place of a call: going down through each
/// change hook, inside the flush of the level above, left a binding or a
/// handler far down no stack to run on.
struct Pass<'e> {
    obj: ObjectId,
    step: PassStep,
    /// [`inherit_begin`] gave it to this pass; if not, whoever is busy with
    /// it goes round again.
    begun: Option<InheritBegun>,
    /// New items below it are being prepared.
    prepare: bool,
    children: Vec<ObjectId>,
    next: usize,
    /// Whether those children prepare what is new below them.
    children_prepare: bool,
    /// Its children are being given what it changed to. What its change
    /// reached waits on the queue below until they have been told theirs,
    /// as Qt tells the deepest first.
    below: Option<ljos_reactive::LevelGuard<'e, Value>>,
    /// What it changed, while its hook has not asked for it.
    passing: Option<PropIndex>,
    last: PropIndex,
}

impl<'e> Pass<'e> {
    fn new(obj: ObjectId, step: PassStep, begun: Option<InheritBegun>, prepare: bool) -> Self {
        Self {
            obj,
            step,
            begun,
            prepare,
            children: Vec::new(),
            next: 0,
            children_prepare: false,
            below: None,
            passing: None,
            last: Item::VISIBLE.index,
        }
    }

    fn of(e: &Engine, obj: ObjectId, shared: &RefCell<Shared>, prepare: bool) -> Self {
        let begun = inherit_begin(e, obj, shared);
        let step = if begun.is_some() {
            PassStep::Visible
        } else {
            PassStep::Below
        };
        Self::new(obj, step, begun, prepare)
    }

    /// Whether it has children to go on to.
    fn go_below(&mut self, e: &'e Engine, prepare: bool, since: ljos_reactive::Change) -> bool {
        self.children = e.visual_children(self.obj);
        self.next = 0;
        self.children_prepare = prepare;
        if self.children.is_empty() {
            return false;
        }
        self.below = Some(e.own_queue(since));
        true
    }

    /// Goes on with the item, whose children have been told what it last
    /// passed on. False when what it did has to be told first.
    fn step(&mut self, e: &'e Engine, shared: &RefCell<Shared>) -> bool {
        match self.step {
            PassStep::Visible | PassStep::Enabled => {
                let (p, next) = if self.step == PassStep::Visible {
                    (Item::VISIBLE.index, PassStep::Enabled)
                } else {
                    (Item::ENABLED.index, PassStep::Below)
                };
                self.step = next;
                let mouse_area = self.begun.is_some_and(|b| b.mouse_area);
                let before = e.read(self.obj, p).to_boolean();
                let since = e.changes_so_far();
                inherit_prop(e, self.obj, p, shared, mouse_area, &mut self.last);
                if e.read(self.obj, p).to_boolean() == before {
                    return true;
                }
                self.passing = Some(p);
                set_passing(self.obj, p, shared, true);
                self.go_below(e, false, since)
            }
            PassStep::Below => {
                self.step = PassStep::Settle;
                let mouse_area = shared
                    .borrow()
                    .marks
                    .get(self.obj)
                    .is_some_and(|m| m.inherit.mouse_area);
                if self.prepare || mouse_area {
                    self.go_below(e, self.prepare, e.changes_so_far());
                }
                true
            }
            PassStep::Settle | PassStep::Top => false,
        }
    }
}

fn set_passing(obj: ObjectId, p: PropIndex, shared: &RefCell<Shared>, on: bool) {
    if let Some(m) = shared.borrow_mut().marks.get_mut(obj) {
        if p == Item::VISIBLE.index {
            m.inherit.passing_visible = on;
        } else {
            m.inherit.passing_enabled = on;
        }
    }
}

/// The children of `obj`, and theirs as far as anything changes, take what
/// they inherit. An item's value changes before its children's and what it
/// reached runs after theirs, one subtree after the other, as on Qt: in one
/// batch from an item down to the first that has nothing further down, so
/// nothing is told on the way, and each with a queue of its own to wait on.
/// What runs does so from here, however deep the item it is about.
fn pass_down(e: &Engine, obj: ObjectId, shared: &RefCell<Shared>, prepare: bool, pending: bool) {
    let children = e.visual_children(obj);
    if children.is_empty() {
        return;
    }
    let mut top = Pass::new(obj, PassStep::Top, None, prepare);
    top.children = children;
    top.children_prepare = prepare;
    // What the hook is told of is the last change counted; one that prepares
    // new items comes of none.
    let now = e.changes_so_far();
    top.below = Some(e.own_queue(if prepare { now } else { now.wrapping_sub(1) }));
    let mut passes = vec![top];
    while !passes.is_empty() {
        e.batch(|| {
            while let Some(at) = passes.last_mut() {
                if let Some(&c) = at.children.get(at.next) {
                    at.next += 1;
                    let prepare = at.children_prepare;
                    let present = if prepare {
                        prepare_inherited(e, c, shared, pending)
                    } else {
                        shared.borrow().marks.contains(c)
                    };
                    if present {
                        passes.push(Pass::of(e, c, shared, prepare));
                    }
                } else if at.below.is_some() || !at.step(e, shared) {
                    return;
                }
            }
        });
        let at = passes.last_mut().expect("the batch leaves one to finish");
        at.below = None;
        at.children = Vec::new();
        at.next = 0;
        if at.step == PassStep::Top {
            // What the top's change reached is run by the flush its hook
            // is told in, or waits for the batch it came in.
            passes.pop();
            continue;
        }
        // Tells what the item changed, now that all below it know.
        e.batch(|| ());
        if let Some(p) = at.passing.take() {
            set_passing(at.obj, p, shared, false);
        }
        if at.step == PassStep::Settle {
            if let Some(begun) = at.begun {
                inherit_settle(e, at.obj, shared, begun, 1, at.last);
            }
            passes.pop();
        }
    }
}

/// [`moved`] for what a place reads beside `x` and `y`: whether the
/// Flickable `obj` is the content of moves.
pub(crate) fn place_again(e: &Engine, obj: ObjectId) {
    mark_shown(e, obj, |s| s.placed.push(obj));
}

/// [`reshaped`] for what a geometry reads beside the item's own
/// properties: whether a Flipable shows the side `obj` is.
pub(crate) fn reshape_again(e: &Engine, obj: ObjectId) {
    mark_shown(e, obj, |s| s.set(obj, Dirty::GEOM, |_| ()));
}

/// The fingerprint of the pictures a `MultiEffect` was given, and the
/// snapshots they were drawn from.
type EffectPictures = (u64, Vec<FrameSnapshot>);

/// What a `ShaderEffectSource` was last given of its source.
struct SourcePicture {
    /// The fingerprint of the snapshot it was made from, which is held as
    /// `effect_base`'s are.
    print: u64,
    _snap: FrameSnapshot,
    image: Option<ImageHandle>,
    /// The `scheduleUpdate()` count it was taken for.
    update: i32,
    /// The frame it was taken in. A layer that is not live keeps the
    /// picture its first frame ends with: an item nothing showed until it
    /// was sampled has what it paints installed later in that frame.
    frame: u64,
    /// What a ShaderEffectSource that is not live and is in its own source
    /// painted before that frame, which is what its picture has of itself.
    own: Option<Arc<DisplayList>>,
}

/// Records a change; calls the waker on the clean-to-dirty edge only.
fn mark(shared: &RefCell<Shared>, f: impl FnOnce(&mut Shared)) {
    let waker = {
        let mut s = shared.borrow_mut();
        f(&mut s);
        if std::mem::replace(&mut s.dirty, true) {
            None
        } else {
            s.waker.clone()
        }
    };
    // Called unborrowed: the host may call back into the scene.
    if let Some(w) = waker {
        w();
    }
}

/// [`mark`] for the engine's wake, which may come while the scene itself
/// is at work (an object destroyed): then the frame under way sees what
/// is due.
fn wake(shared: &SharedRc) {
    let waker = {
        let Ok(mut s) = shared.try_borrow_mut() else {
            return;
        };
        if std::mem::replace(&mut s.dirty, true) {
            None
        } else {
            s.waker.clone()
        }
    };
    if let Some(w) = waker {
        w();
    }
}

thread_local! {
    /// The scenes of this thread, of every engine: one text engine lays out
    /// the texts of them all.
    static ON_THREAD: RefCell<Vec<std::rc::Weak<RefCell<Shared>>>> =
        const { RefCell::new(Vec::new()) };
}

/// The fonts of the thread's text engine changed: every scene that shows
/// something asks for a frame, which lays its texts out in them
/// ([`QuickScene::follow_text_engine`]). One that shows nothing yet looks
/// at them on its first frame.
pub(crate) fn fonts_changed() {
    // Out of the list before any is woken: a host may make a scene then.
    let scenes: SmallVec<[SharedRc; 2]> = ON_THREAD.with(|all| {
        let mut all = all.borrow_mut();
        all.retain(|w| w.strong_count() > 0);
        all.iter().filter_map(std::rc::Weak::upgrade).collect()
    });
    for s in &scenes {
        if s.try_borrow().is_ok_and(|s| s.marks.len() > 0) {
            wake(s);
        }
    }
}

/// The covers that make `visible`/`enabled` read false under a hidden or
/// disabled ancestor. Every item under one has them, whatever its own
/// value: a write of its own value while covered is kept under the cover
/// and changes nothing that reads it, as on Qt.
#[derive(Clone, Copy, Debug, Default)]
struct Inherit {
    visible: Option<OverrideId>,
    enabled: Option<OverrideId>,
    /// Its own `visible` was true when the cover went on, so it stays in
    /// the tree under it (see `apply_geometry`).
    own_visible: bool,
    /// A `MouseArea`, whose `enabled` is its own ([`inherit`]).
    mouse_area: bool,
    /// [`inherit`] is changing the item's stack, whose change hook asks
    /// for it again.
    busy: bool,
    /// It was asked for while busy: a change to the stack flushes the
    /// graph, and what ran in it (an ancestor shown) may have changed
    /// what the item inherits.
    again: bool,
    /// [`pass_down`] made this change of `visible` and passes it on.
    passing_visible: bool,
    /// [`pass_down`] made this change of `enabled` and passes it on.
    passing_enabled: bool,
}

impl Inherit {
    /// Whether the item reads not visible only because an ancestor is
    /// hidden: its own value was true when the cover went on.
    fn covers_shown(&self) -> bool {
        self.visible.is_some() && self.own_visible
    }
}

/// What the scene keeps of one item it shows ([`Records`]): one record in
/// place of a map per concern, each of which an item joined and left.
struct Record {
    node: NodeId,
    class: ItemClass,
    /// The item this one was adopted under; `None` for the root.
    parent: Option<ObjectId>,
    /// The effect made with it, if its kind follows one: a Text's follow
    /// effect, a Row's or Column's told polish effect, or a layout's or
    /// Canvas's polish effect.
    effect: Option<GraphNode>,
    /// It is on screen and its paint is followed: by `content_effect`, or
    /// for a Text by its follow effect, which reads all its paint does.
    painting: bool,
    content_effect: Option<GraphNode>,
    paint: Option<Paint>,
    size: kurbo::Size,
    /// The last geometry and place applied; the node's transform takes
    /// both, and either may change alone.
    geom: Option<Geom>,
    place: Place,
    /// The map of the item's `transform` list, and the effect that follows
    /// it: made only for an item whose list has entries. Boxed, as few
    /// items have one: the identity where it is `None`.
    list: Option<Box<crate::transform::Projective>>,
    list_effect: Option<GraphNode>,
    /// The [`QuickScene::places_read`] that last read its place.
    place_read: u64,
    /// Adopted under a Flickable, so it may be its content item: that one
    /// is the Flickable's child from when it is made. No other item asks
    /// whether its Flickable moves.
    may_scroll: bool,
}

impl Record {
    fn list(&self) -> &crate::transform::Projective {
        self.list
            .as_deref()
            .unwrap_or(&crate::transform::Projective::IDENTITY)
    }

    /// Keeps the box an item's list was given, as a list that moves (a
    /// `Rotation`'s angle) is set every frame.
    fn set_list(&mut self, list: crate::transform::Projective) {
        match &mut self.list {
            Some(had) => **had = list,
            None if list == crate::transform::Projective::IDENTITY => {}
            None => self.list = Some(Box::new(list)),
        }
    }
}

/// Where an item is in its parent: `x` and `y`, and whether it is drawn
/// on the nearest whole device pixel (the content of a moving Flickable:
/// a scrolled frame then moves what the window shows by whole pixels).
type Place = (f64, f64, bool);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Grab {
    Mouse(ObjectId),
    Tap(ObjectId),
    /// An item another crate registered ([`crate::register_pointer_item`]).
    Item(ObjectId),
}

#[derive(Debug, Default)]
struct PointerState {
    grab: Option<Grab>,
    /// The item that passed the press on ([`crate::register_pointer_portal`])
    /// and the item it showed under it: the events that follow are mapped
    /// through it while the press is held.
    portal: Option<(ObjectId, ObjectId)>,
    /// TapHandlers with a passive grab (`DragThreshold` policy).
    passive: Vec<ObjectId>,
    /// The same, and those of them whose tap was cancelled: as in Qt they
    /// watch the point until it comes up.
    watched: Vec<ObjectId>,
    press_pos: kurbo::Point,
    /// The nested window it was in, if in one: whose popups hear of it.
    press_window: Option<ObjectId>,
    /// The grabbing MouseArea accepted `doubleClicked` on this press.
    double: bool,
    last_click: Option<(ObjectId, Time, kurbo::Point)>,
    /// Last tap per handler: time, position, button, count.
    taps: HashMap<ObjectId, (Time, kurbo::Point, MouseButtons, i32)>,
    hovered: Vec<ObjectId>,
    /// The hovered items of [`crate::register_pointer_item`] types.
    item_hovered: Vec<ObjectId>,
    /// The buttons held after the last pointer event.
    held: MouseButtons,
    /// A grabbing MouseArea that left the scene: it is told it was
    /// canceled once the scene is settled.
    lost: Option<ObjectId>,
    /// The `Qt.CursorShape` the pointer shows.
    cursor: i32,
    /// The cursor is a TableView's over the end of a column or row, which
    /// it keeps while a button is held.
    cursor_resizes: bool,
    /// The [`CursorShapes`] count the cursor was worked out at.
    cursor_shapes: u64,
    /// Where the pointer is over the scene; none once it has left.
    at: Option<kurbo::Point>,
    /// What is under the pointer at the frame it was found in, topmost
    /// first: what the cursor is worked out from.
    hits: Vec<ObjectId>,
    hits_at: Option<(kurbo::Point, u64)>,
    /// The item a right-click no one else took asks for its context menu
    /// when the button comes up, as in Qt.
    context: Option<ObjectId>,
}

/// What a scene keeps, for a tool that shows where memory went. Counts
/// are exact; `bytes` is an estimate.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SceneMemory {
    /// Items the scene shows.
    pub items: usize,
    pub tree: ljos_render::TreeMemory,
    /// The tree's and the scene's own tables.
    pub bytes: usize,
}

/// An item tree, its render tree, and the frame pipeline between them.
pub struct QuickScene {
    tree: RenderTree,
    shared: SharedRc,
    items: Records<Record>,
    by_node: SecondaryMap<NodeId, ObjectId>,
    /// `Shared::placed` of the last frame, kept for its capacity.
    placed: Vec<ObjectId>,
    /// How many frames read places.
    places_read: u64,
    /// Each `MultiEffect` as read, before it is given the pictures of a
    /// source or a mask the scene draws, and a fingerprint of the pictures
    /// it was given with what they were made from (held, so no display
    /// list they name is freed and its address taken by another).
    effect_base: HashMap<ObjectId, (crate::effects::EffectPaint, Option<EffectPictures>)>,
    /// Each `ShaderEffectSource` as read, and the fingerprint, snapshot
    /// and picture of its source it was last given.
    source_base: HashMap<ObjectId, (crate::shader_effect::SourcePaint, Option<SourcePicture>)>,
    /// Each item whose layer a `ShaderEffect` samples, as it is sampled
    /// (showing its picture), and what it was last taken from.
    layer_base: HashMap<ObjectId, (crate::shader_effect::SourcePaint, Option<SourcePicture>)>,
    /// The source items a `ShaderEffectSource` hides (`hideSource`): not
    /// shown in the tree, whatever `visible` says.
    hidden: FxHashSet<ObjectId>,
    /// The rows views made and do not show (`views::cull`), and the
    /// generation of that they were read at.
    culled: (FxHashSet<ObjectId>, u64),
    /// The delegates waiting in views' pools (`views::cull::pool`): not
    /// shown and not hit, whatever `visible` says. Read with `culled`.
    pooled: FxHashSet<ObjectId>,
    root: Option<ObjectId>,
    /// The engine's scenes, once this one showed a root: told when it is
    /// dropped, which has no engine to tell.
    scenes: Option<Rc<Scenes>>,
    /// The layer above the root item (`crate::layer`), once one was made.
    layer: Option<ObjectId>,
    /// The windows drawn as windows of their own in this tree that have a
    /// layer, each with its layer, which hangs from the window's node.
    nested: Vec<(ObjectId, ObjectId)>,
    viewport: kurbo::Rect,
    scale_factor: f32,
    frame: u64,
    snapshot: Option<Arc<FrameSnapshot>>,
    /// What the backdrops of each new picture cost, while someone counts.
    backdrop_tally: Option<(ljos_render::BackdropTally, Vec<ljos_render::BackdropFrame>)>,
    /// The root `snapshot` was composed with: a picture of a root the
    /// scene has since replaced finds none of the new one's items.
    pictured: Option<ObjectId>,
    /// The painted nodes and the item generation the content effects were
    /// last matched to. A frame that changes what nodes paint but not
    /// which leaves them as they are, without a look at every item.
    content_synced: (Vec<NodeId>, u64),
    /// Moves when an item joins or leaves the scene, or an effect is read.
    items_gen: u64,
    /// Items the content effects were matched against, for tests.
    content_looked: u64,
    /// The items last matched as shown: with the same items, a frame
    /// that scrolls looks only at those that came or went.
    content_shown: FxHashSet<ObjectId>,
    /// The items under an effect's source, and the item generation and
    /// sources they were found at.
    under_sources: (u64, Vec<ObjectId>, FxHashSet<ObjectId>),
    /// Item pictures ([`crate::item_picture`]) drawn here: the hidden node
    /// that holds the trees not in the window, their top items, the items
    /// drawn, and the count of wants last looked at.
    picture_holder: Option<NodeId>,
    picture_roots: Vec<ObjectId>,
    picture_items: Vec<ObjectId>,
    pictures_seen: u64,
    /// The grabs ([`crate::grab`]) this frame takes, and their items, which
    /// are drawn for it even while hidden.
    grabs: Vec<crate::grab::Grab>,
    grab_items: Vec<ObjectId>,
    /// The UI thread's text engine, and the font generation the Texts
    /// were last laid out under.
    text: SharedTextEngine,
    text_generation: u64,
    timers: Option<TimerHook>,
    next_timer: Option<Time>,
    pointer: PointerState,
    /// For the watchers of input ([`crate::watch_input`]).
    pub(crate) watch: crate::live_input::SceneWatch,
    pub(crate) touch: crate::touch::Touches,
    /// Creation jobs of asynchronous Loaders, run a slice per frame.
    incubator: Scheduler<()>,
    /// Whether [`Self::incubator`] has jobs left, as [`incubating`] reads
    /// it; registered with the engine at the first step 7.
    incubation_left: Option<Rc<Cell<bool>>>,
    /// What the creation jobs of the last frame that ran any cost, until a
    /// development tool takes it (`take_incubation_report`).
    incubation: Option<ljos_runtime::FrameReport>,
    /// What a frame gives the creation jobs: [`INCUBATION_BUDGET`], less
    /// on a display faster than 60 Hz (`set_refresh_rate`).
    incubation_budget: Duration,
    /// The accessibility tree; idle unless an assistive technology listens.
    pub(crate) a11y: A11yPass,
    /// The engine's picture store, known from the first frame on, so that
    /// `needs_frame` sees decoded pictures waiting to be shown.
    images: Option<Rc<crate::image::ImageStore>>,
    /// Tells this scene's display scale from another's in the picture
    /// store, which makes drawings at the largest.
    id: u64,
    /// The engine's platform, for the same reason: answers of dialogs,
    /// downloads and the settings writer wait there.
    platform: Option<Rc<ljos_platform::Platform>>,
    /// Whether it hears what Animators show (once per scene).
    watching_shown: bool,
    /// What [`QuickScene::set_window_active`] was last told, kept for a
    /// root shown after it: a host that knows its window has no keyboard
    /// yet says so before the root is shown, and the root's window never
    /// has active focus to lose.
    pub(crate) window_active: bool,
    /// The root [`QuickScene::replace_root`] lets go of, while it does:
    /// what it owns is destroyed next and is not given back what the
    /// scene gave it.
    going: Option<ObjectId>,
    /// The frames' times added up while a timeline records
    /// (frame_times.rs); `None`, and no frame reads a clock for it.
    pub(crate) timing: Option<crate::frame_times::FrameTimes>,
    /// Input reached the scene since the last frame, while timed.
    pub(crate) saw_input: std::cell::Cell<bool>,
}

impl Drop for QuickScene {
    fn drop(&mut self) {
        if let Some(images) = &self.images {
            images.forget_scene(self.id);
        }
        if let Some(scenes) = self.scenes.take() {
            scenes.closed(&self.shared, |item| self.items.contains(item));
        }
    }
}

impl std::fmt::Debug for QuickScene {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("QuickScene")
            .field("root", &self.root)
            .field("items", &self.items.len())
            .field("viewport", &self.viewport)
            .field("frame", &self.frame)
            .finish_non_exhaustive()
    }
}

impl QuickScene {
    /// An empty scene showing `viewport` (logical pixels).
    #[allow(deprecated)]
    pub fn new(viewport: kurbo::Size) -> Self {
        let shared = SharedRc::default();
        ON_THREAD.with(|all| {
            let mut all = all.borrow_mut();
            all.retain(|w| w.strong_count() > 0);
            all.push(Rc::downgrade(&shared));
        });
        let weak = Rc::downgrade(&shared);
        let a11y = A11yPass::new(Rc::new(move || {
            if let Some(s) = weak.upgrade() {
                mark(&s, |_| {});
            }
        }));
        QuickScene {
            tree: RenderTree::new(),
            shared,
            items: Records::default(),
            by_node: SecondaryMap::new(),
            placed: Vec::new(),
            places_read: 0,
            effect_base: HashMap::new(),
            source_base: HashMap::new(),
            layer_base: HashMap::new(),
            hidden: FxHashSet::default(),
            culled: (FxHashSet::default(), 0),
            pooled: FxHashSet::default(),
            root: None,
            scenes: None,
            layer: None,
            nested: Vec::new(),
            viewport: kurbo::Rect::from_origin_size((0.0, 0.0), viewport),
            scale_factor: 1.0,
            backdrop_tally: None,
            frame: 0,
            snapshot: None,
            pictured: None,
            content_synced: (Vec::new(), 0),
            items_gen: 1,
            content_looked: 0,
            content_shown: FxHashSet::default(),
            under_sources: (0, Vec::new(), FxHashSet::default()),
            picture_holder: None,
            picture_roots: Vec::new(),
            picture_items: Vec::new(),
            pictures_seen: 0,
            grabs: Vec::new(),
            grab_items: Vec::new(),
            text_generation: text::text_engine().borrow().generation(),
            text: text::text_engine(),
            timers: None,
            next_timer: None,
            pointer: PointerState::default(),
            watch: crate::live_input::SceneWatch::default(),
            touch: crate::touch::Touches::default(),
            incubator: Scheduler::new(),
            incubation_left: None,
            incubation: None,
            incubation_budget: INCUBATION_BUDGET,
            a11y,
            images: None,
            id: {
                static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
                NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
            },
            platform: None,
            watching_shown: false,
            window_active: true,
            going: None,
            timing: None,
            saw_input: std::cell::Cell::new(false),
        }
    }

    /// Shows `root` and everything under it, replacing any previous root.
    /// A root it cannot show leaves the scene as it was, the previous root
    /// shown.
    pub fn set_root(&mut self, engine: &Engine, root: ObjectId) -> Result<(), EngineError> {
        if !crate::roots::lasts(engine, root) {
            return Err(EngineError::dead(root));
        }
        if !is_item(engine, root) {
            return Err(EngineError::WrongType {
                ty: engine
                    .meta_of(root)
                    .map_or_else(|| "?".to_owned(), |m| m.name.to_string()),
                expected: "Item".into(),
            });
        }
        let top = self.tree.root();
        let old = self.root;
        // The new tree is adopted beside the old one and the old one goes
        // only once it is: undoing a part-made adoption puts nothing of the
        // old one back. Where one tree holds the other, the old one goes
        // first, as the new one shows some of what it shows.
        let nested =
            old.is_some_and(|o| self.items.contains(root) || shown_within(engine, o, root));
        if nested && let Some(old) = self.root.take() {
            self.forget_root(engine, old);
        }
        if let Err(err) = self.adopt(engine, root, None, top, 0) {
            self.unadopt(engine, root, true);
            if nested && let Some(old) = old {
                let going = self.going.take();
                if self.adopt(engine, old, None, top, 0).is_ok() {
                    self.root = Some(old);
                    crate::focus::tree::add_window(engine, old, self.window_active);
                } else {
                    self.unadopt(engine, old, true);
                }
                self.going = going;
            }
            self.rooted(engine);
            return Err(err);
        }
        if let Some(old) = self.root.take() {
            self.forget_root(engine, old);
        }
        if !std::mem::replace(&mut self.watching_shown, true) {
            let shared = Rc::downgrade(&self.shared);
            crate::animation::shown::watch(engine, move |e, obj, prop| {
                let Some(s) = shared.upgrade() else {
                    return false;
                };
                e.untrack(|| shown_changed(e, obj, prop, &s));
                true
            });
        }
        self.root = Some(root);
        self.rooted(engine);
        // The scene is the window: its focus item gets active focus.
        crate::focus::tree::add_window(engine, root, self.window_active);
        // canPaste hears of other applications' copies when the window
        // comes back or an editor gets the keyboard.
        crate::Clipboard::follow_window(engine, root);
        // A Timer started from a handler changes nothing visible, so
        // without this the host would never ask for its deadline.
        let shared = Rc::downgrade(&self.shared);
        engine.set_timer_wake(move || {
            if let Some(s) = shared.upgrade() {
                wake(&s);
            }
        });
        // Adopting a tree changes none of its properties, so nothing else
        // marks the scene: a host whose window keeps its size would go on
        // showing the old root's picture.
        mark(&self.shared, |_| {});
        Ok(())
    }

    /// Tells the engine's scenes the root it shows now.
    fn rooted(&mut self, engine: &Engine) {
        let scenes = self
            .scenes
            .get_or_insert_with(|| engine.extension::<Scenes>());
        scenes.set_root(&self.shared, self.root);
    }

    fn forget_root(&mut self, engine: &Engine, old: ObjectId) {
        self.unadopt(engine, old, true);
        crate::focus::tree::remove_window(engine, old);
        crate::keys::reset_shortcuts(engine, old);
        // A press held in the old tree is not the new tree's.
        self.watch.forget_press();
    }

    /// [`QuickScene::set_root`] for a host that destroys the old root
    /// right after (a reload): the visibility and enabled state the scene
    /// handed down to the objects that root owns are not put back, which
    /// would run their bindings once more. Objects it shows but does not
    /// own get theirs back as with `set_root`.
    pub fn replace_root(&mut self, engine: &Engine, root: ObjectId) -> Result<(), EngineError> {
        self.going = self.root;
        let r = self.set_root(engine, root);
        self.going = None;
        r
    }

    /// Whether `obj` is an item of the tree the scene shows.
    pub(crate) fn shows_item(&self, obj: ObjectId) -> bool {
        self.items.contains(obj)
    }

    pub fn root(&self) -> Option<ObjectId> {
        self.root
    }

    /// Makes this scene the one the engine's timers wake. An engine has
    /// one such hook and [`QuickScene::set_root`] takes it for the scene
    /// it is called on: a host that shows several scenes of one engine
    /// gives it back to the scene whose frames always run.
    pub fn take_timer_wake(&self, engine: &Engine) {
        let shared = Rc::downgrade(&self.shared);
        engine.set_timer_wake(move || {
            if let Some(s) = shared.upgrade() {
                wake(&s);
            }
        });
    }

    pub(crate) fn text_engine(&self) -> &SharedTextEngine {
        &self.text
    }

    /// What the scene shows, in logical pixels.
    pub fn viewport(&self) -> kurbo::Rect {
        self.viewport
    }

    /// Device pixels per logical pixel.
    pub fn scale_factor(&self) -> f32 {
        self.scale_factor
    }

    /// Asks for a frame although nothing changed. A development tool that
    /// ran a frame of its own (the inspector, to read the accessibility
    /// tree) calls this so that the host runs the next one and learns from
    /// it when the scene next wants to be woken.
    pub fn request_frame(&self) {
        mark(&self.shared, |_| {});
    }

    /// What the creation jobs (asynchronous Loaders, delegates) of the
    /// last frame that ran any cost, once. For the `top` overlay and the
    /// inspector's measurements; a host that shows neither never calls it.
    pub fn take_incubation_report(&mut self) -> Option<ljos_runtime::FrameReport> {
        self.incubation.take()
    }

    /// The display's refresh rate, which scales the time a frame gives to
    /// creation jobs ([`crate::incubation_budget`]). A host that never
    /// says is taken to show 60 frames a second.
    pub fn set_refresh_rate(&mut self, hz: f64) {
        self.incubation_budget = crate::incubation::incubation_budget(hz);
    }

    /// Gives back memory the scene can rebuild (ARCHITECTURE §8.5): the
    /// canvases' copies of images and glyph outlines, and decoded pictures
    /// nothing shows. What is on screen stays. Returns the bytes of
    /// pictures freed.
    pub fn trim(&mut self, engine: &Engine, pressure: ljos_runtime::MemoryPressure) -> usize {
        let canvases = self
            .items
            .iter()
            .filter(|(_, e)| e.class.kind == Kind::Canvas)
            .map(|(id, _)| id);
        crate::canvas::trim(engine, canvases);
        crate::image::ImageStore::of(engine).trim(pressure)
    }

    /// What a frame gives the creation jobs.
    pub fn incubation_budget(&self) -> Duration {
        self.incubation_budget
    }

    pub fn set_viewport(&mut self, viewport: kurbo::Rect) {
        if self.viewport != viewport {
            self.viewport = viewport;
            mark(&self.shared, |_| {});
        }
    }

    /// Device pixels per logical pixel. A change rebuilds the display
    /// lists of every painting item on the next frame.
    pub fn set_scale_factor(&mut self, scale: f32) {
        if self.scale_factor == scale {
            return;
        }
        self.scale_factor = scale;
        // Pictures are taken in device pixels.
        for (_, seen) in self
            .source_base
            .values_mut()
            .chain(self.layer_base.values_mut())
        {
            *seen = None;
        }
        let nodes: Vec<NodeId> = self
            .items
            .values()
            .filter(|e| e.class.kind.paints() && e.painting)
            .map(|e| e.node)
            .collect();
        for n in nodes {
            self.tree.mark_content_dirty(n);
        }
        mark(&self.shared, |_| {});
    }

    /// Lays out what waits for it (text, positioners, layouts) without a
    /// frame: no time passes and nothing is painted. A host that sizes its
    /// window from the root calls it first, since a Text knows its implicit
    /// size only once it is laid out.
    pub fn lay_out(&mut self, engine: &Engine) {
        self.follow_text_engine();
        self.polish(engine);
    }

    /// Lays every Text out again on the next frame, and asks for that frame.
    /// For a host that changed the fonts of the text engine
    /// ([`crate::text_engine`]) while the scene is showing.
    pub fn refresh_text(&mut self) {
        let texts: Vec<ObjectId> = self
            .items
            .iter()
            .filter(|(_, e)| matches!(e.class.kind, Kind::Text | Kind::Editor))
            .map(|(o, _)| o)
            .collect();
        for e in self.items.values() {
            if matches!(e.class.kind, Kind::Text | Kind::Editor) && e.painting {
                self.tree.mark_content_dirty(e.node);
            }
        }
        mark(&self.shared, |s| {
            for o in texts {
                s.set(o, Dirty::POLISH, |_| ());
            }
        });
    }

    /// Follows the UI thread's text engine: another engine, or other fonts
    /// in the same one, lay every Text out again. Looked at on frames, for
    /// which a change asks ([`fonts_changed`]), but for one a host makes on
    /// the engine itself: that is found on a frame that runs anyway. No two
    /// engines share a generation, so it alone tells.
    fn follow_text_engine(&mut self) {
        let current = text::text_engine();
        let generation = current.borrow().generation();
        // What follows the set of fonts was told already, unless a host
        // changed the engine's fonts on the engine itself, which may have
        // been before this scene was made, at the generation it started at.
        crate::font_set::seen(generation);
        if generation == self.text_generation {
            return;
        }
        self.text = current;
        self.text_generation = generation;
        self.refresh_text();
    }

    /// Whether the text engine has other fonts by now than the texts were
    /// last laid out in.
    fn behind_text_engine(&self) -> bool {
        // One still being made on another thread is another one.
        text::text_engine_unless_coming()
            .is_none_or(|t| t.borrow().generation() != self.text_generation)
    }

    /// Called (unborrowed, at most once per frame) when the scene goes from
    /// idle to needing a frame.
    pub fn set_waker(&mut self, waker: impl Fn() + 'static) {
        self.shared.borrow_mut().waker = Some(Rc::new(waker));
    }

    /// Adds host work to step 3; see [`TimerHook`]. The engine's own timers
    /// run without one.
    pub fn set_timer_hook(&mut self, hook: TimerHook) {
        self.timers = Some(hook);
    }

    pub fn render_tree(&self) -> &RenderTree {
        &self.tree
    }

    /// What the scene keeps: its render tree and display lists, and its
    /// own table of the items it shows. One pass over the tree's nodes.
    pub fn memory(&self) -> SceneMemory {
        let tree = self.tree.memory();
        SceneMemory {
            items: self.items.len(),
            bytes: tree.bytes + self.items.bytes() + self.shared.borrow().marks.bytes(),
            tree,
        }
    }

    pub fn node_of(&self, item: ObjectId) -> Option<NodeId> {
        self.items.get(item).map(|e| e.node)
    }

    pub fn item_of(&self, node: NodeId) -> Option<ObjectId> {
        self.by_node.get(node).copied()
    }

    /// Items the frames so far matched paint effects against.
    #[doc(hidden)]
    pub fn content_effects_looked_at(&self) -> u64 {
        self.content_looked
    }

    /// The last composed snapshot.
    pub fn snapshot(&self) -> Option<&Arc<FrameSnapshot>> {
        self.snapshot.as_ref()
    }

    /// Starts counting what the backdrops of each new picture of the
    /// window cost a painter that keeps their blurred pictures (see
    /// [`ljos_render::BackdropTally`]), or stops when `on` is false. Off
    /// by default: the count reads every op of each picture.
    pub fn count_backdrops(&mut self, on: bool) {
        self.backdrop_tally = on.then(|| {
            let mut tally = ljos_render::BackdropTally::default();
            // What is shown already is kept, as a painter keeps it: the
            // count starts from the picture on the screen.
            if let Some(snap) = &self.snapshot {
                tally.frame(snap, self.scale_factor);
            }
            (tally, Vec::new())
        });
    }

    /// One [`ljos_render::BackdropFrame`] for each new picture since the
    /// last call, or since counting started; empty while none is counted.
    pub fn take_backdrop_frames(&mut self) -> Vec<ljos_render::BackdropFrame> {
        self.backdrop_tally
            .as_mut()
            .map(|(_, frames)| std::mem::take(frames))
            .unwrap_or_default()
    }

    /// Whether `frame` has work to do.
    pub fn needs_frame(&self) -> bool {
        self.shared.borrow().dirty
            || self
                .images
                .as_ref()
                .is_some_and(|i| i.has_results() && !i.is_held())
            || self.platform.as_ref().is_some_and(|p| p.has_answers())
    }

    // ------------------------------------------------------------ frame

    /// Pipeline steps 3-9 at time `now`, in the host's clock.
    ///
    /// Engine timers run against [`Engine::now`]; their next deadline is
    /// translated into the host's clock for `next_wake`, so the two clocks
    /// need not share an epoch.
    pub fn frame(&mut self, engine: &Engine, now: Time) -> FrameOutput {
        use crate::frame_times::{FrameTimes, Laps, lap};
        use ljos_engine::{Phase, TurnCause};
        let reads = crate::first_read::InFrame::enter(engine);
        // Input posted since the last frame comes first, as a host's own
        // does: every host frames when woken, so each hands it the same.
        self.deliver_posted_input(engine, now);
        // A frame is a turn: one that never ends is reported while it runs,
        // with the step it is in.
        let _turn = engine.begin_turn(TurnCause::Frame, None);
        let mut phase = engine.enter_phase(Phase::Frame);
        self.frame += 1;
        let mut laps = self.timing.is_some().then(Laps::start);
        let mut steps = FrameTimes::default();
        // An animation under way as the frame starts is stepped by it.
        let animating = laps.is_some() && crate::animation::any_stepping(engine);
        // Marks made during the frame are drained by it or reported
        // through `next_wake`; they must not wake the host a second time.
        {
            let mut s = self.shared.borrow_mut();
            s.dirty = true;
            s.pictures = false;
        }
        self.follow_text_engine();
        // Pictures decoded in the background since the last frame.
        let images = crate::image::ImageStore::of(engine);
        images.deliver(engine);
        images.show_at(
            engine,
            self.id,
            self.scale_factor,
            self.viewport.width().max(self.viewport.height()),
        );
        self.images = Some(images);
        // Answers of the platform's services (dialogs, downloads).
        let platform = ljos_platform::Platform::of(engine);
        platform.deliver(engine);
        self.platform = Some(platform);
        lap(&mut laps, &mut steps.other);
        // 3. Timers and animations.
        let engine_now = engine.now();
        engine.advance_timers(engine_now);
        if let Some(hook) = &mut self.timers {
            self.next_timer = hook(engine, now);
        }
        // Faults of the turns since the last frame go to their boundaries
        // here, between turns: what a boundary discards is deleted next
        // and what it makes is laid out in this frame.
        engine.deliver_faults();
        lap(&mut laps, &mut steps.timers);
        // 4. Deferred deletes.
        engine.process_deferred_deletes();
        self.sweep_dead(engine);
        self.let_go_of_lost_areas(engine);
        // Focus asked for while objects were being made.
        crate::focus::tree::settle(engine);
        self.sync_layer(engine);
        self.sync_pictures(engine);
        self.take_grabs(engine);
        lap(&mut laps, &mut steps.other);
        // 5. Animations, from the frame's time and nothing else.
        STEPPING.set(true);
        crate::animation::tick(engine, now);
        crate::long_press::tick(engine, now);
        crate::flickable::fling::tick(engine, now);
        crate::canvas::tick(engine);
        crate::views::path_view::tick(engine, now);
        STEPPING.set(false);
        lap(&mut laps, &mut steps.animations);
        // 6. Polish. The Controllers whose hosts changed are told first,
        // so what they write is laid out in this frame.
        drop(phase);
        phase = engine.enter_phase(Phase::Polish);
        crate::controller::tell_updated(engine);
        // A font that a timer or an answer above brought is in this frame.
        self.follow_text_engine();
        let polishes = reads.polishes();
        self.polish(engine);
        lap(&mut laps, &mut steps.layout);
        // 7. Incubate. New items join the tree and are laid out in this
        // same frame, so what is shown is never half placed.
        drop(phase);
        phase = engine.enter_phase(Phase::Create);
        let incubating = self.incubate(engine);
        lap(&mut laps, &mut steps.create);
        // 8. Sync.
        drop(phase);
        phase = engine.enter_phase(Phase::Layout);
        self.reconcile(engine);
        // A window this frame brought may have come with its layer, and
        // what is in that layer with another window.
        for _ in 0..MAX_POLISH_PASSES {
            if !self.sync_nested_layers(engine) {
                break;
            }
            self.reconcile(engine);
        }
        self.apply_geometry(engine);
        self.refresh_culled(engine);
        self.journal_content(engine);
        self.apply_content();
        self.draw_effect_sources(engine);
        self.draw_item_pictures(engine);
        // 9. Compose; then pull paint inputs for newly visible items.
        drop(phase);
        let _phase = engine.enter_phase(Phase::Render);
        let mut snap = self.tree.compose(self.viewport, self.frame);
        // A grabbed item is drawn although the window shows nothing new:
        // what it holds is looked at once more.
        let mut synced = if self.grabs.is_empty() {
            self.snapshot.clone()
        } else {
            None
        };
        // What is in a hidden item paints only once something is found to
        // show that item, and what it shows in turn is found a round later:
        // a chain of pictures takes a round more for each. A link found in
        // the middle of one changes nothing in the window yet, so an
        // unchanged picture ends this only when nothing new is sampled.
        let mut rounds = 0;
        while rounds < 3 + self.effect_base.len() + self.source_base.len() + self.layer_base.len() {
            rounds += 1;
            if synced.as_ref().is_some_and(|s| Arc::ptr_eq(s, &snap))
                && self.content_synced.1 == self.items_gen
            {
                break;
            }
            let installed = self.sync_content_effects(engine, &snap);
            synced = Some(Arc::clone(&snap));
            if !installed {
                break;
            }
            self.journal_content(engine);
            self.apply_content();
            self.draw_effect_sources(engine);
            self.draw_item_pictures(engine);
            snap = self.tree.compose(self.viewport, self.frame);
        }
        self.draw_grabs(engine);
        let changed = !self
            .snapshot
            .as_ref()
            .is_some_and(|s| Arc::ptr_eq(s, &snap));
        self.snapshot = Some(Arc::clone(&snap));
        self.pictured = self.root;
        // Before the wake is planned: what is told of it may ask for a
        // turn of its own. Told of an unchanged picture too: a window
        // that asks for one with nothing changed is still answered.
        picture::tell(engine, self);
        // What lies beneath a backdrop is measured on the picture just
        // composed; a picture that did not change has nothing new beneath.
        // Its writes mark what reads them, so the answer shows next frame.
        if changed {
            let by_node = &self.by_node;
            crate::backdrop::measure(engine, &snap, |n| by_node.get(n).copied());
            if let Some((tally, frames)) = &mut self.backdrop_tally {
                frames.push(tally.frame(&snap, self.scale_factor));
            }
        }
        // Last, so the tree describes the items as this frame left them.
        self.a11y.set_viewport(self.viewport);
        self.a11y.sync(engine, self.root);
        // Layouts no frame asked for lately are dropped here, on a frame
        // that runs anyway; nothing ages while the scene is idle.
        self.text.borrow_mut().end_frame();
        self.cursor_again(engine);
        // What ends here is taken away by the frame it asks for.
        reads.framed(engine, self.root, polishes);
        lap(&mut laps, &mut steps.scene);
        if let Some(laps) = laps {
            self.add_frame_times(engine, laps, steps, animating);
        }
        let pending = {
            let mut s = self.shared.borrow_mut();
            // A font that came after the texts were laid out is the next's.
            let p = s.pending()
                || self.behind_text_engine()
                || self.a11y.pending()
                || crate::controller::pending(engine)
                || crate::grab::waiting(engine, |item| self.items.contains(item))
                || crate::item_picture::wanted_since(engine, self.pictures_seen);
            // Unfinished jobs need the next frame although nothing they
            // made shows yet.
            s.dirty = p || incubating;
            p
        };
        FrameOutput {
            snapshot: snap,
            changed,
            next_wake: if pending
                || incubating
                || engine.has_due_calls()
                || engine.has_deferred_deletes()
                || engine.has_pending_faults()
                || crate::focus::tree::pending(engine)
            {
                Some(now)
            } else {
                let engine_wake = engine
                    .next_timer_deadline()
                    .map(|d| now + d.saturating_since(engine_now));
                // A running animation asks for its next frame here, and
                // for none once it has stopped.
                let animation_wake = crate::animation::next_wake(engine, now);
                let fling_wake = crate::flickable::fling::next_wake(engine, now);
                let canvas_wake = crate::canvas::next_wake(engine, now);
                let path_view_wake = crate::views::path_view::next_wake(engine, now);
                let held_wake = crate::long_press::next_wake(
                    engine,
                    now,
                    changed,
                    crate::animation::frame_period(engine),
                );
                [
                    engine_wake,
                    self.next_timer,
                    animation_wake,
                    fling_wake,
                    canvas_wake,
                    path_view_wake,
                    held_wake,
                ]
                .into_iter()
                .flatten()
                .min()
            },
        }
    }

    /// Shows the layer above the root item once one was made, and keeps it
    /// the size of the viewport. A map lookup while there is none.
    fn sync_layer(&mut self, engine: &Engine) {
        let want = self
            .root
            .and_then(|r| engine.untrack(|| crate::layer::layer_of(engine, r)));
        if want != self.layer {
            if let Some(old) = self.layer.take() {
                self.unadopt(engine, old, true);
            }
            if let Some(layer) = want {
                let top = self.tree.root();
                match self.adopt(engine, layer, None, top, 1) {
                    Ok(()) => self.layer = Some(layer),
                    Err(e) => engine.log(
                        LogLevel::Warning,
                        SCENE_CATEGORY,
                        format!("adopt failed: {e}"),
                    ),
                }
            }
            self.a11y.set_layer(self.layer);
        }
        if let Some(layer) = self.layer {
            for (p, v) in [
                (Item::WIDTH.index, self.viewport.width()),
                (Item::HEIGHT.index, self.viewport.height()),
            ] {
                let _ = write_computed(engine, layer, p, Value::Real(v));
            }
        }
        self.sync_nested_layers(engine);
    }

    /// The same for the nested windows the scene has: a layer is the last
    /// child of its window's node, so it is drawn over what is in the
    /// window, under a window drawn after it, and as large as the window.
    /// Returns whether a layer was taken in, whose items are then to be.
    fn sync_nested_layers(&mut self, engine: &Engine) -> bool {
        let mut want = crate::layer::nested(engine);
        if want.is_empty() && self.nested.is_empty() {
            return false;
        }
        want.retain(|(window, _)| self.items.contains(*window));
        // A window that left the tree took its layer along.
        self.nested.retain(|(_, layer)| self.items.contains(*layer));
        let mut added = false;
        if want != self.nested {
            for (window, layer) in std::mem::take(&mut self.nested) {
                if want.contains(&(window, layer)) {
                    self.nested.push((window, layer));
                } else {
                    self.unadopt(engine, layer, true);
                }
            }
            want.retain(|(window, layer)| {
                if self.nested.contains(&(*window, *layer)) {
                    return true;
                }
                let Some(node) = self.items.get(*window).map(|r| r.node) else {
                    return false;
                };
                let adopted = self.adopt(engine, *layer, None, node, usize::MAX);
                if let Err(e) = &adopted {
                    engine.log(
                        LogLevel::Warning,
                        SCENE_CATEGORY,
                        format!("adopt failed: {e}"),
                    );
                }
                added |= adopted.is_ok();
                adopted.is_ok()
            });
            self.nested = want;
        }
        self.a11y.set_nested_layers(&self.nested);
        for (window, layer) in &self.nested {
            for p in [Item::WIDTH.index, Item::HEIGHT.index] {
                let v = engine.untrack(|| engine.read(*window, p));
                let _ = write_computed(engine, *layer, p, v);
            }
        }
        added
    }

    /// The layers of every window the scene draws.
    fn layers(&self) -> impl Iterator<Item = ObjectId> + '_ {
        (self.layer.into_iter()).chain(self.nested.iter().map(|n| n.1))
    }

    /// The layer that hears of the press: that of the window it was in.
    fn pressed_layer(&self) -> Option<ObjectId> {
        match self.pointer.press_window {
            None => self.layer,
            Some(w) => (self.nested.iter().find(|n| n.0 == w)).map(|n| n.1),
        }
    }

    /// Step 7: runs queued creation jobs for the incubation budget on the
    /// engine's clock. Returns whether any are left for the next frame.
    fn incubate(&mut self, engine: &Engine) -> bool {
        let left = self.incubate_some(engine);
        let flag = self.incubation_left.get_or_insert_with(|| {
            let flag = Rc::new(Cell::new(false));
            let scenes = engine.extension::<IncubationLeft>();
            let mut scenes = scenes.0.borrow_mut();
            scenes.retain(|s| s.strong_count() > 0);
            scenes.push(Rc::downgrade(&flag));
            flag
        });
        flag.set(left);
        left
    }

    fn incubate_some(&mut self, engine: &Engine) -> bool {
        for job in engine.take_incubations() {
            self.incubator.spawn(Box::new(job));
        }
        if self.incubator.is_empty() {
            return false;
        }
        let clock = engine.clock();
        let budget = FrameBudget::new(clock.now(), self.incubation_budget);
        crate::views::incubation_begins(engine);
        let report = self.incubator.run_frame(&mut (), budget, &*clock);
        crate::views::incubation_ends(engine);
        for (owner, fault) in &report.faults {
            // A fault of the boundary the job was making something in.
            engine.report_fault(engine.proc_owner(*owner), fault.clone());
        }
        // The faults of the scripts the jobs ran, and those above, go to
        // their boundaries in this frame: a Loader whose item failed says
        // so now, not after the next frame's timers, and what it makes in
        // its place is laid out with the rest.
        let delivered = engine.deliver_faults();
        // A boundary that took a fault made its fallback, or the content
        // again, although no job may have finished: that is polished here
        // too, or this frame would show it half placed.
        let made = report.jobs_done > 0 || delivered > 0;
        // Moved, not copied: keeping it costs a host that never asks nothing.
        self.incubation = Some(report);
        if made {
            // What was made can be shown and measured now.
            self.reconcile(engine);
            self.polish(engine);
        }
        // A finished job may have queued another (a Loader in the item).
        !self.incubator.is_empty() || engine.has_incubations()
    }

    /// Forgets what it showed of the items destroyed since the last sweep
    /// ([`destroyed`]), while their ids still name only them.
    fn sweep_dead(&mut self, engine: &Engine) {
        let dead = std::mem::take(&mut self.shared.borrow_mut().dead);
        for o in dead {
            if self.root == Some(o) {
                self.root = None;
                self.rooted(engine);
            }
            self.unadopt(engine, o, true);
        }
    }

    fn polish(&mut self, engine: &Engine) {
        let (mut passes, mut rows, mut free) = (0, 0, false);
        while passes < MAX_POLISH_PASSES {
            // Items made since the last sync (a view's delegates) join the
            // tree first, so that they are laid out in this polish and not
            // a frame later.
            if self.shared.borrow().any(Dirty::STRUCTURE) {
                self.reconcile(engine);
            }
            // Counted per pass: a view measures a row it made once a pass
            // has run since, and makes the next one then (`Fill::wait_for`).
            POLISHES.set(POLISHES.get() + 1);
            if !free {
                passes += 1;
            }
            free = false;
            let mut set: Vec<(usize, ObjectId)> = {
                let mut s = self.shared.borrow_mut();
                s.take(Dirty::POLISH, |_| ())
                    .into_iter()
                    .map(|(o, ())| (depth(engine, o), o))
                    .collect()
            };
            if set.is_empty() {
                // The views that waited for the items in their delegates
                // lay their rows out now; what they make is polished next.
                POLISHING.set(false);
                let laid = crate::views::polish_ends(engine);
                {
                    let s = self.shared.borrow();
                    if !s.any(Dirty::POLISH) && !s.any(Dirty::STRUCTURE) {
                        return;
                    }
                }
                // A view that made a row lays it out in the next pass and
                // then makes the one after it, as Qt does: those passes
                // fill a window and are not a loop.
                if laid && rows < MAX_ROW_PASSES {
                    rows += 1;
                    free = true;
                }
                continue;
            }
            POLISHING.set(true);
            // Deepest first, so a positioner sees its children's final size.
            // Items of one depth go in creation order: the order they were
            // marked in changes from run to run, and two layouts that share an item
            // (LayoutItemProxy) give it the size of whichever runs last.
            set.sort_by_key(|a| (std::cmp::Reverse(a.0), a.1));
            for (_, obj) in set {
                if !engine.is_alive(obj) {
                    continue;
                }
                let Some((kind, told)) = self.items.get(obj).map(|e| {
                    let told = matches!(e.class.kind, Kind::Row | Kind::Column)
                        .then_some(e.effect)
                        .flatten();
                    (e.class.kind, told)
                }) else {
                    continue;
                };
                let journaled = engine.is_journaled().then(std::time::Instant::now);
                let r = match kind {
                    Kind::Row => positioners::polish(engine, obj, Which::Row),
                    Kind::Column => positioners::polish(engine, obj, Which::Column),
                    Kind::Managed => crate::layouts::polish(engine, obj),
                    Kind::Text => {
                        let read =
                            (self.shared.borrow().marks.get(obj)).and_then(|m| m.text.clone());
                        text::polish(engine, obj, &self.text, read)
                    }
                    // Only after the fonts changed (`refresh_text`).
                    Kind::Editor => crate::text_input::refresh(engine, obj),
                    Kind::Canvas => crate::canvas::polish(engine, obj),
                    Kind::Item
                    | Kind::Rectangle
                    | Kind::Image
                    | Kind::Shape
                    | Kind::MultiEffect
                    | Kind::Shader
                    | Kind::Source
                    | Kind::External => Ok(()),
                };
                if let Some(started) = journaled
                    && kind.polishes()
                {
                    engine.journal_step(JournalKind::LaidOut, obj, Some(started.elapsed()));
                }
                if let Err(e) = r {
                    engine.log(
                        LogLevel::Warning,
                        POLISH_CATEGORY,
                        format!("polish failed: {e}"),
                    );
                }
                // Its effect was told of a change and read nothing since:
                // it reads the inputs again, which brings their bindings up
                // to date, and follows the children it has now.
                if let Some(n) = told {
                    // In a batch it runs at the batch's end, and a change
                    // until then is not told: that run marks it again.
                    if engine.graph().batching() {
                        // What the batch changes until then reaches it
                        // without its being told: it is due already.
                        positioners::mark_due(engine, obj);
                    } else if let Some(m) = self.shared.borrow_mut().marks.get_mut(obj) {
                        m.retrack = true;
                    }
                    let _ = engine.graph().refresh(n);
                }
            }
        }
        POLISHING.set(false);
        crate::views::polish_ends(engine);
        let left = self.shared.borrow_mut().take(Dirty::POLISH, |_| ());
        // Named as a binding loop is, where it was declared: one of the
        // items left, the same one each time.
        if let Some(&(first, ())) = left.iter().min_by_key(|(o, ())| *o) {
            let place = engine.declared_at(first).unwrap_or_default();
            let ty = engine
                .meta_of(first)
                .map_or_else(|| "?".to_owned(), |m| m.name.to_string());
            let others = match left.len() - 1 {
                0 => String::new(),
                n => format!(" (and {n} other item(s))"),
            };
            engine.log(
                LogLevel::Warning,
                POLISH_CATEGORY,
                format!(
                    "{place}QML {ty}: Possible polish loop: still dirty after \
                     {MAX_POLISH_PASSES} passes{others}"
                ),
            );
        }
    }

    // ------------------------------------------------------------ adoption

    fn adopt(
        &mut self,
        engine: &Engine,
        obj: ObjectId,
        parent: Option<ObjectId>,
        parent_node: NodeId,
        index: usize,
    ) -> Result<(), EngineError> {
        if self.items.contains(obj) {
            return Ok(());
        }
        // A dead item's record may hold the slot `obj` was given.
        if !self.shared.borrow().dead.is_empty() {
            self.sweep_dead(engine);
        }
        let class = ItemClass::of(engine, obj).ok_or_else(|| EngineError::dead(obj))?;
        if parent.is_none() {
            // A root or a layer: the engine's change hooks find the scene
            // from now on.
            engine.extension::<Scenes>().add(&self.shared);
        }
        init_item(engine, obj)?;
        let node = self.tree.insert_child(parent_node, index);
        let kind = class.kind;
        if kind == Kind::Rectangle && crate::item::is_backdrop(engine, obj) {
            self.tree.set_backdrop(node, true);
        }
        let may_scroll =
            parent.is_some_and(|p| self.items.get(p).is_some_and(|r| r.class.flickable));
        if kind == Kind::Editor {
            crate::text_input::init(engine, obj)?;
            crate::text_input::catch_up_with_fonts(engine, obj)?;
        }
        self.items_gen += 1;
        self.items.insert(
            obj,
            Record {
                node,
                class,
                parent,
                effect: None,
                painting: false,
                content_effect: None,
                paint: None,
                size: kurbo::Size::ZERO,
                geom: None,
                place: (0.0, 0.0, false),
                list: None,
                list_effect: None,
                place_read: 0,
                may_scroll,
            },
        );
        if parent.is_some() {
            self.place_alone(engine, obj);
        }
        // Before the effects, whose first runs mark it. Its place and
        // geometry are read at the frame, and from then on as their change
        // hooks tell. The first root moves its pending record storage into
        // the scene instead of allocating a second record for every item.
        if parent.is_none() {
            let scenes = engine.extension::<Scenes>();
            let pending = scenes.pending();
            let move_pending = pending.as_ref().is_some_and(|pending| {
                self.shared.borrow().marks.len() == 0
                    && pending
                        .borrow()
                        .marks
                        .keys()
                        .all(|o| shown_within(engine, o, obj))
            });
            if move_pending {
                let pending = pending.unwrap();
                let mut marks = std::mem::take(&mut pending.borrow_mut().marks);
                // These bits belonged to the pending queues, not this
                // scene's. Each item is queued as it is adopted below.
                let ids: SmallVec<[ObjectId; 16]> = marks.keys().collect();
                for obj in ids {
                    marks.get_mut(obj).unwrap().dirty = Dirty::empty();
                }
                self.shared.borrow_mut().marks = marks;
                scenes.pending.borrow_mut().take();
            }
        }
        let mut duplicates: SmallVec<[(PropIndex, OverrideId); 2]> = SmallVec::new();
        {
            let pending = engine.extension::<Scenes>().take(obj);
            let mut s = self.shared.borrow_mut();
            match pending {
                Some(pending) if s.marks.contains(obj) => {
                    let marks = s.marks.get_mut(obj).unwrap();
                    for (p, id) in [
                        (Item::VISIBLE.index, pending.inherit.visible),
                        (Item::ENABLED.index, pending.inherit.enabled),
                    ] {
                        let Some(id) = id else { continue };
                        let slot = if p == Item::VISIBLE.index {
                            &mut marks.inherit.visible
                        } else {
                            &mut marks.inherit.enabled
                        };
                        if slot.is_some() {
                            // Both records covered the item. Taking one off
                            // leaves the other in place, so nothing changes.
                            duplicates.push((p, id));
                        } else {
                            *slot = Some(id);
                        }
                    }
                    marks.inherit.own_visible |= pending.inherit.own_visible;
                }
                Some(pending) => {
                    s.marks.insert(obj, pending);
                }
                None if !s.marks.contains(obj) => {
                    s.marks.insert(obj, Marks::new());
                }
                None => {}
            }
            if let Some(marks) = s.marks.get_mut(obj) {
                marks.inherit.mouse_area = class.mouse_area;
            }
            s.set(obj, Dirty::GEOM, |_| ());
            s.placed.push(obj);
        }
        for (p, id) in duplicates {
            let _ = engine.remove_override(obj, p, id, RestoreMode::BindingOrValue);
        }
        self.by_node.insert(node, obj);

        // What it inherits is passed on by the hooks of its parent's
        // `visible` and `enabled` and by a reparent; here it takes it once.
        engine.untrack(|| inherit(engine, obj, &self.shared));
        // Its anchors have an effect of their own only once one is given.
        anchors::follow(engine, obj)?;
        let effect = if kind == Kind::Text {
            // What the text read as it was completed is handed over, not
            // read again; from now on each change is.
            let shared = Rc::clone(&self.shared);
            let sink: text::Sink = Rc::new(move |e, obj, t| text_polish(e, obj, t, &shared));
            Some(text::follow_into(engine, obj, sink)?)
        } else if matches!(kind, Kind::Row | Kind::Column) {
            // Told, not run: a positioner reads every child, and the
            // children of one change one at a time (all of them as a
            // hidden parent shows them), so a run per change would read
            // them all once per child. It reads them once more after it
            // is polished instead.
            let shared = Rc::clone(&self.shared);
            let told = Rc::downgrade(&self.shared);
            let weak = engine.downgrade();
            let n = engine.effect_told_in(
                obj,
                move |e| polish_effect(e, obj, kind, &shared),
                move || {
                    // Due first: marking may wake the host, which may ask
                    // for a layout then and there.
                    if let Some(e) = weak.upgrade() {
                        positioners::mark_due(&e, obj);
                    }
                    if let Some(shared) = told.upgrade() {
                        mark(&shared, |s| s.set(obj, Dirty::POLISH, |_| ()));
                    }
                },
            )?;
            Some(n)
        } else if kind.polishes() {
            // A layout's own inputs say what changed (`layouts::read_inputs`).
            let shared = Rc::clone(&self.shared);
            Some(engine.effect_in(obj, move |e| polish_effect(e, obj, kind, &shared))?)
        } else {
            None
        };
        if let Some(n) = effect {
            crate::layouts::followed_by(engine, obj, n);
        }
        if let Some(e) = self.items.get_mut(obj) {
            e.effect = effect;
        }
        self.a11y.adopt(engine, obj, kind == Kind::Text);

        let children: Vec<ObjectId> = engine
            .untrack(|| shown_children(engine, obj))
            .into_iter()
            .filter(|c| shows(engine, *c))
            .collect();
        for (i, c) in children.into_iter().enumerate() {
            self.adopt(engine, c, Some(obj), node, i)?;
        }
        Ok(())
    }

    /// Forgets `obj` and its subtree; removes the render nodes if
    /// `remove_node` (only the top of the subtree needs it).
    fn unadopt(&mut self, engine: &Engine, obj: ObjectId, remove_node: bool) {
        // First, so nothing that follows marks it: it is not shown again.
        // An item destroyed during creation may have only inheritance marks.
        let marks = self.shared.borrow_mut().forget(obj);
        let Some(record) = self.items.remove(obj) else {
            return;
        };
        self.items_gen += 1;
        if record.class.kind == Kind::Text {
            // Its effect is `effect`; this also forgets the sink.
            text::unfollow(engine, obj);
        }
        let effects: SmallVec<[GraphNode; 3]> =
            [record.effect, record.content_effect, record.list_effect]
                .into_iter()
                .flatten()
                .collect();
        engine.graph().dispose_all(&effects);
        anchors::unfollow(engine, obj);
        self.a11y.forget(engine, obj);
        if !engine.is_alive(obj) {
            crate::focus::tree::forget(engine, obj);
        } else {
            let mut inh = marks.map(|m| m.inherit).unwrap_or_default();
            let restore = RestoreMode::BindingOrValue;
            let mut going = None;
            for (p, slot) in [
                (Item::VISIBLE.index, &mut inh.visible),
                (Item::ENABLED.index, &mut inh.enabled),
            ] {
                if let Some(id) = slot.take() {
                    let goes = *going.get_or_insert_with(|| {
                        self.going.is_some_and(|root| owned_by(engine, obj, root))
                    });
                    if !goes {
                        let _ = engine.remove_override(obj, p, id, restore);
                    }
                }
            }
        }
        let kids: Vec<NodeId> = self
            .tree
            .node(record.node)
            .map(|n| n.children().to_vec())
            .unwrap_or_default();
        for k in kids {
            if let Some(c) = self.by_node.get(k).copied() {
                self.unadopt(engine, c, false);
            }
        }
        self.by_node.remove(record.node);
        if remove_node {
            let _ = self.tree.remove(record.node);
        }
        for g in [&mut self.pointer.passive, &mut self.pointer.hovered] {
            g.retain(|o| *o != obj);
        }
        if matches!(self.pointer.grab, Some(Grab::Mouse(o)) if o == obj) {
            self.pointer.grab = None;
            self.pointer.lost = Some(obj);
        }
        // Its own picture as a layer, and a layer only it sampled, are not
        // kept until some other sampler's paint changes.
        let sampler = (record.paint.as_ref()).is_some_and(|p| p.picture_layers().next().is_some());
        if self.layer_base.remove(&obj).is_some() || sampler {
            self.prune_layers();
        }
    }

    /// Lets go of the layers no paint in the scene samples any more.
    fn prune_layers(&mut self) {
        let sampled: FxHashSet<ObjectId> = (self.items.values())
            .filter_map(|e| e.paint.as_ref())
            .flat_map(|p| p.picture_layers().map(|(item, _)| item))
            .collect();
        let had = self.layer_base.len();
        self.layer_base.retain(|o, _| sampled.contains(o));
        if self.layer_base.len() != had {
            self.items_gen += 1;
        }
    }

    /// Draws `obj`'s node on its own if it is a window of its own held by
    /// an item ([`crate::item::stands_alone`]): with no screen of its own,
    /// it is drawn in this one, over the scene, where that item puts it.
    fn place_alone(&mut self, engine: &Engine, obj: ObjectId) {
        let Some(e) = self.items.get(obj) else {
            return;
        };
        let alone = e.parent.is_some() && engine.untrack(|| crate::item::stands_alone(engine, obj));
        self.tree.set_alone(e.node, alone);
    }

    /// Step 8a: render-node structure follows the items' `children`.
    fn reconcile(&mut self, engine: &Engine) {
        let mut dirty: Vec<ObjectId> = (self.shared.borrow_mut().take(Dirty::STRUCTURE, |_| ()))
            .into_iter()
            .map(|(o, ())| o)
            .collect();
        // In creation order, so the same scene builds the same way each run.
        dirty.sort_unstable();
        let mut orphans = Vec::new();
        for p in dirty {
            if !engine.is_alive(p) {
                continue;
            }
            let Some(pnode) = self.items.get(p).map(|e| e.node) else {
                continue;
            };
            self.a11y.children_changed(p);
            let mut want: Vec<ObjectId> = engine
                .untrack(|| shown_children(engine, p))
                .into_iter()
                .filter(|c| shows(engine, *c))
                .collect();
            let mut seen = FxHashSet::default();
            want.retain(|c| seen.insert(*c));
            for (i, c) in want.iter().enumerate() {
                match self.items.get_mut(*c) {
                    None => {
                        if let Err(e) = self.adopt(engine, *c, Some(p), pnode, i) {
                            engine.log(
                                LogLevel::Warning,
                                SCENE_CATEGORY,
                                format!("adopt failed: {e}"),
                            );
                        }
                    }
                    Some(ce) => {
                        if ce.parent != Some(p) {
                            ce.parent = Some(p);
                            self.items_gen += 1;
                            // Whether it is a Flipable's side turned away
                            // is its parent's to say.
                            self.shared.borrow_mut().set(*c, Dirty::GEOM, |_| ());
                            // A window taken into a container, or out of one.
                            let alone = engine.untrack(|| crate::item::stands_alone(engine, *c));
                            self.tree.set_alone(ce.node, alone);
                        }
                        let node = ce.node;
                        let at = self
                            .tree
                            .node(pnode)
                            .and_then(|n| n.children().get(i).copied());
                        if at != Some(node)
                            && let Err(e) = self.tree.reparent(node, pnode, Some(i))
                        {
                            engine.log(
                                LogLevel::Warning,
                                SCENE_CATEGORY,
                                format!("reparent failed: {e}"),
                            );
                        }
                    }
                }
            }
            if let Some(n) = self.tree.node(pnode) {
                for extra in n.children().iter().skip(want.len()) {
                    if let Some(o) = self.by_node.get(*extra) {
                        orphans.push((*o, p));
                    }
                }
            }
        }
        // A window taken into the container it was already in, or let go
        // where it stays, has the parent it had.
        let contained = std::mem::take(&mut self.shared.borrow_mut().contained);
        for win in contained {
            self.place_alone(engine, win);
        }
        for (o, p) in orphans {
            // Still recorded under `p`: nobody claimed it, so it left the
            // scene.
            if self.items.get(o).is_some_and(|e| e.parent == Some(p)) {
                self.unadopt(engine, o, true);
            }
        }
        // As in Qt, a MouseArea that leaves the scene while it holds the
        // pointer is canceled; one destroyed hears nothing.
        if let Some(m) = self.pointer.lost.take()
            && engine.is_alive(m)
            && self.items.get(m).is_none()
        {
            mouse_canceled(engine, m);
        }
    }

    /// Step 8b.
    /// Reads the place of each item whose `x` or `y` was told changed.
    /// Unborrowed: a binding a read brings up to date may set off effects
    /// that mark the scene.
    fn read_places(&mut self, engine: &Engine) {
        std::mem::swap(&mut self.placed, &mut self.shared.borrow_mut().placed);
        if self.placed.is_empty() {
            return;
        }
        let shown = crate::animation::shown::shown(engine);
        self.places_read += 1;
        // Set on the entry as it is read: by way of `Shared::place` each
        // moved item cost an insert, a drain and a look more, every frame.
        for obj in self.placed.drain(..) {
            let Some(e) = self.items.get_mut(obj) else {
                continue;
            };
            if std::mem::replace(&mut e.place_read, self.places_read) == self.places_read {
                continue;
            }
            // Both at one look at the object, which also says it lives.
            // Untracked: the change hooks tell of the next change.
            let xy = engine.untrack(|| engine.read_numbers(obj, [Item::X.index, Item::Y.index]));
            if let Some([x, y]) = xy {
                e.place = (
                    shown.get(obj, Item::X.index).unwrap_or(x),
                    shown.get(obj, Item::Y.index).unwrap_or(y),
                    e.may_scroll
                        && engine.untrack(|| crate::flickable::content_moving(engine, obj)),
                );
                // Moved here, while the entry is at hand: a new geometry or
                // transform list this frame sets it again from this place.
                if let Some(g) = &e.geom {
                    self.tree.set_local(
                        e.node,
                        local_transform(e.place, g, e.list(), self.scale_factor),
                    );
                }
            }
        }
    }

    fn apply_geometry(&mut self, engine: &Engine) {
        self.read_places(engine);
        // Each item's tree node is set on its own, so neither list needs
        // an order; what only moved is told apart while the maps stand.
        let (geoms, moved) = {
            let mut s = self.shared.borrow_mut();
            let mut moved = Vec::new();
            // Before the places, so an item that also moved is told once.
            for (obj, ()) in s.take(Dirty::LIST, |_| ()) {
                let list = s.lists.remove(&obj);
                if let (Some(e), Some(list)) = (self.items.get_mut(obj), list) {
                    e.set_list(list);
                    if !s.is_set(obj, Dirty::GEOM) {
                        moved.push(obj);
                    }
                }
            }
            // With whether a hidden parent covers it, which `inherit` keeps
            // in the marks; the geometry is read below.
            let geoms: Vec<(ObjectId, (Geom, bool))> =
                s.take(Dirty::GEOM, |m| (Geom::default(), m.inherit.covers_shown()));
            (geoms, moved)
        };
        // Read where it is put, unborrowed and untracked, as the places
        // are: what a read brings up to date may mark the scene, and the
        // change hooks tell of the next change.
        let mut geoms = geoms;
        let animated = crate::animation::shown::shown(engine);
        engine.untrack(|| {
            for (obj, (g, _)) in &mut geoms {
                *g = Geom::read(engine, *obj, &animated);
            }
        });
        if engine.is_journaled() {
            for obj in geoms.iter().map(|g| g.0).chain(moved.iter().copied()) {
                engine.journal_step(JournalKind::Placed, obj, None);
            }
        }
        for (obj, (g, _)) in &geoms {
            if self
                .items
                .get(*obj)
                .is_some_and(|e| e.list_effect.is_some() != g.listed)
            {
                self.follow_list(engine, *obj, g.listed);
            }
        }
        for (obj, (g, covered)) in geoms {
            let Some(e) = self.items.get_mut(obj) else {
                continue;
            };
            e.geom = Some(g);
            let node = e.node;
            let size = kurbo::Size::new(g.w.max(0.0), g.h.max(0.0));
            self.tree.set_local(
                node,
                local_transform(e.place, &g, e.list(), self.scale_factor),
            );
            if size != e.size {
                e.size = size;
                if e.class.kind.paints() && e.painting {
                    self.tree.mark_content_dirty(node);
                }
            }
            self.tree.set_size(node, size);
            self.tree
                .set_opacity(node, g.opacity.clamp(0.0, 1.0) as f32);
            // An item that reads false only because a parent is hidden is
            // left shown in the tree: the parent prunes it anyway, and a
            // `MultiEffect` drawing that parent shows it as Qt does.
            self.tree
                .set_visible(node, shown(&g, covered, self.pooled.contains(&obj)));
            let drawn = !self.hidden.contains(&obj) && !self.culled.0.contains(&obj);
            self.tree.set_drawn(node, drawn);
            self.tree
                .set_clip(node, clip_of(&g, size, e.paint.as_ref()));
            match &e.paint {
                Some(Paint::Editor(ed)) => self
                    .tree
                    .set_content_clip(node, ed.clip(size).map(ClipSpec::rect)),
                Some(Paint::External(p)) => self
                    .tree
                    .set_content_clip(node, p.clip(size).map(ClipSpec::rect)),
                _ => {}
            }
            self.tree.set_z(node, g.z as f32);
            self.tree.set_hit_beyond(node, g.masked);
        }
        // What only moved or turned: its transform, and nothing else.
        for obj in moved {
            if let Some(e) = self.items.get(obj)
                && let Some(g) = &e.geom
            {
                self.tree.set_local(
                    e.node,
                    local_transform(e.place, g, e.list(), self.scale_factor),
                );
            }
        }
    }

    /// Makes or drops the effect that follows `obj`'s `transform` list,
    /// as the list came to have entries or lost them.
    fn follow_list(&mut self, engine: &Engine, obj: ObjectId, listed: bool) {
        let Some(e) = self.items.get_mut(obj) else {
            return;
        };
        if let Some(n) = e.list_effect.take() {
            let _ = engine.graph().dispose(n);
        }
        let list = if listed {
            let shared = Rc::clone(&self.shared);
            match engine.effect_in(obj, move |e| list_effect(e, obj, &shared)) {
                Ok(n) => e.list_effect = Some(n),
                Err(err) => engine.log(
                    LogLevel::Warning,
                    SCENE_CATEGORY,
                    format!("transform effect failed: {err}"),
                ),
            }
            // The effect ran as it was made, unless a batch holds it back:
            // this frame shows the list either way.
            let ran = {
                let mut s = self.shared.borrow_mut();
                s.clear(obj, Dirty::LIST, |_| ())
                    .and_then(|()| s.lists.remove(&obj))
            };
            ran.unwrap_or_else(|| engine.untrack(|| crate::transform::list_map(engine, obj)))
        } else {
            let mut s = self.shared.borrow_mut();
            if s.clear(obj, Dirty::LIST, |_| ()).is_some() {
                s.lists.remove(&obj);
            }
            crate::transform::Projective::IDENTITY
        };
        e.set_list(list);
    }

    /// Tells a journaling engine which items step 8c redraws.
    fn journal_content(&self, engine: &Engine) {
        if !engine.is_journaled() {
            return;
        }
        let mut redrawn = self.shared.borrow().queued[Dirty::CONTENT.slot()].clone();
        redrawn.sort_unstable();
        for obj in redrawn {
            engine.journal_step(JournalKind::Redrawn, obj, None);
        }
    }

    /// Step 8c: rebuild the display lists of items whose paint inputs or
    /// size changed.
    fn apply_content(&mut self) {
        let mut content: Vec<(ObjectId, Paint)> = {
            let mut s = self.shared.borrow_mut();
            let taken = s.take(Dirty::CONTENT, |_| ());
            (taken.into_iter())
                .filter_map(|(o, ())| Some((o, s.contents.remove(&o)?)))
                .collect()
        };
        content.sort_unstable_by_key(|c| c.0);
        let mut sources: FxHashSet<ObjectId> = FxHashSet::default();
        let mut shaders = false;
        for (obj, p) in content {
            if let Some(e) = self.items.get_mut(obj) {
                self.tree.mark_content_dirty(e.node);
                let p = match p {
                    Paint::MultiEffect(fx) => {
                        self.items_gen += 1;
                        self.effect_base.insert(obj, (fx.clone(), None));
                        Paint::MultiEffect(fx)
                    }
                    // What it was given of the source stays: one that is
                    // not live keeps it, and one that is takes it again
                    // only when the source changed.
                    Paint::Source(src) => {
                        self.items_gen += 1;
                        sources.insert(obj);
                        let seen = self.source_base.remove(&obj).and_then(|(_, seen)| seen);
                        let shown = src.with_picture(
                            seen.as_ref().and_then(|s| s.image.clone()),
                            self.scale_factor,
                        );
                        self.source_base.insert(obj, (src, seen));
                        Paint::Source(shown)
                    }
                    p @ (Paint::Shader(_) | Paint::Shape(_)) => {
                        // A Shape takes part only while it, or what it
                        // painted before, fills with a layer.
                        let had_layers = e
                            .paint
                            .as_ref()
                            .is_some_and(|old| old.picture_layers().next().is_some());
                        shaders |= matches!(p, Paint::Shader(_))
                            || had_layers
                            || p.picture_layers().next().is_some();
                        for (item, how) in p.picture_layers() {
                            let had = self.layer_base.remove(&item);
                            // A layer newly sampled draws its item and the
                            // items in it even while hidden.
                            if had.is_none() {
                                self.items_gen += 1;
                            }
                            let seen = had.and_then(|(_, seen)| seen);
                            let shown = how.with_picture(
                                seen.as_ref().and_then(|s| s.image.clone()),
                                self.scale_factor,
                            );
                            self.layer_base.insert(item, (shown, seen));
                        }
                        p
                    }
                    p => p,
                };
                match &p {
                    // A rounded rectangle's clip follows its radius.
                    Paint::Rect(_) if e.geom.is_some_and(|g| g.clip) => {
                        let clip = e.geom.as_ref().and_then(|g| clip_of(g, e.size, Some(&p)));
                        self.tree.set_clip(e.node, clip);
                    }
                    Paint::Editor(ed) => {
                        let clip = ed.clip(e.size).map(ClipSpec::rect);
                        self.tree.set_content_clip(e.node, clip);
                    }
                    Paint::External(x) => {
                        let clip = x.clip(e.size).map(ClipSpec::rect);
                        self.tree.set_content_clip(e.node, clip);
                    }
                    _ => {}
                }
                e.paint = Some(p);
            }
        }
        // A layer no effect samples any more is no longer taken.
        if shaders {
            self.prune_layers();
        }
        // What a ShaderEffect samples of one is read from the scene's
        // paint, so a change of how it is sampled paints the effect again.
        if !sources.is_empty() {
            for e in self.items.values() {
                if let Some(p) = &e.paint
                    && p.picture_sources().any(|s| sources.contains(&s))
                {
                    self.tree.mark_content_dirty(e.node);
                }
            }
        }
        self.refresh_hidden();
        let items = &self.items;
        let paint = |o: ObjectId| items.get(o).and_then(|e| e.paint.as_ref());
        let layers = &self.layer_base;
        let by_node = &self.by_node;
        let mut te = self.text.borrow_mut();
        self.tree.rebuild_content(self.scale_factor, |cx, b| {
            let Some(p) = by_node.get(cx.node).and_then(|o| paint(*o)) else {
                return;
            };
            match p {
                Paint::Rect(r) => r.paint(cx.size, f64::from(cx.scale_factor), b),
                Paint::Text(t) => text::paint(&mut te, t, cx.size, b),
                Paint::Image(i) => i.paint(cx.size, b),
                Paint::Editor(p) => p.paint(cx.size, b),
                Paint::Shape(s) => s.paint(
                    cx.size,
                    |s| match (paint(s), layers.get(&s)) {
                        (Some(Paint::Source(src)), _) => Some(src.texture()),
                        (_, Some((layer, _))) => Some(layer.texture()),
                        _ => None,
                    },
                    f64::from(cx.scale_factor),
                    b,
                ),
                Paint::Canvas(c) => c.paint(cx.size, b),
                Paint::MultiEffect(p) => p.paint(cx.size, b),
                Paint::Shader(p) => p.paint(
                    cx.size,
                    |s| match (paint(s), layers.get(&s)) {
                        (Some(Paint::Source(src)), _) => Some(src.texture()),
                        (_, Some((layer, _))) => Some(layer.texture()),
                        _ => None,
                    },
                    b,
                ),
                Paint::Source(p) => p.paint(cx.size, cx.scale_factor, b),
                Paint::External(p) => p.paint(cx.size, &mut te, b),
            }
        });
    }

    /// Shows the items whose pictures are wanted by items of this scene
    /// ([`crate::item_picture`]): one outside the window joins it under a
    /// hidden node, with the tree it hangs in, and leaves when no longer
    /// wanted. Nothing to do while nothing is wanted.
    fn sync_pictures(&mut self, engine: &Engine) {
        let reg = engine.extension::<crate::item_picture::Pictures>();
        let wants = reg.wants.get();
        if wants == self.pictures_seen
            && self.picture_roots.is_empty()
            && self.picture_items.is_empty()
        {
            return;
        }
        self.pictures_seen = wants;
        let mut items = Vec::new();
        {
            let mut entries = reg.entries.borrow_mut();
            entries.retain(|item, e| {
                e.readers.retain(|r| engine.is_alive(*r));
                engine.is_alive(*item) && !e.readers.is_empty() && engine.graph().is_alive(e.node)
            });
            for (item, e) in entries.iter() {
                if e.readers.iter().any(|r| self.items.contains(*r)) {
                    items.push(*item);
                }
            }
        }
        items.sort_unstable();
        let mut roots: Vec<ObjectId> = Vec::new();
        for item in &items {
            let top = match self.items.get(*item) {
                Some(_) => self.top_of(*item),
                None => engine.untrack(|| {
                    let mut at = *item;
                    while let Some(p) = engine.visual_parent(at) {
                        at = p;
                    }
                    at
                }),
            };
            if Some(top) == self.root
                || Some(top) == self.layer
                || self.nested.iter().any(|n| n.1 == top)
            {
                continue;
            }
            // Under an item of the scene that does not show it: a hidden
            // child the scene never took in, drawn with its parent or not
            // at all.
            if !self.picture_roots.contains(&top) && self.items.contains(top) {
                continue;
            }
            roots.push(top);
        }
        roots.sort_unstable();
        roots.dedup();
        for old in std::mem::take(&mut self.picture_roots) {
            // Taken into the window meanwhile: no longer this module's.
            let detached = self.items.get(old).is_some_and(|r| r.parent.is_none());
            if roots.binary_search(&old).is_err() && detached {
                self.unadopt(engine, old, true);
            }
        }
        for top in &roots {
            if self.items.contains(*top) || !shows(engine, *top) {
                continue;
            }
            let holder = match self.picture_holder {
                Some(h) => h,
                None => {
                    let top_node = self.tree.root();
                    let h = self.tree.insert_child(top_node, usize::MAX);
                    // Neither drawn in the window nor under its pointer:
                    // only its pictures show it. A window declared in it
                    // is drawn, as Qt shows one there: it is no part of
                    // the picture ([`Self::place_alone`]).
                    self.tree.set_visible(h, false);
                    self.picture_holder = Some(h);
                    h
                }
            };
            if let Err(e) = self.adopt(engine, *top, None, holder, usize::MAX) {
                self.unadopt(engine, *top, true);
                engine.log(
                    LogLevel::Warning,
                    SCENE_CATEGORY,
                    format!("adopt failed: {e}"),
                );
            }
        }
        roots.retain(|r| self.items.contains(*r));
        items.retain(|i| self.items.contains(*i));
        if items != self.picture_items {
            self.items_gen += 1;
        }
        self.picture_roots = roots;
        self.picture_items = items;
    }

    /// Takes the grabs of items this scene shows. Their items are drawn
    /// by this frame, shown or not.
    fn take_grabs(&mut self, engine: &Engine) {
        let grabs = crate::grab::take(engine, |item| self.items.contains(item));
        if grabs.is_empty() {
            return;
        }
        self.grab_items = grabs.iter().map(|g| g.item).collect();
        self.grab_items.sort_unstable();
        self.grab_items.dedup();
        self.grabs = grabs;
        // The items drawn as sources changed: content is looked at again.
        self.items_gen += 1;
    }

    /// Draws each grab's item in its own coordinates, cut to the size it
    /// had when it was asked, at the scene's scale stretched to the
    /// target. A target of another shape is drawn at the larger stretch
    /// and resampled to it.
    fn draw_grabs(&mut self, engine: &Engine) {
        if self.grabs.is_empty() {
            return;
        }
        let scale = f64::from(self.scale_factor);
        for grab in std::mem::take(&mut self.grabs) {
            // Left the scene during the frame: as one that left before it.
            let Some(node) = self.items.get(grab.item).map(|e| e.node) else {
                crate::grab::not_drawn(engine, grab);
                continue;
            };
            let (w, h) = grab.size;
            let (tw, th) = grab.target;
            let rect = kurbo::Rect::new(0.0, 0.0, w.max(1.0), h.max(1.0));
            let Some(snap) = self.tree.compose_subtree_in(node, rect) else {
                crate::grab::failed(engine, grab);
                continue;
            };
            let stretch = (tw / rect.width()).max(th / rect.height());
            let Some(mut picture) = crate::effects::picture_at(&snap, (scale * stretch) as f32)
            else {
                crate::grab::failed(engine, grab);
                continue;
            };
            let px = (
                (tw * scale).round().max(1.0) as u32,
                (th * scale).round().max(1.0) as u32,
            );
            if (picture.width(), picture.height()) != px {
                match picture.resized(px.0, px.1) {
                    Some(p) => picture = p,
                    None => {
                        crate::grab::failed(engine, grab);
                        continue;
                    }
                }
            }
            crate::grab::taken(engine, grab, picture);
        }
        self.grab_items.clear();
        self.items_gen += 1;
    }

    /// The top of the scene's tree that `obj` is in.
    fn top_of(&self, obj: ObjectId) -> ObjectId {
        let mut at = obj;
        while let Some(p) = self.items.get(at).and_then(|e| e.parent) {
            at = p;
        }
        at
    }

    /// Draws the wanted pictures of items whose look changed since they
    /// were last drawn, and repaints their readers.
    fn draw_item_pictures(&mut self, engine: &Engine) {
        if self.picture_items.is_empty() {
            return;
        }
        let reg = engine.extension::<crate::item_picture::Pictures>();
        for item in &self.picture_items {
            let Some(node) = self.items.get(*item).map(|e| e.node) else {
                continue;
            };
            let Some(area) = reg.entries.borrow().get(item).map(|e| e.area) else {
                continue;
            };
            let rect = picture_area(&self.tree, node, area);
            let Some(snap) = self.tree.compose_subtree_in(node, rect) else {
                continue;
            };
            let print = fingerprint(&snap);
            let mut entries = reg.entries.borrow_mut();
            let Some(entry) = entries.get_mut(item) else {
                continue;
            };
            if entry.print == Some(print) {
                continue;
            }
            entry.print = Some(print);
            entry.shown = crate::effects::picture_at(&snap, self.scale_factor)
                .map(|image| crate::item_picture::ItemPicture { image, area: rect });
            let node = entry.node;
            // Unborrowed: a reader may run at once and ask again. Told one
            // by one, each as it is drawn: a reader that runs at the first
            // tell must not find a second picture new that nothing told it
            // of.
            drop(entries);
            let _ = engine.graph().notify(node);
        }
    }

    /// Takes the pictures ShaderEffectSources, layers and `MultiEffect`s
    /// show of other items, where those items changed.
    ///
    /// A picture may have others in it: a layer's, through a Shape or a
    /// ShaderEffect in the item, a ShaderEffectSource's or an effect's.
    /// Sources and layers are taken from the tree as it is, and what samples
    /// them paints after, so one with such a picture in it is taken again
    /// with it, in this frame: one that is not live keeps what this frame
    /// ends with, and for one that is no other frame may come. Nothing is
    /// taken twice where no picture is inside another; a ring of them ends
    /// with as many rounds as there are pictures.
    fn draw_effect_sources(&mut self, engine: &Engine) {
        if self.effect_base.is_empty() && self.source_base.is_empty() && self.layer_base.is_empty()
        {
            return;
        }
        let items = &self.items;
        self.effect_base.retain(|o, _| items.contains(*o));
        let mut painted = self.draw_shader_sources(true);
        let mut rounds =
            (self.source_base.len() + self.layer_base.len() + self.effect_base.len()).max(1);
        loop {
            rounds -= 1;
            if !self.effect_base.is_empty() {
                // An effect's source may have a picture just taken in it.
                if !painted.is_empty() {
                    self.apply_content();
                }
                painted.extend(self.draw_effects(engine));
            }
            if painted.is_empty() {
                return;
            }
            self.apply_content();
            if rounds == 0 || !self.in_a_picture(&painted) {
                return;
            }
            painted = self.draw_shader_sources(false);
            if painted.is_empty() {
                return;
            }
        }
    }

    /// Whether one of `nodes` is in what a layer or a ShaderEffectSource
    /// may take in this frame: any but one that is not live and has its
    /// picture from a frame before.
    fn in_a_picture(&self, nodes: &[NodeId]) -> bool {
        let open = |live: bool, seen: &Option<SourcePicture>| {
            live || seen.as_ref().is_none_or(|s| s.frame == self.frame)
        };
        let layers = (self.layer_base.iter())
            .filter(|(_, (shown, seen))| open(shown.live, seen))
            .map(|(o, _)| *o);
        let sources = (self.source_base.values())
            .filter(|(base, seen)| open(base.live, seen))
            .filter_map(|(base, _)| base.source);
        let drawn: FxHashSet<NodeId> = (layers.chain(sources))
            .filter_map(|o| self.items.get(o).map(|e| e.node))
            .collect();
        !drawn.is_empty() && nodes.iter().any(|n| in_sampled(&self.tree, *n, &drawn))
    }

    /// Marks what samples one of `taken` to be painted again. Its nodes.
    fn paint_samplers(&mut self, taken: &FxHashSet<ObjectId>) -> Vec<NodeId> {
        let mut painted = Vec::new();
        if taken.is_empty() {
            return painted;
        }
        for e in self.items.values() {
            if let Some(p) = &e.paint
                && p.picture_sources().any(|s| taken.contains(&s))
            {
                self.tree.mark_content_dirty(e.node);
                painted.push(e.node);
            }
        }
        painted
    }

    /// Gives each `MultiEffect` whose source or mask has children, or
    /// paints no picture of its own (a Shape, a layered Item), a picture of
    /// it with all it shows, as Qt renders the whole item into the texture
    /// the effect samples. The source itself stays where it is:
    /// "MultiEffect type renders a new visual item alongside the source
    /// item", and hiding it is the user's choice. Drawn again only when
    /// what the source shows changed. The nodes of those that were.
    fn draw_effects(&mut self, engine: &Engine) -> Vec<NodeId> {
        // What an effect, a ShaderEffectSource or a layer samples (a mask is
        // usually hidden), and so each effect in it, is drawn even while
        // hidden.
        let sampled: FxHashSet<NodeId> = (self.effect_base.values())
            .flat_map(|(b, _)| [b.scene_source(), b.scene_mask()])
            .flatten()
            .chain(self.source_base.values().filter_map(|(s, _)| s.source))
            .chain(self.layer_base.keys().copied())
            .chain(self.picture_items.iter().copied())
            .chain(self.grab_items.iter().copied())
            .filter_map(|o| self.items.get(o).map(|e| e.node))
            .collect();
        let mut redrawn = Vec::new();
        for (obj, drawn_by_another) in &self.effects_in_order() {
            let Some((base, seen)) = self.effect_base.get_mut(obj) else {
                continue;
            };
            let (src, mask) = (base.scene_source(), base.scene_mask());
            if src.is_none() && mask.is_none() {
                continue;
            }
            let Some(fx_node) = self.items.get(*obj).map(|e| e.node) else {
                continue;
            };
            // A hidden effect is drawn when it is shown: closing a panel
            // with a shadow is not to cost a picture of it.
            if !in_view(&self.tree, fx_node, &sampled) {
                continue;
            }
            let mut snap_of = |item: Option<ObjectId>| -> Option<Option<FrameSnapshot>> {
                let Some(item) = item else {
                    return Some(None);
                };
                let node = self.items.get(item)?.node;
                self.tree.compose_subtree(node).map(Some)
            };
            let (Some(src_snap), Some(mask_snap)) = (snap_of(src), snap_of(mask)) else {
                continue;
            };
            let print = {
                use std::hash::{Hash, Hasher};
                let mut h = std::collections::hash_map::DefaultHasher::new();
                src_snap.as_ref().map(fingerprint).hash(&mut h);
                mask_snap.as_ref().map(fingerprint).hash(&mut h);
                h.finish()
            };
            if seen.as_ref().is_some_and(|(p, _)| *p == print) {
                continue;
            }
            let paint = base.with_pictures(
                engine,
                src_snap.as_ref().and_then(crate::effects::picture),
                mask_snap.as_ref().and_then(crate::effects::picture),
            );
            *seen = Some((print, src_snap.into_iter().chain(mask_snap).collect()));
            if let Some(e) = self.items.get_mut(*obj) {
                e.paint = Some(Paint::MultiEffect(paint));
            }
            self.tree.mark_content_dirty(fx_node);
            redrawn.push(fx_node);
            // The effect that samples this one is drawn next, from the tree.
            if *drawn_by_another {
                self.apply_content();
            }
        }
        redrawn
    }

    /// The effects, each after those drawn in what it samples, so that its
    /// picture has theirs as they are now, and whether another draws it. An
    /// effect may be what another samples, or in it. A ring of them is cut
    /// where it closes.
    fn effects_in_order(&self) -> Vec<(ObjectId, bool)> {
        let node = |o: ObjectId| self.items.get(o).map(|e| e.node);
        let mut effects: Vec<ObjectId> = self.effect_base.keys().copied().collect();
        effects.sort_unstable();
        let mut samplers: FxHashMap<NodeId, SmallVec<[usize; 1]>> = FxHashMap::default();
        for (i, obj) in effects.iter().enumerate() {
            let base = &self.effect_base[obj].0;
            let sampled = [base.scene_source(), base.scene_mask()];
            for n in sampled.into_iter().flatten().filter_map(node) {
                samplers.entry(n).or_default().push(i);
            }
        }
        // By effect, those that draw it: what they sample holds it, with
        // nothing hidden in between. What is sampled is itself drawn even
        // while hidden.
        let drawn_by: Vec<SmallVec<[usize; 2]>> = (effects.iter().enumerate())
            .map(|(i, obj)| {
                let mut by: SmallVec<[usize; 2]> = SmallVec::new();
                let mut at = node(*obj);
                while let Some(id) = at {
                    let here = samplers.get(&id).into_iter().flatten();
                    by.extend(here.copied().filter(|j| *j != i));
                    at = (self.tree.node(id))
                        .filter(|n| !n.is_unseen() && !self.tree.is_alone(id))
                        .and_then(|n| n.parent());
                }
                by
            })
            .collect();
        // Depth first, an effect once all that draw it are placed: backwards,
        // that is each before what draws it. Begun from the last, so those
        // that have nothing to do with each other stay in their order.
        let mut order = Vec::with_capacity(effects.len());
        let mut seen = vec![false; effects.len()];
        let mut path: Vec<(usize, usize)> = Vec::new();
        for first in (0..effects.len()).rev() {
            if std::mem::replace(&mut seen[first], true) {
                continue;
            }
            path.push((first, 0));
            while let Some((at, next)) = path.last_mut() {
                if let Some(&by) = drawn_by[*at].get(*next) {
                    *next += 1;
                    if !std::mem::replace(&mut seen[by], true) {
                        path.push((by, 0));
                    }
                } else {
                    order.push((effects[*at], !drawn_by[*at].is_empty()));
                    path.pop();
                }
            }
        }
        order.reverse();
        order
    }

    /// Takes the picture of each `ShaderEffectSource`'s source that
    /// changed, unless it is not `live` and has one from a frame before (and
    /// `scheduleUpdate()` was not called since), then those of the layers,
    /// and marks what samples them. Returns the nodes that paint a picture
    /// just taken.
    ///
    /// A source that holds the ShaderEffectSource changes with each picture
    /// it is given, so a live one is drawn again in the next frame, until
    /// the picture comes out the same: a tunnel that ends where its pictures
    /// are smaller than a pixel, and then costs nothing. Only the `first`
    /// round of a frame's pictures takes it; what a later round changes in
    /// it is left to the next frame too. One that is not live has of itself
    /// what it painted before the frame that takes it, however often that
    /// frame does: nothing the first time, as Qt leaves it out.
    fn draw_shader_sources(&mut self, first: bool) -> Vec<NodeId> {
        let items = &self.items;
        self.source_base.retain(|o, _| items.contains(*o));
        let mut taken: FxHashSet<ObjectId> = FxHashSet::default();
        let mut painted = Vec::new();
        let mut again = false;
        for (obj, (base, seen)) in &mut self.source_base {
            let asked = seen.as_ref().is_some_and(|s| s.update != base.update);
            let before = seen.as_ref().is_some_and(|s| s.frame != self.frame);
            if !base.live && before && !asked {
                continue;
            }
            let (Some(fx_node), Some(src)) = (self.items.get(*obj).map(|e| e.node), base.source)
            else {
                continue;
            };
            let inside = {
                let mut at = Some(*obj);
                std::iter::from_fn(|| {
                    let o = at?;
                    at = self.items.get(o).and_then(|e| e.parent);
                    Some(o)
                })
                .any(|o| o == src)
            };
            let Some(src_node) = self.items.get(src).map(|e| e.node) else {
                continue;
            };
            let Some(mut snap) = self.tree.compose_subtree(src_node) else {
                continue;
            };
            if inside && base.live && !first {
                again |= seen.as_ref().is_none_or(|s| s.print != fingerprint(&snap));
                continue;
            }
            let own = match seen.as_ref() {
                _ if !inside || base.live => None,
                Some(s) if s.frame == self.frame => s.own.clone(),
                _ => self.tree.node(fx_node).and_then(|n| n.content().cloned()),
            };
            if inside && !base.live {
                for item in snap.items.iter_mut().filter(|i| i.node == fx_node) {
                    item.list.clone_from(&own);
                }
            }
            let print = fingerprint(&snap);
            if !asked && seen.as_ref().is_some_and(|s| s.print == print) {
                continue;
            }
            let picture = crate::effects::picture_at(&snap, self.scale_factor);
            let same = seen.as_ref().is_some_and(|s| match (&s.image, &picture) {
                (Some(a), Some(b)) => {
                    a.width() == b.width() && a.height() == b.height() && *a.data() == *b.data()
                }
                (None, None) => true,
                _ => false,
            });
            if same && let Some(s) = seen {
                s.print = print;
                s._snap = snap;
                s.update = base.update;
                s.frame = self.frame;
                s.own = own;
                continue;
            }
            again |= inside && base.live;
            let shown = base.with_picture(picture.clone(), self.scale_factor);
            *seen = Some(SourcePicture {
                print,
                _snap: snap,
                image: picture,
                update: base.update,
                frame: self.frame,
                own,
            });
            if let Some(e) = self.items.get_mut(*obj) {
                e.paint = Some(Paint::Source(shown));
            }
            self.tree.mark_content_dirty(fx_node);
            painted.push(fx_node);
            taken.insert(*obj);
        }
        taken.extend(self.draw_layers());
        if again {
            mark(&self.shared, |s| s.pictures = true);
        }
        painted.extend(self.paint_samplers(&taken));
        painted
    }

    /// Takes the picture of each sampled layer whose item changed, unless
    /// the layer is not `live` and has one from a frame before. Returns the
    /// items taken.
    fn draw_layers(&mut self) -> FxHashSet<ObjectId> {
        let mut taken = FxHashSet::default();
        let frame = self.frame;
        for (item, (shown, seen)) in &mut self.layer_base {
            if !shown.live && seen.as_ref().is_some_and(|s| s.frame != frame) {
                continue;
            }
            let Some(entry) = self.items.get(*item) else {
                continue;
            };
            let Some(snap) = self.tree.compose_subtree(entry.node) else {
                continue;
            };
            let print = fingerprint(&snap);
            if seen.as_ref().is_some_and(|s| s.print == print) {
                continue;
            }
            let picture = crate::effects::picture_at(&snap, self.scale_factor);
            *shown = shown.with_picture(picture.clone(), self.scale_factor);
            *seen = Some(SourcePicture {
                print,
                _snap: snap,
                image: picture,
                update: 0,
                frame: self.frame,
                own: None,
            });
            taken.insert(*item);
        }
        taken
    }

    /// Stops painting the source items `hideSource` names, and paints again
    /// those it no longer does. They still take the pointer, as in Qt:
    /// "setting this property to true will not prevent mouse or keyboard
    /// input from reaching the source item".
    fn refresh_hidden(&mut self) {
        let now: FxHashSet<ObjectId> = self
            .source_base
            .iter()
            .filter(|(o, (b, _))| b.hide && self.items.contains(**o))
            .filter_map(|(_, (b, _))| b.source)
            .collect();
        if now == self.hidden {
            return;
        }
        let changed: Vec<ObjectId> = now.symmetric_difference(&self.hidden).copied().collect();
        self.hidden = now;
        for obj in changed {
            if let Some(e) = self.items.get(obj) {
                self.tree.set_drawn(e.node, self.drawn(obj));
            }
        }
    }

    /// Whether `obj` is painted, `visible` aside.
    fn drawn(&self, obj: ObjectId) -> bool {
        !self.hidden.contains(&obj) && !self.culled.0.contains(&obj)
    }

    /// Stops painting the rows views made and do not show, and paints
    /// again those they show now; and leaves out of the tree what waits
    /// in a view's pool, and puts back what left it.
    fn refresh_culled(&mut self, engine: &Engine) {
        let generation = crate::views::cull::generation(engine);
        if generation == self.culled.1 {
            return;
        }
        let now = crate::views::cull::all(engine);
        let changed: Vec<ObjectId> = now.symmetric_difference(&self.culled.0).copied().collect();
        self.culled = (now, generation);
        for obj in changed {
            if let Some(e) = self.items.get(obj) {
                self.tree.set_drawn(e.node, self.drawn(obj));
            }
        }
        let pooled = crate::views::cull::pooled(engine);
        let changed: Vec<ObjectId> = pooled.symmetric_difference(&self.pooled).copied().collect();
        self.pooled = pooled;
        for obj in changed {
            // Not laid out yet: the geometry, when it comes, reads the pool.
            let Some((node, Some(g))) = self.items.get(obj).map(|e| (e.node, e.geom)) else {
                continue;
            };
            let inherit =
                (self.shared.borrow().marks.get(obj)).is_some_and(|m| m.inherit.covers_shown());
            self.tree
                .set_visible(node, shown(&g, inherit, self.pooled.contains(&obj)));
        }
    }

    /// The items that are drawn as part of a `MultiEffect`'s or a
    /// `ShaderEffectSource`'s source: the source and what is below it,
    /// shown or not.
    fn effect_drawn(&mut self) -> &FxHashSet<ObjectId> {
        let mut sources: Vec<ObjectId> = self
            .effect_base
            .values()
            .flat_map(|(b, _)| b.source().into_iter().chain(b.scene_mask()))
            .chain(self.source_base.values().filter_map(|(b, _)| b.source))
            .chain(self.layer_base.keys().copied())
            .chain(self.picture_items.iter().copied())
            .chain(self.grab_items.iter().copied())
            .collect();
        sources.sort_unstable();
        sources.dedup();
        // A parent changes only with the item generation: the walk up from
        // every item is done again only when that or the sources change.
        if self.under_sources.0 == self.items_gen && self.under_sources.1 == sources {
            return &self.under_sources.2;
        }
        let drawn = self.under(&sources);
        self.under_sources = (self.items_gen, sources, drawn);
        &self.under_sources.2
    }

    /// `sources` and the items below them.
    fn under(&self, sources: &[ObjectId]) -> FxHashSet<ObjectId> {
        if sources.is_empty() {
            return FxHashSet::default();
        }
        self.items
            .keys()
            .filter(|obj| {
                let mut at = Some(*obj);
                while let Some(o) = at {
                    if sources.binary_search(&o).is_ok() {
                        return true;
                    }
                    at = self.items.get(o).and_then(|e| e.parent);
                }
                false
            })
            .collect()
    }

    /// Installs paint effects for painting items in `snap` and drops them
    /// for items that left it. Returns whether any were installed.
    fn sync_content_effects(&mut self, engine: &Engine, snap: &FrameSnapshot) -> bool {
        let (nodes, generation) = &self.content_synced;
        let same_items = *generation == self.items_gen;
        if same_items
            && nodes.len() == snap.items.len()
            && nodes.iter().zip(&snap.items).all(|(n, i)| *n == i.node)
        {
            return false;
        }
        let mut visible: FxHashSet<ObjectId> = snap
            .items
            .iter()
            .filter_map(|i| self.by_node.get(i.node).copied())
            .collect();
        // A hidden source is still drawn by its effect.
        visible.extend(self.effect_drawn().iter().copied());
        // With the same items, an item neither shown before nor now was
        // matched already: a scroll looks at the rows that came or went.
        let looked: Vec<ObjectId> = if same_items {
            visible
                .symmetric_difference(&self.content_shown)
                .copied()
                .collect()
        } else {
            self.items.keys().collect()
        };
        self.content_looked += looked.len() as u64;
        let mut installed = false;
        // A dropped display list changes the tree, so the frame composes
        // again and does not hand out a snapshot that is already stale.
        let mut dropped = false;
        let mut failed = Vec::new();
        for obj in looked {
            let Some(e) = self.items.get_mut(obj) else {
                continue;
            };
            let kind = e.class.kind;
            if !kind.paints() {
                continue;
            }
            let shown = visible.contains(&obj);
            // A Shape paints where its paths are, which need not be where
            // the item is: only its display list tells whether it is in the
            // frame, so it has one from the start and keeps it.
            // A ShaderEffectSource is often not shown itself, only
            // sampled: it reads its source all the same.
            let shown = shown || matches!(kind, Kind::Shape | Kind::Source);
            match (shown, e.painting) {
                (true, false) if kind == Kind::Text => {
                    // An effect here would read nothing: what the text
                    // paints is what its follow effect read, and that
                    // effect tells of each change from now on.
                    e.painting = true;
                    engine.untrack(|| content_effect(engine, obj, Kind::Text, &self.shared));
                    installed = true;
                }
                (true, false) => {
                    let shared = Rc::clone(&self.shared);
                    let o = obj;
                    match engine.effect_in(o, move |en| content_effect(en, o, kind, &shared)) {
                        Ok(n) => {
                            e.painting = true;
                            e.content_effect = Some(n);
                            installed = true;
                        }
                        Err(err) => failed.push(err),
                    }
                }
                (false, true) => {
                    if let Some(n) = e.content_effect.take() {
                        let _ = engine.graph().dispose(n);
                    }
                    e.painting = false;
                    if kind == Kind::Text
                        && let Some(m) = self.shared.borrow_mut().marks.get_mut(obj)
                    {
                        m.text_shown = false;
                    }
                    // Text that left the screen keeps its numbers only: the
                    // display list holds the glyph runs, so it goes too
                    // (ARCHITECTURE §7.5). Coming back paints it again.
                    if kind == Kind::Text {
                        e.paint = None;
                        self.tree.set_content(e.node, None);
                        dropped = true;
                    }
                    // A picture likewise: the display list is what keeps
                    // its pixels from being dropped under memory pressure
                    // (ARCHITECTURE §8.5).
                    if kind == Kind::Image {
                        e.paint = None;
                        self.tree.set_content(e.node, None);
                        crate::image::hidden(engine, obj);
                        dropped = true;
                    }
                }
                _ => {}
            }
        }
        // What failed is tried again on the next frame.
        self.content_synced = if failed.is_empty() {
            (snap.items.iter().map(|i| i.node).collect(), self.items_gen)
        } else {
            (Vec::new(), 0)
        };
        self.content_shown = visible;
        for err in failed {
            engine.log(
                LogLevel::Warning,
                SCENE_CATEGORY,
                format!("paint effect failed: {err}"),
            );
        }
        installed || dropped
    }

    // ------------------------------------------------------------ input

    /// Delivers a pointer event (pipeline steps 1-2). Returns whether an
    /// item or handler took it.
    pub fn pointer_event(&mut self, engine: &Engine, ev: &PointerEvent) -> bool {
        crate::keys::note_pointer(engine, ev);
        self.pointer_event_without_keyboard(engine, ev)
    }

    /// [`QuickScene::pointer_event`] for an event whose modifiers say
    /// nothing of the keyboard, so the modifiers held stay as they were:
    /// one the scene made of a touch or for an assistive technology, or
    /// one from a window without the keyboard, which the platform tells of
    /// no modifiers while another window of the application has them.
    pub fn pointer_event_without_keyboard(&mut self, engine: &Engine, ev: &PointerEvent) -> bool {
        // As on qml6, a button pressed or let go where the pointer was not
        // is the pointer moving there first: what it left stops being
        // hovered, and a tool tip shown for that is gone, before the press
        // lands (`features/input/press-moves-pointer-first.feature`). Every
        // window system's events come this way, so none of them has to.
        // A finger has no hover to move, and qml6 tells its press alone.
        let mut moved = false;
        if let (PointerKind::Press | PointerKind::Release, Some(button)) = (ev.kind, ev.button)
            && ev.source.device != PointerSource::FINGER.device
            && self.pointer.at != Some(ev.pos)
        {
            let before = match ev.kind {
                PointerKind::Press => ev.buttons - button,
                _ => ev.buttons | button,
            };
            let to = PointerEvent {
                kind: PointerKind::Move,
                button: None,
                buttons: before,
                ..*ev
            };
            moved = self.deliver_pointer(engine, &to);
        }
        self.deliver_pointer(engine, ev) || moved
    }

    /// One pointer event as it comes, with no move put in front of it: for
    /// a press that is not the pointer, such as an assistive technology's.
    pub(crate) fn deliver_pointer(&mut self, engine: &Engine, ev: &PointerEvent) -> bool {
        self.note_input();
        let _acting = crate::input::Delivering::begin(engine);
        // Who watches it is decided before delivery: a handler may hide
        // or move what the press came to.
        let route = self.watched_route(engine, ev);
        // A wheel event tells the buttons that are held (`wheel.buttons`).
        self.pointer.held = match ev.kind {
            PointerKind::Press | PointerKind::Move | PointerKind::Release => ev.buttons,
            PointerKind::Cancel | PointerKind::Leave => MouseButtons::empty(),
        };
        let handled = match self.pointer.portal {
            Some(through) if ev.kind != PointerKind::Press => {
                let mapped = self.through_portal(engine, through, ev);
                self.deliver(engine, &mapped)
            }
            _ => self.deliver(engine, ev),
        };
        if self.pointer.grab.is_none()
            && self.pointer.passive.is_empty()
            && self.pointer.watched.is_empty()
        {
            self.pointer.portal = None;
        }
        self.pointer.cursor = self.cursor_for(engine, ev);
        self.watched_pointer(engine, ev, &route, handled);
        handled
    }

    /// The item that holds the pointer's press, if one does: for a
    /// TapHandler's grab, the item it is in.
    pub(crate) fn pointer_grab(&self, engine: &Engine) -> Option<ObjectId> {
        match self.pointer.grab {
            Some(Grab::Mouse(o) | Grab::Item(o)) => Some(o),
            Some(Grab::Tap(h)) => crate::input::tap_handler_target(engine, h),
            None => None,
        }
    }

    /// `ev` where the portal that took its press shows the item that holds
    /// it; off every item when the pointer is off it, so that a release
    /// there is no click.
    fn through_portal(
        &self,
        engine: &Engine,
        (portal, item): (ObjectId, ObjectId),
        ev: &PointerEvent,
    ) -> PointerEvent {
        let pos = crate::pointer_portal::portal(engine, portal)
            .filter(|_| engine.is_alive(portal))
            .and_then(|find| crate::pointer_portal::map(engine, find, portal, Some(item), ev.pos))
            .map_or(kurbo::Point::new(f64::MIN, f64::MIN), |(_, p)| p);
        PointerEvent { pos, ..*ev }
    }

    /// The `Qt.CursorShape` the pointer shows over the scene, as of the
    /// last pointer event: `Qt.ArrowCursor` (0) unless something under it
    /// says otherwise.
    pub fn cursor_shape(&self) -> i32 {
        self.pointer.cursor
    }

    /// The cursor after `ev`: the shape of the topmost thing under the
    /// pointer that has one ([`cursor_of`]). Over the end of a TableView's
    /// column it is the TableView's, kept while the end is dragged, off it
    /// too.
    fn cursor_for(&mut self, engine: &Engine, ev: &PointerEvent) -> i32 {
        self.pointer.cursor_shapes = engine.extension::<CursorShapes>().0.get();
        if matches!(ev.kind, PointerKind::Leave | PointerKind::Cancel) {
            self.pointer.at = None;
            self.pointer.cursor_resizes = false;
            return 0;
        }
        self.pointer.at = Some(ev.pos);
        if !ev.buttons.is_empty() && self.pointer.cursor_resizes {
            return self.pointer.cursor;
        }
        // A move has found what is under it already, in this frame's
        // picture; what else comes looks once.
        if self.pointer.hits_at != Some((ev.pos, self.frame)) {
            self.pointer.hits = self.hits(engine, ev.pos);
            self.pointer.hits_at = Some((ev.pos, self.frame));
        }
        let hits = &self.pointer.hits;
        let resize = if ev.buttons.is_empty() {
            crate::views::table::resize_cursor(engine, hits, |o| local_point(engine, o, ev.pos))
        } else {
            None
        };
        self.pointer.cursor_resizes = resize.is_some();
        resize.unwrap_or_else(|| cursor_of(engine, hits))
    }

    /// At the frame, after a `cursorShape` changed: the cursor of what the
    /// pointer was last over. What has come under a pointer that stays
    /// shows at its next move, as on qml6.
    fn cursor_again(&mut self, engine: &Engine) {
        let changes = engine.extension::<CursorShapes>().0.get();
        if changes == self.pointer.cursor_shapes {
            return;
        }
        self.pointer.cursor_shapes = changes;
        let Some(at) = self.pointer.at else {
            return;
        };
        if self.pointer.cursor_resizes || self.pointer.hits_at.is_none_or(|(p, _)| p != at) {
            return;
        }
        self.pointer.cursor = cursor_of(engine, &self.pointer.hits);
    }

    fn deliver(&mut self, engine: &Engine, ev: &PointerEvent) -> bool {
        match ev.kind {
            PointerKind::Press => self.press(engine, ev),
            PointerKind::Move => self.moved(engine, ev),
            PointerKind::Release => self.release(engine, ev),
            PointerKind::Cancel => {
                let mut handled = self.cancel(engine, ev);
                for h in std::mem::take(&mut self.pointer.watched) {
                    tap_ungrab(
                        engine,
                        h,
                        grab_transition::CANCEL_GRAB_PASSIVE,
                        ev.pos,
                        point_state::UPDATED,
                    );
                    handled = true;
                }
                crate::handlers::canceled(engine);
                handled
            }
            PointerKind::Leave => {
                self.update_hover(engine, ev, &[]);
                false
            }
        }
    }

    /// Offers a wheel event to the items under it, topmost first.
    /// Returns whether one of them used it. An event nothing uses changes
    /// nothing, so it asks for no frame.
    pub fn wheel_event(&mut self, engine: &Engine, ev: &crate::input::WheelEvent) -> bool {
        self.wheel_event_held(engine, ev, self.pointer.held)
    }

    /// [`QuickScene::wheel_event`] for a host that knows which buttons are
    /// held without having sent the presses (a test that names them).
    pub fn wheel_event_held(
        &mut self,
        engine: &Engine,
        ev: &crate::input::WheelEvent,
        buttons: MouseButtons,
    ) -> bool {
        crate::keys::set_keyboard_modifiers(engine, ev.modifiers);
        self.offer_wheel(engine, ev, buttons)
    }

    /// [`QuickScene::wheel_event`] for an event whose modifiers say nothing
    /// of the keyboard, as [`QuickScene::pointer_event_without_keyboard`].
    pub fn wheel_event_without_keyboard(
        &mut self,
        engine: &Engine,
        ev: &crate::input::WheelEvent,
    ) -> bool {
        self.offer_wheel(engine, ev, self.pointer.held)
    }

    fn offer_wheel(
        &mut self,
        engine: &Engine,
        ev: &crate::input::WheelEvent,
        buttons: MouseButtons,
    ) -> bool {
        self.note_input();
        let _acting = crate::input::Delivering::begin(engine);
        let hits = self.hits(engine, ev.pos);
        let route = self.watched_wheel_route(engine, &hits);
        let taken = crate::wheel::deliver(engine, &hits, ev, buttons);
        self.watched_wheel(engine, ev, &route, taken);
        taken
    }

    /// Offers a pinch the platform recognised (a touchpad's) to the
    /// `PinchHandler`s under it. Returns whether one took it.
    pub fn pinch_event(&mut self, engine: &Engine, g: &crate::handlers::PinchGesture) -> bool {
        self.note_input();
        let _acting = crate::input::Delivering::begin(engine);
        let hits = self.hits(engine, g.center);
        crate::handlers::pinch_gesture(engine, g, &hits)
    }

    /// The items under `pos` (scene coordinates), topmost first, as a
    /// press there meets them: what an open modal popup shuts off is left
    /// out. For tools that ask what covers what (the design audit).
    pub fn items_at(&self, engine: &Engine, pos: kurbo::Point) -> Vec<ObjectId> {
        self.hits(engine, pos)
    }

    /// Whether `obj` is a row a view made and does not show (or keeps in
    /// its pool): it and what is inside it are neither painted nor laid
    /// out until the view shows it. For tools that ask what is shown (the
    /// design audit).
    pub fn is_culled(&self, obj: ObjectId) -> bool {
        self.culled.0.contains(&obj) || self.pooled.contains(&obj)
    }

    /// The items drawn under `pos`, topmost first, those a modal popup
    /// shuts off included, those at opacity 0 not.
    pub fn items_drawn_at(&self, engine: &Engine, pos: kurbo::Point) -> Vec<ObjectId> {
        let Some(snap) = &self.snapshot else {
            return Vec::new();
        };
        hit_test_seen(snap, pos)
            .filter_map(|n| self.by_node.get(n).copied())
            .filter(|o| engine.is_alive(*o))
            .collect()
    }

    /// Whether a frame has composed the scene as it is now, with the root
    /// it shows: what hit testing finds things in.
    pub(crate) fn has_picture(&self) -> bool {
        self.snapshot.is_some() && self.root.is_some() && self.pictured == self.root
    }

    /// What was posted to the scene's windows since it last took it.
    pub(crate) fn take_posted(&mut self) -> Vec<(ObjectId, crate::live_input::Input)> {
        std::mem::take(&mut self.shared.borrow_mut().posted)
    }

    /// Items under `pos`, topmost first.
    pub(crate) fn hits(&self, engine: &Engine, pos: kurbo::Point) -> Vec<ObjectId> {
        let mut hits = self.hits_covered(engine, pos);
        crate::layer::trim_windows(engine, self.layer, &self.nested, &mut hits);
        hits
    }

    /// [`Self::hits`] with what a modal popup keeps the pointer from.
    fn hits_covered(&self, engine: &Engine, pos: kurbo::Point) -> Vec<ObjectId> {
        let Some(snap) = &self.snapshot else {
            return Vec::new();
        };
        let mut hits: Vec<ObjectId> = hit_test_beyond(snap, pos)
            .filter_map(|h| Some((*self.by_node.get(h.node)?, h.inside)))
            .filter(|(o, _)| engine.is_alive(*o))
            // A Shape that takes points by its fill lets the rest through,
            // as an item does with what its `containmentMask` leaves out.
            .filter(|(o, inside)| {
                takes_pointer(engine, *o, *inside, || local_point(engine, *o, pos))
            })
            .map(|(o, _)| o)
            .collect();
        // What was hidden since the frame is still in its picture: a tool
        // tip that closed as the pointer moved off what it was shown for,
        // on the move just before this press. qml6 finds the items as they
        // are, so the pointer goes through it.
        if !self.shared.borrow().queued[Dirty::GEOM.slot()].is_empty() {
            hits.retain(|o| crate::item::on_screen_now(engine, *o));
        }
        hits
    }

    fn press(&mut self, engine: &Engine, ev: &PointerEvent) -> bool {
        let button = ev.button.unwrap_or(MouseButtons::LEFT);
        if let Some(Grab::Mouse(m)) = self.pointer.grab
            && engine.is_alive(m)
        {
            // Another button while one is held goes to the same area.
            let held = ev.buttons.bits() as i32 & accepted_buttons(engine, m);
            set(
                engine,
                m,
                MouseArea::PRESSED_BUTTONS.index,
                Value::Int(held),
            );
            return true;
        }
        if let Some(Grab::Item(o)) = self.pointer.grab
            && engine.is_alive(o)
        {
            // Another button while one is held changes nothing for it.
            return true;
        }
        self.pointer.grab = None;
        self.pointer.passive.clear();
        self.pointer.watched.clear();
        self.pointer.press_pos = ev.pos;
        self.pointer.double = false;
        crate::flickable::drag::pressed(engine, ev.time);
        crate::handlers::pressed(engine, ev);
        let mut handled = false;
        let mut hits = self.hits_covered(engine, ev.pos);
        self.pointer.press_window =
            (hits.first()).and_then(|o| crate::layer::nested_window_of(engine, *o));
        crate::layer::trim_windows(engine, self.layer, &self.nested, &mut hits);
        // After the hits: a popup that closes on this press still keeps
        // it from what it covered.
        crate::layer::pointer(engine, self.layers(), ev.pos);
        crate::layer::press(engine, self.pressed_layer(), ev);
        // A press on content that is flung stops it, and is not a click
        // on what was flung past.
        if let Some(f) = crate::flickable::fling::catch(engine, &hits) {
            self.pointer.grab = Some(Grab::Item(f));
            return true;
        }
        // The end of a table's column or row the user resizes is the
        // table's, before the cells' over it.
        if button == MouseButtons::LEFT
            && let Some(v) =
                crate::views::table::catch_resize(engine, &hits, |o| local_point(engine, o, ev.pos))
        {
            self.pointer.grab = Some(Grab::Item(v));
            return true;
        }
        // A portal among them passes the press on to the items it shows
        // there when nothing above it takes it, before what lies beneath.
        let portal = hits
            .iter()
            .position(|o| crate::pointer_portal::portal(engine, *o).is_some());
        let split = portal.unwrap_or(hits.len());
        if self.press_hits(engine, ev, &hits[..split], button, &mut handled) {
            return true;
        }
        if let Some(i) = portal
            && self.press_through(engine, hits[i], ev, button, &mut handled)
        {
            return true;
        }
        if self.press_hits(engine, ev, &hits[split..], button, &mut handled) {
            return true;
        }
        if !handled
            && button == MouseButtons::RIGHT
            && let Some((o, _)) = crate::context_menu::taker(engine, hits)
        {
            self.pointer.context = Some(o);
            return true;
        }
        handled
    }

    /// Offers a press to `hits`, topmost first. True: one of them took the
    /// pointer.
    fn press_hits(
        &mut self,
        engine: &Engine,
        ev: &PointerEvent,
        hits: &[ObjectId],
        button: MouseButtons,
        handled: &mut bool,
    ) -> bool {
        for (i, &obj) in hits.iter().enumerate() {
            // Drag and point handlers grab passively, and see it first.
            *handled |= crate::handlers::press(engine, obj, ev);
            // An item's pointer handlers see the event before the item.
            for h in resources_in(engine, obj) {
                if !is_a::<TapHandler>(engine, h)
                    || !crate::input::tap_handler_enabled(engine, h)
                    || num(engine, h, TapHandler::ACCEPTED_BUTTONS.index) as i32
                        & button.bits() as i32
                        == 0
                    || !crate::input::TAP_ACCEPTED.fit(engine, h, ev.source, ev.modifiers)
                {
                    continue;
                }
                // As in Qt the point is there when `pressed` changes, and
                // says so after it.
                crate::input::tap_point_pressed(engine, h, ev);
                // The grab is told first, as in Qt.
                let policy = num(engine, h, TapHandler::GESTURE_POLICY.index) as i32;
                let passive = policy == gesture_policy::DRAG_THRESHOLD;
                let grab = if passive {
                    grab_transition::GRAB_PASSIVE
                } else {
                    grab_transition::GRAB_EXCLUSIVE
                };
                let point =
                    crate::input::tap_grab_point(engine, h, ev.pos, point_state::PRESSED, true);
                emit(engine, h, "grabChanged", &[Value::Int(grab), point]);
                if !engine.is_alive(h) {
                    continue;
                }
                set(engine, h, TapHandler::PRESSED.index, Value::Bool(true));
                crate::input::tap_point_changed(engine, h);
                crate::long_press::pressed(engine, h, ev.time);
                if passive {
                    self.pointer.passive.push(h);
                    self.pointer.watched.push(h);
                    *handled = true;
                } else {
                    self.pointer.grab = Some(Grab::Tap(h));
                    // As in Qt, the handlers of the items below still see
                    // the press, so that a drag can take it from the tap
                    // (features/input/pointer-handler-grabs.feature).
                    for &below in &hits[i + 1..] {
                        crate::handlers::press(engine, below, ev);
                    }
                    return true;
                }
            }
            if is_a::<MouseArea>(engine, obj)
                && mouse_area_enabled(engine, obj)
                && accepted_buttons(engine, obj) & button.bits() as i32 != 0
                && self.press_mouse_area(engine, obj, ev, button)
            {
                return true;
            }
            if let Some(h) = crate::pointer_item::pointer_item(engine, obj) {
                // Areas around it that drag from their children hear it first.
                crate::mouse_drag::filter_press(engine, obj, ev);
                if (h.press)(engine, obj, ev, local_point(engine, obj, ev.pos)) {
                    self.pointer.grab = Some(Grab::Item(obj));
                    return true;
                }
                crate::mouse_drag::filter_undo(engine);
            }
        }
        false
    }

    /// Offers a press to the items `portal` shows under it. True: one of
    /// them took the pointer, and the events that follow go through it.
    fn press_through(
        &mut self,
        engine: &Engine,
        portal: ObjectId,
        ev: &PointerEvent,
        button: MouseButtons,
        handled: &mut bool,
    ) -> bool {
        let Some((item, pos)) = crate::pointer_portal::portal(engine, portal)
            .and_then(|find| crate::pointer_portal::map(engine, find, portal, None, ev.pos))
        else {
            return false;
        };
        let mapped = PointerEvent { pos, ..*ev };
        let hits = crate::pointer_portal::hits_in(engine, item, pos);
        self.pointer.portal = Some((portal, item));
        if self.press_hits(engine, &mapped, &hits, button, handled) {
            return true;
        }
        if self.pointer.passive.is_empty() {
            self.pointer.portal = None;
        }
        false
    }

    fn press_mouse_area(
        &mut self,
        engine: &Engine,
        m: ObjectId,
        ev: &PointerEvent,
        button: MouseButtons,
    ) -> bool {
        // Areas around it that drag from their children hear it first.
        crate::mouse_drag::filter_press(engine, m, ev);
        let local = local_point(engine, m, ev.pos);
        set_mouse_pos(engine, m, local);
        let entered = set_contains(engine, m, true);
        if entered {
            emit(engine, m, "entered", &[]);
        }
        // As in Qt, `pressed` comes before `pressedChanged`.
        let taken = engine.batch(|| {
            set_pressed(engine, m, true);
            set(
                engine,
                m,
                MouseArea::PRESSED_BUTTONS.index,
                Value::Int(button.bits() as i32),
            );
            let taken = emit_mouse(engine, m, "pressed", ev, local, false);
            if !taken {
                set_pressed(engine, m, false);
                set(engine, m, MouseArea::PRESSED_BUTTONS.index, Value::Int(0));
            }
            taken
        });
        if !taken {
            // Rejected: the press goes on to the items below.
            if entered && !hover_enabled(engine, m) && set_contains(engine, m, false) {
                emit(engine, m, "exited", &[]);
            }
            crate::mouse_drag::filter_undo(engine);
            return false;
        }
        self.pointer.grab = Some(Grab::Mouse(m));
        crate::mouse_drag::pressed(engine, m, ev);
        crate::press_and_hold::pressed(engine, m);
        if let Some((last, t, p)) = self.pointer.last_click
            && last == m
            && ev.time.saturating_since(t) <= DOUBLE_CLICK_INTERVAL
            && (ev.pos - p).hypot() <= DRAG_THRESHOLD
        {
            self.pointer.last_click = None;
            // As qml6 tells it, a double-click something hears is no
            // click, even turned down; one nothing hears is a click.
            self.pointer.double = engine
                .signal_index(m, "doubleClicked")
                .is_ok_and(|s| engine.signal_connected(m, s));
            emit_mouse(engine, m, "doubleClicked", ev, local, false);
        }
        true
    }

    fn moved(&mut self, engine: &Engine, ev: &PointerEvent) -> bool {
        let mut handled = false;
        // The layer sees a drag before anything under it does: a drawer
        // dragged in from the edge takes the pointer from what was pressed
        // there, passive grabs included.
        if !ev.buttons.is_empty()
            && let Some(o) =
                crate::layer::take(engine, self.pressed_layer(), self.pointer.press_pos, ev)
            && self.pointer.grab != Some(Grab::Item(o))
        {
            self.cancel(engine, ev);
            crate::handlers::canceled(engine);
            self.pointer.grab = Some(Grab::Item(o));
        }
        // A pointer handler whose gesture begins takes the pointer from
        // what holds it. As qml6 tells it, what held the pointer hears that
        // its press was cancelled before the handler becomes active, and a
        // TapHandler that only watched the press after.
        let held = match self.pointer.grab {
            Some(Grab::Mouse(o) | Grab::Tap(o) | Grab::Item(o)) => Some(o),
            None => None,
        };
        if let Some(h) = crate::handlers::moved(engine, ev, held) {
            let watching = std::mem::take(&mut self.pointer.passive);
            self.cancel(engine, ev);
            crate::handlers::activate(engine, h, ev, held);
            for t in watching {
                cancel_tap(engine, t, ev.pos, None);
            }
            self.pointer.grab = Some(Grab::Item(h));
            handled = true;
        }
        if (ev.pos - self.pointer.press_pos).hypot()
            > crate::system_prefs::start_drag_distance(engine)
        {
            // A drag is not a tap.
            for h in std::mem::take(&mut self.pointer.passive) {
                cancel_tap(engine, h, ev.pos, None);
            }
            // Nor a long press, for a handler that keeps the press.
            if let Some(Grab::Tap(h)) = self.pointer.grab {
                crate::long_press::moved_away(engine, h);
            }
        }
        // Nor is a press that leaves the item, wherever it goes next.
        let (over, off): (Vec<ObjectId>, Vec<ObjectId>) = std::mem::take(&mut self.pointer.passive)
            .into_iter()
            .partition(|h| over_tap_target(engine, *h, ev.pos));
        self.pointer.passive = over;
        for h in off {
            cancel_tap(engine, h, ev.pos, None);
        }
        for h in &self.pointer.passive {
            if engine.is_alive(*h) {
                crate::input::tap_point_moved(engine, *h, ev);
            }
        }
        // An area that drags from its children hears the move first, and
        // takes the press when its drag starts.
        if let Some(m) = crate::mouse_drag::filter_move(engine, ev) {
            self.cancel(engine, ev);
            self.pointer.grab = Some(Grab::Mouse(m));
            return true;
        }
        // A Flickable around whatever holds the press may take it for a
        // drag; the holder is told its press was cancelled.
        let holder = match self.pointer.grab {
            Some(Grab::Mouse(o) | Grab::Item(o)) => Some(o),
            Some(Grab::Tap(h)) => crate::input::tap_handler_target(engine, h),
            None => None,
        };
        // So may a PathView around it.
        if let Some(f) = holder.and_then(|o| {
            crate::flickable::drag::steal(engine, o, self.pointer.press_pos, ev)
                .or_else(|| crate::views::path_view::steal(engine, o, self.pointer.press_pos, ev))
        }) {
            self.cancel(engine, ev);
            self.pointer.grab = Some(Grab::Item(f));
        }
        match self.pointer.grab {
            Some(Grab::Mouse(m)) if engine.is_alive(m) => {
                // The target moves first: the position is then the one in
                // the area where it went.
                crate::mouse_drag::moved(engine, m, ev);
                let local = local_point(engine, m, ev.pos);
                let inside = contains_point(engine, m, local);
                // As in Qt, crossing the edge is told before the position
                // changes: `entered` and `exited` read the last one.
                if set_contains(engine, m, inside) {
                    emit(engine, m, if inside { "entered" } else { "exited" }, &[]);
                }
                set_mouse_pos(engine, m, local);
                emit_mouse(engine, m, "positionChanged", ev, local, false);
                // Nothing else hovers while a MouseArea holds the press.
                return true;
            }
            Some(Grab::Tap(h)) if engine.is_alive(h) => {
                let policy = num(engine, h, TapHandler::GESTURE_POLICY.index) as i32;
                let inside = over_tap_target(engine, h, ev.pos);
                if !inside
                    && matches!(
                        policy,
                        gesture_policy::WITHIN_BOUNDS | gesture_policy::DRAG_WITHIN_BOUNDS
                    )
                {
                    self.pointer.grab = None;
                    cancel_tap(engine, h, ev.pos, Some(LetGo::Moved));
                } else {
                    crate::input::tap_point_moved(engine, h, ev);
                }
                handled = true;
            }
            Some(Grab::Item(o)) if engine.is_alive(o) => {
                if let Some(h) = crate::pointer_item::pointer_item(engine, o) {
                    (h.moved)(engine, o, ev, local_point(engine, o, ev.pos));
                }
                handled = true;
            }
            _ => {}
        }
        let hits = self.hits(engine, ev.pos);
        handled |= self.update_hover(engine, ev, &hits);
        self.pointer.hits = hits;
        self.pointer.hits_at = Some((ev.pos, self.frame));
        handled || !self.pointer.passive.is_empty()
    }

    fn release(&mut self, engine: &Engine, ev: &PointerEvent) -> bool {
        if let Some(o) = self.pointer.context.take() {
            self.pointer.grab = None;
            if engine.is_alive(o)
                && let Some((o, hook)) = crate::context_menu::taker(engine, [o])
            {
                let at = local_point(engine, o, ev.pos);
                (hook.request)(engine, o, at, crate::context_menu::ContextMenuReason::Mouse);
            }
            return true;
        }
        let mut handled = false;
        crate::layer::pointer(engine, self.layers(), ev.pos);
        crate::layer::release(engine, self.pressed_layer(), ev);
        crate::mouse_drag::filter_release(engine, ev);
        match self.pointer.grab {
            Some(Grab::Mouse(m)) if engine.is_alive(m) => {
                let held = ev.buttons.bits() as i32 & accepted_buttons(engine, m);
                if held != 0 {
                    // Other accepted buttons are still down.
                    set(
                        engine,
                        m,
                        MouseArea::PRESSED_BUTTONS.index,
                        Value::Int(held),
                    );
                    return true;
                }
                self.pointer.grab = None;
                let local = local_point(engine, m, ev.pos);
                // A press that became a drag is no click.
                let inside =
                    contains_point(engine, m, local) && !crate::mouse_drag::dragged(engine, m);
                set_mouse_pos(engine, m, local);
                let was_held = crate::press_and_hold::ended(engine, m);
                let released = MouseEvent {
                    was_held,
                    ..mouse_event(ev, local, inside)
                };
                // As in Qt, `released` reads `pressed` as false but comes
                // before `pressedChanged`: what is bound to `pressed`, a
                // `Drag.active` that the handler drops, still holds.
                engine.batch(|| {
                    set_pressed(engine, m, false);
                    set(engine, m, MouseArea::PRESSED_BUTTONS.index, Value::Int(0));
                    emit_mouse_event(engine, m, "released", released);
                });
                if inside && !was_held && !self.pointer.double {
                    emit_mouse(engine, m, "clicked", ev, local, true);
                    self.pointer.last_click = Some((m, ev.time, ev.pos));
                }
                crate::mouse_drag::released(engine, m);
                if engine.is_alive(m) {
                    if hover_enabled(engine, m) {
                        if !self.pointer.hovered.contains(&m) {
                            self.pointer.hovered.push(m);
                        }
                    } else if set_contains(engine, m, false) {
                        emit(engine, m, "exited", &[]);
                    }
                }
                handled = true;
            }
            Some(Grab::Tap(h)) if engine.is_alive(h) => {
                self.pointer.grab = None;
                let inside = over_tap_target(engine, h, ev.pos);
                if inside {
                    self.tap(engine, h, ev);
                    tap_ungrab(
                        engine,
                        h,
                        grab_transition::UNGRAB_EXCLUSIVE,
                        ev.pos,
                        point_state::RELEASED,
                    );
                } else {
                    cancel_tap(engine, h, ev.pos, Some(LetGo::Released));
                }
                handled = true;
            }
            Some(Grab::Item(o)) if engine.is_alive(o) => {
                self.pointer.grab = None;
                if let Some(h) = crate::pointer_item::pointer_item(engine, o) {
                    (h.release)(engine, o, ev, local_point(engine, o, ev.pos));
                }
                handled = true;
            }
            _ => self.pointer.grab = None,
        }
        for h in std::mem::take(&mut self.pointer.passive) {
            if engine.is_alive(h) {
                // The item may have moved from under a pointer that did not.
                if over_tap_target(engine, h, ev.pos) {
                    self.tap(engine, h, ev);
                } else {
                    cancel_tap(engine, h, ev.pos, None);
                }
                handled = true;
            }
        }
        // After every tap, as in Qt, and for a tap that was cancelled too.
        for h in std::mem::take(&mut self.pointer.watched) {
            tap_ungrab(
                engine,
                h,
                grab_transition::UNGRAB_PASSIVE,
                ev.pos,
                point_state::RELEASED,
            );
            handled = true;
        }
        // After the taps, as in Qt: a PointHandler lets go after the
        // TapHandler beside it has tapped.
        crate::handlers::released(engine, ev);
        self.pointer.double = false;
        // A MouseArea's hover follows at the next move, as in Qt; the
        // other items' hover follows now.
        let hits = self.hits(engine, ev.pos);
        self.update_item_hover(engine, ev, &hits);
        handled
    }

    fn cancel(&mut self, engine: &Engine, ev: &PointerEvent) -> bool {
        let mut handled = self.pointer.context.take().is_some();
        match self.pointer.grab.take() {
            Some(Grab::Mouse(m)) if engine.is_alive(m) => {
                mouse_canceled(engine, m);
                handled = true;
            }
            Some(Grab::Tap(h)) if engine.is_alive(h) => {
                cancel_tap(engine, h, ev.pos, Some(LetGo::Taken));
                handled = true;
            }
            Some(Grab::Item(o)) if engine.is_alive(o) => {
                if let Some(h) = crate::pointer_item::pointer_item(engine, o) {
                    (h.cancel)(engine, o);
                }
                handled = true;
            }
            _ => {}
        }
        for h in std::mem::take(&mut self.pointer.passive) {
            cancel_tap(engine, h, ev.pos, None);
            handled = true;
        }
        crate::mouse_drag::filter_cancel(engine);
        handled
    }

    fn tap(&mut self, engine: &Engine, h: ObjectId, ev: &PointerEvent) {
        // A press that was a long press is no tap when it is let go.
        if crate::long_press::ended(engine, h) {
            crate::input::tap_point_moved(engine, h, ev);
            set(engine, h, TapHandler::PRESSED.index, Value::Bool(false));
            if engine.is_alive(h) && crate::input::tap_point_clear(engine, h) {
                crate::input::tap_point_changed(engine, h);
            }
            return;
        }
        let button = ev.button.unwrap_or(MouseButtons::LEFT);
        let count = match self.pointer.taps.get(&h) {
            Some((t, p, b, c))
                if *b == button
                    && ev.time.saturating_since(*t) <= DOUBLE_CLICK_INTERVAL
                    && (ev.pos - *p).hypot() <= DRAG_THRESHOLD =>
            {
                c + 1
            }
            _ => 1,
        };
        self.pointer
            .taps
            .insert(h, (ev.time, ev.pos, button, count));
        // As in Qt the tap is told while the handler still reads as
        // pressed, with the point where the button came up and no button
        // in it; then the handler is not pressed, then the point is empty.
        crate::input::tap_point_moved(engine, h, ev);
        set(engine, h, TapHandler::TAP_COUNT.index, Value::Int(count));
        let point = crate::input::tap_event_point(engine, h, ev.pos, point_state::RELEASED);
        let args = [point, Value::Int(button.bits() as i32)];
        emit(engine, h, "tapped", &args);
        match count {
            1 => emit(engine, h, "singleTapped", &args),
            2 => emit(engine, h, "doubleTapped", &args),
            _ => {}
        }
        if !engine.is_alive(h) {
            return;
        }
        set(engine, h, TapHandler::PRESSED.index, Value::Bool(false));
        if crate::input::tap_point_clear(engine, h) {
            crate::input::tap_point_changed(engine, h);
        }
    }

    /// Hover of the items that are not MouseAreas (`pointer_item.rs`).
    fn update_item_hover(&mut self, engine: &Engine, ev: &PointerEvent, hits: &[ObjectId]) {
        crate::pointer_item::update_hover(engine, hits, &mut self.pointer.item_hovered);
        crate::handlers::hover(engine, ev, hits);
        crate::pointer_item::hover_moved(engine, &self.pointer.item_hovered, |o| {
            local_point(engine, o, ev.pos)
        });
    }

    /// Hover for `hoverEnabled` MouseAreas, as Qt 6.11 delivers it
    /// (observed on qml6; `features/input/mouse-area-hover*.feature`): the
    /// topmost hover-enabled area under the pointer takes the hover,
    /// together with the hover-enabled areas it is inside. Areas beneath it
    /// get nothing, even when the top one is disabled.
    fn update_hover(&mut self, engine: &Engine, ev: &PointerEvent, hits: &[ObjectId]) -> bool {
        self.update_item_hover(engine, ev, hits);
        let grabbed = match self.pointer.grab {
            Some(Grab::Mouse(m)) => Some(m),
            _ => None,
        };
        let now: Vec<ObjectId> = hover_chain(engine, hits)
            .into_iter()
            .filter(|o| Some(*o) != grabbed)
            .collect();
        // Hover carries no button, whatever is held.
        let hover = PointerEvent {
            button: None,
            buttons: MouseButtons::empty(),
            ..*ev
        };
        // The innermost area first, each with its own position change
        // before the next one hears anything.
        for m in &now {
            let local = local_point(engine, *m, ev.pos);
            let entering = !engine
                .read(*m, MouseArea::CONTAINS_MOUSE.index)
                .to_boolean();
            if entering {
                // `containsMouse` and the position change together, so
                // that a handler of either reads the other as it is now.
                engine.batch(|| {
                    set_contains(engine, *m, true);
                    set_mouse_pos(engine, *m, local);
                });
                emit(engine, *m, "entered", &[]);
            } else {
                set_mouse_pos(engine, *m, local);
            }
            if ev.kind == PointerKind::Move && engine.is_alive(*m) {
                emit_mouse(engine, *m, "positionChanged", &hover, local, false);
            }
        }
        // The areas that were left exit last, in the order they were
        // entered, and keep the last position they had.
        let mut hovered = std::mem::take(&mut self.pointer.hovered);
        hovered.retain(|o| {
            if now.contains(o) {
                return true;
            }
            if Some(*o) != grabbed && engine.is_alive(*o) && set_contains(engine, *o, false) {
                emit(engine, *o, "exited", &[]);
            }
            false
        });
        for m in &now {
            if !hovered.contains(m) {
                hovered.push(*m);
            }
        }
        let any = !now.is_empty();
        self.pointer.hovered = hovered;
        any
    }
}

// ------------------------------------------- what effects and hooks call

/// Follows the entries of a `transform` list. Made only for an item whose
/// list has some (see [`QuickScene::follow_list`]).
fn list_effect(e: &Engine, obj: ObjectId, shared: &SharedRc) {
    if !e.is_alive(obj) {
        return;
    }
    let list = crate::transform::list_map(e, obj);
    mark(shared, |s| s.list(obj, list));
}

fn polish_effect(e: &Engine, obj: ObjectId, kind: Kind, shared: &SharedRc) {
    if !e.is_alive(obj) {
        return;
    }
    match kind {
        Kind::Row => positioners::track(e, obj, Which::Row),
        Kind::Column => positioners::track(e, obj, Which::Column),
        Kind::Managed => crate::layouts::read_inputs(e, obj),
        Kind::Canvas => crate::canvas::read_inputs(e, obj),
        // A Text is followed by `text::follow_into` instead.
        Kind::Text
        | Kind::Item
        | Kind::Rectangle
        | Kind::Image
        | Kind::Editor
        | Kind::Shape
        | Kind::MultiEffect
        | Kind::Shader
        | Kind::Source
        | Kind::External => {
            return;
        }
    }
    let retrack =
        (shared.borrow_mut().marks.get_mut(obj)).is_some_and(|m| std::mem::take(&mut m.retrack));
    if !retrack {
        // Due first, as where it is told: the host may be woken.
        positioners::mark_due(e, obj);
        mark(shared, |s| s.set(obj, Dirty::POLISH, |_| ()));
    }
}

/// What the inputs `t` a Text read make the scene do: lay it out again,
/// paint it again, or nothing.
fn text_polish(e: &Engine, obj: ObjectId, t: TextInputs, shared: &SharedRc) {
    // A new text was measured as it was completed; laid out as it still
    // is, it is not polished to be measured again.
    let measured = text::completion_measured(e, obj, &t);
    let (same, same_layout, shown, known) = match shared.borrow().marks.get(obj) {
        Some(m) => match &m.text {
            Some(was) => (**was == t, was.lays_out_as(&t), m.text_shown, true),
            None => (false, false, m.text_shown, false),
        },
        // Not shown by the scene.
        None => return,
    };
    // Something it reads changed and it came out the same (the width its
    // own measuring gave it, where it does not elide to it): neither what
    // it measures nor how it looks moves. A document changes inside (a
    // picture arrives) without changing the inputs.
    if t.rich.is_none() && same {
        return;
    }
    // Only how it is painted changed (a colour): it measures the same.
    let polish = !measured && !(t.rich.is_none() && same_layout);
    // A text that paints nothing (hidden, or empty: a field's placeholder)
    // is measured when one of its sizes is read, not by the frame's polish
    // and the second round of bindings its writes would start. One that is
    // only not shown yet (new, as a view makes its rows) is measured by
    // the polish, which its first frame needs anyway.
    let blank = t.rich.is_none() && t.text.is_empty();
    if polish && (blank || (!shown && !crate::item::on_screen_now(e, obj))) {
        let lazy = t.clone();
        let t = Rc::new(t);
        let keep = |s: &mut Shared, t: Rc<TextInputs>| {
            if let Some(m) = s.marks.get_mut(obj) {
                m.text = Some(t);
            }
            s.clear(obj, Dirty::POLISH, |_| ());
        };
        if shown {
            mark(shared, |s| {
                s.paint(obj, Paint::Text(Rc::clone(&t)));
                keep(s, t);
            });
        } else {
            // Nothing for a frame to do.
            keep(&mut shared.borrow_mut(), t);
        }
        if let Err(err) = e.untrack(|| text::measure_on_read(e, obj, lazy)) {
            e.log(ljos_engine::LogLevel::Warning, "qml", err.to_string());
        }
        return;
    }
    // One the scene laid out before is changed by a script or a binding,
    // which may read its new size in the next statement. A new one (a
    // view's new row) is laid out by its first frame's polish, which no
    // read comes before but its completion's.
    //
    // What follows its sizes (a binding, a handler of their change
    // signals) is told inside the change, as on qml6, so such a text is
    // laid out now and the frame has nothing left to lay it out for. One
    // nothing follows is laid out when a size is read, or by the frame.
    let now = polish && known && e.untrack(|| text::sizes_observed(e, obj));
    if polish
        && known
        && !now
        && let Err(err) = e.untrack(|| text::measure_by_polish(e, obj, t.clone()))
    {
        e.log(ljos_engine::LogLevel::Warning, "qml", err.to_string());
    }
    let polish = polish && !now;
    // A handler the layout runs may change the text again. The follow
    // effect that called this is running, so it is not re-entered: it
    // runs again after this returns and keeps that text over this one.
    let inputs = now.then(|| t.clone());
    let t = Rc::new(t);
    if !polish && !shown {
        // Nothing for a frame to do.
        if let Some(m) = shared.borrow_mut().marks.get_mut(obj) {
            m.text = Some(t);
        }
    } else {
        mark(shared, |s| {
            if shown {
                s.paint(obj, Paint::Text(Rc::clone(&t)));
            }
            if let Some(m) = s.marks.get_mut(obj) {
                m.text = Some(t);
            }
            if polish {
                s.set(obj, Dirty::POLISH, |_| ());
            } else if now {
                // Marked by a change before, which nothing followed then.
                s.clear(obj, Dirty::POLISH, |_| ());
            }
        });
    }
    if let Some(t) = inputs
        && let Err(err) = e.untrack(|| text::measure_now(e, obj, &t))
    {
        e.log(ljos_engine::LogLevel::Warning, "qml", err.to_string());
    }
}

/// An Animator showed another value of `prop`, or stopped showing one:
/// whatever draws that property reads it again.
fn shown_changed(e: &Engine, obj: ObjectId, prop: PropIndex, shared: &SharedRc) {
    if !e.is_alive(obj) {
        return;
    }
    if prop == Item::X.index || prop == Item::Y.index {
        mark(shared, |s| s.placed.push(obj));
    } else if [Item::OPACITY, Item::ROTATION, Item::SCALE]
        .iter()
        .any(|p| p.index == prop)
    {
        mark(shared, |s| s.set(obj, Dirty::GEOM, |_| ()));
    } else if is_a::<crate::shader_effect::ShaderEffect>(e, obj)
        || is_a::<crate::shader_effect::ShaderItem>(e, obj)
    {
        content_effect(e, obj, Kind::Shader, shared);
    }
}

fn content_effect(e: &Engine, obj: ObjectId, kind: Kind, shared: &SharedRc) {
    if !e.is_alive(obj) {
        return;
    }
    let p = match kind {
        Kind::Rectangle => Paint::Rect(RectanglePaint::read_in_scene(e, obj)),
        Kind::Text => {
            // Painted from what the follow effect read, which tells it of
            // every change from now on; called untracked, not as an effect.
            // Read here only where that effect has not run yet: when it
            // does, it sees the text shown and paints it again.
            let read = shared.borrow_mut().marks.get_mut(obj).and_then(|m| {
                m.text_shown = true;
                m.text.clone()
            });
            Paint::Text(read.unwrap_or_else(|| Rc::new(TextInputs::read(e, obj))))
        }
        Kind::Image => Paint::Image(crate::image::ImagePaint::read_on_screen(e, obj)),
        Kind::Editor => Paint::Editor(Box::new(crate::text_input::EditorPaint::read(e, obj))),
        Kind::Shape => Paint::Shape(crate::shapes::ShapePaint::read(e, obj)),
        Kind::Canvas => Paint::Canvas(crate::canvas::CanvasPicture::read(e, obj)),
        Kind::MultiEffect => Paint::MultiEffect(crate::effects::EffectPaint::read(e, obj)),
        Kind::Shader => Paint::Shader(crate::shader_effect::ShaderEffectPaint::read(e, obj)),
        Kind::Source => Paint::Source(crate::shader_effect::SourcePaint::read(e, obj)),
        Kind::External => match crate::paint_item::paint_item(e, obj) {
            Some(read) => {
                crate::paint_item::track_repaint(e, obj);
                Paint::External(crate::painted_item::read(e, obj, read(e, obj)))
            }
            None => return,
        },
        _ => return,
    };
    mark(shared, |s| s.paint(obj, p));
}

/// `visible` and `enabled` read false under a hidden or disabled parent
/// (Qt documents both as inherited). The item's own value sits below an
/// override layer and comes back when the parent turns on again. Called
/// at adoption and by [`inherited`], not as an effect: an effect an item
/// cost a node and a run for what changes seldom.
fn inherit(e: &Engine, obj: ObjectId, shared: &RefCell<Shared>) {
    let Some(begun) = inherit_begin(e, obj, shared) else {
        return;
    };
    let mut last = Item::VISIBLE.index;
    inherit_round(e, obj, shared, begun, &mut last);
    inherit_settle(e, obj, shared, begun, 1, last);
}

/// What [`inherit`] found of the item as it took it up.
#[derive(Clone, Copy)]
struct InheritBegun {
    covered: bool,
    mouse_area: bool,
}

/// Takes the item up for [`inherit`], unless it is busy. Each change to the
/// stack tells the item's own hook, which asks for this again, and flushes
/// the graph, where an ancestor's hook may ask too. Asked while busy, it
/// goes round once more when done, with the stack as it is then.
fn inherit_begin(e: &Engine, obj: ObjectId, shared: &RefCell<Shared>) -> Option<InheritBegun> {
    if !e.is_alive(obj) {
        return None;
    }
    shared.borrow_mut().marks.get_mut(obj).and_then(|m| {
        let i = &mut m.inherit;
        if std::mem::replace(&mut i.busy, true) {
            i.again = true;
            return None;
        }
        Some(InheritBegun {
            covered: i.visible.is_some(),
            mouse_area: i.mouse_area,
        })
    })
}

fn inherit_round(
    e: &Engine,
    obj: ObjectId,
    shared: &RefCell<Shared>,
    begun: InheritBegun,
    last: &mut PropIndex,
) {
    for p in [Item::VISIBLE.index, Item::ENABLED.index] {
        inherit_prop(e, obj, p, shared, begun.mouse_area, last);
    }
}

fn inherit_prop(
    e: &Engine,
    obj: ObjectId,
    p: PropIndex,
    shared: &RefCell<Shared>,
    mouse_area: bool,
    last: &mut PropIndex,
) {
    let parent = e.visual_parent(obj).filter(|p| shows(e, *p));
    let parent_on = if p == Item::ENABLED.index {
        // `MouseArea.enabled` is the area's own switch: it neither
        // follows a disabled ancestor nor disables what is inside.
        mouse_area || parent.is_none_or(|q| item_enabled(e, q))
    } else {
        // A hidden window hides none of its items: they read as they were
        // given, and `on_screen` says whether they can be seen.
        parent.is_none_or(|q| e.read(q, p).to_boolean() || crate::item::is_window(e, q))
    };
    // A window declared inside an item is a window of its own, which the
    // item neither hides nor disables. One in a container goes away with
    // it, but is not disabled. Asked only under one that is off.
    let parent_on = parent_on
        || if p == Item::ENABLED.index {
            crate::item::is_window(e, obj)
        } else {
            crate::item::stands_alone(e, obj)
        };
    match inherit_one(e, obj, p, shared, parent_on) {
        Ok(true) => *last = p,
        Ok(false) => {}
        Err(err) => e.log(
            LogLevel::Warning,
            SCENE_CATEGORY,
            format!("inherit failed: {err}"),
        ),
    }
}

/// Asks each scene that shows `item` for a frame although nothing in it
/// changed, so that the next picture is made: a `Window.update()` with no
/// host is answered by a picture holding the window. A scene that does
/// not show it is asked nothing.
pub fn request_picture(e: &Engine, item: ObjectId) {
    mark_shown(e, item, |_| {});
}

/// Goes round for as long as the item is asked again, its first `rounds`
/// done, and leaves it no longer busy.
fn inherit_settle(
    e: &Engine,
    obj: ObjectId,
    shared: &RefCell<Shared>,
    begun: InheritBegun,
    mut rounds: usize,
    mut last: PropIndex,
) {
    let mut bound = MAX_INHERIT_ROUNDS;
    let uncovered = loop {
        if rounds == MAX_INHERIT_ROUNDS {
            // Only a pass that has gone this far pays for the walk up.
            bound += 4 * depth(e, obj);
        }
        let mut s = shared.borrow_mut();
        let Some(m) = s.marks.get_mut(obj) else {
            break false;
        };
        let again = std::mem::take(&mut m.inherit.again);
        if !again || !e.is_alive(obj) || rounds >= bound {
            m.inherit.busy = false;
            let uncovered = m.inherit.visible.is_none();
            drop(s);
            if again && rounds >= bound {
                inherit_loop(e, obj, last);
            }
            break uncovered;
        }
        drop(s);
        inherit_round(e, obj, shared, begun, &mut last);
        rounds += 1;
    };
    // A covered item is kept shown in the tree (see `apply_geometry`).
    // Uncovered, its own `visible` may be the false it read under the
    // cover, which is no change, so the geometry is not read again by
    // itself.
    if begun.covered && uncovered {
        mark(shared, |s| s.set(obj, Dirty::GEOM, |_| ()));
    }
}

/// [`inherit`] went round for `obj` as long as a real tree ever needs
/// and was still asked again: a fault of the item, named as a binding
/// loop is, and the pass stops so the turn ends.
fn inherit_loop(e: &Engine, obj: ObjectId, p: PropIndex) {
    let ty = e
        .meta_of(obj)
        .map_or_else(|| "?".to_owned(), |m| m.name.to_string());
    let name = if p == Item::ENABLED.index {
        "enabled"
    } else {
        "visible"
    };
    e.report_fault(
        Some(obj),
        ljos_runtime::Fault::Internal(format!(
            "QML {ty}: Inheritance loop detected for property \"{name}\""
        )),
    );
}

/// The override that covers `p` of `obj` in this scene; `None` outside it.
fn cover(shared: &RefCell<Shared>, obj: ObjectId, p: PropIndex) -> Option<Option<OverrideId>> {
    let s = shared.borrow();
    let m = s.marks.get(obj)?;
    Some(if p == Item::VISIBLE.index {
        m.inherit.visible
    } else {
        m.inherit.enabled
    })
}

fn set_cover(shared: &RefCell<Shared>, obj: ObjectId, p: PropIndex, id: Option<OverrideId>) {
    if let Some(m) = shared.borrow_mut().marks.get_mut(obj) {
        if p == Item::VISIBLE.index {
            m.inherit.visible = id;
        } else {
            m.inherit.enabled = id;
        }
    }
}

fn inherit_one(
    e: &Engine,
    obj: ObjectId,
    p: PropIndex,
    shared: &RefCell<Shared>,
    parent_on: bool,
) -> Result<bool, EngineError> {
    let Some(slot) = cover(shared, obj, p) else {
        return Ok(false);
    };
    let own = e.read(obj, p).to_boolean();
    match (parent_on, slot) {
        (true, None) => Ok(false),
        (true, Some(id)) => {
            set_cover(shared, obj, p, None);
            // The cover is a binding until something other than QML or JS
            // writes through it (a write from those goes under it); that
            // value is the item's new own value.
            let assigned = e.provenance(obj, p) == Some(Provenance::Assigned);
            let mode = if assigned {
                RestoreMode::None
            } else {
                RestoreMode::BindingOrValue
            };
            e.remove_override(obj, p, id, mode).map(|()| true)
        }
        (false, None) => {
            if p == Item::VISIBLE.index
                && let Some(m) = shared.borrow_mut().marks.get_mut(obj)
            {
                m.inherit.own_visible = own;
            }
            let id = push_off(e, obj, p)?;
            set_cover(shared, obj, p, Some(id));
            Ok(own)
        }
        (false, Some(id)) => {
            // A write from QML or JS goes under the cover; what else writes
            // through it, a layout or the host, leaves it a value. One that
            // reads true unwritten is no assignment: its item's
            // destruction has been told, so it gives its last value and
            // would give it again under a new cover.
            let assigned = own && e.provenance(obj, p) != Some(Provenance::Bound);
            if assigned {
                // `true` was given while the parent is off: keep it as
                // the own value, and keep reading false.
                if p == Item::VISIBLE.index
                    && let Some(m) = shared.borrow_mut().marks.get_mut(obj)
                {
                    m.inherit.own_visible = true;
                }
                set_cover(shared, obj, p, None);
                e.remove_override(obj, p, id, RestoreMode::None)?;
                let id = push_off(e, obj, p)?;
                set_cover(shared, obj, p, Some(id));
            }
            Ok(assigned)
        }
    }
}

fn push_off(e: &Engine, obj: ObjectId, p: PropIndex) -> Result<OverrideId, EngineError> {
    e.push_cover(
        obj,
        p,
        OverrideContent::Binding(Box::new(|_| Value::Bool(false))),
    )
}

// ---------------------------------------------------------------- helpers

fn depth(engine: &Engine, obj: ObjectId) -> usize {
    let mut d = 0;
    let mut cur = engine.visual_parent(obj);
    while let Some(p) = cur {
        d += 1;
        if d > 4096 {
            break;
        }
        cur = engine.visual_parent(p);
    }
    d
}

pub(crate) fn set(engine: &Engine, obj: ObjectId, p: PropIndex, v: Value) {
    let _ = write_computed(engine, obj, p, v);
}

pub(crate) fn emit(engine: &Engine, obj: ObjectId, name: &str, args: &[Value]) {
    let _ = engine.emit_by_name(obj, name, args);
}

/// Whether `obj` leaves the items inside it enabled. A MouseArea's own
/// `enabled` does not count (Qt documents that it does not cascade), so
/// the answer comes from the nearest ancestor that is not one.
pub(crate) fn item_enabled(e: &Engine, obj: ObjectId) -> bool {
    let mut cur = Some(obj);
    // Bounded so a corrupt parent cycle cannot hang.
    for _ in 0..4096 {
        let Some(o) = cur.filter(|o| e.is_alive(*o) && is_item(e, *o)) else {
            break;
        };
        if !is_a::<MouseArea>(e, o) {
            return e.read(o, Item::ENABLED.index).to_boolean();
        }
        cur = e.visual_parent(o);
    }
    true
}

/// Whether a MouseArea takes pointer events: its own `enabled`, inside
/// enabled items.
pub(crate) fn mouse_area_enabled(e: &Engine, m: ObjectId) -> bool {
    e.read(m, Item::ENABLED.index).to_boolean()
        && e.visual_parent(m).is_none_or(|p| item_enabled(e, p))
}

/// The `Qt.CursorShape` the pointer shows over `hits` (topmost first): the
/// first that has one gives it. A handler of the item that is hovered or
/// active and was given a shape comes before the item itself
/// ([`crate::handlers::cursors`]); a MouseArea always has one, the arrow
/// until given another, also while its own `enabled` is false, but not
/// inside a disabled item (observed on qml6, `features/input/pointer-cursor.feature`).
fn cursor_of(e: &Engine, hits: &[ObjectId]) -> i32 {
    let handlers = crate::handlers::cursors(e);
    for &o in hits {
        if !e.is_alive(o) {
            continue;
        }
        if let Some(&(_, shape)) = handlers.iter().find(|(item, _)| *item == o) {
            return shape;
        }
        if is_a::<MouseArea>(e, o) && e.visual_parent(o).is_none_or(|p| item_enabled(e, p)) {
            return e.read(o, MouseArea::CURSOR_SHAPE.index).to_number() as i32;
        }
    }
    0
}

/// The MouseAreas the pointer hovers, innermost first, given the items
/// under it (topmost first).
fn hover_chain(e: &Engine, hits: &[ObjectId]) -> Vec<ObjectId> {
    let takes_hover = |o: ObjectId| is_a::<MouseArea>(e, o) && hover_enabled(e, o);
    // A disabled area still takes the hover away from what is beneath it;
    // one inside a disabled item is not there at all.
    let Some(top) = hits
        .iter()
        .copied()
        .find(|o| takes_hover(*o) && e.visual_parent(*o).is_none_or(|p| item_enabled(e, p)))
    else {
        return Vec::new();
    };
    let mut chain = Vec::new();
    let mut cur = Some(top);
    for _ in 0..4096 {
        let Some(o) = cur else { break };
        // An ancestor is hovered whether or not the pointer is inside it.
        if takes_hover(o) && e.read(o, Item::ENABLED.index).to_boolean() {
            chain.push(o);
        }
        cur = e.visual_parent(o);
    }
    chain
}

fn accepted_buttons(engine: &Engine, m: ObjectId) -> i32 {
    num(engine, m, MouseArea::ACCEPTED_BUTTONS.index) as i32
}

pub(crate) fn hover_enabled(engine: &Engine, m: ObjectId) -> bool {
    engine.read(m, MouseArea::HOVER_ENABLED.index).to_boolean()
}

/// Sets `containsMouse`; true if it changed.
pub(crate) fn set_contains(engine: &Engine, m: ObjectId, v: bool) -> bool {
    let cur = engine.read(m, MouseArea::CONTAINS_MOUSE.index).to_boolean();
    if cur == v {
        return false;
    }
    set(engine, m, MouseArea::CONTAINS_MOUSE.index, Value::Bool(v));
    show_contains_press(engine, m);
    true
}

/// Sets `pressed`, and `containsPress` with it.
pub(crate) fn set_pressed(engine: &Engine, m: ObjectId, v: bool) {
    set(engine, m, MouseArea::PRESSED.index, Value::Bool(v));
    show_contains_press(engine, m);
}

fn show_contains_press(engine: &Engine, m: ObjectId) {
    let on = engine.untrack(|| {
        engine.read(m, MouseArea::PRESSED.index).to_boolean()
            && engine.read(m, MouseArea::CONTAINS_MOUSE.index).to_boolean()
    });
    set(engine, m, MouseArea::CONTAINS_PRESS.index, Value::Bool(on));
}

/// Sets `mouseX` and `mouseY`. As in Qt both tell of a change at every
/// new position, also the one that kept its value.
pub(crate) fn set_mouse_pos(engine: &Engine, m: ObjectId, local: kurbo::Point) {
    let x = MouseArea::MOUSE_X.index;
    let y = MouseArea::MOUSE_Y.index;
    let old = kurbo::Point::new(num(engine, m, x), num(engine, m, y));
    if old == local {
        return;
    }
    engine.batch(|| {
        for (p, v, same) in [
            (x, local.x, old.x == local.x),
            (y, local.y, old.y == local.y),
        ] {
            if same {
                let _ = engine.notify(m, p);
            } else {
                set(engine, m, p, Value::Real(v));
            }
        }
    });
}

pub(crate) fn local_point(engine: &Engine, obj: ObjectId, pos: kurbo::Point) -> kurbo::Point {
    engine.untrack(|| scene_transform(engine, obj)).inverse() * pos
}

/// How a TapHandler that held the point alone let go of it.
#[derive(Clone, Copy, PartialEq, Eq)]
enum LetGo {
    /// The pointer left its bounds.
    Moved,
    /// The button came up outside them.
    Released,
    /// Something else took the point.
    Taken,
}

/// Tells that the TapHandler `h` let go of the point at `at`.
fn tap_ungrab(engine: &Engine, h: ObjectId, transition: i32, at: kurbo::Point, state: i32) {
    if engine.is_alive(h) {
        let point = crate::input::tap_grab_point(engine, h, at, state, false);
        emit(engine, h, "grabChanged", &[Value::Int(transition), point]);
    }
}

/// The pointer `m` held was taken from it.
fn mouse_canceled(engine: &Engine, m: ObjectId) {
    crate::press_and_hold::ended(engine, m);
    set_pressed(engine, m, false);
    set(engine, m, MouseArea::PRESSED_BUTTONS.index, Value::Int(0));
    if !hover_enabled(engine, m) {
        set_contains(engine, m, false);
    }
    emit(engine, m, "canceled", &[]);
    crate::mouse_drag::released(engine, m);
}

/// Whether the scene position `pos` is where a press of the TapHandler `h`
/// may be let go and be a tap: over the item the handler is in, whatever
/// its `target`. Every gesture policy asks for that; they differ in when a
/// press that left it is given up.
// Qt 6.12.1: so with DragThreshold too, whose documentation speaks of the
// distance only. The item is where its `containmentMask` says or, for a
// Shape that takes points by its fill, its paths; a `margin` makes it the
// rectangle with that much around it for them as well. One below 0 makes it
// no smaller.
fn over_tap_target(engine: &Engine, h: ObjectId, pos: kurbo::Point) -> bool {
    engine.is_alive(h)
        && crate::input::tap_handler_target(engine, h).is_some_and(|item| {
            let margin = num(engine, h, TapHandler::MARGIN.index).max(0.0);
            crate::handlers::reaches(engine, item, pos, margin)
        })
}

/// `let_go`: how a handler that held the point alone let go of it, told
/// between `pressed` and `canceled` as in Qt. A handler that only watched
/// the point lets go of it at the release.
fn cancel_tap(engine: &Engine, h: ObjectId, pos: kurbo::Point, let_go: Option<LetGo>) {
    if !engine.is_alive(h) {
        return;
    }
    crate::long_press::ended(engine, h);
    // A press another handler takes is cancelled before the handler lets
    // go of it, and once more after, as qml6 tells it; in a Flickable,
    // which saw the press too, only after
    // (features/input/pointer-handler-grabs.feature).
    let alone =
        num(engine, h, TapHandler::GESTURE_POLICY.index) as i32 != gesture_policy::DRAG_THRESHOLD;
    if alone
        && let_go == Some(LetGo::Taken)
        && !crate::input::tap_handler_target(engine, h)
            .is_some_and(|t| crate::flickable::drag::around(engine, t))
    {
        let point = crate::input::tap_event_point(engine, h, pos, point_state::UPDATED);
        emit(engine, h, "canceled", &[point]);
        if !engine.is_alive(h) {
            return;
        }
        tap_ungrab(
            engine,
            h,
            grab_transition::CANCEL_GRAB_EXCLUSIVE,
            pos,
            point_state::UPDATED,
        );
        if !engine.is_alive(h) {
            return;
        }
        set(engine, h, TapHandler::PRESSED.index, Value::Bool(false));
        if !engine.is_alive(h) {
            return;
        }
        let point = crate::input::tap_event_point(engine, h, pos, point_state::UPDATED);
        let changed = crate::input::tap_point_clear(engine, h);
        emit(engine, h, "canceled", &[point]);
        if engine.is_alive(h) && (crate::input::tap_point_clear(engine, h) || changed) {
            crate::input::tap_point_changed(engine, h);
        }
        return;
    }
    set(engine, h, TapHandler::PRESSED.index, Value::Bool(false));
    if let Some(how) = let_go
        && alone
    {
        let (transition, state) = match how {
            LetGo::Moved => (grab_transition::UNGRAB_EXCLUSIVE, point_state::UPDATED),
            LetGo::Released => (grab_transition::UNGRAB_EXCLUSIVE, point_state::RELEASED),
            LetGo::Taken => (grab_transition::CANCEL_GRAB_EXCLUSIVE, point_state::UPDATED),
        };
        tap_ungrab(engine, h, transition, pos, state);
        if !engine.is_alive(h) {
            return;
        }
    }
    // As in Qt a handler that held the press alone has an empty point when
    // it says `canceled`; one that only watched still has the point.
    let point = crate::input::tap_event_point(engine, h, pos, point_state::UPDATED);
    let mut changed = alone && crate::input::tap_point_clear(engine, h);
    emit(engine, h, "canceled", &[point]);
    if engine.is_alive(h) {
        changed |= crate::input::tap_point_clear(engine, h);
        if changed {
            crate::input::tap_point_changed(engine, h);
        }
    }
}

/// Emits a MouseArea signal with a fresh `mouse` object and returns its
/// `accepted` after the handlers ran.
pub(crate) fn emit_mouse(
    engine: &Engine,
    m: ObjectId,
    name: &str,
    ev: &PointerEvent,
    local: kurbo::Point,
    is_click: bool,
) -> bool {
    emit_mouse_event(engine, m, name, mouse_event(ev, local, is_click))
}

fn mouse_event(ev: &PointerEvent, local: kurbo::Point, is_click: bool) -> MouseEvent {
    MouseEvent {
        x: local.x,
        y: local.y,
        button: ev.button.map_or(0, |b| b.bits() as i32),
        buttons: ev.buttons.bits() as i32,
        modifiers: ev.modifiers.bits() as i32,
        is_click,
        ..MouseEvent::default()
    }
}

/// Emits `name` of `m` with `native` as its `mouse`. Returns whether the
/// handler left the event accepted.
pub(crate) fn emit_mouse_event(
    engine: &Engine,
    m: ObjectId,
    name: &str,
    native: MouseEvent,
) -> bool {
    let Ok(me) = engine.create_native_incomplete(native, Some(m)) else {
        return true;
    };
    emit(engine, m, name, &[Value::Object(me)]);
    let accepted = engine.read(me, MouseEvent::ACCEPTED.index).to_boolean();
    engine.destroy_now(me);
    accepted
}

/// What of `node` a picture of `area` shows, in its own coordinates, at
/// least a logical pixel a side so that an empty item still has one.
fn picture_area(tree: &RenderTree, node: NodeId, area: PictureArea) -> kurbo::Rect {
    let Some(n) = tree.node(node) else {
        return kurbo::Rect::ZERO;
    };
    let rect = match area {
        PictureArea::Bounds => kurbo::Rect::from_origin_size((0.0, 0.0), n.size()),
        PictureArea::Children => n
            .children()
            .iter()
            .filter(|c| !tree.is_alone(**c))
            .filter_map(|c| tree.node(*c))
            .filter(|c| !c.is_unseen())
            .map(|c| {
                c.local()
                    .transform_rect_bbox(kurbo::Rect::from_origin_size((0.0, 0.0), c.size()))
            })
            .reduce(|a, b| a.union(b))
            .unwrap_or(kurbo::Rect::ZERO),
    };
    kurbo::Rect::from_origin_size(
        rect.origin(),
        (rect.width().ceil().max(1.0), rect.height().ceil().max(1.0)),
    )
}

/// Whether `node` is one of `sampled` or in one.
fn in_sampled(tree: &RenderTree, node: NodeId, sampled: &FxHashSet<NodeId>) -> bool {
    let mut at = Some(node);
    while let Some(id) = at {
        if sampled.contains(&id) {
            return true;
        }
        at = tree.node(id).and_then(|n| n.parent());
    }
    false
}

/// Whether `node` and the nodes it is in are shown, or one of them is
/// `sampled`.
fn in_view(tree: &RenderTree, node: NodeId, sampled: &FxHashSet<NodeId>) -> bool {
    let mut at = Some(node);
    while let Some(id) = at {
        let Some(n) = tree.node(id) else {
            return false;
        };
        if sampled.contains(&id) {
            return true;
        }
        if n.is_unseen() {
            return false;
        }
        // A window of its own is shown as it is, whatever holds it.
        if tree.is_alone(id) {
            return true;
        }
        at = n.parent();
    }
    true
}

/// What a composed subtree shows, to tell whether it must be drawn again.
fn fingerprint(snap: &FrameSnapshot) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    snap.viewport.width().to_bits().hash(&mut h);
    snap.viewport.height().to_bits().hash(&mut h);
    for i in &snap.items {
        i.node.hash(&mut h);
        for c in i.world.as_coeffs() {
            c.to_bits().hash(&mut h);
        }
        i.opacity.to_bits().hash(&mut h);
        i.size.width.to_bits().hash(&mut h);
        i.size.height.to_bits().hash(&mut h);
        i.list
            .as_ref()
            .map(|l| Arc::as_ptr(l) as usize)
            .hash(&mut h);
        i.clip.map(|c| c.0).hash(&mut h);
    }
    for c in &snap.clips {
        format!("{c:?}").hash(&mut h);
    }
    h.finish()
}

/// Whether `obj` is `root` or shown under it.
fn shown_within(engine: &Engine, obj: ObjectId, root: ObjectId) -> bool {
    let mut at = Some(obj);
    while let Some(o) = at {
        if o == root {
            return true;
        }
        at = engine.visual_parent(o);
    }
    false
}

/// Whether `root` is `obj` or owns it, however deep.
fn owned_by(engine: &Engine, obj: ObjectId, root: ObjectId) -> bool {
    let mut at = Some(obj);
    while let Some(o) = at {
        if o == root {
            return true;
        }
        at = engine.owner(o);
    }
    false
}

#[cfg(all(test, target_pointer_width = "64"))]
mod sizes {
    /// Every item the scene shows has marks and a record, each in a list
    /// of its own, so what they hold inline every item pays for. What is
    /// large and that few items have is held apart: a text's inputs, the
    /// content and list a mark carries, the map of a `transform` list and
    /// a text field's paint. Each was in the marks or the record, which
    /// were 688 and 576 bytes (B29). A record held room for eight effects
    /// where it has at most one, 64 bytes more (MIR).
    #[test]
    fn an_items_marks_and_record_stay_small() {
        assert_eq!(size_of::<super::Marks>(), 56);
        assert_eq!(size_of::<super::Record>(), 264);
        assert_eq!(size_of::<super::Paint>(), 104);
    }
}

#[cfg(test)]
mod inheritance_tests {
    use super::*;

    fn engine() -> Engine {
        let e = Engine::new();
        crate::register(&e);
        e
    }

    fn incomplete_item(e: &Engine, parent: ObjectId) -> ObjectId {
        let o = e
            .create_native_incomplete(Item::default(), Some(parent))
            .unwrap();
        crate::add_data(e, parent, o).unwrap();
        o
    }

    fn item(e: &Engine, parent: Option<ObjectId>) -> ObjectId {
        let o = match parent {
            Some(parent) => incomplete_item(e, parent),
            None => e.create_native_incomplete(Item::default(), None).unwrap(),
        };
        e.complete(o).unwrap();
        o
    }

    fn scene(e: &Engine, root: ObjectId) -> QuickScene {
        let mut s = QuickScene::new(kurbo::Size::new(100.0, 100.0));
        s.set_root(e, root).unwrap();
        s.frame(e, Time::ZERO);
        s
    }

    fn pending_has(e: &Engine, obj: ObjectId) -> bool {
        e.extension::<Scenes>()
            .pending()
            .is_some_and(|s| s.borrow().marks.contains(obj))
    }

    fn set_visible(e: &Engine, obj: ObjectId, visible: bool) {
        e.set(obj, Item::VISIBLE, visible).unwrap();
    }

    fn visible(e: &Engine, obj: ObjectId) -> bool {
        e.read(obj, Item::VISIBLE.index).to_boolean()
    }

    #[test]
    fn completion_outside_the_only_scene_stays_pending() {
        let e = engine();
        let root = item(&e, None);
        let s = scene(&e, root);
        let hidden = item(&e, None);
        set_visible(&e, hidden, false);
        let outside = item(&e, Some(hidden));

        assert!(!visible(&e, outside));
        assert!(!s.shared.borrow().marks.contains(outside));
        assert!(pending_has(&e, outside));
    }

    #[test]
    fn a_pending_record_moves_when_its_item_is_adopted() {
        let e = engine();
        let hidden = item(&e, None);
        set_visible(&e, hidden, false);
        let child = item(&e, Some(hidden));
        let root = item(&e, None);
        let mut s = scene(&e, root);
        assert!(pending_has(&e, child));
        assert!(!s.shared.borrow().marks.contains(child));

        e.set(hidden, Item::PARENT, Some(root)).unwrap();
        s.frame(&e, Time::ZERO);

        assert!(!pending_has(&e, child));
        assert!(s.shared.borrow().marks.contains(child));
        assert!(!visible(&e, child));
        set_visible(&e, hidden, true);
        assert!(visible(&e, child));
    }

    #[test]
    fn adoption_queues_geometry_taken_from_pending() {
        let e = engine();
        let hidden = e.create_native_incomplete(Item::default(), None).unwrap();
        set_visible(&e, hidden, false);
        e.complete(hidden).unwrap();
        let child = item(&e, Some(hidden));
        let root = item(&e, None);
        let mut s = scene(&e, root);
        assert!(pending_has(&e, child));

        set_visible(&e, hidden, true);
        assert!(visible(&e, child));
        e.set(hidden, Item::PARENT, Some(root)).unwrap();
        s.frame(&e, Time::ZERO);

        assert!(s.items.get(child).unwrap().geom.unwrap().visible);
    }

    #[test]
    fn the_first_scene_queues_geometry_for_wholesale_pending_marks() {
        let e = engine();
        let root = item(&e, None);
        let hidden = incomplete_item(&e, root);
        set_visible(&e, hidden, false);
        e.complete(hidden).unwrap();
        let child = item(&e, Some(hidden));
        set_visible(&e, hidden, true);
        assert!(visible(&e, child));

        let s = scene(&e, root);

        assert!(s.items.get(child).unwrap().geom.unwrap().visible);
    }

    #[test]
    fn destroying_a_pending_item_forgets_its_record() {
        let e = engine();
        let hidden = item(&e, None);
        set_visible(&e, hidden, false);
        let child = item(&e, Some(hidden));
        let root = item(&e, None);
        let _s = scene(&e, root);
        assert!(pending_has(&e, child));

        assert!(e.destroy_now(hidden));

        assert!(!e.is_alive(child));
        assert!(!pending_has(&e, child));
    }

    #[test]
    fn adoption_removes_duplicate_pending_and_scene_covers() {
        let e = engine();
        let root = item(&e, None);
        let mut s = scene(&e, root);
        let hidden = incomplete_item(&e, root);
        set_visible(&e, hidden, false);
        let child = incomplete_item(&e, hidden);
        e.complete(child).unwrap();
        assert!(pending_has(&e, child));
        assert!(!s.shared.borrow().marks.contains(child));

        e.complete(hidden).unwrap();
        assert!(pending_has(&e, child));
        assert!(s.shared.borrow().marks.contains(child));
        s.frame(&e, Time::ZERO);
        assert!(!pending_has(&e, child));
        assert!(!visible(&e, child));

        set_visible(&e, hidden, true);
        assert!(visible(&e, child));
    }

    #[test]
    fn showing_a_parent_before_adoption_shows_its_child() {
        let e = engine();
        let root = item(&e, None);
        let _s = scene(&e, root);
        let hidden = incomplete_item(&e, root);
        set_visible(&e, hidden, false);
        let child = incomplete_item(&e, hidden);
        e.complete(child).unwrap();
        e.complete(hidden).unwrap();
        assert!(pending_has(&e, child));
        assert!(!visible(&e, child));

        set_visible(&e, hidden, true);
        assert!(visible(&e, child));
    }
}
