//! `Item`, the base of every visual type, its `anchors` group and anchor
//! lines.

use std::rc::{Rc, Weak};
use std::sync::OnceLock;

use ljos_engine::{
    Atom, ConvertError, Cx, Engine, EngineError, EnumValue, LjosList, LjosObject, LjosType,
    LjosValue, LogLevel, ObjectFlags, ObjectId, Point, Prop, PropIndex, QtObject, Rect, Reset,
    TypeTag, Value, WriteKind, ljos_impl,
};
use ljos_render::kurbo::{self, Affine};

use crate::enums::transform_origin;
use crate::palette::Palette;

/// `Item` (QtQuick).
///
/// `visible` and `enabled` read as the *effective* values once the item is
/// in a [`crate::QuickScene`]: a hidden ancestor makes the item read
/// `visible: false`, as Qt documents. The scene does that with an override
/// layer, so the value the item was given comes back when the ancestor is
/// shown again. A hidden window is no such ancestor: its items keep their
/// own `visible`, and [`on_screen`] says whether one can be seen.
#[derive(Debug, LjosObject)]
#[ljos(
    module = "QtQuick",
    name = "Item",
    extends = QtObject,
    default = "data",
    enums = crate::enums::item_enums
)]
// Qt 6.11: the members marked `sealed` are those Qt refuses a type
// deriving from Item a member of the name of.
pub struct Item {
    #[ljos(base)]
    pub object: QtObject,
    #[ljos(notify, not_nan, change = crate::scene::moved, sealed)]
    pub x: f64,
    #[ljos(notify, not_nan, change = crate::scene::moved, sealed)]
    pub y: f64,
    #[ljos(notify, change = crate::scene::reshaped, sealed)]
    pub z: f64,
    #[ljos(notify, not_nan, reset = SIZE_RESET, change = crate::scene::reshaped, sealed)]
    pub width: f64,
    #[ljos(notify, not_nan, reset = SIZE_RESET, change = crate::scene::reshaped, sealed)]
    pub height: f64,
    #[ljos(notify)]
    pub implicit_width: f64,
    #[ljos(notify)]
    pub implicit_height: f64,
    #[ljos(notify, change = crate::scene::visible_changed, sealed)]
    pub visible: bool,
    #[ljos(notify, write = Self::keep_opacity, change = crate::scene::reshaped, sealed)]
    pub opacity: f64,
    #[ljos(notify, change = crate::scene::reshaped)]
    pub clip: bool,
    #[ljos(notify, change = crate::scene::enabled_changed)]
    pub enabled: bool,
    #[ljos(notify, change = crate::scene::reshaped)]
    pub rotation: f64,
    #[ljos(notify, change = crate::scene::reshaped)]
    pub scale: f64,
    /// One of [`crate::enums::transform_origin`].
    #[ljos(notify, enumeration = "TransformOrigin", change = crate::scene::reshaped)]
    pub transform_origin: i32,
    /// The visual parent. Assigning it reparents the item (see
    /// [`crate::set_parent_item`]); it follows
    /// [`Engine::set_visual_parent`] whoever calls that.
    #[ljos(notify, change = parent_written, sealed)]
    pub parent: Option<ObjectId>,
    /// Children and resources together, in the order they were added.
    /// Appending sorts: an `Item` becomes a visual child, anything else a
    /// resource, as Qt documents for the default property.
    #[ljos(
        list,
        append = crate::tree::item_data_append,
        insert = crate::tree::item_data_insert,
        remove = crate::tree::item_data_remove,
        change = crate::tree::data_changed,
        holds = "QtObject"
    )]
    pub data: LjosList,
    /// Appending makes the item a child, as Qt's `children` does.
    #[ljos(
        notify,
        list,
        placed,
        append = crate::tree::item_children_append,
        insert = crate::tree::item_children_insert,
        remove = crate::tree::item_children_remove,
        change = crate::scene::restructured,
        holds = "Item"
    )]
    pub children: LjosList,
    /// Listed in `data` too, and an item given to it gets no parent.
    #[ljos(
        list,
        append = crate::tree::item_resources_append,
        insert = crate::tree::item_resources_insert,
        remove = crate::tree::item_resources_remove,
        holds = "QtObject"
    )]
    pub resources: LjosList,
    #[ljos(notify, readonly, sealed)]
    pub children_rect: Rect,
    /// The children that are visible, in the order of `children`. Bound
    /// when something first reads it (`follow_children`), as
    /// `children_rect` is.
    #[ljos(notify, list, fixed, holds = "Item")]
    pub visible_children: LjosList,
    #[ljos(notify)]
    pub baseline_offset: f64,
    /// Off for a plain item; `Text` turns it on and a `Rectangle` follows
    /// its `radius`, as Qt documents.
    #[ljos(notify, reset = Reset::Follow(natural_antialiasing))]
    pub antialiasing: bool,
    /// Whether what the item draws is filtered when it is scaled or
    /// transformed (a picture; nothing else of ours changes). On, as in Qt.
    #[ljos(notify)]
    pub smooth: bool,
    #[ljos(group, sealed)]
    pub anchors: Anchors,
    // Anchor lines (`parent.left`). Set in `on_complete`, when the object
    // knows its own id.
    #[ljos(notify, readonly, sealed)]
    pub left: LineOf<{ Edge::Left.code() }>,
    #[ljos(notify, readonly, sealed)]
    pub right: LineOf<{ Edge::Right.code() }>,
    #[ljos(notify, readonly, sealed)]
    pub top: LineOf<{ Edge::Top.code() }>,
    #[ljos(notify, readonly, sealed)]
    pub bottom: LineOf<{ Edge::Bottom.code() }>,
    #[ljos(notify, readonly, sealed)]
    pub horizontal_center: LineOf<{ Edge::HorizontalCenter.code() }>,
    #[ljos(notify, readonly, sealed)]
    pub vertical_center: LineOf<{ Edge::VerticalCenter.code() }>,
    #[ljos(rename = "baseline", notify, readonly, sealed)]
    pub baseline_line: LineOf<{ Edge::Baseline.code() }>,
    /// Whether the item is its focus scope's focus item (see
    /// [`crate::focus`]).
    #[ljos(notify, change = crate::focus::focus_written, sealed)]
    pub focus: bool,
    /// Whether the item, or an item it is the focus scope of, gets the
    /// keys. Written by the focus tree only.
    #[ljos(notify, readonly, sealed)]
    pub active_focus: bool,
    /// Whether Tab stops at the item.
    #[ljos(notify, sealed)]
    pub active_focus_on_tab: bool,
    /// The item's states, the one it is in (`""` for none of them) and the
    /// transitions between them: see [`crate::states`].
    #[ljos(notify, list, nulls, holds = "State")]
    pub states: LjosList,
    #[ljos(notify)]
    pub state: Atom,
    #[ljos(notify, list, holds = "Transition")]
    pub transitions: LjosList,
    /// `Rotation`, `Scale`, `Translate`, `Matrix4x4` and `Shear`, applied
    /// after `rotation` and `scale` (see [`crate::transform`]).
    #[ljos(notify, list, change = crate::scene::reshaped, sealed, holds = "Transform")]
    pub transform: LjosList,
    #[ljos(group, sealed)]
    pub layer: ItemLayer,
    /// What says which points are in the item, in place of its rectangle:
    /// another item, or an object with a `contains(point)` function (see
    /// [`crate::containment`]).
    #[ljos(notify, write = crate::containment::mask_written, change = crate::scene::reshaped)]
    pub containment_mask: Option<ObjectId>,
    /// Made when a colour is first set: most items never set one, and
    /// read the colours of their look until then.
    #[ljos(group, lazy, unset = crate::palette::item_unset, reset)]
    pub palette: Option<Box<Palette>>,
    /// Which style's colours, in which scheme, the palette reads where
    /// nobody set one ([`crate::palette::set_look`]).
    #[ljos(skip)]
    pub(crate) palette_look: crate::palette::Look,
    /// The visual parent `children`/`data` and `parent` were last brought
    /// in step with, so a change knows which parent's lists to leave.
    #[ljos(skip)]
    pub(crate) synced_parent: Option<ObjectId>,
    /// Alive while `width` (0) and `height` (1) still follow the implicit
    /// size: each is held by the fallback binding [`init_item`] makes, and
    /// the engine drops that binding when the size is given.
    #[ljos(skip)]
    pub(crate) follows_implicit: [Weak<()>; 2],
    /// The visual parent the focus tree last saw, so a reparent knows
    /// which focus scope the item left.
    #[ljos(skip)]
    pub(crate) focus_parent: Option<ObjectId>,
    /// Why the item last gained or lost active focus.
    #[ljos(skip)]
    pub(crate) focus_reason: crate::focus::FocusReason,
    /// The item last gained active focus by a key that moves within a
    /// group (an arrow in a tab bar or a radio group): its reason is
    /// `Other`, as in Qt, but the keyboard brought it.
    #[ljos(skip)]
    pub(crate) focus_by_key: bool,
}

