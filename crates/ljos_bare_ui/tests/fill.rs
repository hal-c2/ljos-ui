//! How a device fills a path: with a gradient the tile renderer paints,
//! and with the picture of an item whose layer is enabled, which the scene
//! takes before a frame and takes again only when the item changes.

use std::rc::Rc;
use std::sync::Arc;

use ljos_bare_ui::Scene;
use ljos_compiler::{Project, compile_file};
use ljos_engine::{Engine, MapSource, ObjectId, Value};
use ljos_front::QtTypeOracle;
use ljos_render::{NoGlyphs, TileRenderer};
use ljos_runtime::VirtualClock;

fn load(main: &str) -> (Engine, ObjectId) {
    let engine = Engine::new();
    ljos_bare_ui::register(&engine);
    engine.set_clock(Rc::new(Arc::new(VirtualClock::new())));
    let mut project = Project::new(QtTypeOracle);
    project
        .add_file("Main.ljos", main)
        .expect("a component file");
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

/// Whether a pixel is `ink`, within what 16 bits keep.
fn is(px: u16, ink: [u8; 3]) -> bool {
    rgb(px).iter().zip(ink).all(|(a, b)| a.abs_diff(b) <= 8)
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

const BLUE: [u8; 3] = [0x30, 0x60, 0xe0];
const YELLOW: [u8; 3] = [0xf0, 0xc0, 0x20];
const RED: [u8; 3] = [0xff, 0, 0];

#[test]
fn a_path_is_filled_with_its_gradient_from_the_first_stop_to_the_last() {
    let (engine, root) = load(
        r##"
import Ljos.Ui
Rectangle {
    width: 64; height: 16; fill: "black"
    Shape {
        anchors.fill: parent
        ShapePath {
            strokeWidth: -1
            fillGradient: LinearGradient {
                x1: 0; y1: 0; x2: 64; y2: 0
                GradientStop { position: 0; color: "red" }
                GradientStop { position: 1; color: "blue" }
            }
            PathRectangle { width: 64; height: 16 }
        }
    }
}
"##,
    );
    let scene = Scene::new(&engine, root, ljos_bare_ui::kinds(), 64, 16).expect("scene");
    scene.frame();
    let px = draw(&scene, 64, 16);
    let [r0, _, b0] = rgb(px[8 * 64]);
    let [r1, _, b1] = rgb(px[8 * 64 + 63]);
    let [rm, _, bm] = rgb(px[8 * 64 + 32]);
    assert!(r0 > 240 && b0 < 16, "red at the start: {r0} {b0}");
    assert!(b1 > 240 && r1 < 16, "blue at the end: {r1} {b1}");
    assert!(
        rm.abs_diff(bm) < 24 && rm > 100,
        "half of each between: {rm} {bm}"
    );
}

const TILED: &str = r##"
import Ljos.Ui
Rectangle {
    width: 60; height: 40; fill: "black"
    Rectangle {
        id: tile
        objectName: "tile"
        width: 20; height: 20; fill: "#3060e0"; visible: false
        layer.enabled: true
        Rectangle { objectName: "corner"; width: 10; height: 10; fill: "#f0c020" }
    }
    Shape {
        anchors.fill: parent
        ShapePath {
            objectName: "path"
            strokeWidth: -1; fillColor: "red"; fillItem: tile
            PathRectangle { width: 60; height: 40 }
        }
    }
}
"##;

#[test]
fn a_path_is_filled_with_a_layers_picture_from_the_shapes_origin() {
    let (engine, root) = load(TILED);
    let scene = Scene::new(&engine, root, ljos_bare_ui::kinds(), 60, 40).expect("scene");
    scene.frame();
    let px = draw(&scene, 60, 40);
    let at = |x: usize, y: usize| px[y * 60 + x];
    assert!(
        is(at(5, 5), YELLOW),
        "the picture's corner: {:?}",
        rgb(at(5, 5))
    );
    assert!(is(at(15, 5), BLUE), "the rest of it: {:?}", rgb(at(15, 5)));
    assert!(is(at(15, 15), BLUE), "{:?}", rgb(at(15, 15)));
    // Past the picture its edge pixels carry on: row 5 ends in blue, and
    // so does column 5.
    assert!(
        is(at(45, 5), BLUE),
        "the right edge carries on: {:?}",
        rgb(at(45, 5))
    );
    assert!(
        is(at(5, 35), BLUE),
        "the bottom edge carries on: {:?}",
        rgb(at(5, 35))
    );
}

#[test]
fn a_layers_picture_is_taken_again_only_when_its_item_changes() {
    let (engine, root) = load(TILED);
    let scene = Scene::new(&engine, root, ljos_bare_ui::kinds(), 60, 40).expect("scene");
    scene.frame();
    assert!(scene.frame().is_empty(), "nothing changed, nothing taken");
    let made = scene.glow_memory().made;

    let corner = find(&engine, root, "corner");
    engine
        .write_by_name(corner, "fill", Value::from("red"))
        .expect("fill");
    let damage = scene.frame();
    assert!(!damage.is_empty(), "the fill changed with its item");
    assert_eq!(scene.glow_memory().made, made + 1, "one picture taken");
    let px = draw(&scene, 60, 40);
    assert!(is(px[5 * 60 + 5], RED), "{:?}", rgb(px[5 * 60 + 5]));
    assert!(scene.frame().is_empty(), "and then nothing again");
    assert_eq!(scene.glow_memory().made, made + 1);
}

#[test]
fn an_item_without_a_layer_leaves_the_fill_colour() {
    let (engine, root) = load(TILED);
    let scene = Scene::new(&engine, root, ljos_bare_ui::kinds(), 60, 40).expect("scene");
    scene.frame();
    let tile = find(&engine, root, "tile");
    engine
        .write_by_name(tile, "layer.enabled", Value::Bool(false))
        .expect("layer.enabled");
    scene.frame();
    let px = draw(&scene, 60, 40);
    assert!(is(px[5 * 60 + 5], RED), "{:?}", rgb(px[5 * 60 + 5]));
    assert!(is(px[30 * 60 + 50], RED), "{:?}", rgb(px[30 * 60 + 50]));
}
