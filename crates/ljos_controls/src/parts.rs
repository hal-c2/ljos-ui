//! The parts of a control: the items its `background`, `contentItem`,
//! `indicator` (and a page's `header` and `footer`) properties hold.
//!
//! A part becomes a child of the control, and the control places it:
//! the background fills the control inside the insets, the content item
//! fills it inside the padding. A part that is replaced is taken out of
//! the control and hidden, as Qt does, and gets back the geometry it had.
//!
//! Geometry is put on the part as an override layer of bindings, so the
//! part's own values are untouched underneath and return when it leaves.
//!
//! A style gives each part as a `Component`, and the control makes it
//! when it completes ([`settle_parts`]), unless the application gave its
//! own by then: a part that is replaced is never made.

use std::cell::RefCell;
use std::rc::Rc;

use ljos_engine::{
    Component, Engine, EngineError, ObjectId, OutOfUse, OverrideContent, OverrideId, PropIndex,
    RestoreMode, Value, WriteKind,
};
use ljos_quick::{Item, follows_implicit_size, give_size, is_item, set_parent_item};

use crate::containers::content_item_reached;
use crate::style::is_style_url;
use crate::util::{check, is_a, is_unset, num, object, warn};

/// How a control places a part.
#[derive(Clone, Copy, Debug)]
pub(crate) enum PartKind {
    /// Behind everything, inside the insets, along each axis on which the
    /// part was given neither a position nor a size. The properties are
    /// the owner's left, top, right and bottom inset; an owner without
    /// insets is filled whole.
    Background(Option<[PropIndex; 4]>),
    /// Where the function says (x, y, width, height), whatever the part
    /// says: inside the padding for a control.
    Content(fn(&Engine, ObjectId) -> [f64; 4]),
    /// Across the top, at its own height, above the content.
    Header,
    /// Across the bottom, at its own height, above the content.
    Footer,
    /// Across the control at its own height, as far down as the function
    /// says, with the `z` given: a bar that has another above it, or is
    /// the one above another.
    Across(f64, fn(&Engine, ObjectId) -> f64),
    /// A child of the control; the style places it.
    Free,
}

#[derive(Debug)]
struct Adopted {
    part: ObjectId,
    layers: Vec<(PropIndex, OverrideId)>,
}

/// Makes the item in `control`'s property `prop` a part of the control,
/// now and whenever the property changes.
pub(crate) fn manage_part(
    engine: &Engine,
    control: ObjectId,
    prop: PropIndex,
    kind: PartKind,
) -> Result<(), EngineError> {
    let state: Rc<RefCell<Option<Adopted>>> = Rc::default();
    let now = engine.untrack(|| object(engine, control, prop));
    adopt(engine, control, kind, &state, now)?;
    engine.watch(control, prop, move |e, v| {
        let part = v.as_object().filter(|o| e.is_alive(*o));
        check(e, "part", adopt(e, control, kind, &state, part));
    })?;
    Ok(())
}

