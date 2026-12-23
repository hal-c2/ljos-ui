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
    load_as("Main.ljos", main)
}

fn load_as(file: &str, main: &str) -> (Engine, ObjectId) {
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

const GREEN: [u8; 3] = [0x30, 0xe0, 0x50];

/// A tile of 20 by 20, blue, with a yellow quarter at its top left and a
/// green one at its bottom right, whose layer is given `layer`, filling a
/// path of 60 by 40. In QML, where a string gives a rect or a size.
fn quartered(layer: &str) -> String {
    format!(
        r##"
import QtQuick
import QtQuick.Shapes
Rectangle {{
    width: 60; height: 40; color: "black"
    Rectangle {{
        id: tile
        objectName: "tile"
        width: 20; height: 20; color: "#3060e0"; visible: false
        layer.enabled: true{layer}
        Rectangle {{ objectName: "corner"; width: 10; height: 10; color: "#f0c020" }}
        Rectangle {{ x: 10; y: 10; width: 10; height: 10; color: "#30e050" }}
    }}
    Shape {{
        anchors.fill: parent
        ShapePath {{
            strokeWidth: -1; fillColor: "red"; fillItem: tile
            PathRectangle {{ width: 60; height: 40 }}
        }}
    }}
}}
"##
    )
}

fn filled(layer: &str) -> impl Fn(usize, usize) -> [u8; 3] {
    let (engine, root) = load_as("Main.qml", &quartered(layer));
    let scene = Scene::new(&engine, root, ljos_bare_ui::kinds(), 60, 40).expect("scene");
    scene.frame();
    let px = draw(&scene, 60, 40);
    move |x, y| rgb(px[y * 60 + x])
}

#[track_caller]
fn sees(at: &impl Fn(usize, usize) -> [u8; 3], cases: &[(usize, usize, [u8; 3])]) {
    for &(x, y, ink) in cases {
        let got = at(x, y);
        assert!(
            got.iter().zip(ink).all(|(a, b)| a.abs_diff(b) <= 8),
            "at {x},{y}: {got:?}, want {ink:?}"
        );
    }
}

#[test]
fn a_layers_source_rect_cuts_its_picture() {
    // From 5,5: a quarter of each colour, 5 by 5.
    let at = filled("; layer.sourceRect: \"5,5,10x10\"");
    sees(
        &at,
        &[(2, 2, YELLOW), (7, 2, BLUE), (2, 7, BLUE), (7, 7, GREEN)],
    );
    // And no further: past it the edges carry on.
    sees(&at, &[(15, 15, GREEN), (2, 15, BLUE)]);
}

#[test]
fn a_layers_source_rect_of_nothing_is_the_whole_item() {
    let at = filled("; layer.sourceRect: \"5,5,0x10\"");
    sees(&at, &[(5, 5, YELLOW), (15, 15, GREEN), (15, 5, BLUE)]);
}

#[test]
fn a_layers_texture_size_is_the_size_its_picture_is_taken_at() {
    // Half the size, nearest: each quarter is 5 by 5.
    let at = filled("; layer.textureSize: \"10x10\"");
    sees(
        &at,
        &[(2, 2, YELLOW), (7, 2, BLUE), (7, 7, GREEN), (15, 15, GREEN)],
    );
}

#[test]
fn a_layers_wrap_mode_repeats_its_picture() {
    let at = filled("; layer.wrapMode: 3");
    sees(&at, &[(25, 5, YELLOW), (5, 25, YELLOW), (35, 35, GREEN)]);
    // Repeated across only: down the picture's bottom row carries on.
    let at = filled("; layer.wrapMode: 1");
    sees(&at, &[(25, 5, YELLOW), (5, 25, BLUE), (35, 25, GREEN)]);
}

#[test]
fn a_layers_texture_mirroring_turns_its_picture_over() {
    // Mirrored neither way: the texture's own rows, bottom up.
    let at = filled("; layer.textureMirroring: 0");
    sees(&at, &[(5, 5, BLUE), (5, 15, YELLOW), (15, 5, GREEN)]);
    // Mirrored across, and so both ways.
    let at = filled("; layer.textureMirroring: 1");
    sees(&at, &[(5, 5, GREEN), (15, 15, YELLOW)]);
    // Up and down, which is the picture as it is drawn.
    let at = filled("; layer.textureMirroring: 2");
    sees(&at, &[(5, 5, YELLOW), (15, 15, GREEN)]);
}

#[test]
fn a_layer_that_is_not_live_keeps_its_first_picture() {
    let (engine, root) = load_as("Main.qml", &quartered("; layer.live: false"));
    let scene = Scene::new(&engine, root, ljos_bare_ui::kinds(), 60, 40).expect("scene");
    scene.frame();
    let made = scene.glow_memory().made;
    let corner = find(&engine, root, "corner");
    engine
        .write_by_name(corner, "color", Value::from("red"))
        .expect("color");
    scene.frame();
    assert_eq!(scene.glow_memory().made, made, "no picture taken");
    let px = draw(&scene, 60, 40);
    assert!(is(px[5 * 60 + 5], YELLOW), "{:?}", rgb(px[5 * 60 + 5]));
    // Live again, it is taken again.
    let tile = find(&engine, root, "tile");
    engine
        .write_by_name(tile, "layer.live", Value::Bool(true))
        .expect("layer.live");
    scene.frame();
    let px = draw(&scene, 60, 40);
    assert!(is(px[5 * 60 + 5], RED), "{:?}", rgb(px[5 * 60 + 5]));
}

#[test]
fn a_layer_has_the_desktops_defaults() {
    let (engine, root) = load_as("Main.qml", &quartered(""));
    let tile = find(&engine, root, "tile");
    let read = |p: &str| engine.read_by_name(tile, &format!("layer.{p}"));
    assert_eq!(read("wrapMode").to_number(), 0.0);
    assert_eq!(read("textureMirroring").to_number(), 2.0);
    assert_eq!(read("format").to_number(), 1.0);
    assert_eq!(read("samples").to_number(), 0.0);
    assert!(read("live").to_boolean());
    assert!(!read("mipmap").to_boolean());
    assert!(!read("smooth").to_boolean());
    assert_eq!(read("samplerName").to_js_string().as_str(), "source");
    assert!(matches!(read("effect"), Value::Null));
}

/// A layer whose item fills a path with another layer's picture: the
/// outer picture has the inner one in it the frame both are first taken.
#[test]
fn a_layer_with_another_layers_picture_in_it_has_that_picture() {
    let (engine, root) = load(
        r##"
import Ljos.Ui
Rectangle {
    width: 60; height: 40; fill: "black"
    Rectangle {
        id: outer
        width: 20; height: 20; fill: "#3060e0"; visible: false
        layer.enabled: true
        Shape {
            width: 10; height: 10
            ShapePath {
                strokeWidth: -1; fillColor: "red"; fillItem: inner
                PathRectangle { width: 10; height: 10 }
            }
        }
    }
    Rectangle {
        id: inner
        width: 10; height: 10; fill: "#f0c020"; visible: false
        layer.enabled: true
    }
    Shape {
        anchors.fill: parent
        ShapePath {
            strokeWidth: -1; fillColor: "red"; fillItem: outer
            PathRectangle { width: 60; height: 40 }
        }
    }
}
"##,
    );
    let scene = Scene::new(&engine, root, ljos_bare_ui::kinds(), 60, 40).expect("scene");
    scene.frame();
    let px = draw(&scene, 60, 40);
    assert!(
        is(px[5 * 60 + 5], YELLOW),
        "the inner picture: {:?}",
        rgb(px[5 * 60 + 5])
    );
    assert!(
        is(px[15 * 60 + 15], BLUE),
        "the outer one: {:?}",
        rgb(px[15 * 60 + 15])
    );
}

/// `depth` layers, each with the next one's picture in its left half, and
/// the last a yellow item: `more` on each. The first is declared first, or
/// last when `reversed`.
fn nested(depth: usize, more: &str, reversed: bool) -> String {
    let mut items: Vec<String> = (0..depth)
        .map(|i| {
            format!(
                r##"
    Rectangle {{
        id: l{i}; objectName: "l{i}"
        width: 20; height: 20; fill: "#3060e0"; visible: false
        layer.enabled: true{more}
        Shape {{
            ShapePath {{
                strokeWidth: -1; fillColor: "red"; fillItem: l{}
                PathRectangle {{ width: 10; height: 20 }}
            }}
        }}
    }}"##,
                i + 1
            )
        })
        .collect();
    items.push(format!(
        r##"
    Rectangle {{
        id: l{depth}; objectName: "last"
        width: 20; height: 20; fill: "#f0c020"; visible: false
        layer.enabled: true
    }}"##
    ));
    if reversed {
        items.reverse();
    }
    format!(
        r##"
import Ljos.Ui
Rectangle {{
    width: 60; height: 40; fill: "black"{}
    Shape {{
        ShapePath {{
            strokeWidth: -1; fillColor: "red"; fillItem: l0
            PathRectangle {{ width: 60; height: 40 }}
        }}
    }}
}}
"##,
        items.concat()
    )
}

/// A layer that is not live is taken once, so what it has in it is ready
/// before it, however deep and in whichever order they are declared: each
/// picture is taken once, in the first frame, and none after.
#[test]
fn a_frozen_layer_has_the_pictures_in_it_from_the_first_frame() {
    for depth in 1..=4 {
        for more in ["; layer.live: false", ""] {
            for reversed in [false, true] {
                let case = format!("{depth} deep, \"{more}\", reversed: {reversed}");
                let (engine, root) = load(&nested(depth, more, reversed));
                let scene =
                    Scene::new(&engine, root, ljos_bare_ui::kinds(), 60, 40).expect("scene");
                scene.frame();
                let px = draw(&scene, 60, 40);
                assert!(
                    is(px[5 * 60 + 5], YELLOW),
                    "{case}: {:?}",
                    rgb(px[5 * 60 + 5])
                );
                assert!(
                    is(px[5 * 60 + 15], BLUE),
                    "{case}: {:?}",
                    rgb(px[5 * 60 + 15])
                );
                assert_eq!(
                    scene.glow_memory().made,
                    depth as u64 + 1,
                    "{case}: each once"
                );
                assert!(scene.frame().is_empty(), "{case}: nothing left to do");

                // Live ones follow in the frame of the change; the others
                // stay, and are not taken again.
                let last = find(&engine, root, "last");
                engine
                    .write_by_name(last, "fill", Value::from("#30e050"))
                    .expect("fill");
                scene.frame();
                let px = draw(&scene, 60, 40);
                let want = if more.is_empty() { GREEN } else { YELLOW };
                assert!(
                    is(px[5 * 60 + 5], want),
                    "{case}, changed: {:?}",
                    rgb(px[5 * 60 + 5])
                );
                assert!(scene.frame().is_empty(), "{case}: nothing left to do");
            }
        }
    }
}

/// An inner picture past the budget leaves its fill's colour in a layer
/// that is not live: the outer one is taken once with it, nothing asks
/// again while nothing changes, and a budget that holds the inner one later
/// does not change what the outer one kept.
#[test]
fn a_frozen_layer_keeps_the_colour_of_a_refused_picture_and_rests() {
    let main = nested(1, "; layer.live: false", false).replace(
        "objectName: \"last\"\n        width: 20; height: 20",
        "objectName: \"last\"\n        width: 50; height: 50",
    );
    assert!(main.contains("width: 50; height: 50"), "{main}");
    let (engine, root) = load(&main);
    let scene = Scene::new(&engine, root, ljos_bare_ui::kinds(), 60, 40).expect("scene");
    // The outer picture is 1600 bytes, the inner one 10000.
    scene.set_picture_budget(8000);
    scene.frame();
    let kept = |scene: &Scene, when: &str| {
        let px = draw(scene, 60, 40);
        assert!(is(px[5 * 60 + 5], RED), "{when}: {:?}", rgb(px[5 * 60 + 5]));
        assert!(
            is(px[5 * 60 + 15], BLUE),
            "{when}: {:?}",
            rgb(px[5 * 60 + 15])
        );
    };
    kept(&scene, "refused");
    assert_eq!(refusals(&engine).len(), 1, "warned once");
    let made = scene.glow_memory().made;
    for _ in 0..3 {
        assert!(scene.frame().is_empty(), "nothing asks again");
    }
    assert_eq!(scene.glow_memory().made, made);
    assert!(refusals(&engine).is_empty());

    scene.set_picture_budget(ljos_bare_ui::DEFAULT_PICTURE_BYTES);
    scene.frame();
    assert_eq!(scene.picture_budget().expect("a budget").refused(), 0);
    kept(&scene, "under a larger budget");
    assert!(scene.frame().is_empty(), "nothing left to do");
}

/// Under any budget, layers in layers hold no more than it and end with a
/// frame that asks for nothing more, also as what they show changes.
#[test]
fn under_any_budget_nested_layers_hold_no_more_than_it_and_rest() {
    for more in ["; layer.live: false", ""] {
        for limit in (0..=12000).step_by(400) {
            let (engine, root) = load(&nested(3, more, false));
            let scene = Scene::new(&engine, root, ljos_bare_ui::kinds(), 60, 40).expect("scene");
            scene.set_picture_budget(limit);
            let last = find(&engine, root, "last");
            for ink in ["#f0c020", "#30e050", "#f0c020"] {
                engine
                    .write_by_name(last, "fill", Value::from(ink))
                    .expect("fill");
                scene.frame();
                let held = scene.picture_budget().expect("a budget").held();
                assert!(held <= limit, "\"{more}\" under {limit}: {held} held");
                let made = scene.glow_memory().made;
                assert!(
                    scene.frame().is_empty(),
                    "\"{more}\" under {limit}: nothing asks again"
                );
                assert_eq!(scene.glow_memory().made, made, "\"{more}\" under {limit}");
            }
        }
    }
}

/// Layers that have each other's pictures in them, and one that has its
/// own, are taken a bounded number of times and then rest.
#[test]
fn layers_drawn_in_a_ring_are_taken_and_rest() {
    for (from, to) in [
        ("fillItem: l2", "fillItem: l0"),
        ("fillItem: l1", "fillItem: l0"),
    ] {
        for more in ["; layer.live: false", ""] {
            let main = nested(2, more, false).replacen(from, to, 1);
            assert!(!main.contains(from), "{main}");
            let (engine, root) = load(&main);
            let scene = Scene::new(&engine, root, ljos_bare_ui::kinds(), 60, 40).expect("scene");
            scene.frame();
            let px = draw(&scene, 60, 40);
            assert!(
                is(px[5 * 60 + 15], BLUE),
                "{to}{more}: {:?}",
                rgb(px[5 * 60 + 15])
            );
            let made = scene.glow_memory().made;
            assert!(made <= 6, "{to}{more}: {made} made");
            assert!(scene.frame().is_empty(), "{to}{more}: at rest");
            assert_eq!(scene.glow_memory().made, made, "{to}{more}");
        }
    }
}

/// A picture that comes after a layer that is not live was taken stays out
/// of it, also when the layer stops being live with the change that brings
/// it.
#[test]
fn a_picture_that_comes_later_stays_out_of_a_frozen_layer() {
    for live in ["false", "!root.on"] {
        let main = nested(1, &format!("; layer.live: {live}"), false)
            .replace(
                "width: 60; height: 40; fill: \"black\"",
                "id: root; property bool on: false; width: 60; height: 40; fill: \"black\"",
            )
            .replace(
                "visible: false\n        layer.enabled: true\n    }",
                "visible: false\n        layer.enabled: root.on\n    }",
            );
        assert!(
            main.contains("property bool on") && main.contains("layer.enabled: root.on"),
            "{main}"
        );
        let (engine, root) = load(&main);
        let scene = Scene::new(&engine, root, ljos_bare_ui::kinds(), 60, 40).expect("scene");
        scene.frame();
        engine
            .write_by_name(root, "on", Value::Bool(true))
            .expect("on");
        for _ in 0..2 {
            scene.frame();
            let px = draw(&scene, 60, 40);
            assert!(
                is(px[5 * 60 + 5], RED),
                "live: {live}: {:?}",
                rgb(px[5 * 60 + 5])
            );
            assert!(is(px[5 * 60 + 15], BLUE), "live: {live}");
        }
    }
}

/// A texture size past what a device holds leaves the fill colour, and
/// the UI running.
#[test]
fn a_texture_size_past_memory_leaves_the_fill_colour() {
    let at = filled("; layer.textureSize: \"4000000000x4000000000\"");
    sees(&at, &[(5, 5, RED), (30, 30, RED)]);
}

#[test]
fn a_smooth_texture_size_past_memory_leaves_the_fill_colour() {
    let at = filled("; layer.smooth: true; layer.textureSize: \"4000000000x4000000000\"");
    sees(&at, &[(5, 5, RED), (30, 30, RED)]);
}

/// A textureSize past memory is refused by the picture budget, as any
/// other picture is: warned once, counted, and not asked for again.
#[test]
fn a_texture_size_past_memory_is_refused_by_the_picture_budget() {
    let (engine, root) = load_as(
        "Main.qml",
        &quartered("; layer.textureSize: \"4000000000x4000000000\""),
    );
    let scene = Scene::new(&engine, root, ljos_bare_ui::kinds(), 60, 40).expect("scene");
    scene.frame();
    let _ = draw(&scene, 60, 40);
    let warned = refusals(&engine);
    assert_eq!(warned.len(), 1, "{warned:?}");
    assert!(
        warned[0].contains("layer.textureSize") && warned[0].contains("more bytes than there are"),
        "{warned:?}"
    );
    let budget = scene.picture_budget().expect("a budget");
    assert_eq!(budget.refused(), 1);
    let _ = draw(&scene, 60, 40);
    assert!(refusals(&engine).is_empty(), "and not warned again");
}

fn layer_bytes(engine: &Engine) -> usize {
    engine.extension::<ljos_bare_ui::layer::Layers>().bytes()
}

#[test]
fn a_picture_no_path_fills_with_any_more_is_let_go() {
    let (engine, root) = load(TILED);
    let scene = Scene::new(&engine, root, ljos_bare_ui::kinds(), 60, 40).expect("scene");
    scene.frame();
    let bytes = layer_bytes(&engine);
    assert!(bytes > 0, "the tile's picture");
    let budget = scene.picture_budget().expect("a budget");
    let held = budget.held();
    let path = find(&engine, root, "path");
    engine
        .write_by_name(path, "fillItem", Value::Null)
        .expect("fillItem");
    scene.frame();
    assert_eq!(layer_bytes(&engine), 0, "though its layer stays enabled");
    assert_eq!(
        budget.held(),
        held - bytes,
        "and what it held of the budget"
    );
    let px = draw(&scene, 60, 40);
    assert!(is(px[5 * 60 + 5], RED), "{:?}", rgb(px[5 * 60 + 5]));

    // Asked for again, it is taken again.
    let tile = find(&engine, root, "tile");
    engine
        .write_by_name(path, "fillItem", Value::Object(tile))
        .expect("fillItem");
    scene.frame();
    assert!(layer_bytes(&engine) > 0);
    let px = draw(&scene, 60, 40);
    assert!(is(px[5 * 60 + 5], YELLOW), "{:?}", rgb(px[5 * 60 + 5]));
}

#[test]
fn a_picture_goes_with_the_last_path_that_fills_with_it() {
    let (engine, root) = load(
        r##"
import Ljos.Ui
Rectangle {
    width: 60; height: 40; fill: "black"
    Rectangle {
        id: tile
        width: 20; height: 20; fill: "#3060e0"; visible: false
        layer.enabled: true
    }
    Shape {
        objectName: "one"
        width: 30; height: 40
        ShapePath {
            objectName: "first"
            strokeWidth: -1; fillColor: "red"; fillItem: tile
            PathRectangle { width: 30; height: 40 }
        }
    }
    Shape {
        x: 30; width: 30; height: 40
        ShapePath {
            objectName: "second"
            strokeWidth: -1; fillColor: "red"; fillItem: tile
            PathRectangle { width: 30; height: 40 }
        }
    }
}
"##,
    );
    let scene = Scene::new(&engine, root, ljos_bare_ui::kinds(), 60, 40).expect("scene");
    scene.frame();
    let held = layer_bytes(&engine);
    assert!(held > 0);
    let first = find(&engine, root, "first");
    engine
        .write_by_name(first, "fillColor", Value::from("green"))
        .expect("fillColor");
    engine
        .write_by_name(first, "fillItem", Value::Null)
        .expect("fillItem");
    scene.frame();
    assert_eq!(
        layer_bytes(&engine),
        held,
        "the second path still fills with it"
    );
    let px = draw(&scene, 60, 40);
    assert!(is(px[5 * 60 + 40], BLUE), "{:?}", rgb(px[5 * 60 + 40]));

    let one = find(&engine, root, "one");
    let second = find(&engine, root, "second");
    assert!(engine.destroy_now(one));
    assert!(engine.destroy_now(second));
    scene.frame();
    assert_eq!(layer_bytes(&engine), 0, "its last reader is gone");
}

fn refusals(engine: &Engine) -> Vec<String> {
    engine
        .take_warnings()
        .into_iter()
        .filter(|w| w.contains("does not fit"))
        .collect()
}

/// A layer's picture past what pictures may hold is not taken: the path
/// keeps its fill colour, the refusal is warned once, and it is not asked
/// for again each frame. A larger budget takes it.
#[test]
fn a_layer_past_the_picture_budget_leaves_the_fill_colour_and_warns_once() {
    let (engine, root) = load(TILED);
    let scene = Scene::new(&engine, root, ljos_bare_ui::kinds(), 60, 40).expect("scene");
    // The tile's picture is 20 × 20 × 4 = 1600 bytes.
    scene.set_picture_budget(1000);
    scene.frame();
    let px = draw(&scene, 60, 40);
    assert!(is(px[5 * 60 + 5], RED), "{:?}", rgb(px[5 * 60 + 5]));
    let warned = refusals(&engine);
    assert_eq!(warned.len(), 1, "{warned:?}");
    assert!(
        warned[0].contains("layer") && warned[0].contains("1600 bytes"),
        "{warned:?}"
    );
    let budget = scene.picture_budget().expect("a budget");
    assert_eq!(budget.held(), 0, "nothing held for it");
    assert_eq!(budget.refused(), 1);

    let made = scene.glow_memory().made;
    assert!(scene.frame().is_empty(), "nothing asked again");
    assert_eq!(scene.glow_memory().made, made);
    assert!(refusals(&engine).is_empty(), "and not warned again");

    scene.set_picture_budget(4096);
    assert!(!scene.frame().is_empty(), "taken under the larger budget");
    let px = draw(&scene, 60, 40);
    assert!(is(px[5 * 60 + 5], YELLOW), "{:?}", rgb(px[5 * 60 + 5]));
    // The picture, and the band it was drawn through.
    let held = budget.held();
    assert!((1600..=4096).contains(&held), "{held} held");
    assert_eq!(budget.refused(), 0);
    assert!(refusals(&engine).is_empty());
}

/// Each copy a layer's picture is given as, cut, mirrored or sized, and
/// the band the picture is drawn through, is asked for before it is made:
/// under any budget, what pictures hold stays within it, and the path is
/// filled, with the picture or with its colour.
#[test]
fn under_any_budget_a_layer_and_its_copies_hold_no_more_than_it() {
    for layer in [
        "; layer.sourceRect: \"5,5,10x10\"",
        "; layer.textureMirroring: 3",
        "; layer.textureSize: \"20x20\"; layer.textureMirroring: 0",
        "; layer.textureSize: \"10x10\"",
        "; layer.sourceRect: \"5,5,10x10\"; layer.textureSize: \"20x20\"; layer.smooth: true",
    ] {
        for limit in (0..=8000).step_by(400) {
            let (engine, root) = load_as("Main.qml", &quartered(layer));
            let scene = Scene::new(&engine, root, ljos_bare_ui::kinds(), 60, 40).expect("scene");
            scene.set_picture_budget(limit);
            scene.frame();
            let px = draw(&scene, 60, 40);
            let held = scene.picture_budget().expect("a budget").held();
            assert!(held <= limit, "{layer} under {limit}: {held} held");
            assert!(
                [(5, 5), (30, 20), (55, 35)]
                    .iter()
                    .all(|&(x, y)| !is(px[y * 60 + x], [0, 0, 0])),
                "{layer} under {limit}: the path is filled"
            );
        }
    }
}

/// A budget changed under a layer that is not live keeps its picture while
/// it fits, without taking it again, and lets it go when it does not: the
/// path fills with its colour. A larger budget again takes the picture the
/// item paints by then.
#[test]
fn a_frozen_layers_picture_stays_while_the_budget_holds_it() {
    let (engine, root) = load_as("Main.qml", &quartered("; layer.live: false"));
    let scene = Scene::new(&engine, root, ljos_bare_ui::kinds(), 60, 40).expect("scene");
    scene.frame();
    let budget = scene.picture_budget().expect("a budget");
    let corner = find(&engine, root, "corner");
    engine
        .write_by_name(corner, "color", Value::from("red"))
        .expect("color");
    scene.frame();
    let made = scene.glow_memory().made;

    scene.set_picture_budget(ljos_bare_ui::DEFAULT_PICTURE_BYTES * 2);
    scene.frame();
    assert_eq!(scene.glow_memory().made, made, "not taken again");
    let px = draw(&scene, 60, 40);
    assert!(is(px[5 * 60 + 5], YELLOW), "{:?}", rgb(px[5 * 60 + 5]));
    assert!(budget.held() >= 1600, "{} held", budget.held());

    // Less than its 20 × 20 × 4 bytes.
    scene.set_picture_budget(1000);
    scene.frame();
    assert!(budget.held() <= 1000, "{} held", budget.held());
    assert_eq!(layer_bytes(&engine), 0);
    let px = draw(&scene, 60, 40);
    assert!(is(px[5 * 60 + 5], RED), "{:?}", rgb(px[5 * 60 + 5]));
    let warned = refusals(&engine);
    assert_eq!(warned.len(), 1, "{warned:?}");

    scene.set_picture_budget(ljos_bare_ui::DEFAULT_PICTURE_BYTES);
    scene.frame();
    let px = draw(&scene, 60, 40);
    // The corner as it is painted now, red, over the fill's red: the
    // quarter beside it says it is the picture.
    assert!(is(px[5 * 60 + 5], RED), "{:?}", rgb(px[5 * 60 + 5]));
    assert!(is(px[5 * 60 + 15], BLUE), "{:?}", rgb(px[5 * 60 + 15]));
    assert_eq!(budget.refused(), 0);
}

/// A size a frozen layer's picture could not be given at under one budget
/// is asked for again under a larger one.
#[test]
fn a_larger_budget_gives_a_frozen_layer_at_the_size_it_refused() {
    let (engine, root) = load_as(
        "Main.qml",
        &quartered("; layer.live: false; layer.textureSize: \"40x40\""),
    );
    let scene = Scene::new(&engine, root, ljos_bare_ui::kinds(), 60, 40).expect("scene");
    // The picture and its band, and not the copy 40 by 40.
    scene.set_picture_budget(5000);
    scene.frame();
    let px = draw(&scene, 60, 40);
    assert!(is(px[5 * 60 + 5], RED), "{:?}", rgb(px[5 * 60 + 5]));
    assert_eq!(refusals(&engine).len(), 1);

    scene.set_picture_budget(ljos_bare_ui::DEFAULT_PICTURE_BYTES);
    scene.frame();
    let px = draw(&scene, 60, 40);
    // At twice the size, a quarter is 20 by 20.
    assert!(is(px[5 * 60 + 5], YELLOW), "{:?}", rgb(px[5 * 60 + 5]));
    assert!(is(px[5 * 60 + 25], BLUE), "{:?}", rgb(px[5 * 60 + 25]));
    let budget = scene.picture_budget().expect("a budget");
    assert_eq!(budget.refused(), 0);
}

/// A picture let go after the budget changed, by the last path that filled
/// with it, gives back what it held of the budget.
#[test]
fn a_picture_let_go_after_a_budget_change_gives_back_its_bytes() {
    let (engine, root) = load(TILED);
    let scene = Scene::new(&engine, root, ljos_bare_ui::kinds(), 60, 40).expect("scene");
    scene.frame();
    let bytes = layer_bytes(&engine);
    let budget = scene.picture_budget().expect("a budget");
    let held = budget.held();
    scene.set_picture_budget(ljos_bare_ui::DEFAULT_PICTURE_BYTES * 2);
    let path = find(&engine, root, "path");
    engine
        .write_by_name(path, "fillItem", Value::Null)
        .expect("fillItem");
    scene.frame();
    scene.frame();
    assert_eq!(layer_bytes(&engine), 0);
    assert_eq!(budget.held(), held - bytes, "what it held of the budget");
}

/// A picture taken again in the memory of the one before is counted in
/// full, not only for what it grows by: under any budget, a layer whose
/// item grows holds no more than it, and one that no longer fits leaves
/// the path its colour.
#[test]
fn a_picture_taken_again_larger_is_counted_in_full() {
    for limit in (2000..=6000).step_by(100) {
        // The copy 40 by 40 is past every one of these budgets, so the
        // picture is held by the layer alone and drawn over when taken
        // again.
        let (engine, root) = load_as("Main.qml", &quartered("; layer.textureSize: \"40x40\""));
        let scene = Scene::new(&engine, root, ljos_bare_ui::kinds(), 60, 40).expect("scene");
        scene.set_picture_budget(limit);
        scene.frame();
        let budget = scene.picture_budget().expect("a budget");
        let held = budget.held();
        assert!(held <= limit, "under {limit}: {held} held");
        let tile = find(&engine, root, "tile");
        engine
            .write_by_name(tile, "height", Value::Real(30.0))
            .expect("height");
        scene.frame();
        let held = budget.held();
        assert!(
            held <= limit,
            "under {limit}, taken again 20 by 30: {held} held"
        );
        let px = draw(&scene, 60, 40);
        assert!(
            is(px[5 * 60 + 5], RED),
            "under {limit}: the fill colour, {:?}",
            rgb(px[5 * 60 + 5])
        );
    }
}

/// A path that stops filling with a picture and fills with it again before
/// the next frame is given it in that frame, and what the picture held of
/// the budget is counted once.
#[test]
fn a_path_that_lets_a_picture_go_and_asks_again_before_a_frame_is_given_it() {
    let (engine, root) = load(TILED);
    let scene = Scene::new(&engine, root, ljos_bare_ui::kinds(), 60, 40).expect("scene");
    scene.frame();
    let budget = scene.picture_budget().expect("a budget");
    let held = budget.held();
    let path = find(&engine, root, "path");
    let tile = find(&engine, root, "tile");
    engine
        .write_by_name(path, "fillItem", Value::Null)
        .expect("fillItem");
    engine
        .write_by_name(path, "fillItem", Value::Object(tile))
        .expect("fillItem");
    scene.frame();
    let px = draw(&scene, 60, 40);
    assert!(is(px[5 * 60 + 5], YELLOW), "{:?}", rgb(px[5 * 60 + 5]));
    assert_eq!(budget.held(), held, "the picture, counted once");
}

/// A path two Shapes draw, one of them in a layer: `first` and `last` are
/// what is declared before and after the layer.
fn shared_path(live: bool, first: &str, last: &str) -> String {
    format!(
        r##"
import Ljos.Ui
Rectangle {{
    width: 80; height: 40; fill: "black"
    {first}
    Rectangle {{
        id: outer
        width: 40; height: 30; fill: "#3060e0"; visible: false
        layer.enabled: true; layer.live: {live}
        Shape {{ objectName: "within"; data: [path] }}
    }}
    {last}
    ShapePath {{
        id: path; objectName: "path"
        strokeWidth: -1; fillColor: "red"; fillItem: inner
        PathRectangle {{ x: 5; y: 5; width: 10; height: 20 }}
    }}
    Shape {{
        ShapePath {{
            strokeWidth: -1; fillColor: "red"; fillItem: outer
            PathRectangle {{ width: 40; height: 30 }}
        }}
    }}
}}
"##
    )
}

const INNER: &str = r##"Rectangle {
        id: inner; objectName: "inner"
        width: 20; height: 20; fill: "#f0c020"; visible: false
        layer.enabled: true
    }"##;
