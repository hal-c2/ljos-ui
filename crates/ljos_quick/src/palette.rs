//! The `palette` of an item, a window and a popup: the colours a style
//! draws with.
//!
//! The numbers are the Basic style's palettes as `qml6` prints them for
//! an enabled and for a disabled control, in a light and in a dark colour
//! scheme (Qt 6.11.2); see `features/controls/control-palette.feature` and
//! `control-palette-dark.feature`. `accent` and `alternateBase` are the
//! platform's on Qt and not the style's: the values here are the ones the
//! offscreen platform gave. Where the system names an accent
//! (`Qt.styleHints.accentColor`) a control's is that instead
//! (`ljos_controls::inherit`, `palette-system-accent.feature`).
//!
//! Every item has the group, and an item that sets none of its colours
//! has no palette of its own, only a pointer ([`crate::Item::palette`]),
//! and reads the colours of its [`Look`]: a style's, in a colour scheme.
//! Which colour an item has where nobody set one is the controls' business
//! (`ljos_controls::inherit`): it says so through [`set_role_reset`] and
//! [`set_on_item_palette`].
//!
//! A palette has three colour groups ([`ColorGroup`]): what `palette.button`
//! reads is the colour of the group the item is in now, and a colour set
//! on the palette itself is set in each. Which group that is, and what a
//! group's colour is where nobody set it, is the controls' business too
//! (`features/controls/palette-groups.feature`).
//!
//! A palette, and each of its groups, is also given whole: a `Palette {}`,
//! another item's palette or group, or `undefined`, which takes back every
//! colour set in it (`ljos_engine`'s `whole_group.rs`,
//! `features/controls/palette-assign.feature`).

use std::cell::Cell;
use std::sync::OnceLock;

use ljos_engine::{
    Color, Cx, Engine, EngineError, LjosObject, ObjectFlags, ObjectId, Prop, PropIndex, Reset,
    ResetApply, ResetValue, Value,
};

/// `palette.button = undefined`: as the controls say ([`set_role_reset`]),
/// or the colour a new palette has.
pub const ROLE_RESET: Reset = Reset::Custom {
    apply: take_role_back,
    value: role_from_above,
};

/// Told of an item that completes, and of a colour about to be written on
/// an item that completed (`true`).
pub type OnItemPalette = fn(&Engine, ObjectId, bool);

#[derive(Default)]
struct Hooks {
    reset: Cell<Option<(ResetApply, ResetValue)>>,
    on_item: Cell<Option<OnItemPalette>>,
    on_group: Cell<Option<OnGroupWritten>>,
}

/// Told of a colour about to be written in a group of an object that
/// completed.
pub type OnGroupWritten = fn(&Engine, ObjectId);

/// What is told of a colour set in a group from a script, so that what
/// the object reads now and what the items inside it read can follow.
pub fn set_on_group_written(engine: &Engine, hook: OnGroupWritten) {
    engine.extension::<Hooks>().on_group.set(Some(hook));
}

/// How a colour of a palette is taken back, and what it is then.
pub fn set_role_reset(engine: &Engine, apply: ResetApply, value: ResetValue) {
    engine.extension::<Hooks>().reset.set(Some((apply, value)));
}

/// What is told of an item that completes and of a colour set on an item
/// that completed, so that the items inside it can take its colours, and
/// it those of the items it is in.
pub fn set_on_item_palette(engine: &Engine, hook: OnItemPalette) {
    engine.extension::<Hooks>().on_item.set(Some(hook));
}

/// Whether a colour of the item's palette was ever set or handed down to
/// it: it has a palette of its own.
pub fn has_own(engine: &Engine, item: ObjectId) -> bool {
    engine
        .with(item, |i: &crate::Item| i.palette.is_some())
        .unwrap_or(false)
}

/// Whether a group of the item's palette was ever written: until then its
/// groups are its look's ([`Look`]).
pub fn has_groups(engine: &Engine, item: ObjectId) -> bool {
    engine
        .with(item, |i: &crate::Item| {
            i.palette
                .as_ref()
                .is_some_and(|p| p.active.is_some() || p.inactive.is_some() || p.disabled.is_some())
        })
        .unwrap_or(false)
}

pub(crate) fn item_palette_set(engine: &Engine, item: ObjectId, written: bool) {
    if let Some(hook) = engine.extension::<Hooks>().on_item.get() {
        hook(engine, item, written);
    }
}

