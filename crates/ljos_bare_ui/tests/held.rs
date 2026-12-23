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
    // Blocks of these sizes, a test's pictures, counted apart from the
    // rest: the tables a frame grows are not in their count.
    static SIZES: Cell<[usize; 2]> = const { Cell::new([0; 2]) };
    static PICTURES: Cell<isize> = const { Cell::new(0) };
    static PICTURES_PEAK: Cell<isize> = const { Cell::new(0) };
    // Every block, however small: what a frame needs beside its pictures.
    static ALL: Cell<isize> = const { Cell::new(0) };
    static ALL_PEAK: Cell<isize> = const { Cell::new(0) };
}

fn count(more: usize, less: usize) {
    let _ = ALL.try_with(|all| {
        let now = all.get() + more as isize - less as isize;
        all.set(now);
        let _ = ALL_PEAK.try_with(|peak| peak.set(peak.get().max(now)));
    });
    let _ = SIZES.try_with(|sizes| {
        let sizes = sizes.get();
        let is = |n: usize| n > 0 && sizes.contains(&n);
        let more = if is(more) { more as isize } else { 0 };
        let less = if is(less) { less as isize } else { 0 };
        if more != 0 || less != 0 {
            let _ = PICTURES.try_with(|live| {
                let now = live.get() + more - less;
                live.set(now);
                let _ = PICTURES_PEAK.try_with(|peak| peak.set(peak.get().max(now)));
            });
        }
    });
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

/// Starts counting blocks of `sizes` bytes apart, from `held` of them.
fn count_pictures(sizes: [usize; 2], held: usize) {
    SIZES.with(|s| s.set(sizes));
    PICTURES.with(|p| p.set(held as isize));
    PICTURES_PEAK.with(|p| p.set(held as isize));
}

/// What blocks of the sizes counted apart hold now, and the most they
/// have held.
fn pictures() -> (isize, isize) {
    (PICTURES.with(Cell::get), PICTURES_PEAK.with(Cell::get))
}

/// The most the heap grows while `f` runs, small blocks counted too.
fn grows(f: impl FnOnce()) -> isize {
    let before = ALL.with(Cell::get);
    ALL_PEAK.with(|peak| peak.set(before));
    f();
    ALL_PEAK.with(Cell::get) - before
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

/// Whether `a` is `b` as a panel of 16 bits draws it.
fn near(a: [u8; 3], b: [u8; 3]) -> bool {
    a.iter().zip(b).all(|(a, b)| a.abs_diff(b) <= 16)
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

/// Two layers, 40 by 40 and 50 by 50, each filling a path of its own.
const TWO: &str = r##"
import Ljos.Ui

Rectangle {
    width: 120
    height: 80
    fill: "black"
    Rectangle {
        id: first
        width: 40; height: 40; fill: "#3060e0"; visible: false
        layer.enabled: true
    }
    Rectangle {
        id: second
        width: 50; height: 50; fill: "#f0c020"; visible: false
        layer.enabled: true
    }
    Shape {
        width: 40; height: 40
        ShapePath {
            objectName: "left"
            strokeWidth: -1; fillColor: "red"; fillItem: first
            PathRectangle { width: 40; height: 40 }
        }
    }
    Shape {
        x: 60; width: 50; height: 50
        ShapePath {
            objectName: "right"
            strokeWidth: -1; fillColor: "red"; fillItem: second
            PathRectangle { width: 50; height: 50 }
        }
    }
}
"##;

/// A picture refused beside one the last frame still draws is taken in
/// the frame that lets that one go: composed again with it, and the pixels
/// it changes are said to have changed, so the panel draws them. The heap
/// never holds both: the two pictures' blocks are counted apart from what
/// composing a frame grows.
#[test]
fn a_picture_refused_beside_one_the_last_frame_draws_is_taken_once_that_frame_lets_it_go() {
    let (small, large) = (40 * 40 * 4, 50 * 50 * 4);
    let (engine, root) = load("Main.ljos", TWO);
    let scene = Scene::new(&engine, root, ljos_bare_ui::kinds(), 120, 80).expect("scene");
    // Counted from here, past the compiler: the type table it reads once a
    // process keeps a block of 40 * 40 * 4 bytes for good, which a test run
    // alone (as nextest runs each) would count as the first picture again.
    count_pictures([small, large], 0);
    // Room for the larger picture alone, or the smaller: not both.
    let limit = small + large - 1;
    scene.set_picture_budget(limit);
    let mut renderer = TileRenderer::new(NoGlyphs);
    let _ = scene.frame_with(&mut renderer);
    let budget = scene.picture_budget().expect("a budget");
    let px = draw(&scene, 120, 80);
    let first = rgb(px[5 * 120 + 5]);
    assert!(
        near(first, [0x30, 0x60, 0xe0]),
        "the first, taken: {first:?}"
    );
    let second = rgb(px[5 * 120 + 65]);
    assert!(
        near(second, [0xff, 0, 0]),
        "the second, refused: {second:?}"
    );
    assert_eq!(budget.refused(), 1);
    assert_eq!(pictures().0, small as isize, "the first alone");

    let left = find(&engine, root, "left");
    engine
        .write_by_name(left, "fillItem", Value::Null)
        .expect("fillItem");
    count_pictures([small, large], small);
    let damage = scene.frame_with(&mut renderer);
    let (now, most) = pictures();
    assert!(
        most <= limit as isize,
        "the pictures: {most} on the heap under a budget of {limit}"
    );
    assert_eq!(now, large as isize, "the second alone");
    assert!(held(&scene) <= limit as isize, "{} held", held(&scene));
    let px = draw(&scene, 120, 80);
    let second = rgb(px[5 * 120 + 65]);
    assert!(
        near(second, [0xf0, 0xc0, 0x20]),
        "the second, taken once the first is let go: {second:?}"
    );
    assert_eq!(budget.refused(), 0);
    let (x, y) = (65, 5);
    assert!(
        damage
            .iter()
            .any(|r| (r.x..r.x + r.width).contains(&x) && (r.y..r.y + r.height).contains(&y)),
        "the second's pixels are said to have changed: {damage:?}"
    );
}

/// A layer of 50 by 50 whose copy is refused, so its picture is drawn by
/// nothing and taken again in its own memory when it grows.
const GROWN: &str = r##"
import QtQuick
import QtQuick.Shapes
Rectangle {
    width: 120; height: 100; color: "black"
    Rectangle {
        id: tile
        objectName: "tile"
        width: 50; height: 50; color: "#3060e0"; visible: false
        layer.enabled: true; layer.textureSize: "4000000000x4000000000"
        Rectangle { width: 25; height: 25; color: "#f0c020" }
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

/// A picture taken again larger than the memory of the one before never
/// holds the two at once, and is counted in full: under a budget with room
/// for the larger alone, the heap stays under it.
#[test]
fn a_layers_picture_taken_again_larger_never_holds_the_old_and_the_new() {
    let (engine, root) = load("Main.qml", GROWN);
    let scene = Scene::new(&engine, root, ljos_bare_ui::kinds(), 120, 100).expect("scene");
    scene.frame();
    let layers = engine.extension::<ljos_bare_ui::layer::Layers>();
    assert_eq!(layers.bytes(), 50 * 50 * 4);
    let other = besides(&scene);
    // What else is held, and the larger picture: not the smaller beside it.
    let limit = held(&scene) - 50 * 50 * 4 + 80 * 80 * 4 + 64;
    scene.set_picture_budget(limit as usize);
    let tile = find(&engine, root, "tile");
    engine
        .write_by_name(tile, "width", Value::Real(80.0))
        .expect("width");
    engine
        .write_by_name(tile, "height", Value::Real(80.0))
        .expect("height");
    mark();
    scene.frame();
    let most = peak() - other;
    assert!(
        most <= limit + SLACK,
        "{most} on the heap under a budget of {limit}"
    );
    assert_eq!(layers.bytes(), 80 * 80 * 4, "counted in full");
    assert!(held(&scene) <= limit, "{} held", held(&scene));
    let heap = live() - other;
    assert!(
        heap <= held(&scene) + SLACK,
        "{heap} on the heap, {} counted",
        held(&scene)
    );
}

/// `n` effects of one item with `n` effects in it, on a page that is not
/// shown: every one of them would draw every one of those.
fn effects_of_effects(n: usize) -> String {
    let inside: String = (0..n)
        .map(|_| "MultiEffect { width: 4; height: 4; source: dot }\n")
        .collect();
    let around: String = (0..n)
        .map(|_| "MultiEffect { width: 4; height: 4; visible: false; source: page }\n")
        .collect();
    format!(
        r#"
import Ljos.Ui
Rectangle {{
    width: 40; height: 40; fill: "black"
    Rectangle {{ id: dot; width: 4; height: 4; fill: "white"; visible: false }}
    Item {{
        id: page
        width: 40; height: 40; visible: false
        {inside}
    }}
    {around}
}}
"#
    )
}

/// The picture budget does not count what ordering the pictures takes, so
/// that grows with the pictures there are and not with how many of them
/// have how many others in them.
#[test]
fn ordering_the_pictures_takes_memory_for_each_picture_and_not_for_each_pair() {
    let frame = |n: usize| {
        let (engine, root) = load("Main.ljos", &effects_of_effects(n));
        let scene = Scene::new(&engine, root, ljos_bare_ui::kinds(), 40, 40).expect("scene");
        // The tables that stay from one frame to the next have grown.
        for ink in ["red", "green"] {
            engine
                .write_by_name(root, "fill", Value::from(ink))
                .expect("fill");
            scene.frame();
        }
        engine
            .write_by_name(root, "fill", Value::from("blue"))
            .expect("fill");
        grows(|| {
            scene.frame();
        })
    };
    let (some, twice) = (frame(100), frame(200));
    assert!(
        twice * 2 <= some * 5,
        "100 effects of an item with 100 take {some} bytes, 200 of one with 200 take {twice}"
    );
}
