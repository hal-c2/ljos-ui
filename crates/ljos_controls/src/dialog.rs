//! `Dialog` and `DialogButtonBox` (QtQuick.Templates).
//!
//! A dialog is a popup with a title above its content and a row of
//! buttons below it, and it closes with a result. The row is a
//! `DialogButtonBox`, a `Container` of buttons: each has a role, which says where
//! in the row the platform puts the button and what a click on it means.
//!
//! Documentation: doc.qt.io/qt-6/qml-qtquick-controls-dialog.html and
//! doc.qt.io/qt-6/qml-qtquick-controls-dialogbuttonbox.html. The order
//! of the roles on each platform, the sizes and the order of the signals
//! were read off a running `qml6` (Qt 6.11.2); `features/controls/
//! dialog.feature` and `dialog-button-box.feature` pin them.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

use ljos_engine::{
    Atom, ConnectionId, Cx, Engine, EngineError, LjosObject, LjosType, MetaRef, ObjectId,
    OverrideContent, OverrideId, PropIndex, QtObject, RestoreMode, Value, WriteKind, ljos_impl,
};
use ljos_quick::{Item, ItemView, follows_implicit_size};

use crate::button::{AbstractButton, Button};
use crate::container::{self, Change, Container};
use crate::containers::Page;
use crate::control::Control;
use crate::popup::{self, Popup};
use crate::taking;
use crate::util::{check, emit, is_a, num, object, set_computed};

/// `DialogButtonBox.ButtonRole`.
pub(crate) mod role {
    pub const INVALID: i32 = -1;
    pub const ACCEPT: i32 = 0;
    pub const REJECT: i32 = 1;
    pub const DESTRUCTIVE: i32 = 2;
    pub const ACTION: i32 = 3;
    pub const HELP: i32 = 4;
    pub const YES: i32 = 5;
    pub const NO: i32 = 6;
    pub const RESET: i32 = 7;
    pub const APPLY: i32 = 8;
}

/// `DialogButtonBox.ButtonLayout`.
mod layout {
    pub const WIN: i32 = 0;
    pub const MAC: i32 = 1;
    pub const KDE: i32 = 2;
    pub const GNOME: i32 = 3;
    pub const ANDROID: i32 = 4;
}

/// The standard buttons: flag, the name of the flag, the text and the
/// role, in the order a box makes them.
const STANDARD: [(i32, &str, &str, i32); 18] = [
    (0x0000_0400, "Ok", "OK", role::ACCEPT),
    (0x0000_0800, "Save", "Save", role::ACCEPT),
    (0x0000_1000, "SaveAll", "Save All", role::ACCEPT),
    (0x0000_2000, "Open", "Open", role::ACCEPT),
    (0x0000_4000, "Yes", "Yes", role::YES),
    (0x0000_8000, "YesToAll", "Yes to All", role::YES),
    (0x0001_0000, "No", "No", role::NO),
    (0x0002_0000, "NoToAll", "No to All", role::NO),
    (0x0004_0000, "Abort", "Abort", role::REJECT),
    (0x0008_0000, "Retry", "Retry", role::ACCEPT),
    (0x0010_0000, "Ignore", "Ignore", role::ACCEPT),
    (0x0020_0000, "Close", "Close", role::REJECT),
    (0x0040_0000, "Cancel", "Cancel", role::REJECT),
    (
        0x0080_0000,
        "Discard",
        "Close without Saving",
        role::DESTRUCTIVE,
    ),
    (0x0100_0000, "Help", "Help", role::HELP),
    (0x0200_0000, "Apply", "Apply", role::APPLY),
    (0x0400_0000, "Reset", "Reset", role::RESET),
    (
        0x0800_0000,
        "RestoreDefaults",
        "Restore Defaults",
        role::RESET,
    ),
];

/// The context Qt's own catalogues have the texts of the standard
/// buttons in, so that a Qt translation of them is found.
const TEXT_CONTEXT: &str = "QPlatformTheme";

fn standard_button_enum() -> (&'static str, Vec<(&'static str, i64)>) {
    let mut keys = vec![("NoButton", 0)];
    keys.extend(
        STANDARD
            .iter()
            .map(|(flag, name, ..)| (*name, i64::from(*flag))),
    );
    ("StandardButton", keys)
}