/// A colour's setter: an item given a colour after it completed tells the
/// items inside it, as on qml6. One that completes is told of at
/// completion ([`crate::Item`]).
fn role_written(cx: &Cx, c: Color) -> Option<Color> {
    let (engine, item) = (cx.engine, cx.this);
    let complete = engine
        .flags(item)
        .is_some_and(|f| f.contains(ObjectFlags::COMPLETED));
    if complete {
        // What it installs hears this write when it is stored.
        item_palette_set(engine, item, true);
    }
    Some(c)
}

/// A colour's setter in a group: as [`role_written`], for an object of any
/// type, as the group's colour may be the one it reads now.
fn group_written(cx: &Cx, c: Color) -> Option<Color> {
    let (engine, obj) = (cx.engine, cx.this);
    let complete = engine
        .flags(obj)
        .is_some_and(|f| f.contains(ObjectFlags::COMPLETED));
    if complete && let Some(hook) = engine.extension::<Hooks>().on_group.get() {
        hook(engine, obj);
    }
    Some(c)
}

fn take_role_back(engine: &Engine, obj: ObjectId, prop: PropIndex) -> Result<(), EngineError> {
    match engine.extension::<Hooks>().reset.get() {
        Some((apply, _)) => apply(engine, obj, prop),
        None => engine.reset_to_default(obj, prop),
    }
}

fn role_from_above(engine: &Engine, obj: ObjectId, prop: PropIndex) -> Value {
    match engine.extension::<Hooks>().reset.get() {
        Some((_, value)) => value(engine, obj, prop),
        None => engine.default_value(obj, prop),
    }
}

/// One of a palette's colour groups: `palette.active`, `.inactive` and
/// `.disabled`, the same roles again.
#[derive(Clone, Debug, LjosObject)]
#[ljos(name = "ColorGroup", uncreatable)]
pub struct ColorGroup {
    #[ljos(notify, reset = ROLE_RESET, write = group_written)]
    pub accent: Color,
    #[ljos(notify, reset = ROLE_RESET, write = group_written)]
    pub alternate_base: Color,
    #[ljos(notify, reset = ROLE_RESET, write = group_written)]
    pub base: Color,
    #[ljos(notify, reset = ROLE_RESET, write = group_written)]
    pub bright_text: Color,
    #[ljos(notify, reset = ROLE_RESET, write = group_written)]
    pub button: Color,
    #[ljos(notify, reset = ROLE_RESET, write = group_written)]
    pub button_text: Color,
    #[ljos(notify, reset = ROLE_RESET, write = group_written)]
    pub dark: Color,
    #[ljos(notify, reset = ROLE_RESET, write = group_written)]
    pub highlight: Color,
    #[ljos(notify, reset = ROLE_RESET, write = group_written)]
    pub highlighted_text: Color,
    #[ljos(notify, reset = ROLE_RESET, write = group_written)]
    pub light: Color,
    #[ljos(notify, reset = ROLE_RESET, write = group_written)]
    pub link: Color,
    #[ljos(notify, reset = ROLE_RESET, write = group_written)]
    pub link_visited: Color,
    #[ljos(notify, reset = ROLE_RESET, write = group_written)]
    pub mid: Color,
    #[ljos(notify, reset = ROLE_RESET, write = group_written)]
    pub midlight: Color,
    #[ljos(notify, reset = ROLE_RESET, write = group_written)]
    pub placeholder_text: Color,
    #[ljos(notify, reset = ROLE_RESET, write = group_written)]
    pub shadow: Color,
    #[ljos(notify, reset = ROLE_RESET, write = group_written)]
    pub text: Color,
    #[ljos(notify, reset = ROLE_RESET, write = group_written)]
    pub tool_tip_base: Color,
    #[ljos(notify, reset = ROLE_RESET, write = group_written)]
    pub tool_tip_text: Color,
    #[ljos(notify, reset = ROLE_RESET, write = group_written)]
    pub window: Color,
    #[ljos(notify, reset = ROLE_RESET, write = group_written)]
    pub window_text: Color,
}

