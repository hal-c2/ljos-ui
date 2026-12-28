//! Input on a device: the pointer handlers (`Tap`, `Drag`, `Wheel`), the
//! attached `Keys` and the focus, driven by [`deliver`] with what the
//! board's adapter read ([`ljos_bare::Input`]).
//!
//! The rules are the desktop's (`ljos_quick`'s scene and handlers), cut to
//! one pointer and no mouse:
//!
//! - A press reaches every item under it, topmost first; each item's
//!   `Tap` and `Drag` handlers hear it. A plain item takes nothing, so the
//!   press goes on to the items beneath, as in Qt.
//! - A `Drag` takes the pointer once it has gone further than its
//!   `dragThreshold` along an axis it drags along (`xAxis` and `yAxis`
//!   say which and how far, and `snapMode` whether the target comes under
//!   the finger); a move further than the system's
//!   drag distance is no tap. A tap let go over its item taps (twice within
//!   400 ms and 10 px is a double tap), and one let go outside it does not,
//!   whatever its `gesturePolicy`. Once the pointer leaves the item the
//!   press is no tap any more, even if it comes back; only
//!   `ReleaseWithinBounds` waits for where it is let go. A press held for
//!   `longPressThreshold` seconds is a long press and no tap.
//! - The crown is a mouse's wheel turned over the middle of the screen: a
//!   detent is a notch of 120 eighths of a degree, clockwise read as the
//!   wheel turned down, which a desktop's wheel calls +1 notch. Every
//!   `Wheel` of an item that takes it hears it, the last declared first; a
//!   `blocking` one keeps it from the items beneath.
//! - A button is `Key.Escape`, delivered to the item with the active
//!   focus and then to the items it is in until one accepts it.
//!
//! Nothing here polls: a long press is one timer ([`Engine::call_at`]),
//! armed while a press is held, and `timeHeld` changes when the press
//! begins, when it is long and when it ends, not every frame.

use alloc::rc::Rc;
use alloc::vec;
use alloc::vec::Vec;
use core::cell::{Cell, RefCell};
use core::time::Duration;

use ljos_bare::{ButtonEvent, Input, Phase};
use ljos_engine::{
    Cx, Engine, EngineError, IntPoint, LjosList, LjosObject, LjosType, LogLevel, MetaBuilder,
    MetaObject, MetaRef, ObjectId, PropIndex, QtObject, Value, Vector2d, Version, WriteKind,
    ljos_impl,
};
use ljos_render::kurbo::{Affine, Point, Vec2};
use ljos_runtime::sync::OnceLock;
use ljos_runtime::{Time, TimerId};

use crate::containment::{contains, in_bounds};
use crate::item::{Item, is_item, is_unset};

/// Qt's key numbers for the keys a device sends or a program names for
/// them (doc.qt.io/qt-6/qt.html#Key-enum).
pub mod key {
    pub const ESCAPE: i32 = 0x0100_0000;
    pub const TAB: i32 = 0x0100_0001;
    pub const BACKTAB: i32 = 0x0100_0002;
    pub const BACKSPACE: i32 = 0x0100_0003;
    pub const RETURN: i32 = 0x0100_0004;
    pub const ENTER: i32 = 0x0100_0005;
    pub const HOME: i32 = 0x0100_0010;
    pub const END: i32 = 0x0100_0011;
    pub const LEFT: i32 = 0x0100_0012;
    pub const UP: i32 = 0x0100_0013;
    pub const RIGHT: i32 = 0x0100_0014;
    pub const DOWN: i32 = 0x0100_0015;
    pub const PAGE_UP: i32 = 0x0100_0016;
    pub const PAGE_DOWN: i32 = 0x0100_0017;
    pub const MENU: i32 = 0x0100_0055;
    pub const BACK: i32 = 0x0100_0061;
    pub const SELECT: i32 = 0x0101_0000;
    pub const SPACE: i32 = 0x20;
}

/// The keys `Key` has on a device, by Ljós's name; their numbers come from
/// the engine's table, so they are the desktop's.
const KEPT_KEYS: &[&str] = &[
    "Escape",
    "Tab",
    "Backtab",
    "Backspace",
    "Return",
    "Enter",
    "Home",
    "End",
    "Left",
    "Up",
    "Right",
    "Down",
    "PageUp",
    "PageDown",
    "Menu",
    "Back",
    "Select",
    "Space",
];

/// The `Keys` signal for one key, emitted before `pressed`.
const KEY_SIGNALS: &[(i32, &str)] = &[
    (key::ESCAPE, "escapePressed"),
    (key::TAB, "tabPressed"),
    (key::BACKTAB, "backtabPressed"),
    (key::RETURN, "returnPressed"),
    (key::ENTER, "enterPressed"),
    (key::SPACE, "spacePressed"),
    (key::LEFT, "leftPressed"),
    (key::UP, "upPressed"),
    (key::RIGHT, "rightPressed"),
    (key::DOWN, "downPressed"),
    (key::BACK, "backPressed"),
    (key::SELECT, "selectPressed"),
];

/// The system's drag distance, in pixels (the desktop's
/// `START_DRAG_DISTANCE`).
pub const DRAG_DISTANCE: f64 = 10.0;
/// Two taps closer than this are a double tap (the desktop's
/// `DOUBLE_CLICK_INTERVAL`).
pub const DOUBLE_TAP_INTERVAL: Duration = Duration::from_millis(400);
/// A detent of the crown, in eighths of a degree: a mouse wheel's notch.
pub const NOTCH: i32 = 120;

const LEFT_BUTTON: i32 = 1;
const ANY_MODIFIERS: i32 = -0x0200_0000;
const ALL_DEVICES: i32 = 0x7FFF_FFFF;
const ALL_POINTER_TYPES: i32 = 0x7FFF;
/// What the panel and the crown are to a handler's `acceptedDevices` and
/// `acceptedPointerTypes`, as the desktop has them: a finger on a touch
/// screen, and a mouse's wheel.
const FINGER: Source = Source {
    device: 0x2,
    pointer: 0x2,
};
const MOUSE: Source = Source {
    device: 0x1,
    pointer: 0x1,
};

#[derive(Clone, Copy)]
struct Source {
    device: i32,
    pointer: i32,
}
const VERTICAL: i32 = 2;
/// Bounds every walk up or down the tree, so a corrupt parent cycle
/// cannot hang the device.
const DEPTH: usize = 256;
/// The handlers whose last tap is remembered for a double tap.
const REMEMBERED_TAPS: usize = 8;

pub mod gesture_policy {
    pub const DRAG_THRESHOLD: i32 = 0;
    pub const WITHIN_BOUNDS: i32 = 1;
    pub const RELEASE_WITHIN_BOUNDS: i32 = 2;
    pub const DRAG_WITHIN_BOUNDS: i32 = 3;
}

fn tap_enums() -> crate::EnumTable {
    use gesture_policy as g;
    alloc::vec![(
        "GesturePolicy",
        crate::keys(&[
            ("DragThreshold", g::DRAG_THRESHOLD),
            ("WithinBounds", g::WITHIN_BOUNDS),
            ("ReleaseWithinBounds", g::RELEASE_WITHIN_BOUNDS),
            ("DragWithinBounds", g::DRAG_WITHIN_BOUNDS),
        ]),
    )]
}

/// What every pointer handler has. Its item is its `parent`, the item it
/// is declared in, and it lives in that item's `resources`.
#[derive(Debug, LjosObject)]
#[ljos(
    module = "QtQuick",
    name = "PointerHandler",
    extends = QtObject,
    uncreatable
)]
pub struct PointerHandler {
    #[ljos(base)]
    pub object: QtObject,
    #[ljos(notify)]
    pub enabled: bool,
    #[ljos(notify, readonly)]
    pub active: bool,
    #[ljos(notify, readonly)]
    pub parent: Option<ObjectId>,
    /// What the gesture acts on; the parent unless one is given.
    #[ljos(notify)]
    pub target: Option<ObjectId>,
    /// How far around its item a tap may be let go. It takes in no press:
    /// one beside the item goes to what is under it.
    #[ljos(notify)]
    pub margin: f64,
    #[ljos(notify)]
    pub drag_threshold: i32,
    #[ljos(notify, flags = "Qt.MouseButtons")]
    pub accepted_buttons: i32,
    #[ljos(notify, flags = "DeviceTypes")]
    pub accepted_devices: i32,
    #[ljos(notify, flags = "PointerTypes")]
    pub accepted_pointer_types: i32,
    #[ljos(notify, flags = "Qt.KeyboardModifiers")]
    pub accepted_modifiers: i32,
}

