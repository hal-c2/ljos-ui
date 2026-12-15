//! A look's adapter of `Appearance` (docs/DIALECT.md §4.16,
//! [`crate::appearance`]) for the looks whose controls draw with a scheme
//! of roles: Fluent, Windows, iOS and macOS in `ljos_styles`.
//!
//! An item that gives a member of `Appearance` is drawn, with what is in
//! it, by a scheme of the look's own: its light or dark, contrast and
//! accent are the appearance's, and the ground and the colour on it laid
//! over what it derives where an item gives them. What no item gives is
//! the application's scheme's, the look's theme singleton (`FluentTheme`,
//! …). The look's attached object (`FluentLook.scheme`, in the look's
//! `.impl` module, as the look has no attached API of its own) is the
//! scheme an item is drawn with, and what the look's controls read their
//! roles from.
//!
//! The walk up is Material's ([`crate::material_scope`]): the same items
//! above an item, the same note of the items it went past bare, which
//! [`appearance`] keeps.

use std::cell::{Cell, RefCell};
use std::marker::PhantomData;

use ljos_engine::{
    Color, Engine, LjosType, MetaRef, ObjectId, OverrideContent, OverrideId, PropIndex,
    RestoreMode, Value, Version,
};

use crate::appearance;
use crate::style::above;

/// What tells one look's adapter from another's: where its scheme is and
/// what its roles are called.
#[derive(Debug)]
pub struct Look {
    /// The look's module, which has its theme singleton.
    pub module: &'static str,
    /// The module its attacher is registered in.
    pub attached_module: &'static str,
    /// The theme singleton, the application's scheme.
    pub theme: &'static str,
    /// The scheme's file in the component library.
    pub scheme_key: &'static str,
    /// The scheme's member that is the accent.
    pub accent: &'static str,
    /// The scheme's role an item's `Appearance.surface` is laid over.
    pub surface: &'static str,
    /// The scheme's role an item's `Appearance.onSurface` is laid over.
    pub on_surface: &'static str,
}

/// What a look's attached object keeps besides its `scheme`.
#[derive(Debug, Default)]
pub struct LookState {
    /// The scheme of its own, made the first time the item sets a value.
    own: Cell<Option<ObjectId>>,
    /// The ground and the colour on it laid over its scheme's.
    laid: RefCell<[Option<(Color, OverrideId)>; 2]>,
}

/// A look's attached object: its readonly `scheme`, and its
/// [`LookState`].
pub trait LookScope: LjosType + 'static {
    /// The look.
    const LOOK: &'static Look;
    /// The `scheme` property.
    const SCHEME_PROP: PropIndex;
    /// The type that attaches it.
    fn attacher() -> MetaRef;
    /// Its state.
    fn state(&self) -> &LookState;
}

/// The application's scheme, the look's theme singleton.
struct Theme<S>(Cell<Option<ObjectId>>, PhantomData<fn() -> S>);

impl<S> Default for Theme<S> {
    fn default() -> Self {
        Self(Cell::new(None), PhantomData)
    }
}

fn theme<S: LookScope>(engine: &Engine) -> Option<ObjectId> {
    let slot = engine.extension::<Theme<S>>();
    if let Some(t) = slot.0.get().filter(|t| engine.is_alive(*t)) {
        return Some(t);
    }
    let t = engine.untrack(|| engine.singleton_by_name(S::LOOK.module, S::LOOK.theme));
    slot.0.set(t);
    t
}

fn read_named(engine: &Engine, obj: ObjectId, name: &str) -> Value {
    engine
        .find_property(obj, name)
        .map_or(Value::Undefined, |p| engine.read(obj, p))
}

fn set_named(engine: &Engine, obj: ObjectId, name: &str, v: Value) {
    if let Some(p) = engine.find_property(obj, name) {
        let _ = crate::util::set_derived(engine, obj, p, v);
    }
}

/// The scheme of the nearest item above `item` that gives a member of
/// `Appearance`: its own attached object's, made if it has none yet.
fn scope_scheme_above<S: LookScope>(engine: &Engine, item: ObjectId) -> Option<ObjectId> {
    let mut cur = above(engine, item);
    for _ in 0..crate::util::DEPTH {
        let p = cur.filter(|p| engine.is_alive(*p))?;
        if appearance::sets_any_noting(engine, p) {
            let a = match engine.existing_attached_object(p, &S::attacher()) {
                Some(a) => a,
                None => engine
                    .untrack(|| engine.attached_object(p, &S::attacher()))
                    .ok()?,
            };
            return match engine.read(a, S::SCHEME_PROP) {
                Value::Object(s) if engine.is_alive(s) => Some(s),
                _ => None,
            };
        }
        cur = above(engine, p);
    }
    None
}

