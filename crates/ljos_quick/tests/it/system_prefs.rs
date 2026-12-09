//! What the system prefers, as the scene and QML see it: a change is one
//! frame, telling the same again is none, and motion and the size of text
//! follow.

use crate::common;

use std::cell::Cell;
use std::rc::Rc;

use common::*;
use ljos_a11y::{Accent, ColorScheme, Contrast, GlassLook, HostPrefs, SystemColor, SystemPrefs};
use ljos_engine::{Color, Value};
use ljos_quick::{report_system_prefs, set_system_prefs, system_prefs, update_system_prefs};
use ljos_runtime::Time;

const HINTS: &str = r#"
import QtQuick
Item {
    objectName: "root"
    width: 200; height: 100
    property int scheme: Qt.styleHints.colorScheme
    property int contrast: Qt.styleHints.accessibility.contrastPreference
    property int motion: Qt.styleHints.accessibility.motionPreference
    property int told: 0
    onSchemeChanged: told++
}
"#;

#[test]
fn a_system_that_was_told_nothing_prefers_nothing() {
    let e = engine();
    assert_eq!(system_prefs(&e), SystemPrefs::default());
    let root = load(&e, HINTS);
    assert_eq!(
        num(&e, root, "scheme"),
        f64::from(ColorScheme::Light.qt_value())
    );
    assert_eq!(num(&e, root, "contrast"), 0.0);
    assert_eq!(num(&e, root, "motion"), 0.0);
}

#[test]
fn a_change_is_one_frame_and_the_same_again_is_none() {
    let e = engine();
    let root = load(&e, HINTS);
    let mut s = scene(&e, root, 200.0, 100.0);
    frame(&mut s, &e);
    assert!(!s.needs_frame());
    let woke = Rc::new(Cell::new(0));
    let w = woke.clone();
    s.set_waker(move || w.set(w.get() + 1));

    // The binding's first value may have been a change of its own.
    let told = num(&e, root, "told");
    update_system_prefs(&e, |p| {
        p.color_scheme = ColorScheme::Dark;
        p.contrast = Contrast::High;
        p.reduced_motion = true;
    });
    assert!(woke.get() > 0, "a change asks for a frame");
    s.frame(&e, Time::from_millis(16));
    assert_eq!(
        num(&e, root, "scheme"),
        f64::from(ColorScheme::Dark.qt_value())
    );
    assert_eq!(num(&e, root, "contrast"), 1.0);
    assert_eq!(num(&e, root, "motion"), 1.0);
    assert_eq!(num(&e, root, "told"), told + 1.0);
    assert!(!s.needs_frame());

    // Nothing polls: the same settings told again wake nobody and tell
    // QML nothing.
    let before = woke.get();
    set_system_prefs(&e, system_prefs(&e));
    assert_eq!(woke.get(), before);
    assert!(!s.needs_frame());
    assert_eq!(num(&e, root, "told"), told + 1.0);
}

#[test]
fn a_font_scale_that_makes_no_sense_is_the_size_as_written() {
    let e = engine();
    for scale in [0.0, -2.0, f64::NAN, f64::INFINITY] {
        update_system_prefs(&e, |p| p.font_scale = scale);
        assert_eq!(system_prefs(&e).font_scale, 1.0, "{scale}");
    }
    update_system_prefs(&e, |p| p.font_scale = 1.5);
    assert_eq!(system_prefs(&e).font_scale, 1.5);
}

const SCALED: &str = r#"
import QtQuick
Item {
    width: 400; height: 200
    Text { objectName: "scaled"; text: "Hello there"; font.pixelSize: 20 }
    Text {
        objectName: "fixed"; y: 100; text: "Hello there"
        font.pixelSize: 20; font.scaleWithSystem: false
    }
}
"#;

#[test]
fn text_grows_with_the_system_unless_it_says_not_to() {
    let e = engine();
    let root = load(&e, SCALED);
    let mut s = scene(&e, root, 400.0, 200.0);
    frame(&mut s, &e);
    let (scaled, fixed) = (find(&e, root, "scaled"), find(&e, root, "fixed"));
    let width = num(&e, scaled, "implicitWidth");
    assert_eq!(num(&e, fixed, "implicitWidth"), width);

    update_system_prefs(&e, |p| p.font_scale = 2.0);
    s.frame(&e, Time::from_millis(16));
    let grown = num(&e, scaled, "implicitWidth");
    assert!(grown > width * 1.8, "{grown} is not about twice {width}");
    assert_eq!(num(&e, fixed, "implicitWidth"), width);
}