impl Default for PointerHandler {
    fn default() -> Self {
        Self {
            object: QtObject::default(),
            enabled: true,
            active: false,
            parent: None,
            target: None,
            margin: 0.0,
            drag_threshold: DRAG_DISTANCE as i32,
            accepted_buttons: LEFT_BUTTON,
            accepted_devices: ALL_DEVICES,
            accepted_pointer_types: ALL_POINTER_TYPES,
            accepted_modifiers: ANY_MODIFIERS,
        }
    }
}

/// A handler's parent is the item it is declared in, and a target nobody
/// gave is the parent; `target: null` stays none.
fn handler_completed(cx: &Cx) -> Result<(), EngineError> {
    let (e, h) = (cx.engine, cx.this);
    if e.read(h, PointerHandler::PARENT.index)
        .as_object()
        .is_none()
    {
        let owner = e.owner(h).filter(|o| is_item(e, *o));
        e.set_internal(h, PointerHandler::PARENT, owner)?;
    }
    if is_unset(e, h, PointerHandler::TARGET.index) {
        let parent = e.read(h, PointerHandler::PARENT.index).as_object();
        e.set_internal(h, PointerHandler::TARGET, parent)?;
    }
    Ok(())
}

/// `TapHandler`; `Ljos.Ui` has it as `Tap` ([`register_input`]).
#[derive(Debug, LjosObject)]
#[ljos(
    module = "QtQuick",
    name = "TapHandler",
    extends = PointerHandler,
    enums = tap_enums
)]
pub struct TapHandler {
    #[ljos(base)]
    pub handler: PointerHandler,
    #[ljos(notify, readonly)]
    pub pressed: bool,
    #[ljos(notify, readonly)]
    pub tap_count: i32,
    /// When a press that leaves the item is given up: at once, or with
    /// `ReleaseWithinBounds` only if it is let go out there.
    #[ljos(notify, enumeration = "GesturePolicy")]
    pub gesture_policy: i32,
    /// Seconds; 0 or less turns long presses off.
    #[ljos(notify)]
    pub long_press_threshold: f64,
    /// Seconds the press has been held; -1 while nothing is pressed.
    #[ljos(notify, readonly)]
    pub time_held: f64,
}

impl Default for TapHandler {
    fn default() -> Self {
        Self {
            handler: PointerHandler::default(),
            pressed: false,
            tap_count: 0,
            gesture_policy: gesture_policy::DRAG_THRESHOLD,
            // The desktop's press-and-hold interval.
            long_press_threshold: 0.8,
            time_held: -1.0,
        }
    }
}

#[ljos_impl]
impl TapHandler {
    /// `tapped(eventPoint, button)`. A device has no event point to give:
    /// `eventPoint` is null.
    #[ljos(signal)]
    fn tapped(event_point: Value, button: i32);
    #[ljos(signal, name = "singleTapped")]
    fn single_tapped(event_point: Value, button: i32);
    #[ljos(signal, name = "doubleTapped")]
    fn double_tapped(event_point: Value, button: i32);
    #[ljos(signal, name = "longPressed")]
    fn long_pressed();

    #[ljos(on_complete)]
    fn completed(cx: &Cx) -> Result<(), EngineError> {
        handler_completed(cx)
    }
}

/// `DragHandler.SnapMode` values.
pub mod snap_mode {
    pub const NO_SNAP: i32 = 0;
    pub const SNAP_AUTO: i32 = 1;
    pub const SNAP_IF_PRESSED_OUTSIDE_TARGET: i32 = 2;
    pub const SNAP_ALWAYS: i32 = 3;
}

fn drag_enums() -> crate::EnumTable {
    use snap_mode as s;
    alloc::vec![(
        "SnapMode",
        crate::keys(&[
            ("NoSnap", s::NO_SNAP),
            ("SnapAuto", s::SNAP_AUTO),
            (
                "SnapIfPressedOutsideTarget",
                s::SNAP_IF_PRESSED_OUTSIDE_TARGET
            ),
            ("SnapAlways", s::SNAP_ALWAYS),
        ]),
    )]
}

/// The `xAxis` and `yAxis` groups of a `DragHandler` (`DragAxis` in Qt):
/// whether the handler drags along the axis, and how far.
#[derive(Debug, LjosObject)]
#[ljos(name = "DragAxis", uncreatable)]
pub struct DragAxis {
    /// The least the target's coordinate (or, without a target,
    /// `persistentTranslation`) may become.
    #[ljos(notify)]
    pub minimum: f64,
    #[ljos(notify)]
    pub maximum: f64,
    #[ljos(notify)]
    pub enabled: bool,
    /// How far the active drag went along the axis.
    #[ljos(notify, readonly)]
    pub active_value: f64,
}

impl Default for DragAxis {
    fn default() -> Self {
        Self {
            minimum: -f64::MAX,
            maximum: f64::MAX,
            enabled: true,
            active_value: 0.0,
        }
    }
}

/// `DragHandler`; `Ljos.Ui` has it as `Drag`. As on the desktop
/// (`ljos_quick/src/handlers/drag.rs`):
///
/// - an axis that is not `enabled` is not dragged along, and a move along
///   it alone does not take the pointer;
/// - an axis's `minimum` and `maximum` bound the target's coordinate, or,
///   without a target, `persistentTranslation`;
/// - by `snapMode`, a target pressed beside it has its centre brought
///   under the pointer when the drag begins (`SnapAuto` does so only for
///   a target inside the handler's item).
#[derive(Debug, LjosObject)]
#[ljos(
    module = "QtQuick",
    name = "DragHandler",
    extends = PointerHandler,
    enums = drag_enums
)]
pub struct DragHandler {
    #[ljos(base)]
    pub handler: PointerHandler,
    #[ljos(group)]
    pub x_axis: DragAxis,
    #[ljos(group)]
    pub y_axis: DragAxis,
    /// How far the active drag went. Says so with `translationChanged`.
    #[ljos(readonly)]
    pub translation: Vector2d,
    /// The same, by Qt 6.2's name. Says so with `activeTranslationChanged`.
    #[ljos(readonly)]
    pub active_translation: Vector2d,
    /// All the drags together, limited by the axes when there is no
    /// target.
    #[ljos(notify)]
    pub persistent_translation: Vector2d,
    #[ljos(notify, enumeration = "SnapMode")]
    pub snap_mode: i32,
}

impl Default for DragHandler {
    fn default() -> Self {
        Self {
            handler: PointerHandler::default(),
            x_axis: DragAxis::default(),
            y_axis: DragAxis::default(),
            translation: Vector2d::default(),
            active_translation: Vector2d::default(),
            persistent_translation: Vector2d::default(),
            snap_mode: snap_mode::SNAP_AUTO,
        }
    }
}

#[ljos_impl]
impl DragHandler {
    /// `delta` is what the translation changed by.
    #[ljos(signal, name = "translationChanged")]
    fn translation_changed(delta: Vector2d);
    #[ljos(signal, name = "activeTranslationChanged")]
    fn active_translation_changed();

    #[ljos(on_complete)]
    fn completed(cx: &Cx) -> Result<(), EngineError> {
        handler_completed(cx)
    }
}

/// `WheelHandler`; `Ljos.Ui` has it as `Wheel`. A device's wheel is its
/// crown or encoder.
#[derive(Debug, LjosObject)]
#[ljos(module = "QtQuick", name = "WheelHandler", extends = PointerHandler)]
pub struct WheelHandler {
    #[ljos(base)]
    pub handler: PointerHandler,
    /// What the wheel turned, in degrees times `rotationScale`.
    #[ljos(notify)]
    pub rotation: f64,
    #[ljos(notify)]
    pub rotation_scale: f64,
    #[ljos(notify, enumeration = "Qt.Orientation")]
    pub orientation: i32,
    #[ljos(notify)]
    pub invertible: bool,
    /// In seconds: `active` stays true this long after the last turn.
    #[ljos(notify)]
    pub active_timeout: f64,
    /// Whether an event the handler took stays with it.
    #[ljos(notify)]
    pub blocking: bool,
}

