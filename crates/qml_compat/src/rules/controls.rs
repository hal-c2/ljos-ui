//! Rules of the controls: `QtQuick.Controls` lowered to `Ljos.Controls.Basic`,
//! and Qt's Material style by name to `Ljos.Controls.Material`.

use super::Area;

pub(super) const AREA: Area = Area {
    types: &[],
    members: &[],
};

/// Qt's attached `Material`, lowered to the appearance an item sets for
/// itself and what is in it (`Appearance`, docs/DIALECT.md §4.16), and
/// what is Material's alone in `Ljos.Controls.Material`. Ljós's light or
/// dark is a `bool` and its accent a colour, so Qt's keys become those.
pub(crate) mod material {
    /// What a member of Ljós's theme holds, and so what Qt's keys in its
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

    /// Qt's member, the attached type and member of Ljós's that take its
    /// place, and what that holds. Light or dark, the accent and the
    /// ground and the colour on it are `Appearance`'s, which every look
    /// has (#1260); what is Material's alone stays `Material`'s.
    /// DECISION: `primary`, which Qt paints bars with, is the container
    /// colour Ljós's bars are drawn in; `foreground` and `background` are
    /// the text and the ground. `elevation` is Material's own, as Qt's
    /// is; `roundedScale`, `containerStyle` and the rest keep the file.
    const MEMBERS: &[(&str, &str, &str, Holds)] = &[
        ("theme", "Appearance", "dark", Holds::Dark),
        ("accent", "Appearance", "accent", Holds::Colour),
        ("foreground", "Appearance", "onSurface", Holds::Colour),
        ("background", "Appearance", "surface", Holds::Colour),
        ("primary", "Material", "surfaceContainer", Holds::Colour),
        ("elevation", "Material", "elevation", Holds::Number),
    ];

    /// Qt's colour keys, each as the 500 shade of Material Design's palette
    /// that Qt's documentation lists for it.
    const COLOURS: &[(&str, &str)] = &[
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
    ];

    /// The attached type and member of Ljós's Qt's attached `member` is,
    /// and what it holds.
    pub(crate) fn member(member: &str) -> Option<(&'static str, &'static str, Holds)> {
        MEMBERS
            .iter()
            .find(|(qt, _, _, _)| *qt == member)
            .map(|(_, attacher, ljos, holds)| (*attacher, *ljos, *holds))
    }

    /// What Qt's key `Material.<key>` is written as in the value of a
    /// member that holds `holds`. `Material.System`, which follows the
    /// platform, has nothing like it: Ljós's `MaterialTheme` follows the
    /// desktop's scheme where no item sets one.
    pub(crate) fn key(holds: Holds, key: &str) -> Option<String> {
        match holds {
            Holds::Dark => match key {
                "Dark" => Some("true".to_owned()),
                "Light" => Some("false".to_owned()),
                _ => None,
            },
            Holds::Colour => COLOURS
                .iter()
                .find(|(name, _)| *name == key)
                .map(|(_, hex)| format!("\"{hex}\"")),
            Holds::Number => None,
        }
    }
}
