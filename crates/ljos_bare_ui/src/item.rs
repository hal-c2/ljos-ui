//! `Item`, the base of every visual type, with its `anchors` and `layer`
//! groups and anchor lines, as `ljos_quick` has them on the desktop: the
//! same names, defaults and rules, so a file runs the same on both. What a
//! device has no use for (focus chains, states, palettes) is left out; a
//! file that names it fails to load rather than drawing something else.

use alloc::format;
use alloc::rc::{Rc, Weak};
use alloc::vec;

use ljos_engine::{
    Atom, ConvertError, Cx, Engine, EngineError, EnumValue, IntSize, LjosList, LjosObject,
    LjosType, LjosValue, LogLevel, ObjectFlags, ObjectId, PropIndex, QtObject, Rect, Reset,
    TypeTag, Value, WriteKind, ljos_impl, whole_size,
};
use ljos_runtime::sync::OnceLock;

/// `transformOrigin`'s values, Qt's numbers.
pub mod transform_origin {
    pub const TOP_LEFT: i32 = 0;
    pub const TOP: i32 = 1;
    pub const TOP_RIGHT: i32 = 2;
    pub const LEFT: i32 = 3;
    pub const CENTER: i32 = 4;
    pub const RIGHT: i32 = 5;
    pub const BOTTOM_LEFT: i32 = 6;
    pub const BOTTOM: i32 = 7;
    pub const BOTTOM_RIGHT: i32 = 8;
}

/// `Item`.
#[derive(Debug, LjosObject)]
#[ljos(
    module = "Ljos.Ui",
    name = "Item",
    extends = QtObject,
    default = "data",
    enums = item_enums
)]
pub struct Item {
    #[ljos(base)]
    pub object: QtObject,
    #[ljos(notify, not_nan)]
    pub x: f64,
    #[ljos(notify, not_nan)]
    pub y: f64,
    #[ljos(notify)]
    pub z: f64,
    #[ljos(notify, not_nan, reset = SIZE_RESET, change = crate::anchors::size_changed)]
    pub width: f64,
    #[ljos(notify, not_nan, reset = SIZE_RESET, change = crate::anchors::size_changed)]
    pub height: f64,
    #[ljos(notify)]
    pub implicit_width: f64,
    #[ljos(notify)]
    pub implicit_height: f64,
    #[ljos(notify)]
    pub visible: bool,
    #[ljos(notify, write = Self::keep_opacity)]
    pub opacity: f64,
    #[ljos(notify)]
    pub clip: bool,
    #[ljos(notify)]
    pub enabled: bool,
    #[ljos(notify)]
    pub rotation: f64,
    #[ljos(notify)]
    pub scale: f64,
    #[ljos(notify)]
    pub transform_origin: i32,
    #[ljos(notify, change = parent_written)]
    pub parent: Option<ObjectId>,
    /// Children and resources together, in the order they were added: an
    /// `Item` becomes a visual child, anything else a resource, as Qt
    /// documents for the default property.
    #[ljos(notify, list, append = item_data_append, remove = item_data_remove, holds = "QtObject")]
    pub data: LjosList,
    /// The items whose parent this is, in order.
    #[ljos(
        notify,
        list,
        placed,
        append = item_children_append,
        remove = item_children_remove,
        holds = "Item"
    )]
    pub children: LjosList,
    /// Listed in `data` too, and an item given to it gets no parent.
    #[ljos(
        list,
        append = item_resources_append,
        remove = item_resources_remove,
        holds = "QtObject"
    )]
    pub resources: LjosList,
    #[ljos(notify)]
    pub baseline_offset: f64,
    #[ljos(notify)]
    pub antialiasing: bool,
    #[ljos(notify)]
    pub smooth: bool,
    #[ljos(notify, change = crate::input::focus_written)]
    pub focus: bool,
    #[ljos(notify, readonly)]
    pub active_focus: bool,
    /// Held as written: a device with no Tab key has no chain to move
    /// along, but a file written for both sets it.
    #[ljos(notify)]
    pub active_focus_on_tab: bool,
    #[ljos(group)]
    pub anchors: Anchors,
    #[ljos(group)]
    pub layer: ItemLayer,
    /// What says which points are in the item, in place of its rectangle:
    /// another item, or an object with a `contains(point)` function (see
    /// [`crate::containment`]).
    #[ljos(notify, write = crate::containment::mask_written)]
    pub containment_mask: Option<ObjectId>,
    #[ljos(notify, readonly)]
    pub left: LineOf<{ Edge::Left as i32 }>,
    #[ljos(notify, readonly)]
    pub right: LineOf<{ Edge::Right as i32 }>,
    #[ljos(notify, readonly)]
    pub top: LineOf<{ Edge::Top as i32 }>,
    #[ljos(notify, readonly)]
    pub bottom: LineOf<{ Edge::Bottom as i32 }>,
    #[ljos(notify, readonly)]
    pub horizontal_center: LineOf<{ Edge::HorizontalCenter as i32 }>,
    #[ljos(notify, readonly)]
    pub vertical_center: LineOf<{ Edge::VerticalCenter as i32 }>,
    #[ljos(rename = "baseline", notify, readonly)]
    pub baseline_line: LineOf<{ Edge::Baseline as i32 }>,
    /// Alive while `width` (0) and `height` (1) still follow the implicit
    /// size: the fallback binding holds it, and the engine drops that
    /// binding when the size is given.
    #[ljos(skip)]
    pub(crate) follows_implicit: [Weak<()>; 2],
    /// The visual parent `children`/`data` and `parent` were last brought
    /// in step with, so a reparent knows which parent's lists to leave.
    #[ljos(skip)]
    pub(crate) synced_parent: Option<ObjectId>,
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
            baseline_offset: 0.0,
            antialiasing: false,
            smooth: true,
            focus: false,
            active_focus: false,
            active_focus_on_tab: false,
            anchors: Anchors::default(),
            layer: ItemLayer::default(),
            containment_mask: None,
            left: LineOf::default(),
            right: LineOf::default(),
            top: LineOf::default(),
            bottom: LineOf::default(),
            horizontal_center: LineOf::default(),
            vertical_center: LineOf::default(),
            baseline_line: LineOf::default(),
            follows_implicit: [Weak::new(), Weak::new()],
            synced_parent: None,
        }
    }
}

