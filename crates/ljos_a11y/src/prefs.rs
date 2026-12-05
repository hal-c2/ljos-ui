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
/// Apple publishes no API and no defaults key for the user's choice
/// (docs/research/liquid-glass.md §7), so no platform reports it: it is
/// `Clear` until an application, a test or `LJOS_GLASS_LOOK` says
/// otherwise. The numbers are `Qt.styleHints.glassLook`'s.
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
    /// Clear or Tinted Liquid Glass; see [`GlassLook`].
    pub glass_look: GlassLook,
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
            glass_look: GlassLook::Clear,
        }
    }
}

impl SystemPrefs {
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
    pub glass_look: Option<GlassLook>,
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
            glass_look: self.glass_look.unwrap_or(prefs.glass_look),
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
            glass_look: self.glass_look.or(under.glass_look),
        }
    }

    /// What the variables `LJOS_LIQUID_GLASS` (`1`/`0`, `true`/`false`)
    /// and `LJOS_GLASS_LOOK` (`clear`/`tinted`) say, given their values:
    /// a way to try an application under the look of a platform it does
    /// not run on, and to choose Tinted, which no platform reports. A
    /// value that means nothing says nothing.
    pub fn from_variables(liquid_glass: Option<&str>, glass_look: Option<&str>) -> HostPrefs {
        let flag = |v: &str| match v.trim().to_ascii_lowercase().as_str() {
            "1" | "true" | "yes" | "on" => Some(true),
            "0" | "false" | "no" | "off" => Some(false),
            _ => None,
        };
        HostPrefs {
            liquid_glass: liquid_glass.and_then(flag),
            glass_look: glass_look.and_then(GlassLook::named),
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
        assert_eq!(p.glass_look, GlassLook::Clear);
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
        let said = HostPrefs::from_variables(Some("1"), Some("tinted"));
        assert_eq!(said.liquid_glass, Some(true));
        assert_eq!(said.glass_look, Some(GlassLook::Tinted));
        assert_eq!(said.reduced_motion, None);
        let said = HostPrefs::from_variables(Some("off"), Some("glossy"));
        assert_eq!(said.liquid_glass, Some(false));
        assert_eq!(said.glass_look, None);
        assert_eq!(HostPrefs::from_variables(None, None), HostPrefs::default());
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
            glass_look: Some(GlassLook::Tinted),
            ..HostPrefs::default()
        }
        .over(before);
        assert_eq!(after.contrast, Contrast::High);
        assert!(after.reduced_motion);
        assert_eq!(after.glass_look, GlassLook::Tinted);
        assert!(!after.reduced_transparency);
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
}