/// The `palette` group.
#[derive(Clone, Debug, LjosObject)]
#[ljos(name = "Palette")]
pub struct Palette {
    #[ljos(notify, reset = ROLE_RESET, write = role_written)]
    pub accent: Color,
    #[ljos(notify, reset = ROLE_RESET, write = role_written)]
    pub alternate_base: Color,
    #[ljos(notify, reset = ROLE_RESET, write = role_written)]
    pub base: Color,
    #[ljos(notify, reset = ROLE_RESET, write = role_written)]
    pub bright_text: Color,
    #[ljos(notify, reset = ROLE_RESET, write = role_written)]
    pub button: Color,
    #[ljos(notify, reset = ROLE_RESET, write = role_written)]
    pub button_text: Color,
    #[ljos(notify, reset = ROLE_RESET, write = role_written)]
    pub dark: Color,
    #[ljos(notify, reset = ROLE_RESET, write = role_written)]
    pub highlight: Color,
    #[ljos(notify, reset = ROLE_RESET, write = role_written)]
    pub highlighted_text: Color,
    #[ljos(notify, reset = ROLE_RESET, write = role_written)]
    pub light: Color,
    #[ljos(notify, reset = ROLE_RESET, write = role_written)]
    pub link: Color,
    #[ljos(notify, reset = ROLE_RESET, write = role_written)]
    pub link_visited: Color,
    #[ljos(notify, reset = ROLE_RESET, write = role_written)]
    pub mid: Color,
    #[ljos(notify, reset = ROLE_RESET, write = role_written)]
    pub midlight: Color,
    #[ljos(notify, reset = ROLE_RESET, write = role_written)]
    pub placeholder_text: Color,
    #[ljos(notify, reset = ROLE_RESET, write = role_written)]
    pub shadow: Color,
    #[ljos(notify, reset = ROLE_RESET, write = role_written)]
    pub text: Color,
    #[ljos(notify, reset = ROLE_RESET, write = role_written)]
    pub tool_tip_base: Color,
    #[ljos(notify, reset = ROLE_RESET, write = role_written)]
    pub tool_tip_text: Color,
    #[ljos(notify, reset = ROLE_RESET, write = role_written)]
    pub window: Color,
    #[ljos(notify, reset = ROLE_RESET, write = role_written)]
    pub window_text: Color,
    /// The colours of a control in an active window; what `palette.button`
    /// reads there unless it is not enabled. Made when first written: most
    /// palettes never are, and read the style's colours until then.
    #[ljos(group, lazy, unset = enabled_unset, reset)]
    pub active: Option<Box<ColorGroup>>,
    /// In a window that is not active.
    #[ljos(group, lazy, unset = enabled_unset, reset)]
    pub inactive: Option<Box<ColorGroup>>,
    /// Of a control that is not enabled.
    #[ljos(group, lazy, unset = disabled_unset, reset)]
    pub disabled: Option<Box<ColorGroup>>,
    /// Whose colours the groups nobody wrote read.
    #[ljos(skip)]
    pub look: Look,
}

/// Which colours a palette reads where nobody set one: a style's, in the
/// colour scheme shown. Which one that is is the controls' business
/// (`ljos_controls::inherit`), which tells each item ([`set_look`]); an
/// item nobody told reads Basic's light ones.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Look {
    /// Whose roles.
    pub style: Style,
    /// The dark ones.
    pub dark: bool,
}

/// A style whose colours a palette reads where nobody set one.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Style {
    /// Basic's ([`ROLES`]).
    #[default]
    Basic,
    /// Fusion's ([`FUSION_ROLES`]).
    Fusion,
    /// Ljós's own (`Ljos.Controls`, [`LJOS_ROLES`]).
    Ljos,
}

impl Style {
    /// The style's roles.
    pub fn roles(self) -> &'static [Role; ROLE_COUNT] {
        match self {
            Style::Basic => &ROLES,
            Style::Fusion => &FUSION_ROLES,
            Style::Ljos => &LJOS_ROLES,
        }
    }
}

/// How many looks there are: each [`Style`] in either scheme.
const LOOKS: usize = 6;

impl Look {
    /// The style's roles.
    pub fn roles(self) -> &'static [Role; ROLE_COUNT] {
        self.style.roles()
    }

    fn at(self) -> usize {
        self.style as usize * 2 + usize::from(self.dark)
    }

    /// The palette nobody set a colour of: one per look, made once, so an
    /// item that sets none pays for no palette whatever the scheme.
    pub fn palette(self) -> &'static Palette {
        static ALL: [OnceLock<Palette>; LOOKS] = [const { OnceLock::new() }; LOOKS];
        ALL[self.at()].get_or_init(|| palette_of(self))
    }

    fn group(self, enabled: bool) -> &'static ColorGroup {
        static ALL: [[OnceLock<ColorGroup>; 2]; LOOKS] =
            [const { [const { OnceLock::new() }; 2] }; LOOKS];
        ALL[self.at()][usize::from(enabled)].get_or_init(|| group_of(self, enabled))
    }
}

