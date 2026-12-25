//! `Appearance` of `Ljos.Design`: what an app asks of a subtree in every
//! look (docs/DIALECT.md §4.16, issue #1260): light or dark, an accent,
//! more contrast, and the ground and the colour on it.
//!
//! Each member is given on an item or taken from the item it is in, as a
//! font is; what no item gives is the window's, `Colors` of `Ljos.Design`,
//! which follows the platform. An item that gives one is a scope: a look
//! draws it and what is in it by a scheme of its own, made from what
//! [`resolve_given`] finds. A member given on an item stays given below
//! it, however dark an item between makes it.
//!
//! Every `Ljos.Controls*` module exports `Appearance` too, so that a file
//! that imports a look writes it without importing `Ljos.Design`. Each
//! look is an adapter: it reads [`resolve_given`] and keeps for itself
//! only what is its own (Material's `surfaceContainer` and `elevation`).
//!
//! `Material.dark`, `.seed`, `.surface` and `.onSurface` were Material's
//! before every look had them. For a release they are read here as
//! Appearance's (`ljos check` warns on them), so that an app moves to
//! `Appearance` file by file.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;

use ljos_design::color::Srgb;
use ljos_design::module::HUE_STEP;
use ljos_design::palette::{Contrast, Scheme, Seed, palette};
use ljos_engine::{
    Color, Engine, LjosObject, LjosType, MetaRef, ObjectId, PropIndex, Provenance, QtObject, Value,
    Version,
};

use crate::material_scope::{MaterialScope, MaterialScopeType};
use crate::style::{above, bump_style_epoch, given_where_passed, passed_bare, read_style_epoch};

/// `Appearance`'s home module.
pub const MODULE: &str = "Ljos.Design";

/// `Appearance` (`Ljos.Design`): attaches [`AppearanceScope`].
#[derive(Debug, Default, LjosObject)]
#[ljos(
    module = "Ljos.Design",
    name = "Appearance",
    attached = AppearanceScope,
    uncreatable
)]
pub struct AppearanceType {}

/// What `Appearance.` attaches to an object.
///
/// Each member reads what it is where it is not given: the nearest
/// item's that gives it, else the window's. `surface` and `onSurface`
/// no item gives are derived from the rest, as `Colors.canvas` and
/// `Colors.text` are.
#[derive(Debug, Default, LjosObject)]
#[ljos(name = "AppearanceScope")]
pub struct AppearanceScope {
    #[ljos(base)]
    pub object: QtObject,
    #[ljos(notify)]
    pub dark: bool,
    #[ljos(notify)]
    pub accent: Color,
    #[ljos(notify)]
    pub high_contrast: bool,
    #[ljos(notify)]
    pub surface: Color,
    #[ljos(notify)]
    pub on_surface: Color,
}

/// A member of `Appearance`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Member {
    Dark,
    Accent,
    HighContrast,
    Surface,
    OnSurface,
}

impl Member {
    pub const ALL: [Member; 5] = [
        Member::Dark,
        Member::Accent,
        Member::HighContrast,
        Member::Surface,
        Member::OnSurface,
    ];

    fn prop(self) -> PropIndex {
        match self {
            Member::Dark => AppearanceScope::DARK.index,
            Member::Accent => AppearanceScope::ACCENT.index,
            Member::HighContrast => AppearanceScope::HIGH_CONTRAST.index,
            Member::Surface => AppearanceScope::SURFACE.index,
            Member::OnSurface => AppearanceScope::ON_SURFACE.index,
        }
    }

    /// Material's member that stands for it for a release, if one does.
    fn material_alias(self) -> Option<PropIndex> {
        match self {
            Member::Dark => Some(MaterialScope::DARK.index),
            Member::Accent => Some(MaterialScope::SEED.index),
            Member::Surface => Some(MaterialScope::SURFACE.index),
            Member::OnSurface => Some(MaterialScope::ON_SURFACE.index),
            Member::HighContrast => None,
        }
    }
}

/// The members items give, from an item up: the nearest item's value of
/// each, or `None` where no item gives it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Given {
    pub dark: Option<bool>,
    pub accent: Option<Color>,
    pub high_contrast: Option<bool>,
    pub surface: Option<Color>,
    pub on_surface: Option<Color>,
}

