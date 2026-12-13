//! What the system prefers: the model behind `Qt.styleHints`.
//!
//! Plain values with no toolkit and no engine in them. A host reads its
//! platform's settings into a [`SystemPrefs`] and hands it to the scene's
//! side (`ljos_quick::system_prefs`), which makes each value something a
//! binding can follow. Nothing here polls: a host tells when a setting
//! changes.
//!
//! See `docs/ARCHITECTURE.md` §14.

/// `Qt::ColorScheme`, with Qt's numbers.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ColorScheme {
    /// The system has not said. As an application's own wish
    /// (`Qt.styleHints.colorScheme = Qt.ColorScheme.Unknown`) it means
    /// "whatever the system has".
    Unknown,
    #[default]
    Light,
    Dark,
}

impl ColorScheme {
    pub fn qt_value(self) -> i32 {
        match self {
            ColorScheme::Unknown => 0,
            ColorScheme::Light => 1,
            ColorScheme::Dark => 2,
        }
    }

    /// A number Qt does not list is `Unknown`.
    pub fn from_qt(value: i32) -> ColorScheme {
        match value {
            1 => ColorScheme::Light,
            2 => ColorScheme::Dark,
            _ => ColorScheme::Unknown,
        }
    }
}

/// `Qt::ContrastPreference`, with Qt's numbers.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Contrast {
    #[default]
    NoPreference,
    High,
}

impl Contrast {
    pub fn qt_value(self) -> i32 {
        match self {
            Contrast::NoPreference => 0,
            Contrast::High => 1,
        }
    }

    pub fn from_qt(value: i32) -> Contrast {
        if value == 1 {
            Contrast::High
        } else {
            Contrast::NoPreference
        }
    }
}

/// How the user wants Liquid Glass drawn (macOS 26.1, iOS 26.1): Apple's
/// "Clear is more transparent, revealing the content beneath. Tinted
/// increases opacity and adds more contrast."
///
/// The coarse view of [`SystemPrefs::glass_tint`]: the setting is a slider,
/// and this is the end it is nearer, `Tinted` from the middle on. macOS
/// keeps the slider in the global defaults key `NSGlassTintAmount` (0 to
/// 1); iOS publishes no API for it. The numbers are
/// `Qt.styleHints.glassLook`'s.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum GlassLook {
    #[default]
    Clear,
    Tinted,
}

impl GlassLook {
    pub fn qml_value(self) -> i32 {
        match self {
            GlassLook::Clear => 0,
            GlassLook::Tinted => 1,
        }
    }

    /// A number the property does not list is `Clear`, the default.
    pub fn from_qml(value: i32) -> GlassLook {
        if value == 1 {
            GlassLook::Tinted
        } else {
            GlassLook::Clear
        }
    }

    /// The look of a slider that stands at `tint`.
    pub fn of_tint(tint: f64) -> GlassLook {
        if tint >= 0.5 {
            GlassLook::Tinted
        } else {
            GlassLook::Clear
        }
    }

    /// The end of the slider the look names: 0 for Clear, 1 for Tinted.
    pub fn tint(self) -> f64 {
        match self {
            GlassLook::Clear => 0.0,
            GlassLook::Tinted => 1.0,
        }
    }

    /// `clear` or `tinted`, in any case, as `LJOS_GLASS_LOOK` and a
    /// feature step write it.
    pub fn named(name: &str) -> Option<GlassLook> {
        let name = name.trim();
        if name.eq_ignore_ascii_case("clear") {
            Some(GlassLook::Clear)
        } else if name.eq_ignore_ascii_case("tinted") {
            Some(GlassLook::Tinted)
        } else {
            None
        }
    }
}

/// A colour the system names, in sRGB with 8 bits a channel.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct SystemColor {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl SystemColor {
    pub const fn rgb(r: u8, g: u8, b: u8) -> SystemColor {
        SystemColor { r, g, b }
    }

    /// From channels from 0 to 1, as AppKit and the settings portal give
    /// them. A channel outside that range, or not a number, is no colour:
    /// the portal's way to say that the user picked none.
    pub fn from_unit(r: f64, g: f64, b: f64) -> Option<SystemColor> {
        let channel = |c: f64| (0.0..=1.0).contains(&c).then(|| (c * 255.0).round() as u8);
        Some(SystemColor {
            r: channel(r)?,
            g: channel(g)?,
            b: channel(b)?,
        })
    }

    /// `#rrggbb`, as a scenario and `LJOS_ACCENT_COLOR` write it.
    pub fn parse(hex: &str) -> Option<SystemColor> {
        let hex = hex.trim().strip_prefix('#')?;
        if hex.len() != 6 || !hex.is_ascii() {
            return None;
        }
        let byte = |at: usize| u8::from_str_radix(&hex[at..at + 2], 16).ok();
        Some(SystemColor {
            r: byte(0)?,
            g: byte(2)?,
            b: byte(4)?,
        })
    }
}