/// `Item.TransformOrigin`: `Item.Center` and the rest.
fn item_enums() -> crate::EnumTable {
    use transform_origin as o;
    vec![(
        "TransformOrigin",
        crate::keys(&[
            ("TopLeft", o::TOP_LEFT),
            ("Top", o::TOP),
            ("TopRight", o::TOP_RIGHT),
            ("Left", o::LEFT),
            ("Center", o::CENTER),
            ("Right", o::RIGHT),
            ("BottomLeft", o::BOTTOM_LEFT),
            ("Bottom", o::BOTTOM),
            ("BottomRight", o::BOTTOM_RIGHT),
        ]),
    )]
}

/// The `layer` group of [`Item`]: an item whose layer is enabled is a
/// picture what samples one can take, a `ShapePath.fillItem` or a
/// `MultiEffect.maskSource` ([`crate::layer`]). It draws as it would
/// without one. The picture is cut to `sourceRect`, sized to
/// `textureSize`, mirrored by `textureMirroring`, repeated by `wrapMode`
/// and kept as first taken when not `live`, as on the desktop; `effect`,
/// `samplerName`, `format`, `samples` and `mipmap` are kept and do nothing
/// there either.
#[derive(Debug, LjosObject)]
#[ljos(name = "ItemLayer", uncreatable)]
pub struct ItemLayer {
    #[ljos(notify)]
    pub enabled: bool,
    /// Whether the picture is sampled smoothly where it is not drawn one
    /// pixel to a pixel. Off, as in Qt.
    #[ljos(notify)]
    pub smooth: bool,
    #[ljos(notify)]
    pub mipmap: bool,
    /// `ShaderEffectSource.WrapMode`'s numbers: 1 repeats across, 2 down.
    #[ljos(notify)]
    pub wrap_mode: i32,
    /// `ShaderEffectSource.TextureMirroring`'s numbers: 1 mirrors across,
    /// 2 (the default) down, which leaves the picture as it is drawn.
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
    #[ljos(notify = "sizeChanged", write = whole_size::<ItemLayer>)]
    pub texture_size: IntSize,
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
            // Every item has a layer: one shared name, not one per item.
            sampler_name: Atom::intern("source"),
            format: 1,
            samples: 0,
            live: true,
            effect: None,
            texture_size: IntSize {
                width: -1,
                height: -1,
            },
            source_rect: Rect::default(),
        }
    }
}

