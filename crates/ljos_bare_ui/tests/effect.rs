//! `MultiEffect`'s shadow on a device: the glow a face draws around
//! what it lights, under its source, made again only when the source
//! changes.

use std::rc::Rc;
use std::sync::Arc;

use ljos_bare_ui::Scene;
use ljos_compiler::{Project, compile_file};
use ljos_engine::{Color, Engine, MapSource, ObjectId, Value};
use ljos_front::QtTypeOracle;
use ljos_render::{NoGlyphs, TileRenderer};
use ljos_runtime::VirtualClock;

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

/// The panel, drawn in bands of 32 lines as a device draws it.
struct Panel {
    w: u16,
    h: u16,
    pixels: Vec<u16>,
}

impl Panel {
    fn draw(scene: &Scene, w: u16, h: u16) -> Self {
        let mut renderer = TileRenderer::new(NoGlyphs);
        let mut pixels = vec![0u16; usize::from(w) * usize::from(h)];
        for (i, band) in pixels.chunks_mut(usize::from(w) * 32).enumerate() {
            let top = i as u16 * 32;
            let rows = (band.len() / usize::from(w)) as u16;
            scene.draw(&mut renderer, top, rows, band).expect("draws");
        }
        Self { w, h, pixels }
    }

    fn at(&self, x: i32, y: i32) -> u16 {
        if x < 0 || y < 0 || x >= i32::from(self.w) || y >= i32::from(self.h) {
            return 0;
        }
        self.pixels[y as usize * usize::from(self.w) + x as usize]
    }

    fn rgb(&self, x: i32, y: i32) -> [u8; 3] {
        let p = self.at(x, y);
        let widen = |v: u16, bits: u32| {
            ((u32::from(v) * 255 + (1 << (bits - 1))) / ((1 << bits) - 1)) as u8
        };
        [
            widen(p >> 11, 5),
            widen((p >> 5) & 0x3f, 6),
            widen(p & 0x1f, 5),
        ]
    }

    fn green(&self, x: i32, y: i32) -> u8 {
        self.rgb(x, y)[1]
    }

