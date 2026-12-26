//! What the engine knows of scripts whether or not it runs them: an
//! object's id as a script holds it, the enum keys of the `Qt` namespace,
//! and whether a value holds a script's own. A build without the `js`
//! feature still reads these: a compiled literal names `Qt.RightToLeft`,
//! and a dev reload forwards an AOT handler's reads as a script's.

use alloc::borrow::ToOwned;
use alloc::format;
use alloc::string::String;
use alloc::vec;
#[cfg(feature = "js")]
use slotmap::{Key, KeyData};

use crate::atom::Atom;
use crate::engine::Engine;
use crate::ids::ObjectId;
use crate::value::Value;

/// Property id of the synthetic `parent` (the visual parent) on types that
/// do not declare one.
pub(crate) const PARENT_ID: u32 = u32::MAX - 1;

/// What a refusal says after naming what was refused and where it is
/// written (`main.qml:12:5: binding, which the compiler lowered to …,
/// needs the `js` feature …`). An engine with the JS host linked but kept
/// off ([`Engine::set_without_js`](crate::Engine::set_without_js)) says the
/// same: it loads as that build does. Public so that a program which
/// tells this refusal apart from other errors matches the very words.
pub const NEEDS_JS: &str = "needs the `js` feature: this build has no JS engine to run it";

/// The id a script holds an object by. Only a script holds one.
#[cfg(feature = "js")]
pub(crate) fn obj_to_u64(o: ObjectId) -> u64 {
    o.data().as_ffi()
}

/// The object a script's id names.
#[cfg(feature = "js")]
pub(crate) fn u64_to_obj(u: u64) -> ObjectId {
    KeyData::from_ffi(u).into()
}

/// A script that holds an object a dev reload replaced (a closure an
/// `onCompleted` handed to a singleton) reaches the object that went on
/// for it, its members named as the old type named them.
pub(crate) fn forwarded_prop(engine: &Engine, id: ObjectId, prop: u32) -> (ObjectId, u32) {
    let Some((new, names)) = engine.reload_forwarded(id) else {
        return (id, prop);
    };
    if prop >= PARENT_ID {
        return (new, prop);
    }
    let name = names.props.get(prop as usize);
    match name.and_then(|n| engine.find_property(new, n.as_str())) {
        Some(p) => (new, p.0),
        None => (id, prop),
    }
}

/// Whether `v` is or holds a script's own value. Recursion allocates
/// nothing, and almost every value is shallow (this runs on every call's
/// arguments, which `ljos_quick`'s budget counts); past
/// [`HOLDS_JS_DEPTH`] it goes on with its own stack, since a host's
/// nesting can go deeper than the thread's.
pub(crate) fn holds_js(v: &Value) -> bool {
    holds_js_within(v, HOLDS_JS_DEPTH)
}

/// How deep [`holds_js`] recurses before it walks with a stack of its own.
const HOLDS_JS_DEPTH: u32 = 64;

fn holds_js_within(v: &Value, depth: u32) -> bool {
    match v {
        Value::Js(_) => true,
        Value::List(_) | Value::Map(_) if depth == 0 => holds_js_deep(v),
        Value::List(items) => items.iter().any(|v| holds_js_within(v, depth - 1)),
        Value::Map(fields) => fields.iter().any(|(_, v)| holds_js_within(v, depth - 1)),
        _ => false,
    }
}

