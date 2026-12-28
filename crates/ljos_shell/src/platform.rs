//! The desktop's platform services (ARCHITECTURE.md §15), and a phone's:
//! the system clipboard and dialogs, the system's opener of URLs, the
//! application's own directories on a phone, an HTTPS fetcher (`network`),
//! the application's badge where the desktop has one (`badge.rs`), what the
//! system prefers beyond the colour scheme (`settings.rs`), and the window
//! system's name for `Qt.platform`. A run with no display (`headless`)
//! keeps the in-process clipboard and dialogs and opens nothing.
//!
//! Drags from other applications are not handled here: the shell follows
//! them per window (`drags`), and the window's `LjosView` hands them to its
//! scene's DropAreas (`ljos_egui`). Only the view knows where its scene is
//! and which tree it shows, and one path delivers a drop once.

use std::sync::Arc;

use ljos_engine::Engine;
use ljos_platform::Platform;

/// Gives a desktop application the system's services. Only the shell's
/// own loop does this: an application shown in another host (eframe, a
/// test) keeps the in-process ones.
pub(crate) fn install(engine: &Engine, display: Display, wake: impl Fn() + Send + Sync + 'static) {
    let platform = Platform::of(engine);
    // An answer from a dialog's thread wakes the loop; nothing waits for
    // one by looking.
    platform.set_waker(wake);
    if display != Display::None {
        install_desktop(engine, &platform);
    }
    #[cfg(feature = "network")]
    platform.set_fetcher(Arc::new(ljos_platform::HttpFetcher::new()));
    // A shaken build whose QML reached no address on the network links no
    // client: a request a computed value makes says how to build it in.
    #[cfg(not(feature = "network"))]
    platform.set_fetcher(Arc::new(ljos_platform::NetworkLeftOut));
    crate::settings::install(engine);
    crate::network::install(engine);
    install_system_icons(engine, display);
    // A screen reader reads windows, and there is none to read.
    if display != Display::None {
        crate::screen_reader::watch(engine);
    }
    platform.set_plugin_name(plugin_name(display));
}

/// Makes `icon.name` show the system's icon of that name where the system
/// has an icon theme Ljós can draw, as Qt's platform does: SF Symbols on
/// macOS and iOS, and on a Linux desktop the freedesktop icon theme the
/// desktop names (the settings portal says it as it changes, `gsettings`
/// when an icon is asked for before it has). A Linux run with no display
/// has none, as Qt's offscreen platform has none; elsewhere a name keeps
/// showing nothing.
fn install_system_icons(engine: &Engine, display: Display) {
    #[cfg(any(target_os = "macos", target_os = "ios"))]
    {
        let _ = display;
        crate::system_icons::install(engine);
    }
    #[cfg(target_os = "linux")]
    if display != Display::None {
        ljos_controls::set_xdg_icon_theme(engine, gsettings_icon_theme);
    }
    #[cfg(not(any(target_os = "macos", target_os = "ios", target_os = "linux")))]
    let _ = (engine, display);
}