    fn rgb8(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(self.pixels.len() * 3);
        for y in 0..i32::from(self.h) {
            for x in 0..i32::from(self.w) {
                out.extend(self.rgb(x, y));
            }
        }
        out
    }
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

#[test]
fn multi_effect_has_the_desktop_defaults_and_pads_its_rect_for_the_shadow() {
    let (engine, root) = load(
        r#"
import Ljos.Ui

Item {
    width: 100
    height: 50
    MultiEffect {
        objectName: "plain"
        width: 100
        height: 50
    }
    MultiEffect {
        objectName: "glow"
        width: 100
        height: 50
        shadowEnabled: true
        blurMax: 28
        // Accepted, though a device does not draw them.
        brightness: 0.2
        blurEnabled: true
        blur: 0.5
        maskEnabled: true
    }
}
"#,
    );
    let plain = find(&engine, root, "plain");
    let read = |o, p: &str| engine.read_by_name(o, p);
    assert_eq!(read(plain, "blurMax").to_number(), 32.0);
    assert_eq!(read(plain, "shadowBlur").to_number(), 1.0);
    assert_eq!(read(plain, "shadowOpacity").to_number(), 1.0);
    assert_eq!(read(plain, "shadowScale").to_number(), 1.0);
    assert!(read(plain, "autoPaddingEnabled").to_boolean());
    assert!(!read(plain, "shadowEnabled").to_boolean());
    assert_eq!(
        read(plain, "fragmentShader").to_js_string().as_str(),
        "multieffect_c0"
    );
    let rect = |o| match read(o, "itemRect") {
        Value::Rect(r) => (r.x, r.y, r.width, r.height),
        other => panic!("itemRect is {other:?}"),
    };
    assert_eq!(rect(plain), (0.0, 0.0, 100.0, 50.0), "nothing to pad for");
    let glow = find(&engine, root, "glow");
    assert_eq!(rect(glow), (-28.0, -28.0, 156.0, 106.0));
    engine
        .write_by_name(glow, "blurMultiplier", Value::Real(0.5))
        .expect("blurMultiplier");
    assert_eq!(rect(glow), (-42.0, -42.0, 184.0, 134.0));
}

/// A white square, hidden, lit green by an effect that blurs by 8.
const SQUARE: &str = r##"
import Ljos.Ui

Rectangle {
    width: 120
    height: 80
    fill: "black"
    Rectangle {
        objectName: "other"
        x: 0
        y: 0
        width: 4
        height: 4
        fill: "red"
    }
    Item {
        id: lit
        objectName: "lit"
        anchors.fill: parent
        visible: false
        Rectangle {
            objectName: "square"
            x: 50
            y: 30
            width: 20
            height: 20
            fill: "white"
        }
    }
    MultiEffect {
        objectName: "effect"
        anchors.fill: lit
        source: lit
        shadowEnabled: true
        shadowColor: "#00ff00"
        shadowBlur: 0.5
        blurMax: 16
    }
}
"##;

/// The share of a bar `width` wide that a Gaussian of `sigma` lays at
/// `d` outside its edge.
fn bar(d: f64, width: f64, sigma: f64) -> f64 {
    let phi = |x: f64| 0.5 * (1.0 + libm::erf(x / (sigma * std::f64::consts::SQRT_2)));
    phi(d + width) - phi(d)
}

#[test]
fn the_glow_lies_under_a_hidden_source_and_reaches_as_far_as_its_blur() {
    let (engine, root) = load(SQUARE);
    let scene = Scene::new(&engine, root, ljos_bare_ui::kinds(), 120, 80).expect("scene");
    scene.frame();
    let panel = Panel::draw(&scene, 120, 80);
    // The source is drawn by the effect, as it is: white over its glow.
    assert_eq!(panel.at(60, 40), 0xffff, "the square");
    assert_eq!(panel.at(50, 30), 0xffff, "its corner, sharp");
    // To its right, the glow falls off as the desktop's Gaussian does
    // (σ = R / 2 = 4), and is gone past R = 8.
    let mut profile = Vec::new();
    for d in 1..=10 {
        let g = panel.green(69 + d, 40);
        let want = 255.0 * bar(f64::from(d) - 0.5, 20.0, 4.0);
        profile.push((d, g, want.round()));
        assert!(
            (f64::from(g) - want).abs() <= 16.0,
            "{d} px out: {g}, the desktop's kernel gives {want:.0} ({profile:?})"
        );
        let [r, _, b] = panel.rgb(69 + d, 40);
        assert_eq!((r, b), (0, 0), "only the shadow's colour");
    }
    println!("glow by distance from the edge (px, ours, desktop's kernel): {profile:?}");
    assert_eq!(panel.at(69 + 12, 40), 0, "beyond the blur");
    assert_eq!(panel.at(40, 40), 0, "beyond the blur, left");
    assert_eq!(
        panel.at(0, 0) >> 11,
        0x1f,
        "what is outside the effect is drawn"
    );
}

#[test]
fn the_glow_is_made_again_only_when_what_the_source_paints_changes() {
    let (engine, root) = load(SQUARE);
    let scene = Scene::new(&engine, root, ljos_bare_ui::kinds(), 120, 80).expect("scene");
    scene.frame();
    assert_eq!(scene.glow_memory().made, 1);
    assert!(scene.frame().is_empty(), "a still scene draws nothing");
    assert_eq!(scene.glow_memory().made, 1);

    let other = find(&engine, root, "other");
    engine
        .write_by_name(other, "x", Value::Real(8.0))
        .expect("x");
    assert!(!scene.frame().is_empty());
    assert_eq!(scene.glow_memory().made, 1, "outside the source");

    // A colour is how the picture is drawn, not what it is.
    let effect = find(&engine, root, "effect");
    engine
        .write_by_name(
            effect,
            "shadowColor",
            Value::Color(Color::from_rgba8(0, 0, 255, 255)),
        )
        .expect("shadowColor");
    let damage = scene.frame();
    assert!(!damage.is_empty(), "the glow is drawn blue");
    assert_eq!(scene.glow_memory().made, 1, "not blurred again");
    let panel = Panel::draw(&scene, 120, 80);
    assert!(panel.rgb(71, 40)[2] > 0 && panel.rgb(71, 40)[1] == 0);

    let square = find(&engine, root, "square");
    engine
        .write_by_name(square, "x", Value::Real(30.0))
        .expect("x");
    scene.frame();
    assert_eq!(scene.glow_memory().made, 2, "the source moved");
    let panel = Panel::draw(&scene, 120, 80);
    assert_eq!(panel.at(40, 40), 0xffff, "the square where it went");
    assert!(panel.rgb(51, 40)[2] > 0, "its glow went with it");
    assert_eq!(panel.at(65, 40), 0, "none where it was");

    engine
        .write_by_name(effect, "shadowBlur", Value::Real(1.0))
        .expect("shadowBlur");
    scene.frame();
    assert_eq!(scene.glow_memory().made, 3, "a wider blur");

    // Hidden, the effect draws nothing, its source included.
    engine
        .write_by_name(effect, "visible", Value::Bool(false))
        .expect("visible");
    scene.frame();
    let panel = Panel::draw(&scene, 120, 80);
    assert_eq!(panel.at(40, 40), 0);
    assert_eq!(scene.glow_memory().made, 3);
}

const R: f64 = 219.0;
const SIDE: u16 = 454;
const HOUR: f64 = 287.066_666_666_666_7;
const MINUTE: f64 = 204.8;
const SECOND: f64 = 48.0;

/// A clock face's hour and minute hands, lit by a glow the way a face
/// with bloom lights them (a hidden source and a shadow of the same
/// colour), with the second hand and the hub outside it, at 9:34:08.
fn clock_hands() -> String {
    format!(
        r##"
import Ljos.Ui

Rectangle {{
    id: face
    width: {SIDE}
    height: {SIDE}
    fill: "#000000"
    readonly property real cx: width / 2
    readonly property real cy: height / 2
    readonly property real r: {R}

    Item {{
        id: glow
        anchors.fill: parent
        property color tint: "#19f0ff"
        property real spread: 0.5
        Item {{
            id: lit
            anchors.fill: parent
            visible: false
            Item {{
                x: face.cx
                y: face.cy
                rotation: {HOUR}
                Rectangle {{
                    x: -5
                    y: -face.r * 0.52
                    width: 10
                    height: face.r * 0.52 + 14
                    radius: 5
                    fill: "#e6f1ff"
                }}
                Rectangle {{
                    x: -2
                    y: -face.r * 0.5
                    width: 4
                    height: face.r * 0.22
                    radius: 2
                    fill: "#19f0ff"
                }}
            }}
            Item {{
                x: face.cx
                y: face.cy
                rotation: {MINUTE}
                Rectangle {{
                    x: -3.5
                    y: -face.r * 0.82
                    width: 7
                    height: face.r * 0.82 + 16
                    radius: 3.5
                    fill: "#19f0ff"
                }}
            }}
        }}
        MultiEffect {{
            anchors.fill: lit
            source: lit
            visible: true
            shadowEnabled: true
            shadowColor: glow.tint
            shadowOpacity: 1
            shadowBlur: glow.spread
            shadowHorizontalOffset: 0
            shadowVerticalOffset: 0
            blurMax: 28
        }}
    }}
    Item {{
        x: face.cx
        y: face.cy
        rotation: {SECOND}
        Rectangle {{
            x: -1.25
            y: -face.r * 0.9
            width: 2.5
            height: face.r * 0.9 + 30
            radius: 1.25
            fill: "#ff3ddb"
        }}
    }}
    Rectangle {{
        x: face.cx - 9
        y: face.cy - 9
        width: 18
        height: 18
        radius: 9
        fill: "#000000"
        border.color: "#ff3ddb"
        border.width: 3
    }}
}}
"##
    )
}

/// The desktop's glow across the minute hand in the reference picture of
/// the face at 9:34:08 (`LJOS_GLOW_REFERENCE`, drawn by the desktop):
/// green at each distance in pixels from the hand's edge, the mean of both
/// sides at 90 and 130 pixels from the centre.
const DESKTOP: [(u32, f64); 7] = [
    (1, 78.0),
    (3, 61.0),
    (5, 47.0),
    (8, 27.0),
    (11, 9.0),
    (14, 2.0),
    (16, 0.0),
];

/// Green across the minute hand, `d` pixels from its edge (3.5 from its
/// axis), the mean of both sides at 90 and 130 pixels out.
fn across_minute(green: &dyn Fn(i32, i32) -> u8, d: f64) -> f64 {
    let (s, c) = MINUTE.to_radians().sin_cos();
    let along = (s, -c);
    let normal = (c, s);
    let centre = f64::from(SIDE) / 2.0;
    let mut sum = 0.0;
    for t in [90.0, 130.0] {
        for side in [-1.0, 1.0] {
            let k = side * (3.5 + d);
            let x = centre + t * along.0 + k * normal.0;
            let y = centre + t * along.1 + k * normal.1;
            sum += f64::from(green(x.round() as i32, y.round() as i32));
        }
    }
    sum / 4.0
}

/// How far the glow reaches past the hand's edge: the first distance at
/// which it is all but gone.
fn reach(green: &dyn Fn(i32, i32) -> u8) -> u32 {
    (1..40)
        .find(|&d| across_minute(green, f64::from(d)) <= 2.0)
        .unwrap_or(40)
}

fn write_png(path: &std::path::Path, w: u32, h: u32, rgb: &[u8]) {
    let file = std::fs::File::create(path).expect("the picture's file");
    let mut encoder = png::Encoder::new(std::io::BufWriter::new(file), w, h);
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_depth(png::BitDepth::Eight);
    encoder
        .write_header()
        .and_then(|mut out| out.write_image_data(rgb))
        .expect("the PNG");
}

/// The picture at `path`, as RGB.
fn read_png(path: &std::path::Path) -> (u32, u32, Vec<u8>) {
    let file = std::fs::File::open(path).expect("the reference");
    let mut dec = png::Decoder::new(std::io::BufReader::new(file));
    dec.set_transformations(png::Transformations::normalize_to_color8());
    let mut reader = dec.read_info().expect("a PNG");
    let mut buf = vec![0; reader.output_buffer_size().expect("its size")];
    let info = reader.next_frame(&mut buf).expect("its pixels");
    buf.truncate(info.buffer_size());
    let rgb = match info.color_type {
        png::ColorType::Rgba => buf
            .as_chunks::<4>()
            .0
            .iter()
            .flat_map(|p| [p[0], p[1], p[2]])
            .collect(),
        png::ColorType::Rgb => buf,
        other => panic!("a reference in {other:?}"),
    };
    (info.width, info.height, rgb)
}

#[test]
fn a_clock_faces_hands_glow_as_far_as_the_desktops() {
    let (engine, root) = load(&clock_hands());
    let scene = Scene::new(&engine, root, ljos_bare_ui::kinds(), SIDE, SIDE).expect("scene");
    scene.frame();
    let panel = Panel::draw(&scene, SIDE, SIDE);
    let ours = |x: i32, y: i32| panel.green(x, y);

    let memory = scene.glow_memory();
    println!(
        "the hands' glow: a picture of {}x{} px, {} bytes ({} with the one before it), \
         {} bytes to make it, {} made",
        memory.largest.0,
        memory.largest.1,
        memory.largest.0 * memory.largest.1,
        memory.pictures,
        memory.buffers,
        memory.made,
    );
    assert_eq!(memory.made, 1);

    // The hands themselves, sharp, over their glow.
    let (s, c) = MINUTE.to_radians().sin_cos();
    let on_minute = |t: f64| {
        let centre = f64::from(SIDE) / 2.0;
        (
            (centre + t * s).round() as i32,
            (centre - t * c).round() as i32,
        )
    };
    let (x, y) = on_minute(110.0);
    let [r, g, b] = panel.rgb(x, y);
    assert!(
        r < 40 && g > 230 && b > 240,
        "the minute hand is cyan: {:?}",
        [r, g, b]
    );

    let mut rows = Vec::new();
    for (d, desktop) in DESKTOP {
        let mine = across_minute(&ours, f64::from(d));
        rows.push((d, mine.round(), desktop));
    }
    let our_reach = reach(&ours);
    println!("green across the minute hand (px from its edge, ours, desktop's): {rows:?}");
    println!("the glow reaches {our_reach} px past the hand's edge; the desktop's 15");

    let out = std::env::var_os("LJOS_GLOW_OUT").map_or_else(
        || std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("hands-glow.png"),
        std::path::PathBuf::from,
    );
    write_png(&out, u32::from(SIDE), u32::from(SIDE), &panel.rgb8());
    println!("our picture: {}", out.display());

    // The reference itself, when it is at hand: the same numbers read from
    // it, and the two side by side.
    if let Some(path) = std::env::var_os("LJOS_GLOW_REFERENCE") {
        let (w, h, reference) = read_png(std::path::Path::new(&path));
        assert_eq!((w, h), (u32::from(SIDE), u32::from(SIDE)));
        let theirs = |x: i32, y: i32| {
            if x < 0 || y < 0 || x >= w as i32 || y >= h as i32 {
                return 0;
            }
            reference[(y as usize * w as usize + x as usize) * 3 + 1]
        };
        let read: Vec<_> = DESKTOP
            .iter()
            .map(|&(d, _)| (d, across_minute(&theirs, f64::from(d)).round()))
            .collect();
        println!(
            "read from the reference now: {read:?}, reach {}",
            reach(&theirs)
        );
        let mut both = Vec::with_capacity(usize::from(SIDE) * 2 * usize::from(SIDE) * 3);
        let mine = panel.rgb8();
        let row = usize::from(SIDE) * 3;
        for y in 0..usize::from(SIDE) {
            both.extend_from_slice(&mine[y * row..(y + 1) * row]);
            both.extend_from_slice(&reference[y * row..(y + 1) * row]);
        }
        let side = out.with_file_name("hands-glow-vs-desktop.png");
        write_png(&side, u32::from(SIDE) * 2, u32::from(SIDE), &both);
        println!("side by side: {}", side.display());
    }

    for (d, mine, desktop) in &rows {
        assert!(
            (mine - desktop).abs() <= 12.0,
            "{d} px from the edge: {mine}, the desktop's {desktop} ({rows:?})"
        );
    }
    assert!(
        (13..=17).contains(&our_reach),
        "the glow reaches {our_reach} px; the desktop's 15"
    );
}

/// As on the desktop, a shadow scaled to nothing, or flipped, is none:
/// no picture is made and only the source is drawn.
#[test]
fn a_shadow_scaled_to_nothing_or_below_is_not_drawn() {
    for scale in [0.0, -1.0] {
        let (engine, root) = load(SQUARE);
        let effect = find(&engine, root, "effect");
        engine
            .write_by_name(effect, "shadowScale", Value::Real(scale))
            .expect("shadowScale");
        let scene = Scene::new(&engine, root, ljos_bare_ui::kinds(), 120, 80).expect("scene");
        scene.frame();
        assert_eq!(scene.glow_memory().made, 0, "{scale}");
        let panel = Panel::draw(&scene, 120, 80);
        assert_eq!(panel.at(60, 40), 0xffff, "{scale}: the square");
        for (x, y) in [(71, 40), (48, 40), (60, 51), (60, 29)] {
            assert_eq!(panel.green(x, y), 0, "{scale}: no glow at {x},{y}");
        }
    }
}

/// A source taken out of the scene takes its shadow with it, though the
/// effect's parameters, and where the copy was drawn, stay the same.
#[test]
fn a_source_taken_out_of_the_scene_leaves_no_shadow() {
    let (engine, root) = load(SQUARE);
    let scene = Scene::new(&engine, root, ljos_bare_ui::kinds(), 120, 80).expect("scene");
    scene.frame();
    let panel = Panel::draw(&scene, 120, 80);
    assert_eq!(panel.at(60, 40), 0xffff, "the square");
    assert!(panel.green(71, 40) > 0, "its glow");

    let lit = find(&engine, root, "lit");
    engine
        .write_by_name(lit, "parent", Value::Null)
        .expect("parent");
    assert!(!scene.frame().is_empty(), "the source left");
    let panel = Panel::draw(&scene, 120, 80);
    assert_eq!(panel.at(60, 40), 0, "no square");
    for (x, y) in [(71, 40), (48, 40), (60, 51), (60, 29)] {
        assert_eq!(panel.green(x, y), 0, "no glow at {x},{y}");
    }
}

/// A 20 px square lit by a shadow moved 20 px right, by an effect of the
/// same size.
const MOVED: &str = r##"
import Ljos.Ui

Rectangle {
    width: 120
    height: 80
    fill: "black"
    Item {
        id: lit
        x: 20
        y: 20
        width: 20
        height: 20
        visible: false
        Rectangle {
            anchors.fill: parent
            fill: "white"
        }
    }
    MultiEffect {
        objectName: "effect"
        x: 20
        y: 20
        width: 20
        height: 20
        source: lit
        shadowEnabled: true
        shadowColor: "#00ff00"
        shadowBlur: 0.5
        blurMax: 16
        shadowHorizontalOffset: 20
    }
}
"##;

/// As on the desktop, which draws an effect into a canvas the size of its
/// `itemRect`, nothing is drawn outside it: not without padding, and as
/// far as `paddingRect` reaches with it.
#[test]
fn an_effect_draws_only_inside_its_item_rect() {
    let (engine, root) = load(MOVED);
    let effect = find(&engine, root, "effect");
    let scene = Scene::new(&engine, root, ljos_bare_ui::kinds(), 120, 80).expect("scene");
    scene.frame();
    let panel = Panel::draw(&scene, 120, 80);
    assert_eq!(panel.at(30, 30), 0xffff, "the square");
    assert!(panel.green(50, 30) > 0, "its shadow, padded by blurMax");
    assert_eq!(panel.green(60, 30), 0, "past the padding of 16");

    engine
        .write_by_name(effect, "autoPaddingEnabled", Value::Bool(false))
        .expect("autoPaddingEnabled");
    scene.frame();
    let panel = Panel::draw(&scene, 120, 80);
    assert_eq!(panel.at(30, 30), 0xffff, "the square");
    for x in [40, 45, 50, 55] {
        assert_eq!(panel.green(x, 30), 0, "no shadow outside the effect at {x}");
    }

    engine
        .write_by_name(
            effect,
            "paddingRect",
            Value::Rect(Arc::new(ljos_engine::Rect {
                x: 0.0,
                y: 0.0,
                width: 40.0,
                height: 0.0,
            })),
        )
        .expect("paddingRect");
    scene.frame();
    let panel = Panel::draw(&scene, 120, 80);
    assert!(panel.green(50, 30) > 0, "padded on the right by 40");
    assert_eq!(panel.green(50, 45), 0, "not below");
}

/// SQUARE's effect, hidden, drawn by a second effect that uses it as its
/// source, and that second one by a third: a chain of three, declared
/// last first.
const CHAIN: &str = r##"
import Ljos.Ui

Rectangle {
    width: 120
    height: 80
    fill: "black"
    MultiEffect {
        objectName: "last"
        anchors.fill: parent
        source: middle
    }
    MultiEffect {
        id: middle
        anchors.fill: parent
        source: first
        visible: false
    }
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
        id: first
        anchors.fill: lit
        source: lit
        visible: false
        shadowEnabled: true
        shadowColor: "#00ff00"
        shadowBlur: 0.5
        blurMax: 16
    }
}
"##;