/// The accent colour the user picked for controls, as the system draws it
/// in a light and in a dark colour scheme: macOS's controlAccentColor is
/// a little lighter in Dark Mode. A system that gives one colour gives it
/// for both.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Accent {
    pub light: SystemColor,
    pub dark: SystemColor,
}

impl Accent {
    /// The same colour in either scheme.
    pub const fn same(color: SystemColor) -> Accent {
        Accent {
            light: color,
            dark: color,
        }
    }

    /// The colour for a scheme; `Unknown` is shown light.
    pub fn in_scheme(self, scheme: ColorScheme) -> SystemColor {
        match scheme {
            ColorScheme::Dark => self.dark,
            ColorScheme::Light | ColorScheme::Unknown => self.light,
        }
    }

    /// `#rrggbb` for both schemes, or `#light/#dark`.
    pub fn parse(text: &str) -> Option<Accent> {
        match text.split_once('/') {
            Some((light, dark)) => Some(Accent {
                light: SystemColor::parse(light)?,
                dark: SystemColor::parse(dark)?,
            }),
            None => SystemColor::parse(text).map(Accent::same),
        }
    }
}

/// How large the user wants the rows and icons of a sidebar: macOS's
/// Appearance setting "Sidebar icon size", which AppKit calls the default
/// table row size (`NSTableView.RowSizeStyle.default`) and keeps in the
/// global defaults key `NSTableViewDefaultSizeMode` (1 small, 2 medium,
/// 3 large). Apple's guidelines ask a sidebar to follow it. Medium is the
/// system's default, and what a system that says nothing reads as.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum SidebarSize {
    Small,
    #[default]
    Medium,
    Large,
}

impl SidebarSize {
    /// The height of a sidebar row in logical pixels: 24, 28 or 32, what
    /// AppKit draws a source list's rows at for each size and what
    /// `Qt.styleHints.sidebarRowHeight` reads.
    pub fn row_height(self) -> i32 {
        match self {
            SidebarSize::Small => 24,
            SidebarSize::Medium => 28,
            SidebarSize::Large => 32,
        }
    }

    /// The size whose row is nearest `height`, as a property reads it back.
    pub fn of_row_height(height: i32) -> SidebarSize {
        if height < 26 {
            SidebarSize::Small
        } else if height < 30 {
            SidebarSize::Medium
        } else {
            SidebarSize::Large
        }
    }

    /// The size `NSTableViewDefaultSizeMode` holds; `None` for a number
    /// AppKit gives no size (0 is "custom", -1 "the default" itself).
    pub fn of_size_mode(mode: isize) -> Option<SidebarSize> {
        match mode {
            1 => Some(SidebarSize::Small),
            2 => Some(SidebarSize::Medium),
            3 => Some(SidebarSize::Large),
            _ => None,
        }
    }

    /// `small`, `medium` or `large`, in any case, as a feature step
    /// writes it.
    pub fn named(name: &str) -> Option<SidebarSize> {
        match name.trim().to_ascii_lowercase().as_str() {
            "small" => Some(SidebarSize::Small),
            "medium" => Some(SidebarSize::Medium),
            "large" => Some(SidebarSize::Large),
            _ => None,
        }
    }
}