fn box_enums() -> Vec<(&'static str, Vec<(&'static str, i64)>)> {
    vec![
        ("Position", vec![("Header", 0), ("Footer", 1)]),
        (
            "ButtonLayout",
            vec![
                ("WinLayout", i64::from(layout::WIN)),
                ("MacLayout", i64::from(layout::MAC)),
                ("KdeLayout", i64::from(layout::KDE)),
                ("GnomeLayout", i64::from(layout::GNOME)),
                ("AndroidLayout", i64::from(layout::ANDROID)),
            ],
        ),
        (
            "ButtonRole",
            vec![
                ("InvalidRole", i64::from(role::INVALID)),
                ("AcceptRole", i64::from(role::ACCEPT)),
                ("RejectRole", i64::from(role::REJECT)),
                ("DestructiveRole", i64::from(role::DESTRUCTIVE)),
                ("ActionRole", i64::from(role::ACTION)),
                ("HelpRole", i64::from(role::HELP)),
                ("YesRole", i64::from(role::YES)),
                ("NoRole", i64::from(role::NO)),
                ("ResetRole", i64::from(role::RESET)),
                ("ApplyRole", i64::from(role::APPLY)),
            ],
        ),
        standard_button_enum(),
    ]
}

fn dialog_enums() -> Vec<(&'static str, Vec<(&'static str, i64)>)> {
    vec![
        ("StandardCode", vec![("Rejected", 0), ("Accepted", 1)]),
        standard_button_enum(),
    ]
}

/// The order of the roles in a row, by `ButtonLayout`. A button whose
/// role is none of them comes last.
fn role_order(button_layout: i32) -> [i32; 9] {
    use role::{ACCEPT, ACTION, APPLY, DESTRUCTIVE, HELP, NO, REJECT, RESET, YES};
    match button_layout {
        layout::WIN => [
            RESET,
            YES,
            ACCEPT,
            DESTRUCTIVE,
            NO,
            ACTION,
            REJECT,
            APPLY,
            HELP,
        ],
        layout::MAC => [
            HELP,
            RESET,
            APPLY,
            ACTION,
            DESTRUCTIVE,
            REJECT,
            ACCEPT,
            NO,
            YES,
        ],
        layout::KDE => [
            HELP,
            RESET,
            YES,
            NO,
            ACTION,
            ACCEPT,
            APPLY,
            DESTRUCTIVE,
            REJECT,
        ],
        layout::ANDROID => [
            HELP,
            RESET,
            APPLY,
            ACTION,
            REJECT,
            NO,
            DESTRUCTIVE,
            ACCEPT,
            YES,
        ],
        _ => [
            HELP,
            RESET,
            ACTION,
            APPLY,
            DESTRUCTIVE,
            REJECT,
            ACCEPT,
            NO,
            YES,
        ],
    }
}

fn rank(button_layout: i32, role: i32) -> usize {
    let order = role_order(button_layout);
    order.iter().position(|r| *r == role).unwrap_or(order.len())
}

/// The order the platform the program was built for puts buttons in.
/// Qt asks the desktop's theme at run time; every Linux desktop the
/// oracle has run on answered GNOME's, and so does this.
fn platform_layout() -> i32 {
    if cfg!(target_os = "windows") {
        layout::WIN
    } else if cfg!(any(target_os = "macos", target_os = "ios")) {
        layout::MAC
    } else if cfg!(target_os = "android") {
        layout::ANDROID
    } else {
        layout::GNOME
    }
}

// ------------------------------------------------------- DialogButtonBox

/// What a box put on a button of it.
#[derive(Clone, Copy, Debug)]
struct Member {
    /// The box listens to the button's `clicked`.
    clicked: ConnectionId,
    /// Where the box holds the button's position, x and y. A view in the
    /// content item places the buttons itself.
    at: Option<(OverrideId, OverrideId)>,
    /// And its size, along each axis its author did not give.
    width: Option<OverrideId>,
    height: Option<OverrideId>,
    /// The flag of the standard button this is, 0 for one the author made.
    standard: i32,
}

/// What a box remembers that QML does not see, beside what its container
/// does.
#[derive(Debug, Default)]
pub(crate) struct BoxState {
    members: RefCell<HashMap<ObjectId, Member>>,
    /// The box is making a standard button, which it puts in itself.
    making: Cell<bool>,
}

/// `DialogButtonBox`.
#[derive(Debug, LjosObject)]
#[ljos(
    module = "QtQuick.Templates",
    name = "DialogButtonBox",
    extends = Container,
    default = "contentData",
    enums = box_enums,
    attached = DialogButtonBoxAttached
)]
pub struct DialogButtonBox {
    #[ljos(base)]
    pub container: Container,
    /// `Qt.Alignment` flags: where the buttons are in a box that is
    /// larger than they need. 0 lets them share the whole width.
    #[ljos(notify, flags = "Qt.Alignment")]
    pub alignment: i32,
    #[ljos(notify, enumeration = "ButtonLayout")]
    pub button_layout: i32,
    /// What a standard button is made from.
    #[ljos(notify, object = "Component")]
    pub delegate: Option<ObjectId>,
    /// Whether the box is the header or the footer of what it is in, for
    /// a style that draws the two differently.
    #[ljos(notify, enumeration = "Position")]
    pub position: i32,
    #[ljos(notify, flags = "StandardButton")]
    pub standard_buttons: i32,
    #[ljos(skip)]
    pub(crate) state: Rc<BoxState>,
}