/// What an item's palette reads before anything set one of its colours.
pub(crate) fn item_unset(item: &crate::Item) -> &'static Palette {
    item.palette_look.palette()
}

fn enabled_unset(palette: &Palette) -> &'static ColorGroup {
    palette.look.group(true)
}

fn disabled_unset(palette: &Palette) -> &'static ColorGroup {
    palette.look.group(false)
}

/// Which colours `item` reads where nobody set one, and its palette's
/// groups too where it has a palette. Says whether that changed; what
/// observes the colours is not told ([`Engine::notify`]).
pub fn set_look(engine: &Engine, item: ObjectId, look: Look) -> bool {
    engine
        .with_mut(item, |i: &mut crate::Item| {
            if let Some(p) = i.palette.as_mut() {
                p.look = look;
            }
            std::mem::replace(&mut i.palette_look, look) != look
        })
        .unwrap_or(false)
}

/// Which colours `item` reads where nobody set one.
pub fn look_of(engine: &Engine, item: ObjectId) -> Look {
    engine
        .with(item, |i: &crate::Item| i.palette_look)
        .unwrap_or_default()
}

/// How many colour roles a palette has.
pub const ROLE_COUNT: usize = 21;

/// One colour role: its QML name and what it is when nobody sets it.
#[derive(Clone, Copy, Debug)]
pub struct Role {
    pub name: &'static str,
    /// In a light colour scheme.
    pub active: Color,
    /// For a control that is not enabled.
    pub disabled: Color,
    /// In a dark colour scheme.
    pub dark_active: Color,
    pub dark_disabled: Color,
}

impl Role {
    /// The colour of the role where nobody set one.
    pub const fn colour(&self, dark: bool, enabled: bool) -> Color {
        match (dark, enabled) {
            (false, true) => self.active,
            (false, false) => self.disabled,
            (true, true) => self.dark_active,
            (true, false) => self.dark_disabled,
        }
    }
}

const fn rgb(v: u32) -> Color {
    Color::from_rgba8((v >> 16) as u8, (v >> 8) as u8, v as u8, 255)
}

const fn argb(v: u32) -> Color {
    Color::from_rgba8((v >> 16) as u8, (v >> 8) as u8, v as u8, (v >> 24) as u8)
}

/// A role that is the same whether the control is enabled or not.
const fn same(name: &'static str, light: Color, dark: Color) -> Role {
    Role {
        name,
        active: light,
        disabled: light,
        dark_active: dark,
        dark_disabled: dark,
    }
}

/// A role with a second colour for a control that is not enabled: light,
/// then dark, each as (enabled, disabled).
const fn paler(name: &'static str, light: (Color, Color), dark: (Color, Color)) -> Role {
    Role {
        name,
        active: light.0,
        disabled: light.1,
        dark_active: dark.0,
        dark_disabled: dark.1,
    }
}

/// In the order of [`Palette`]'s fields.
pub const ROLES: [Role; ROLE_COUNT] = [
    paler(
        "accent",
        (rgb(0x308cc6), rgb(0x919191)),
        (rgb(0x308cc6), rgb(0x919191)),
    ),
    same("alternateBase", rgb(0xf7f7f7), rgb(0x2b2b2b)),
    paler(
        "base",
        (rgb(0xffffff), rgb(0xd6d6d6)),
        (rgb(0x000000), rgb(0x292929)),
    ),
    paler(
        "brightText",
        (rgb(0xffffff), argb(0x4dffffff)),
        (rgb(0x000000), argb(0x4d000000)),
    ),
    same("button", rgb(0xe0e0e0), rgb(0x2f2f2f)),
    paler(
        "buttonText",
        (rgb(0x26282a), argb(0x4d26282a)),
        (rgb(0xd4d6d8), argb(0x4dd4d6d8)),
    ),
    same("dark", rgb(0x353637), rgb(0xc8c9cb)),
    paler(
        "highlight",
        (rgb(0x0066ff), rgb(0xf0f6ff)),
        (rgb(0x0d69f2), rgb(0x01060f)),
    ),
    same("highlightedText", rgb(0x090909), rgb(0xfdfdfd)),
    same("light", rgb(0xf6f6f6), rgb(0x1a1a1a)),
    same("link", rgb(0x45a7d7), rgb(0x2f86b1)),
    same("linkVisited", rgb(0xff00ff), rgb(0xff00ff)),
    same("mid", rgb(0xbdbdbd), rgb(0x626262)),
    same("midlight", rgb(0xe4e4e4), rgb(0x2c2c2c)),
    same("placeholderText", argb(0x88353637), argb(0x88c8c9cb)),
    same("shadow", rgb(0x28282a), rgb(0x28282a)),
    paler(
        "text",
        (rgb(0x353637), argb(0x7f353637)),
        (rgb(0xeff0f2), argb(0x7fc8c9cb)),
    ),
    same("toolTipBase", rgb(0xffffff), rgb(0x000000)),
    same("toolTipText", rgb(0x000000), rgb(0xffffff)),
    same("window", rgb(0xffffff), rgb(0x000000)),
    paler(
        "windowText",
        (rgb(0x26282a), rgb(0xbdbebf)),
        (rgb(0xd4d6d8), rgb(0x3f4040)),
    ),
];