/// The settings of the system an application adapts to.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SystemPrefs {
    pub color_scheme: ColorScheme,
    pub contrast: Contrast,
    /// The user asked for less motion: animations end in the step they
    /// start in.
    pub reduced_motion: bool,
    /// How much larger (or smaller) than written the user wants text.
    /// Text only: the scale of the screen is the window's.
    pub font_scale: f64,
    /// An assistive technology reads the application.
    pub screen_reader_active: bool,
    /// The user asked for solid backgrounds in place of translucent ones
    /// (Reduce Transparency on Apple's systems, transparency effects off
    /// on Windows): a material such as Liquid Glass is drawn opaque.
    pub reduced_transparency: bool,
    /// The user asked that nothing be told by colour alone.
    pub differentiate_without_color: bool,
    /// The user asked for shapes around controls (iOS's Show Borders,
    /// once Button Shapes).
    pub show_borders: bool,
    /// The platform itself draws Liquid Glass: macOS 26 or iOS 26 and
    /// later. A style that imitates it uses it where the platform does.
    pub liquid_glass: bool,
    /// Where the Liquid Glass slider stands, from 0 (Clear) to 1
    /// (Tinted); [`SystemPrefs::glass_look`] is its nearer end.
    pub glass_tint: f64,
    /// The accent colour the user picked, or `None` while the system names
    /// none and a style keeps its own.
    pub accent: Option<Accent>,
    /// How large the user wants a sidebar's rows and icons.
    pub sidebar_size: SidebarSize,
}

impl Default for SystemPrefs {
    /// A system that says nothing: light, no preference, text as written.
    fn default() -> Self {
        SystemPrefs {
            color_scheme: ColorScheme::Light,
            contrast: Contrast::NoPreference,
            reduced_motion: false,
            font_scale: 1.0,
            screen_reader_active: false,
            reduced_transparency: false,
            differentiate_without_color: false,
            show_borders: false,
            liquid_glass: false,
            glass_tint: 0.0,
            accent: None,
            sidebar_size: SidebarSize::Medium,
        }
    }
}

impl SystemPrefs {
    /// Clear or Tinted: the end of the slider [`SystemPrefs::glass_tint`]
    /// is nearer.
    pub fn glass_look(&self) -> GlassLook {
        GlassLook::of_tint(self.glass_tint)
    }

    /// The tint as it is applied: held to the slider, and Clear for what is
    /// not a number.
    pub fn sane_glass_tint(tint: f64) -> f64 {
        if tint.is_nan() {
            0.0
        } else {
            tint.clamp(0.0, 1.0)
        }
    }

    /// The text scale as it is applied: a value a platform could hand
    /// over by mistake (zero, negative, not a number) is "as written",
    /// and the scale is kept where text stays legible and layouts stay
    /// finite.
    pub fn sane_font_scale(scale: f64) -> f64 {
        if scale.is_finite() && scale > 0.0 {
            scale.clamp(0.25, 8.0)
        } else {
            1.0
        }
    }
}

/// What a host heard from its platform: each setting the platform has,
/// and `None` for one it does not say. A host hands it over at start and
/// on each change (`ljos_quick::report_system_prefs`); a setting it does
/// not name keeps what it was.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct HostPrefs {
    pub color_scheme: Option<ColorScheme>,
    pub contrast: Option<Contrast>,
    pub reduced_motion: Option<bool>,
    pub font_scale: Option<f64>,
    pub screen_reader_active: Option<bool>,
    pub reduced_transparency: Option<bool>,
    pub differentiate_without_color: Option<bool>,
    pub show_borders: Option<bool>,
    pub liquid_glass: Option<bool>,
    pub glass_tint: Option<f64>,
    /// `Some(None)`: the system says the user picked no accent.
    pub accent: Option<Option<Accent>>,
    pub sidebar_size: Option<SidebarSize>,
}

impl HostPrefs {
    /// `prefs` with what this says in place of what it had.
    pub fn over(self, prefs: SystemPrefs) -> SystemPrefs {
        SystemPrefs {
            color_scheme: self.color_scheme.unwrap_or(prefs.color_scheme),
            contrast: self.contrast.unwrap_or(prefs.contrast),
            reduced_motion: self.reduced_motion.unwrap_or(prefs.reduced_motion),
            font_scale: self.font_scale.unwrap_or(prefs.font_scale),
            screen_reader_active: self
                .screen_reader_active
                .unwrap_or(prefs.screen_reader_active),
            reduced_transparency: self
                .reduced_transparency
                .unwrap_or(prefs.reduced_transparency),
            differentiate_without_color: self
                .differentiate_without_color
                .unwrap_or(prefs.differentiate_without_color),
            show_borders: self.show_borders.unwrap_or(prefs.show_borders),
            liquid_glass: self.liquid_glass.unwrap_or(prefs.liquid_glass),
            glass_tint: self.glass_tint.unwrap_or(prefs.glass_tint),
            accent: self.accent.unwrap_or(prefs.accent),
            sidebar_size: self.sidebar_size.unwrap_or(prefs.sidebar_size),
        }
    }