/// An effect drawn by another is brought up to date first, though hidden
/// itself, as a hidden source is: the shown end of a chain draws the
/// square and its glow from the first frame on.
#[test]
fn an_effect_drawn_by_another_is_brought_up_to_date_first_though_hidden() {
    let (engine, root) = load(CHAIN);
    let scene = Scene::new(&engine, root, ljos_bare_ui::kinds(), 120, 80).expect("scene");
    scene.frame();
    let panel = Panel::draw(&scene, 120, 80);
    assert_eq!(panel.at(60, 40), 0xffff, "the square, through two effects");
    assert!(panel.green(71, 40) > 0, "its glow, made by a hidden effect");
    assert!(scene.frame().is_empty(), "then still");

    let last = find(&engine, root, "last");
    engine
        .write_by_name(last, "visible", Value::Bool(false))
        .expect("visible");
    scene.frame();
    let panel = Panel::draw(&scene, 120, 80);
    assert_eq!(panel.at(60, 40), 0, "nothing shows the chain");
}

/// An effect of an effect, `deep` of them, shows what the first is of in
/// the frame that shows it, on its own and in a layer; one that is not live
/// keeps that.
#[test]
fn an_effect_many_effects_deep_shows_what_the_first_is_of() {
    for deep in [1, 2, 4, 6] {
        for layer in [None, Some(true), Some(false)] {
            let case = format!("{deep} deep, in a live layer: {layer:?}");
            let chain: String = (1..=deep)
                .map(|i| {
                    let source = i - 1;
                    format!(
                        "MultiEffect {{ id: e{i}; width: 30; height: 30; visible: false; source: e{source} }}\n"
                    )
                })
                .collect();
            let last = format!("MultiEffect {{ width: 30; height: 30; source: e{deep} }}");
            let shown = match layer {
                None => last,
                Some(live) => format!(
                    r##"
    Item {{
        id: outer
        width: 30; height: 30; visible: false
        layer.enabled: true; layer.live: {live}
        {last}
    }}
    Shape {{
        ShapePath {{
            strokeWidth: -1; fillColor: "blue"; fillItem: outer
            PathRectangle {{ width: 30; height: 30 }}
        }}
    }}"##
                ),
            };
            let (engine, root) = load(&format!(
                r##"
import Ljos.Ui
Rectangle {{
    width: 40; height: 40; fill: "black"
    {shown}
    {chain}
    Rectangle {{
        id: e0; objectName: "first"
        width: 30; height: 30; fill: "#ff0000"; visible: false
        Item {{}}
    }}
}}
"##
            ));
            let scene = Scene::new(&engine, root, ljos_bare_ui::kinds(), 40, 40).expect("scene");
            scene.frame();
            let red = Panel::draw(&scene, 40, 40).rgb(15, 15);
            assert!(red[0] > 240 && red[1] < 16, "{case}: {red:?}");
            assert!(scene.frame().is_empty(), "{case}: then still");

            let first = find(&engine, root, "first");
            engine
                .write_by_name(first, "fill", Value::from("#00ff00"))
                .expect("fill");
            scene.frame();
            let after = Panel::draw(&scene, 40, 40).rgb(15, 15);
            if layer == Some(false) {
                assert_eq!(after, red, "{case}: kept");
            } else {
                assert!(after[1] > 240 && after[0] < 16, "{case}: {after:?}");
            }
            assert!(scene.frame().is_empty(), "{case}: then still");
        }
    }
}

