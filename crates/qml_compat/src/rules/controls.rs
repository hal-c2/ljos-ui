//! Rules of the controls: `QtQuick.Controls` lowered to `Ljos.Controls.Basic`,
//! and Qt's Material and Universal styles by name to `Ljos.Controls.Material`
//! and `Ljos.Controls.Universal`.

use super::Area;

pub(super) const AREA: Area = Area {
    types: &[],
    members: &[],
};

/// What a member of Ljós's appearance holds, and so what Qt's keys in its
/// value are written as.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Holds {
    /// Whether the theme is dark: `Material.Dark` is `true`.
    Dark,
    /// A colour: `Material.Teal` is the colour Qt's documentation gives
    /// it.
    Colour,
    /// A number, which no key of Qt's is: `Material.elevation`.
    Number,
}

/// A style of Qt's, imported by name, whose attached theme is lowered to
/// the appearance an item sets for itself and what is in it
/// (`Appearance`, docs/DIALECT.md §4.16), and what is the style's alone
/// to its look's own attached type. Ljós's light or dark is a `bool` and
/// its accent a colour, so Qt's keys become those.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Look {
    Material,
    Universal,
}

impl Look {
    pub(crate) const ALL: [Look; 2] = [Look::Material, Look::Universal];

    /// The name of the style's attached type, and of its keys' owner:
    /// `Material`, `Universal`.
    pub(crate) fn name(self) -> &'static str {
        match self {
            Look::Material => "Material",
            Look::Universal => "Universal",
        }
    }

    /// The Ljós module the style's controls lower to.
    pub(crate) fn module(self) -> &'static str {
        match self {
            Look::Material => crate::MATERIAL,
            Look::Universal => crate::UNIVERSAL,
        }
    }

    /// Qt's member, the attached type and member of Ljós's that take its
    /// place, and what that holds. Light or dark, the accent and the
    /// ground and the colour on it are `Appearance`'s, which every look
    /// has (#1260); what is the style's alone stays its own.
    fn members(self) -> &'static [(&'static str, &'static str, &'static str, Holds)] {
        match self {
            // DECISION: `primary`, which Qt paints bars with, is the
            // container colour Ljós's bars are drawn in; `foreground` and
            // `background` are the text and the ground. `elevation` is
            // Material's own, as Qt's is; `roundedScale`, `containerStyle`
            // and the rest keep the file.
            Look::Material => &[
                ("theme", "Appearance", "dark", Holds::Dark),
                ("accent", "Appearance", "accent", Holds::Colour),
                ("foreground", "Appearance", "onSurface", Holds::Colour),
                ("background", "Appearance", "surface", Holds::Colour),
                ("primary", "Material", "surfaceContainer", Holds::Colour),
                ("elevation", "Material", "elevation", Holds::Number),
            ],
            // Universal draws everything from these four; its `*Color`
            // members are read-only and read where they are, through
            // `Ljos.Controls.Universal`'s `Universal`.
            Look::Universal => &[
                ("theme", "Appearance", "dark", Holds::Dark),
                ("accent", "Appearance", "accent", Holds::Colour),
                ("foreground", "Appearance", "onSurface", Holds::Colour),
                ("background", "Appearance", "surface", Holds::Colour),
            ],
        }
    }

    /// Qt's colour keys of the style, each as the colour Qt's
    /// documentation lists for it: Material's as the 500 shade of
    /// Material Design's palette, Universal's as its accent colours.
    fn colours(self) -> &'static [(&'static str, &'static str)] {
        match self {
            Look::Material => &[
                ("Red", "#f44336"),
                ("Pink", "#e91e63"),
                ("Purple", "#9c27b0"),
                ("DeepPurple", "#673ab7"),
                ("Indigo", "#3f51b5"),
                ("Blue", "#2196f3"),
                ("LightBlue", "#03a9f4"),
                ("Cyan", "#00bcd4"),
                ("Teal", "#009688"),
                ("Green", "#4caf50"),
                ("LightGreen", "#8bc34a"),
                ("Lime", "#cddc39"),
                ("Yellow", "#ffeb3b"),
                ("Amber", "#ffc107"),
                ("Orange", "#ff9800"),
                ("DeepOrange", "#ff5722"),
                ("Brown", "#795548"),
                ("Grey", "#9e9e9e"),
                ("BlueGrey", "#607d8b"),
            ],
            Look::Universal => &[
                ("Lime", "#a4c400"),
                ("Green", "#60a917"),
                ("Emerald", "#008a00"),
                ("Teal", "#00aba9"),
                ("Cyan", "#1ba1e2"),
                ("Cobalt", "#3e65ff"),
                ("Indigo", "#6a00ff"),
                ("Violet", "#aa00ff"),
                ("Pink", "#f472d0"),
                ("Magenta", "#d80073"),
                ("Crimson", "#a20025"),
                ("Red", "#e51400"),
                ("Orange", "#fa6800"),
                ("Amber", "#f0a30a"),
                ("Yellow", "#e3c800"),
                ("Brown", "#825a2c"),
                ("Olive", "#6d8764"),
                ("Steel", "#647687"),
                ("Mauve", "#76608a"),
                ("Taupe", "#87794e"),
            ],
        }
    }

    /// The attached type and member of Ljós's Qt's attached `member` is,
    /// and what it holds.
    pub(crate) fn member(self, member: &str) -> Option<(&'static str, &'static str, Holds)> {
        self.members()
            .iter()
            .find(|(qt, _, _, _)| *qt == member)
            .map(|(_, attacher, ljos, holds)| (*attacher, *ljos, *holds))
    }

    /// Whether a read of the style's `name` is kept as it is written: the
    /// lowered module has the style's attached type for it. Universal's
    /// read-only colours (`Universal.baseHighColor`) are drawn from the
    /// appearance there.
    pub(crate) fn reads_as_is(self, name: &str) -> bool {
        self == Look::Universal && name.ends_with("Color")
    }

    /// What Qt's key `<Style>.<key>` is written as in the value of a
    /// member that holds `holds`. `System`, which follows the platform,
    /// has nothing like it: Ljós's appearance follows the desktop's scheme
    /// where no item sets one.
    pub(crate) fn key(self, holds: Holds, key: &str) -> Option<String> {
        match holds {
            Holds::Dark => match key {
                "Dark" => Some("true".to_owned()),
                "Light" => Some("false".to_owned()),
                _ => None,
            },
            Holds::Colour => self
                .colours()
                .iter()
                .find(|(name, _)| *name == key)
                .map(|(_, hex)| format!("\"{hex}\"")),
            Holds::Number => None,
        }
    }
}