/// The icon theme GNOME's settings name (`gsettings` prints `'Adwaita'`),
/// or none where there is no `gsettings` or it names none.
#[cfg(target_os = "linux")]
fn gsettings_icon_theme() -> Option<String> {
    icon_theme_from_gsettings(|args| {
        let out = std::process::Command::new("gsettings")
            .args(args)
            .stdin(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .output()
            .ok()?;
        Some((out.status.success(), out.stdout))
    })
}

/// What [`gsettings_icon_theme`] makes of what `run` gives for the
/// arguments it is called with: whether the command succeeded and what
/// it printed, or nothing when there is no such command. The command is
/// passed in so a test can stand in for a desktop that has none.
#[cfg(any(test, target_os = "linux"))]
fn icon_theme_from_gsettings(
    run: impl FnOnce(&[&str]) -> Option<(bool, Vec<u8>)>,
) -> Option<String> {
    let (succeeded, printed) = run(&["get", "org.gnome.desktop.interface", "icon-theme"])?;
    if !succeeded {
        return None;
    }
    gsettings_string(&String::from_utf8(printed).ok()?)
}

/// A string as `gsettings get` prints it: quoted, as GVariant text is.
#[cfg(any(test, target_os = "linux"))]
fn gsettings_string(printed: &str) -> Option<String> {
    let printed = printed.trim();
    let inner = printed
        .strip_prefix('\'')
        .and_then(|p| p.strip_suffix('\''))
        .or_else(|| printed.strip_prefix('"').and_then(|p| p.strip_suffix('"')))
        .unwrap_or(printed);
    (!inner.is_empty()).then(|| inner.to_owned())
}

/// What only a run on the user's desktop is given: the clipboard, dialogs,
/// opener and badge are the user's own, which a run nobody sees must not
/// take over.
fn install_desktop(engine: &Engine, platform: &std::rc::Rc<Platform>) {
    // A phone's clipboard and opener are the system's, reached through its
    // Java side; its files are in the directories the system keeps for the
    // application, and a file or folder dialog is the system's document
    // picker. What the system guards it asks the user for itself.
    #[cfg(target_os = "android")]
    let opener = {
        use ljos_platform::android::{AndroidClipboard, AndroidOpener, app_directories};
        platform.set_clipboard(std::rc::Rc::new(AndroidClipboard));
        platform.set_open_url(std::rc::Rc::new(AndroidOpener));
        platform.set_dialogs(std::rc::Rc::new(
            ljos_platform::android_documents::AndroidDialogs,
        ));
        platform.set_permissions(std::rc::Rc::new(
            ljos_platform::android_permissions::AndroidPermissions,
        ));
        if let Some((files, cache)) = app_directories() {
            platform.set_env(ljos_platform::PathEnv::application(&files, &cache));
        }
        true
    };
    // An iPhone's clipboard is UIKit's pasteboard. rfd, the desktop's
    // dialogs, has no iOS side, so the file and message dialogs stay the
    // drawn ones the platform starts with; nor is there an opener yet.
    #[cfg(target_os = "ios")]
    let opener = {
        platform.set_clipboard(std::rc::Rc::new(ljos_platform::ios::UiKitClipboard));
        false
    };
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    let opener = {
        if let Some(clipboard) = ljos_platform::native::SystemClipboard::connect() {
            platform.set_clipboard(std::rc::Rc::new(clipboard));
        }
        platform.set_dialogs(std::rc::Rc::new(
            ljos_platform::native::SystemDialogs::default(),
        ));
        ljos_platform::native::SystemOpener::AVAILABLE
    };
    if opener {
        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        platform.set_open_url(std::rc::Rc::new(ljos_platform::native::SystemOpener));
    } else {
        engine.log(
            ljos_engine::LogLevel::Info,
            ljos_platform::CATEGORY,
            format!(
                "Qt.openUrlExternally opens nothing on {}: there is no opener for it yet",
                std::env::consts::OS
            ),
        );
    }
    if let Some(badge) = crate::badge::service(platform) {
        platform.set_badge(badge);
    }
    #[cfg(target_os = "macos")]
    if let Some(bar) = crate::appkit_menu::AppKitMenuBar::new(platform) {
        platform.set_menu_bar(std::rc::Rc::new(bar));
    }
    #[cfg(target_os = "macos")]
    if let Some(toolbars) = crate::appkit_toolbar::AppKitToolbars::new(platform) {
        platform.set_toolbars(std::rc::Rc::new(toolbars));
    }
}

/// What the application is shown on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Display {
    /// A Wayland compositor.
    Wayland,
    /// The platform's other window system: X11, or the only one there is.
    Other,
    /// None: the run is headless.
    None,
}

/// Tells the platform that drags from other applications cannot come: on
/// Wayland, when the shell's own data device could not be set up
/// (`wayland_drag`), as winit 0.30 has none there.
pub(crate) fn note_no_wayland_drops(engine: &Engine) {
    Platform::of(engine).set_external_drops_unavailable(engine, NO_WAYLAND_DROPS);
}

/// Why files from other applications do not come on Wayland, and how to
/// have them.
const NO_WAYLAND_DROPS: &str = "the compositor offers no data device to take drags from; run \
    the application on X11 or XWayland, with LJOS_PREFER_X11=1 or ShellConfig::prefer_x11, in \
    a program built with the feature `x11` (on by default)";

