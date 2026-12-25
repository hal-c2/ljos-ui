//! `Material` of `Ljos.Controls.Material`: Material's adapter of
//! `Appearance` (docs/DIALECT.md §4.16, [`crate::appearance`]), and the
//! members that are Material's alone.
//!
//! An item that gives a member of `Appearance`, or a container's ground
//! (`Material.surfaceContainer`), is drawn, with what is in it, by a
//! `MaterialScheme` of its own: its seed is the accent, its theme light or
//! dark as the appearance is, and the ground and the colour on it laid
//! over what it derives where an item gives them. What no item gives is
//! the application's `MaterialTheme`'s. `Material.scheme` is the scheme an
//! item is drawn with, and what the style's controls read their roles
//! from.
//!
//! `Material.dark`, `.seed`, `.surface` and `.onSurface` are Appearance's
//! `dark`, `accent`, `surface` and `onSurface` for a release: given, they
//! are read as those; not given, they read as the scheme the item is
//! drawn with. `elevation` is an item's own.
//!
//! The walk up is the compat style's ([`crate::style`]): the same items
//! above an item, the same note of the items it went past bare.

use std::cell::{Cell, RefCell};

use ljos_engine::{
    Color, Engine, LjosObject, LjosType, MetaRef, ObjectId, OverrideContent, OverrideId, PropIndex,
    Provenance, QtObject, RestoreMode, Value, Version,
};

use crate::appearance::{self, given};
use crate::style::{above, given_where_passed, passed_bare, read_style_epoch};

/// The module's name, as a file imports it.
pub const MODULE: &str = "Ljos.Controls.Material";

/// The scheme's file in the component library.
const SCHEME_KEY: &str = "Ljos/Controls/Material/MaterialScheme";

/// `Material` (`Ljos.Controls.Material`): attaches [`MaterialScope`].
#[derive(Debug, Default, LjosObject)]
#[ljos(
    module = "Ljos.Controls.Material",
    name = "Material",
    attached = MaterialScope,
    uncreatable
)]
pub struct MaterialScopeType {}

/// What `Material.` attaches to an object of Ljós's Material API.
///
/// `surfaceContainer` is a container's ground an item may set over what
/// the scheme derives, the role Qt's `Material.primary` is
/// (`QtQuick/Controls/Material/impl/README.md`); it reads what it is where
/// it is not set. `dark`, `seed`, `surface` and `onSurface` are
/// Appearance's for a release. `scheme` is the scheme the item is drawn
/// with.
#[derive(Debug, Default, LjosObject)]
#[ljos(name = "MaterialScope")]
pub struct MaterialScope {
    #[ljos(base)]
    pub object: QtObject,
    #[ljos(notify)]
    pub dark: bool,
    #[ljos(notify)]
    pub seed: Color,
    #[ljos(notify)]
    pub surface: Color,
    #[ljos(notify)]
    pub on_surface: Color,
    #[ljos(notify)]
    pub surface_container: Color,
    /// How high the item stands, in dp: the shadow Material draws under
    /// it. An item's own, as Qt's `Material.elevation` is.
    #[ljos(notify)]
    pub elevation: i32,
    #[ljos(readonly, notify, object = "MaterialScheme")]
    pub scheme: Option<ObjectId>,

    /// The scheme of its own, made the first time the item sets a value.
    #[ljos(skip)]
    own: Cell<Option<ObjectId>>,
    /// The role values laid over its scheme's, by [`ROLES`].
    #[ljos(skip)]
    laid: RefCell<[Option<(Color, OverrideId)>; 3]>,
}

/// The roles an item may set, and their names on a scheme.
const ROLES: [(PropIndex, &str); 3] = [
    (MaterialScope::SURFACE.index, "surface"),
    (MaterialScope::ON_SURFACE.index, "onSurface"),
    (MaterialScope::SURFACE_CONTAINER.index, "surfaceContainer"),
];

/// What an author may give an attached object that its item's scope
/// reads.
const GIVEN: [PropIndex; 5] = [
    MaterialScope::DARK.index,
    MaterialScope::SEED.index,
    MaterialScope::SURFACE.index,
    MaterialScope::ON_SURFACE.index,
    MaterialScope::SURFACE_CONTAINER.index,
];

fn attacher() -> MetaRef {
    MetaRef::Static(MaterialScopeType::static_meta())
}

fn color(v: &Value) -> Option<Color> {
    match v {
        Value::Color(c) => Some(*c),
        _ => None,
    }
}

/// The application's scheme, `MaterialTheme`.
#[derive(Default)]
struct Theme(Cell<Option<ObjectId>>);