impl Default for WheelHandler {
    fn default() -> Self {
        Self {
            // A wheel is a mouse's, and so is the crown.
            handler: PointerHandler {
                accepted_devices: MOUSE.device,
                ..PointerHandler::default()
            },
            rotation: 0.0,
            rotation_scale: 1.0,
            orientation: VERTICAL,
            invertible: true,
            active_timeout: 0.1,
            blocking: true,
        }
    }
}

#[ljos_impl]
impl WheelHandler {
    /// `wheel(event)`: the handler took the event.
    #[ljos(signal, object = "WheelEvent")]
    fn wheel(event: Option<ObjectId>);

    #[ljos(on_complete)]
    fn completed(cx: &Cx) -> Result<(), EngineError> {
        handler_completed(cx)
    }
}

/// `WheelEvent`: the `event` of `wheel`, made for the length of one
/// signal.
#[derive(Debug, Default, LjosObject)]
#[ljos(module = "QtQuick", name = "WheelEvent", extends = QtObject, uncreatable)]
pub struct WheelEventObject {
    #[ljos(base)]
    pub object: QtObject,
    #[ljos(readonly)]
    pub x: f64,
    #[ljos(readonly)]
    pub y: f64,
    /// In eighths of a degree, whole numbers as Qt's are.
    #[ljos(readonly)]
    pub angle_delta: IntPoint,
    /// A crown scrolls by the notch: none.
    #[ljos(readonly)]
    pub pixel_delta: IntPoint,
    #[ljos(readonly, flags = "Qt.MouseButtons")]
    pub buttons: i32,
    #[ljos(readonly, flags = "Qt.KeyboardModifiers")]
    pub modifiers: i32,
    #[ljos(readonly)]
    pub inverted: bool,
    #[ljos(readonly, enumeration = "Qt.ScrollPhase")]
    pub phase: i32,
    pub accepted: bool,
}

/// `Keys.priority`.
pub mod priority {
    pub const BEFORE_ITEM: i32 = 0;
    pub const AFTER_ITEM: i32 = 1;
}

fn priority_enums() -> crate::EnumTable {
    alloc::vec![(
        "Priority",
        crate::keys(&[
            ("BeforeItem", priority::BEFORE_ITEM),
            ("AfterItem", priority::AFTER_ITEM),
        ]),
    )]
}

/// `Keys`, attached only.
#[derive(Debug, Default, LjosObject)]
#[ljos(
    module = "QtQuick",
    name = "Keys",
    attached = KeysAttached,
    uncreatable,
    enums = priority_enums
)]
pub struct Keys {}

/// What `Keys.` attaches to an item.
#[derive(Debug, LjosObject)]
#[ljos(name = "KeysAttached", enums = priority_enums)]
pub struct KeysAttached {
    #[ljos(notify)]
    pub enabled: bool,
    /// Items that get every key before this item's own handlers.
    #[ljos(notify, list, nulls, holds = "Ljos.Ui.Item")]
    pub forward_to: LjosList,
    /// Held: an item of a device handles no keys of its own, so before and
    /// after it are the same.
    #[ljos(notify, enumeration = "Priority")]
    pub priority: i32,
}

impl Default for KeysAttached {
    fn default() -> Self {
        Self {
            enabled: true,
            forward_to: LjosList::default(),
            priority: priority::BEFORE_ITEM,
        }
    }
}

#[ljos_impl]
impl KeysAttached {
    #[ljos(signal, object = "KeyEvent")]
    fn pressed(event: Option<ObjectId>);
    #[ljos(signal, object = "KeyEvent")]
    fn released(event: Option<ObjectId>);
    #[ljos(signal, name = "escapePressed", object = "KeyEvent")]
    fn escape_pressed(event: Option<ObjectId>);
    #[ljos(signal, name = "tabPressed", object = "KeyEvent")]
    fn tab_pressed(event: Option<ObjectId>);
    #[ljos(signal, name = "backtabPressed", object = "KeyEvent")]
    fn backtab_pressed(event: Option<ObjectId>);
    #[ljos(signal, name = "returnPressed", object = "KeyEvent")]
    fn return_pressed(event: Option<ObjectId>);
    #[ljos(signal, name = "enterPressed", object = "KeyEvent")]
    fn enter_pressed(event: Option<ObjectId>);
    #[ljos(signal, name = "spacePressed", object = "KeyEvent")]
    fn space_pressed(event: Option<ObjectId>);
    #[ljos(signal, name = "leftPressed", object = "KeyEvent")]
    fn left_pressed(event: Option<ObjectId>);
    #[ljos(signal, name = "upPressed", object = "KeyEvent")]
    fn up_pressed(event: Option<ObjectId>);
    #[ljos(signal, name = "rightPressed", object = "KeyEvent")]
    fn right_pressed(event: Option<ObjectId>);
    #[ljos(signal, name = "downPressed", object = "KeyEvent")]
    fn down_pressed(event: Option<ObjectId>);
    #[ljos(signal, name = "backPressed", object = "KeyEvent")]
    fn back_pressed(event: Option<ObjectId>);
    #[ljos(signal, name = "selectPressed", object = "KeyEvent")]
    fn select_pressed(event: Option<ObjectId>);
}

/// `KeyEvent`: one key press or release as a handler sees it, made for the
/// length of one signal.
#[derive(Debug, Default, LjosObject)]
#[ljos(module = "QtQuick", name = "KeyEvent", extends = QtObject, uncreatable)]
pub struct KeyEventObject {
    #[ljos(base)]
    pub object: QtObject,
    #[ljos(readonly)]
    pub key: i32,
    #[ljos(readonly)]
    pub text: alloc::string::String,
    #[ljos(readonly)]
    pub modifiers: i32,
    #[ljos(readonly)]
    pub is_auto_repeat: bool,
    #[ljos(readonly)]
    pub count: i32,
    #[ljos(readonly)]
    pub native_scan_code: i32,
    /// Set by a handler to keep the event from going further.
    pub accepted: bool,
}

/// `Ljos.Ui`'s names for the handlers, and for what they accept.
const GESTURE_RENAMES: &[(&str, &str)] = &[
    ("acceptedButtons", "buttons"),
    ("acceptedModifiers", "modifiers"),
    ("acceptedDevices", "devices"),
    ("acceptedPointerTypes", "pointerTypes"),
];

fn gesture(name: &str, native: &'static MetaObject) -> MetaObject {
    let mut b = MetaBuilder::new(name).module("Ljos.Ui").face(native);
    for (old, new) in GESTURE_RENAMES {
        b = b.rename(old, new);
    }
    b.build()
}

fn tap_face() -> &'static MetaObject {
    static FACE: OnceLock<MetaObject> = OnceLock::new();
    FACE.get_or_init(|| gesture("Tap", TapHandler::static_meta()))
}

fn drag_face() -> &'static MetaObject {
    static FACE: OnceLock<MetaObject> = OnceLock::new();
    FACE.get_or_init(|| gesture("Drag", DragHandler::static_meta()))
}

fn wheel_face() -> &'static MetaObject {
    static FACE: OnceLock<MetaObject> = OnceLock::new();
    FACE.get_or_init(|| gesture("Wheel", WheelHandler::static_meta()))
}

/// Registers the handlers under `QtQuick`'s names and `Ljos.Ui`'s, `Keys`
/// and its events, and the enums of `Ljos.Ui` a device's programs name:
/// `Key` (the keys in [`KEPT_KEYS`]) and `Align`.
pub fn register_input(engine: &Engine) {
    engine.register_module(ljos_engine::module!("QtQuick" 2.0 => [
        TapHandler,
        DragHandler,
        WheelHandler,
        WheelEventObject,
        Keys,
        KeyEventObject
    ]));
    engine.register_module(ljos_engine::module!("Ljos.Ui" 1.0 => [
        Keys,
        KeyEventObject,
        WheelEventObject
    ]));
    for face in [tap_face(), drag_face(), wheel_face()] {
        engine.register_type("Ljos.Ui", Version::new(1, 0), MetaRef::Static(face));
    }
    register_enums(engine);
}