impl Default for DialogButtonBox {
    fn default() -> Self {
        Self {
            container: Container::default(),
            alignment: 0,
            button_layout: platform_layout(),
            delegate: None,
            position: 1,
            standard_buttons: 0,
            state: Rc::default(),
        }
    }
}

/// What `DialogButtonBox.buttonRole: …` attaches to a button.
#[derive(Debug, LjosObject)]
#[ljos(name = "DialogButtonBoxAttached", enums = box_enums)]
pub struct DialogButtonBoxAttached {
    #[ljos(base)]
    pub object: QtObject,
    /// The box the button is in.
    #[ljos(notify, readonly, object = "DialogButtonBox")]
    pub button_box: Option<ObjectId>,
    #[ljos(notify, enumeration = "ButtonRole")]
    pub button_role: i32,
}

impl Default for DialogButtonBoxAttached {
    fn default() -> Self {
        Self {
            object: QtObject::default(),
            button_box: None,
            button_role: role::INVALID,
        }
    }
}

#[ljos_impl]
impl DialogButtonBox {
    /// A button of the box was clicked.
    #[ljos(signal, object = "AbstractButton")]
    fn clicked(button: Option<ObjectId>);
    /// A button that accepts (`AcceptRole`, `YesRole`) was clicked.
    #[ljos(signal)]
    fn accepted();
    #[ljos(signal)]
    fn rejected();
    #[ljos(signal)]
    fn applied();
    #[ljos(signal)]
    fn discarded();
    #[ljos(signal, name = "helpRequested")]
    fn help_requested();
    #[ljos(signal)]
    fn reset();

    /// The button the box made for a standard button flag.
    #[ljos(invokable, reads_only, name = "standardButton")]
    fn standard_button(cx: &Cx, button: Value) -> Value {
        standard_button(cx.engine, cx.this, button.to_number() as i32)
            .map_or(Value::Null, Value::Object)
    }

    #[ljos(on_complete)]
    fn completed(cx: &Cx) -> Result<(), EngineError> {
        init_box(cx.engine, cx.this)
    }
}

fn box_state(engine: &Engine, bx: ObjectId) -> Option<Rc<BoxState>> {
    engine
        .with::<DialogButtonBox, _>(bx, |b| b.state.clone())
        .ok()
}

/// Whether the container is a button box.
pub(crate) fn is_box(engine: &Engine, me: ObjectId) -> bool {
    is_a::<DialogButtonBox>(engine, me)
}

/// Whether the container is a box that is making a standard button.
pub(crate) fn is_making(engine: &Engine, me: ObjectId) -> bool {
    box_state(engine, me).is_some_and(|st| st.making.get())
}

fn attacher() -> MetaRef {
    MetaRef::Static(DialogButtonBox::static_meta())
}

fn role_of(engine: &Engine, button: ObjectId) -> i32 {
    engine
        .existing_attached_object(button, &attacher())
        .map_or(role::INVALID, |att| {
            engine
                .untrack(|| engine.read(att, DialogButtonBoxAttached::BUTTON_ROLE.index))
                .to_number() as i32
        })
}

fn set_box(engine: &Engine, button: ObjectId, bx: Option<ObjectId>) -> Result<(), EngineError> {
    let att = engine.attached_object(button, &attacher())?;
    set_computed(
        engine,
        att,
        DialogButtonBoxAttached::BUTTON_BOX.index,
        bx.map_or(Value::Null, Value::Object),
    )
}

/// What a box does beyond what its container has done by now.
fn init_box(e: &Engine, bx: ObjectId) -> Result<(), EngineError> {
    e.watch(bx, DialogButtonBox::BUTTON_LAYOUT.index, move |e, _| {
        check(e, "buttonLayout", container::changed(e, bx, Change::Sorted));
    })?;
    for prop in [
        DialogButtonBox::STANDARD_BUTTONS.index,
        DialogButtonBox::DELEGATE.index,
    ] {
        e.watch(bx, prop, move |e, _| {
            let made = make_standard(e, bx).and_then(|()| container::changed(e, bx, Change::Added));
            check(e, "standardButtons", made);
        })?;
    }
    e.effect_in(bx, move |e| {
        let Some(m) = measure(e, bx) else {
            return;
        };
        e.untrack(|| check(e, "buttons", place(e, bx, &m)));
    })?;
    Ok(())
}

/// A button that becomes a child of the box is one of its buttons, once
/// it has its role and its size; anything else is only a child (measured
/// on Qt 6.12.1).
pub(crate) fn take_child(e: &Engine, bx: ObjectId, button: ObjectId) {
    if is_making(e, bx) || !is_a::<AbstractButton>(e, button) {
        return;
    }
    taking::when_complete(e, button, move |e| {
        // What it was made with may have put it elsewhere.
        if e.is_alive(bx) && e.untrack(|| e.visual_parent(button)) == Some(bx) {
            let taken = container::insert(e, bx, Some(button), None);
            check(e, "DialogButtonBox", taken);
        }
    });
}