    /// What this says, and where it says nothing, what `under` says: a
    /// host puts the choices it was started with over what its platform
    /// says.
    pub fn or(self, under: HostPrefs) -> HostPrefs {
        HostPrefs {
            color_scheme: self.color_scheme.or(under.color_scheme),
            contrast: self.contrast.or(under.contrast),
            reduced_motion: self.reduced_motion.or(under.reduced_motion),
            font_scale: self.font_scale.or(under.font_scale),
            screen_reader_active: self.screen_reader_active.or(under.screen_reader_active),
            reduced_transparency: self.reduced_transparency.or(under.reduced_transparency),
            differentiate_without_color: self
                .differentiate_without_color
                .or(under.differentiate_without_color),
            show_borders: self.show_borders.or(under.show_borders),
            liquid_glass: self.liquid_glass.or(under.liquid_glass),
            glass_tint: self.glass_tint.or(under.glass_tint),
            accent: self.accent.or(under.accent),
            sidebar_size: self.sidebar_size.or(under.sidebar_size),
        }
    }

    /// The variables a host reads its fixed glass choices from, in the
    /// order [`HostPrefs::from_variables`] takes them.
    pub const VARIABLES: [&str; 3] = ["LJOS_LIQUID_GLASS", "LJOS_GLASS_LOOK", "LJOS_GLASS_TINT"];

    /// What this process's environment says through [`Self::VARIABLES`].
    /// The one reader every host shares: the shell, and `ljos render`,
    /// which has no shell, read the same names the same way.
    pub fn from_environment() -> HostPrefs {
        HostPrefs::from_lookup(|name| std::env::var(name).ok())
    }

    /// What [`Self::VARIABLES`] say, each value given by `lookup`: the
    /// environment, or a test's own.
    pub fn from_lookup(mut lookup: impl FnMut(&str) -> Option<String>) -> HostPrefs {
        let [glass, look, tint] = HostPrefs::VARIABLES;
        let (glass, look, tint) = (lookup(glass), lookup(look), lookup(tint));
        HostPrefs::from_variables(glass.as_deref(), look.as_deref(), tint.as_deref())
    }

