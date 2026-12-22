//! What the pictures a device draws hold of its heap, against what the
//! picture budget says they hold: a picture the last frame still draws, or
//! the memory a picture is made again in, is counted while it lives. A
//! test binary of its own, since it counts the heap through its global
//! allocator.

use std::alloc::{GlobalAlloc, Layout as AllocLayout, System};
use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;

use ljos_bare_ui::Scene;
use ljos_compiler::{Project, compile_file};
use ljos_engine::{Engine, MapSource, ObjectId, Value};
use ljos_front::QtTypeOracle;
use ljos_render::{NoGlyphs, TileRenderer};
use ljos_runtime::VirtualClock;

/// Only blocks this large are counted: every picture these tests make is
/// larger, and what the engine allocates for itself between frames is
/// mostly smaller.
const COUNTED: usize = 4096;

/// What may differ between the heap and the budget for blocks the budget
/// does not count: a display list, a table grown.
const SLACK: isize = 4096;

struct Counting;

thread_local! {
    // Each test runs on a thread of its own, so each counts only its own
    // heap. Constant cells have no destructor, so the allocator may touch
    // them at any time.
    static LIVE: Cell<isize> = const { Cell::new(0) };
    static PEAK: Cell<isize> = const { Cell::new(0) };
}

fn count(more: usize, less: usize) {
    let more = if more >= COUNTED { more as isize } else { 0 };
    let less = if less >= COUNTED { less as isize } else { 0 };
    let _ = LIVE.try_with(|live| {
        let now = live.get() + more - less;
        live.set(now);
        let _ = PEAK.try_with(|peak| peak.set(peak.get().max(now)));
    });
}

// SAFETY: every call is passed to `System` unchanged; only counters are
// added, and they allocate nothing.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: AllocLayout) -> *mut u8 {
        // SAFETY: as the caller promised.
        let ptr = unsafe { System.alloc(layout) };
        if !ptr.is_null() {
            count(layout.size(), 0);
        }
        ptr
    }

    unsafe fn alloc_zeroed(&self, layout: AllocLayout) -> *mut u8 {
        // SAFETY: as the caller promised.
        let ptr = unsafe { System.alloc_zeroed(layout) };
        if !ptr.is_null() {
            count(layout.size(), 0);
        }
        ptr
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: AllocLayout) {
        count(0, layout.size());
        // SAFETY: as the caller promised.
        unsafe { System.dealloc(ptr, layout) }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: AllocLayout, new_size: usize) -> *mut u8 {
        // SAFETY: as the caller promised.
        let moved = unsafe { System.realloc(ptr, layout, new_size) };
        if !moved.is_null() {
            // A block moved holds both for a moment: counted as the new
            // one first.
            count(new_size, 0);
            count(0, layout.size());
        }
        moved
    }
}

#[global_allocator]
static ALLOC: Counting = Counting;

fn live() -> isize {
    LIVE.with(Cell::get)
}

/// Starts counting the highest the heap reaches from now.
fn mark() {
    PEAK.with(|peak| peak.set(live()));
}

fn peak() -> isize {
    PEAK.with(Cell::get)
}

fn load(file: &str, main: &str) -> (Engine, ObjectId) {
    let engine = Engine::new();
    ljos_bare_ui::register(&engine);
    engine.set_clock(Rc::new(Arc::new(VirtualClock::new())));
    let mut project = Project::new(QtTypeOracle);
    project.add_file(file, main).expect("a component file");
    let c = compile_file(&project, "Main").unwrap_or_else(|d| panic!("{d:?}"));
    assert!(!c.has_errors(), "{:?}", c.diagnostics);
    let mut files = MapSource::new();
    files.insert("Main", c.file);
    engine.set_component_source(files);
    let root = engine
        .create_from_url("Main", None, Vec::new())
        .unwrap_or_else(|e| panic!("Main creates: {e:?}"));
    (engine, root)
}

fn draw(scene: &Scene, w: u16, h: u16) -> Vec<u16> {
    let mut renderer = TileRenderer::new(NoGlyphs);
    let mut pixels = vec![0u16; usize::from(w) * usize::from(h)];
    let mut y = 0;
    for chunk in pixels.chunks_mut(usize::from(w) * 16) {
        let lines = (chunk.len() / usize::from(w)) as u16;
        scene.draw(&mut renderer, y, lines, chunk).expect("draws");
        y += lines;
    }
    pixels
}

fn rgb(px: u16) -> [u8; 3] {
    let r = (px >> 11) & 0x1f;
    let g = (px >> 5) & 0x3f;
    let b = px & 0x1f;
    [
        ((r << 3) | (r >> 2)) as u8,
        ((g << 2) | (g >> 4)) as u8,
        ((b << 3) | (b >> 2)) as u8,
    ]
}

