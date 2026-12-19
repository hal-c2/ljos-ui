//! Layout and text that does not fit (`docs/design/layout.md`,
//! `docs/design/typography.md`).

use ljos_design::limits;
use ljos_syntax::{
    ast::{LjosBindingValue, LjosMember, LjosObject},
    js::{BinaryOperator, Expression, UnaryOperator},
};

use super::{Bound, Found, Frame, bindings, bound, children, class, is_singleton};

/// What a layout sets on its children itself.
const ANCHORS: &[&str] = &[
    "anchors.fill",
    "anchors.centerIn",
    "anchors.left",
    "anchors.right",
    "anchors.top",
    "anchors.bottom",
    "anchors.horizontalCenter",
    "anchors.verticalCenter",
    "anchors.baseline",
];

/// What makes a text's width bounded.
const BOUNDED_WIDTH: &[&str] = &[
    "width",
    "anchors.fill",
    "Layout.fillWidth",
    "Layout.maximumWidth",
    "Layout.preferredWidth",
];

/// What keeps text in its box, in Qt's spelling and in Ljós's own API
/// (`wrap` and `format` are `wrapMode` and `textFormat` there).
const FITS: &[&str] = &[
    "elide",
    "wrapMode",
    "wrap",
    "clip",
    "fontSizeMode",
    "maximumLineCount",
    "textFormat",
    "format",
];

/// Spacing, margins and padding, by name.
fn is_spacing(name: &str) -> bool {
    let last = name.rsplit('.').next().unwrap_or(name);
    last == "spacing"
        || last.ends_with("Spacing")
        || last == "margins"
        || last.ends_with("Margin")
        || last == "padding"
        || last.ends_with("Padding")
}

pub(super) fn object<'a>(found: &mut Found<'_, '_, '_, 'a>, chain: &[Frame<'_, 'a>]) {
    anchors_in_layout(found, chain);
    let frame = chain.last().expect("the object itself");
    if found.is(frame, class::POPUP) || found.is(frame, class::PANE) {
        fixed_size(found, frame);
    }
    if found.is(frame, class::TEXT) {
        unbounded(found, frame);
    }
    if found.is(frame, class::MENU) {
        menu_ungrouped(found, frame);
    }
    if found.is(frame, class::RECTANGLE) {
        nested_radius(found, chain);
    }
    unscrolled(found, chain);
}

/// A height written on an item outside a layout.
const FIXED_HEIGHT: &[&str] = &["height", "implicitHeight"];

/// A height written on an item in a layout, which sets `height` itself
/// from these.
const FIXED_HEIGHT_IN_LAYOUT: &[&str] = &[
    "Layout.maximumHeight",
    "Layout.preferredHeight",
    "implicitHeight",
];

/// How many properties a written-out height may go through to its
/// number (`height: cap`, `property int cap: base * 2`, …), so a cycle
/// ends.
const WRITTEN_OUT_DEPTH: u8 = 4;

/// Content that grows with what it holds, in a height that does not, with
/// nothing to scroll it (`layout-unscrolled`).
fn unscrolled<'a>(found: &mut Found<'_, '_, '_, 'a>, chain: &[Frame<'_, 'a>]) {
    // A file's root is placed by whoever uses it, a component's content
    // wherever it is made, and in a view or a scroll view it scrolls.
    let [ancestors @ .., frame] = chain else {
        return;
    };
    if ancestors.is_empty()
        || ancestors.iter().any(|f| {
            found.is(f, class::FLICKABLE)
                || found.is(f, class::SCROLL_VIEW)
                || found.is(f, class::COMPONENT)
        })
    {
        return;
    }
    let object = frame.object;
    let advice = if found.is(frame, class::TEXT_EDIT) {
        let read_only = bound(object, &["readOnly"]).and_then(|b| b.boolean()) == Some(true);
        if read_only && bound(object, &["text"]).is_none_or(|t| is_literal(&t)) {
            return;
        }
        "text longer than that is cut off or drawn over what lies below; put it in a \
         `ScrollView` as its only child (or in a `Flickable` as its `TextArea.flickable`), or let \
         its height follow `contentHeight` within a maximum that scrolls"
    } else if found.is(frame, class::TEXT) {
        if !wraps_unknown_text(found, frame) {
            return;
        }
        "text that wraps to more lines than that runs out of the box; set `maximumLineCount` with \
         `elide: Text.ElideRight` (and a tooltip), or let its height follow the text"
    } else if found.is(frame, class::COLUMN) {
        if !repeats_unknown_rows(found, object) {
            return;
        }
        "rows past that are cut off or drawn over what lies below; put it in a `Flickable` (or \
         show the rows in a `ListView`), or let its height follow its rows"
    } else {
        return;
    };
    let Some((name, height)) = fixed_height(found, chain) else {
        return;
    };
    let value = height.span().map(|s| found.text(s)).unwrap_or_default();
    found.report(
        height.at,
        "layout-unscrolled",
        format!(
            "`{}` grows with what it holds but is given `{name}: {value}` and nothing scrolls it: \
             {advice}",
            found.name(frame)
        ),
    );
}