/// A role of the Fusion style: its own light colours, enabled and not,
/// and Basic's dark ones.
const fn fusion(i: usize, active: Color, disabled: Color) -> Role {
    Role {
        name: ROLES[i].name,
        active,
        disabled,
        dark_active: ROLES[i].dark_active,
        dark_disabled: ROLES[i].dark_disabled,
    }
}

/// The Fusion style's roles, in [`ROLES`]' order: what Qt 6.11 reports in
/// a light colour scheme (`features/controls/fusion-palette.feature`).
/// DECISION: the dark ones are Basic's, as the oracle cannot be put in a
/// dark scheme to measure Fusion's.
pub const FUSION_ROLES: [Role; ROLE_COUNT] = [
    fusion(0, rgb(0x308cc6), rgb(0x919191)),
    fusion(1, rgb(0xf7f7f7), rgb(0xf7f7f7)),
    fusion(2, rgb(0xffffff), rgb(0xefefef)),
    fusion(3, rgb(0xffffff), rgb(0xffffff)),
    fusion(4, rgb(0xefefef), rgb(0xefefef)),
    fusion(5, rgb(0x000000), rgb(0xbebebe)),
    fusion(6, rgb(0x9f9f9f), rgb(0xbebebe)),
    fusion(7, rgb(0x308cc6), rgb(0x919191)),
    fusion(8, rgb(0xffffff), rgb(0xffffff)),
    fusion(9, rgb(0xffffff), rgb(0xffffff)),
    fusion(10, rgb(0x0000ff), rgb(0x0000ff)),
    fusion(11, rgb(0xff00ff), rgb(0xff00ff)),
    fusion(12, rgb(0xb8b8b8), rgb(0xb8b8b8)),
    fusion(13, rgb(0xcacaca), rgb(0xcacaca)),
    fusion(14, argb(0x80000000), argb(0x80000000)),
    fusion(15, rgb(0x767676), rgb(0xb1b1b1)),
    fusion(16, rgb(0x000000), rgb(0xbebebe)),
    fusion(17, rgb(0xffffdc), rgb(0xffffdc)),
    fusion(18, rgb(0x000000), rgb(0x000000)),
    fusion(19, rgb(0xefefef), rgb(0xefefef)),
    fusion(20, rgb(0x000000), rgb(0xbebebe)),
];

/// A role of Ljós's own style: Basic's, but for the highlight and the
/// text on it.
const fn own(i: usize, light: (Color, Color), dark: (Color, Color)) -> Role {
    Role {
        name: ROLES[i].name,
        active: light.0,
        disabled: light.1,
        dark_active: dark.0,
        dark_disabled: dark.1,
    }
}

/// The roles of Ljós's own style (`Ljos.Controls`), in [`ROLES`]' order.
/// Basic's highlighted text on its highlight, #090909 on #0066ff, is
/// 4.12:1, under WCAG AA's 4.5:1 for text (#1018). The style's highlight
/// is Ljos.Design's accent and its text the accent's own, as the native
/// styles draw a highlight (`Colors.accent`, `Colors.textOnAccent`, both
/// schemes at the default seed: 4.60:1); a disabled control keeps Basic's
/// pale pair.
// Qt 6.11: Basic's highlight pair is #090909 on #0066ff.
pub const LJOS_ROLES: [Role; ROLE_COUNT] = {
    let mut roles = ROLES;
    roles[7] = own(
        7,
        (rgb(0x007cb7), ROLES[7].disabled),
        (rgb(0x007cb7), ROLES[7].dark_disabled),
    );
    roles[8] = own(
        8,
        (rgb(0xffffff), ROLES[8].disabled),
        (rgb(0xffffff), ROLES[8].dark_disabled),
    );
    roles
};