impl Default for Item {
    fn default() -> Self {
        Self {
            object: QtObject::default(),
            x: 0.0,
            y: 0.0,
            z: 0.0,
            width: 0.0,
            height: 0.0,
            implicit_width: 0.0,
            implicit_height: 0.0,
            visible: true,
            opacity: 1.0,
            clip: false,
            enabled: true,
            rotation: 0.0,
            scale: 1.0,
            transform_origin: transform_origin::CENTER,
            parent: None,
            data: LjosList::new(),
            children: LjosList::new(),
            resources: LjosList::new(),
            children_rect: Rect::default(),
            visible_children: LjosList::nothing(),
            baseline_offset: 0.0,
            antialiasing: false,
            smooth: true,
            anchors: Anchors::default(),
            left: LineOf::default(),
            right: LineOf::default(),
            top: LineOf::default(),
            bottom: LineOf::default(),
            horizontal_center: LineOf::default(),
            vertical_center: LineOf::default(),
            baseline_line: LineOf::default(),
            focus: false,
            active_focus: false,
            active_focus_on_tab: false,
            states: LjosList::new(),
            state: Atom::EMPTY,
            transitions: LjosList::new(),
            transform: LjosList::new(),
            layer: ItemLayer::default(),
            containment_mask: None,
            palette: None,
            palette_look: crate::palette::Look::default(),
            synced_parent: None,
            follows_implicit: [Weak::new(), Weak::new()],
            focus_parent: None,
            focus_reason: crate::focus::FocusReason::Other,
            focus_by_key: false,
        }
    }
}

/// The `layer` group of [`Item`]: a ShaderEffect that names an item whose
/// layer is enabled samples a picture of it, taken as a
/// `ShaderEffectSource` would take it (see [`crate::shader_effect`]).
/// `effect`, `samplerName`, `format` and `samples` are kept and do nothing.
#[derive(Debug, LjosObject)]
#[ljos(name = "ItemLayer", uncreatable)]
pub struct ItemLayer {
    #[ljos(notify)]
    pub enabled: bool,
    #[ljos(notify)]
    pub smooth: bool,
    #[ljos(notify)]
    pub mipmap: bool,
    #[ljos(notify)]
    pub wrap_mode: i32,
    #[ljos(notify)]
    pub texture_mirroring: i32,
    #[ljos(notify = "nameChanged")]
    pub sampler_name: Atom,
    #[ljos(notify)]
    pub format: i32,
    #[ljos(notify)]
    pub samples: i32,
    #[ljos(notify)]
    pub live: bool,
    #[ljos(notify)]
    pub effect: Option<ObjectId>,
    #[ljos(notify = "sizeChanged")]
    pub texture_size: ljos_engine::Size,
    #[ljos(notify)]
    pub source_rect: Rect,
}

impl Default for ItemLayer {
    fn default() -> Self {
        Self {
            enabled: false,
            smooth: false,
            mipmap: false,
            wrap_mode: 0,
            texture_mirroring: 2,
            // Every item has a layer; one shared name, not one per item.
            sampler_name: {
                static SOURCE: std::sync::LazyLock<Atom> =
                    std::sync::LazyLock::new(|| Atom::from("source"));
                SOURCE.clone()
            },
            format: 1,
            samples: 0,
            live: true,
            effect: None,
            texture_size: ljos_engine::Size {
                width: -1.0,
                height: -1.0,
            },
            source_rect: Rect::default(),
        }
    }
}

/// The `anchors` group of [`Item`]. Each line tells the anchors when it is
/// given: an item is followed from its first (`anchors::follow`).
#[derive(Debug, LjosObject)]
#[ljos(name = "Anchors", uncreatable)]
pub struct Anchors {
    #[ljos(notify, reset, given = crate::anchors::line_given)]
    pub left: Value,
    #[ljos(notify, reset, given = crate::anchors::line_given)]
    pub right: Value,
    #[ljos(notify, reset, given = crate::anchors::line_given)]
    pub top: Value,
    #[ljos(notify, reset, given = crate::anchors::line_given)]
    pub bottom: Value,
    #[ljos(notify, reset, given = crate::anchors::line_given)]
    pub horizontal_center: Value,
    #[ljos(notify, reset, given = crate::anchors::line_given)]
    pub vertical_center: Value,
    #[ljos(notify, reset, given = crate::anchors::line_given)]
    pub baseline: Value,
    #[ljos(notify, reset, given = crate::anchors::line_given)]
    pub fill: Option<ObjectId>,
    #[ljos(notify, reset, given = crate::anchors::line_given)]
    pub center_in: Option<ObjectId>,
    #[ljos(notify, write = margins_written)]
    pub margins: f64,
    /// The four side margins follow `margins` until they are set.
    #[ljos(notify, reset = MARGIN_RESET)]
    pub left_margin: f64,
    #[ljos(notify, reset = MARGIN_RESET)]
    pub right_margin: f64,
    #[ljos(notify, reset = MARGIN_RESET)]
    pub top_margin: f64,
    #[ljos(notify, reset = MARGIN_RESET)]
    pub bottom_margin: f64,
    #[ljos(notify)]
    pub horizontal_center_offset: f64,
    #[ljos(notify)]
    pub vertical_center_offset: f64,
    #[ljos(notify)]
    pub baseline_offset: f64,
    #[ljos(notify = "centerAlignedChanged")]
    pub align_when_centered: bool,
}

impl Default for Anchors {
    fn default() -> Self {
        Self {
            left: Value::Undefined,
            right: Value::Undefined,
            top: Value::Undefined,
            bottom: Value::Undefined,
            horizontal_center: Value::Undefined,
            vertical_center: Value::Undefined,
            baseline: Value::Undefined,
            fill: None,
            center_in: None,
            margins: 0.0,
            left_margin: 0.0,
            right_margin: 0.0,
            top_margin: 0.0,
            bottom_margin: 0.0,
            horizontal_center_offset: 0.0,
            vertical_center_offset: 0.0,
            baseline_offset: 0.0,
            align_when_centered: true,
        }
    }
}