/// Whether a view in the box's content item places the buttons.
fn view_places(e: &Engine, bx: ObjectId) -> bool {
    e.untrack(|| object(e, bx, Control::CONTENT_ITEM.index))
        .is_some_and(|ci| is_a::<ItemView>(e, ci))
}

/// Puts a layer of the box's own over a property of a button, with the
/// value it has.
fn hold(e: &Engine, button: ObjectId, prop: PropIndex) -> Result<OverrideId, EngineError> {
    let now = e.untrack(|| e.read(button, prop));
    e.push_override(button, prop, OverrideContent::Value(now))
}

fn hold_place(e: &Engine, button: ObjectId) -> Result<(OverrideId, OverrideId), EngineError> {
    Ok((
        hold(e, button, Item::X.index)?,
        hold(e, button, Item::Y.index)?,
    ))
}

fn let_go(e: &Engine, button: ObjectId, prop: PropIndex, layer: Option<OverrideId>) {
    if let Some(layer) = layer {
        let _ = e.remove_override(button, prop, layer, RestoreMode::BindingOrValue);
    }
}

/// The container `bx` takes `button` in. One that is no button box does
/// nothing more with it.
pub(crate) fn join(e: &Engine, bx: ObjectId, button: ObjectId) -> Result<(), EngineError> {
    let Some(st) = box_state(e, bx) else {
        return Ok(());
    };
    if st.members.borrow().contains_key(&button) {
        return Ok(());
    }
    // A size the author gave the button is the button's.
    let (own_width, own_height) = e.untrack(|| {
        (
            !follows_implicit_size(e, button, true),
            !follows_implicit_size(e, button, false),
        )
    });
    let member = Member {
        clicked: e.connect_by_name(button, "clicked", move |e, _| clicked(e, bx, button))?,
        at: (!view_places(e, bx))
            .then(|| hold_place(e, button))
            .transpose()?,
        width: (!own_width)
            .then(|| hold(e, button, Item::WIDTH.index))
            .transpose()?,
        height: (!own_height)
            .then(|| hold(e, button, Item::HEIGHT.index))
            .transpose()?,
        standard: 0,
    };
    st.members.borrow_mut().insert(button, member);
    set_box(e, button, Some(bx))
}

/// `button` left the container `bx`: it keeps what it was given, and tells
/// the box nothing more.
pub(crate) fn left(e: &Engine, bx: ObjectId, button: ObjectId) -> Result<(), EngineError> {
    let member = box_state(e, bx).and_then(|st| st.members.borrow_mut().remove(&button));
    let Some(member) = member else {
        return Ok(());
    };
    e.disconnect(member.clicked);
    if !e.is_alive(button) {
        return Ok(());
    }
    let_go(e, button, Item::X.index, member.at.map(|at| at.0));
    let_go(e, button, Item::Y.index, member.at.map(|at| at.1));
    let_go(e, button, Item::WIDTH.index, member.width);
    let_go(e, button, Item::HEIGHT.index, member.height);
    set_box(e, button, None)
}

/// The box has another content item: a view in it places the buttons, and
/// in any other the box does.
pub(crate) fn rehomed(e: &Engine, bx: ObjectId) -> Result<(), EngineError> {
    let Some(st) = box_state(e, bx) else {
        return Ok(());
    };
    let viewed = view_places(e, bx);
    let turned: Vec<(ObjectId, Option<(OverrideId, OverrideId)>)> = st
        .members
        .borrow()
        .iter()
        .filter(|(button, m)| m.at.is_some() == viewed && e.is_alive(**button))
        .map(|(button, m)| (*button, m.at))
        .collect();
    if turned.is_empty() {
        return Ok(());
    }
    for (button, held) in turned {
        let at = match held {
            Some((x, y)) => {
                let_go(e, button, Item::X.index, Some(x));
                let_go(e, button, Item::Y.index, Some(y));
                None
            }
            None => Some(hold_place(e, button)?),
        };
        if let Some(m) = st.members.borrow_mut().get_mut(&button) {
            m.at = at;
        }
    }
    e.untrack(|| measure(e, bx).map_or(Ok(()), |m| place(e, bx, &m)))
}

/// The buttons of a box in the order of the platform: by role, and among
/// the buttons of one role as they stand. A role that changes later moves
/// nothing until a button comes or goes, as in Qt. None for a container
/// that is no box.
pub(crate) fn in_order(e: &Engine, bx: ObjectId) -> Option<Vec<ObjectId>> {
    if !is_box(e, bx) {
        return None;
    }
    let button_layout = e
        .untrack(|| e.read(bx, DialogButtonBox::BUTTON_LAYOUT.index))
        .to_number() as i32;
    let mut row = container::items(e, bx);
    row.sort_by_cached_key(|b| rank(button_layout, role_of(e, *b)));
    Some(row)
}