impl Given {
    fn has(&self, m: Member) -> bool {
        match m {
            Member::Dark => self.dark.is_some(),
            Member::Accent => self.accent.is_some(),
            Member::HighContrast => self.high_contrast.is_some(),
            Member::Surface => self.surface.is_some(),
            Member::OnSurface => self.on_surface.is_some(),
        }
    }

    fn take(&mut self, m: Member, v: &Value) {
        match m {
            Member::Dark => self.dark = Some(v.to_boolean()),
            Member::HighContrast => self.high_contrast = Some(v.to_boolean()),
            Member::Accent => self.accent = color(v),
            Member::Surface => self.surface = color(v),
            Member::OnSurface => self.on_surface = color(v),
        }
    }

    fn full(&self) -> bool {
        Member::ALL.iter().all(|m| self.has(*m))
    }

    /// Whether anything that makes a scheme of its own is given: light
    /// or dark, the accent or the contrast.
    pub fn any_scheme_input(&self) -> bool {
        self.dark.is_some() || self.accent.is_some() || self.high_contrast.is_some()
    }

    pub fn any(&self) -> bool {
        Member::ALL.iter().any(|m| self.has(*m))
    }
}

pub(crate) fn attacher() -> MetaRef {
    MetaRef::Static(AppearanceType::static_meta())
}

fn material_attacher() -> MetaRef {
    MetaRef::Static(MaterialScopeType::static_meta())
}

/// Whether the author gave `prop` of `att`, and it is a scope of it: a
/// value or a binding, under any animation over it. A `Behavior` animates
/// what the author gave; what `sync` derives is not given however it moves.
pub(crate) fn given(engine: &Engine, att: ObjectId, prop: PropIndex) -> bool {
    matches!(
        engine.given_provenance_tracked(att, prop),
        Some(Provenance::Assigned | Provenance::Bound)
    )
}

fn color(v: &Value) -> Option<Color> {
    match v {
        Value::Color(c) => Some(*c),
        _ => None,
    }
}

/// What `item` itself gives, by `Appearance` or Material's aliases.
pub fn given_on(engine: &Engine, item: ObjectId) -> Given {
    let mut found = Given::default();
    take_from(engine, item, &mut found, false);
    found
}

/// Whether `item` gives any member of `Appearance`, by itself or by
/// Material's aliases: whether it is a scope.
pub fn sets_any(engine: &Engine, item: ObjectId) -> bool {
    given_on(engine, item).any()
}

/// [`sets_any`] for a walk: an item it passes bare is noted, so that a
/// value given there later makes the walk look again.
pub(crate) fn sets_any_noting(engine: &Engine, item: ObjectId) -> bool {
    read_style_epoch::<AppearanceScope>(engine);
    let mut found = Given::default();
    take_from(engine, item, &mut found, true);
    found.any()
}

/// [`given_on`] for a look's walk ([`crate::style`]'s Universal): an
/// item it passes bare is noted, so that a value given there later makes
/// the walk look again.
pub(crate) fn given_on_noting(engine: &Engine, item: ObjectId) -> Given {
    read_style_epoch::<AppearanceScope>(engine);
    let mut found = Given::default();
    take_from(engine, item, &mut found, true);
    found
}

/// Takes into `found` what `item` gives of what `found` lacks. A walk
/// that is to look again when a value is given later notes an item whose
/// attached objects it did not find.
fn take_from(engine: &Engine, item: ObjectId, found: &mut Given, note_bare: bool) {
    let app = engine.existing_attached_object(item, &attacher());
    let mat = engine.existing_attached_object(item, &material_attacher());
    if note_bare && (app.is_none() || mat.is_none()) {
        passed_bare::<AppearanceScope>(engine, item);
    }
    for m in Member::ALL {
        if found.has(m) {
            continue;
        }
        if let Some(a) = app
            && given(engine, a, m.prop())
        {
            found.take(m, &engine.read(a, m.prop()));
        } else if let (Some(a), Some(p)) = (mat, m.material_alias())
            && given(engine, a, p)
        {
            found.take(m, &engine.read(a, p));
        }
    }
}