/// The binding that gives the last of `chain` a height of its own, one that
/// does not follow its content.
fn fixed_height<'o, 'a>(
    found: &Found<'_, '_, '_, 'a>,
    chain: &[Frame<'o, 'a>],
) -> Option<(String, Bound<'o, 'a>)> {
    let frame = chain.last()?;
    let all = bindings(frame.object);
    let set = |name: &str| {
        all.iter()
            .any(|(n, b)| n == name && b.boolean() != Some(false))
    };
    let in_layout = placer(found, chain).is_some_and(|p| found.is(p, class::LAYOUT));
    let names = if in_layout {
        // Free space, not the content, decides a filling item's height;
        // the runtime audit sees what it comes to.
        if set("Layout.fillHeight") && !set("Layout.maximumHeight") {
            return None;
        }
        FIXED_HEIGHT_IN_LAYOUT
    } else {
        // Anchors set the height over what is written.
        if set("anchors.fill") || set("anchors.top") && set("anchors.bottom") {
            return None;
        }
        FIXED_HEIGHT
    };
    // The root's and the item's own properties are what a bare name
    // reads there.
    let scopes = [frame.object, chain.first()?.object];
    all.into_iter().find(|(n, b)| {
        names.contains(&n.as_str())
            && b.expression()
                .is_some_and(|e| written_out(e, &scopes, WRITTEN_OUT_DEPTH))
    })
}

/// Whether a height is written out, so it is known not to follow what the
/// item holds: a number, a share of the parent's height, a property of
/// the item or of the file's root that is given one, or arithmetic of
/// these. Anything else (another item's height, a model's count, a call)
/// may follow the content, and the rule says nothing of it.
fn written_out(e: &Expression<'_>, scopes: &[&LjosObject<'_>], depth: u8) -> bool {
    match e.without_parentheses() {
        Expression::NumericLiteral(_) => true,
        Expression::UnaryExpression(u) => {
            u.operator == UnaryOperator::UnaryNegation && written_out(&u.argument, scopes, depth)
        }
        Expression::BinaryExpression(b) => {
            matches!(
                b.operator,
                BinaryOperator::Addition
                    | BinaryOperator::Subtraction
                    | BinaryOperator::Multiplication
                    | BinaryOperator::Division
                    | BinaryOperator::Remainder
            ) && written_out(&b.left, scopes, depth)
                && written_out(&b.right, scopes, depth)
        }
        Expression::StaticMemberExpression(m) => {
            matches!(&m.object, Expression::Identifier(id) if id.name == "parent")
                && m.property.name == "height"
        }
        Expression::Identifier(id) => {
            depth > 0
                && scopes
                    .iter()
                    .find_map(|o| declared(o, id.name.as_str()))
                    .is_some_and(|v| written_out(v, scopes, depth - 1))
        }
        _ => false,
    }
}

/// The value a property declared on `object` as `name` is given, when it
/// is an expression.
fn declared<'o, 'a>(object: &'o LjosObject<'a>, name: &str) -> Option<&'o Expression<'a>> {
    object.members.iter().find_map(|m| match m {
        LjosMember::Property(p) if p.name.name.as_str() == name => match p.value.as_ref()? {
            LjosBindingValue::Expression(e) => Some(e),
            _ => None,
        },
        _ => None,
    })
}

