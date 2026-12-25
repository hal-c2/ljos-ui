//! A `ToolBar` in its window's title bar, as the system's own toolbar,
//! where the system has one (macOS's `NSToolbar`).
//!
//! `SystemToolBar.enabled: true` (module `Ljos`) on a `ToolBar` asks for
//! it. Its buttons become the system's items, in their order: a button
//! directly in the bar (or in the one row or layout that holds the bar's
//! content) is an item, the buttons of a row inside that are a group the
//! system keeps together, an item whose `SystemToolBar.space` says so is
//! room that grows (`FlexibleSpace`) or room of a fixed width
//! (`FixedSpace`), and a `ToolSeparator` is the latter. A button's text,
//! `icon.name`, `enabled` and `checked` (its action's, when it has one,
//! as the button follows them) are what the system shows, its text also
//! in the overflow menu, and `SystemToolBar.prominent` makes it the bar's
//! main action. On the bar, `SystemToolBar.style` lays it out as the
//! system's `Unified` bar or a settings window's `Preference` one,
//! `customizable` lets the user change it, kept under `autosaveName`.
//!
//! As a `MenuBar` in the system's menu bar does, the bar keeps `visible`
//! and takes no room in its window (`height` 0). Each bar is described by
//! an effect, so whatever it reads describes it again when it changes,
//! and the system is told only when what it shows changes. The host gives
//! a chosen item back through [`choose`], which clicks the button. Where
//! the system has no toolbar of its own the bar is drawn as before.

use std::cell::RefCell;
use std::collections::HashMap;

use ljos_engine::{
    Engine, EngineError, LjosObject, LjosType, MetaRef, ObjectId, OverrideContent, OverrideId,
    PropIndex, QtObject, RestoreMode, Value,
};
use ljos_platform::{Platform, SystemToolbar, ToolbarEntry, ToolbarItem, ToolbarStyle as Style};
use ljos_quick::Item;
use slotmap::{Key, KeyData};

use crate::bars::ToolSeparator;
use crate::button::AbstractButton;
use crate::util::{check, flag, is_a, without_mnemonic};
use crate::window::enclosing_window;

/// `SystemToolBar` (module `Ljos`): only attached, to a `ToolBar` and to
/// what is in it, saying what the system's toolbar makes of them.
#[derive(Debug, Default, LjosObject)]
#[ljos(
    module = "Ljos",
    name = "SystemToolBar",
    attached = SystemToolBarAttached,
    uncreatable,
    enums = system_toolbar_enums
)]
pub struct SystemToolBarAttacher {}

/// What `SystemToolBar.…` attaches.
#[derive(Debug, Default, LjosObject)]
#[ljos(name = "SystemToolBarAttached", enums = system_toolbar_enums)]
pub struct SystemToolBarAttached {
    #[ljos(base)]
    pub object: QtObject,
    /// Of a bar: shown as the system's toolbar where there is one. Read
    /// when the bar is complete.
    #[ljos(notify)]
    pub enabled: bool,
    /// Of a bar: `SystemToolBar.Automatic`, `Unified` or `Preference`.
    #[ljos(notify, enumeration = "Style")]
    pub style: i32,
    /// Of a bar: whether its user may change its items.
    #[ljos(notify)]
    pub customizable: bool,
    /// Of a bar: the name the system keeps its user's arrangement under.
    #[ljos(notify)]
    pub autosave_name: ljos_engine::Atom,
    /// Of a button: the bar's main action.
    #[ljos(notify)]
    pub prominent: bool,
    /// Of an item: `SystemToolBar.NoSpace` (what it holds is shown),
    /// `FlexibleSpace` or `FixedSpace`.
    #[ljos(notify, enumeration = "Space")]
    pub space: i32,
}

const AUTOMATIC: i32 = 0;
const UNIFIED: i32 = 1;
const PREFERENCE: i32 = 2;
const NO_SPACE: i32 = 0;
const FLEXIBLE_SPACE: i32 = 1;
const FIXED_SPACE: i32 = 2;