/// What the buttons of a box ask for together along one axis (tracked).
/// None for a container that is no box.
pub(crate) fn asked_size(e: &Engine, bx: ObjectId, horizontal: bool) -> Option<f64> {
    let implicit = asked(e, bx)?.implicit;
    Some(if horizontal { implicit.0 } else { implicit.1 })
}

/// Makes the buttons `standardButtons` asks for, in place of the ones
/// made before. [`container::changed`] is to be called after it. A
/// container that is no box has none.
pub(crate) fn make_standard(e: &Engine, bx: ObjectId) -> Result<(), EngineError> {
    let Some(st) = box_state(e, bx) else {
        return Ok(());
    };
    let is_old = |b: &ObjectId| st.members.borrow().get(b).is_some_and(|m| m.standard != 0);
    // `count` tells of them one by one (qml6).
    while let Some(at) = container::each(e, bx).position(|b| is_old(&b)) {
        let Some(old) = container::take(e, bx, at)? else {
            break;
        };
        e.destroy(old);
    }
    let wanted = e
        .untrack(|| e.read(bx, DialogButtonBox::STANDARD_BUTTONS.index))
        .to_number() as i32;
    if wanted == 0 {
        return Ok(());
    }
    let delegate = e.untrack(|| object(e, bx, DialogButtonBox::DELEGATE.index));
    for (flag, _, text, role) in STANDARD {
        if wanted & flag == 0 {
            continue;
        }
        st.making.set(true);
        let made = match delegate {
            Some(d) => e.component_create(d, Some(bx), Vec::new()),
            // A box without a style: the template, which draws nothing.
            None => e
                .create_native_incomplete(Button::default(), Some(bx))
                .and_then(|b| e.complete(b).map(|()| b)),
        };
        st.making.set(false);
        let button = made?;
        if !is_a::<AbstractButton>(e, button) {
            crate::util::warn(e, "DialogButtonBox: the delegate is not a button");
            e.destroy(button);
            continue;
        }
        // A binding, so that the text follows the language.
        e.bind(button, AbstractButton::TEXT.index, move |e| {
            Value::String(Atom::from(e.translate(TEXT_CONTEXT, text, "", None)))
        })?;
        let att = e.attached_object(button, &attacher())?;
        e.write(
            att,
            DialogButtonBoxAttached::BUTTON_ROLE.index,
            Value::Int(role),
            WriteKind::Imperative,
        )?;
        container::take_in(e, bx, button, None)?;
        if let Some(m) = st.members.borrow_mut().get_mut(&button) {
            m.standard = flag;
        }
    }
    Ok(())
}

fn standard_button(engine: &Engine, bx: ObjectId, flag: i32) -> Option<ObjectId> {
    let st = box_state(engine, bx)?;
    let members = st.members.borrow();
    members
        .iter()
        .find(|(b, m)| m.standard != 0 && m.standard == flag && engine.is_alive(**b))
        .map(|(b, _)| *b)
}

/// A button of the box said `clicked`: the box says which, and then what
/// the button's role means.
fn clicked(e: &Engine, bx: ObjectId, button: ObjectId) {
    if !e.is_alive(bx) {
        return;
    }
    let role = role_of(e, button);
    check(
        e,
        "clicked",
        e.emit_by_name(bx, "clicked", &[Value::Object(button)]),
    );
    let signal = match role {
        role::ACCEPT | role::YES => "accepted",
        role::REJECT | role::NO => "rejected",
        role::APPLY => "applied",
        role::RESET => "reset",
        role::DESTRUCTIVE => "discarded",
        role::HELP => "helpRequested",
        _ => return,
    };
    if e.is_alive(bx) {
        check(e, signal, e.emit_by_name(bx, signal, &[]));
    }
}

// ----------------------------------------------------------- the row

const ALIGN_LEFT: i32 = 0x01;
const ALIGN_RIGHT: i32 = 0x02;
const ALIGN_H_CENTER: i32 = 0x04;
const ALIGN_TOP: i32 = 0x20;
const ALIGN_BOTTOM: i32 = 0x40;

/// What the buttons of a box ask for.
#[derive(Debug, Default)]
struct Asked {
    /// The buttons in the order of the row, and the size each asks for.
    buttons: Vec<(ObjectId, Member, f64, f64)>,
    spacing: f64,
    alignment: i32,
    /// The widest and the tallest button.
    widest: f64,
    tallest: f64,
    /// What the row asks for.
    implicit: (f64, f64),
}

impl Asked {
    fn sideways(&self) -> bool {
        self.alignment & (ALIGN_LEFT | ALIGN_RIGHT | ALIGN_H_CENTER) != 0
    }