const HIDDEN_INSIDE: &str = r##"
import Ljos.Ui

Rectangle {
    width: 120
    height: 80
    fill: "black"
    MultiEffect {
        anchors.fill: parent
        source: holder
    }
    Item {
        id: holder
        anchors.fill: parent
        visible: false
        Item {
            objectName: "inside"
            anchors.fill: parent
            HIDDEN
            Rectangle {
                id: square
                x: 50
                y: 30
                width: 20
                height: 20
                fill: "white"
            }
            MultiEffect {
                anchors.fill: parent
                source: square
                shadowEnabled: true
                shadowColor: "#00ff00"
                shadowBlur: 0.5
                blurMax: 16
            }
        }
    }
}
"##;

/// An effect under a hidden or see-through item inside another effect's
/// source is not drawn by it, so its shadow is not made, as the source's
/// own renderer leaves it out; shown again, it is.
#[test]
fn an_effect_hidden_inside_a_source_makes_no_shadow() {
    for (hidden, prop, shown) in [
        ("visible: false", "visible", Value::Bool(true)),
        ("opacity: 0", "opacity", Value::Real(1.0)),
    ] {
        let (engine, root) = load(&HIDDEN_INSIDE.replace("HIDDEN", hidden));
        let scene = Scene::new(&engine, root, ljos_bare_ui::kinds(), 120, 80).expect("scene");
        scene.frame();
        assert_eq!(scene.glow_memory().made, 0, "{hidden}");

        let inside = find(&engine, root, "inside");
        engine.write_by_name(inside, prop, shown).expect(prop);
        scene.frame();
        assert_eq!(scene.glow_memory().made, 1, "{hidden}: shown again");
    }
}