fn system_toolbar_enums() -> Vec<(&'static str, Vec<(&'static str, i64)>)> {
    vec![
        (
            "Style",
            vec![
                ("Automatic", i64::from(AUTOMATIC)),
                ("Unified", i64::from(UNIFIED)),
                ("Preference", i64::from(PREFERENCE)),
            ],
        ),
        (
            "Space",
            vec![
                ("NoSpace", i64::from(NO_SPACE)),
                ("FlexibleSpace", i64::from(FLEXIBLE_SPACE)),
                ("FixedSpace", i64::from(FIXED_SPACE)),
            ],
        ),
    ]
}

/// Registers `SystemToolBar` in `Ljos`.
pub(crate) fn register(engine: &Engine) {
    engine.register_module(ljos_engine::module!("Ljos" 1.0 => [SystemToolBarAttacher]));
}

fn attached(e: &Engine, obj: ObjectId) -> Option<ObjectId> {
    e.existing_attached_object(obj, &MetaRef::Static(SystemToolBarAttacher::static_meta()))
}

/// The toolbar shown in each window, by the window's key, and the bar
/// that shows it.
#[derive(Default)]
struct Shown {
    by_window: RefCell<HashMap<u64, (ObjectId, SystemToolbar)>>,
    listening: std::cell::Cell<bool>,
}

/// Gives `bar` to the system's toolbar of its window while it asks for
/// it (`SystemToolBar.enabled`) and the system has one: done when the bar
/// is complete. A bar that stops asking is in its window again.
pub(crate) fn adopt(e: &Engine, bar: ObjectId) -> Result<(), EngineError> {
    let Some(att) = attached(e, bar) else {
        return Ok(());
    };
    if !Platform::of(e).toolbars().native() {
        return Ok(());
    }
    let Some(window) = enclosing_window(e, bar) else {
        return Ok(());
    };
    let key = window_key(window);
    let shown = e.extension::<Shown>();
    if !shown.listening.replace(true) {
        // A bar that goes (its window unloaded) is taken from its window.
        e.on_destroyed(|e, gone| {
            let shown = e.extension::<Shown>();
            let taken: Vec<u64> = shown
                .by_window
                .borrow()
                .iter()
                .filter(|(_, (b, _))| gone.contains(b))
                .map(|(w, _)| *w)
                .collect();
            for w in taken {
                shown.by_window.borrow_mut().remove(&w);
                Platform::of(e).toolbars().show(w, None);
            }
        });
    }
    // The covers that keep the bar out of its window while it is the
    // system's: its height 0, and clipped.
    let covers: std::rc::Rc<RefCell<Vec<(PropIndex, OverrideId)>>> = Default::default();
    e.effect_in(bar, move |e| {
        let enabled = flag(e, att, SystemToolBarAttached::ENABLED.index);
        let described = enabled.then(|| describe(e, bar, att));
        e.untrack(|| {
            let shown = e.extension::<Shown>();
            let Some(described) = described else {
                for (prop, id) in covers.borrow_mut().drain(..) {
                    check(
                        e,
                        "SystemToolBar",
                        e.remove_override(bar, prop, id, RestoreMode::BindingOrValue),
                    );
                }
                let ours = shown
                    .by_window
                    .borrow()
                    .get(&key)
                    .is_some_and(|(b, _)| *b == bar);
                if ours {
                    shown.by_window.borrow_mut().remove(&key);
                    Platform::of(e).toolbars().show(key, None);
                }
                return;
            };
            if covers.borrow().is_empty() {
                for (prop, value) in [
                    (Item::HEIGHT.index, Value::Real(0.0)),
                    (Item::CLIP.index, Value::Bool(true)),
                ] {
                    match e.push_cover(bar, prop, OverrideContent::Value(value)) {
                        Ok(id) => covers.borrow_mut().push((prop, id)),
                        Err(err) => check(e, "SystemToolBar", Err(err)),
                    }
                }
            }
            let same = shown
                .by_window
                .borrow()
                .get(&key)
                .is_some_and(|(b, t)| *b == bar && *t == described);
            if !same {
                Platform::of(e).toolbars().show(key, Some(&described));
                shown.by_window.borrow_mut().insert(key, (bar, described));
            }
        });
    })?;
    Ok(())
}

/// The key a toolbar service is told a window by.
pub fn window_key(window: ObjectId) -> u64 {
    window.data().as_ffi()
}

