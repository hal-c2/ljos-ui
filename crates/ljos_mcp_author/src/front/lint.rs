//! The lint rules of `qml_lint`. A small set, each rule conservative: it names
//! a pattern that is wrong in practice and cannot be mistaken for something
//! else in one file. `i18n-qstr-non-literal` is found while the scripts are
//! read, in `check.rs`, and is documented with the others in the parent
//! module. The codes and how serious each is are in `crate::lints`, where
//! `ljos check` reads them too.

use std::path::Path;

use ljos_front::{
    QtType, QtTypeOracle,
    scope::Tree,
    types::{Kind, Member, Types},
};
use ljos_syntax::{
    GetSpan,
    ast::{LjosBinding, LjosBindingValue, LjosMember, LjosObject},
};

use super::{
    check::Shape,
    diagnostic,
    facts::{child_objects, find_binding, has_binding, is_accessibly_described, string_literal},
    load::Loader,
};
use crate::{Diagnostic, lints};

pub(super) struct Cx<'c, 'a> {
    pub tree: &'c Tree<'a, QtType>,
    pub types: Types<'c, QtTypeOracle>,
    pub shapes: &'c [Shape],
    pub path: &'c Path,
    pub source: &'c str,
    /// What the rules ask of the project beyond the file.
    pub loader: &'c Loader<'c>,
}

pub(super) fn run<'a>(cx: &Cx<'_, 'a>, root: &LjosObject<'a>, out: &mut Vec<Diagnostic>) {
    visit(cx, root, None, false, out);
    super::design::run(cx, root, out);
    super::declarative::run(cx, root, out);
}

fn visit<'a>(
    cx: &Cx<'_, 'a>,
    object: &LjosObject<'a>,
    parent: Option<&LjosObject<'a>>,
    parent_is_root: bool,
    out: &mut Vec<Diagnostic>,
) {
    if let Some(index) = cx.tree.index_of(object) {
        accessibility(cx, object, parent, parent_is_root, index, out);
        strings(cx, object, index, out);
    }
    // The file's root and an inline component's are what a component's
    // users set properties on.
    let is_root = parent.is_none();
    for child in child_objects(object) {
        visit(cx, child, Some(object), is_root, out);
    }
    for member in &object.members {
        if let LjosMember::InlineComponent(inline) = member {
            visit(cx, &inline.object, None, false, out);
        }
    }
}

/// The builtin type of an object written as one, not as a component built
/// on one: a component may well set what a rule looks for itself.
fn builtin(cx: &Cx<'_, '_>, index: usize) -> Option<QtType> {
    match cx.tree.objects[index].kind {
        Some(Kind::Builtin(ty)) => Some(ty),
        _ => None,
    }
}

/// The types a rule is about, each by its class in Qt's table and in
/// Ljós's own (`qt_types::Type::is_a`).
const ABSTRACT_BUTTON: &[&str] = &["QQuickAbstractButton", "QtQuick.Templates.AbstractButton"];
const MOUSE_AREA: &[&str] = &[
    "QQuickMouseArea",
    "QtQuick.MouseArea",
    "Ljos.Ui.PointerArea",
];
const TAP_HANDLER: &[&str] = &["QQuickTapHandler", "QtQuick.TapHandler", "Ljos.Ui.Tap"];
const IMAGE: &[&str] = &["QQuickImage", "QtQuick.Image"];
/// Items a screen reader reads by their `text` (a `Label` is a `Text`).
const TEXT: &[&str] = &[
    "QQuickText",
    "QtQuick.Text",
    "QQuickTextEdit",
    "QtQuick.TextEdit",
];

fn inherits(ty: QtType, classes: &[&str]) -> bool {
    ty.0.is_a(classes)
}

fn parent_base(cx: &Cx<'_, '_>, parent: Option<&LjosObject<'_>>) -> Option<QtType> {
    parent
        .and_then(|p| cx.tree.index_of(p))
        .and_then(|i| cx.tree.objects[i].kind.as_ref())
        .and_then(|kind| cx.types.base(kind))
}

/// What `object`'s component binds on its root, by name as written:
/// nothing for an object of a builtin type.
fn inherited<'c>(cx: &Cx<'c, '_>, object: &LjosObject<'_>) -> std::collections::HashSet<&'c str> {
    cx.tree
        .index_of(object)
        .and_then(|i| cx.tree.objects[i].kind.as_ref())
        .map(|kind| cx.types.bound_by_components(kind))
        .unwrap_or_default()
}