    fn gaps(&self) -> f64 {
        self.spacing * (self.buttons.len() as f64 - 1.0).max(0.0)
    }
}

/// Where a box's content item and its buttons are.
#[derive(Debug, Default, PartialEq)]
struct Measured {
    /// The content item: x, y, width, height.
    rect: [f64; 4],
    /// Each button of the row: x, width, height.
    cells: Vec<(ObjectId, [f64; 3])>,
}

/// What the row asks for (tracked). It reads nothing of the size the box
/// has: the box's size comes from this.
fn asked(e: &Engine, bx: ObjectId) -> Option<Asked> {
    let st = box_state(e, bx)?;
    // The row changes with the count, and its order with the list.
    let _ = e.read(bx, Container::COUNT.index);
    let _ = e.read(bx, Container::CONTENT_CHILDREN.index);
    let buttons: Vec<(ObjectId, Member, f64, f64)> = {
        let members = st.members.borrow();
        container::each(e, bx)
            .filter_map(|b| members.get(&b).map(|m| (b, *m, 0.0, 0.0)))
            .collect()
    };
    let buttons: Vec<_> = buttons
        .into_iter()
        .map(|(b, m, ..)| {
            let w = num(e, b, Item::IMPLICIT_WIDTH.index);
            let h = num(e, b, Item::IMPLICIT_HEIGHT.index);
            (b, m, w, h)
        })
        .collect();
    let mut a = Asked {
        spacing: num(e, bx, Control::SPACING.index),
        alignment: e.read(bx, DialogButtonBox::ALIGNMENT.index).to_number() as i32,
        widest: buttons.iter().fold(0.0_f64, |a, b| a.max(b.2)),
        tallest: buttons.iter().fold(0.0_f64, |a, b| a.max(b.3)),
        buttons,
        implicit: (0.0, 0.0),
    };
    let n = a.buttons.len() as f64;
    let width = if a.sideways() {
        a.buttons.iter().map(|b| b.2).sum::<f64>()
    } else {
        // Each as wide as the widest.
        a.widest * n
    };
    a.implicit = (width + a.gaps(), a.tallest);
    Some(a)
}

/// Works the row out (tracked). Without an alignment the buttons share
/// the whole width and are each as wide as the others; with one they are
/// as wide as they ask and sit together where the alignment says.
fn measure(e: &Engine, bx: ObjectId) -> Option<Measured> {
    let a = asked(e, bx)?;
    let n = a.buttons.len();
    let (left, top) = (
        num(e, bx, Control::LEFT_PADDING.index),
        num(e, bx, Control::TOP_PADDING.index),
    );
    let (room_w, room_h) = (
        num(e, bx, Control::AVAILABLE_WIDTH.index),
        num(e, bx, Control::AVAILABLE_HEIGHT.index),
    );
    if n == 0 {
        return Some(Measured {
            rect: [left, top, room_w, room_h],
            cells: Vec::new(),
        });
    }
    let (sideways, align, tallest) = (a.sideways(), a.alignment, a.tallest);
    let share = if room_w <= 0.0 && view_places(e, bx) {
        // A box as wide as the view over its buttons has no room until they
        // have some: they start as wide as they ask, and what the view then
        // says is what they go on sharing.
        a.widest
    } else {
        ((room_w - a.gaps()) / n as f64).max(0.0)
    };
    let mut x = 0.0;
    let mut cells = Vec::with_capacity(n);
    for (b, m, iw, _) in &a.buttons {
        let w = if m.width.is_none() {
            num(e, *b, Item::WIDTH.index)
        } else if !sideways {
            share
        } else if n == 1 && m.standard != 0 {
            // The only standard button of a box takes half of it.
            room_w / 2.0
        } else {
            *iw
        };
        let h = if m.height.is_none() {
            num(e, *b, Item::HEIGHT.index)
        } else {
            tallest
        };
        cells.push((*b, [x, w, h]));
        x += w + a.spacing;
    }
    let taken = x - a.spacing;
    let (rx, rw) = if !sideways {
        (left, room_w)
    } else if align & ALIGN_RIGHT != 0 {
        (left + room_w - taken, taken)
    } else if align & ALIGN_H_CENTER != 0 {
        (left + (room_w - taken) / 2.0, taken)
    } else {
        (left, taken)
    };
    let (ry, rh) = if align == 0 {
        (top, room_h)
    } else if align & ALIGN_TOP != 0 {
        (top, tallest)
    } else if align & ALIGN_BOTTOM != 0 {
        (top + room_h - tallest, tallest)
    } else {
        (top + (room_h - tallest) / 2.0, tallest)
    };
    Some(Measured {
        rect: [rx, ry, rw, rh],
        cells,
    })
}