/// Flattened indices of the `anchors.*` leaves on `Item` (and therefore on
/// every type derived from it).
#[derive(Debug)]
pub struct AnchorProps {
    pub left: PropIndex,
    pub right: PropIndex,
    pub top: PropIndex,
    pub bottom: PropIndex,
    pub horizontal_center: PropIndex,
    pub vertical_center: PropIndex,
    pub baseline: PropIndex,
    pub fill: PropIndex,
    pub center_in: PropIndex,
    pub margins: PropIndex,
    pub left_margin: PropIndex,
    pub right_margin: PropIndex,
    pub top_margin: PropIndex,
    pub bottom_margin: PropIndex,
    pub horizontal_center_offset: PropIndex,
    pub vertical_center_offset: PropIndex,
    pub baseline_offset: PropIndex,
    pub align_when_centered: PropIndex,
}

impl AnchorProps {
    pub fn get() -> &'static AnchorProps {
        static PROPS: OnceLock<AnchorProps> = OnceLock::new();
        PROPS.get_or_init(|| {
            let m = Item::static_meta();
            let p = |name: &str| {
                m.property_index(&format!("anchors.{name}"))
                    .expect("Item declares the anchors group")
            };
            AnchorProps {
                left: p("left"),
                right: p("right"),
                top: p("top"),
                bottom: p("bottom"),
                horizontal_center: p("horizontalCenter"),
                vertical_center: p("verticalCenter"),
                baseline: p("baseline"),
                fill: p("fill"),
                center_in: p("centerIn"),
                margins: p("margins"),
                left_margin: p("leftMargin"),
                right_margin: p("rightMargin"),
                top_margin: p("topMargin"),
                bottom_margin: p("bottomMargin"),
                horizontal_center_offset: p("horizontalCenterOffset"),
                vertical_center_offset: p("verticalCenterOffset"),
                baseline_offset: p("baselineOffset"),
                align_when_centered: p("alignWhenCentered"),
            }
        })
    }
}

/// A per-side margin: its own value once set, otherwise `anchors.margins`,
/// as Qt documents.
///
/// A completed item has its unset sides bound to `margins`
/// ([`init_item`]), so QML reads the same number. The check here covers an
/// item that is read before it completes.
pub fn effective_margin(engine: &Engine, obj: ObjectId, side: PropIndex) -> f64 {
    let own = engine.read(obj, side).to_number();
    let margins = engine.read(obj, AnchorProps::get().margins).to_number();
    if is_unset(engine, obj, side) {
        margins
    } else {
        own
    }
}

/// The host gives `obj` the size it has: each of `sides`, a `width` or a
/// `height` with its value. A side that already is its value is left as
/// it is; any other is written as the host's ([`WriteKind::Host`]), so a
/// binding the side has stays, and a side that only follows its implicit
/// size still does. A platform resize and a root fitted to its window
/// both give a size this way.
///
/// Giving one side can change an implicit size another side follows (a
/// window with `implicitWidth: height * 2`), and that binding then takes
/// that side away from its value, whether it was written or left. So,
/// after the first write, the sides that were written and those that
/// still follow their implicit size are checked again, and each that is
/// not its value is given again, once per side, which settles a side
/// that follows the other. A side left as it was and bound by its author
/// (`height: width * 0.75`) is not: it is theirs, and goes where their
/// binding takes it, which is the size the window then asks the host
/// for. It all happens in one batch, whose reads pull current values:
/// what watches the size sees only the size given. Sides that each
/// follow the other never settle and keep what the last write gave them;
/// a side a limit holds is given again and held again.
pub fn give_host_size(engine: &Engine, obj: ObjectId, sides: &[(Prop<f64>, f64)]) {
    engine.batch(|| {
        let mut written = vec![false; sides.len()];
        for round in 0..=sides.len() {
            let give: Vec<_> = (0..sides.len())
                .filter(|&i| {
                    let (side, v) = sides[i];
                    let horizontal = side.index == Item::WIDTH.index;
                    engine.untrack(|| {
                        engine.get_if(obj, side) != Some(v)
                            && (round == 0
                                || written[i]
                                || size_follows_implicit(engine, obj, horizontal))
                    })
                })
                .collect();
            if give.is_empty() {
                break;
            }
            for i in give {
                let (side, v) = sides[i];
                let _ = engine.write(obj, side.index, Value::Real(v), WriteKind::Host);
                written[i] = true;
            }
        }
    });
}

/// Whether nothing has given the item a size along one axis: it still
/// follows its implicit size and no pair of anchors stretches it. Tracks
/// the anchors, so an effect asking re-runs when they change.
pub(crate) fn size_follows_implicit(engine: &Engine, obj: ObjectId, horizontal: bool) -> bool {
    let axis = usize::from(!horizontal);
    let follows = engine
        .with(obj, |i: &Item| i.follows_implicit[axis].strong_count() > 0)
        .unwrap_or(false);
    if !follows {
        return false;
    }
    let a = AnchorProps::get();
    let set = |p| !engine.read(obj, p).is_nullish();
    let (near, far) = if horizontal {
        (a.left, a.right)
    } else {
        (a.top, a.bottom)
    };
    !(set(a.fill) || (set(near) && set(far)))
}

/// A control that lays a part out gives it its size: from now on the part
/// is a given size on both axes, so a text in it wraps to that width
/// where it would have wrapped to nothing while it followed its own
/// implicit size. The value stays whatever the control's layer says.
pub(crate) fn give_size(engine: &Engine, obj: ObjectId) {
    let _ = engine.with_mut(obj, |i: &mut Item| {
        i.follows_implicit = [Weak::new(), Weak::new()];
    });
}

/// `width = undefined` and `height = undefined`: the size follows the
/// implicit size again, as Qt documents.
const SIZE_RESET: Reset = Reset::Custom {
    apply: follow_implicit_size,
    value: implicit_size,
};

fn implicit_of(size: PropIndex) -> (usize, PropIndex) {
    if size == Item::WIDTH.index {
        (0, Item::IMPLICIT_WIDTH.index)
    } else {
        (1, Item::IMPLICIT_HEIGHT.index)
    }
}

fn implicit_size(engine: &Engine, obj: ObjectId, size: PropIndex) -> Value {
    engine.read(obj, implicit_of(size).1)
}

/// Makes `width` or `height` read the implicit size until it is given a
/// value. Not a value the author wrote: a Behavior on the size does not
/// animate it, as it does not in Qt.
fn follow_implicit_size(
    engine: &Engine,
    obj: ObjectId,
    size: PropIndex,
) -> Result<(), EngineError> {
    let (axis, implicit) = implicit_of(size);
    let editor = axis == 0 && is_a::<crate::text_input::TextEditor>(engine, obj);
    let token = Rc::new(());
    engine.with_mut(obj, |i: &mut Item| {
        i.follows_implicit[axis] = Rc::downgrade(&token);
    })?;
    engine.bind_following(obj, size, move |e| {
        // Held, not used: see `Item::follows_implicit`.
        let _alive = &token;
        if editor {
            return crate::text_input::followed_width(e, obj);
        }
        e.read(obj, implicit)
    })
}

/// What a side margin is while it has no value of its own.
fn all_margins(engine: &Engine, obj: ObjectId, _side: PropIndex) -> Value {
    engine.read(obj, AnchorProps::get().margins)
}

/// A side margin taken back is as a new item has it: bound to `margins`
/// once that has a value, and otherwise its default with nothing bound,
/// to be bound when `margins` is first written ([`margins_written`]).
const MARGIN_RESET: Reset = Reset::Custom {
    apply: take_back_margin,
    value: all_margins,
};

fn take_back_margin(engine: &Engine, obj: ObjectId, side: PropIndex) -> Result<(), EngineError> {
    if is_unset(engine, obj, AnchorProps::get().margins) {
        engine.reset_to_default(obj, side)
    } else {
        engine.bind_computed(obj, side, move |e| all_margins(e, obj, side))
    }
}