/// A glow inside an item whose layer fills a path, the item hidden: the
/// glow is drawn only in the layer's picture.
fn glow_in_a_layer(width: f64) -> String {
    format!(
        r##"
import Ljos.Ui
Rectangle {{
    width: 120; height: 80; fill: "black"
    Item {{
        id: tile
        width: 60; height: 40; visible: false
        layer.enabled: true
        Rectangle {{ id: lit; objectName: "lit"; x: 15; y: 10; width: {width}; height: 20; fill: "#e05030" }}
        MultiEffect {{
            anchors.fill: lit
            source: lit
            shadowEnabled: true; shadowColor: "#40c0f0"; shadowBlur: 0.6
            shadowHorizontalOffset: 0; shadowVerticalOffset: 0; blurMax: 16
        }}
    }}
    Shape {{
        anchors.fill: parent
        ShapePath {{
            strokeWidth: -1; fillColor: "red"; fillItem: tile
            PathRectangle {{ width: 120; height: 80 }}
        }}
    }}
}}
"##
    )
}

#[test]
fn a_glow_in_a_layer_is_brought_up_to_date_before_the_picture_is_taken() {
    let (engine, root) = load(&glow_in_a_layer(30.0));
    let scene = Scene::new(&engine, root, ljos_bare_ui::kinds(), 120, 80).expect("scene");
    scene.frame();
    let first = Panel::draw(&scene, 120, 80);
    assert!(
        first.rgb(48, 20)[2] > 0,
        "the glow is in the picture from the first frame: {:?}",
        first.rgb(48, 20)
    );

    let lit = find(&engine, root, "lit");
    engine
        .write_by_name(lit, "width", Value::Real(20.0))
        .expect("width");
    scene.frame();
    let changed = Panel::draw(&scene, 120, 80);

    // One frame after the change, what a scene that started so draws.
    let (fresh_engine, fresh_root) = load(&glow_in_a_layer(20.0));
    let fresh =
        Scene::new(&fresh_engine, fresh_root, ljos_bare_ui::kinds(), 120, 80).expect("scene");
    fresh.frame();
    let want = Panel::draw(&fresh, 120, 80);
    let apart = changed
        .pixels
        .iter()
        .zip(&want.pixels)
        .filter(|(a, b)| a != b)
        .count();
    assert_eq!(apart, 0, "pixels apart from a fresh scene's");
}