/// Whether `object` has `Accessible.name` or `Accessible.ignored`, written
/// on it or on its component's root: a `Swatch` that names itself is named
/// wherever it is used. A component that writes `Accessible.ignored: false`
/// says only that its root is there to be named, so it names nothing.
fn described(cx: &Cx<'_, '_>, object: &LjosObject<'_>) -> bool {
    if is_accessibly_described(object) {
        return true;
    }
    let Some(kind) = cx
        .tree
        .index_of(object)
        .and_then(|i| cx.tree.objects[i].kind.as_ref())
    else {
        return false;
    };
    cx.types
        .written_by_components(kind, "Accessible.name")
        .is_some()
        || cx
            .types
            .written_by_components(kind, "Accessible.ignored")
            .is_some_and(|ignored| ignored.boolean() != Some(false))
}

fn parent_is_button(cx: &Cx<'_, '_>, parent: Option<&LjosObject<'_>>) -> bool {
    parent_base(cx, parent).is_some_and(|ty| inherits(ty, ABSTRACT_BUTTON))
}

/// A text that shows something: what it shows is its name, links and
/// all, so a handler in it that follows a link needs no other. A text that
/// is a component's root has its `text` set where the component is used;
/// one used with none is the runtime audit's to find.
fn parent_is_named_text(
    cx: &Cx<'_, '_>,
    parent: Option<&LjosObject<'_>>,
    parent_is_root: bool,
) -> bool {
    (parent_is_root
        || parent.is_some_and(|p| has_binding(p, &["text"]) || inherited(cx, p).contains("text")))
        && parent_base(cx, parent).is_some_and(|ty| inherits(ty, TEXT))
}

const CLICK_HANDLERS: &[&str] = &[
    "onClicked",
    "onDoubleClicked",
    "onPressed",
    "onReleased",
    "onPressAndHold",
];
const TAP_HANDLERS: &[&str] = &[
    "onTapped",
    "onSingleTapped",
    "onDoubleTapped",
    "onLongPressed",
];

/// A pointer action that is a second way to something: a secondary button,
/// a click with a modifier held, or a double click (a title bar's maximise).
/// The plain way in is elsewhere, and that is what has to be named; an
/// error has to be certain.
///
/// Ljós's `Tap` spells Qt's `acceptedButtons` and `acceptedModifiers` as
/// `buttons` and `modifiers`, and the dialect writes `MouseButton.Left`
/// where Qt writes `Qt.LeftButton`; both spellings are read.
fn second_way(source: &str, object: &LjosObject<'_>, handlers: &[&str]) -> bool {
    let buttons =
        find_binding(object, &["acceptedButtons"]).or_else(|| find_binding(object, &["buttons"]));
    let primary = match buttons {
        Some(LjosBindingValue::Expression(e)) => {
            let span = e.span();
            let text = &source[span.start as usize..span.end as usize];
            [
                "LeftButton",
                "AllButtons",
                "MouseButton.Left",
                "MouseButton.All",
            ]
            .iter()
            .any(|b| text.contains(b))
        }
        _ => true,
    };
    !primary
        || has_binding(object, &["acceptedModifiers"])
        || has_binding(object, &["modifiers"])
        || handlers
            .iter()
            .filter(|h| has_binding(object, &[h]))
            .all(|h| h.starts_with("onDouble"))
}