/// What `antialiasing` is until it is given: on for a rounded rectangle,
/// otherwise what the type starts with (on for text), as Qt documents.
fn natural_antialiasing(engine: &Engine, obj: ObjectId, p: PropIndex) -> Value {
    use crate::rectangle::Rectangle;
    if is_a::<Rectangle>(engine, obj) {
        return Value::Bool(
            [
                Rectangle::RADIUS.index,
                Rectangle::TOP_LEFT_RADIUS.index,
                Rectangle::TOP_RIGHT_RADIUS.index,
                Rectangle::BOTTOM_LEFT_RADIUS.index,
                Rectangle::BOTTOM_RIGHT_RADIUS.index,
            ]
            .into_iter()
            .any(|r| engine.read(obj, r).to_number() > 0.0),
        );
    }
    engine.default_value(obj, p)
}

/// Whether nothing has given the property a value yet.
pub(crate) fn is_unset(engine: &Engine, obj: ObjectId, p: PropIndex) -> bool {
    matches!(
        engine.provenance(obj, p),
        Some(ljos_engine::Provenance::Default) | None
    )
}

/// [`is_unset`] as a tracked read, for where the default means something
/// else than the same value given on purpose: the effect that asks runs
/// again when the property gets its first value, whatever the value.
pub(crate) fn is_unset_tracked(engine: &Engine, obj: ObjectId, p: PropIndex) -> bool {
    matches!(
        engine.provenance_tracked(obj, p),
        Some(ljos_engine::Provenance::Default) | None
    )
}

/// `anchors.margins` written to a complete item: the sides start to follow
/// it. A filter rather than a watcher, which would be a node and an effect
/// on every item, for a property nearly none sets. What it binds hears this
/// write when it is stored.
fn margins_written(cx: &Cx, m: f64) -> Option<f64> {
    let (engine, obj) = (cx.engine, cx.this);
    let complete = engine
        .flags(obj)
        .is_some_and(|f| f.contains(ObjectFlags::COMPLETED));
    if complete && let Err(err) = follow_margins(engine, obj) {
        engine.log(LogLevel::Warning, "qml", format!("anchors.margins: {err}"));
    }
    Some(m)
}

/// Makes every side margin that has no value of its own read
/// `anchors.margins`.
fn follow_margins(engine: &Engine, obj: ObjectId) -> Result<(), EngineError> {
    let a = AnchorProps::get();
    for side in [a.left_margin, a.right_margin, a.top_margin, a.bottom_margin] {
        if is_unset(engine, obj, side) {
            engine.bind(obj, side, move |e| e.read(obj, AnchorProps::get().margins))?;
        }
    }
    Ok(())
}

/// An anchor edge.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Edge {
    Left,
    Right,
    Top,
    Bottom,
    HorizontalCenter,
    VerticalCenter,
    Baseline,
}

impl Edge {
    const fn code(self) -> i32 {
        match self {
            Edge::Left => 0x01,
            Edge::Right => 0x02,
            Edge::Top => 0x04,
            Edge::Bottom => 0x08,
            Edge::HorizontalCenter => 0x10,
            Edge::VerticalCenter => 0x20,
            Edge::Baseline => 0x40,
        }
    }

    fn from_code(c: i32) -> Option<Edge> {
        Some(match c {
            0x01 => Edge::Left,
            0x02 => Edge::Right,
            0x04 => Edge::Top,
            0x08 => Edge::Bottom,
            0x10 => Edge::HorizontalCenter,
            0x20 => Edge::VerticalCenter,
            0x40 => Edge::Baseline,
            _ => return None,
        })
    }

    pub fn is_horizontal(self) -> bool {
        matches!(self, Edge::Left | Edge::Right | Edge::HorizontalCenter)
    }
}

/// Tag of the enum half of an encoded anchor line ("AL").
const ANCHOR_LINE_TY: u32 = 0x414c;

/// An anchor line: `parent.left`, `sibling.verticalCenter`.
///
/// SHIM: the engine has no `AnchorLine` value type, so a line is encoded
/// as the list `[item, enum]`. Only this crate creates or reads it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AnchorLine {
    pub item: ObjectId,
    pub edge: Edge,
}

/// One of an item's own anchor lines, as its field holds it: the line
/// becomes a value only when it is read, so an item that nobody anchors to
/// makes none of its seven. The field holds the item alone, once that
/// knows its id. Its edge, by [`Edge::code`], never changes and is part of
/// the type: kept in each of the seven it was 28 bytes an item.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LineOf<const EDGE: i32>(pub Option<ObjectId>);

impl<const EDGE: i32> LjosValue for LineOf<EDGE> {
    fn type_tag() -> TypeTag {
        TypeTag::Var
    }
    fn to_value(&self) -> Value {
        self.0
            .zip(Edge::from_code(EDGE))
            .map_or(Value::Undefined, |(item, edge)| {
                AnchorLine { item, edge }.to_value()
            })
    }
    fn from_value(v: &Value) -> Result<Self, ConvertError> {
        let line = AnchorLine::from_value(v).filter(|l| l.edge.code() == EDGE);
        Ok(LineOf(line.map(|l| l.item)))
    }
}

impl AnchorLine {
    pub fn to_value(self) -> Value {
        Value::list(vec![
            Value::Object(self.item),
            Value::Enum(EnumValue {
                ty: ANCHOR_LINE_TY,
                value: self.edge.code(),
            }),
        ])
    }

    pub fn from_value(v: &Value) -> Option<AnchorLine> {
        let Value::List(l) = v else { return None };
        match l.as_slice() {
            [Value::Object(item), Value::Enum(e)] if e.ty == ANCHOR_LINE_TY => Some(AnchorLine {
                item: *item,
                edge: Edge::from_code(e.value)?,
            }),
            // A line a script handed on (`cond ? undefined : parent.right`)
            // comes back with the edge as the plain number a script sees.
            [Value::Object(item), edge @ (Value::Int(_) | Value::Real(_))] => {
                let code = edge.to_number();
                let edge = Edge::from_code(code as i32).filter(|e| f64::from(e.code()) == code)?;
                Some(AnchorLine { item: *item, edge })
            }
            _ => None,
        }
    }
}

impl Item {
    /// Qt keeps `opacity` in 0..1 as it is set, so a write past either end
    /// stores the end and, if the item is already there, tells nobody.
    fn keep_opacity(&self, opacity: f64) -> Option<f64> {
        Some(opacity.clamp(0.0, 1.0))
    }
}

#[ljos_impl]
impl Item {
    /// Fills in what needs the object's own id: anchor lines and the
    /// implicit-size fallback for `width`/`height`.
    #[ljos(on_complete)]
    fn completed(cx: &Cx) -> Result<(), EngineError> {
        init_item(cx.engine, cx.this)?;
        crate::anchors::completed(cx.engine, cx.this)?;
        crate::scene::completed(cx.engine, cx.this);
        crate::palette::item_palette_set(cx.engine, cx.this, false);
        crate::states::group::attach_stateless(cx.engine, cx.this);
        Ok(())
    }

    /// `mapToItem(item, x, y[, width, height])`: a point or rectangle in
    /// this item's coordinates, in `item`'s (the scene's when `item` is null).
    #[ljos(invokable, reads_only, name = "mapToItem")]
    fn map_to_item(
        cx: &Cx,
        item: Option<ObjectId>,
        x: Value,
        y: Value,
        width: Value,
        height: Value,
    ) -> Value {
        map_arguments(cx.engine, Some(cx.this), item, x, y, width, height)
    }