/// An item whose layer fills the panel, with an effect in it of an item
/// filled with another layer's picture: `ink`, darkened.
fn effect_of_a_layer_in_a_layer(ink: &str, live: bool) -> String {
    format!(
        r##"
import Ljos.Ui
Rectangle {{
    width: 60; height: 40; fill: "black"
    Rectangle {{
        id: outer
        width: 60; height: 40; fill: "#3060e0"; visible: false
        layer.enabled: true; layer.live: {live}
        MultiEffect {{ width: 30; height: 40; source: lit; brightness: -0.25 }}
    }}
    Item {{
        id: lit
        width: 30; height: 40; visible: false
        Shape {{
            ShapePath {{
                strokeWidth: -1; fillColor: "red"; fillItem: inner
                PathRectangle {{ width: 30; height: 40 }}
            }}
        }}
    }}
    Rectangle {{
        id: inner; objectName: "inner"
        width: 10; height: 10; fill: "{ink}"; visible: false
        layer.enabled: true
    }}
    Shape {{
        ShapePath {{
            strokeWidth: -1; fillColor: "red"; fillItem: outer
            PathRectangle {{ width: 60; height: 40 }}
        }}
    }}
}}
"##
    )
}

/// An effect between two layers is brought up to date after the inner one
/// and before the outer one, in the one frame each change takes: a layer
/// that is not live has the effect of the picture, and one that is follows
/// it.
#[test]
fn an_effect_between_two_layers_is_made_after_the_one_and_before_the_other() {
    let pixels = |scene: &Scene| Panel::draw(scene, 60, 40).pixels;
    let started = |ink: &str| {
        let (engine, root) = load(&effect_of_a_layer_in_a_layer(ink, true));
        let scene = Scene::new(&engine, root, ljos_bare_ui::kinds(), 60, 40).expect("scene");
        scene.frame();
        scene.frame();
        scene.frame();
        pixels(&scene)
    };
    let (yellow, green) = (started("#f0c020"), started("#30e050"));
    assert_ne!(yellow, green, "the ink shows");
    for live in [true, false] {
        let (engine, root) = load(&effect_of_a_layer_in_a_layer("#f0c020", live));
        let scene = Scene::new(&engine, root, ljos_bare_ui::kinds(), 60, 40).expect("scene");
        scene.frame();
        let panel = Panel::draw(&scene, 60, 40);
        assert!(
            panel.green(15, 20) > 0,
            "live: {live}: not the fill's red, {:?}",
            panel.rgb(15, 20)
        );
        assert!(panel.pixels == yellow, "live: {live}: the first frame");
        assert!(scene.frame().is_empty(), "live: {live}: nothing left to do");

        let inner = find(&engine, root, "inner");
        engine
            .write_by_name(inner, "fill", Value::from("#30e050"))
            .expect("fill");
        scene.frame();
        let want = if live { &green } else { &yellow };
        assert!(pixels(&scene) == *want, "live: {live}: after the change");
        assert!(scene.frame().is_empty(), "live: {live}: nothing left to do");
    }
}