/// Flattened indices of the `layer.*` leaves on `Item` that how a picture
/// is taken reads.
#[derive(Debug)]
pub struct LayerProps {
    pub enabled: PropIndex,
    pub smooth: PropIndex,
    pub wrap_mode: PropIndex,
    pub texture_mirroring: PropIndex,
    pub live: PropIndex,
    pub texture_size: PropIndex,
    pub source_rect: PropIndex,
}

impl LayerProps {
    pub fn get() -> &'static LayerProps {
        static PROPS: OnceLock<LayerProps> = OnceLock::new();
        PROPS.get_or_init(|| {
            let m = Item::static_meta();
            let p = |name: &str| {
                m.property_index(&format!("layer.{name}"))
                    .expect("Item declares the layer group")
            };
            LayerProps {
                enabled: p("enabled"),
                smooth: p("smooth"),
                wrap_mode: p("wrapMode"),
                texture_mirroring: p("textureMirroring"),
                live: p("live"),
                texture_size: p("textureSize"),
                source_rect: p("sourceRect"),
            }
        })
    }
}

/// The `anchors` group of [`Item`].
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
    #[ljos(notify)]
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

/// Flattened indices of the `anchors.*` leaves on `Item`.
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

/// A per-side margin: its own value once set, otherwise `anchors.margins`.
pub fn effective_margin(engine: &Engine, obj: ObjectId, side: PropIndex) -> f64 {
    let own = engine.read(obj, side).to_number();
    let margins = engine.read(obj, AnchorProps::get().margins).to_number();
    if is_unset(engine, obj, side) {
        margins
    } else {
        own
    }
}

/// `width = undefined` and `height = undefined`: the size follows the
/// implicit size again.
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
/// value.
fn follow_implicit_size(
    engine: &Engine,
    obj: ObjectId,
    size: PropIndex,
) -> Result<(), EngineError> {
    let (axis, implicit) = implicit_of(size);
    let token = Rc::new(());
    engine.with_mut(obj, |i: &mut Item| {
        i.follows_implicit[axis] = Rc::downgrade(&token);
    })?;
    engine.bind_following(obj, size, move |e| {
        // Held, not used: see `Item::follows_implicit`.
        let _alive = &token;
        e.read(obj, implicit)
    })
}

/// Whether `width` (or `height`) still follows the implicit size and no
/// anchors give it: a layout may then give it one.
pub fn size_follows_implicit(engine: &Engine, obj: ObjectId, horizontal: bool) -> bool {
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

fn all_margins(engine: &Engine, obj: ObjectId, _side: PropIndex) -> Value {
    engine.read(obj, AnchorProps::get().margins)
}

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

/// Whether nothing has given the property a value yet.
pub fn is_unset(engine: &Engine, obj: ObjectId, p: PropIndex) -> bool {
    matches!(
        engine.provenance(obj, p),
        Some(ljos_engine::Provenance::Default) | None
    )
}

/// `anchors.margins` written to a complete item: the sides start to follow
/// it.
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
    Left = 0x01,
    Right = 0x02,
    Top = 0x04,
    Bottom = 0x08,
    HorizontalCenter = 0x10,
    VerticalCenter = 0x20,
    Baseline = 0x40,
}

impl Edge {
    const fn code(self) -> i32 {
        self as i32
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

/// Tag of the enum half of an encoded anchor line ("AL"), the desktop's.
const ANCHOR_LINE_TY: u32 = 0x414c;

/// An anchor line: `parent.left`, `sibling.verticalCenter`, encoded as the
/// list `[item, enum]` as on the desktop.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AnchorLine {
    pub item: ObjectId,
    pub edge: Edge,
}

/// One of an item's own anchor lines, as its field holds it.
/// Which edge it is of is in the type: every item has seven.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LineOf<const EDGE: i32>(pub Option<ObjectId>);

impl<const EDGE: i32> LjosValue for LineOf<EDGE> {
    fn type_tag() -> TypeTag {
        TypeTag::Var
    }
    fn to_value(&self) -> Value {
        match (self.0, Edge::from_code(EDGE)) {
            (Some(item), Some(edge)) => AnchorLine { item, edge }.to_value(),
            _ => Value::Undefined,
        }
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
            // A line a script handed on comes back with the edge as the
            // plain number a script sees.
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
    /// Qt keeps `opacity` in 0..1 as it is set.
    fn keep_opacity(&self, opacity: f64) -> Option<f64> {
        Some(opacity.clamp(0.0, 1.0))
    }
}

#[ljos_impl]
impl Item {
    #[ljos(on_complete)]
    fn completed(cx: &Cx) -> Result<(), EngineError> {
        init_item(cx.engine, cx.this)?;
        crate::anchors::completed(cx.engine, cx.this)
    }