    /// `mapFromItem(item, x, y[, width, height])`: a point or rectangle in
    /// `item`'s coordinates (the scene's when null), in this item's.
    #[ljos(invokable, reads_only, name = "mapFromItem")]
    fn map_from_item(
        cx: &Cx,
        item: Option<ObjectId>,
        x: Value,
        y: Value,
        width: Value,
        height: Value,
    ) -> Value {
        map_arguments(cx.engine, item, Some(cx.this), x, y, width, height)
    }

    /// `mapToGlobal(x, y)` or `mapToGlobal(point)`: a point in this item's
    /// coordinates, on the desktop.
    #[ljos(invokable, name = "mapToGlobal")]
    fn map_to_global(cx: &Cx, x: Value, y: Value) -> Point {
        let (e, me) = (cx.engine, cx.this);
        let at = map_point(e, Some(me), None, point_of(&x, &y));
        let origin = window_position(e, me);
        Point {
            x: at.x + origin.x,
            y: at.y + origin.y,
        }
    }

    /// `mapFromGlobal(x, y)` or `mapFromGlobal(point)`: a point on the
    /// desktop, in this item's coordinates.
    #[ljos(invokable, name = "mapFromGlobal")]
    fn map_from_global(cx: &Cx, x: Value, y: Value) -> Point {
        let (e, me) = (cx.engine, cx.this);
        let at = point_of(&x, &y);
        let origin = window_position(e, me);
        let scene = Point {
            x: at.x - origin.x,
            y: at.y - origin.y,
        };
        map_point(e, None, Some(me), scene)
    }

    /// `contains(point)`: whether a point in local coordinates is inside
    /// the item: its bounding rectangle, or where its `containmentMask`
    /// says.
    #[ljos(invokable)]
    fn contains(cx: &Cx, point: Point) -> bool {
        let p = kurbo::Point::new(point.x, point.y);
        crate::containment::contains_point(cx.engine, cx.this, p)
    }

    /// `childAt(x, y)`: the visible child under a point in this item's
    /// coordinates, mapped through the child's transform, or null. Like
    /// Qt, the last child in `children` wins whatever the `z`, and opacity
    /// does not matter.
    #[ljos(invokable, name = "childAt", object = "Item")]
    fn child_at(cx: &Cx, x: f64, y: f64) -> Option<ObjectId> {
        let (e, me) = (cx.engine, cx.this);
        let under = |c: ObjectId| {
            if !e.read(c, Item::VISIBLE.index).to_boolean() {
                return false;
            }
            let p = map_point(e, Some(me), Some(c), Point { x, y });
            crate::containment::contains(e, c, kurbo::Point::new(p.x, p.y))
        };
        crate::tree::child_items(e, me)
            .into_iter()
            .rev()
            .find(|c| under(*c))
    }

    /// `grabToImage(callback, targetSize)`: a picture of the item, drawn by
    /// its scene's next frame and handed to `callback` as an
    /// `ItemGrabResult` ([`crate::grab`]). False, and no call, for a grab
    /// the item cannot give.
    #[ljos(invokable, name = "grabToImage")]
    fn grab_to_image(cx: &Cx, callback: Value, target_size: Value) -> Result<bool, EngineError> {
        crate::grab::grab_to_image(cx.engine, cx.this, callback, target_size)
    }

    /// `forceActiveFocus(reason)`: focus for the item and for every focus
    /// scope around it. Without a reason, `Qt.OtherFocusReason`.
    #[ljos(invokable, name = "forceActiveFocus")]
    fn force_active_focus(cx: &Cx, reason: Value) {
        let reason = match reason.as_number() {
            Some(n) => crate::focus::FocusReason::from_qt(n as i32),
            None => crate::focus::FocusReason::Other,
        };
        crate::focus::force_active_focus(cx.engine, cx.this, reason);
    }

    /// `nextItemInFocusChain(forward)`: where Tab (or, with `false`,
    /// Shift+Tab) goes from the item.
    #[ljos(invokable, name = "nextItemInFocusChain", object = "Item")]
    fn next_item_in_focus_chain(cx: &Cx, forward: Value) -> Option<ObjectId> {
        let forward = forward.is_nullish() || forward.to_boolean();
        Some(crate::focus::next_item_in_focus_chain(
            cx.engine, cx.this, forward,
        ))
    }
}

/// What `on_complete` does, for trees built natively before completion or
/// when the hook did not run. Idempotent.
pub fn init_item(engine: &Engine, obj: ObjectId) -> Result<(), EngineError> {
    let already = engine.with_mut(obj, |i: &mut Item| {
        if i.left.0.is_some() {
            return true;
        }
        i.left = LineOf(Some(obj));
        i.right = LineOf(Some(obj));
        i.top = LineOf(Some(obj));
        i.bottom = LineOf(Some(obj));
        i.horizontal_center = LineOf(Some(obj));
        i.vertical_center = LineOf(Some(obj));
        i.baseline_line = LineOf(Some(obj));
        false
    })?;
    if already {
        return Ok(());
    }
    engine.batch(|| -> Result<(), EngineError> {
        // Only a line read before the item was complete has observers.
        for p in [
            Item::LEFT.index,
            Item::RIGHT.index,
            Item::TOP.index,
            Item::BOTTOM.index,
            Item::HORIZONTAL_CENTER.index,
            Item::VERTICAL_CENTER.index,
            Item::BASELINE_LINE.index,
        ] {
            engine.notify(obj, p)?;
        }
        // An item whose size was never given follows its implicit size.
        // Assigning `width` replaces this binding, as in Qt.
        let unset = |p| is_unset(engine, obj, p);
        // Most items never set `margins`, so the four side bindings are
        // only made once it has a value: here, or when it is first written
        // ([`margins_written`]).
        if !unset(AnchorProps::get().margins) {
            follow_margins(engine, obj)?;
        }
        for size in [Item::WIDTH.index, Item::HEIGHT.index] {
            if !unset(size) {
                continue;
            }
            follow_implicit_size(engine, obj, size)?;
        }
        let declared = engine.untrack(|| engine.read(obj, Item::PARENT.index).as_object());
        let actual = engine.untrack(|| engine.visual_parent(obj));
        if declared != actual {
            if unset(Item::PARENT.index) {
                crate::tree::sync_parent(engine, obj, actual)?;
            } else {
                take_parent(engine, obj, declared)?;
            }
        }
        // After the parent is settled: `focus` is claimed in a scope.
        crate::focus::init(engine, obj)?;
        Ok(())
    })
}

/// Whether `init_item` has run on `obj`. Until then what its `parent` and
/// `focus` say is taken as it completes, not as each is written.
pub(crate) fn initialised(engine: &Engine, obj: ObjectId) -> bool {
    (engine.with(obj, |i: &Item| i.left.0.is_some())).unwrap_or(false)
}

/// Assigning `parent` reparents the item. A layer's `parent` names the
/// item it lies above, which it is drawn over and not in.
fn parent_written(cx: &Cx<'_>, _: PropIndex) {
    let (e, obj) = (cx.engine, cx.this);
    if !initialised(e, obj) {
        return;
    }
    // Read, so a bound `parent` is brought up to date and its next change
    // is told too.
    let p = e.read(obj, Item::PARENT.index).as_object();
    // The item a window's items are in has none, and stays where it is.
    if p.is_none() && crate::window_root::window_of_root(e, obj).is_some() {
        return;
    }
    if e.visual_parent(obj) != p && crate::layer::layer_host(e, obj).is_none() {
        // Failing to put `parent` back leaves only what it reads.
        let _ = take_parent(e, obj, p);
    }
}

