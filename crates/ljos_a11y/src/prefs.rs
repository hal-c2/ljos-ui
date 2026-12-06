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

    /// `#rrggbb`, as a scenario writes it.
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
    /// The accent colour the user picked, or `None` while the system names
    /// none and a style keeps its own.
    pub accent: Option<Accent>,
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
            accent: None,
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
    /// `Some(None)`: the system says the user picked no accent.
    pub accent: Option<Option<Accent>>,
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
            accent: self.accent.unwrap_or(prefs.accent),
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
        assert_eq!(p.accent, None);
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
            ..HostPrefs::default()
        }
        .over(before);
        assert_eq!(after.contrast, Contrast::High);
        assert!(after.reduced_motion);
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