const BESIDE: &str = r##"Shape { objectName: "beside"; x: 40; data: [path] }"##;

/// Every Shape that draws a path has the picture it is filled with, so a
/// layer around any of them is taken after that picture, whichever Shape
/// painted the path last.
#[test]
fn a_path_two_shapes_draw_is_filled_in_a_layer_around_either() {
    let both = format!("{INNER}\n    {BESIDE}");
    let orders = [
        (both.as_str(), ""),
        ("", both.as_str()),
        (INNER, BESIDE),
        (BESIDE, INNER),
    ];
    for live in [false, true] {
        for (n, (first, last)) in orders.into_iter().enumerate() {
            let case = format!("live: {live}, order {n}");
            let (engine, root) = load(&shared_path(live, first, last));
            let scene = Scene::new(&engine, root, ljos_bare_ui::kinds(), 80, 40).expect("scene");
            scene.frame();
            let px = draw(&scene, 80, 40);
            for (x, ink) in [(8, YELLOW), (30, BLUE), (48, YELLOW)] {
                assert!(
                    is(px[15 * 80 + x], ink),
                    "{case}, at {x}: {:?}",
                    rgb(px[15 * 80 + x])
                );
            }
            assert_eq!(scene.glow_memory().made, 2, "{case}: each once");
            assert!(scene.frame().is_empty(), "{case}: nothing left to do");

            let inner = find(&engine, root, "inner");
            engine
                .write_by_name(inner, "fill", Value::from("#30e050"))
                .expect("fill");
            scene.frame();
            let px = draw(&scene, 80, 40);
            let kept = if live { GREEN } else { YELLOW };
            for (x, ink) in [(8, kept), (48, GREEN)] {
                assert!(
                    is(px[15 * 80 + x], ink),
                    "{case}, changed, at {x}: {:?}",
                    rgb(px[15 * 80 + x])
                );
            }
            assert!(scene.frame().is_empty(), "{case}: nothing left to do");
        }
    }
}