    /// `contains(point)`: whether a point in local coordinates is inside
    /// the item: its bounding rectangle, or where its `containmentMask`
    /// says.
    #[ljos(invokable)]
    fn contains(cx: &Cx, point: ljos_engine::Point) -> bool {
        let p = ljos_render::kurbo::Point::new(point.x, point.y);
        (cx.engine).untrack(|| crate::containment::contains(cx.engine, cx.this, p))
    }
}

/// What completion does: anchor lines, margins, the implicit-size fallback
/// and the declared parent. Idempotent.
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
        let unset = |p| is_unset(engine, obj, p);
        if !unset(AnchorProps::get().margins) {
            follow_margins(engine, obj)?;
        }
        for size in [Item::WIDTH.index, Item::HEIGHT.index] {
            if unset(size) {
                follow_implicit_size(engine, obj, size)?;
            }
        }
        let declared = engine.untrack(|| engine.read(obj, Item::PARENT.index).as_object());
        let actual = engine.untrack(|| engine.visual_parent(obj));
        if declared != actual {
            if unset(Item::PARENT.index) {
                sync_parent(engine, obj, actual)?;
            } else {
                take_parent(engine, obj, declared)?;
            }
        }
        Ok(())
    })
}

pub(crate) fn initialised(engine: &Engine, obj: ObjectId) -> bool {
    engine
        .with(obj, |i: &Item| i.left.0.is_some())
        .unwrap_or(false)
}

/// Assigning `parent` reparents the item.
fn parent_written(cx: &Cx<'_>, _: PropIndex) {
    let (e, obj) = (cx.engine, cx.this);
    if !initialised(e, obj) {
        return;
    }
    let p = e.read(obj, Item::PARENT.index).as_object();
    if e.visual_parent(obj) != p {
        // Failing to put `parent` back leaves only what it reads.
        let _ = take_parent(e, obj, p);
    }
}

/// Moves `obj` to the `parent` it was given. One it cannot have (inside
/// the item itself) is said and `parent` reads the one it has again, as in
/// Qt.
fn take_parent(e: &Engine, obj: ObjectId, parent: Option<ObjectId>) -> Result<(), EngineError> {
    let Err(err) = set_parent_item(e, obj, parent) else {
        return Ok(());
    };
    e.log(
        LogLevel::Warning,
        "qml",
        format!("Cannot set parent: {err}"),
    );
    let has = e.untrack(|| e.visual_parent(obj));
    sync_parent(e, obj, has)
}

/// Whether `obj` is an `Item`.
pub fn is_item(engine: &Engine, obj: ObjectId) -> bool {
    engine
        .meta_of(obj)
        .is_some_and(|m| m.inherits(Item::static_meta()))
}

/// Makes `child` a visual child of `parent`, and its `parent` say so.
pub fn set_parent_item(
    engine: &Engine,
    child: ObjectId,
    parent: Option<ObjectId>,
) -> Result<(), EngineError> {
    engine.batch(|| {
        if engine.visual_parent(child) != parent {
            engine.set_visual_parent(child, parent)?;
        }
        // Nothing left to do when the listener `register` installs ran.
        sync_parent(engine, child, parent)
    })
}