fn find(engine: &Engine, root: ObjectId, name: &str) -> ObjectId {
    let mut stack = vec![root];
    while let Some(o) = stack.pop() {
        if engine.read_by_name(o, "objectName").to_js_string().as_str() == name {
            return o;
        }
        stack.extend(engine.children(o));
    }
    panic!("no object named {name}")
}

fn held(scene: &Scene) -> isize {
    scene.picture_budget().expect("a budget").held() as isize
}

/// What the heap holds that the budget does not count: the engine, the
/// scene, the renderer's own tile.
fn besides(scene: &Scene) -> isize {
    live() - held(scene)
}

/// A shadow that is blurred and darkened: a coverage picture and a
/// coloured one, 120 by 80.
const CHANGED: &str = r##"
import Ljos.Ui

Rectangle {
    width: 120
    height: 80
    fill: "black"
    Item {
        id: lit
        anchors.fill: parent
        visible: false
        Rectangle {
            x: 50
            y: 30
            width: 20
            height: 20
            fill: "white"
        }
    }
    MultiEffect {
        anchors.fill: lit
        source: lit
        brightness: -0.25
        blurEnabled: true
        blur: 0.5
        blurMax: 16
        shadowEnabled: true
        shadowColor: "#00ff00"
        shadowBlur: 0.5
    }
}
"##;

/// A layer of 100 by 100 given turned over, so the path draws a copy of
/// it.
const MIRRORED: &str = r##"
import QtQuick
import QtQuick.Shapes
Rectangle {
    width: 120; height: 100; color: "black"
    Rectangle {
        id: tile
        width: 100; height: 100; color: "#3060e0"; visible: false
        layer.enabled: true; layer.textureMirroring: 3
        Rectangle { width: 50; height: 50; color: "#f0c020" }
    }
    Shape {
        anchors.fill: parent
        ShapePath {
            strokeWidth: -1; fillColor: "red"; fillItem: tile
            PathRectangle { width: 120; height: 100 }
        }
    }
}
"##;

/// A budget changed under a scene the last frame drew counts what that
/// frame still holds: pictures made again in its place never take the heap
/// past the budget, and once the frame lets the old ones go the new ones
/// are made and drawn.
#[test]
fn pictures_made_again_after_a_budget_change_count_what_the_last_frame_holds() {
    for (name, file, source, w, h, drawn) in [
        (
            "effect",
            "Main.ljos",
            CHANGED,
            120u16,
            80u16,
            (71usize, 40usize),
        ),
        ("layer", "Main.qml", MIRRORED, 120, 100, (5, 5)),
    ] {
        let (engine, root) = load(file, source);
        let scene = Scene::new(&engine, root, ljos_bare_ui::kinds(), w, h).expect("scene");
        scene.frame();
        let before = draw(&scene, w, h)[drawn.1 * usize::from(w) + drawn.0];
        let other = besides(&scene);
        let limit = held(&scene) + 64;
        mark();
        scene.set_picture_budget(limit as usize);
        scene.frame();
        // Before drawing: the panel's own lines are not pictures.
        let most = peak() - other;
        assert!(
            most <= limit + SLACK,
            "{name}: {most} on the heap under a budget of {limit}"
        );
        assert!(held(&scene) <= limit, "{name}: {} held", held(&scene));
        let px = draw(&scene, w, h);
        let after = px[drawn.1 * usize::from(w) + drawn.0];
        assert_eq!(rgb(after), rgb(before), "{name}: drawn again as it was");
        let _ = root;
    }
}

/// A layer of 100 by 100 whose copy is refused, so its picture is drawn by
/// nothing and taken again in its own memory.
const SHRUNK: &str = r##"
import QtQuick
import QtQuick.Shapes
Rectangle {
    width: 120; height: 100; color: "black"
    Rectangle {
        id: tile
        objectName: "tile"
        width: 100; height: 100; color: "#3060e0"; visible: false
        layer.enabled: true; layer.textureSize: "4000000000x4000000000"
        Rectangle { width: 50; height: 50; color: "#f0c020" }
    }
    Shape {
        anchors.fill: parent
        ShapePath {
            strokeWidth: -1; fillColor: "red"; fillItem: tile
            PathRectangle { width: 120; height: 100 }
        }
    }
}
"##;