/// A path taken out of one Shape is still filled in the other, and its
/// picture goes once no Shape draws it. Nothing is told of a change to
/// `resources`, so each Shape is made wider to be painted without it.
#[test]
fn a_path_taken_out_of_its_last_shape_lets_its_picture_go() {
    let both = format!("{INNER}\n    {BESIDE}");
    let (engine, root) = load(&shared_path(true, &both, ""));
    let scene = Scene::new(&engine, root, ljos_bare_ui::kinds(), 80, 40).expect("scene");
    scene.frame();
    let held = layer_bytes(&engine);
    let path = find(&engine, root, "path");
    let take_out = |shape: &str| {
        let shape = find(&engine, root, shape);
        let paths = ljos_bare_ui::Item::RESOURCES.index;
        assert!(engine.list_remove(shape, paths, path).expect("its paths"));
        engine
            .write_by_name(shape, "width", Value::from(30.0))
            .expect("width");
        scene.frame();
        draw(&scene, 80, 40)
    };
    let px = take_out("within");
    assert!(is(px[15 * 80 + 8], BLUE), "{:?}", rgb(px[15 * 80 + 8]));
    assert!(is(px[15 * 80 + 48], YELLOW), "{:?}", rgb(px[15 * 80 + 48]));
    assert_eq!(layer_bytes(&engine), held, "the other still fills with it");

    let px = take_out("beside");
    assert!(is(px[15 * 80 + 48], [0; 3]), "{:?}", rgb(px[15 * 80 + 48]));
    // What is left is the layer's own picture, 40 by 30.
    assert!(
        layer_bytes(&engine) < held,
        "{} of {held} bytes",
        layer_bytes(&engine)
    );
    assert!(scene.frame().is_empty(), "nothing left to do");
}
