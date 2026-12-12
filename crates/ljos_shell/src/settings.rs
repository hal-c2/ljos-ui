//! What the system prefers: less motion, more contrast, larger text, less
//! transparency, shapes over colour, and the Liquid Glass of macOS 26 and
//! iOS 26, read when the application starts and again each time the
//! platform says one changed (`Qt.styleHints.accessibility`,
//! `Qt.styleHints.liquidGlass`, `Qt.styleHints.glassTint`), and the accent
//! colour the user picked (`Qt.styleHints.accentColor`). The colour scheme
//! comes from winit through egui (`ljos_egui`), and on Linux, where winit
//! says none, from the portal.
//!
//! Sources: Apple's NSWorkspace, NSProcessInfo, NSColor, NSUserDefaults and
//! UIAccessibility references (developer.apple.com/documentation/appkit/nsworkspace,
//! /foundation/processinfo, /appkit/nscolor/controlaccentcolor,
//! /foundation/nsuserdefaults, /uikit/uiaccessibility); the portal's
//! Settings reference (flatpak.github.io/xdg-desktop-portal); Microsoft's
//! SystemParametersInfo and WM_SETTINGCHANGE references
//! (learn.microsoft.com); docs/research/liquid-glass.md §7.
//!
//! - Linux: the desktop's settings portal (`org.freedesktop.portal.Settings`
//!   on the session bus): its `ReadAll` at start and its `SettingChanged`
//!   signal after, heard on a thread of its own that sleeps until the bus
//!   has a message. The keys are those of [`ljos_a11y::DesktopSettings`],
//!   the colour scheme and the accent colour (`org.freedesktop.appearance`
//!   `accent-color`, which GNOME and KDE fill in) among them. Without a
//!   portal nothing is said, and the application keeps the defaults. The
//!   desktop's interface font is
//!   heard there too, and becomes the application font
//!   (`crate::desktop_font::followed`). No Linux desktop has Liquid Glass
//!   or a transparency setting the portal says.
//! - macOS: `NSWorkspace`'s `accessibilityDisplayShouldReduceMotion`,
//!   `accessibilityDisplayShouldIncreaseContrast`,
//!   `accessibilityDisplayShouldReduceTransparency` and
//!   `accessibilityDisplayShouldDifferentiateWithoutColor`, read again on
//!   its `NSWorkspaceAccessibilityDisplayOptionsDidChangeNotification`.
//!   Liquid Glass is the system's from macOS 26 on (`NSProcessInfo`). The
//!   accent is `NSColor.controlAccentColor` drawn under the light and the
//!   dark appearance, read again on `NSSystemColorsDidChangeNotification`.
//!   The Liquid Glass slider is the global defaults key
//!   `NSGlassTintAmount`, followed by key-value observing on the standard
//!   user defaults (`apple`). macOS has no text size for applications to
//!   follow, so none is said.
//! - iOS: `UIAccessibility`'s reduce motion, darker system colours, reduce
//!   transparency, differentiate without colour and button shapes, read
//!   again on each one's notification. Liquid Glass from iOS 26 on. iOS
//!   publishes neither the Clear or Tinted choice nor a system accent: a
//!   view's `tintColor` is the application's own.
//! - Windows: `SPI_GETCLIENTAREAANIMATION`, high contrast
//!   (`SPI_GETHIGHCONTRAST`), the text scale of the Accessibility
//!   settings (`TextScaleFactor` under `HKCU\Software\Microsoft\Accessibility`)
//!   and the transparency effects of Personalization (`EnableTransparency`
//!   under `HKCU\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize`),
//!   read again on `WM_SETTINGCHANGE` and on a change of the Accessibility
//!   key, by a thread with a hidden window that sleeps until either comes.
//!   The accent (`UISettings.GetColorValue(Accent)`) is WinRT's, which the
//!   shell does not link, so Windows says none.
//!
//! The environment's `LJOS_LIQUID_GLASS` (1 or 0), `LJOS_GLASS_LOOK`
//! (`clear` or `tinted`) and `LJOS_GLASS_TINT` (0 to 1) stay over what the
//! platform says: a designer wants to see glass, or a tint, on a system
//! that has neither.
//!
//! What a host hears is a report (`ljos_quick::report_system_prefs`): a
//! setting an application or a test set itself stays over it.

use std::sync::OnceLock;

use ljos_a11y::HostPrefs;
use ljos_engine::Engine;

/// Starts hearing the platform's settings. The watch ends with the engine.
pub(crate) fn install(engine: &Engine) {
    let post = ljos_platform::Platform::of(engine).poster();
    #[cfg(any(
        target_os = "linux",
        target_os = "macos",
        target_os = "windows",
        target_os = "ios"
    ))]
    {
        let watch = imp::watch(post);
        engine.extension::<Kept>().0.replace(Some(watch));
    }
    // Where nothing is heard, what the environment says is said once.
    #[cfg(not(any(
        target_os = "linux",
        target_os = "macos",
        target_os = "windows",
        target_os = "ios"
    )))]
    {
        if *environment() != HostPrefs::default() {
            report(&post, HostPrefs::default());
        }
    }
}

#[cfg(any(
    target_os = "linux",
    target_os = "macos",
    target_os = "windows",
    target_os = "ios"
))]
#[derive(Default)]
struct Kept(std::cell::RefCell<Option<imp::Watch>>);

/// What the environment says, read once.
// DECISION: a host reads LJOS_LIQUID_GLASS, LJOS_GLASS_LOOK and
// LJOS_GLASS_TINT (HostPrefs::from_environment, which `ljos render` shares),
// not ljos_quick: a test or the feature runner, which have no host, then see
// the same settings whatever the environment of the machine running them.
fn environment() -> &'static HostPrefs {
    static SAID: OnceLock<HostPrefs> = OnceLock::new();
    SAID.get_or_init(HostPrefs::from_environment)
}

/// Hands the platform's settings to the Engine, under the environment's.
fn report(post: &ljos_platform::Post, prefs: HostPrefs) {
    let prefs = environment().or(prefs);
    post.send(move |e: &Engine| ljos_quick::report_system_prefs(e, prefs));
}

/// [`report`], the start-up wait for them let go once the Engine has them.
#[cfg(target_os = "linux")]
fn report_settled(
    post: &ljos_platform::Post,
    prefs: HostPrefs,
    settled: ljos_platform::StartupWait,
) {
    let prefs = environment().or(prefs);
    post.send(move |e: &Engine| {
        ljos_quick::report_system_prefs(e, prefs);
        drop(settled);
    });
}

#[cfg(target_os = "linux")]
use portal as imp;

#[cfg(target_os = "linux")]
mod portal;

#[cfg(target_os = "macos")]
use workspace as imp;

#[cfg(any(test, target_os = "macos"))]
mod apple;

#[cfg(target_os = "macos")]
mod workspace;

#[cfg(target_os = "ios")]
use uikit as imp;

#[cfg(target_os = "ios")]
mod uikit;

#[cfg(target_os = "windows")]
use win32 as imp;

#[cfg(target_os = "windows")]
mod win32;