/// `Key` and `Align` as `Ljos.Ui` has them, with the engine's numbers.
/// The engine's table of every enum is made, read and dropped: keeping it,
/// as the desktop does, would hold every key of every enum in the heap.
fn register_enums(engine: &Engine) {
    let table = match ljos_engine::ljos_enums::table() {
        Ok(t) => t,
        Err(err) => {
            engine.log(
                LogLevel::Warning,
                "qml",
                alloc::format!("the enums of Ljos.Ui are refused: {err}"),
            );
            return;
        }
    };
    for e in table
        .iter()
        .filter(|e| e.name == "Key" || e.name == "Align")
    {
        let keys: Vec<(&str, i64)> = e
            .keys
            .iter()
            .filter(|k| e.name != "Key" || KEPT_KEYS.contains(&k.name.as_str()))
            .map(|k| (k.name.as_str(), k.value))
            .collect();
        let meta = MetaBuilder::new(e.type_name())
            .module("Ljos.Ui")
            .uncreatable();
        let meta = if e.flags {
            meta.flags(e.enum_name(), &keys)
        } else {
            meta.enumeration(e.enum_name(), &keys)
        };
        engine.register_type("Ljos.Ui", Version::new(1, 0), meta.build_shared());
    }
}

// ------------------------------------------------------------ state

/// A `Tap` that heard the press.
struct Held {
    h: ObjectId,
    /// The long press's timer, while it may still fire.
    timer: Option<TimerId>,
    /// The press was held long: letting it go is no tap.
    long: bool,
}

/// A `Drag` that holds the pointer.
#[derive(Clone, Copy)]
struct Dragging {
    h: ObjectId,
    /// Where its target was when the drag began, in the target's parent.
    start: Point,
    /// `persistentTranslation` when the drag began.
    base: Vec2,
    /// Added to the drag so the target's centre comes under the pointer.
    snap: Vec2,
}

/// A handler's last tap, for a double tap.
#[derive(Clone, Copy)]
struct LastTap {
    h: ObjectId,
    at: Time,
    pos: Point,
    count: i32,
}

/// What the pointer and the keyboard are doing. Per engine: a device has
/// one pointer and one focus.
#[derive(Default)]
struct State {
    press: Cell<Option<Point>>,
    taps: RefCell<Vec<Held>>,
    drags: RefCell<Vec<ObjectId>>,
    dragging: Cell<Option<Dragging>>,
    last_taps: RefCell<Vec<LastTap>>,
    /// Each active `Wheel` and the timer that ends it, none for a timeout
    /// that never ends.
    wheels: RefCell<Vec<(ObjectId, Option<TimerId>)>>,
    /// Whether a destroyed `Wheel`'s timer is let go when it goes.
    wheels_watched: Cell<bool>,
    focus: Cell<Option<ObjectId>>,
}

fn state(engine: &Engine) -> Rc<State> {
    engine.extension::<State>()
}

// ------------------------------------------------------------ delivery

/// Delivers what the board read to the item tree under `root`. Whether
/// anything took it.
pub fn deliver(engine: &Engine, root: ObjectId, input: Input) -> bool {
    match input {
        Input::Touch(t) => {
            let pos = Point::new(f64::from(t.x), f64::from(t.y));
            match t.phase {
                Phase::Down => press(engine, root, pos),
                Phase::Move => moved(engine, pos),
                Phase::Up => release(engine, pos),
            }
        }
        Input::Button(ButtonEvent::Turn(detents)) => turn(engine, root, detents),
        Input::Button(ButtonEvent::Press(_)) => deliver_key(engine, root, key::ESCAPE, true),
        Input::Button(ButtonEvent::Release(_)) => deliver_key(engine, root, key::ESCAPE, false),
    }
}

/// The map from `item`'s coordinates to the scene's.
pub fn scene_transform(engine: &Engine, item: ObjectId) -> Affine {
    let mut chain = Vec::new();
    let mut cur = Some(item);
    while let Some(o) = cur.filter(|o| is_item(engine, *o))
        && chain.len() < DEPTH
    {
        chain.push(o);
        cur = engine.visual_parent(o);
    }
    chain
        .iter()
        .rev()
        .fold(Affine::IDENTITY, |t, &o| t * own_transform(engine, o))
}

fn own_transform(engine: &Engine, o: ObjectId) -> Affine {
    let [x, y, w, h, rotation, scale, origin] = engine
        .read_numbers(
            o,
            [
                Item::X.index,
                Item::Y.index,
                Item::WIDTH.index,
                Item::HEIGHT.index,
                Item::ROTATION.index,
                Item::SCALE.index,
                Item::TRANSFORM_ORIGIN.index,
            ],
        )
        .unwrap_or_default();
    crate::scene::transform(x, y, w, h, rotation, scale, origin as i32)
}

fn flag(engine: &Engine, obj: ObjectId, p: PropIndex) -> bool {
    engine.read(obj, p).to_boolean()
}

/// Whether `at`, in `item`'s coordinates, is in `item`, as its
/// `containmentMask` says where it has one, or in the `margin`, 0 or more,
/// around its rectangle.
// Qt 6.12.1: the far edge is outside an item and inside a margin, and a
// margin takes in the whole rectangle, whatever the mask.
fn within(engine: &Engine, item: ObjectId, at: Point, margin: f64) -> bool {
    contains(engine, item, at)
        || (margin > 0.0
            && at.x >= -margin
            && at.y >= -margin
            && at.x <= engine.read_number(item, Item::WIDTH.index) + margin
            && at.y <= engine.read_number(item, Item::HEIGHT.index) + margin)
}

fn objects(v: Value) -> Vec<ObjectId> {
    match v {
        Value::List(l) => l.iter().filter_map(Value::as_object).collect(),
        _ => Vec::new(),
    }
}

/// The items under the scene point `pos`, topmost first: shown and
/// enabled, inside their own clip and that of the items they are in, and
/// holding the point themselves (their `containmentMask` says, where they
/// have one).
pub fn items_at(engine: &Engine, root: ObjectId, pos: Point) -> Vec<ObjectId> {
    let mut out = Vec::new();
    let parent = engine
        .visual_parent(root)
        .filter(|p| is_item(engine, *p))
        .map_or(Affine::IDENTITY, |p| scene_transform(engine, p));
    collect(engine, root, parent, pos, 0, &mut out);
    out
}

fn collect(
    engine: &Engine,
    item: ObjectId,
    parent: Affine,
    pos: Point,
    depth: usize,
    out: &mut Vec<ObjectId>,
) {
    if depth >= DEPTH
        || !is_item(engine, item)
        || !flag(engine, item, Item::VISIBLE.index)
        || !flag(engine, item, Item::ENABLED.index)
    {
        return;
    }
    let to_scene = parent * own_transform(engine, item);
    let local = to_scene.inverse() * pos;
    // As on the desktop, an item that clips is cut to its rectangle with
    // what is in it, however far its mask reaches.
    if !in_bounds(engine, item, local) && flag(engine, item, Item::CLIP.index) {
        return;
    }
    // Drawn last is on top: by `z`, then in the order of `children`.
    let mut kids: Vec<(f64, ObjectId)> = objects(engine.read(item, Item::CHILDREN.index))
        .into_iter()
        .map(|k| (engine.read_number(k, Item::Z.index), k))
        .collect();
    kids.sort_by(|a, b| a.0.total_cmp(&b.0));
    for &(_, k) in kids.iter().rev() {
        collect(engine, k, to_scene, pos, depth + 1, out);
    }
    if contains(engine, item, local) {
        out.push(item);
    }
}

/// The handlers of type `T` an item has, in the order it was given them.
/// Whether `h` takes what `source` did: its device and pointer, with no
/// modifiers held, as a device has none.
fn fits(engine: &Engine, h: ObjectId, source: Source) -> bool {
    let read = |p: PropIndex| engine.read_number(h, p) as i32;
    let modifiers = read(PointerHandler::ACCEPTED_MODIFIERS.index);
    read(PointerHandler::ACCEPTED_DEVICES.index) & source.device != 0
        && read(PointerHandler::ACCEPTED_POINTER_TYPES.index) & source.pointer != 0
        && (modifiers == ANY_MODIFIERS || modifiers == 0)
}