/// A glow inside a hidden mask is in the mask the effect draws by, so its
/// shadow is made though nothing else shows it.
#[test]
fn an_effect_inside_a_mask_is_brought_up_to_date_though_hidden() {
    let (engine, root) = load(
        r##"
import Ljos.Ui
Rectangle {
    width: 120; height: 80; fill: "black"
    Rectangle { id: pic; width: 120; height: 80; fill: "white"; visible: false }
    Item {
        id: mask
        width: 120; height: 80; visible: false
        Rectangle { id: spot; x: 50; y: 30; width: 20; height: 20; fill: "white" }
        MultiEffect {
            anchors.fill: spot; source: spot
            shadowEnabled: true; shadowColor: "#00ff00"; shadowBlur: 0.5; blurMax: 16
        }
    }
    MultiEffect { anchors.fill: parent; source: pic; maskEnabled: true; maskSource: mask }
}
"##,
    );
    let scene = Scene::new(&engine, root, ljos_bare_ui::kinds(), 120, 80).expect("scene");
    scene.frame();
    // The masked effect's picture, and the glow in its mask.
    assert_eq!(scene.glow_memory().made, 2);
    let panel = Panel::draw(&scene, 120, 80);
    assert_eq!(
        panel.at(60, 40),
        0xffff,
        "the spot lets the picture through"
    );
    assert!(panel.green(71, 40) > 0, "and so does the glow around it");
}

fn refusals(engine: &Engine) -> Vec<String> {
    engine
        .take_warnings()
        .into_iter()
        .filter(|w| w.contains("does not fit"))
        .collect()
}

/// An effect whose pictures do not fit what pictures may hold draws its
/// source without the effect, warns once, and is not made again each
/// frame; a larger budget makes it.
#[test]
fn an_effect_past_the_picture_budget_draws_its_source_plainly() {
    let (engine, root) = load(SQUARE);
    let scene = Scene::new(&engine, root, ljos_bare_ui::kinds(), 120, 80).expect("scene");
    // Less than the glow's coverage picture, one byte a pixel.
    scene.set_picture_budget(64);
    scene.frame();
    let panel = Panel::draw(&scene, 120, 80);
    assert_eq!(panel.at(60, 40), 0xffff, "the source, drawn");
    assert_eq!(panel.green(71, 40), 0, "with no glow");
    let warned = refusals(&engine);
    assert_eq!(warned.len(), 1, "{warned:?}");
    assert!(warned[0].contains("MultiEffect"), "{warned:?}");
    let budget = scene.picture_budget().expect("a budget");
    assert!(budget.held() <= 64, "{} held", budget.held());

    assert!(scene.frame().is_empty(), "nothing asked again");
    assert!(refusals(&engine).is_empty(), "and not warned again");

    scene.set_picture_budget(ljos_bare_ui::DEFAULT_PICTURE_BYTES);
    scene.frame();
    let panel = Panel::draw(&scene, 120, 80);
    assert_eq!(panel.at(60, 40), 0xffff);
    assert!(panel.green(71, 40) > 0, "the glow, under the larger budget");
    assert_eq!(budget.refused(), 0);
    assert!(budget.held() > 0);
}

/// An effect that only changes its source's colours holds a picture of
/// what the source paints, which counts as the largest held.
#[test]
fn a_changed_source_counts_as_the_largest_picture() {
    let (engine, root) = load(
        r##"
import Ljos.Ui
Rectangle {
    width: 120; height: 80; fill: "black"
    Item {
        id: lit
        anchors.fill: parent
        visible: false
        Rectangle { x: 50; y: 30; width: 20; height: 20; fill: "white" }
    }
    MultiEffect { anchors.fill: lit; source: lit; brightness: -0.5 }
}
"##,
    );
    let scene = Scene::new(&engine, root, ljos_bare_ui::kinds(), 120, 80).expect("scene");
    scene.frame();
    let memory = scene.glow_memory();
    assert!(memory.pictures > 0);
    assert!(
        memory.largest.0 >= 20 && memory.largest.1 >= 20,
        "{:?}",
        memory.largest
    );
}