/// Whether a text wraps what a binding gives it with nothing that caps or
/// elides its lines, here or in its component's definition.
fn wraps_unknown_text(found: &Found<'_, '_, '_, '_>, frame: &Frame<'_, '_>) -> bool {
    let all = bindings(frame.object);
    let get = |name: &str| all.iter().find(|(n, _)| n == name).map(|(_, b)| b);
    let not = |b: &Bound<'_, '_>, none: &str| {
        b.boolean() != Some(false) && b.enumeration().is_none_or(|(_, v)| v != none)
    };
    let wraps = ["wrapMode", "wrap"]
        .into_iter()
        .filter_map(get)
        .any(|b| not(b, "NoWrap"));
    let known = get("text").is_none_or(is_literal);
    let inherited = found.inherited(frame);
    let capped = get("elide").is_some_and(|b| not(b, "ElideNone"))
        || get("maximumLineCount").is_some()
        // Only the fits that shrink to the height cap it; `HorizontalFit`
        // shrinks to the width and wraps on below. A mode that is not
        // written out may be either, so it is taken as capping.
        || get("fontSizeMode").is_some_and(|b| {
            b.enumeration()
                .is_none_or(|(_, v)| v == "VerticalFit" || v == "Fit")
        })
        || ["elide", "maximumLineCount", "fontSizeMode"]
            .iter()
            .any(|n| inherited.contains(n));
    wraps && !known && !capped
}

/// Whether a column repeats rows of a model whose length is not written
/// out.
fn repeats_unknown_rows(found: &Found<'_, '_, '_, '_>, object: &LjosObject<'_>) -> bool {
    children(object).into_iter().any(|(child, via)| {
        if via
            .as_deref()
            .is_some_and(|v| v != "contentData" && v != "data")
        {
            return false;
        }
        let frame = Frame {
            object: child,
            index: found.cx.tree.index_of(child),
            via: None,
        };
        found.is(&frame, class::REPEATER)
            && bound(child, &["model"])
                .and_then(|b| b.expression())
                .is_some_and(|e| {
                    !matches!(
                        e.without_parentheses(),
                        Expression::NumericLiteral(_) | Expression::ArrayExpression(_)
                    )
                })
    })
}

fn nested_radius<'a>(found: &mut Found<'_, '_, '_, 'a>, chain: &[Frame<'_, 'a>]) {
    let [.., parent, frame] = chain else { return };
    if frame.via.is_some() || !found.is(parent, class::RECTANGLE) {
        return;
    }
    let fills = bound(frame.object, &["anchors", "fill"])
        .and_then(|b| b.span())
        .is_some_and(|s| found.text(s).trim() == "parent");
    if !fills {
        return;
    }
    let (Some(outer), Some(inner)) = (
        bound(parent.object, &["radius"]).and_then(|b| b.number()),
        bound(frame.object, &["radius"]),
    ) else {
        return;
    };
    let Some(inner_radius) = inner.number() else {
        return;
    };
    if inner_radius <= outer || outer <= 0.0 {
        return;
    }
    found.report(
        inner.at,
        "layout-nested-radius",
        format!(
            "this `Rectangle` has `radius: {inner_radius}` inside a parent of `radius: {outer}`, \
             so its corners poke out of or leave a gap at the parent's; use the parent's radius \
             less the margin, as an inner corner is never rounder than the outer"
        ),
    );
}

pub(super) fn file<'a>(found: &mut Found<'_, '_, '_, 'a>, root: &LjosObject<'a>) {
    let singleton = is_singleton(found.cx.source);
    spacing(found, root);
    if !singleton {
        font_literal(found, root);
    }
}

/// What would lay out the last of `chain` if it is a layout: its parent, or
/// for a `Repeater`'s delegate the object the `Repeater` is in. Any other
/// object a property holds is not a layout's child.
fn placer<'c, 'n, 'a>(
    found: &Found<'_, '_, '_, 'a>,
    chain: &'c [Frame<'n, 'a>],
) -> Option<&'c Frame<'n, 'a>> {
    let [.., parent, frame] = chain else {
        return None;
    };
    if found.is(parent, class::REPEATER) && matches!(frame.via.as_deref(), None | Some("delegate"))
    {
        chain.len().checked_sub(3).map(|i| &chain[i])
    } else if frame.via.is_none() {
        Some(parent)
    } else {
        None
    }
}