const SLIDE: &str = r#"
import QtQuick
Item {
    width: 400; height: 200
    Rectangle {
        objectName: "box"
        width: 20; height: 20
        NumberAnimation on x { objectName: "slide"; from: 0; to: 300; duration: 1000 }
    }
}
"#;

#[test]
fn with_reduced_motion_a_slide_is_at_its_end_at_once() {
    let e = engine();
    update_system_prefs(&e, |p| p.reduced_motion = true);
    let root = load(&e, SLIDE);
    let mut s = scene(&e, root, 400.0, 200.0);
    s.frame(&e, Time::ZERO);
    s.frame(&e, Time::from_millis(16));
    let b = find(&e, root, "box");
    assert_eq!(num(&e, b, "x"), 300.0);
    // And then there is nothing left to wait for.
    let out = s.frame(&e, Time::from_millis(32));
    assert_eq!(out.next_wake, None);
    assert!(!s.needs_frame());
}

const FADE_AND_SPIN: &str = r#"
import QtQuick
Item {
    width: 400; height: 200
    Rectangle {
        objectName: "box"
        width: 20; height: 20
        NumberAnimation on opacity { from: 1; to: 0; duration: 1000 }
    }
    Rectangle {
        objectName: "ring"
        width: 20; height: 20
        RotationAnimation on rotation { from: 0; to: 360; duration: 1200; loops: Animation.Infinite }
    }
}
"#;

#[test]
fn with_reduced_motion_a_fade_is_short_and_then_nothing_waits() {
    let e = engine();
    update_system_prefs(&e, |p| p.reduced_motion = true);
    let root = load(&e, FADE_AND_SPIN);
    let mut s = scene(&e, root, 400.0, 200.0);
    s.frame(&e, Time::ZERO);
    s.frame(&e, Time::from_millis(75));
    let b = find(&e, root, "box");
    let o = num(&e, b, "opacity");
    assert!((o - 0.5).abs() < 0.05, "{o} is not halfway");
    s.frame(&e, Time::from_millis(150));
    assert_eq!(num(&e, b, "opacity"), 0.0);
}

#[test]
fn with_reduced_motion_an_endless_turn_keeps_its_pace() {
    let e = engine();
    update_system_prefs(&e, |p| p.reduced_motion = true);
    let root = load(&e, FADE_AND_SPIN);
    let mut s = scene(&e, root, 400.0, 200.0);
    s.frame(&e, Time::ZERO);
    let out = s.frame(&e, Time::from_millis(300));
    let r = num(&e, find(&e, root, "ring"), "rotation");
    assert!((r - 90.0).abs() < 1.0, "{r} is not a quarter turn");
    assert!(out.next_wake.is_some(), "it still asks for frames");
}

#[test]
fn without_it_the_same_animation_takes_its_time() {
    let e = engine();
    let root = load(&e, SLIDE);
    let mut s = scene(&e, root, 400.0, 200.0);
    s.frame(&e, Time::ZERO);
    s.frame(&e, Time::from_millis(16));
    let x = num(&e, find(&e, root, "box"), "x");
    assert!(x < 300.0, "{x}");
}

#[test]
fn what_a_test_sets_stays_over_the_hosts_reports_until_it_is_the_hosts_again() {
    let e = engine();
    let root = load(&e, HINTS);
    let calm = |reduced| HostPrefs {
        reduced_motion: Some(reduced),
        ..HostPrefs::default()
    };
    report_system_prefs(&e, calm(true));
    assert_eq!(num(&e, root, "motion"), 1.0);

    update_system_prefs(&e, |p| p.reduced_motion = false);
    report_system_prefs(&e, calm(false));
    report_system_prefs(&e, calm(true));
    assert_eq!(num(&e, root, "motion"), 0.0, "the test's setting stays");
    // What the report does not hold still follows the host.
    report_system_prefs(
        &e,
        HostPrefs {
            contrast: Some(Contrast::High),
            ..HostPrefs::default()
        },
    );
    assert_eq!(num(&e, root, "contrast"), 1.0);

    // Set to what the host says, it is the host's again.
    update_system_prefs(&e, |p| p.reduced_motion = true);
    report_system_prefs(&e, calm(false));
    assert_eq!(num(&e, root, "motion"), 0.0);
}

const GLASS: &str = r#"
import QtQuick
Item {
    objectName: "root"
    property bool solid: Qt.styleHints.accessibility.reducedTransparency
    property bool plain: Qt.styleHints.accessibility.differentiateWithoutColor
    property bool shapes: Qt.styleHints.accessibility.showBorders
    property bool glass: Qt.styleHints.liquidGlass
    property int look: Qt.styleHints.glassLook
    property real tint: Qt.styleHints.glassTint
}
"#;