/// The user chose the item `id` in a system toolbar: the button is
/// clicked. Returns whether there was such a button.
pub fn choose(e: &Engine, id: u64) -> bool {
    let item = ObjectId::from(KeyData::from_ffi(id));
    if !e.is_alive(item) || !is_a::<AbstractButton>(e, item) {
        return false;
    }
    check(
        e,
        "SystemToolBar",
        e.invoke_by_name(item, "click", &[]).map(drop),
    );
    true
}

/// The bar as the system shows it (tracked).
fn describe(e: &Engine, bar: ObjectId, att: ObjectId) -> SystemToolbar {
    let style = match e.read(att, SystemToolBarAttached::STYLE.index).to_number() as i32 {
        UNIFIED => Style::Unified,
        PREFERENCE => Style::Preference,
        _ => Style::Automatic,
    };
    let mut top = shown_children(e, bar, "contentChildren");
    // The one row or layout that holds the bar's content says nothing of
    // its own.
    if let [only] = top.as_slice()
        && !is_a::<AbstractButton>(e, *only)
        && space_of(e, *only) == NO_SPACE
    {
        top = shown_children(e, *only, "children");
    }
    let mut entries = Vec::new();
    for child in top {
        if let Some(entry) = entry(e, child) {
            entries.push(entry);
        }
    }
    SystemToolbar {
        style,
        customizable: flag(e, att, SystemToolBarAttached::CUSTOMIZABLE.index),
        autosave: e
            .read(att, SystemToolBarAttached::AUTOSAVE_NAME.index)
            .to_js_string()
            .to_string(),
        entries,
    }
}

/// What one item of the bar is in the system's toolbar (tracked).
fn entry(e: &Engine, child: ObjectId) -> Option<ToolbarEntry> {
    match space_of(e, child) {
        FLEXIBLE_SPACE => return Some(ToolbarEntry::FlexibleSpace),
        FIXED_SPACE => return Some(ToolbarEntry::Space),
        _ => {}
    }
    if is_a::<ToolSeparator>(e, child) {
        return Some(ToolbarEntry::Space);
    }
    if is_a::<AbstractButton>(e, child) {
        return Some(ToolbarEntry::Item(describe_item(e, child)));
    }
    let group: Vec<ToolbarItem> = shown_children(e, child, "children")
        .into_iter()
        .filter(|c| is_a::<AbstractButton>(e, *c))
        .map(|c| describe_item(e, c))
        .collect();
    (!group.is_empty()).then_some(ToolbarEntry::Group(group))
}

fn space_of(e: &Engine, item: ObjectId) -> i32 {
    attached(e, item).map_or(NO_SPACE, |att| {
        e.read(att, SystemToolBarAttached::SPACE.index).to_number() as i32
    })
}

/// The items of the list property `list` of `obj` that are shown, in
/// order (tracked).
fn shown_children(e: &Engine, obj: ObjectId, list: &str) -> Vec<ObjectId> {
    let Ok(p) = e.property_index(obj, list) else {
        return Vec::new();
    };
    match e.read(obj, p) {
        Value::List(items) => items
            .iter()
            .filter_map(Value::as_object)
            .filter(|o| flag(e, *o, Item::VISIBLE.index))
            .collect(),
        _ => Vec::new(),
    }
}

fn describe_item(e: &Engine, button: ObjectId) -> ToolbarItem {
    // Read so that an action set later is seen.
    let _ = e.read(button, AbstractButton::ACTION.index);
    let text = match e.read(button, AbstractButton::TEXT.index) {
        Value::String(s) => without_mnemonic(&s),
        _ => String::new(),
    };
    let icon = e
        .property_index(button, "icon.name")
        .map(|p| e.read(button, p).to_js_string().to_string())
        .unwrap_or_default();
    ToolbarItem {
        id: button.data().as_ffi(),
        text,
        icon,
        enabled: flag(e, button, Item::ENABLED.index),
        checkable: flag(e, button, AbstractButton::CHECKABLE.index),
        checked: flag(e, button, AbstractButton::CHECKED.index),
        prominent: attached(e, button)
            .is_some_and(|att| flag(e, att, SystemToolBarAttached::PROMINENT.index)),
    }
}