/// In the order recursion looks, an entry at a time: what is kept is a
/// place in each level open, never a level's entries.
fn holds_js_deep(v: &Value) -> bool {
    enum Rest<'v> {
        Items(core::slice::Iter<'v, Value>),
        Fields(core::slice::Iter<'v, (Atom, Value)>),
    }
    let mut open = vec![Rest::Items(core::slice::from_ref(v).iter())];
    while let Some(top) = open.last_mut() {
        let next = match top {
            Rest::Items(rest) => rest.next(),
            Rest::Fields(rest) => rest.next().map(|(_, v)| v),
        };
        let Some(v) = next else {
            open.pop();
            continue;
        };
        #[cfg(all(test, feature = "js"))]
        holds_js_tests::LOOKED_AT.with(|n| n.set(n.get() + 1));
        match v {
            Value::Js(_) => return true,
            Value::List(items) => open.push(Rest::Items(items.iter())),
            Value::Map(fields) => open.push(Rest::Fields(fields.iter())),
            _ => {}
        }
    }
    false
}

/// The C++ class Qt's engine gives a type of its toolkit, by the rule its
/// classes follow, `QQuick` or `QQml` before the QML name, and the few
/// that do not. A type of no Qt module is its own name.
pub(crate) fn qt_class(meta: &crate::meta::MetaObject) -> String {
    let module = meta.module.as_ref().map_or("", |m| m.as_str());
    qt_class_in(module, meta.name.as_str())
}

/// [`qt_class`] of a type known by its name and the module it is in.
pub(crate) fn qt_class_in(module: &str, name: &str) -> String {
    match name {
        "QtObject" => return "QObject".into(),
        "Animation" if module == "QtQuick" => return "QQuickAbstractAnimation".into(),
        "Window" if module.starts_with("QtQuick") => return "QQuickWindowQmlImpl".into(),
        "Binding" if module == "QtQml" => return "QQmlBind".into(),
        "WorkerScript" => return "QQuickWorkerScript".into(),
        _ => {}
    }
    if module.starts_with("QtQuick") {
        format!("QQuick{name}")
    } else if module.starts_with("QtQml") {
        format!("QQml{name}")
    } else if module == "Qt.labs.platform" {
        format!("QQuickLabsPlatform{name}")
    } else {
        name.to_owned()
    }
}

/// The class of what a type of Qt attaches to an object: its own with
/// `Attached` after it, but for the one that attaches itself.
#[cfg(feature = "js")]
pub(crate) fn qt_attached_class(attacher: &crate::meta::MetaObject) -> String {
    match attacher.name.as_str() {
        "SafeArea" => qt_class(attacher),
        // The type a file names is a class of its own over the window's.
        "Window" => "QQuickWindowAttached".to_owned(),
        _ => format!("{}Attached", qt_class(attacher)),
    }
}

/// The class a group of the type `name` prints as. A group no type
/// of Qt has prints its own name.
#[cfg(feature = "js")]
pub(crate) fn group_class(name: &str) -> String {
    let class = match name {
        "RectangleBorder" => "QQuickPen",
        "BorderImageBorder" => "QQuickScaleGrid",
        "SpinButton" => "QQuickIndicatorButton",
        "AnchorChangesAnchors" => "QQuickAnchorSet",
        "ButtonIcon" => "QQuickIcon",
        "HandlerPoint" => "QQuickHandlerPoint",
        "EasingCurve" => "QEasingCurve",
        "BehaviorTarget" => "QQmlProperty",
        "SafeMargins" | "SafeAdditionalMargins" => "QMarginsF",
        "Anchors"
        | "ColorGroup"
        | "Drag"
        | "DragAxis"
        | "DropAreaDrag"
        | "FileNameFilter"
        | "FlickableVisibleArea"
        | "ItemLayer"
        | "Palette"
        | "Pinch"
        | "PopupAnchors"
        | "RangeSliderNode"
        | "ViewSection"
        | "WebEngineSettings" => {
            return format!("QQuick{name}");
        }
        _ => name,
    };
    class.to_owned()
}

/// The enum keys of the `Qt` namespace this runtime knows.
///
/// One table for both readers: JS reads them off the `Qt` global, and a
/// compiled literal (`layoutDirection: Qt.RightToLeft`) never reaches JS,
/// so the incubator looks the key up here.
pub(crate) const QT_ENUM_KEYS: &[(&str, i64)] = &[
    ("AlignLeft", 0x1),
    ("AlignRight", 0x2),
    ("AlignHCenter", 0x4),
    ("AlignJustify", 0x8),
    ("AlignTop", 0x20),
    ("AlignBottom", 0x40),
    ("AlignVCenter", 0x80),
    ("AlignCenter", 0x84),
    ("AlignBaseline", 0x100),
    ("Horizontal", 1),
    ("Vertical", 2),
    ("LeftToRight", 0),
    ("RightToLeft", 1),
    ("LayoutDirectionAuto", 2),
    ("ElideLeft", 0),
    ("ElideRight", 1),
    ("ElideMiddle", 2),
    ("ElideNone", 3),
    ("NoButton", 0),
    ("LeftButton", 1),
    ("RightButton", 2),
    ("MiddleButton", 4),
    ("BackButton", 8),
    ("ForwardButton", 0x10),
    ("AllButtons", 0x07ff_ffff),
    ("NoModifier", 0),
    ("ShiftModifier", 0x0200_0000),
    ("ControlModifier", 0x0400_0000),
    ("AltModifier", 0x0800_0000),
    ("MetaModifier", 0x1000_0000),
    ("Unchecked", 0),
    ("PartiallyChecked", 1),
    ("Checked", 2),
    // The modes of `Component.incubateObject`.
    ("Asynchronous", 0),
    ("Synchronous", 1),
    // Qt::MatchFlag, for `ComboBox.find`.
    ("MatchExactly", 0),
    ("MatchContains", 1),
    ("MatchStartsWith", 2),
    ("MatchEndsWith", 3),
    ("MatchRegularExpression", 4),
    ("MatchWildcard", 5),
    ("MatchFixedString", 8),
    ("MatchCaseSensitive", 16),
    ("MatchWrap", 32),
    ("MatchRecursive", 64),
    // Qt::InputMethodHint, for `inputMethodHints`.
    ("ImhNone", 0),
    ("ImhHiddenText", 0x1),
    ("ImhSensitiveData", 0x2),
    ("ImhNoAutoUppercase", 0x4),
    ("ImhPreferNumbers", 0x8),
    ("ImhPreferUppercase", 0x10),
    ("ImhPreferLowercase", 0x20),
    ("ImhNoPredictiveText", 0x40),
    ("ImhDate", 0x80),
    ("ImhTime", 0x100),
    ("ImhPreferLatin", 0x200),
    ("ImhMultiLine", 0x400),
    ("ImhNoEditMenu", 0x800),
    ("ImhNoTextHandles", 0x1000),
    ("ImhDigitsOnly", 0x1_0000),
    ("ImhFormattedNumbersOnly", 0x2_0000),
    ("ImhUppercaseOnly", 0x4_0000),
    ("ImhLowercaseOnly", 0x8_0000),
    ("ImhDialableCharactersOnly", 0x10_0000),
    ("ImhEmailCharactersOnly", 0x20_0000),
    ("ImhUrlCharactersOnly", 0x40_0000),
    ("ImhLatinOnly", 0x80_0000),
    // Read as a 32-bit int in QML, so negative.
    ("ImhExclusiveInputMask", -0x1_0000),
];

/// The value of `Qt.<key>`, when it is an enum key.
pub(crate) fn qt_enum_key(key: &str) -> Option<i64> {
    QT_ENUM_KEYS
        .iter()
        .chain(crate::qt_keys::QT_KEY_ENUMS)
        .find(|(k, _)| *k == key)
        .map(|(_, v)| *v)
        .or_else(|| crate::qt_enums::key(key))
}

#[cfg(all(test, feature = "js"))]
mod holds_js_tests {
    use super::{HOLDS_JS_DEPTH, holds_js};
    use crate::value::{JsHandle, Value};

    thread_local! {
        /// What [`super::holds_js_deep`] looked at.
        pub(super) static LOOKED_AT: core::cell::Cell<usize> = const { core::cell::Cell::new(0) };
    }

    /// Past the depth recursion goes to, as before it, the first script
    /// value found ends the look: the rest of a wide list is not gone to.
    #[test]
    fn a_deep_look_stops_at_the_first_script_value() {
        let mut wide = vec![Value::Undefined; 100_000];
        wide[0] = Value::Js(JsHandle(ljos_js::JsRef::object(Vec::new())));
        let mut v = Value::list(wide);
        for _ in 0..HOLDS_JS_DEPTH {
            v = Value::list(vec![v]);
        }
        LOOKED_AT.with(|n| n.set(0));
        assert!(holds_js(&v));
        let looked = LOOKED_AT.with(|n| n.get());
        assert!((1..10).contains(&looked), "looked at {looked}");
    }
}
