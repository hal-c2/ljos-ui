//! What the system prefers reaches QML through `Qt.styleHints`: the
//! host reports the platform's settings, and what the application set
//! itself stays over them.

use std::cell::RefCell;
use std::rc::Rc;

use crate::common;

use ljos::Engine;
use ljos::system::{
    Accent, ColorScheme, Contrast, DesktopSettings, GlassLook, HostPrefs, SettingValue,
    SidebarSize, SystemColor, SystemPrefs, report_system_prefs, system_prefs, update_system_prefs,
};

const MAIN: &str = r#"
import QtQuick
Item {
    property bool calm: Qt.styleHints.accessibility.motionPreference
                        === Qt.MotionPreference.ReducedMotion
    property int contrast: Qt.styleHints.accessibility.contrastPreference
    property real scale: Qt.styleHints.accessibility.fontScale
}
"#;

#[test]
fn a_desktops_settings_reach_qml() {
    let engine = ljos::engine();
    let root = common::create_main(&engine, MAIN);
    let mut desktop = DesktopSettings::default();
    assert!(desktop.set(
        "org.gnome.desktop.interface",
        "enable-animations",
        &SettingValue::Bool(false),
    ));
    assert!(desktop.set(
        "org.freedesktop.appearance",
        "contrast",
        &SettingValue::Uint(1),
    ));
    assert!(!desktop.set("org.example", "contrast", &SettingValue::Uint(1)));
    report_system_prefs(&engine, desktop.prefs());

    assert!(engine.read_by_name(root, "calm").to_boolean());
    assert_eq!(engine.read_by_name(root, "contrast").to_number(), 1.0);
    assert_eq!(system_prefs(&engine).contrast, Contrast::High);
}

#[test]
fn what_the_application_set_stays_over_the_hosts_reports() {
    let engine = ljos::engine();
    let root = common::create_main(&engine, MAIN);
    update_system_prefs(&engine, |p| p.reduced_motion = true);

    report_system_prefs(
        &engine,
        HostPrefs {
            reduced_motion: Some(false),
            font_scale: Some(1.5),
            ..HostPrefs::default()
        },
    );
    assert!(engine.read_by_name(root, "calm").to_boolean());
    assert_eq!(engine.read_by_name(root, "scale").to_number(), 1.5);

    // Set back to what the host said, it follows the host again.
    update_system_prefs(&engine, |p| p.reduced_motion = false);
    report_system_prefs(
        &engine,
        HostPrefs {
            reduced_motion: Some(true),
            ..HostPrefs::default()
        },
    );
    assert!(engine.read_by_name(root, "calm").to_boolean());
}