/// Puts the buttons where the row has them.
fn place(e: &Engine, bx: ObjectId, m: &Measured) -> Result<(), EngineError> {
    let Some(st) = box_state(e, bx) else {
        return Ok(());
    };
    for (button, [x, w, h]) in &m.cells {
        let member = st.members.borrow().get(button).copied();
        let Some(member) = member else {
            continue;
        };
        for (prop, layer, v) in [
            (Item::X.index, member.at.map(|at| at.0), *x),
            (Item::Y.index, member.at.map(|at| at.1), 0.0),
            (Item::WIDTH.index, member.width, *w),
            (Item::HEIGHT.index, member.height, *h),
        ] {
            let Some(layer) = layer else {
                continue;
            };
            if e.read(*button, prop).to_number() != v {
                e.write_internal(*button, prop, Value::Real(v), WriteKind::Override(layer))?;
            }
        }
    }
    Ok(())
}

/// Where the content item of a button box is: around its buttons where
/// the box's alignment puts them (tracked). None for any other control.
pub(crate) fn button_box_rect(engine: &Engine, obj: ObjectId) -> Option<[f64; 4]> {
    measure(engine, obj).map(|m| m.rect)
}

// ---------------------------------------------------------------- Dialog

/// `Dialog`.
#[derive(Debug, LjosObject)]
#[ljos(
    module = "QtQuick.Templates",
    name = "Dialog",
    extends = Popup,
    enums = dialog_enums
)]
pub struct Dialog {
    #[ljos(base)]
    pub popup: Popup,
    #[ljos(notify)]
    pub title: Atom,
    #[ljos(notify, holds = "Item")]
    pub header: Option<ObjectId>,
    #[ljos(notify, holds = "Item")]
    pub footer: Option<ObjectId>,
    #[ljos(notify, flags = "StandardButton")]
    pub standard_buttons: i32,
    /// `Dialog.Accepted`, `Dialog.Rejected` or what `done()` was given.
    #[ljos(notify)]
    pub result: i32,
    #[ljos(notify, readonly)]
    pub implicit_header_width: f64,
    #[ljos(notify, readonly)]
    pub implicit_header_height: f64,
    #[ljos(notify, readonly)]
    pub implicit_footer_width: f64,
    #[ljos(notify, readonly)]
    pub implicit_footer_height: f64,
    /// What the dialog listens to on its footer.
    #[ljos(skip)]
    wiring: Rc<RefCell<Vec<ConnectionId>>>,
}

impl Default for Dialog {
    fn default() -> Self {
        // A dialog takes the keyboard when it opens.
        let popup = Popup {
            focus: true,
            ..Popup::default()
        };
        Self {
            popup,
            title: Atom::EMPTY,
            header: None,
            footer: None,
            standard_buttons: 0,
            result: 0,
            implicit_header_width: 0.0,
            implicit_header_height: 0.0,
            implicit_footer_width: 0.0,
            implicit_footer_height: 0.0,
            wiring: Rc::default(),
        }
    }
}

#[ljos_impl]
impl Dialog {
    #[ljos(signal)]
    fn accepted();
    #[ljos(signal)]
    fn rejected();
    /// A button with `ApplyRole` was clicked.
    #[ljos(signal)]
    fn applied();
    #[ljos(signal)]
    fn discarded();
    #[ljos(signal, name = "helpRequested")]
    fn help_requested();
    #[ljos(signal)]
    fn reset();

    #[ljos(invokable)]
    fn accept(cx: &Cx) -> Result<(), EngineError> {
        done(cx.engine, cx.this, 1)
    }

    #[ljos(invokable)]
    fn reject(cx: &Cx) -> Result<(), EngineError> {
        reject(cx.engine, cx.this)
    }

    #[ljos(invokable)]
    fn done(cx: &Cx, result: Value) -> Result<(), EngineError> {
        done(cx.engine, cx.this, result.to_number() as i32)
    }

    /// The button the footer made for a standard button flag.
    #[ljos(invokable, reads_only, name = "standardButton")]
    fn standard_button(cx: &Cx, button: Value) -> Value {
        let e = cx.engine;
        e.untrack(|| object(e, cx.this, Dialog::FOOTER.index))
            .filter(|f| is_a::<DialogButtonBox>(e, *f))
            .and_then(|f| standard_button(e, f, button.to_number() as i32))
            .map_or(Value::Null, Value::Object)
    }

    #[ljos(on_complete)]
    fn completed(cx: &Cx) -> Result<(), EngineError> {
        init_dialog(cx.engine, cx.this)
    }
}

/// Closes the dialog with `result`. A dialog that is closed already still
/// gets the result and says so.
pub(crate) fn done(e: &Engine, dialog: ObjectId, result: i32) -> Result<(), EngineError> {
    crate::util::set_derived(e, dialog, Dialog::RESULT.index, Value::Int(result))?;
    match result {
        1 => emit(e, dialog, "accepted"),
        0 => emit(e, dialog, "rejected"),
        _ => {}
    }
    if e.is_alive(dialog) {
        popup::close(e, dialog)?;
    }
    Ok(())
}

