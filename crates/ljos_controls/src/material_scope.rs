//! `Material` of `Ljos.Controls.Material`: the Material 3 theme an item
//! sets for itself and what is in it (docs/DIALECT.md §4.16).
//!
//! `Material.dark`, `Material.seed` and the roles `surface`, `onSurface`
//! and `surfaceContainer` are given on an item, or taken from the item it
//! is in, as a font is; what no item sets is the application's
//! `MaterialTheme`'s. An item that sets one is drawn, with what is in it,
//! by a `MaterialScheme` of its own, which derives its roles again from
//! its seed and theme; `Material.scheme` is the scheme an item is drawn
//! with, and what the style's controls read their roles from.
//!
//! The walk up is the compat style's ([`crate::style`]): the same items
//! above an item, the same note of the items it went past bare.

use std::cell::{Cell, RefCell};

use ljos_engine::{
    Color, Engine, LjosObject, LjosType, MetaRef, ObjectId, OverrideContent, OverrideId, PropIndex,
    Provenance, RestoreMode, Value, Version,
};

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
/// `dark` and `seed` are the scheme's inputs, and `surface`, `onSurface`
/// and `surfaceContainer` the roles an item may set over what the scheme
/// derives: the ground, the content on it and a container's ground, the
/// roles Qt's `Material.background`, `foreground` and `primary` are
/// (`QtQuick/Controls/Material/impl/README.md`). Each reads what it is
/// where it is not set. `scheme` is the scheme the item is drawn with.
#[derive(Debug, Default, LjosObject)]
#[ljos(name = "MaterialScope")]
pub struct MaterialScope {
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

/// What an author may give an attached object.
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

fn given(engine: &Engine, att: ObjectId, prop: PropIndex) -> bool {
    matches!(
        engine.provenance_tracked(att, prop),
        Some(Provenance::Assigned | Provenance::Bound)
    )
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
    let t = engine.untrack(|| engine.singleton_by_name(MODULE, "MaterialTheme"));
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

/// What is above `att`'s item: the scheme of the nearest item that sets
/// a value, and the roles items above set, nearest first. A walk for an
/// item that sets nothing stops at that scheme; one for an item that
/// sets a value goes on for the roles it does not set.
fn above_att(engine: &Engine, att: ObjectId, own_roles: [bool; 3], scope: bool) -> Above {
    let meta = attacher();
    let mut found = Above::default();
    let mut cur = engine.owner(att).and_then(|o| above(engine, o));
    for _ in 0..crate::util::DEPTH {
        let Some(p) = cur.filter(|p| engine.is_alive(*p)) else {
            break;
        };
        match engine.existing_attached_object(p, &meta) {
            None => passed_bare::<MaterialScope>(engine, p),
            Some(a) if GIVEN.iter().any(|g| given(engine, a, *g)) => {
                if found.scheme.is_none()
                    && let Value::Object(s) = engine.read(a, MaterialScope::SCHEME.index)
                    && engine.is_alive(s)
                {
                    found.scheme = Some(s);
                    if !scope {
                        break;
                    }
                }
                for (i, (prop, _)) in ROLES.iter().enumerate() {
                    if !own_roles[i] && found.roles[i].is_none() && given(engine, a, *prop) {
                        found.roles[i] = color(&engine.read(a, *prop));
                    }
                }
                let open = (0..3).any(|i| !own_roles[i] && found.roles[i].is_none());
                if found.scheme.is_some() && !open {
                    break;
                }
            }
            Some(_) => {}
        }
        cur = above(engine, p);
    }
    found
}

#[derive(Default)]
struct Above {
    scheme: Option<ObjectId>,
    roles: [Option<Color>; 3],
}

fn sync(engine: &Engine, att: ObjectId) {
    read_style_epoch::<MaterialScope>(engine);
    let own_dark = given(engine, att, MaterialScope::DARK.index);
    let own_seed = given(engine, att, MaterialScope::SEED.index);
    let own_roles = ROLES.map(|(prop, _)| given(engine, att, prop));
    let scope = own_dark || own_seed || own_roles.iter().any(|r| *r);
    let found = above_att(engine, att, own_roles, scope);
    let Some(base) = found.scheme.or_else(|| theme(engine)) else {
        return;
    };

    let scheme = if scope {
        let Some(s) = own_scheme(engine, att) else {
            return;
        };
        let dark = if own_dark {
            engine.read(att, MaterialScope::DARK.index)
        } else {
            read_named(engine, base, "dark")
        };
        let seed = if own_seed {
            engine.read(att, MaterialScope::SEED.index)
        } else {
            read_named(engine, base, "seed")
        };
        let dense = read_named(engine, base, "dense");
        let roles: [Option<Color>; 3] = std::array::from_fn(|i| {
            if own_roles[i] {
                color(&engine.read(att, ROLES[i].0))
            } else {
                found.roles[i]
            }
        });
        engine.untrack(|| {
            set_named(engine, s, "dark", dark);
            set_named(engine, s, "seed", seed);
            set_named(engine, s, "dense", dense);
            lay_roles(engine, att, s, roles);
        });
        s
    } else {
        base
    };
    let _ = crate::util::set_derived(
        engine,
        att,
        MaterialScope::SCHEME.index,
        Value::Object(scheme),
    );

    // What the item does not set reads as what it is drawn with.
    if !own_dark {
        let v = read_named(engine, scheme, "dark");
        let _ = crate::util::set_derived(engine, att, MaterialScope::DARK.index, v);
    }
    if !own_seed {
        let v = read_named(engine, scheme, "seed");
        let _ = crate::util::set_derived(engine, att, MaterialScope::SEED.index, v);
    }
    for (i, (prop, name)) in ROLES.iter().enumerate() {
        if !own_roles[i] {
            let v = read_named(engine, scheme, name);
            let _ = crate::util::set_derived(engine, att, *prop, v);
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
                    e.provenance(att, prop),
                    Some(Provenance::Assigned | Provenance::Bound)
                ) {
                    given_where_passed::<MaterialScope>(e, att);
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