fn handlers_of<T: LjosType>(engine: &Engine, item: ObjectId) -> Vec<ObjectId> {
    objects(engine.read(item, Item::RESOURCES.index))
        .into_iter()
        .filter(|h| {
            engine
                .meta_of(*h)
                .is_some_and(|m| m.inherits(T::static_meta()))
                && flag(engine, *h, PointerHandler::ENABLED.index)
        })
        .collect()
}

fn put(engine: &Engine, obj: ObjectId, p: PropIndex, v: Value) -> bool {
    if !engine.is_alive(obj) || engine.read(obj, p).change_equals(&v) {
        return false;
    }
    engine
        .write_internal(obj, p, v, WriteKind::Imperative)
        .is_ok()
}

fn emit(engine: &Engine, obj: ObjectId, name: &str, args: &[Value]) {
    if engine.is_alive(obj)
        && let Err(err) = engine.emit_by_name(obj, name, args)
    {
        engine.log(LogLevel::Warning, "qml", alloc::format!("{name}: {err}"));
    }
}

fn vector(v: Vec2) -> Value {
    Value::Vector2d(Vector2d {
        x: v.x as f32,
        y: v.y as f32,
    })
}

fn read_vector(engine: &Engine, obj: ObjectId, p: PropIndex) -> Vec2 {
    match engine.read(obj, p) {
        Value::Vector2d(v) => Vec2::new(f64::from(v.x), f64::from(v.y)),
        _ => Vec2::ZERO,
    }
}

fn press(engine: &Engine, root: ObjectId, pos: Point) -> bool {
    // A press that began before this one and was never let go ends here.
    cancel(engine);
    let st = state(engine);
    st.press.set(Some(pos));
    let mut any = false;
    for item in items_at(engine, root, pos) {
        for h in handlers_of::<DragHandler>(engine, item) {
            if !fits(engine, h, FINGER) {
                continue;
            }
            st.drags.borrow_mut().push(h);
            any = true;
        }
        for h in handlers_of::<TapHandler>(engine, item) {
            if !fits(engine, h, FINGER) {
                continue;
            }
            let timer = arm_long_press(engine, h);
            st.taps.borrow_mut().push(Held {
                h,
                timer,
                long: false,
            });
            put(engine, h, TapHandler::TIME_HELD.index, Value::Real(0.0));
            put(engine, h, TapHandler::PRESSED.index, Value::Bool(true));
            any = true;
        }
    }
    any
}

fn arm_long_press(engine: &Engine, h: ObjectId) -> Option<TimerId> {
    let seconds = engine.read_number(h, TapHandler::LONG_PRESS_THRESHOLD.index);
    if seconds.is_nan() || seconds <= 0.0 {
        return None;
    }
    // Longer than a `Duration` holds, `Infinity` too: never long.
    let wait = seconds_from_now(seconds)?;
    Some(engine.call_at(engine.now() + wait, move |e| long_press(e, h, seconds)))
}

/// `seconds` a script gave as a wait, or `None` where no wait that long
/// can be armed: a script's number is any double, and a wait past what a
/// `Duration` holds would panic, which a device cannot recover from.
fn seconds_from_now(seconds: f64) -> Option<Duration> {
    Duration::try_from_secs_f64(seconds).ok()
}

fn long_press(engine: &Engine, h: ObjectId, seconds: f64) {
    let st = state(engine);
    let held = {
        let mut taps = st.taps.borrow_mut();
        match taps.iter_mut().find(|t| t.h == h) {
            Some(t) => {
                t.timer = None;
                t.long = true;
                true
            }
            None => false,
        }
    };
    if held && engine.is_alive(h) {
        put(engine, h, TapHandler::TIME_HELD.index, Value::Real(seconds));
        emit(engine, h, "longPressed", &[]);
    }
}

fn policy(engine: &Engine, h: ObjectId) -> i32 {
    engine.read_number(h, TapHandler::GESTURE_POLICY.index) as i32
}

/// Whether `pos`, in the scene, is over the item `h` is declared in. As
/// on the desktop, that is its `parent`, whatever its `target`: a tap with
/// `target: null` still taps over its item, and its `margin` is part of it.
fn over_target(engine: &Engine, h: ObjectId, pos: Point) -> bool {
    engine
        .read(h, PointerHandler::PARENT.index)
        .as_object()
        .or_else(|| engine.owner(h))
        .filter(|t| engine.is_alive(*t) && is_item(engine, *t))
        .is_some_and(|item| {
            // Qt 6.12.1: a margin below 0 takes nothing from where a tap may
            // be let go.
            let margin = engine.read_number(h, PointerHandler::MARGIN.index).max(0.0);
            within(engine, item, local(engine, item, pos), margin)
        })
}

/// A tap lets go of the press once it leaves the item it is in, except a
/// `ReleaseWithinBounds` one, which is told on release.
fn leave_out_of_bounds(engine: &Engine, pos: Point) {
    let st = state(engine);
    let gone: Vec<Held> = {
        let mut taps = st.taps.borrow_mut();
        let (out, kept): (Vec<Held>, Vec<Held>) =
            core::mem::take(&mut *taps).into_iter().partition(|t| {
                engine.is_alive(t.h)
                    && policy(engine, t.h) != gesture_policy::RELEASE_WITHIN_BOUNDS
                    && !over_target(engine, t.h, pos)
            });
        *taps = kept;
        out
    };
    for t in gone {
        let_go(engine, &t);
    }
}

/// The tap `t` let go of the press without tapping.
fn let_go(engine: &Engine, t: &Held) {
    if let Some(timer) = t.timer {
        engine.cancel_call(timer);
    }
    put(engine, t.h, TapHandler::PRESSED.index, Value::Bool(false));
    put(engine, t.h, TapHandler::TIME_HELD.index, Value::Real(-1.0));
}

fn moved(engine: &Engine, pos: Point) -> bool {
    let st = state(engine);
    let Some(press) = st.press.get() else {
        return false;
    };
    let d = pos - press;
    if let Some(drag) = st.dragging.get() {
        drag_move(engine, &drag, press, d);
        return true;
    }
    leave_out_of_bounds(engine, pos);
    let mut handled = false;
    let candidates: Vec<ObjectId> = st.drags.borrow().clone();
    for h in candidates {
        if !engine.is_alive(h) {
            continue;
        }
        let threshold =
            f64::from(engine.read_number(h, PointerHandler::DRAG_THRESHOLD.index) as i32);
        let along = dragged(engine, h, d);
        if along.x.abs() > threshold || along.y.abs() > threshold {
            // The drag takes the pointer: the taps it was pressed with are
            // cancelled.
            cancel_taps(engine);
            activate(engine, h, press, d);
            handled = true;
            break;
        }
    }
    if d.hypot() > DRAG_DISTANCE {
        moved_away(engine);
    }
    handled
}

/// The pointer went further than the drag distance. As on the desktop, a
/// drag is no tap for a handler that only watches the press
/// (`DragThreshold`); one that keeps the press keeps its tap, to be told
/// on release by where it was let go, but its press is no longer long.
fn moved_away(engine: &Engine) {
    let st = state(engine);
    let gone: Vec<Held> = {
        let mut taps = st.taps.borrow_mut();
        let (out, mut kept): (Vec<Held>, Vec<Held>) =
            core::mem::take(&mut *taps).into_iter().partition(|t| {
                !engine.is_alive(t.h) || policy(engine, t.h) == gesture_policy::DRAG_THRESHOLD
            });
        for t in &mut kept {
            if let Some(timer) = t.timer.take() {
                engine.cancel_call(timer);
            }
        }
        *taps = kept;
        out
    };
    for t in gone {
        let_go(engine, &t);
    }
}

fn activate(engine: &Engine, h: ObjectId, press: Point, d: Vec2) {
    let st = state(engine);
    let target = target_of(engine, h);
    let start = target.map_or(Point::ZERO, |t| {
        Point::new(
            engine.read_number(t, Item::X.index),
            engine.read_number(t, Item::Y.index),
        )
    });
    let snap = match target {
        Some(t) if snaps(engine, h, t, press) => {
            let w = engine.read_number(t, Item::WIDTH.index);
            let ht = engine.read_number(t, Item::HEIGHT.index);
            // From the target's centre to the press, in its parent's
            // coordinates, as the drag it is added to is: a scaled or
            // turned target's centre goes under the pointer too.
            let centre = scene_transform(engine, t) * Point::new(w / 2.0, ht / 2.0);
            in_parent(engine, t, centre, press - centre)
        }
        _ => Vec2::ZERO,
    };
    let drag = Dragging {
        h,
        start,
        base: read_vector(engine, h, DragHandler::PERSISTENT_TRANSLATION.index),
        snap,
    };
    st.dragging.set(Some(drag));
    put(engine, h, PointerHandler::ACTIVE.index, Value::Bool(true));
    // The move that took the pointer is the drag's first.
    drag_move(engine, &drag, press, d);
}

