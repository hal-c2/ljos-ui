//! The attached `Keys` and `KeyNavigation`
//! (doc.qt.io/qt-6/qml-qtquick-keys.html,
//! doc.qt.io/qt-6/qml-qtquick-keynavigation.html).
//!
//! Both only hold what was declared; [`super::dispatch`] reads them when a
//! key arrives.

use ljos_engine::{
    Engine, LjosList, LjosObject, LjosType, LogLevel, MetaRef, ObjectId, PropIndex, QtObject,
    Value, WriteKind, ljos_impl,
};

use super::key;
use crate::enums::EnumTable;
use crate::item::is_unset;

/// `Keys.priority` and `KeyNavigation.priority`: before or after the
/// item's own key handling.
pub mod priority {
    pub const BEFORE_ITEM: i32 = 0;
    pub const AFTER_ITEM: i32 = 1;
}

pub(crate) fn priority_enums() -> EnumTable {
    vec![(
        "Priority",
        vec![
            ("BeforeItem", i64::from(priority::BEFORE_ITEM)),
            ("AfterItem", i64::from(priority::AFTER_ITEM)),
        ],
    )]
}

/// `Keys` (QtQuick), attached only.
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
    #[ljos(base)]
    pub object: QtObject,
    #[ljos(notify)]
    pub enabled: bool,
    /// Items that get every key before this item's own handlers.
    #[ljos(notify, list, nulls, holds = "QtQuick.Item")]
    pub forward_to: LjosList,
    /// [`priority`].
    #[ljos(notify, enumeration = "Priority")]
    pub priority: i32,
}