/// Brings `children`, `data` and `parent` in step with the visual parent.
/// Nothing to do when the item has another than `parent` by now: whatever
/// moved it on has done this.
pub fn sync_parent(
    engine: &Engine,
    child: ObjectId,
    parent: Option<ObjectId>,
) -> Result<(), EngineError> {
    if !engine.is_alive(child) || !is_item(engine, child) {
        return Ok(());
    }
    // A parent that is gone is the item's no more, whatever it has.
    if parent.is_none_or(|p| engine.is_alive(p))
        && engine.untrack(|| engine.visual_parent(child)) != parent
    {
        return Ok(());
    }
    let old = engine.with(child, |i: &Item| i.synced_parent)?;
    engine.batch(|| {
        if old != parent {
            // `synced_parent` is written after each step that succeeds, never
            // ahead of it: a step that fails leaves it naming the lists the
            // item is really in, so the next sync redoes what was not done.
            if let Some(o) = old.filter(|o| engine.is_alive(*o) && is_item(engine, *o)) {
                engine.list_remove(o, Item::CHILDREN.index, child)?;
                engine.list_remove(o, Item::DATA.index, child)?;
            }
            engine.with_mut(child, |i: &mut Item| i.synced_parent = None)?;
            // `synced_parent` says whose lists the item is in, so it is not
            // in these: no look through them, which would make adding a
            // child cost more the more children there are.
            if let Some(p) = parent.filter(|p| engine.is_alive(*p) && is_item(engine, *p)) {
                engine.list_push(p, Item::CHILDREN.index, child)?;
                engine.list_push(p, Item::DATA.index, child)?;
                engine.with_mut(child, |i: &mut Item| i.synced_parent = Some(p))?;
            }
        }
        let cur = engine.untrack(|| engine.read(child, Item::PARENT.index));
        if cur.as_object() == parent {
            return Ok(());
        }
        let now = parent.map_or(Value::Null, Value::Object);
        if !engine.is_bound(child, Item::PARENT.index) {
            let how = WriteKind::Imperative;
            return engine.write_internal(child, Item::PARENT.index, now, how);
        }
        // Moved some other way than by its `parent:` binding, it reads the
        // parent it has, and the next one the binding gives moves it again,
        // as in Qt. What a binding gives before completion is taken then
        // (`init_item`).
        if initialised(engine, child) {
            engine.write_derived(child, Item::PARENT.index, now)?;
        }
        Ok(())
    })
}

/// Items become visual children; anything else (a timer, an animation) a
/// resource that is this item's own from now on, as in Quick.
fn item_data_append(cx: &Cx, child: ObjectId) -> Result<(), EngineError> {
    let e = cx.engine;
    if is_item(e, child) {
        // `children` and `data` are `sync_parent`'s to keep.
        set_parent_item(e, child, Some(cx.this))
    } else {
        e.adopt(child, cx.this)?;
        item_resources_append(cx, child)
    }
}

/// A resource is in `data` too, once in each; an item stays with the
/// parent it has.
fn item_resources_append(cx: &Cx, child: ObjectId) -> Result<(), EngineError> {
    let e = cx.engine;
    if is_resource(e, cx.this, child) {
        return Ok(());
    }
    e.note_listed(child, cx.this);
    e.list_push(cx.this, Item::RESOURCES.index, child)?;
    e.list_push(cx.this, Item::DATA.index, child)
}

fn item_resources_remove(cx: &Cx, child: ObjectId) -> Result<(), EngineError> {
    let e = cx.engine;
    if e.list_remove(cx.this, Item::RESOURCES.index, child)? {
        e.list_remove(cx.this, Item::DATA.index, child)?;
    }
    Ok(())
}

fn is_resource(e: &Engine, item: ObjectId, obj: ObjectId) -> bool {
    match e.untrack(|| e.read(item, Item::RESOURCES.index)) {
        Value::List(l) => l.iter().any(|v| v.as_object() == Some(obj)),
        _ => false,
    }
}

/// Taken out of `data`: a child has no parent any more, anything else (an
/// item that is only among the resources too) is no resource. One that is
/// both is in `data` twice, and is no child first, as in Quick.
fn item_data_remove(cx: &Cx, child: ObjectId) -> Result<(), EngineError> {
    let e = cx.engine;
    if is_item(e, child) && e.with(child, |i: &Item| i.synced_parent)? == Some(cx.this) {
        return item_children_remove(cx, child);
    }
    item_resources_remove(cx, child)
}

/// An item given to `children` gets this one for a parent; what is not an
/// item is no child.
fn item_children_append(cx: &Cx, child: ObjectId) -> Result<(), EngineError> {
    let e = cx.engine;
    if !is_item(e, child) {
        return Ok(());
    }
    // One that is a child already goes to the end, without a parent on the
    // way, as in Quick.
    if e.with(child, |i: &Item| i.synced_parent)? == Some(cx.this) {
        set_parent_item(e, child, None)?;
        if !e.is_alive(child) || !e.is_alive(cx.this) {
            return Ok(());
        }
    }
    set_parent_item(e, child, Some(cx.this))
}

fn item_children_remove(cx: &Cx, child: ObjectId) -> Result<(), EngineError> {
    if cx.engine.untrack(|| cx.engine.visual_parent(child)) != Some(cx.this) {
        return Ok(());
    }
    set_parent_item(cx.engine, child, None)
}

/// Reads a number property of an item.
pub fn num(engine: &Engine, obj: ObjectId, p: PropIndex) -> f64 {
    engine.read_number(obj, p)
}