fn target_of(engine: &Engine, h: ObjectId) -> Option<ObjectId> {
    engine
        .read(h, PointerHandler::TARGET.index)
        .as_object()
        .filter(|t| engine.is_alive(*t) && is_item(engine, *t))
}

/// `d`, a scene vector from `from`, in the coordinates of `target`'s
/// parent.
fn in_parent(engine: &Engine, target: ObjectId, from: Point, d: Vec2) -> Vec2 {
    match engine.visual_parent(target).filter(|p| is_item(engine, *p)) {
        Some(p) => {
            let to_local = scene_transform(engine, p).inverse();
            to_local * (from + d) - to_local * from
        }
        None => d,
    }
}

/// A member of a grouped property: it follows the group, at its index in
/// the group plus one.
fn member(group: PropIndex, member: PropIndex) -> PropIndex {
    PropIndex(group.0 + 1 + member.0)
}

/// One axis's `enabled`, `minimum` and `maximum`. `group` is the handler's
/// `DragAxis` group.
fn axis(engine: &Engine, h: ObjectId, group: PropIndex) -> (bool, f64, f64) {
    let read = |p: PropIndex| engine.read(h, member(group, p));
    (
        read(DragAxis::ENABLED.index).to_boolean(),
        read(DragAxis::MINIMUM.index).to_number(),
        read(DragAxis::MAXIMUM.index).to_number(),
    )
}

/// `v` within `min` and `max`, or as it is when they are the wrong way
/// round. As in Qt, a NaN maximum is no limit and a NaN minimum makes the
/// outcome NaN, which no target takes.
fn clamp(v: f64, min: f64, max: f64) -> f64 {
    if min > max || v.is_nan() {
        return v;
    }
    let v = if max < v { max } else { v };
    if min < v { v } else { min }
}

/// The drag `d` with what a disabled axis would move taken out.
fn dragged(engine: &Engine, h: ObjectId, d: Vec2) -> Vec2 {
    let on = |group| axis(engine, h, group).0;
    Vec2::new(
        if on(DragHandler::X_AXIS.index) {
            d.x
        } else {
            0.0
        },
        if on(DragHandler::Y_AXIS.index) {
            d.y
        } else {
            0.0
        },
    )
}

/// `pos`, in the scene, in `item`'s coordinates.
fn local(engine: &Engine, item: ObjectId, pos: Point) -> Point {
    scene_transform(engine, item).inverse() * pos
}

/// Whether the target's centre goes under the pointer when the drag
/// begins.
fn snaps(engine: &Engine, h: ObjectId, target: ObjectId, press: Point) -> bool {
    let at = local(engine, target, press);
    let outside = !contains(engine, target, at);
    match engine.read_number(h, DragHandler::SNAP_MODE.index) as i32 {
        snap_mode::SNAP_ALWAYS => true,
        snap_mode::SNAP_IF_PRESSED_OUTSIDE_TARGET => outside,
        snap_mode::SNAP_AUTO => {
            // Only a target inside the handler's item: dragging a separate
            // item by a handle keeps it where it is relative to the handle.
            let item = engine.read(h, PointerHandler::PARENT.index).as_object();
            outside && item.is_some_and(|item| item != target && is_inside(engine, target, item))
        }
        _ => false,
    }
}

fn is_inside(engine: &Engine, obj: ObjectId, ancestor: ObjectId) -> bool {
    let mut cur = engine.visual_parent(obj);
    for _ in 0..DEPTH {
        match cur {
            Some(o) if o == ancestor => return true,
            Some(o) => cur = engine.visual_parent(o),
            None => return false,
        }
    }
    false
}

fn place(engine: &Engine, drag: &Dragging, target: ObjectId, press: Point, d: Vec2) {
    let by = in_parent(engine, target, press, d) + drag.snap;
    let (x_on, x_min, x_max) = axis(engine, drag.h, DragHandler::X_AXIS.index);
    let (y_on, y_min, y_max) = axis(engine, drag.h, DragHandler::Y_AXIS.index);
    let moves = [
        (
            x_on,
            Item::X.index,
            clamp(drag.start.x + by.x, x_min, x_max),
        ),
        (
            y_on,
            Item::Y.index,
            clamp(drag.start.y + by.y, y_min, y_max),
        ),
    ];
    for (_, p, v) in moves.into_iter().filter(|m| m.0) {
        // A NaN limit leaves the target where it is along that axis.
        if !v.is_nan()
            && !engine.read(target, p).change_equals(&Value::Real(v))
            && let Err(err) = engine.write(target, p, Value::Real(v), WriteKind::Imperative)
        {
            engine.log(
                LogLevel::Warning,
                "qml",
                alloc::format!("DragHandler: cannot move the target: {err}"),
            );
        }
    }
}

fn drag_move(engine: &Engine, drag: &Dragging, press: Point, d: Vec2) {
    let h = drag.h;
    if !engine.is_alive(h) {
        state(engine).dragging.set(None);
        return;
    }
    let d = dragged(engine, h, d);
    let (x_on, x_min, x_max) = axis(engine, h, DragHandler::X_AXIS.index);
    let (y_on, y_min, y_max) = axis(engine, h, DragHandler::Y_AXIS.index);
    let target = target_of(engine, h);
    let base = drag.base;
    let moved = match target {
        // The target is what the axes limit; the persistent translation
        // goes as far as the target did.
        Some(t) => {
            let start = drag.start;
            let moved_by = in_parent(engine, t, press, d) + drag.snap;
            Vec2::new(
                clamp(start.x + moved_by.x, x_min, x_max) - start.x,
                clamp(start.y + moved_by.y, y_min, y_max) - start.y,
            ) - drag.snap
                + base
        }
        None => Vec2::new(
            clamp(base.x + d.x, x_min, x_max),
            clamp(base.y + d.y, y_min, y_max),
        ),
    };
    // An axis that is off moves nothing, so what it had stays: its limits
    // are not the place it was in.
    let persistent = Vec2::new(
        if x_on { moved.x } else { base.x },
        if y_on { moved.y } else { base.y },
    );
    put(
        engine,
        h,
        DragHandler::PERSISTENT_TRANSLATION.index,
        vector(persistent),
    );
    let before = read_vector(engine, h, DragHandler::TRANSLATION.index);
    if put(engine, h, DragHandler::ACTIVE_TRANSLATION.index, vector(d)) {
        emit(engine, h, "activeTranslationChanged", &[]);
    }
    if put(engine, h, DragHandler::TRANSLATION.index, vector(d)) {
        emit(engine, h, "translationChanged", &[vector(d - before)]);
    }
    for (group, v) in [
        (DragHandler::X_AXIS.index, d.x),
        (DragHandler::Y_AXIS.index, d.y),
    ] {
        put(
            engine,
            h,
            member(group, DragAxis::ACTIVE_VALUE.index),
            Value::Real(v),
        );
    }
    if let Some(t) = target {
        place(engine, drag, t, press, d);
    }
}

/// The drag ended: it is not active, and its translations read as zero
/// without saying so, as on the desktop.
fn end_drag(engine: &Engine) {
    let st = state(engine);
    let Some(drag) = st.dragging.take() else {
        return;
    };
    let h = drag.h;
    put(engine, h, PointerHandler::ACTIVE.index, Value::Bool(false));
    for p in [
        DragHandler::ACTIVE_TRANSLATION.index,
        DragHandler::TRANSLATION.index,
    ] {
        put(engine, h, p, vector(Vec2::ZERO));
    }
    for group in [DragHandler::X_AXIS.index, DragHandler::Y_AXIS.index] {
        put(
            engine,
            h,
            member(group, DragAxis::ACTIVE_VALUE.index),
            Value::Real(0.0),
        );
    }
}