    /// What the variables `LJOS_LIQUID_GLASS` (`1`/`0`, `true`/`false`),
    /// `LJOS_GLASS_LOOK` (`clear`/`tinted`) and `LJOS_GLASS_TINT` (`0` to
    /// `1`) say, given their values: a way to try an application under the
    /// look of a platform it does not run on, or under a tint its platform
    /// does not report. The tint is finer than the look, so where both are
    /// given it wins; a look is the end of the slider it names. A value
    /// that means nothing says nothing.
    pub fn from_variables(
        liquid_glass: Option<&str>,
        glass_look: Option<&str>,
        glass_tint: Option<&str>,
    ) -> HostPrefs {
        let flag = |v: &str| match v.trim().to_ascii_lowercase().as_str() {
            "1" | "true" | "yes" | "on" => Some(true),
            "0" | "false" | "no" | "off" => Some(false),
            _ => None,
        };
        HostPrefs {
            liquid_glass: liquid_glass.and_then(flag),
            glass_tint: glass_tint
                .and_then(|t| t.trim().parse::<f64>().ok())
                .filter(|t| t.is_finite())
                .or_else(|| glass_look.and_then(GlassLook::named).map(GlassLook::tint)),
            ..HostPrefs::default()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_system_that_says_nothing_is_light_and_plain() {
        let p = SystemPrefs::default();
        assert_eq!(p.color_scheme, ColorScheme::Light);
        assert_eq!(p.contrast, Contrast::NoPreference);
        assert!(!p.reduced_motion);
        assert_eq!(p.font_scale, 1.0);
        assert!(!p.screen_reader_active);
        assert!(!p.reduced_transparency);
        assert!(!p.differentiate_without_color);
        assert!(!p.show_borders);
        assert!(!p.liquid_glass);
        assert_eq!(p.glass_tint, 0.0);
        assert_eq!(p.glass_look(), GlassLook::Clear);
        assert_eq!(p.accent, None);
        assert_eq!(p.sidebar_size, SidebarSize::Medium);
    }

    #[test]
    fn the_look_is_the_nearer_end_of_the_slider() {
        for (tint, look) in [
            (0.0, GlassLook::Clear),
            (0.387, GlassLook::Clear),
            (0.5, GlassLook::Tinted),
            (1.0, GlassLook::Tinted),
        ] {
            assert_eq!(GlassLook::of_tint(tint), look, "{tint}");
        }
        assert_eq!(GlassLook::Clear.tint(), 0.0);
        assert_eq!(GlassLook::Tinted.tint(), 1.0);
        assert_eq!(SystemPrefs::sane_glass_tint(1.5), 1.0);
        assert_eq!(SystemPrefs::sane_glass_tint(-0.2), 0.0);
        assert_eq!(SystemPrefs::sane_glass_tint(f64::NAN), 0.0);
        assert_eq!(SystemPrefs::sane_glass_tint(0.387), 0.387);
    }

    #[test]
    fn system_colours_are_read_from_channels_and_hex() {
        assert_eq!(
            SystemColor::from_unit(0.6, 0.2, 0.8),
            Some(SystemColor::rgb(0x99, 0x33, 0xcc))
        );
        assert_eq!(SystemColor::from_unit(-1.0, -1.0, -1.0), None);
        assert_eq!(SystemColor::from_unit(0.5, f64::NAN, 0.5), None);
        assert_eq!(
            SystemColor::parse("#AF52de"),
            Some(SystemColor::rgb(0xaf, 0x52, 0xde))
        );
        assert_eq!(SystemColor::parse("af52de"), None);
        assert_eq!(SystemColor::parse("#af52d"), None);
        let accent = Accent::parse("#007aff/#0a84ff").expect("two colours");
        assert_eq!(
            accent.in_scheme(ColorScheme::Light),
            SystemColor::rgb(0, 0x7a, 0xff)
        );
        assert_eq!(
            accent.in_scheme(ColorScheme::Dark),
            SystemColor::rgb(0x0a, 0x84, 0xff)
        );
        assert_eq!(
            Accent::parse("#ff9500"),
            Some(Accent::same(SystemColor::rgb(0xff, 0x95, 0)))
        );
        assert_eq!(Accent::parse("#ff9500/blue"), None);
    }

    #[test]
    fn glass_looks_have_the_numbers_of_the_property() {
        for (g, n) in [(GlassLook::Clear, 0), (GlassLook::Tinted, 1)] {
            assert_eq!(g.qml_value(), n);
            assert_eq!(GlassLook::from_qml(n), g);
        }
        assert_eq!(GlassLook::from_qml(5), GlassLook::Clear);
        assert_eq!(GlassLook::named(" Tinted"), Some(GlassLook::Tinted));
        assert_eq!(GlassLook::named("clear"), Some(GlassLook::Clear));
        assert_eq!(GlassLook::named("frosted"), None);
    }

    #[test]
    fn the_variables_say_only_what_they_mean() {
        let said = HostPrefs::from_variables(Some("1"), Some("tinted"), None);
        assert_eq!(said.liquid_glass, Some(true));
        assert_eq!(said.glass_tint, Some(1.0));
        assert_eq!(said.reduced_motion, None);
        let said = HostPrefs::from_variables(Some("off"), Some("glossy"), Some("much"));
        assert_eq!(said.liquid_glass, Some(false));
        assert_eq!(said.glass_tint, None);
        // The tint is finer than the look.
        let said = HostPrefs::from_variables(None, Some("tinted"), Some(" 0.387"));
        assert_eq!(said.glass_tint, Some(0.387));
        assert_eq!(
            HostPrefs::from_variables(None, None, Some("inf")).glass_tint,
            None
        );
        assert_eq!(
            HostPrefs::from_variables(None, None, None),
            HostPrefs::default()
        );
    }

    #[test]
    fn the_environment_is_read_by_the_variables_names() {
        let said = HostPrefs::from_lookup(|name| match name {
            "LJOS_LIQUID_GLASS" => Some("1".to_owned()),
            "LJOS_GLASS_LOOK" => Some("clear".to_owned()),
            "LJOS_GLASS_TINT" => Some("0.25".to_owned()),
            _ => None,
        });
        assert_eq!(said.liquid_glass, Some(true));
        assert_eq!(said.glass_tint, Some(0.25));
        assert_eq!(HostPrefs::from_lookup(|_| None), HostPrefs::default());
        let mut asked = Vec::new();
        let _ = HostPrefs::from_lookup(|name| {
            asked.push(name.to_owned());
            None
        });
        assert_eq!(asked, HostPrefs::VARIABLES);
    }

    #[test]
    fn a_fixed_choice_stays_over_what_the_platform_says() {
        let fixed = HostPrefs {
            liquid_glass: Some(false),
            ..HostPrefs::default()
        };
        let heard = HostPrefs {
            liquid_glass: Some(true),
            reduced_transparency: Some(true),
            ..HostPrefs::default()
        };
        let both = fixed.or(heard);
        assert_eq!(both.liquid_glass, Some(false));
        assert_eq!(both.reduced_transparency, Some(true));
    }

    #[test]
    fn schemes_and_contrasts_have_qts_numbers() {
        for (s, n) in [
            (ColorScheme::Unknown, 0),
            (ColorScheme::Light, 1),
            (ColorScheme::Dark, 2),
        ] {
            assert_eq!(s.qt_value(), n);
            assert_eq!(ColorScheme::from_qt(n), s);
        }
        assert_eq!(ColorScheme::from_qt(7), ColorScheme::Unknown);
        for (c, n) in [(Contrast::NoPreference, 0), (Contrast::High, 1)] {
            assert_eq!(c.qt_value(), n);
            assert_eq!(Contrast::from_qt(n), c);
        }
        assert_eq!(Contrast::from_qt(-3), Contrast::NoPreference);
    }

    #[test]
    fn what_a_host_does_not_say_stays() {
        let before = SystemPrefs {
            contrast: Contrast::High,
            ..SystemPrefs::default()
        };
        let after = HostPrefs {
            reduced_motion: Some(true),
            glass_tint: Some(0.75),
            ..HostPrefs::default()
        }
        .over(before);
        assert_eq!(after.contrast, Contrast::High);
        assert!(after.reduced_motion);
        assert_eq!(after.glass_look(), GlassLook::Tinted);
        assert!(!after.reduced_transparency);
        // An accent the system no longer names goes; one it does not
        // speak of stays.
        let purple = Accent::same(SystemColor::rgb(0xaf, 0x52, 0xde));
        let with = SystemPrefs {
            accent: Some(purple),
            ..SystemPrefs::default()
        };
        assert_eq!(HostPrefs::default().over(with).accent, Some(purple));
        let gone = HostPrefs {
            accent: Some(None),
            ..HostPrefs::default()
        };
        assert_eq!(gone.over(with).accent, None);
    }

    #[test]
    fn a_font_scale_that_makes_no_sense_is_as_written() {
        assert_eq!(SystemPrefs::sane_font_scale(1.5), 1.5);
        assert_eq!(SystemPrefs::sane_font_scale(0.0), 1.0);
        assert_eq!(SystemPrefs::sane_font_scale(-2.0), 1.0);
        assert_eq!(SystemPrefs::sane_font_scale(f64::NAN), 1.0);
        assert_eq!(SystemPrefs::sane_font_scale(f64::INFINITY), 1.0);
        assert_eq!(SystemPrefs::sane_font_scale(100.0), 8.0);
        assert_eq!(SystemPrefs::sane_font_scale(0.01), 0.25);
    }

    #[test]
    fn a_sidebar_size_is_appkits_mode_and_a_row_height() {
        let sizes = [SidebarSize::Small, SidebarSize::Medium, SidebarSize::Large];
        for (mode, size) in (1..=3).zip(sizes) {
            assert_eq!(SidebarSize::of_size_mode(mode), Some(size));
        }
        assert_eq!(SidebarSize::of_size_mode(0), None);
        assert_eq!(SidebarSize::of_size_mode(-1), None);
        assert_eq!(sizes.map(SidebarSize::row_height), [24, 28, 32]);
        for size in sizes {
            assert_eq!(SidebarSize::of_row_height(size.row_height()), size);
        }
        assert_eq!(SidebarSize::named(" Large "), Some(SidebarSize::Large));
        assert_eq!(SidebarSize::named("huge"), None);
    }

    #[test]
    fn a_host_that_names_no_sidebar_size_keeps_the_one_there_was() {
        let large = HostPrefs {
            sidebar_size: Some(SidebarSize::Large),
            ..HostPrefs::default()
        }
        .over(SystemPrefs::default());
        assert_eq!(large.sidebar_size, SidebarSize::Large);
        assert_eq!(
            HostPrefs::default().over(large).sidebar_size,
            SidebarSize::Large
        );
    }
}