/// Moves `obj` to the `parent` it was given. One it cannot have (inside
/// the item itself) is said and `parent` reads the one it has again, as in
/// Qt.
fn take_parent(e: &Engine, obj: ObjectId, parent: Option<ObjectId>) -> Result<(), EngineError> {
    let Err(err) = crate::tree::set_parent_item(e, obj, parent) else {
        return Ok(());
    };
    e.log(
        LogLevel::Warning,
        "qml",
        format!("Cannot set parent: {err}"),
    );
    let has = e.untrack(|| e.visual_parent(obj));
    crate::tree::sync_parent(e, obj, has)
}

/// Says how `childrenRect` and `visibleChildren` of `obj` are worked out,
/// once: as its first child joins it. An item without one has the empty
/// ones it began with, and a child that completes before its parent does
/// already makes a binding of the parent's read them. Nearly nothing does
/// read them, and a binding is a node, so each is made on the first read.
pub(crate) fn follow_children(engine: &Engine, obj: ObjectId) -> Result<(), EngineError> {
    let visible = Item::VISIBLE_CHILDREN.index;
    if engine.is_made_on_read(obj, visible) || engine.is_bound(obj, visible) {
        return Ok(());
    }
    engine.bind_on_read(obj, Item::CHILDREN_RECT.index, |e, obj, p| {
        e.bind_initial(obj, p, move |e| {
            Value::Rect(std::sync::Arc::new(children_rect(e, obj)))
        })
    })?;
    follow_visible_children(engine, obj)
}

fn follow_visible_children(engine: &Engine, obj: ObjectId) -> Result<(), EngineError> {
    engine.bind_on_read(obj, Item::VISIBLE_CHILDREN.index, |e, obj, p| {
        // From the list it has, which is no change if it is the right one.
        let mut last = LjosList::from_value(&e.peek(obj, p)).unwrap_or_default();
        e.bind_initial(obj, p, move |e| {
            let now = visible_children(e, obj);
            // The same children are the same list: a list is equal to
            // itself alone, and nobody is told of a change there is not.
            if now != last {
                last = now;
            }
            last.to_value()
        })
    })
}

/// `obj` is visible now: a child still being made, which its
/// `visibleChildren` left out as one to be hidden, is not hidden after all,
/// and nothing that list read says so.
pub(crate) fn shown(engine: &Engine, obj: ObjectId) -> Result<(), EngineError> {
    if engine.is_bound(obj, Item::VISIBLE_CHILDREN.index)
        && crate::tree::child_items(engine, obj)
            .iter()
            .any(|&c| !crate::scene::is_completed(engine, c))
    {
        follow_visible_children(engine, obj)?;
    }
    Ok(())
}

/// The children that are visible, in the order of `children`.
fn visible_children(engine: &Engine, obj: ObjectId) -> LjosList {
    // A child still being made in a hidden item is hidden only as it
    // completes, once whoever listens to it is connected and can be told.
    // The item's own `visible` is taken as it stands: read, it would make a
    // loop of an item that shows itself while it has visible children.
    // A window that is not shown hides none of its items.
    let hidden = !engine.peek(obj, Item::VISIBLE.index).to_boolean() && !is_window(engine, obj);
    let listed: LjosList = crate::tree::child_items(engine, obj)
        .into_iter()
        // A window is no item in Qt, so it is no child of one either.
        .filter(|&c| !is_window(engine, c))
        .filter(|&c| {
            let visible = engine.read(c, Item::VISIBLE.index).to_boolean();
            visible && (!hidden || crate::scene::is_completed(engine, c))
        })
        .collect();
    if listed.is_empty() {
        return LjosList::nothing();
    }
    listed
}

/// The union of the children's geometry, in this item's coordinates.
fn children_rect(engine: &Engine, obj: ObjectId) -> Rect {
    let mut acc: Option<(f64, f64, f64, f64)> = None;
    for c in crate::tree::child_items(engine, obj) {
        let x = engine.read(c, Item::X.index).to_number();
        let y = engine.read(c, Item::Y.index).to_number();
        let w = engine.read(c, Item::WIDTH.index).to_number();
        let h = engine.read(c, Item::HEIGHT.index).to_number();
        acc = Some(match acc {
            None => (x, y, x + w, y + h),
            Some((x0, y0, x1, y1)) => (x0.min(x), y0.min(y), x1.max(x + w), y1.max(y + h)),
        });
    }
    acc.map_or_else(Rect::default, |(x0, y0, x1, y1)| Rect {
        x: x0,
        y: y0,
        width: x1 - x0,
        height: y1 - y0,
    })
}

/// Makes a node that counts changes tell its readers.
pub(crate) fn bump_node(engine: &Engine, n: ljos_engine::NodeId) {
    let g = engine.graph();
    let v = g.get_untracked(n).to_number() as i32;
    g.set(n, Value::Int(v.wrapping_add(1)));
}

/// Reads a number property of an item.
pub(crate) fn num(engine: &Engine, obj: ObjectId, p: PropIndex) -> f64 {
    engine.read_number(obj, p)
}

/// The item's transform to its parent: `x`/`y`, then `rotation` and
/// `scale` about `transformOrigin`.
pub fn local_transform(engine: &Engine, obj: ObjectId) -> Affine {
    let x = num(engine, obj, Item::X.index);
    let y = num(engine, obj, Item::Y.index);
    let w = num(engine, obj, Item::WIDTH.index);
    let h = num(engine, obj, Item::HEIGHT.index);
    let rotation = num(engine, obj, Item::ROTATION.index);
    let scale = num(engine, obj, Item::SCALE.index);
    let origin = engine.read(obj, Item::TRANSFORM_ORIGIN.index).to_number() as i32;
    let list = crate::transform::list_map(engine, obj);
    crate::transform::compose(x, y, w, h, rotation, scale, origin, &list)
}

pub(crate) fn compose_transform(
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    rotation: f64,
    scale: f64,
    origin: i32,
) -> Affine {
    let t = Affine::translate((x, y));
    if rotation == 0.0 && scale == 1.0 {
        return t;
    }
    let (ox, oy) = origin_point(origin, w, h);
    t * Affine::translate((ox, oy))
        * Affine::rotate(rotation.to_radians())
        * Affine::scale(scale)
        * Affine::translate((-ox, -oy))
}

fn origin_point(origin: i32, w: f64, h: f64) -> (f64, f64) {
    use transform_origin as o;
    let fx = match origin {
        o::TOP_LEFT | o::LEFT | o::BOTTOM_LEFT => 0.0,
        o::TOP_RIGHT | o::RIGHT | o::BOTTOM_RIGHT => 1.0,
        _ => 0.5,
    };
    let fy = match origin {
        o::TOP_LEFT | o::TOP | o::TOP_RIGHT => 0.0,
        o::BOTTOM_LEFT | o::BOTTOM | o::BOTTOM_RIGHT => 1.0,
        _ => 0.5,
    };
    (w * fx, h * fy)
}

/// The item's transform to scene coordinates (its top-level ancestor's).
pub fn scene_transform(engine: &Engine, obj: ObjectId) -> Affine {
    let mut t = Affine::IDENTITY;
    let mut cur = Some(obj);
    // Bounded so a corrupt parent cycle cannot hang.
    for _ in 0..4096 {
        let Some(o) = cur else { break };
        t = local_transform(engine, o) * t;
        cur = crate::layer::drawn_in(engine, o);
    }
    t
}