impl Default for Palette {
    fn default() -> Self {
        palette_of(Look::default())
    }
}

/// The colours of `look` where nobody set one, its groups unmade.
fn palette_of(look: Look) -> Palette {
    let c = |i: usize| look.roles()[i].colour(look.dark, true);
    Palette {
        accent: c(0),
        alternate_base: c(1),
        base: c(2),
        bright_text: c(3),
        button: c(4),
        button_text: c(5),
        dark: c(6),
        highlight: c(7),
        highlighted_text: c(8),
        light: c(9),
        link: c(10),
        link_visited: c(11),
        mid: c(12),
        midlight: c(13),
        placeholder_text: c(14),
        shadow: c(15),
        text: c(16),
        tool_tip_base: c(17),
        tool_tip_text: c(18),
        window: c(19),
        window_text: c(20),
        active: None,
        inactive: None,
        disabled: None,
        look,
    }
}

impl Default for ColorGroup {
    fn default() -> Self {
        group_of(Look::default(), true)
    }
}

/// A group's colours in `look`, for a control that is enabled or not.
fn group_of(look: Look, enabled: bool) -> ColorGroup {
    let c = |i: usize| look.roles()[i].colour(look.dark, enabled);
    ColorGroup {
        accent: c(0),
        alternate_base: c(1),
        base: c(2),
        bright_text: c(3),
        button: c(4),
        button_text: c(5),
        dark: c(6),
        highlight: c(7),
        highlighted_text: c(8),
        light: c(9),
        link: c(10),
        link_visited: c(11),
        mid: c(12),
        midlight: c(13),
        placeholder_text: c(14),
        shadow: c(15),
        text: c(16),
        tool_tip_base: c(17),
        tool_tip_text: c(18),
        window: c(19),
        window_text: c(20),
    }
}

/// The [`ROLES`]' properties, in their order, from the first one's.
const fn roles_from(first: u32) -> [PropIndex; ROLE_COUNT] {
    let mut props = [PropIndex(first); ROLE_COUNT];
    let mut i = 0;
    while i < ROLE_COUNT {
        props[i] = PropIndex(first + i as u32);
        i += 1;
    }
    props
}

/// The properties of the roles in a type's `palette` group (`Item::PALETTE`),
/// in [`ROLES`]' order. Worked out from the handle: looking the names up in
/// the type's description would link the type.
pub const fn role_props(palette: Prop<Palette>) -> [PropIndex; ROLE_COUNT] {
    roles_from(palette.index.0 + 1 + Palette::ACCENT.index.0)
}

/// A palette's colour groups, in the order of their properties.
pub const GROUPS: [&str; 3] = ["active", "inactive", "disabled"];

/// The properties of each group's roles in a type's `palette` group:
/// [`GROUPS`] by [`ROLES`].
pub const fn group_props(palette: Prop<Palette>) -> [[PropIndex; ROLE_COUNT]; 3] {
    const fn within(palette: Prop<Palette>, group: Prop<ColorGroup>) -> [PropIndex; ROLE_COUNT] {
        let group = palette.index.0 + 1 + group.index.0;
        roles_from(group + 1 + ColorGroup::ACCENT.index.0)
    }
    [
        within(palette, Palette::ACTIVE),
        within(palette, Palette::INACTIVE),
        within(palette, Palette::DISABLED),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use ljos_engine::LjosType;

    #[test]
    fn the_role_table_names_the_fields_in_order() {
        let meta = Palette::static_meta();
        for (i, role) in ROLES.iter().enumerate() {
            let p = meta.property_index(role.name);
            assert_eq!(p.map(|p| p.0 as usize), Some(i), "{}", role.name);
        }
    }

    #[test]
    fn the_roles_are_where_the_type_has_them() {
        let meta = crate::Item::static_meta();
        let roles = role_props(crate::Item::PALETTE);
        let groups = group_props(crate::Item::PALETTE);
        for (i, role) in ROLES.iter().enumerate() {
            let name = role.name;
            let at = |path: String| meta.property_index(&path);
            assert_eq!(at(format!("palette.{name}")), Some(roles[i]), "{name}");
            for (g, group) in GROUPS.iter().enumerate() {
                let path = format!("palette.{group}.{name}");
                assert_eq!(at(path), Some(groups[g][i]), "{group}.{name}");
            }
        }
    }
}
