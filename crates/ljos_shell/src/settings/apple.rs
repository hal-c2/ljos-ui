//! What macOS says, as the settings it is: one [`read`] of a [`Source`],
//! which `workspace` makes of AppKit and a test of plain values. Every
//! notification `workspace` hears calls [`heard`], so what an application
//! starts with and what it is told after are the same function of what the
//! system says.
//!
//! Sources: Apple's NSWorkspace reference (its accessibility display
//! properties), NSColor's `controlAccentColor`, NSAppearance's
//! `performAsCurrentDrawingAppearance:`, NSUserDefaults, and NSProcessInfo's
//! `operatingSystemVersion` (developer.apple.com/documentation);
//! docs/research/liquid-glass.md §7.

use ljos_a11y::{Accent, Contrast, HostPrefs, SidebarSize, SystemColor};
use ljos_platform::Post;

/// `NSWorkspace`'s accessibility display options.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Display {
    pub(crate) reduce_motion: bool,
    pub(crate) increase_contrast: bool,
    pub(crate) reduce_transparency: bool,
    pub(crate) differentiate_without_color: bool,
}

/// What the system says, as AppKit and Foundation give it.
pub(crate) trait Source {
    /// The accessibility display options.
    fn display(&self) -> Display;
    /// The major version of macOS (`operatingSystemVersion`).
    fn os_major(&self) -> isize;
    /// `controlAccentColor` drawn under the dark (`darkAqua`) or the light
    /// (`aqua`) appearance, as sRGB channels from 0 to 1; `None` where the
    /// system cannot say.
    fn accent(&self, dark: bool) -> Option<[f64; 3]>;
    /// The global defaults key `AppleAccentColor`: the colour the user
    /// picked in Appearance settings, `None` under Multicolor, where
    /// `controlAccentColor` is the system's blue all the same.
    fn accent_picked(&self) -> Option<isize>;
    /// The global defaults key `NSGlassTintAmount`: where the Liquid Glass
    /// slider of Appearance settings stands, `None` while the user has not
    /// moved it.
    fn glass_tint(&self) -> Option<f64>;
    /// The global defaults key `NSTableViewDefaultSizeMode`: the sidebar
    /// icon size of Appearance settings, `None` while the user has not
    /// picked one.
    fn sidebar_size_mode(&self) -> Option<isize>;
}

/// Everything the system says, as one report. A pure function of `source`.
pub(crate) fn read(source: &impl Source) -> HostPrefs {
    let display = source.display();
    // A colour the sRGB space cannot hold is drawn at its edge: a colour
    // AppKit says is a colour, unlike a portal's out of range, which says
    // there is none.
    let color = |dark| {
        source
            .accent(dark)
            .and_then(|[r, g, b]| SystemColor::from_unit(clamp(r), clamp(g), clamp(b)))
    };
    let accent = match (color(false), color(true)) {
        // Under Multicolor an application shows its own accent; only a
        // colour the user picked takes its place.
        (Some(_), _) | (_, Some(_)) if source.accent_picked().is_none() => Some(None),
        (Some(light), Some(dark)) => Some(Some(Accent { light, dark })),
        (Some(one), None) | (None, Some(one)) => Some(Some(Accent::same(one))),
        (None, None) => None,
    };
    HostPrefs {
        reduced_motion: Some(display.reduce_motion),
        contrast: Some(if display.increase_contrast {
            Contrast::High
        } else {
            Contrast::NoPreference
        }),
        reduced_transparency: Some(display.reduce_transparency),
        differentiate_without_color: Some(display.differentiate_without_color),
        // An application linked against an SDK older than macOS 11 is told
        // 10.16 for any later system; such an application has no glass of
        // its own, so being told no is right for it.
        liquid_glass: Some(source.os_major() >= 26),
        // A slider never moved stands at Clear, the system's default.
        glass_tint: Some(source.glass_tint().unwrap_or(0.0)),
        accent,
        // Never picked, or a number AppKit gives no size, is the system's
        // default, medium.
        sidebar_size: Some(
            source
                .sidebar_size_mode()
                .and_then(SidebarSize::of_size_mode)
                .unwrap_or_default(),
        ),
        ..HostPrefs::default()
    }
}

fn clamp(channel: f64) -> f64 {
    if channel.is_nan() {
        channel
    } else {
        channel.clamp(0.0, 1.0)
    }
}

