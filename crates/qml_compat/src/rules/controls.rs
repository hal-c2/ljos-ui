//! Rules of the controls: `QtQuick.Controls` lowered to `Ljos.Controls.Basic`,
//! and Qt's Material style by name to `Ljos.Controls.Material`.

use super::Area;

pub(super) const AREA: Area = Area {
    types: &[],
    members: &[],
};

/// Qt's attached `Material`, lowered to the theme an item sets in
/// `Ljos.Controls.Material` for itself and what is in it (docs/DIALECT.md
/// §4.16). Ljós's theme is made from a seed colour and a light or dark
/// scheme, so Qt's keys become a `bool` and a colour.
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
    }

    /// Qt's member, Ljós's that takes its place, and what that holds.
    /// DECISION: `primary`, which Qt paints bars with, is the container
    /// colour Ljós's bars are drawn in; `foreground` and `background` are
    /// the scheme's text and surface. `elevation`, `roundedScale`,
    /// `containerStyle` and the rest keep the file.
    const MEMBERS: &[(&str, &str, Holds)] = &[
        ("theme", "dark", Holds::Dark),
        ("accent", "seed", Holds::Colour),
        ("foreground", "onSurface", Holds::Colour),
        ("background", "surface", Holds::Colour),
        ("primary", "surfaceContainer", Holds::Colour),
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

    /// The member of Ljós's theme Qt's attached `member` is, and what it
    /// holds.
    pub(crate) fn member(member: &str) -> Option<(&'static str, Holds)> {
        MEMBERS
            .iter()
            .find(|(qt, _, _)| *qt == member)
            .map(|(_, ljos, holds)| (*ljos, *holds))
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
        }
    }
}