impl Default for KeysAttached {
    fn default() -> Self {
        Self {
            object: QtObject::default(),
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
    #[ljos(signal, name = "shortcutOverride", object = "KeyEvent")]
    fn shortcut_override(event: Option<ObjectId>);

    #[ljos(signal, name = "asteriskPressed", object = "KeyEvent")]
    fn asterisk_pressed(event: Option<ObjectId>);
    #[ljos(signal, name = "backPressed", object = "KeyEvent")]
    fn back_pressed(event: Option<ObjectId>);
    #[ljos(signal, name = "backtabPressed", object = "KeyEvent")]
    fn backtab_pressed(event: Option<ObjectId>);
    #[ljos(signal, name = "callPressed", object = "KeyEvent")]
    fn call_pressed(event: Option<ObjectId>);
    #[ljos(signal, name = "cancelPressed", object = "KeyEvent")]
    fn cancel_pressed(event: Option<ObjectId>);
    #[ljos(signal, name = "context1Pressed", object = "KeyEvent")]
    fn context1_pressed(event: Option<ObjectId>);
    #[ljos(signal, name = "context2Pressed", object = "KeyEvent")]
    fn context2_pressed(event: Option<ObjectId>);
    #[ljos(signal, name = "context3Pressed", object = "KeyEvent")]
    fn context3_pressed(event: Option<ObjectId>);
    #[ljos(signal, name = "context4Pressed", object = "KeyEvent")]
    fn context4_pressed(event: Option<ObjectId>);
    #[ljos(signal, name = "deletePressed", object = "KeyEvent")]
    fn delete_pressed(event: Option<ObjectId>);
    #[ljos(signal, name = "digit0Pressed", object = "KeyEvent")]
    fn digit0_pressed(event: Option<ObjectId>);
    #[ljos(signal, name = "digit1Pressed", object = "KeyEvent")]
    fn digit1_pressed(event: Option<ObjectId>);
    #[ljos(signal, name = "digit2Pressed", object = "KeyEvent")]
    fn digit2_pressed(event: Option<ObjectId>);
    #[ljos(signal, name = "digit3Pressed", object = "KeyEvent")]
    fn digit3_pressed(event: Option<ObjectId>);
    #[ljos(signal, name = "digit4Pressed", object = "KeyEvent")]
    fn digit4_pressed(event: Option<ObjectId>);
    #[ljos(signal, name = "digit5Pressed", object = "KeyEvent")]
    fn digit5_pressed(event: Option<ObjectId>);
    #[ljos(signal, name = "digit6Pressed", object = "KeyEvent")]
    fn digit6_pressed(event: Option<ObjectId>);
    #[ljos(signal, name = "digit7Pressed", object = "KeyEvent")]
    fn digit7_pressed(event: Option<ObjectId>);
    #[ljos(signal, name = "digit8Pressed", object = "KeyEvent")]
    fn digit8_pressed(event: Option<ObjectId>);
    #[ljos(signal, name = "digit9Pressed", object = "KeyEvent")]
    fn digit9_pressed(event: Option<ObjectId>);
    #[ljos(signal, name = "downPressed", object = "KeyEvent")]
    fn down_pressed(event: Option<ObjectId>);
    #[ljos(signal, name = "enterPressed", object = "KeyEvent")]
    fn enter_pressed(event: Option<ObjectId>);
    #[ljos(signal, name = "escapePressed", object = "KeyEvent")]
    fn escape_pressed(event: Option<ObjectId>);
    #[ljos(signal, name = "flipPressed", object = "KeyEvent")]
    fn flip_pressed(event: Option<ObjectId>);
    /// Not Qt's: Home and End move to the first and last of a group
    /// (WAI-ARIA's keyboard patterns), so they get their own handlers.
    #[ljos(signal, name = "endPressed", object = "KeyEvent")]
    fn end_pressed(event: Option<ObjectId>);
    #[ljos(signal, name = "hangupPressed", object = "KeyEvent")]
    fn hangup_pressed(event: Option<ObjectId>);
    /// Not Qt's, as `endPressed`.
    #[ljos(signal, name = "homePressed", object = "KeyEvent")]
    fn home_pressed(event: Option<ObjectId>);
    #[ljos(signal, name = "leftPressed", object = "KeyEvent")]
    fn left_pressed(event: Option<ObjectId>);
    #[ljos(signal, name = "menuPressed", object = "KeyEvent")]
    fn menu_pressed(event: Option<ObjectId>);
    #[ljos(signal, name = "noPressed", object = "KeyEvent")]
    fn no_pressed(event: Option<ObjectId>);
    #[ljos(signal, name = "returnPressed", object = "KeyEvent")]
    fn return_pressed(event: Option<ObjectId>);
    #[ljos(signal, name = "rightPressed", object = "KeyEvent")]
    fn right_pressed(event: Option<ObjectId>);
    #[ljos(signal, name = "selectPressed", object = "KeyEvent")]
    fn select_pressed(event: Option<ObjectId>);
    #[ljos(signal, name = "spacePressed", object = "KeyEvent")]
    fn space_pressed(event: Option<ObjectId>);
    #[ljos(signal, name = "tabPressed", object = "KeyEvent")]
    fn tab_pressed(event: Option<ObjectId>);
    #[ljos(signal, name = "upPressed", object = "KeyEvent")]
    fn up_pressed(event: Option<ObjectId>);
    #[ljos(signal, name = "volumeDownPressed", object = "KeyEvent")]
    fn volume_down_pressed(event: Option<ObjectId>);
    #[ljos(signal, name = "volumeUpPressed", object = "KeyEvent")]
    fn volume_up_pressed(event: Option<ObjectId>);
    #[ljos(signal, name = "yesPressed", object = "KeyEvent")]
    fn yes_pressed(event: Option<ObjectId>);
}

/// The signal of `Keys` that is for one key alone, if the key has one.
pub(crate) fn key_signal(code: i32) -> Option<&'static str> {
    const DIGITS: [&str; 10] = [
        "digit0Pressed",
        "digit1Pressed",
        "digit2Pressed",
        "digit3Pressed",
        "digit4Pressed",
        "digit5Pressed",
        "digit6Pressed",
        "digit7Pressed",
        "digit8Pressed",
        "digit9Pressed",
    ];
    Some(match code {
        key::ASTERISK => "asteriskPressed",
        key::BACK => "backPressed",
        key::BACKTAB => "backtabPressed",
        key::CALL => "callPressed",
        key::CANCEL => "cancelPressed",
        key::CONTEXT_1 => "context1Pressed",
        key::CONTEXT_2 => "context2Pressed",
        key::CONTEXT_3 => "context3Pressed",
        key::CONTEXT_4 => "context4Pressed",
        key::DELETE => "deletePressed",
        key::DIGIT_0..=key::DIGIT_9 => DIGITS[(code - key::DIGIT_0) as usize],
        key::DOWN => "downPressed",
        key::END => "endPressed",
        key::ENTER => "enterPressed",
        key::ESCAPE => "escapePressed",
        key::FLIP => "flipPressed",
        key::HANGUP => "hangupPressed",
        key::HOME => "homePressed",
        key::LEFT => "leftPressed",
        key::MENU => "menuPressed",
        key::NO => "noPressed",
        key::RETURN => "returnPressed",
        key::RIGHT => "rightPressed",
        key::SELECT => "selectPressed",
        key::SPACE => "spacePressed",
        key::TAB => "tabPressed",
        key::UP => "upPressed",
        key::VOLUME_DOWN => "volumeDownPressed",
        key::VOLUME_UP => "volumeUpPressed",
        key::YES => "yesPressed",
        _ => return None,
    })
}

pub(crate) fn keys_attacher() -> MetaRef {
    MetaRef::Static(Keys::static_meta())
}

/// `KeyNavigation` (QtQuick), attached only.
#[derive(Debug, Default, LjosObject)]
#[ljos(
    module = "QtQuick",
    name = "KeyNavigation",
    attached = KeyNavigationAttached,
    uncreatable,
    enums = priority_enums
)]
pub struct KeyNavigation {}