/// The system said something changed: what it says now goes to the Engine.
pub(crate) fn heard(post: &Post, source: &impl Source) {
    super::report(post, read(source));
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use ljos_a11y::{ColorScheme, GlassLook};
    use ljos_platform::Platform;

    use super::*;

    /// A Mac as a test says it is.
    #[derive(Default)]
    struct Fake {
        display: Display,
        major: isize,
        light: Option<[f64; 3]>,
        dark: Option<[f64; 3]>,
        tint: Option<f64>,
        picked: Option<isize>,
        sidebar: Option<isize>,
        reads: Cell<u32>,
    }

    impl Source for Fake {
        fn display(&self) -> Display {
            self.reads.set(self.reads.get() + 1);
            self.display
        }
        fn os_major(&self) -> isize {
            self.major
        }
        fn accent(&self, dark: bool) -> Option<[f64; 3]> {
            if dark { self.dark } else { self.light }
        }
        fn glass_tint(&self) -> Option<f64> {
            self.tint
        }
        fn accent_picked(&self) -> Option<isize> {
            self.picked
        }
        fn sidebar_size_mode(&self) -> Option<isize> {
            self.sidebar
        }
    }

    fn rgb(r: u8, g: u8, b: u8) -> SystemColor {
        SystemColor::rgb(r, g, b)
    }

    #[test]
    fn a_mac_that_says_little_reads_as_its_defaults() {
        let said = read(&Fake {
            major: 15,
            ..Fake::default()
        });
        assert_eq!(said.reduced_motion, Some(false));
        assert_eq!(said.contrast, Some(Contrast::NoPreference));
        assert_eq!(said.liquid_glass, Some(false));
        assert_eq!(said.glass_tint, Some(0.0));
        assert_eq!(said.accent, None);
        assert_eq!(said.sidebar_size, Some(SidebarSize::Medium));
    }

    #[test]
    fn the_sidebar_icon_size_is_appkits_default_row_size() {
        let size = |sidebar| {
            read(&Fake {
                sidebar,
                ..Fake::default()
            })
            .sidebar_size
        };
        assert_eq!(size(Some(1)), Some(SidebarSize::Small));
        assert_eq!(size(Some(2)), Some(SidebarSize::Medium));
        assert_eq!(size(Some(3)), Some(SidebarSize::Large));
        // 0 is AppKit's "custom": no size of its own.
        assert_eq!(size(Some(0)), Some(SidebarSize::Medium));
    }

    #[test]
    fn every_setting_is_read_from_its_source() {
        let said = read(&Fake {
            display: Display {
                reduce_motion: true,
                increase_contrast: true,
                reduce_transparency: true,
                differentiate_without_color: true,
            },
            major: 26,
            // Blue, picked (`AppleAccentColor` 4): a little lighter under
            // Dark Mode.
            light: Some([0.0, 122.0 / 255.0, 1.0]),
            dark: Some([10.0 / 255.0, 132.0 / 255.0, 1.0]),
            tint: Some(0.387),
            picked: Some(4),
            ..Fake::default()
        });
        assert_eq!(said.reduced_motion, Some(true));
        assert_eq!(said.contrast, Some(Contrast::High));
        assert_eq!(said.reduced_transparency, Some(true));
        assert_eq!(said.differentiate_without_color, Some(true));
        assert_eq!(said.liquid_glass, Some(true));
        assert_eq!(said.glass_tint, Some(0.387));
        let accent = said.accent.flatten().expect("an accent");
        assert_eq!(accent.in_scheme(ColorScheme::Light), rgb(0x00, 0x7a, 0xff));
        assert_eq!(accent.in_scheme(ColorScheme::Dark), rgb(0x0a, 0x84, 0xff));
    }

    #[test]
    fn an_accent_drawn_once_is_drawn_for_both_and_outside_srgb_at_its_edge() {
        let said = read(&Fake {
            light: Some([1.02, 0.584, -0.01]),
            picked: Some(1),
            ..Fake::default()
        });
        assert_eq!(said.accent, Some(Some(Accent::same(rgb(0xff, 0x95, 0x00)))));
    }

    #[test]
    fn multicolor_says_there_is_no_accent() {
        // `controlAccentColor` is the system's blue under Multicolor, and
        // `AppleAccentColor` is not set.
        let said = read(&Fake {
            light: Some([0.0, 122.0 / 255.0, 1.0]),
            dark: Some([10.0 / 255.0, 132.0 / 255.0, 1.0]),
            ..Fake::default()
        });
        assert_eq!(said.accent, Some(None));
    }

    #[test]
    fn what_is_heard_is_read_once_and_reaches_the_engine() {
        let engine = ljos_engine::Engine::new();
        let platform = Platform::of(&engine);
        let mac = Fake {
            major: 26,
            // Purple, picked.
            picked: Some(5),
            light: Some([
                0xaf as f64 / 255.0,
                0x52 as f64 / 255.0,
                0xde as f64 / 255.0,
            ]),
            tint: Some(0.75),
            ..Fake::default()
        };
        heard(&platform.poster(), &mac);
        assert_eq!(mac.reads.get(), 1);
        platform.deliver(&engine);
        let prefs = ljos_quick::system_prefs(&engine);
        assert!(prefs.liquid_glass);
        assert_eq!(prefs.glass_tint, 0.75);
        assert_eq!(prefs.glass_look(), GlassLook::Tinted);
        assert_eq!(prefs.accent, Some(Accent::same(rgb(0xaf, 0x52, 0xde))));
    }
}