/// Where `p`, in the item's coordinates, lies in the scene's, mapped
/// exactly (perspective and all), as `mapToItem(null, p)`. An item in a
/// layer maps to the scene of the tree the layer lies above.
pub fn map_to_scene(engine: &Engine, obj: ObjectId, p: kurbo::Point) -> kurbo::Point {
    let q = map_point(engine, Some(obj), None, Point { x: p.x, y: p.y });
    kurbo::Point::new(q.x, q.y)
}

/// Where `p`, in the scene's coordinates, lies in the item's, mapped
/// exactly: the inverse of [`map_to_scene`]. `None` where there is no
/// inverse, as under an ancestor scaled to 0, or where the inverse sends
/// `p` to infinity. A point behind the viewer is mapped signed, as
/// [`Projective::apply`](crate::transform::Projective::apply) maps it, so
/// [`map_to_scene`] takes the answer back to `p`: a popup placed through
/// this is drawn where it was placed. `mapFromItem(null, p)` gives `p`
/// back where there is no answer; a caller that writes the result as the
/// item's own coordinates must not take a scene point for one.
pub fn map_from_scene(engine: &Engine, obj: ObjectId, p: kurbo::Point) -> Option<kurbo::Point> {
    crate::transform::scene_map(engine, obj).inverse()?.apply(p)
}

fn map_arguments(
    engine: &Engine,
    from: Option<ObjectId>,
    to: Option<ObjectId>,
    x: Value,
    y: Value,
    width: Value,
    height: Value,
) -> Value {
    let (x, y) = (x.to_number(), y.to_number());
    if width.is_nullish() && height.is_nullish() {
        let p = map_point(engine, from, to, Point { x, y });
        return Value::point(p.x, p.y);
    }
    let (w, h) = (width.to_number(), height.to_number());
    let corners = [(x, y), (x + w, y), (x, y + h), (x + w, y + h)]
        .map(|(x, y)| map_point(engine, from, to, Point { x, y }));
    let (x0, y0, x1, y1) = corners.iter().fold(
        (
            f64::INFINITY,
            f64::INFINITY,
            f64::NEG_INFINITY,
            f64::NEG_INFINITY,
        ),
        |(x0, y0, x1, y1), p| (x0.min(p.x), y0.min(p.y), x1.max(p.x), y1.max(p.y)),
    );
    Value::rect(x0, y0, x1 - x0, y1 - y0)
}

/// `p` of `from` as `to` sees it; `None` is the scene. `p` itself where
/// there is no answer.
pub(crate) fn map_point(
    engine: &Engine,
    from: Option<ObjectId>,
    to: Option<ObjectId>,
    p: Point,
) -> Point {
    // Exact, perspective and all, as Qt maps: the render tree's affine
    // fit is only for the picture.
    use crate::transform::{Projective, scene_map};
    let from_t = from.map_or(Projective::IDENTITY, |o| scene_map(engine, o));
    let to_t = to.map_or(Projective::IDENTITY, |o| scene_map(engine, o));
    let q = to_t
        .inverse()
        .and_then(|inv| inv.apply(from_t.apply(kurbo::Point::new(p.x, p.y))?))
        .unwrap_or(kurbo::Point::new(p.x, p.y));
    Point { x: q.x, y: q.y }
}

/// The point a script gives as `(x, y)` or as one `point`.
fn point_of(x: &Value, y: &Value) -> Point {
    match x {
        Value::Point(p) => **p,
        Value::IntPoint(p) => Point {
            x: f64::from(p.x),
            y: f64::from(p.y),
        },
        _ => Point {
            x: x.to_number(),
            y: y.to_number(),
        },
    }
}

#[derive(Default)]
struct Backdrops(std::cell::RefCell<Vec<ljos_engine::MetaRef>>);

/// Makes the items of type `meta` paint under all their children, those with
/// a negative `z` too. A window is one: its colour is what it is cleared to.
pub fn register_backdrop(engine: &Engine, meta: ljos_engine::MetaRef) {
    engine.extension::<Backdrops>().0.borrow_mut().push(meta);
}

pub(crate) fn is_backdrop(engine: &Engine, obj: ObjectId) -> bool {
    let Some(meta) = engine.meta_of(obj) else {
        return false;
    };
    engine
        .extension::<Backdrops>()
        .0
        .borrow()
        .iter()
        .any(|m| meta.inherits(m))
}

#[derive(Default)]
struct WindowTypes(std::cell::RefCell<Vec<ljos_engine::MetaRef>>);

/// Says the items of type `meta`, and of the types built on it, are
/// windows: one that is not shown keeps its items from a grab, and does
/// not make them read `visible: false`. The window
/// types live above this crate. A type is matched as itself, not by its
/// name: a program's own component called `Window` is no window.
///
/// A crate that adds a window type not built on one already given calls
/// this when it registers its types: an unregistered window is taken for
/// a plain item, so its items are drawn even while it is hidden.
pub fn register_window_type(engine: &Engine, meta: ljos_engine::MetaRef) {
    engine.extension::<WindowTypes>().0.borrow_mut().push(meta);
}

/// Whether `obj` is of a type [`register_window_type`] was given.
pub(crate) fn is_window(engine: &Engine, obj: ObjectId) -> bool {
    let Some(meta) = engine.meta_of(obj) else {
        return false;
    };
    engine
        .extension::<WindowTypes>()
        .0
        .borrow()
        .iter()
        .any(|m| meta.inherits(m))
}

/// Whether a window is shown in an item of another window, as a
/// `WindowContainer` shows one, as a [`WindowContained`] hook says.
pub type WindowContained = fn(&Engine, ObjectId) -> bool;

#[derive(Default)]
struct WindowsContained(std::cell::Cell<Option<WindowContained>>);

/// Says which windows are shown in an item of another window. The
/// container types live above this crate; without the hook, no window is.
/// Whoever changes the answer for a window that a scene may already show
/// calls [`window_contained_changed`].
pub fn register_window_contained(engine: &Engine, contained: WindowContained) {
    engine
        .extension::<WindowsContained>()
        .0
        .set(Some(contained));
}

/// What the [`WindowContained`] hook says of `win` is another now. The
/// scenes that show it look again at whether it is drawn on its own, and
/// it takes again whether the item it is in is shown: a container may take
/// a window that is already its child, and no parent changes then.
pub fn window_contained_changed(engine: &Engine, win: ObjectId) {
    crate::layer::containment_changed(engine);
    crate::scene::contained_changed(engine, win);
}

/// Whether `obj` is a window of its own: a window not shown in another's
/// item. One declared inside an item is still no part of it, so what that
/// item passes on to its children (visibility, `enabled`, opacity, a clip)
/// does not reach it.
pub(crate) fn stands_alone(engine: &Engine, obj: ObjectId) -> bool {
    is_window(engine, obj)
        && !(engine.extension::<WindowsContained>().0.get()).is_some_and(|f| f(engine, obj))
}

/// A walk up longer than this is a cycle someone built.
const DEPTH: usize = 4096;

/// The windows that are off, so that asking about an item costs a walk up
/// only while there is one. A window is put in and taken out by the change
/// hook of its `visible`, however that was written, and goes when it is
/// destroyed ([`windows_destroyed`]).
#[derive(Default)]
struct HiddenWindows(std::cell::RefCell<Vec<ObjectId>>);

/// `obj`'s `visible` changed: keeps [`HiddenWindows`].
pub(crate) fn window_visible_changed(engine: &Engine, obj: ObjectId) {
    if !is_window(engine, obj) {
        return;
    }
    let shown = own_visible(engine, obj);
    let hidden = engine.extension::<HiddenWindows>();
    let mut hidden = hidden.0.borrow_mut();
    hidden.retain(|w| *w != obj);
    if !shown {
        hidden.push(obj);
    }
}