/// An effect inside its own source draws the same whether it changes the
/// source's colours or not: its picture of the source leaves the effect
/// itself out, as the copy it draws live does.
#[test]
fn an_effect_inside_its_source_leaves_itself_out_of_its_picture() {
    let (engine, root) = load(
        r##"
import Ljos.Ui
Rectangle {
    width: 120; height: 80; fill: "black"
    Item {
        id: src
        anchors.fill: parent
        Rectangle { x: 50; y: 30; width: 20; height: 20; fill: "white"; opacity: 0.5 }
        MultiEffect { objectName: "effect"; anchors.fill: parent; source: src }
    }
}
"##,
    );
    let scene = Scene::new(&engine, root, ljos_bare_ui::kinds(), 120, 80).expect("scene");
    scene.frame();
    let live = Panel::draw(&scene, 120, 80).rgb(60, 40);

    let effect = find(&engine, root, "effect");
    engine
        .write_by_name(effect, "brightness", Value::Real(0.002))
        .expect("brightness");
    scene.frame();
    let pictured = Panel::draw(&scene, 120, 80).rgb(60, 40);
    let apart = live
        .iter()
        .zip(pictured)
        .map(|(a, b)| a.abs_diff(b))
        .max()
        .unwrap_or(0);
    assert!(apart <= 10, "live {live:?}, pictured {pictured:?}");
}

/// A white square lit by an effect that changes it: darkened, blurred
/// and with a glow, so it is drawn through every buffer the scene keeps.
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
            objectName: "square"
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

/// Under any budget, an effect's pictures, the shadow before the last that
/// it keeps to reuse and the buffers they are made in hold no more than
/// it: each is asked for before it is made. What does not fit is drawn
/// without, and the source is drawn either way.
#[test]
fn under_any_budget_an_effect_and_its_buffers_hold_no_more_than_it() {
    for (name, source, step, to) in [("glow", SQUARE, 96, 4800), ("changed", CHANGED, 512, 25600)] {
        for limit in (0..=to).step_by(step) {
            let (engine, root) = load(source);
            let scene = Scene::new(&engine, root, ljos_bare_ui::kinds(), 120, 80).expect("scene");
            scene.set_picture_budget(limit);
            let budget = scene.picture_budget().expect("a budget");
            let square = find(&engine, root, "square");
            for x in [50.0, 52.0, 54.0] {
                engine
                    .write_by_name(square, "x", Value::Real(x))
                    .expect("x");
                scene.frame();
                let held = budget.held();
                assert!(held <= limit, "{name} under {limit}, at {x}: {held} held");
                let panel = Panel::draw(&scene, 120, 80);
                assert_ne!(
                    panel.at(x as i32 + 10, 40),
                    0,
                    "{name} under {limit}: the source"
                );
            }
        }
    }
}

/// An effect drawn far smaller than its source would blur it across more
/// pixels than there are: it is refused, and the rest of the scene drawn.
#[test]
fn an_effect_shrunk_to_almost_nothing_is_refused_and_the_scene_drawn() {
    for changes in ["", "; brightness: -0.25; blurEnabled: true; blur: 0.5"] {
        let source = SQUARE.replace(
            "anchors.fill: lit\n        source: lit",
            &format!("width: 1e-20; height: 1e-20\n        source: lit{changes}"),
        );
        assert_ne!(source, SQUARE);
        let (engine, root) = load(&source);
        let scene = Scene::new(&engine, root, ljos_bare_ui::kinds(), 120, 80).expect("scene");
        scene.frame();
        let panel = Panel::draw(&scene, 120, 80);
        assert_eq!(
            panel.rgb(1, 1),
            [255, 0, 0],
            "{changes}: the rest of the scene"
        );
        let budget = scene.picture_budget().expect("a budget");
        assert!(budget.held() <= budget.limit());
    }
}

/// A budget lowered below what the scene's buffers keep lets them go.
#[test]
fn a_lower_budget_lets_the_buffers_go() {
    let (engine, root) = load(CHANGED);
    let scene = Scene::new(&engine, root, ljos_bare_ui::kinds(), 120, 80).expect("scene");
    scene.frame();
    let budget = scene.picture_budget().expect("a budget");
    assert!(budget.held() > 0);
    let buffers = scene.glow_memory().buffers;
    scene.set_picture_budget(0);
    scene.frame();
    assert_eq!(budget.held(), 0);
    // The renderer's own tile stays: it draws, as the panel's does.
    assert!(
        scene.glow_memory().buffers < buffers,
        "{:?}",
        scene.glow_memory()
    );
    let panel = Panel::draw(&scene, 120, 80);
    assert_eq!(panel.at(60, 40), 0xffff, "the source, drawn as it is");
    let _ = engine;
}

/// An effect that is not drawn lets its pictures go when the budget
/// changes, and makes them again once it is.
#[test]
fn an_effect_not_drawn_lets_its_pictures_go_when_the_budget_changes() {
    let (engine, root) = load(SQUARE);
    let scene = Scene::new(&engine, root, ljos_bare_ui::kinds(), 120, 80).expect("scene");
    scene.frame();
    assert!(scene.glow_memory().pictures > 0);
    let effect = find(&engine, root, "effect");
    engine
        .write_by_name(effect, "visible", Value::Bool(false))
        .expect("visible");
    scene.frame();
    scene.set_picture_budget(64);
    scene.frame();
    assert_eq!(scene.glow_memory().pictures, 0);
    let budget = scene.picture_budget().expect("a budget");
    assert!(budget.held() <= 64, "{} held", budget.held());

    scene.set_picture_budget(ljos_bare_ui::DEFAULT_PICTURE_BYTES);
    engine
        .write_by_name(effect, "visible", Value::Bool(true))
        .expect("visible");
    scene.frame();
    let panel = Panel::draw(&scene, 120, 80);
    assert!(panel.green(71, 40) > 0, "the glow, made again");
}