fn theme(engine: &Engine) -> Option<ObjectId> {
    let slot = engine.extension::<Theme>();
    if let Some(t) = slot.0.get().filter(|t| engine.is_alive(*t)) {
        return Some(t);
    }
    // Tracked, as `Colors` is read for Appearance: a scheme that could not
    // be made is tried again, and what read it is told.
    let t = engine.singleton_by_name(MODULE, "MaterialTheme");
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

/// Whether `item` is drawn by a scheme of its own: it gives a member of
/// `Appearance` (or one of Material's aliases of them), or a container's
/// ground. A walk notes the items it passes bare, so that a value given
/// there later makes it look again.
fn is_scope(engine: &Engine, item: ObjectId) -> bool {
    if appearance::sets_any_noting(engine, item) {
        return true;
    }
    match engine.existing_attached_object(item, &attacher()) {
        None => {
            passed_bare::<MaterialScope>(engine, item);
            false
        }
        Some(a) => given(engine, a, MaterialScope::SURFACE_CONTAINER.index),
    }
}

/// The container's ground the nearest item from `item` up gives.
fn container_given(engine: &Engine, item: ObjectId) -> Option<Color> {
    let meta = attacher();
    let mut cur = Some(item);
    for _ in 0..crate::util::DEPTH {
        let p = cur.filter(|p| engine.is_alive(*p))?;
        match engine.existing_attached_object(p, &meta) {
            None => passed_bare::<MaterialScope>(engine, p),
            Some(a) if given(engine, a, MaterialScope::SURFACE_CONTAINER.index) => {
                return color(&engine.read(a, MaterialScope::SURFACE_CONTAINER.index));
            }
            Some(_) => {}
        }
        cur = above(engine, p);
    }
    None
}

/// The scheme of the nearest scope above `item`: its own Material
/// attached object's, made if the item gives only `Appearance`.
fn scope_scheme_above(engine: &Engine, item: ObjectId) -> Option<ObjectId> {
    let mut cur = above(engine, item);
    for _ in 0..crate::util::DEPTH {
        let p = cur.filter(|p| engine.is_alive(*p))?;
        if is_scope(engine, p) {
            let a = match engine.existing_attached_object(p, &attacher()) {
                Some(a) => a,
                None => engine
                    .untrack(|| engine.attached_object(p, &attacher()))
                    .ok()?,
            };
            return match engine.read(a, MaterialScope::SCHEME.index) {
                Value::Object(s) if engine.is_alive(s) => Some(s),
                _ => None,
            };
        }
        cur = above(engine, p);
    }
    None
}

fn sync(engine: &Engine, att: ObjectId) {
    read_style_epoch::<MaterialScope>(engine);
    let Some(item) = engine.owner(att) else {
        return;
    };
    let Some(theme) = theme(engine) else {
        return;
    };
    let scheme = if is_scope(engine, item) {
        let Some(s) = own_scheme(engine, att) else {
            return;
        };
        // What no item gives is the window scheme's, which follows
        // `Colors` unless the app sets it.
        let g = appearance::resolve_given(engine, item);
        let dark = g
            .dark
            .map_or_else(|| read_named(engine, theme, "dark"), Value::Bool);
        let seed = g
            .accent
            .map_or_else(|| read_named(engine, theme, "seed"), Value::Color);
        let dense = read_named(engine, theme, "dense");
        let roles = [g.surface, g.on_surface, container_given(engine, item)];
        engine.untrack(|| {
            set_named(engine, s, "dark", dark);
            set_named(engine, s, "seed", seed);
            set_named(engine, s, "dense", dense);
            lay_roles(engine, att, s, roles);
        });
        s
    } else {
        scope_scheme_above(engine, item).unwrap_or(theme)
    };
    let _ = crate::util::set_derived(
        engine,
        att,
        MaterialScope::SCHEME.index,
        Value::Object(scheme),
    );

    // What the item does not set reads as what it is drawn with.
    for (prop, name) in [
        (MaterialScope::DARK.index, "dark"),
        (MaterialScope::SEED.index, "seed"),
    ]
    .into_iter()
    .chain(ROLES)
    {
        if !given(engine, att, prop) {
            let v = read_named(engine, scheme, name);
            let _ = crate::util::set_derived(engine, att, prop, v);
        }
    }
}

/// The scheme of `att`'s own, made the first time it is asked for. It is
/// `att`'s, and goes with it.
fn own_scheme(engine: &Engine, att: ObjectId) -> Option<ObjectId> {
    let made = engine
        .with::<MaterialScope, _>(att, |m| m.own.get())
        .ok()
        .flatten()
        .filter(|s| engine.is_alive(*s));
    if made.is_some() {
        return made;
    }
    let s = engine
        .untrack(|| engine.create_from_url(SCHEME_KEY, Some(att), Vec::new()))
        .ok()?;
    let _ = engine.with::<MaterialScope, _>(att, |m| m.own.set(Some(s)));
    Some(s)
}

/// Lays the role values `roles` over what the scheme `s` derives, and
/// takes away the ones no longer given, so that the scheme derives those
/// again.
fn lay_roles(engine: &Engine, att: ObjectId, s: ObjectId, roles: [Option<Color>; 3]) {
    let laid = engine
        .with::<MaterialScope, _>(att, |m| *m.laid.borrow())
        .unwrap_or_default();
    let mut now = laid;
    for (i, (_, name)) in ROLES.iter().enumerate() {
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
    let _ = engine.with::<MaterialScope, _>(att, |m| *m.laid.borrow_mut() = now);
}

/// Registers `Material` in `Ljos.Controls.Material`, and what makes each
/// attached object follow the items above it.
pub fn register(engine: &Engine) {
    engine.register_type(
        MODULE,
        Version::new(1, 0),
        MetaRef::Static(MaterialScopeType::static_meta()),
    );
    engine.on_attached_created_of::<MaterialScope>(|e, _owner, att| {
        for prop in GIVEN {
            let _ = e.watch(att, prop, move |e, _| {
                if matches!(
                    e.given_provenance(att, prop),
                    Some(Provenance::Assigned | Provenance::Bound)
                ) {
                    given_where_passed::<MaterialScope>(e, att);
                    appearance::given_here(e, att);
                }
            });
        }
        // The binding that first reads `control.Material` made this object
        // and reads its `scheme` straight after. Inside a batch (a
        // Repeater's delegate, a file that sets a member of the style's
        // `font` group) a queued effect would not have run yet, and the
        // binding would read a null scheme (#1370, #1371).
        let _ = e.effect_now_in(att, move |e| sync(e, att));
        true
    });
}