/// The taps the press reached let go of it without tapping.
fn cancel_taps(engine: &Engine) {
    let taps = core::mem::take(&mut *state(engine).taps.borrow_mut());
    for t in taps {
        let_go(engine, &t);
    }
}

fn cancel(engine: &Engine) {
    cancel_taps(engine);
    end_drag(engine);
    let st = state(engine);
    st.drags.borrow_mut().clear();
    st.press.set(None);
}

fn release(engine: &Engine, pos: Point) -> bool {
    let st = state(engine);
    if st.press.take().is_none() {
        return false;
    }
    let mut handled = st.dragging.get().is_some();
    end_drag(engine);
    st.drags.borrow_mut().clear();
    let taps = core::mem::take(&mut *st.taps.borrow_mut());
    for t in taps {
        handled = true;
        if let Some(timer) = t.timer {
            engine.cancel_call(timer);
        }
        if !engine.is_alive(t.h) {
            continue;
        }
        // Asked here too for every policy: the item may have moved from
        // under a finger that lay still.
        if !t.long && over_target(engine, t.h, pos) {
            tap(engine, t.h, pos);
        }
        put(engine, t.h, TapHandler::PRESSED.index, Value::Bool(false));
        put(engine, t.h, TapHandler::TIME_HELD.index, Value::Real(-1.0));
    }
    handled
}

/// A tap: told while the handler still reads as pressed, as on the
/// desktop.
fn tap(engine: &Engine, h: ObjectId, pos: Point) {
    let now = engine.now();
    let count = {
        let st = state(engine);
        let mut last = st.last_taps.borrow_mut();
        last.retain(|l| engine.is_alive(l.h));
        let count = match last.iter().find(|l| l.h == h) {
            Some(l)
                if now.saturating_since(l.at) <= DOUBLE_TAP_INTERVAL
                    && (pos - l.pos).hypot() <= DRAG_DISTANCE =>
            {
                l.count + 1
            }
            _ => 1,
        };
        last.retain(|l| l.h != h);
        if last.len() >= REMEMBERED_TAPS {
            last.remove(0);
        }
        last.push(LastTap {
            h,
            at: now,
            pos,
            count,
        });
        count
    };
    put(engine, h, TapHandler::TAP_COUNT.index, Value::Int(count));
    let args = [Value::Null, Value::Int(LEFT_BUTTON)];
    emit(engine, h, "tapped", &args);
    match count {
        1 => emit(engine, h, "singleTapped", &args),
        2 => emit(engine, h, "doubleTapped", &args),
        _ => {}
    }
}

/// The crown turned `detents`, clockwise positive: a wheel turned over the
/// middle of the screen, as a desktop's wheel turned down for clockwise.
fn turn(engine: &Engine, root: ObjectId, detents: i16) -> bool {
    if detents == 0 {
        return false;
    }
    let w = engine.read_number(root, Item::WIDTH.index);
    let h = engine.read_number(root, Item::HEIGHT.index);
    let centre = scene_transform(engine, root) * Point::new(w / 2.0, h / 2.0);
    let angle = IntPoint {
        x: 0,
        y: -i32::from(detents) * NOTCH,
    };
    let mut used = false;
    for item in items_at(engine, root, centre) {
        let local = scene_transform(engine, item).inverse() * centre;
        let mut kept = false;
        // As on the desktop: the last declared first, and every one that
        // takes the turn hears it; `blocking` stops only the items beneath.
        for handler in handlers_of::<WheelHandler>(engine, item).into_iter().rev() {
            if !engine.is_alive(handler) || !takes_turn(engine, handler, angle) {
                continue;
            }
            wheel(engine, handler, local, angle);
            used = true;
            kept |= engine.is_alive(handler) && flag(engine, handler, WheelHandler::BLOCKING.index);
        }
        if kept {
            return true;
        }
    }
    used
}

/// How far `angle` turns the way `h` adds up.
fn along(engine: &Engine, h: ObjectId, angle: IntPoint) -> i32 {
    if engine.read_number(h, WheelHandler::ORIENTATION.index) as i32 == VERTICAL {
        angle.y
    } else {
        angle.x
    }
}

/// Whether `h` takes the crown's turn, as the desktop's handler takes a
/// mouse's wheel: it is enabled (asked again here, as a sibling heard
/// first may have turned it off), it takes a mouse, and the turn goes its
/// way, or it is active and takes any turn.
fn takes_turn(engine: &Engine, h: ObjectId, angle: IntPoint) -> bool {
    flag(engine, h, PointerHandler::ENABLED.index)
        && fits(engine, h, MOUSE)
        && (along(engine, h, angle) != 0 || flag(engine, h, PointerHandler::ACTIVE.index))
}

fn wheel(engine: &Engine, h: ObjectId, local: Point, angle: IntPoint) {
    let scale = engine.read_number(h, WheelHandler::ROTATION_SCALE.index);
    let along = along(engine, h, angle);
    let rotation = engine.read_number(h, WheelHandler::ROTATION.index);
    put(
        engine,
        h,
        WheelHandler::ROTATION.index,
        Value::Real(rotation + f64::from(along) / 8.0 * scale),
    );
    stay_active(engine, h);
    let native = WheelEventObject {
        object: QtObject::default(),
        x: local.x,
        y: local.y,
        angle_delta: angle,
        pixel_delta: IntPoint::default(),
        buttons: 0,
        modifiers: 0,
        inverted: false,
        phase: 0,
        accepted: true,
    };
    let Ok(event) = engine.create_native_incomplete(native, Some(h)) else {
        return;
    };
    emit(engine, h, "wheel", &[Value::Object(event)]);
    if engine.is_alive(event) {
        engine.destroy_now(event);
    }
}

/// `active` from this turn until the crown has been still for
/// `activeTimeout`: one timer for each handler, moved on by every turn it
/// takes, as the desktop keeps one for each.
fn stay_active(engine: &Engine, h: ObjectId) {
    let st = state(engine);
    if !st.wheels_watched.replace(true) {
        // A handler destroyed while active must not leave its timer to
        // wake the device.
        engine.on_destroyed(|e, gone| {
            let timers: Vec<TimerId> = {
                let st = state(e);
                let mut wheels = st.wheels.borrow_mut();
                let mut timers = Vec::new();
                wheels.retain(|&(o, t)| {
                    let keep = !gone.contains(&o);
                    if !keep {
                        timers.extend(t);
                    }
                    keep
                });
                timers
            };
            for t in timers {
                e.cancel_call(t);
            }
        });
    }
    let (dead, earlier) = {
        let mut wheels = st.wheels.borrow_mut();
        let mut dead = Vec::new();
        wheels.retain(|&(o, t)| {
            let alive = engine.is_alive(o);
            if !alive {
                dead.extend(t);
            }
            alive
        });
        let earlier = wheels
            .iter()
            .position(|(o, _)| *o == h)
            .map(|at| wheels.remove(at));
        (dead, earlier)
    };
    for t in dead {
        engine.cancel_call(t);
    }
    if let Some((_, Some(timer))) = earlier {
        engine.cancel_call(timer);
    }
    put(engine, h, PointerHandler::ACTIVE.index, Value::Bool(true));
    let seconds = engine
        .read_number(h, WheelHandler::ACTIVE_TIMEOUT.index)
        .max(0.0);
    // A timeout past what can be armed never ends.
    let timer = seconds_from_now(seconds).map(|wait| {
        engine.call_at(engine.now() + wait, move |e| {
            state(e).wheels.borrow_mut().retain(|(o, _)| *o != h);
            put(e, h, PointerHandler::ACTIVE.index, Value::Bool(false));
        })
    });
    st.wheels.borrow_mut().push((h, timer));
}

// ------------------------------------------------------------ keys and focus

/// Whether `item` and every item it is in are visible.
fn shown(engine: &Engine, item: ObjectId) -> bool {
    let mut cur = Some(item);
    for _ in 0..DEPTH {
        let Some(o) = cur.filter(|o| is_item(engine, *o)) else {
            return true;
        };
        if !flag(engine, o, Item::VISIBLE.index) {
            return false;
        }
        cur = engine.visual_parent(o);
    }
    true
}