fn anchors_in_layout<'a>(found: &mut Found<'_, '_, '_, 'a>, chain: &[Frame<'_, 'a>]) {
    let Some(frame) = chain.last() else { return };
    let Some(layout) = placer(found, chain) else {
        return;
    };
    // `Ljos.Layout`'s arrangements are the compiler's to report
    // (`layout-anchored`), which says what to write instead.
    if !found.is(layout, class::LAYOUT)
        || found.is(layout, class::STACK_LAYOUT)
        || found.is(layout, &["Ljos.Layout.Arrangement"])
    {
        return;
    }
    // A `Repeater` or a non-visual object sits in a layout without being laid
    // out, and so does an item that names another `parent`, here or on its
    // component's root.
    if !found.is(frame, class::ITEM)
        || found.is(frame, class::REPEATER)
        || found.has(frame, &["parent"]).is_some()
    {
        return;
    }
    if let Some((name, b)) = bindings(frame.object)
        .into_iter()
        .find(|(n, _)| ANCHORS.contains(&n.as_str()))
    {
        found.report(
            b.at,
            "layout-anchors-in-layout",
            format!(
                "`{name}` on `{}` directly in `{}`: the layout places it and overrides the \
                 anchor; use `Layout.*` (`Layout.fillWidth`, `Layout.alignment`), or wrap it in \
                 an `Item`",
                found.name(frame),
                found.name(layout)
            ),
        );
    }
}

/// Whether `object` holds content whose size is not known when it is written.
fn dynamic_content(found: &Found<'_, '_, '_, '_>, object: &LjosObject<'_>) -> bool {
    children(object).into_iter().any(|(child, via)| {
        if via
            .as_deref()
            .is_some_and(|v| v != "contentItem" && v != "contentData")
        {
            return false;
        }
        let frame = Frame {
            object: child,
            index: found.cx.tree.index_of(child),
            via: None,
        };
        let changes = found.is(&frame, class::VIEW)
            || found.is(&frame, class::REPEATER)
            || found.is(&frame, class::LOADER)
            || found.is(&frame, class::TEXT)
                && bound(child, &["text"]).is_some_and(|b| !is_literal(&b));
        changes || dynamic_content(found, child)
    })
}

/// A value written out, a `qsTr` of one included: what it says is known.
fn is_literal(b: &Bound<'_, '_>) -> bool {
    match b.expression().map(|e| e.without_parentheses()) {
        Some(Expression::StringLiteral(_) | Expression::NumericLiteral(_)) => true,
        Some(Expression::TemplateLiteral(t)) => t.expressions.is_empty(),
        Some(Expression::CallExpression(c)) => {
            matches!(&c.callee, Expression::Identifier(id) if id.name.starts_with("qsTr") || id.name == "qsTrId")
                && c.arguments.len() == 1
                && matches!(
                    c.arguments[0].as_expression(),
                    Some(Expression::StringLiteral(_))
                )
        }
        _ => false,
    }
}

fn fixed_size<'a>(found: &mut Found<'_, '_, '_, 'a>, frame: &Frame<'_, 'a>) {
    if found.is(frame, class::MENU)
        || found.is(frame, class::TOOL_TIP)
        || found.is(frame, class::DRAWER)
    {
        return;
    }
    let (Some(width), Some(height)) = (
        bound(frame.object, &["width"]),
        bound(frame.object, &["height"]),
    ) else {
        return;
    };
    let (Some(w), Some(h)) = (width.number(), height.number()) else {
        return;
    };
    if !dynamic_content(found, frame.object) {
        return;
    }
    found.report(
        width.at,
        "layout-fixed-size",
        format!(
            "`{}` is {w}×{h} whatever it holds, and what it holds changes: larger text or a \
             longer translation is cut off; bind its size to the content's implicit size, \
             within a maximum",
            found.name(frame)
        ),
    );
}

