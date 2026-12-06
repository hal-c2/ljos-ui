//! `Item.grabToImage` across scenes: an ask wakes only the scene that
//! shows the item, and a grab whose item left its window settles at that
//! scene's next frame and keeps no scene awake.

use crate::common;

use common::*;
use ljos_engine::{Engine, ObjectId, Value};
use ljos_quick::QuickScene;

const GRABBED: &str = r#"
import QtQuick
Rectangle {
    width: 40; height: 40
    property var asked: "not yet"
    property var got: "not yet"
    Rectangle { id: src; width: 20; height: 10; color: "red" }
    function grab() { asked = src.grabToImage(r => got = r.url) }
    function grabLeaving() {
        asked = src.grabToImage(r => got = "[" + r.url + "]")
        src.parent = null
    }
}
"#;

const OTHER: &str = r#"
import QtQuick
Rectangle { width: 40; height: 40; color: "blue" }
"#;

struct Rig {
    e: Engine,
    root: ObjectId,
    shows: QuickScene,
    other: QuickScene,
}

fn rig() -> Rig {
    let e = engine();
    let root = load(&e, GRABBED);
    let other_root = load(&e, OTHER);
    let mut shows = scene(&e, root, 40.0, 40.0);
    let mut other = scene(&e, other_root, 40.0, 40.0);
    // The engine's timers, the grab's callback among them, wake one
    // scene: a host gives them to the scene whose frames always run.
    shows.take_timer_wake(&e);
    frame(&mut shows, &e);
    frame(&mut other, &e);
    assert!(!shows.needs_frame() && !other.needs_frame(), "both rest");
    Rig {
        e,
        root,
        shows,
        other,
    }
}

/// Runs what is due after a frame, the grab's callback, as a host that
/// wakes at the engine's next deadline does, then the frame of the turn
/// it ran in, which the engine's timers ask of the scene they wake.
fn after_frame(r: &mut Rig) {
    let due =
        r.e.next_timer_deadline()
            .expect("the frame leaves the callback due");
    r.e.advance_timers(due);
    assert!(!r.other.needs_frame(), "a scene without the item rests");
    frame(&mut r.shows, &r.e);
}

/// Nothing is left to do: no scene asks for a frame and no timer waits.
fn rests(r: &mut Rig) {
    for _ in 0..3 {
        assert!(!r.shows.needs_frame(), "the item's scene rests");
        assert!(!r.other.needs_frame(), "a scene without the item rests");
        assert_eq!(r.e.next_timer_deadline(), None, "nothing is scheduled");
        frame(&mut r.shows, &r.e);
        frame(&mut r.other, &r.e);
    }
}

#[test]
fn a_grab_wakes_only_the_scene_that_shows_the_item() {
    let mut r = rig();
    r.e.invoke_by_name(r.root, "grab", &[]).unwrap();
    assert_eq!(get(&r.e, r.root, "asked"), Value::Bool(true));
    assert!(r.shows.needs_frame(), "the item's scene draws the grab");
    assert!(!r.other.needs_frame(), "a scene without the item rests");

    frame(&mut r.shows, &r.e);
    assert!(!r.other.needs_frame(), "a scene without the item rests");
    after_frame(&mut r);
    assert_eq!(
        get(&r.e, r.root, "got").to_js_string().to_string(),
        "itemgrabber:#1"
    );
    rests(&mut r);
}

#[test]
fn a_grab_whose_item_left_its_window_settles_and_wakes_nothing() {
    let mut r = rig();
    r.e.invoke_by_name(r.root, "grabLeaving", &[]).unwrap();
    assert_eq!(get(&r.e, r.root, "asked"), Value::Bool(true));
    assert!(!r.other.needs_frame(), "a scene without the item rests");

    frame(&mut r.shows, &r.e);
    assert!(!r.other.needs_frame(), "a scene without the item rests");
    after_frame(&mut r);
    assert_eq!(get(&r.e, r.root, "got").to_js_string().to_string(), "[]");
    rests(&mut r);
}

/// A host that closes a window drops its scene and may keep the items:
/// a grab still waiting for that scene's frame can never be drawn. It is
/// settled with an empty result, which the drop only queues: the callback
/// runs when the host wakes for the engine's timers, as a grab's callback
/// after a frame does, and leaves nothing scheduled. A grab asked after it is
/// refused, as the item is in no window.
#[test]
fn a_grab_whose_scene_is_dropped_settles_in_the_next_turn() {
    let e = engine();
    let root = load(&e, GRABBED);
    let other_root = load(&e, OTHER);
    let mut shows = scene(&e, root, 40.0, 40.0);
    let mut other = scene(&e, other_root, 40.0, 40.0);
    // The scene that stays keeps the engine's timers.
    other.take_timer_wake(&e);
    frame(&mut shows, &e);
    frame(&mut other, &e);
    assert!(!other.needs_frame(), "both rest");

    e.invoke_by_name(root, "grab", &[]).unwrap();
    assert_eq!(get(&e, root, "asked"), Value::Bool(true));
    drop(shows);
    assert_eq!(
        get(&e, root, "got").to_js_string().to_string(),
        "not yet",
        "no script runs in the drop"
    );
    assert!(
        other.needs_frame(),
        "the engine's timers wake the scene left"
    );
    // As a host that wakes at the engine's next deadline.
    let due = e.next_timer_deadline().expect("the callback is due");
    e.advance_timers(due);
    // An empty result: its url names no picture.
    assert_eq!(get(&e, root, "got").to_js_string().to_string(), "");
    // The frame of the turn the callback ran in, which the engine asks of
    // the scene its timers wake.
    frame(&mut other, &e);
    for _ in 0..3 {
        assert!(!other.needs_frame(), "the scene left rests");
        assert_eq!(e.next_timer_deadline(), None, "nothing is scheduled");
        frame(&mut other, &e);
    }

    e.invoke_by_name(root, "grab", &[]).unwrap();
    assert_eq!(get(&e, root, "asked"), Value::Bool(false), "in no window");
    assert!(!other.needs_frame(), "a refused grab wakes nothing");
}

/// The last scene goes: no frame will come to settle a grab, and the
/// callback is not kept until the engine goes. It is due at once, and a
/// host that wakes at the engine's deadline runs it; nothing is left
/// scheduled after it.
#[test]
fn a_grab_whose_last_scene_is_dropped_settles_when_the_host_wakes() {
    let e = engine();
    let root = load(&e, GRABBED);
    let mut shows = scene(&e, root, 40.0, 40.0);
    frame(&mut shows, &e);

    e.invoke_by_name(root, "grab", &[]).unwrap();
    assert_eq!(get(&e, root, "asked"), Value::Bool(true));
    drop(shows);
    assert_eq!(
        get(&e, root, "got").to_js_string().to_string(),
        "not yet",
        "no script runs in the drop"
    );
    let due = e.next_timer_deadline().expect("the callback is due");
    e.advance_timers(due);
    assert_eq!(get(&e, root, "got").to_js_string().to_string(), "");
    assert_eq!(e.next_timer_deadline(), None, "nothing is scheduled");
}