/// `a11y-unnamed-interactive`, `a11y-unnamed-icon-button`, `a11y-unnamed-image`.
fn accessibility<'a>(
    cx: &Cx<'_, 'a>,
    object: &LjosObject<'a>,
    parent: Option<&LjosObject<'a>>,
    parent_is_root: bool,
    index: usize,
    out: &mut Vec<Diagnostic>,
) {
    let Some(ty) = builtin(cx, index) else { return };
    let at = object.type_name.span.start;
    let name = &cx.tree.objects[index].name;
    let parent_described = parent.is_some_and(|p| described(cx, p));

    if inherits(ty, MOUSE_AREA)
        && CLICK_HANDLERS.iter().any(|h| has_binding(object, &[h]))
        && !is_accessibly_described(object)
        && !parent_described
        && !parent_is_button(cx, parent)
        && !parent_is_named_text(cx, parent, parent_is_root)
        && !second_way(cx.source, object, CLICK_HANDLERS)
    {
        out.push(diagnostic(
            cx.path,
            cx.source,
            at,
            lints::design("a11y-unnamed-interactive").severity,
            lints::design("a11y-unnamed-interactive").code,
            format!(
                "`{name}` reacts to clicks but neither it nor its parent has `Accessible.name`, \
                 so assistive technology cannot tell what it does; set `Accessible.role` and \
                 `Accessible.name`, or `Accessible.ignored: true` if it is only decoration"
            ),
        ));
    }
    // A handler is not an item and has no `Accessible`: the item it is in
    // is what a screen reader meets.
    if inherits(ty, TAP_HANDLER)
        && TAP_HANDLERS.iter().any(|h| has_binding(object, &[h]))
        && parent.is_some_and(|p| !described(cx, p))
        && !parent_is_button(cx, parent)
        && !parent_is_named_text(cx, parent, parent_is_root)
        && !second_way(cx.source, object, TAP_HANDLERS)
    {
        out.push(diagnostic(
            cx.path,
            cx.source,
            at,
            lints::design("a11y-unnamed-interactive").severity,
            lints::design("a11y-unnamed-interactive").code,
            format!(
                "`{name}` reacts to taps but the item it is in has no `Accessible.name`, so \
                 assistive technology cannot tell what it does; set `Accessible.role` and \
                 `Accessible.name` on that item"
            ),
        ));
    }

    if inherits(ty, ABSTRACT_BUTTON)
        && (has_binding(object, &["icon", "source"]) || has_binding(object, &["icon", "name"]))
        && !has_binding(object, &["text"])
        && !has_binding(object, &["action"])
        && !has_binding(object, &["contentItem"])
        && !is_accessibly_described(object)
    {
        out.push(diagnostic(
            cx.path,
            cx.source,
            at,
            lints::design("a11y-unnamed-icon-button").severity,
            lints::design("a11y-unnamed-icon-button").code,
            format!(
                "`{name}` shows only an icon and has no `text`, `action` or `Accessible.name`, \
                 so assistive technology has nothing to say for it; set `Accessible.name` \
                 (and a `ToolTip` if sighted users need one)"
            ),
        ));
    }

    if inherits(ty, IMAGE)
        && !is_accessibly_described(object)
        && !parent_described
        && !parent_is_button(cx, parent)
    {
        out.push(diagnostic(
            cx.path,
            cx.source,
            at,
            lints::design("a11y-unnamed-image").severity,
            lints::design("a11y-unnamed-image").code,
            format!(
                "`{name}` has neither `Accessible.name` nor `Accessible.ignored`; describe it, \
                 or set `Accessible.ignored: true` if it is only decoration"
            ),
        ));
    }
}

/// Types whose `text` is what the user types, not a label.
const EDITABLE: &[&str] = &[
    "QQuickTextInput",
    "QQuickTextEdit",
    "QQuickTextField",
    "QQuickTextArea",
    "QtQuick.TextInput",
    "QtQuick.TextEdit",
    "QtQuick.Templates.TextField",
    "QtQuick.Templates.TextArea",
];

/// `i18n-untranslated-string`.
fn strings<'a>(cx: &Cx<'_, 'a>, object: &LjosObject<'a>, index: usize, out: &mut Vec<Diagnostic>) {
    // Only where every member of the type is known: a `ListElement` has
    // data in its `text`, not a label.
    let Shape::Complete(base) = cx.shapes[index] else {
        return;
    };
    let editable = inherits(base, EDITABLE);
    for member in &object.members {
        let LjosMember::Binding(LjosBinding { name, value, .. }) = member else {
            continue;
        };
        let Some(text) = string_literal(value) else {
            continue;
        };
        if !text.chars().any(char::is_alphabetic) {
            continue;
        }
        let parts: Vec<&str> = name.parts.iter().copied().collect();
        let visible = match parts.as_slice() {
            [property @ ("text" | "title" | "placeholderText")] => {
                (*property == "placeholderText" || !editable)
                    && matches!(
                        cx.tree.member(cx.types, index, property),
                        Some(Member::Property(p)) if p.is_text
                    )
            }
            ["ToolTip", "text"] | ["Accessible", "name" | "description"] => true,
            _ => false,
        };
        if visible {
            out.push(diagnostic(
                cx.path,
                cx.source,
                name.span.start,
                lints::UNTRANSLATED_STRING.severity,
                lints::UNTRANSLATED_STRING.code,
                format!(
                    "the text \"{}\" is shown to the user but is not written as `` t`…` `` \
                     (`qsTr` in Qt QML), so it cannot be translated",
                    text.chars().take(40).collect::<String>()
                ),
            ));
        }
    }
}