fn adopt(
    engine: &Engine,
    control: ObjectId,
    kind: PartKind,
    state: &RefCell<Option<Adopted>>,
    part: Option<ObjectId>,
) -> Result<(), EngineError> {
    let old = state.borrow_mut().take();
    if let Some(old) = old {
        if Some(old.part) == part {
            *state.borrow_mut() = Some(old);
            return Ok(());
        }
        release(engine, old)?;
    }
    let Some(part) = part.filter(|p| is_item(engine, *p)) else {
        return Ok(());
    };
    // A text area attached to a Flickable keeps its background there,
    // so one given later goes straight to where the first one went.
    let parent = match kind {
        PartKind::Background(_) => crate::text_area::background_parent(engine, control),
        _ => control,
    };
    set_parent_item(engine, part, Some(parent))?;
    let mut layers = Vec::new();
    let mut layer = |prop: PropIndex, f: Box<dyn FnMut(&Engine) -> Value>| {
        engine
            .push_override(part, prop, OverrideContent::Binding(f))
            .map(|id| layers.push((prop, id)))
    };
    let unset = |p: PropIndex| is_unset(engine, part, p);
    let c = control;
    match kind {
        PartKind::Background(insets) => {
            let inset = move |e: &Engine, side: usize| insets.map_or(0.0, |i| num(e, c, i[side]));
            // What the background fills: the control, or the Flickable a
            // text area attached to one moved it into.
            // Asked once here, so a background that can never move costs
            // its bindings nothing more.
            let movable = is_a::<crate::text_area::TextArea>(engine, c);
            let host = move |e: &Engine| {
                if movable {
                    crate::text_area::background_host(e, c, part)
                } else {
                    c
                }
            };
            if unset(Item::Z.index) {
                layer(Item::Z.index, Box::new(|_| Value::Real(-1.0)))?;
            }
            if unset(Item::X.index) && follows_implicit_size(engine, part, true) {
                layer(
                    Item::X.index,
                    Box::new(move |e| {
                        Value::Real(inset(e, 0) + crate::swipe_delegate::offset(e, c))
                    }),
                )?;
                layer(
                    Item::WIDTH.index,
                    Box::new(move |e| {
                        Value::Real(num(e, host(e), Item::WIDTH.index) - inset(e, 0) - inset(e, 2))
                    }),
                )?;
            }
            if unset(Item::Y.index) && follows_implicit_size(engine, part, false) {
                layer(Item::Y.index, Box::new(move |e| Value::Real(inset(e, 1))))?;
                layer(
                    Item::HEIGHT.index,
                    Box::new(move |e| {
                        Value::Real(num(e, host(e), Item::HEIGHT.index) - inset(e, 1) - inset(e, 3))
                    }),
                )?;
            }
        }
        PartKind::Content(rect) => {
            give_size(engine, part);
            for (i, prop) in [
                Item::X.index,
                Item::Y.index,
                Item::WIDTH.index,
                Item::HEIGHT.index,
            ]
            .into_iter()
            .enumerate()
            {
                layer(prop, Box::new(move |e| Value::Real(rect(e, c)[i])))?;
            }
        }
        PartKind::Header | PartKind::Footer => {
            if unset(Item::Z.index) {
                layer(Item::Z.index, Box::new(|_| Value::Real(1.0)))?;
            }
            layer(
                Item::WIDTH.index,
                Box::new(move |e| Value::Real(num(e, c, Item::WIDTH.index))),
            )?;
            if matches!(kind, PartKind::Footer) {
                layer(
                    Item::Y.index,
                    Box::new(move |e| {
                        Value::Real(
                            num(e, c, Item::HEIGHT.index) - num(e, part, Item::HEIGHT.index),
                        )
                    }),
                )?;
            }
        }
        PartKind::Across(z, top) => {
            if unset(Item::Z.index) {
                layer(Item::Z.index, Box::new(move |_| Value::Real(z)))?;
            }
            layer(
                Item::WIDTH.index,
                Box::new(move |e| Value::Real(num(e, c, Item::WIDTH.index))),
            )?;
            layer(Item::Y.index, Box::new(move |e| Value::Real(top(e, c))))?;
        }
        PartKind::Free => {}
    }
    *state.borrow_mut() = Some(Adopted { part, layers });
    Ok(())
}

/// Takes a replaced part out of its control.
fn release(engine: &Engine, old: Adopted) -> Result<(), EngineError> {
    if !engine.is_alive(old.part) {
        return Ok(());
    }
    // Said before anything about it changes, its size included: a list in
    // it asks for rows whenever it is laid out, and they are for the new
    // part now.
    if declared_by_style(engine, old.part) {
        // Nothing of the application can reach a part the style made.
        engine.destroy(old.part);
    } else {
        engine.put_out_of_use(old.part, OutOfUse::UntilPlaced);
    }
    for (prop, id) in old.layers {
        // Gone already if something assigned through the layer.
        let _ = engine.remove_override(old.part, prop, id, RestoreMode::BindingOrValue);
    }
    set_parent_item(engine, old.part, None)?;
    engine.write(
        old.part,
        Item::VISIBLE.index,
        Value::Bool(false),
        WriteKind::Imperative,
    )
}

/// `part` was replaced in `control`, which may not have heard of it yet and
/// still has it ([`release`]): for whoever hears first and moves the rows of
/// a list in it.
pub(crate) fn replaced(engine: &Engine, control: ObjectId, part: ObjectId) {
    let holder = ljos_quick::window_root(engine, control).unwrap_or(control);
    if engine.untrack(|| engine.visual_parent(part)) == Some(holder) {
        engine.put_out_of_use(part, OutOfUse::UntilPlaced);
    }
}

pub(crate) fn declared_by_style(engine: &Engine, obj: ObjectId) -> bool {
    engine.declared_at(obj).is_some_and(|l| is_style_url(&l))
}