/// What Escape and a press beside the dialog do as well.
pub(crate) fn reject(e: &Engine, dialog: ObjectId) -> Result<(), EngineError> {
    done(e, dialog, 0)
}

fn init_dialog(e: &Engine, dialog: ObjectId) -> Result<(), EngineError> {
    let Some(item) = popup::item_of(e, dialog) else {
        return Ok(());
    };
    // The popup's item is a page: it places the header and the footer.
    for (to, from) in [
        (Page::TITLE.index, Dialog::TITLE.index),
        (Page::HEADER.index, Dialog::HEADER.index),
        (Page::FOOTER.index, Dialog::FOOTER.index),
    ] {
        popup::follow(e, item, to, dialog, from)?;
    }
    for (out, from) in [
        (
            Dialog::IMPLICIT_HEADER_WIDTH.index,
            Page::IMPLICIT_HEADER_WIDTH.index,
        ),
        (
            Dialog::IMPLICIT_HEADER_HEIGHT.index,
            Page::IMPLICIT_HEADER_HEIGHT.index,
        ),
        (
            Dialog::IMPLICIT_FOOTER_WIDTH.index,
            Page::IMPLICIT_FOOTER_WIDTH.index,
        ),
        (
            Dialog::IMPLICIT_FOOTER_HEIGHT.index,
            Page::IMPLICIT_FOOTER_HEIGHT.index,
        ),
    ] {
        e.bind_initial(dialog, out, move |e| e.read(item, from))?;
    }
    let footer = e.untrack(|| object(e, dialog, Dialog::FOOTER.index));
    wire(e, dialog, footer)?;
    e.watch(dialog, Dialog::FOOTER.index, move |e, v| {
        let footer = v.as_object().filter(|f| e.is_alive(*f));
        check(e, "footer", wire(e, dialog, footer));
    })?;
    e.watch(dialog, Dialog::STANDARD_BUTTONS.index, move |e, v| {
        let footer = e.untrack(|| object(e, dialog, Dialog::FOOTER.index));
        if let Some(f) = footer.filter(|f| is_a::<DialogButtonBox>(e, *f)) {
            let p = DialogButtonBox::STANDARD_BUTTONS.index;
            check(
                e,
                "standardButtons",
                crate::util::set_derived(e, f, p, v.clone()),
            );
        }
    })?;
    Ok(())
}

/// Makes the dialog do what the buttons of its footer ask, when the
/// footer is a button box, and hands the box the dialog's standard
/// buttons.
fn wire(e: &Engine, dialog: ObjectId, footer: Option<ObjectId>) -> Result<(), EngineError> {
    let Ok(wiring) = e.with::<Dialog, _>(dialog, |d| d.wiring.clone()) else {
        return Ok(());
    };
    for conn in wiring.borrow_mut().drain(..) {
        e.disconnect(conn);
    }
    let Some(bx) = footer.filter(|f| is_a::<DialogButtonBox>(e, *f)) else {
        return Ok(());
    };
    let wanted = e.untrack(|| e.read(dialog, Dialog::STANDARD_BUTTONS.index));
    if wanted.to_number() != 0.0 {
        crate::util::set_derived(e, bx, DialogButtonBox::STANDARD_BUTTONS.index, wanted)?;
    }
    let mut made = Vec::new();
    made.push(e.connect_by_name(bx, "accepted", move |e, _| {
        check(e, "accept", done(e, dialog, 1));
    })?);
    made.push(e.connect_by_name(bx, "rejected", move |e, _| {
        check(e, "reject", reject(e, dialog));
    })?);
    for signal in ["applied", "reset", "helpRequested"] {
        made.push(e.connect_by_name(bx, signal, move |e, _| emit(e, dialog, signal))?);
    }
    // Discarding is neither: the dialog closes and its result stays.
    made.push(e.connect_by_name(bx, "discarded", move |e, _| {
        emit(e, dialog, "discarded");
        if e.is_alive(dialog) {
            check(e, "close", popup::close(e, dialog));
        }
    })?);
    *wiring.borrow_mut() = made;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{layout, rank, role};

    #[test]
    fn a_role_no_layout_knows_comes_last() {
        for l in [
            layout::WIN,
            layout::MAC,
            layout::KDE,
            layout::GNOME,
            layout::ANDROID,
        ] {
            assert_eq!(rank(l, role::INVALID), 9);
            assert_eq!(rank(l, 42), 9);
        }
    }

    #[test]
    fn accepting_is_before_rejecting_only_where_the_platform_has_it_so() {
        let before = |l: i32| rank(l, role::ACCEPT) < rank(l, role::REJECT);
        assert!(before(layout::WIN));
        assert!(!before(layout::MAC));
        assert!(!before(layout::GNOME));
        assert!(before(layout::KDE));
        assert!(!before(layout::ANDROID));
    }
}