fn unbounded<'a>(found: &mut Found<'_, '_, '_, 'a>, frame: &Frame<'_, 'a>) {
    let Some(text) = bound(frame.object, &["text"]) else {
        return;
    };
    if is_literal(&text) {
        return;
    }
    let all = bindings(frame.object);
    let has = |name: &str| all.iter().any(|(n, _)| n == name);
    let fill_width = all
        .iter()
        .any(|(n, b)| n == "Layout.fillWidth" && b.boolean() == Some(true));
    let bounded = BOUNDED_WIDTH
        .iter()
        .filter(|n| **n != "Layout.fillWidth")
        .any(|n| has(n))
        || fill_width
        || has("anchors.left") && has("anchors.right");
    // A component that wraps or elides in its definition does so for
    // every instance.
    let inherited = found.inherited(frame);
    if !bounded || FITS.iter().any(|n| has(n) || inherited.contains(n)) {
        return;
    }
    found.report(
        text.at,
        "text-unbounded-dynamic",
        format!(
            "`{}` shows text from a binding in a box of bounded width, with neither `elide` \
             nor `wrapMode`: a long value runs out of the box; set `elide: Text.ElideRight` (and \
             a tooltip) or `wrapMode: Text.Wrap`",
            found.name(frame)
        ),
    );
}

fn menu_ungrouped<'a>(found: &mut Found<'_, '_, '_, 'a>, frame: &Frame<'_, 'a>) {
    let mut items = 0usize;
    for (child, via) in children(frame.object) {
        if via.as_deref().is_some_and(|v| v != "contentData") {
            continue;
        }
        let f = Frame {
            object: child,
            index: found.cx.tree.index_of(child),
            via: None,
        };
        if found.is(&f, class::MENU_SEPARATOR) || found.is(&f, class::MENU) {
            return;
        }
        // A Repeater or an Instantiator makes items the source cannot count.
        if !(found.is(&f, class::ACTION) || found.is(&f, class::ITEM))
            || found.is(&f, class::REPEATER)
        {
            return;
        }
        items += 1;
    }
    if items > limits::MENU_MAX_UNGROUPED {
        found.report(
            frame.object.type_name.span.start,
            "layout-menu-ungrouped",
            format!(
                "this menu holds {items} items and no separator or submenu (more than {}); \
                 group related items with `MenuSeparator` and move rare ones into a submenu",
                limits::MENU_MAX_UNGROUPED
            ),
        );
    }
}

fn spacing<'a>(found: &mut Found<'_, '_, '_, 'a>, object: &LjosObject<'a>) {
    for (name, b) in bindings(object) {
        if !is_spacing(&name) {
            continue;
        }
        let Some(value) = b.number() else { continue };
        let Some(unit) = found.cx.loader.spacing_unit() else {
            return;
        };
        // Below the unit is a hairline adjustment, not a step of the scale.
        if value.abs() < unit || (value / unit).fract() == 0.0 {
            continue;
        }
        found.report(
            b.at,
            "layout-spacing-scale",
            format!(
                "`{name}: {value}` is not on the spacing scale; use a multiple of {unit} \
                 ({} or {})",
                (value / unit).floor() * unit,
                (value / unit).ceil() * unit
            ),
        );
    }
    for (child, _) in children(object) {
        spacing(found, child);
    }
}

fn font_literal<'a>(found: &mut Found<'_, '_, '_, 'a>, object: &LjosObject<'a>) {
    let frame = Frame {
        object,
        index: found.cx.tree.index_of(object),
        via: None,
    };
    if (found.is(&frame, class::TEXT)
        || found.is(&frame, class::TEXT_INPUT)
        || found.is(&frame, class::CONTROL))
        && let Some(b) = bound(object, &["font", "family"])
        && let Some(family) = b.string()
    {
        found.report(
            b.at,
            "text-font-literal",
            format!(
                "`font.family: \"{family}\"` stops this text following the application's \
                 font; leave it unset, or bind it to the theme's font"
            ),
        );
    }
    for (child, _) in children(object) {
        font_literal(found, child);
    }
}