/// The members items give from `item` up, `item`'s own first: the
/// nearest of each. The walk is the compat style's ([`crate::style`]):
/// a value given later where it went past bare makes it look again.
pub fn resolve_given(engine: &Engine, item: ObjectId) -> Given {
    read_style_epoch::<AppearanceScope>(engine);
    let mut found = Given::default();
    let mut cur = Some(item);
    for _ in 0..crate::util::DEPTH {
        let Some(p) = cur.filter(|p| engine.is_alive(*p)) else {
            break;
        };
        take_from(engine, p, &mut found, true);
        if found.full() {
            break;
        }
        cur = above(engine, p);
    }
    found
}

/// The nearest item from `item` up that is a scope, `item` itself first.
pub fn nearest_scope(engine: &Engine, item: ObjectId) -> Option<ObjectId> {
    let mut cur = Some(item);
    for _ in 0..crate::util::DEPTH {
        let p = cur.filter(|p| engine.is_alive(*p))?;
        if sets_any_noting(engine, p) {
            return Some(p);
        }
        cur = above(engine, p);
    }
    None
}

/// An author gave a member on `att`'s item: the walks that went past it
/// bare look again. Material's aliases call it too.
pub(crate) fn given_here(engine: &Engine, att: ObjectId) {
    given_where_passed::<AppearanceScope>(engine, att);
}

/// `Colors` of `Ljos.Design`, the window's appearance.
#[derive(Default)]
struct Window(Cell<Option<ObjectId>>);

fn window(engine: &Engine) -> Option<ObjectId> {
    let slot = engine.extension::<Window>();
    if let Some(c) = slot.0.get().filter(|c| engine.is_alive(*c)) {
        return Some(c);
    }
    // Tracked: a `Colors` that could not be made for want of room is
    // tried again on a timer, which tells what read it here. Making it
    // reads nothing for the reader (`singleton_by_name`).
    let c = engine.singleton_by_name(MODULE, "Colors");
    slot.0.set(c);
    c
}

fn read_named(engine: &Engine, obj: ObjectId, name: &str) -> Value {
    engine
        .find_property(obj, name)
        .map_or(Value::Undefined, |p| engine.read(obj, p))
}

/// Every member's value at `item`: what items give, the window's where
/// none does, and `surface` and `onSurface` derived where none gives them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Resolved {
    pub dark: bool,
    pub accent: Color,
    pub high_contrast: bool,
    pub surface: Color,
    pub on_surface: Color,
}

pub fn resolve(engine: &Engine, item: ObjectId) -> Resolved {
    resolved_from(engine, resolve_given(engine, item))
}

pub fn resolved_from(engine: &Engine, g: Given) -> Resolved {
    let win = window(engine);
    let win_read = |name: &str| win.map_or(Value::Undefined, |w| read_named(engine, w, name));
    let dark = g.dark.unwrap_or_else(|| win_read("dark").to_boolean());
    let high_contrast = g
        .high_contrast
        .unwrap_or_else(|| win_read("highContrast").to_boolean());
    let accent = g
        .accent
        .or_else(|| color(&win_read("accent")))
        .unwrap_or(Color::INVALID);
    let (surface, on_surface) = if g.any_scheme_input() {
        let seed = match g.accent {
            Some(c) => SeedKey::Color(c),
            None => SeedKey::Hue(win_read("seedHue").to_number()),
        };
        grounds(engine, seed, dark, high_contrast)
    } else {
        (
            color(&win_read("canvas")).unwrap_or(Color::INVALID),
            color(&win_read("text")).unwrap_or(Color::INVALID),
        )
    };
    Resolved {
        dark,
        accent,
        high_contrast,
        surface: g.surface.unwrap_or(surface),
        on_surface: g.on_surface.unwrap_or(on_surface),
    }
}

#[derive(Clone, Copy)]
enum SeedKey {
    Color(Color),
    /// `Colors.seedHue`, which picks the palette of the nearest
    /// [`HUE_STEP`] as `Colors` does.
    Hue(f64),
}

/// How many palettes [`Grounds`] keeps before it starts over.
const GROUNDS_KEPT: usize = 64;

/// The palettes asked for, by seed, scheme and contrast: one is a few
/// hundred colour conversions, and a window has few of them.
#[derive(Default)]
struct Grounds(RefCell<HashMap<GroundKey, (Color, Color)>>);

/// A palette's seed key, whether it is dark, and whether its contrast is high.
type GroundKey = (u64, bool, bool);