/// [`Engine::on_destroyed`]: a hidden window among `gone` is off no more,
/// or every item would go on being asked about for one that is not there.
pub(crate) fn windows_destroyed(engine: &Engine, gone: &[ObjectId]) {
    let hidden = engine.extension::<HiddenWindows>();
    let mut hidden = hidden.0.borrow_mut();
    if !hidden.is_empty() {
        hidden.retain(|w| !gone.contains(w));
    }
}

fn own_visible(engine: &Engine, obj: ObjectId) -> bool {
    engine
        .untrack(|| engine.read(obj, Item::VISIBLE.index))
        .to_boolean()
}

/// Whether `item` can be seen: it reads `visible`, and so does the window
/// it is in. The items of a hidden window read `visible: true`, as on Qt,
/// so what only matters on the screen (a blinking cursor, a poll) goes by
/// this. Where the item is (off the edge, covered, transparent) does not
/// count. A window the system shows is a scene of its own, which its host
/// stops while it is hidden, so it counts as shown here, and so does the
/// root of what was loaded. Asked inside a binding or an effect, it is
/// asked again when the answer changes.
pub fn on_screen(engine: &Engine, item: ObjectId) -> bool {
    if !engine.read(item, Item::VISIBLE.index).to_boolean() {
        return false;
    }
    let mut at = Some(item);
    for _ in 0..DEPTH {
        let Some(o) = at else { break };
        if is_window(engine, o) {
            // The items up to here inherit from each other, so only the
            // windows are left to ask.
            if !engine.read(o, Item::VISIBLE.index).to_boolean() {
                return false;
            }
            if stands_alone(engine, o) {
                return true;
            }
        }
        at = crate::layer::drawn_in(engine, o);
    }
    true
}

/// [`on_screen`] now, followed by nobody: what a frame asks of many items.
pub(crate) fn on_screen_now(engine: &Engine, item: ObjectId) -> bool {
    if !own_visible(engine, item) {
        return false;
    }
    let hidden = engine.extension::<HiddenWindows>();
    if hidden.0.borrow().is_empty() {
        return true;
    }
    engine.untrack(|| {
        let mut at = Some(item);
        for _ in 0..DEPTH {
            let Some(o) = at else { break };
            if hidden.0.borrow().contains(&o) {
                // A window of its own on the way may be shown all the same.
                return on_screen(engine, item);
            }
            at = crate::layer::drawn_in(engine, o);
        }
        true
    })
}

/// Where the window an item is shown in is on the desktop, as a
/// [`WindowPosition`] hook gives it.
pub type WindowPosition = fn(&Engine, ObjectId) -> Option<Point>;

#[derive(Default)]
struct WindowPositions(std::cell::Cell<Option<WindowPosition>>);

/// Says where an item's window is on the desktop, for `mapToGlobal` and
/// `mapFromGlobal`. The window types live above this crate; without
/// one, a window is at the desktop's origin, as an off-screen one is.
pub fn register_window_position(engine: &Engine, position: WindowPosition) {
    engine.extension::<WindowPositions>().0.set(Some(position));
}

fn window_position(engine: &Engine, item: ObjectId) -> Point {
    let hook = engine.extension::<WindowPositions>().0.get();
    hook.and_then(|f| f(engine, item)).unwrap_or_default()
}

/// Whether `obj`'s type is `Item` or derives from it.
pub fn is_item(engine: &Engine, obj: ObjectId) -> bool {
    is_a::<Item>(engine, obj)
}

/// Whether the object's type derives from `T`.
pub(crate) fn is_a<T: LjosType>(engine: &Engine, obj: ObjectId) -> bool {
    engine.inherits(obj, T::static_meta())
}

/// Writes a value Ljós works out (an implicit size) from native code, as an
/// imperative write: a binding on the property's top layer is broken, as a
/// script's assignment breaks it. A caller that must keep such a binding
/// writes through [`write_layout_implicit`] instead.
pub(crate) fn write_computed(
    engine: &Engine,
    obj: ObjectId,
    p: PropIndex,
    v: Value,
) -> Result<(), EngineError> {
    if engine.untrack(|| engine.read(obj, p)).change_equals(&v) {
        return Ok(());
    }
    engine.write_internal(obj, p, v, WriteKind::Imperative)
}

/// Writes the implicit size a layout works out for itself. As in Qt, it
/// leaves a binding the program put on it, which gives the value again when
/// what it reads changes; a Shape's or a Text's own size takes the place of
/// one (features/layouts/implicit-size-binding.feature).
pub(crate) fn write_layout_implicit(
    engine: &Engine,
    obj: ObjectId,
    p: PropIndex,
    v: Value,
) -> Result<(), EngineError> {
    if engine.untrack(|| engine.read(obj, p)).change_equals(&v) {
        return Ok(());
    }
    engine.write_internal(obj, p, v, WriteKind::Layout)
}

/// Writes what a layout or a positioner chose for a child: its position,
/// its size, or whether a stack shows it. As in Qt this is not an
/// assignment: a binding the user put on the property stays and gives the
/// value again when its inputs change, and no `Behavior` animates it.
pub(crate) fn write_placed(
    engine: &Engine,
    obj: ObjectId,
    p: PropIndex,
    v: Value,
) -> Result<(), EngineError> {
    // Reading first also runs a binding that was due, so that it does not
    // run after the write and take the place back.
    if engine.untrack(|| engine.read(obj, p)).change_equals(&v) {
        return Ok(());
    }
    // The binding that makes a size follow the implicit size is ours, and
    // it goes: a size a layout gave is a given size from then on.
    let axis = [Item::WIDTH.index, Item::HEIGHT.index]
        .iter()
        .position(|size| *size == p);
    let ours = axis.is_some_and(|axis| {
        engine
            .with(obj, |i: &Item| i.follows_implicit[axis].strong_count() > 0)
            .unwrap_or(false)
    });
    let how = if ours {
        WriteKind::Imperative
    } else {
        WriteKind::Layout
    };
    engine.write_internal(obj, p, v, how)
}

/// [`write_placed`] for a size a box gives a child that follows its
/// implicit size. The value written is then marked as the toolkit's
/// ([`Provenance::Host`](ljos_engine::Provenance::Host)): an author's write
/// over it, even of the same value, reads as assigned, and ends the
/// following ([`crate::layouts`]'s `follows`). Nothing is marked when
/// nothing is written: an equal value there may be the author's.
pub(crate) fn write_given_size(
    engine: &Engine,
    obj: ObjectId,
    p: PropIndex,
    v: Value,
) -> Result<(), EngineError> {
    if engine.untrack(|| engine.read(obj, p)).change_equals(&v) {
        return Ok(());
    }
    write_placed(engine, obj, p, v.clone())?;
    engine.write_internal(obj, p, v, WriteKind::Host)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Nothing changes the `visible` of a window that is destroyed while
    /// it is off, and it is off no more all the same.
    #[test]
    fn a_destroyed_window_is_no_hidden_one() {
        let e = Engine::new();
        crate::register(&e);
        register_window_type(&e, ljos_engine::MetaRef::Static(Item::static_meta()));
        let hidden = || e.extension::<HiddenWindows>().0.borrow().len();
        let [kept, gone] = [(); 2].map(|()| {
            let w = e.create_native(Item::default(), None).unwrap();
            e.write(
                w,
                Item::VISIBLE.index,
                Value::Bool(false),
                WriteKind::Imperative,
            )
            .unwrap();
            w
        });
        assert_eq!(hidden(), 2);
        e.destroy_now(gone);
        assert_eq!(hidden(), 1);
        assert!(!on_screen_now(&e, kept));
    }
}