/// Each getter of one setting at the crate's root is tracked: what read it
/// runs again when the setting changes, and only then.
#[test]
fn a_read_of_one_setting_follows_it() {
    /// A setting by its name, and a change of it.
    type Change = (&'static str, fn(&mut SystemPrefs));
    const SETTINGS: [Change; 12] = [
        ("color_scheme", |p| p.color_scheme = ColorScheme::Dark),
        ("contrast", |p| p.contrast = Contrast::High),
        ("reduced_motion", |p| p.reduced_motion = true),
        ("font_scale", |p| p.font_scale = 1.5),
        ("screen_reader_active", |p| p.screen_reader_active = true),
        ("reduced_transparency", |p| p.reduced_transparency = true),
        ("differentiate_without_color", |p| {
            p.differentiate_without_color = true;
        }),
        ("show_borders", |p| p.show_borders = true),
        ("liquid_glass", |p| p.liquid_glass = !p.liquid_glass),
        ("glass_tint", |p| p.glass_tint = 0.9),
        ("accent", |p| p.accent = Some(Accent::same(BLUE))),
        ("sidebar_size", |p| p.sidebar_size = SidebarSize::Large),
    ];

    /// `of` names the settings whose change may run a read of `get` again.
    fn follows<T: PartialEq + std::fmt::Debug + 'static>(
        name: &str,
        get: fn(&Engine) -> T,
        of: &[&str],
        change: fn(&mut SystemPrefs),
        want: [T; 2],
    ) {
        let engine = ljos::engine();
        let seen: Rc<RefCell<Vec<T>>> = Rc::default();
        let reads = Rc::clone(&seen);
        engine
            .effect(move |e| reads.borrow_mut().push(get(e)))
            .expect("an effect");
        update_system_prefs(&engine, change);
        assert_eq!(*seen.borrow(), want, "{name}");
        // The same settings told again are no change.
        update_system_prefs(&engine, change);
        assert_eq!(seen.borrow().len(), 2, "{name}");
        // A change of any other setting does not run it.
        for (other, change) in SETTINGS.iter().filter(|(s, _)| !of.contains(s)) {
            let before = system_prefs(&engine);
            update_system_prefs(&engine, change);
            assert_ne!(system_prefs(&engine), before, "{other} changed");
            assert_eq!(seen.borrow().len(), 2, "{name} read again for {other}");
        }
    }
    const BLUE: SystemColor = SystemColor { r: 0, g: 0, b: 255 };

    follows(
        "color_scheme",
        ljos::color_scheme,
        &["color_scheme"],
        |p| p.color_scheme = ColorScheme::Dark,
        [SystemPrefs::default().color_scheme, ColorScheme::Dark],
    );
    follows(
        "contrast",
        ljos::contrast,
        &["contrast"],
        |p| p.contrast = Contrast::High,
        [SystemPrefs::default().contrast, Contrast::High],
    );
    follows(
        "reduced_motion",
        ljos::reduced_motion,
        &["reduced_motion"],
        |p| p.reduced_motion = true,
        [false, true],
    );
    follows(
        "font_scale",
        ljos::font_scale,
        &["font_scale"],
        |p| p.font_scale = 1.5,
        [1.0, 1.5],
    );
    follows(
        "screen_reader_active",
        ljos::screen_reader_active,
        &["screen_reader_active"],
        |p| p.screen_reader_active = true,
        [false, true],
    );
    follows(
        "reduced_transparency",
        ljos::reduced_transparency,
        &["reduced_transparency"],
        |p| p.reduced_transparency = true,
        [false, true],
    );
    follows(
        "show_borders",
        ljos::show_borders,
        &["show_borders", "differentiate_without_color"],
        |p| p.show_borders = true,
        [false, true],
    );
    follows(
        "show_borders, by differentiate_without_color",
        ljos::show_borders,
        &["show_borders", "differentiate_without_color"],
        |p| p.differentiate_without_color = true,
        [false, true],
    );
    follows(
        "liquid_glass",
        ljos::liquid_glass,
        &["liquid_glass"],
        |p| p.liquid_glass = !SystemPrefs::default().liquid_glass,
        [
            SystemPrefs::default().liquid_glass,
            !SystemPrefs::default().liquid_glass,
        ],
    );
    follows(
        "glass_look",
        ljos::glass_look,
        // From Tinted to a tint nearer to it than to Clear: the same look.
        &[],
        |p| p.glass_tint = 1.0,
        [GlassLook::Clear, GlassLook::Tinted],
    );
    follows(
        "glass_tint",
        ljos::glass_tint,
        &["glass_tint"],
        |p| p.glass_tint = 0.25,
        [0.0, 0.25],
    );
    follows(
        "sidebar_size",
        ljos::sidebar_size,
        &["sidebar_size"],
        |p| p.sidebar_size = SidebarSize::Large,
        [SidebarSize::Medium, SidebarSize::Large],
    );
    follows(
        "accent_color",
        ljos::accent_color,
        &["accent"],
        |p| p.accent = Some(Accent::same(BLUE)),
        [None, Some(ljos::prelude::Color::from_rgba8(0, 0, 255, 255))],
    );
}