/// The properties of a control that hold parts, by name: a derived type
/// adds its own to the first two.
const PART_PROPERTIES: [&str; 15] = [
    "background",
    "contentItem",
    "indicator",
    "label",
    "header",
    "footer",
    "arrow",
    "up.indicator",
    "down.indicator",
    "searchIndicator.indicator",
    "clearIndicator.indicator",
    "handle",
    "popup",
    "first.handle",
    "second.handle",
];

/// Makes the parts a style left to be made, and clears away the ones it
/// made that are not used. Call it when the control completes, before
/// anything reads a part.
///
/// A style gives a part as a `Component` (`background: Component {
/// Rectangle {} }`), and the part is made here from it, unless the
/// application gave the control one of its own in the same declaration
/// (`Button { background: Rectangle {} }`): then the property holds the
/// application's, and the style's is never made. Inside the component the
/// ids of the style file are in reach, as they are for a delegate.
///
/// A style that gives a part as the object itself (as Qt's files are
/// written) has it made with the file, whole; such a part that the
/// application replaced is destroyed here.
/// Whether the property is typed `Component`: it holds the component, to
/// make objects from as often as the control needs, and is no part.
fn holds_components(engine: &Engine, control: ObjectId, prop: PropIndex) -> bool {
    engine.meta_of(control).is_some_and(|m| {
        m.property(prop).is_some_and(
            |p| matches!(&p.ty, ljos_engine::TypeTag::Object(Some(n)) if n.as_str() == "Component"),
        )
    })
}

pub(crate) fn settle_parts(engine: &Engine, control: ObjectId) {
    engine.untrack(|| {
        for name in PART_PROPERTIES {
            make_part(engine, control, name);
        }
        let current: Vec<ObjectId> = PART_PROPERTIES
            .iter()
            .filter_map(|name| engine.property_index(control, name).ok())
            .filter_map(|p| object(engine, control, p))
            .collect();
        for child in engine.children(control) {
            if is_item(engine, child)
                && engine.visual_parent(child).is_none()
                && !current.contains(&child)
                && declared_by_style(engine, child)
            {
                engine.destroy(child);
            }
        }
    });
}

/// Makes the part `name` of `control` from the component the style gave,
/// when the property still holds that component.
fn make_part(engine: &Engine, control: ObjectId, name: &str) {
    let Ok(prop) = engine.property_index(control, name) else {
        return;
    };
    if holds_components(engine, control, prop) {
        // A split view's `handle` is what each handle is made from.
        return;
    }
    let Some(component) = object(engine, control, prop).filter(|c| is_a::<Component>(engine, *c))
    else {
        return;
    };
    let made = engine.component_create_owned(component, control, |e, root| {
        // Its bindings may ask for its parent as they first run.
        if is_item(e, root) && is_item(e, control) {
            let put = || set_parent_item(e, root, Some(control));
            check(e, name, crate::taking::without(e, control, put));
        }
    });
    let value = match made {
        Ok(part) => {
            engine.let_scripts_destroy(part);
            Value::Object(part)
        }
        Err(err) => {
            warn(engine, format!("{name}: {err}"));
            Value::Null
        }
    };
    check(
        engine,
        name,
        engine.write_internal(control, prop, value, WriteKind::Initial),
    );
    // The template lives on in what was made of it.
    engine.destroy_now(component);
}

/// Makes the content item of `control` now, from the component the style
/// gave or, in a control that makes its own, without one: something is to
/// go in it before the control completes. One that is made stays.
pub(crate) fn make_content_part(engine: &Engine, control: ObjectId) {
    engine.untrack(|| {
        make_part(engine, control, "contentItem");
        check(engine, "contentItem", content_item_reached(engine, control));
    });
}

/// A member written through a part (`popup.width: 77`,
/// `background.opacity: 0.5`) is the part's, so the part the style gave
/// is made then rather than when the control completes, and so is the
/// content item of a control that makes its own.
pub(crate) fn register(engine: &Engine, metas: &[&'static ljos_engine::MetaObject]) {
    for meta in metas {
        engine.register_made_when_reached(meta, |e, control, name| {
            if PART_PROPERTIES.contains(&name) {
                if name == "contentItem" {
                    make_content_part(e, control);
                } else {
                    e.untrack(|| make_part(e, control, name));
                }
            } else if name == "swipe" {
                e.untrack(|| crate::swipe_delegate::make_swipe(e, control));
            }
        });
    }
}