#[test]
fn the_glass_settings_reach_qml_and_follow_the_host() {
    let e = engine();
    let root = load(&e, GLASS);
    for name in ["solid", "plain", "shapes", "glass", "look", "tint"] {
        assert_eq!(num(&e, root, name), 0.0, "{name}");
    }
    assert!(!ljos_quick::reduced_transparency(&e));
    assert_eq!(ljos_quick::glass_look(&e), GlassLook::Clear);

    report_system_prefs(
        &e,
        HostPrefs {
            reduced_transparency: Some(true),
            differentiate_without_color: Some(true),
            liquid_glass: Some(true),
            glass_tint: Some(1.0),
            ..HostPrefs::default()
        },
    );
    for name in ["solid", "plain", "glass", "look", "tint"] {
        assert_eq!(num(&e, root, name), 1.0, "{name}");
    }
    assert_eq!(num(&e, root, "shapes"), 0.0);
    assert!(ljos_quick::reduced_transparency(&e));
    assert!(ljos_quick::liquid_glass(&e));
    assert_eq!(ljos_quick::glass_look(&e), GlassLook::Tinted);
    // Apple draws the same border for either wish.
    assert!(ljos_quick::show_borders(&e));

    // What a test sets stays over the host's reports.
    update_system_prefs(&e, |p| p.reduced_transparency = false);
    report_system_prefs(
        &e,
        HostPrefs {
            reduced_transparency: Some(true),
            ..HostPrefs::default()
        },
    );
    assert_eq!(num(&e, root, "solid"), 0.0);
}

#[test]
fn the_glass_tint_is_the_slider_and_the_look_its_nearer_end() {
    let e = engine();
    let root = load(&e, GLASS);
    for (tint, look) in [
        (0.387, GlassLook::Clear),
        (0.5, GlassLook::Tinted),
        (0.0, GlassLook::Clear),
    ] {
        report_system_prefs(
            &e,
            HostPrefs {
                glass_tint: Some(tint),
                ..HostPrefs::default()
            },
        );
        assert_eq!(num(&e, root, "tint"), tint);
        assert_eq!(ljos_quick::glass_tint(&e), tint);
        assert_eq!(ljos_quick::glass_look(&e), look, "{tint}");
        assert_eq!(num(&e, root, "look"), f64::from(look.qml_value()));
    }
    // Off the slider is held to it.
    report_system_prefs(
        &e,
        HostPrefs {
            glass_tint: Some(1.5),
            ..HostPrefs::default()
        },
    );
    assert_eq!(ljos_quick::glass_tint(&e), 1.0);
}

const ACCENT: &str = r#"
import QtQuick
Item {
    property color accent: Qt.styleHints.accentColor
}
"#;

fn accent(e: &ljos_engine::Engine, root: ljos_engine::ObjectId) -> Color {
    match get(e, root, "accent") {
        Value::Color(c) => c,
        other => panic!("{other:?}"),
    }
}

#[test]
fn the_accent_is_the_systems_in_the_scheme_shown() {
    let e = engine();
    let root = load(&e, ACCENT);
    assert!(!accent(&e, root).is_valid());
    assert_eq!(ljos_quick::accent_color(&e), None);

    let blue = Accent {
        light: SystemColor::rgb(0x00, 0x7a, 0xff),
        dark: SystemColor::rgb(0x0a, 0x84, 0xff),
    };
    report_system_prefs(
        &e,
        HostPrefs {
            accent: Some(Some(blue)),
            ..HostPrefs::default()
        },
    );
    let light = Color::from_rgba8(0x00, 0x7a, 0xff, 255);
    let dark = Color::from_rgba8(0x0a, 0x84, 0xff, 255);
    assert_eq!(accent(&e, root), light);
    assert_eq!(ljos_quick::accent_color(&e), Some(light));

    // The system's scheme turns dark, and so does the accent.
    report_system_prefs(
        &e,
        HostPrefs {
            color_scheme: Some(ColorScheme::Dark),
            ..HostPrefs::default()
        },
    );
    assert_eq!(accent(&e, root), dark);

    // A report that does not speak of the accent leaves it.
    report_system_prefs(
        &e,
        HostPrefs {
            contrast: Some(Contrast::High),
            ..HostPrefs::default()
        },
    );
    assert_eq!(accent(&e, root), dark);

    // The system names none again.
    report_system_prefs(
        &e,
        HostPrefs {
            accent: Some(None),
            ..HostPrefs::default()
        },
    );
    assert!(!accent(&e, root).is_valid());
}