/// What the log says of X11 asked for (`prefers_x11`) in a program that
/// has none; `None` where it has, and where there is no X11 to have.
pub(crate) fn x11_not_built_said(preferred: bool) -> Option<&'static str> {
    let missing = cfg!(all(
        not(feature = "x11"),
        unix,
        not(target_vendor = "apple"),
        not(target_os = "android")
    ));
    (preferred && missing).then_some(
        "the application's windows were to open on X11, and it is built without X11: the \
         feature `x11` of the `ljos` crate adds it; they open on Wayland",
    )
}

/// Whether the shell asks for X11: the environment's `LJOS_PREFER_X11`
/// when it says yes or no, else the application's choice.
pub(crate) fn prefers_x11(config: bool, env: Option<&str>) -> bool {
    match env.map(str::trim) {
        Some("1" | "true" | "yes") => true,
        Some("0" | "false" | "no") => false,
        _ => config,
    }
}

/// What Qt calls the window system: the name of its platform plugin.
/// With no display it is Qt's `offscreen` on every system.
fn plugin_name(display: Display) -> &'static str {
    if display == Display::None {
        "offscreen"
    } else if cfg!(target_os = "macos") {
        "cocoa"
    } else if cfg!(target_os = "windows") {
        "windows"
    } else if cfg!(target_os = "android") {
        "android"
    } else if cfg!(target_os = "ios") {
        "ios"
    } else if display == Display::Wayland {
        "wayland"
    } else {
        "xcb"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_environment_says_yes_or_no_to_x11_and_else_the_application_does() {
        assert!(prefers_x11(false, Some("1")));
        assert!(prefers_x11(false, Some("true")));
        assert!(!prefers_x11(true, Some("0")));
        assert!(!prefers_x11(true, Some("no")));
        assert!(prefers_x11(true, None));
        assert!(!prefers_x11(false, None));
        assert!(prefers_x11(true, Some("")));
        assert!(!prefers_x11(false, Some("maybe")));
    }

    #[test]
    fn the_window_system_is_named_by_what_the_host_speaks() {
        if cfg!(all(
            unix,
            not(target_vendor = "apple"),
            not(target_os = "android")
        )) {
            assert_eq!(plugin_name(Display::Wayland), "wayland");
            assert_eq!(plugin_name(Display::Other), "xcb");
        }
        assert_eq!(plugin_name(Display::None), "offscreen");
    }

    #[test]
    fn gsettings_names_the_icon_theme_in_quotes() {
        assert_eq!(gsettings_string("'Adwaita'\n").as_deref(), Some("Adwaita"));
        assert_eq!(
            gsettings_string("\"Papirus-Dark\"").as_deref(),
            Some("Papirus-Dark")
        );
        assert_eq!(gsettings_string("breeze").as_deref(), Some("breeze"));
        assert_eq!(gsettings_string("''\n"), None);
        assert_eq!(gsettings_string("  \n"), None);
    }

    #[test]
    fn the_icon_theme_is_what_gsettings_prints_when_it_succeeds() {
        let printing = |succeeded: bool, printed: &'static [u8]| {
            move |args: &[&str]| {
                assert_eq!(args, ["get", "org.gnome.desktop.interface", "icon-theme"]);
                Some((succeeded, printed.to_vec()))
            }
        };
        assert_eq!(
            icon_theme_from_gsettings(printing(true, b"'Adwaita'\n")).as_deref(),
            Some("Adwaita")
        );
        assert_eq!(
            icon_theme_from_gsettings(printing(false, b"'Adwaita'\n")),
            None,
            "a failed command names no theme, whatever it printed"
        );
        assert_eq!(icon_theme_from_gsettings(printing(true, b"''\n")), None);
        assert_eq!(
            icon_theme_from_gsettings(printing(true, b"'\xff'\n")),
            None,
            "output that is not UTF-8 names no theme"
        );
        assert_eq!(
            icon_theme_from_gsettings(|_| None),
            None,
            "a desktop with no gsettings names no theme"
        );
    }
}
