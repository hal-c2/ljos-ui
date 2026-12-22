//! Shapes drawn by the tile renderer as the watch draws them: the Pulse
//! face's minute track (`PathSvg` from `logic/dial.ts`), a ring at 79 %
//! (`PathAngleArc`, as `Ring.ljos` has it) and the heart (`Icon.ljos`
//! itself, with `logic/glyphs.ts`), on a 454 by 454 panel.

use std::rc::Rc;
use std::sync::Arc;

use ljos_bare_ui::Scene;
use ljos_compiler::{Project, compile_file};
use ljos_engine::{Engine, MapSource, ObjectId, Value};
use ljos_front::QtTypeOracle;
use ljos_render::{NoGlyphs, TileRenderer};
use ljos_runtime::VirtualClock;

const DIAL_TS: &str = include_str!("../../../examples/smartwatch/logic/dial.ts");
const GLYPHS_TS: &str = include_str!("../../../examples/smartwatch/logic/glyphs.ts");
const ICON: &str = include_str!("../../../examples/smartwatch/Icon.ljos");

/// Creates `Main` from `file` (`Main.ljos`, or `Main.qml` for Qt's names),
/// beside the watch's own `Icon.ljos` and scripts.
fn load(file: &str, main: &str) -> (Engine, ObjectId) {
    let engine = Engine::new();
    ljos_bare_ui::register(&engine);
    engine.set_clock(Rc::new(Arc::new(VirtualClock::new())));
    let mut project = Project::new(QtTypeOracle);
    project.add_script("logic/dial.ts", DIAL_TS);
    project.add_script("logic/glyphs.ts", GLYPHS_TS);
    project.add_ljos("Icon", ICON);
    project.add_file(file, main).expect("a component file");
    let mut files = MapSource::new();
    for name in ["Icon", "Main"] {
        let c = compile_file(&project, name).unwrap_or_else(|d| panic!("{name}: {d:?}"));
        assert!(!c.has_errors(), "{name}: {:?}", c.diagnostics);
        files.insert(name, c.file);
    }
    engine.set_component_source(files);
    let root = engine
        .create_from_url("Main", None, Vec::new())
        .unwrap_or_else(|e| panic!("{file} creates: {e:?}"));
    (engine, root)
}

