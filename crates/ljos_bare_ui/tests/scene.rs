//! The scene draws what the items say, and again only what changed.

use std::rc::Rc;
use std::sync::Arc;

use ljos_bare_ui::Scene;
use ljos_compiler::{Project, compile_file};
use ljos_engine::{Engine, MapSource, ObjectId, Value};
use ljos_front::QtTypeOracle;
use ljos_render::{NoGlyphs, TileRenderer};
use ljos_runtime::VirtualClock;

const W: u16 = 64;
const H: u16 = 48;

fn load(source: &str) -> (Engine, ObjectId) {
    let engine = Engine::new();
    ljos_bare_ui::register(&engine);
    engine.set_clock(Rc::new(Arc::new(VirtualClock::new())));
    let mut project = Project::new(QtTypeOracle);
    project.add_ljos("Main", source);
    let c = compile_file(&project, "Main").unwrap_or_else(|d| panic!("{d:?}"));
    assert!(!c.has_errors(), "{:?}", c.diagnostics);
    let mut files = MapSource::new();
    files.insert("Main", c.file);
    engine.set_component_source(files);
    let root = engine
        .create_from_url("Main", None, Vec::new())
        .expect("Main.ljos creates");
    (engine, root)
}

fn draw(scene: &Scene) -> Vec<u16> {
    let mut renderer = TileRenderer::new(NoGlyphs);
    let mut pixels = vec![0u16; usize::from(W) * usize::from(H)];
    // In two bands, as a device draws.
    let half = H / 2;
    let (top, bottom) = pixels.split_at_mut(usize::from(W) * usize::from(half));
    scene.draw(&mut renderer, 0, half, top).expect("draws");
    scene
        .draw(&mut renderer, half, H - half, bottom)
        .expect("draws");
    pixels
}

fn at(pixels: &[u16], x: u16, y: u16) -> u16 {
    pixels[usize::from(y) * usize::from(W) + usize::from(x)]
}

const RED: u16 = 0xf800;
const BLUE: u16 = 0x001f;
const WHITE: u16 = 0xffff;

const FACE: &str = r#"
import Ljos.Ui

Rectangle {
    width: 64
    height: 48
    fill: "white"
    Rectangle {
        objectName: "card"
        anchors.fill: parent
        anchors.margins: 8
        fill: "red"
        radius: 6
        Rectangle {
            objectName: "dot"
            anchors.centerIn: parent
            width: 10
            height: 10
            fill: "blue"
        }
    }
}
"#;

#[test]
fn items_are_drawn_where_their_anchors_put_them() {
    let (engine, root) = load(FACE);
    let scene = Scene::new(&engine, root, ljos_bare_ui::kinds(), W, H).expect("scene");
    assert_eq!(scene.len(), 3);
    let damage = scene.frame();
    assert_eq!(damage.len(), 1, "the first frame is the whole panel");
    let px = draw(&scene);
    assert_eq!(at(&px, 2, 2), WHITE, "outside the card");
    assert_eq!(at(&px, 12, 24), RED, "the card");
    assert_eq!(at(&px, 32, 24), BLUE, "the dot, centred");
    // Rounded: the card's corner pixel shows what is behind it.
    assert_eq!(at(&px, 8, 8), WHITE, "the card's rounded corner");
}

#[test]
fn a_still_scene_draws_nothing_and_a_change_only_where_it_is() {
    let (engine, root) = load(FACE);
    let scene = Scene::new(&engine, root, ljos_bare_ui::kinds(), W, H).expect("scene");
    scene.frame();
    assert!(scene.frame().is_empty(), "nothing changed");

    let dot = find(&engine, root, "dot");
    engine
        .write_by_name(
            dot,
            "fill",
            Value::Color(ljos_engine::Color::from_rgba8(0, 255, 0, 255)),
        )
        .expect("fill");
    let damage = scene.frame();
    assert_eq!(damage.len(), 1);
    let d = damage[0];
    // The dot's 10 pixels and the edge its anti-aliasing may reach on
    // each side, nothing of the card around it.
    assert!(
        d.x >= 24 && d.y >= 16 && d.width <= 14 && d.height <= 14,
        "only the dot: {d:?}"
    );
    let px = draw(&scene);
    assert_eq!(at(&px, 32, 24), 0x07e0, "green now");
}

#[test]
fn an_item_moved_or_hidden_is_drawn_so() {
    let (engine, root) = load(FACE);
    let scene = Scene::new(&engine, root, ljos_bare_ui::kinds(), W, H).expect("scene");
    scene.frame();
    let card = find(&engine, root, "card");
    engine
        .write_by_name(card, "visible", Value::Bool(false))
        .expect("visible");
    assert!(!scene.frame().is_empty());
    let px = draw(&scene);
    assert_eq!(at(&px, 32, 24), WHITE, "the card and its dot are hidden");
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