fn grounds(engine: &Engine, seed: SeedKey, dark: bool, high: bool) -> (Color, Color) {
    let (key, seed) = match seed {
        SeedKey::Color(c) => {
            let k = (u64::from(c.r) << 32) | (u64::from(c.g) << 16) | u64::from(c.b);
            let s = Seed::color(Srgb {
                r: f32::from(c.r) / 65535.0,
                g: f32::from(c.g) / 65535.0,
                b: f32::from(c.b) / 65535.0,
            });
            (k, s)
        }
        SeedKey::Hue(h) => {
            // No `Colors` to read (a build shaken without it) is NaN: take
            // it as 0°, so that the palette and its key agree.
            let h = if h.is_finite() { h } else { 0.0 };
            let step = f64::from(HUE_STEP);
            let hue = ((h.rem_euclid(360.0) / step).round() * step).rem_euclid(360.0);
            // Above every colour's key, so that the two never meet.
            ((1 << 48) | hue as u64, Seed::hue(hue as f32))
        }
    };
    let cache = engine.extension::<Grounds>();
    if let Some(g) = cache.0.borrow().get(&(key, dark, high)) {
        return *g;
    }
    let p = palette(
        seed,
        if dark { Scheme::Dark } else { Scheme::Light },
        if high {
            Contrast::High
        } else {
            Contrast::Normal
        },
    );
    let role = |name| {
        p.role(name)
            .and_then(Color::parse)
            .unwrap_or(Color::INVALID)
    };
    let g = (role("canvas"), role("text"));
    // A bound accent may pass through many colours (a picker); a palette
    // is cheap to make again, so the cache starts over rather than grow
    // with every colour ever chosen.
    let mut kept = cache.0.borrow_mut();
    if kept.len() >= GROUNDS_KEPT {
        kept.clear();
    }
    kept.insert((key, dark, high), g);
    g
}

fn sync(engine: &Engine, att: ObjectId) {
    let Some(item) = engine.owner(att) else {
        return;
    };
    let r = resolve(engine, item);
    let values = [
        (Member::Dark, Value::Bool(r.dark)),
        (Member::Accent, Value::Color(r.accent)),
        (Member::HighContrast, Value::Bool(r.high_contrast)),
        (Member::Surface, Value::Color(r.surface)),
        (Member::OnSurface, Value::Color(r.on_surface)),
    ];
    for (m, v) in values {
        if !given(engine, att, m.prop()) {
            let _ = crate::util::set_derived(engine, att, m.prop(), v);
        }
    }
}

/// Registers `Appearance` in `module`, and once what makes each attached
/// object follow the items above it.
pub fn register_in(engine: &Engine, module: &str) {
    engine.register_type(module, Version::new(1, 0), attacher());
    if engine.extension::<Registered>().0.replace(true) {
        return;
    }
    engine.on_attached_created_of::<AppearanceScope>(|e, _owner, att| {
        if !e.extension::<AnyScope>().0.replace(true) {
            bump_style_epoch::<AppearanceScope>(e);
        }
        for m in Member::ALL {
            let prop = m.prop();
            let _ = e.watch(att, prop, move |e, _| {
                if matches!(
                    e.given_provenance(att, prop),
                    Some(Provenance::Assigned | Provenance::Bound)
                ) {
                    given_here(e, att);
                }
            });
        }
        let _ = e.effect_in(att, move |e| sync(e, att));
        true
    });
}

#[derive(Default)]
struct Registered(Cell<bool>);

/// Whether any item has had `Appearance` attached yet.
#[derive(Default)]
struct AnyScope(Cell<bool>);

/// The members items give from `item` up, as [`resolve_given`] finds
/// them, for what resolves often and seldom finds any: a window's every
/// control resolving its palette, say. Until an item has `Appearance`
/// it walks nothing, and depends on the first one being made.
pub(crate) fn resolve_given_if_any(engine: &Engine, item: ObjectId) -> Given {
    if !engine.extension::<AnyScope>().0.get() {
        read_style_epoch::<AppearanceScope>(engine);
        return Given::default();
    }
    resolve_given(engine, item)
}

/// `Ljos.Design`: its components, then `Appearance`.
pub fn register_design(engine: &Engine) {
    ljos_design_qml::register(engine);
    register_in(engine, MODULE);
}