/// Draws the whole panel in bands of `band` lines, as a device does.
fn draw(scene: &Scene, w: u16, h: u16, band: u16) -> Vec<u16> {
    let mut renderer = TileRenderer::new(NoGlyphs);
    let mut pixels = vec![0u16; usize::from(w) * usize::from(h)];
    let mut y = 0;
    for chunk in pixels.chunks_mut(usize::from(w) * usize::from(band)) {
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

/// How much of `ink` covers a pixel drawn over black: 0 to 1, by the
/// channel `ink` has most of.
fn cover(px: u16, ink: [u8; 3]) -> f64 {
    let got = rgb(px);
    let c = (0..3).max_by_key(|&i| ink[i]).unwrap_or(0);
    f64::from(got[c]) / f64::from(ink[c])
}

/// Whether a pixel is `ink` (fully covered), within what 16 bits keep.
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

fn write_png(pixels: &[u16], w: u16, h: u16, name: &str) -> std::path::PathBuf {
    let dir = std::env::var_os("LJOS_SHAPES_PNG_DIR")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR")));
    std::fs::create_dir_all(&dir).expect("png dir");
    let path = dir.join(name);
    let file = std::fs::File::create(&path).expect("png file");
    let mut enc = png::Encoder::new(std::io::BufWriter::new(file), u32::from(w), u32::from(h));
    enc.set_color(png::ColorType::Rgb);
    enc.set_depth(png::BitDepth::Eight);
    let data: Vec<u8> = pixels.iter().flat_map(|p| rgb(*p)).collect();
    enc.write_header()
        .and_then(|mut w| w.write_image_data(&data))
        .expect("png written");
    path
}

const SIZE: u16 = 454;

// The theme's colours (Theme.ljos).
const LINE: [u8; 3] = [0x25, 0x31, 0x4a];
const TEXT: [u8; 3] = [0xe6, 0xf1, 0xff];
const TRACK: [u8; 3] = [0x18, 0x20, 0x2f];
const GREEN: [u8; 3] = [0x3d, 0xff, 0xa8];
const MAGENTA: [u8; 3] = [0xff, 0x3d, 0xdb];

/// The Pulse face's shapes, where the face puts them on a round 454 panel
/// (`r` = 454 / 2 - 8); the ring is `Ring.ljos`'s unlit arc at 79 %.
const FACE: &str = r##"
import Ljos.Ui
import "logic/dial.ts" as Dial

Rectangle {
    id: face
    width: 454
    height: 454
    fill: "#000000"

    readonly property real cx: face.width / 2
    readonly property real cy: face.height / 2
    readonly property real r: Math.min(face.width, face.height) / 2 - 8

    Shape {
        objectName: "track"
        anchors.fill: parent
        ShapePath {
            strokeColor: "#25314a"
            strokeWidth: 2
            fillColor: "transparent"
            capStyle: ShapePath.RoundCap
            PathSvg {
                path: Dial.ticks(face.cx, face.cy, face.r - 4, 60, 5, 0, 8)
            }
        }
        ShapePath {
            strokeColor: "#e6f1ff"
            strokeWidth: 4
            fillColor: "transparent"
            capStyle: ShapePath.RoundCap
            PathSvg {
                path: Dial.ticks(face.cx, face.cy, face.r - 4, 12, 3, 22, 14)
            }
        }
    }

    Item {
        id: ring
        objectName: "ring"
        x: face.cx - face.r * 0.38 - 70
        y: face.cy - 35
        width: 70
        height: 70
        property real shown: 0.79
        property real thickness: 7
        readonly property real r: Math.min(ring.width, ring.height) / 2 - ring.thickness / 2
        Shape {
            anchors.fill: parent
            ShapePath {
                strokeColor: "#18202f"
                strokeWidth: ring.thickness
                fillColor: "transparent"
                PathAngleArc {
                    centerX: ring.width / 2
                    centerY: ring.height / 2
                    radiusX: ring.r
                    radiusY: ring.r
                    startAngle: 0
                    sweepAngle: 360
                }
            }
        }
        Shape {
            anchors.fill: parent
            ShapePath {
                strokeColor: "#3dffa8"
                strokeWidth: ring.thickness
                fillColor: "transparent"
                capStyle: ShapePath.RoundCap
                PathAngleArc {
                    centerX: ring.width / 2
                    centerY: ring.height / 2
                    radiusX: ring.r
                    radiusY: ring.r
                    startAngle: -90
                    sweepAngle: Math.max(0.5, 360 * Math.min(1, ring.shown))
                }
            }
        }
    }

    // The heart at six; the text beside it is left out, so the row is
    // as wide as the heart, its gap and "66" are on the desktop.
    Item {
        x: face.cx - width / 2
        y: face.cy + face.r * 0.36
        width: 22 + 8 + 24
        height: 28
        Icon {
            objectName: "heart"
            width: 22
            height: 22
            anchors.verticalCenter: parent.verticalCenter
            glyph: "heart"
            color: "#ff3ddb"
        }
    }
}
"##;

#[test]
fn the_pulse_face_track_ring_and_heart_are_drawn_as_the_desktop_draws_them() {
    let (engine, root) = load("Main.ljos", FACE);
    let scene = Scene::new(&engine, root, ljos_bare_ui::kinds(), SIZE, SIZE).expect("scene");
    scene.frame();
    let px = draw(&scene, SIZE, SIZE, 40);
    let path = write_png(&px, SIZE, SIZE, "shapes-pulse.png");
    eprintln!("picture: {}", path.display());
    let at = |x: u16, y: u16| px[usize::from(y) * usize::from(SIZE) + usize::from(x)];

    // The long tick at twelve runs from y 12 to 34 at x 227, 4 wide.
    assert!(is(at(226, 20), TEXT) && is(at(227, 30), TEXT), "twelve");
    // At three, six and nine as well.
    assert!(is(at(434, 227), TEXT) && is(at(420, 226), TEXT), "three");
    assert!(is(at(227, 434), TEXT), "six");
    assert!(is(at(20, 227), TEXT), "nine");
    // The short one at one o'clock: from (334.5, 40.8) to (327.5, 52.9).
    assert!(is(at(330, 46), TEXT), "one o'clock");
    // Its end goes no further in than 201 from the centre.
    assert_eq!(cover(at(324, 60), TEXT), 0.0, "short ticks are short");
    // Round caps: half the width past each end, and round. Past twelve's
    // outer end at y 12 the middle is still lit, the corner of a square
    // cap is not.
    assert!(
        cover(at(227, 10), TEXT) > 0.6,
        "the cap reaches past the end"
    );
    assert!(
        cover(at(228, 10), TEXT) < 0.7 && cover(at(225, 10), TEXT) < 0.7,
        "the cap is round, not square"
    );
    assert_eq!(cover(at(227, 8), TEXT), 0.0, "and no further");

    // The minute ticks, 2 wide and 8 long, in the line colour: the first
    // from (249.5, 13.2) to (248.6, 21.1).
    assert!(cover(at(248, 17), LINE) > 0.5, "a minute tick");
    // Between two minute ticks there is nothing.
    assert_eq!(cover(at(238, 17), LINE), 0.0, "between minute ticks");
    // Where a five-minute mark is, a dot of no length (under the long
    // tick): at four o'clock, (413.2, 334.5).
    assert!(is(at(413, 334), TEXT), "four o'clock");

    // The ring: centre (108.78, 227), radius 31.5, 7 wide; green from
    // twelve clockwise to 194.4 degrees, the track beyond.
    assert!(is(at(140, 227), GREEN), "the ring at three");
    assert!(is(at(108, 258), GREEN), "the ring at six");
    assert!(is(at(77, 230), GREEN), "the ring just past nine");
    assert!(is(at(88, 202), TRACK), "the track at half past ten");
    // The round cap at twelve reaches back over the track.
    assert!(cover(at(106, 195), GREEN) > 0.5, "the ring's round start");
    assert!(is(at(108, 227), [0, 0, 0]), "the ring is not filled");

    // The heart: its outline in magenta, nothing inside. On the 24-grid,
    // scaled 22 / 24 about the icon's centre at (211, 319.84).
    let heart = |gx: f64, gy: f64| {
        let x = 211.0 + (gx - 12.0) * 22.0 / 24.0;
        let y = 319.84 + (gy - 12.0) * 22.0 / 24.0;
        at(x.floor() as u16, y.floor() as u16)
    };
    assert!(
        cover(heart(3.0, 9.0), MAGENTA) > 0.5,
        "the heart's left side"
    );
    assert!(cover(heart(21.0, 9.0), MAGENTA) > 0.5, "its right side");
    assert!(cover(heart(12.0, 19.8), MAGENTA) > 0.5, "its point");
    assert!(cover(heart(12.0, 7.1), MAGENTA) > 0.5, "its cusp");
    assert_eq!(cover(heart(12.0, 13.0), MAGENTA), 0.0, "not filled");
    assert_eq!(cover(heart(7.5, 9.0), MAGENTA), 0.0, "not filled");

    let icon = find(&engine, root, "heart");
    assert_eq!(engine.read_by_name(icon, "width").to_number(), 22.0);
}

#[test]
fn a_still_shape_costs_nothing_and_a_changed_one_only_where_it_is() {
    let (engine, root) = load("Main.ljos", FACE);
    let scene = Scene::new(&engine, root, ljos_bare_ui::kinds(), SIZE, SIZE).expect("scene");
    scene.frame();
    assert!(scene.frame().is_empty(), "nothing changed");

    let ring = find(&engine, root, "ring");
    engine
        .write_by_name(ring, "shown", Value::Real(0.5))
        .expect("shown");
    let damage = scene.frame();
    assert!(!damage.is_empty(), "the ring changed");
    for d in &damage {
        // The ring's 70 by 70 box and its stroke's reach, nothing else.
        assert!(
            d.x >= 70 && d.y >= 188 && d.x + d.width <= 148 && d.y + d.height <= 266,
            "only the ring: {d:?}"
        );
    }
    let px = draw(&scene, SIZE, SIZE, 40);
    let at = |x: u16, y: u16| px[usize::from(y) * usize::from(SIZE) + usize::from(x)];
    assert!(is(at(108, 258), GREEN), "half: down to six");
    assert!(is(at(77, 230), TRACK), "and no further");
}

#[test]
fn a_bezel_is_filled_odd_even_round_the_dial() {
    // Main.ljos's bezel: the panel less a circle, filled odd-even.
    let (engine, root) = load(
        "Main.ljos",
        r##"
import Ljos.Ui
import "logic/dial.ts" as Dial

Rectangle {
    width: 64
    height: 48
    fill: "white"
    Shape {
        objectName: "bezel"
        anchors.fill: parent
        ShapePath {
            fillColor: "red"
            strokeColor: "transparent"
            fillRule: ShapePath.OddEvenFill
            PathSvg { path: Dial.bezel(64, 48, true, 0) }
        }
    }
}
"##,
    );
    let scene = Scene::new(&engine, root, ljos_bare_ui::kinds(), 64, 48).expect("scene");
    scene.frame();
    let px = draw(&scene, 64, 48, 16);
    let at = |x: u16, y: u16| px[usize::from(y) * 64 + usize::from(x)];
    assert_eq!(at(1, 1), 0xf800, "a corner is the bezel");
    assert_eq!(at(62, 46), 0xf800, "so is the far one");
    assert_eq!(at(32, 24), 0xffff, "the dial shows through");
    assert_eq!(at(4, 24), 0xf800, "left of the circle");

    let bezel = find(&engine, root, "bezel");
    let rect = engine.read_by_name(bezel, "boundingRect");
    assert!(
        matches!(&rect, Value::Rect(r) if r.width == 64.0 && r.height == 48.0),
        "{rect:?}"
    );
    assert_eq!(
        engine.read_by_name(bezel, "implicitWidth").to_number(),
        64.0
    );
    assert_eq!(engine.read_by_name(bezel, "status").to_number(), 1.0);
}

#[test]
fn shapes_answer_to_qt_names_and_accept_what_they_do_not_use() {
    let (engine, root) = load(
        "Main.qml",
        r##"
import QtQuick
import QtQuick.Shapes

Item {
    width: 64
    height: 48
    Shape {
        objectName: "shape"
        preferredRendererType: Shape.CurveRenderer
        asynchronous: true
        containsMode: Shape.FillContains
        ShapePath {
            startX: 8
            startY: 8
            strokeWidth: 0
            fillColor: "blue"
            joinStyle: ShapePath.MiterJoin
            PathLine { x: 56; y: 8 }
            PathLine { x: 56; y: 40 }
            PathLine { x: 8; y: 40 }
            PathLine { x: 8; y: 8 }
        }
    }
}
"##,
    );
    let scene = Scene::new(&engine, root, ljos_bare_ui::kinds(), 64, 48).expect("scene");
    scene.frame();
    let px = draw(&scene, 64, 48, 48);
    assert_eq!(px[24 * 64 + 32], 0x001f, "filled from startX, startY");
    assert_eq!(px[4 * 64 + 4], 0, "and only inside");
    let shape = find(&engine, root, "shape");
    assert_eq!(engine.read_by_name(shape, "rendererType").to_number(), 1.0);
    let inside = engine
        .invoke_by_name(shape, "contains", &[Value::point(30.0, 20.0)])
        .expect("contains");
    let outside = engine
        .invoke_by_name(shape, "contains", &[Value::point(2.0, 2.0)])
        .expect("contains");
    assert_eq!((inside, outside), (Value::Bool(true), Value::Bool(false)));
}

/// features/layouts/implicit-size-binding.feature: the implicit size a
/// Shape works out from its paths takes the place of a binding the program
/// put on it, as in Qt: what the binding read changing no longer moves it.
#[test]
fn a_shapes_path_replaces_a_binding_on_its_implicit_size() {
    let (engine, root) = load(
        "Main.qml",
        r##"
import QtQuick
import QtQuick.Shapes

Item {
    id: top
    width: 64
    height: 48
    property real wanted: 10
    property real reach: 30
    Shape {
        objectName: "shape"
        implicitWidth: top.wanted
        // No stroke, so the reach is the path's own and not half a
        // stroke past it.
        ShapePath { strokeWidth: 0; PathLine { x: top.reach; y: 10 } }
    }
}
"##,
    );
    let scene = Scene::new(&engine, root, ljos_bare_ui::kinds(), 64, 48).expect("scene");
    scene.frame();
    let shape = find(&engine, root, "shape");
    let implicit = || engine.read_by_name(shape, "implicitWidth").to_number();
    engine
        .write_by_name(root, "reach", Value::Real(40.0))
        .expect("reach");
    scene.frame();
    assert_eq!(implicit(), 40.0, "the path's reach, worked out");
    engine
        .write_by_name(root, "wanted", Value::Real(70.0))
        .expect("wanted");
    scene.frame();
    assert_eq!(
        implicit(),
        40.0,
        "the path's, which took the binding's place"
    );
}