/// The item with the active focus: the one last given `focus` that is
/// shown, found again when the one before lost it.
pub fn active_focus_item(engine: &Engine, root: ObjectId) -> Option<ObjectId> {
    let st = state(engine);
    if let Some(f) = st.focus.get()
        && engine.is_alive(f)
        && flag(engine, f, Item::FOCUS.index)
        && shown(engine, f)
    {
        return Some(f);
    }
    let mut found = None;
    find_focus(engine, root, 0, &mut found);
    set_active_focus(engine, found);
    found
}

/// The last item in tree order that asks for the focus, as the last
/// `focus: true` a file declares wins.
fn find_focus(engine: &Engine, item: ObjectId, depth: usize, found: &mut Option<ObjectId>) {
    if depth >= DEPTH || !is_item(engine, item) || !flag(engine, item, Item::VISIBLE.index) {
        return;
    }
    if flag(engine, item, Item::FOCUS.index) {
        *found = Some(item);
    }
    for k in objects(engine.read(item, Item::CHILDREN.index)) {
        find_focus(engine, k, depth + 1, found);
    }
}

fn set_active_focus(engine: &Engine, item: Option<ObjectId>) {
    let st = state(engine);
    let old = st.focus.replace(item);
    if old == item {
        if let Some(i) = item {
            put(engine, i, Item::ACTIVE_FOCUS.index, Value::Bool(true));
        }
        return;
    }
    if let Some(o) = old.filter(|o| engine.is_alive(*o)) {
        put(engine, o, Item::ACTIVE_FOCUS.index, Value::Bool(false));
    }
    if let Some(i) = item {
        put(engine, i, Item::ACTIVE_FOCUS.index, Value::Bool(true));
    }
}

/// `focus` was written (its change hook). As on the desktop, an item that
/// asks for the focus once it is made takes it from the one that had it,
/// and one that gives it up loses the active focus. A file's own
/// `focus: true` is found when a key first asks ([`active_focus_item`]).
pub(crate) fn focus_written(cx: &Cx<'_>, _: PropIndex) {
    let (engine, obj) = (cx.engine, cx.this);
    if !crate::item::initialised(engine, obj) {
        return;
    }
    let held = state(engine).focus.get() == Some(obj);
    match (flag(engine, obj, Item::FOCUS.index), held) {
        (true, false) => focus(engine, obj),
        (false, true) => set_active_focus(engine, None),
        _ => {}
    }
}

/// Gives `item` the focus, as `forceActiveFocus()` does: it asks for it
/// and has it.
pub fn focus(engine: &Engine, item: ObjectId) {
    match state(engine).focus.get().filter(|o| engine.is_alive(*o)) {
        Some(old) if old != item => {
            put(engine, old, Item::FOCUS.index, Value::Bool(false));
        }
        Some(_) => {}
        // Nothing looked for the focus yet: the item a file gave it to,
        // still to be found, gives it up all the same.
        None => drop_focus(engine, top_item(engine, item), item, 0),
    }
    put(engine, item, Item::FOCUS.index, Value::Bool(true));
    set_active_focus(engine, Some(item));
}

/// The outermost item `item` is in.
fn top_item(engine: &Engine, item: ObjectId) -> ObjectId {
    let mut top = item;
    for _ in 0..DEPTH {
        match engine.visual_parent(top).filter(|p| is_item(engine, *p)) {
            Some(p) => top = p,
            None => break,
        }
    }
    top
}

/// Takes `focus` from every item under `item`, but `keep`.
fn drop_focus(engine: &Engine, item: ObjectId, keep: ObjectId, depth: usize) {
    if depth >= DEPTH || !is_item(engine, item) {
        return;
    }
    if item != keep && flag(engine, item, Item::FOCUS.index) {
        put(engine, item, Item::FOCUS.index, Value::Bool(false));
    }
    for k in objects(engine.read(item, Item::CHILDREN.index)) {
        drop_focus(engine, k, keep, depth + 1);
    }
}

/// Delivers a key to the item with the active focus (or `root` when none
/// has it), then to the items it is in until one accepts it. Whether one
/// did.
pub fn deliver_key(engine: &Engine, root: ObjectId, key: i32, pressed: bool) -> bool {
    let from = active_focus_item(engine, root).unwrap_or(root);
    let mut cur = Some(from);
    for _ in 0..DEPTH {
        let Some(item) = cur.filter(|o| engine.is_alive(*o) && is_item(engine, *o)) else {
            break;
        };
        // Read first: a handler may move the item.
        let parent = engine.visual_parent(item);
        // Within one item's turn each item hears the key once, however many
        // `forwardTo` lists name it: the depth alone would let lists that
        // name each other call 8⁸ handlers for one key. An item reached
        // again by a shorter route passes it on from there, as that route
        // alone would, but does not hear it again.
        if item_key(engine, item, key, pressed, 0, &mut Vec::new()) {
            return true;
        }
        cur = parent;
    }
    false
}

fn keys_of(engine: &Engine, item: ObjectId) -> Option<ObjectId> {
    engine
        .existing_attached_object(item, &MetaRef::Static(Keys::static_meta()))
        .filter(|a| flag(engine, *a, KeysAttached::ENABLED.index))
}

/// How deep `Keys.forwardTo` is followed.
const FORWARD_DEPTH: usize = 8;

fn item_key(
    engine: &Engine,
    item: ObjectId,
    key: i32,
    pressed: bool,
    depth: usize,
    seen: &mut Vec<(ObjectId, usize)>,
) -> bool {
    let heard = match seen.iter_mut().find(|(o, _)| *o == item) {
        Some((_, at)) if *at <= depth => return false,
        Some((_, at)) => {
            *at = depth;
            true
        }
        None => {
            seen.push((item, depth));
            false
        }
    };
    let Some(att) = keys_of(engine, item) else {
        return false;
    };
    if depth < FORWARD_DEPTH {
        for t in objects(engine.read(att, KeysAttached::FORWARD_TO.index)) {
            if engine.is_alive(t)
                && is_item(engine, t)
                && item_key(engine, t, key, pressed, depth + 1, seen)
            {
                return true;
            }
        }
    }
    if heard || !engine.is_alive(att) {
        return false;
    }
    if !pressed {
        return key_signal(engine, att, "released", key, false);
    }
    // A handler for the one key has taken the press by being there; it
    // passes the press on by saying so.
    if let Some(&(_, name)) = KEY_SIGNALS.iter().find(|(k, _)| *k == key)
        && let Ok(signal) = engine.signal_index(att, name)
        && engine.signal_connected(att, signal)
        && key_signal(engine, att, name, key, true)
    {
        return true;
    }
    engine.is_alive(att) && key_signal(engine, att, "pressed", key, false)
}

fn key_signal(engine: &Engine, att: ObjectId, name: &str, key: i32, accepted: bool) -> bool {
    let native = KeyEventObject {
        key,
        count: 1,
        accepted,
        ..KeyEventObject::default()
    };
    let Ok(event) = engine.create_native_incomplete(native, Some(att)) else {
        return accepted;
    };
    emit(engine, att, name, &[Value::Object(event)]);
    // A handler may have destroyed the item, and the event with it.
    if !engine.is_alive(event) {
        return false;
    }
    let accepted = engine
        .read(event, KeyEventObject::ACCEPTED.index)
        .to_boolean();
    engine.destroy_now(event);
    accepted
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_keys_here_have_the_desktops_numbers() {
        let table = ljos_engine::ljos_enums::table().expect("the table");
        let keys = table.iter().find(|e| e.name == "Key").expect("Key");
        for (name, value) in [
            ("Escape", key::ESCAPE),
            ("Tab", key::TAB),
            ("Backtab", key::BACKTAB),
            ("Backspace", key::BACKSPACE),
            ("Return", key::RETURN),
            ("Enter", key::ENTER),
            ("Home", key::HOME),
            ("End", key::END),
            ("Left", key::LEFT),
            ("Up", key::UP),
            ("Right", key::RIGHT),
            ("Down", key::DOWN),
            ("PageUp", key::PAGE_UP),
            ("PageDown", key::PAGE_DOWN),
            ("Menu", key::MENU),
            ("Back", key::BACK),
            ("Select", key::SELECT),
            ("Space", key::SPACE),
        ] {
            let k = keys.keys.iter().find(|k| k.name == name).expect(name);
            assert_eq!(k.value, i64::from(value), "{name}");
        }
        for name in KEPT_KEYS {
            assert!(keys.keys.iter().any(|k| k.name == *name), "{name}");
        }
    }
}