/// A picture taken again smaller in the memory of the one before holds no
/// more of the heap than the budget counts for it.
#[test]
fn a_layers_picture_taken_again_smaller_holds_what_it_counts() {
    let (engine, root) = load("Main.qml", SHRUNK);
    let scene = Scene::new(&engine, root, ljos_bare_ui::kinds(), 120, 100).expect("scene");
    scene.frame();
    let other = besides(&scene);
    let tile = find(&engine, root, "tile");
    engine
        .write_by_name(tile, "width", Value::Real(20.0))
        .expect("width");
    engine
        .write_by_name(tile, "height", Value::Real(20.0))
        .expect("height");
    scene.frame();
    let _ = draw(&scene, 120, 100);
    let heap = live() - other;
    let counted = held(&scene);
    assert!(
        heap <= counted + SLACK,
        "{heap} on the heap, {counted} counted"
    );
}

/// A shadow whose source shrinks, drawn twice more so that its next
/// picture is made in the memory of the largest.
const SHADOW: &str = r##"
import Ljos.Ui

Rectangle {
    width: 240
    height: 200
    fill: "black"
    Item {
        id: lit
        objectName: "lit"
        width: 240
        height: 200
        visible: false
        Rectangle {
            objectName: "square"
            x: 10
            y: 10
            width: 200
            height: 160
            fill: "white"
        }
    }
    MultiEffect {
        anchors.fill: lit
        source: lit
        shadowEnabled: true
        shadowColor: "#00ff00"
        shadowBlur: 0.5
        blurMax: 16
    }
}
"##;

/// A shadow made again smaller in the memory of one before holds no more
/// of the heap than the budget counts for it. A shadow is as large as what
/// its source paints, so the square shrinks.
#[test]
fn a_shadow_made_again_smaller_holds_what_it_counts() {
    let (engine, root) = load("Main.ljos", SHADOW);
    let scene = Scene::new(&engine, root, ljos_bare_ui::kinds(), 240, 200).expect("scene");
    scene.frame();
    let other = besides(&scene);
    let square = find(&engine, root, "square");
    engine
        .write_by_name(square, "width", Value::Real(20.0))
        .expect("width");
    engine
        .write_by_name(square, "height", Value::Real(20.0))
        .expect("height");
    scene.frame();
    for x in [12.0, 14.0] {
        engine
            .write_by_name(square, "x", Value::Real(x))
            .expect("x");
        scene.frame();
        let _ = draw(&scene, 240, 200);
        let heap = live() - other;
        let counted = held(&scene);
        assert!(
            heap <= counted + SLACK,
            "at {x}: {heap} on the heap, {counted} counted"
        );
    }
}

/// A layer of 40 by 40 filling a corner, beside a shadow.
const LEFT: &str = r##"
import Ljos.Ui

Rectangle {
    width: 120
    height: 80
    fill: "black"
    Rectangle {
        id: tile
        width: 40; height: 40; fill: "#3060e0"; visible: false
        layer.enabled: true
    }
    Shape {
        y: 60; width: 20; height: 20
        ShapePath {
            objectName: "path"
            strokeWidth: -1; fillColor: "red"; fillItem: tile
            PathRectangle { width: 20; height: 20 }
        }
    }
    Item {
        id: lit
        anchors.fill: parent
        visible: false
        Rectangle { x: 50; y: 30; width: 20; height: 20; fill: "white" }
    }
    MultiEffect {
        anchors.fill: lit
        source: lit
        shadowEnabled: true
        shadowColor: "#00ff00"
        shadowBlur: 0.5
        blurMax: 16
    }
}
"##;

/// A layer no path fills with any more leaves its share of the budget at
/// once: a shadow made again under a budget changed before the next frame
/// fits in what it left.
#[test]
fn a_layer_no_longer_read_leaves_room_for_an_effect_made_again() {
    let (engine, root) = load("Main.ljos", LEFT);
    let scene = Scene::new(&engine, root, ljos_bare_ui::kinds(), 120, 80).expect("scene");
    scene.frame();
    let layer = engine.extension::<ljos_bare_ui::layer::Layers>().bytes();
    assert!(layer >= 40 * 40 * 4, "{layer}");
    let all = held(&scene) as usize;
    let path = find(&engine, root, "path");
    engine
        .write_by_name(path, "fillItem", Value::Null)
        .expect("fillItem");
    let limit = all - layer / 2;
    scene.set_picture_budget(limit);
    scene.frame();
    let budget = scene.picture_budget().expect("a budget");
    assert!(budget.held() <= limit, "{} held", budget.held());
    let px = draw(&scene, 120, 80);
    assert!(
        rgb(px[40 * 120 + 71])[1] > 0,
        "the shadow, made again: {:?}",
        rgb(px[40 * 120 + 71])
    );
}