fn sync<S: LookScope>(engine: &Engine, att: ObjectId) {
    let Some(item) = engine.owner(att) else {
        return;
    };
    let Some(theme) = theme::<S>(engine) else {
        return;
    };
    let look = S::LOOK;
    let scheme = if appearance::sets_any_noting(engine, item) {
        let Some(s) = own_scheme::<S>(engine, att) else {
            return;
        };
        // What no item gives is the window scheme's, which follows
        // `Colors` unless the app sets it.
        let g = appearance::resolve_given(engine, item);
        let dark = g
            .dark
            .map_or_else(|| read_named(engine, theme, "dark"), Value::Bool);
        let high = g
            .high_contrast
            .map_or_else(|| read_named(engine, theme, "highContrast"), Value::Bool);
        let accent = g
            .accent
            .map_or_else(|| read_named(engine, theme, look.accent), Value::Color);
        engine.untrack(|| {
            set_named(engine, s, "dark", dark);
            set_named(engine, s, "highContrast", high);
            set_named(engine, s, look.accent, accent);
            lay_roles::<S>(engine, att, s, [g.surface, g.on_surface]);
        });
        s
    } else {
        scope_scheme_above::<S>(engine, item).unwrap_or(theme)
    };
    let _ = crate::util::set_derived(engine, att, S::SCHEME_PROP, Value::Object(scheme));
}

/// The scheme of `att`'s own, made the first time it is asked for. It is
/// `att`'s, and goes with it.
fn own_scheme<S: LookScope>(engine: &Engine, att: ObjectId) -> Option<ObjectId> {
    let made = engine
        .with::<S, _>(att, |m| m.state().own.get())
        .ok()
        .flatten()
        .filter(|s| engine.is_alive(*s));
    if made.is_some() {
        return made;
    }
    let s = engine
        .untrack(|| engine.create_from_url(S::LOOK.scheme_key, Some(att), Vec::new()))
        .ok()?;
    let _ = engine.with::<S, _>(att, |m| m.state().own.set(Some(s)));
    Some(s)
}

/// Lays the ground and the colour on it, `roles`, over what the scheme
/// `s` derives, and takes away the ones no longer given, so that the
/// scheme derives those again.
fn lay_roles<S: LookScope>(engine: &Engine, att: ObjectId, s: ObjectId, roles: [Option<Color>; 2]) {
    let laid = engine
        .with::<S, _>(att, |m| *m.state().laid.borrow())
        .unwrap_or_default();
    let mut now = laid;
    for (i, name) in [S::LOOK.surface, S::LOOK.on_surface]
        .into_iter()
        .enumerate()
    {
        if laid[i].map(|(c, _)| c) == roles[i] {
            continue;
        }
        let Some(prop) = engine.find_property(s, name) else {
            continue;
        };
        if let Some((_, id)) = laid[i] {
            let _ = engine.remove_override(s, prop, id, RestoreMode::BindingOrValue);
        }
        now[i] = roles[i].and_then(|c| {
            engine
                .push_override(s, prop, OverrideContent::Value(Value::Color(c)))
                .ok()
                .map(|id| (c, id))
        });
    }
    let _ = engine.with::<S, _>(att, |m| *m.state().laid.borrow_mut() = now);
}

/// Registers the look's attacher in its `.impl` module, and what makes
/// each attached object follow the items above it.
pub fn register<S: LookScope>(engine: &Engine) {
    engine.register_type(S::LOOK.attached_module, Version::new(1, 0), S::attacher());
    engine.on_attached_created_of::<S>(|e, _owner, att| {
        // The object is made by the first read of it, often a control's
        // binding evaluated while the control is made, in a batch. An effect
        // that waited for the batch's end would let that read see no
        // `scheme` (`font.pixelSize: control.MacOSLook.scheme.fontSize`
        // threw on null), so its first run is now.
        let _ = e.effect_now_in(att, move |e| sync::<S>(e, att));
        true
    });
}