/// What `KeyNavigation.` attaches to an item: the item each key moves
/// focus to.
#[derive(Debug, LjosObject)]
#[ljos(name = "KeyNavigationAttached", enums = priority_enums)]
pub struct KeyNavigationAttached {
    #[ljos(base)]
    pub object: QtObject,
    #[ljos(notify, object = "Item")]
    pub left: Option<ObjectId>,
    #[ljos(notify, object = "Item")]
    pub right: Option<ObjectId>,
    #[ljos(notify, object = "Item")]
    pub up: Option<ObjectId>,
    #[ljos(notify, object = "Item")]
    pub down: Option<ObjectId>,
    #[ljos(notify, object = "Item")]
    pub tab: Option<ObjectId>,
    #[ljos(notify, object = "Item")]
    pub backtab: Option<ObjectId>,
    /// [`priority`].
    #[ljos(notify, enumeration = "Priority")]
    pub priority: i32,
}

impl Default for KeyNavigationAttached {
    fn default() -> Self {
        Self {
            object: QtObject::default(),
            left: None,
            right: None,
            up: None,
            down: None,
            tab: None,
            backtab: None,
            priority: priority::AFTER_ITEM,
        }
    }
}

pub(crate) fn navigation_attacher() -> MetaRef {
    MetaRef::Static(KeyNavigation::static_meta())
}

/// The property of `KeyNavigation` a key asks: where it moves focus.
pub(crate) fn navigation_prop(code: i32) -> Option<PropIndex> {
    Some(match code {
        key::LEFT => KeyNavigationAttached::LEFT.index,
        key::RIGHT => KeyNavigationAttached::RIGHT.index,
        key::UP => KeyNavigationAttached::UP.index,
        key::DOWN => KeyNavigationAttached::DOWN.index,
        key::TAB => KeyNavigationAttached::TAB.index,
        key::BACKTAB => KeyNavigationAttached::BACKTAB.index,
        _ => return None,
    })
}

/// Each direction with the one that leads back.
fn pairs() -> [(PropIndex, PropIndex); 6] {
    let (l, r) = (
        KeyNavigationAttached::LEFT.index,
        KeyNavigationAttached::RIGHT.index,
    );
    let (u, d) = (
        KeyNavigationAttached::UP.index,
        KeyNavigationAttached::DOWN.index,
    );
    let (t, b) = (
        KeyNavigationAttached::TAB.index,
        KeyNavigationAttached::BACKTAB.index,
    );
    [(l, r), (r, l), (u, d), (d, u), (t, b), (b, t)]
}

/// Naming an item for one direction names this item for the way back on
/// it, unless that item says otherwise itself (the documentation's
/// "implicitly set the other direction").
pub(crate) fn register(engine: &Engine) {
    engine.on_attached_created_of::<KeyNavigationAttached>(|e, obj, att| {
        for (prop, back) in pairs() {
            // The watch also gives the property a node, which is what
            // lets the implied value below stay a default: a value the
            // item's own declaration still replaces.
            let watched = e.watch(att, prop, move |e, v| {
                let Some(target) = v.as_object().filter(|t| e.is_alive(*t) && *t != obj) else {
                    return;
                };
                let Ok(theirs) = e.attached_object(target, &navigation_attacher()) else {
                    return;
                };
                if is_unset(e, theirs, back) && e.read(theirs, back).is_nullish() {
                    let _ = e.write_internal(theirs, back, Value::Object(obj), WriteKind::Host);
                }
            });
            if let Err(err) = watched {
                e.log(
                    LogLevel::Warning,
                    "qml",
                    format!("KeyNavigation: cannot follow a direction: {err}"),
                );
            }
        }
        true
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_documented_keys_have_a_signal_of_their_own() {
        assert_eq!(key_signal(key::RETURN), Some("returnPressed"));
        assert_eq!(key_signal(key::DIGIT_0 + 7), Some("digit7Pressed"));
        assert_eq!(key_signal(key::BACKTAB), Some("backtabPressed"));
        assert_eq!(key_signal(key::A), None);
        assert_eq!(key_signal(key::F1), None);
        assert_eq!(key_signal(key::PAGE_UP), None);
        // Not Qt's: Ljós adds the two a group of controls goes to its ends with.
        assert_eq!(key_signal(key::HOME), Some("homePressed"));
        assert_eq!(key_signal(key::END), Some("endPressed"));
    }

    #[test]
    fn every_key_signal_is_declared() {
        let meta = KeysAttached::static_meta();
        for code in 0..0x0120_0000 {
            if let Some(name) = key_signal(code) {
                assert!(meta.signal_index(name).is_some(), "{name}");
            }
        }
    }
}
