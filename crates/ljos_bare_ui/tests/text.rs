//! Text on a device, from baked glyphs, against the desktop's text engine.
//!
//! A Rust test, not a `features/` scenario: what the device draws goes into
//! a 16-bit buffer no app run on a desktop has. The scenario it stands for:
//! the four labels of a watch face (the numeral, the date, the move ring's
//! percent and the heart rate) are as big as the desktop makes them, stand
//! where it puts them, and their ink covers the same pixels.
//!
//! The desktop here is `ljos_text`, the engine the desktop's `Text` lays out
//! with, and its glyph outlines filled by the same tile renderer at the
//! exact phase asked for. With `LJOS_TEXT_PNG=<file>` the test writes the
//! device's frame there and, beside it, `<file>-crops.png`: each label at 4×,
//! the device above the desktop, and below them the same pixels of
//! `LJOS_TEXT_REFERENCE=<png>` when it names a picture of the face the
//! desktop took.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;

use ljos_bare_ui::Scene;
use ljos_bare_ui::text::{BakedGlyphs, set_glyphs};
use ljos_compiler::{Project, compile_file};
use ljos_engine::{Engine, MapSource, ObjectId, Value};
use ljos_front::QtTypeOracle;
use ljos_glyphs::Coverage;
use ljos_glyphs_bake::{Request, Style, bake};
use ljos_render::kurbo::{Affine, Point, Rect, Size, Vec2};
use ljos_render::{
    AlphaMask, DisplayListBuilder, FillRule, FrameView, GlyphMask, GlyphMasks, GlyphOutlines,
    GlyphRun, PixelRect, PositionedGlyph, RenderTree, Rgb565Target, Rgba, TileRenderer,
};
use ljos_runtime::VirtualClock;
use ljos_text::{LayoutParams, TextEngine, TextLayout, TextStyle};

const SIDE: u16 = 454;

/// The labels of the face, where it puts them: a round face 454 pixels
/// across, its dial's radius 219.
const FACE: &str = r##"
import Ljos.Ui

Rectangle {
    width: 454
    height: 454
    fill: "black"

    Text {
        objectName: "twelve"
        x: 227 - width / 2
        y: 227 - 219 + 34
        text: "12"
        color: "#e6f1ff"
        font.size: 26
        font.weight: Font.DemiBold
        font.features: { "tnum": 1 }
    }

    Rectangle {
        x: 227 + 219 * 0.38
        y: 227 - height / 2
        width: dateText.implicitWidth + 20
        height: 34
        radius: 8
        fill: "#0d1119"
        border.color: "#25314a"
        border.width: 1
        Text {
            id: dateText
            objectName: "date"
            anchors.centerIn: parent
            text: "SAT 19"
            color: "#e6f1ff"
            font.size: 16
            font.weight: Font.DemiBold
            font.letterSpacing: 1
        }
    }

    Item {
        x: 227 - 219 * 0.38 - 70
        y: 227 - 35
        width: 70
        height: 70
        Text {
            objectName: "move"
            anchors.centerIn: parent
            text: "79%"
            color: "#e6f1ff"
            font.size: 15
            font.features: { "tnum": 1 }
        }
    }

    Item {
        x: 227 - width / 2
        y: 227 + 219 * 0.36
        width: 22 + 8 + bpm.implicitWidth
        height: 28
        Text {
            id: bpm
            objectName: "bpm"
            x: 22 + 8
            anchors.verticalCenter: parent.verticalCenter
            text: "66"
            color: "#e6f1ff"
            font.size: 20
            font.weight: Font.DemiBold
            font.features: { "tnum": 1 }
        }
    }
}
"##;

/// Each label: its name, text, pixel size, weight and letter spacing.
const LABELS: [(&str, &str, u32, u16, f32); 4] = [
    ("twelve", "12", 26, 600, 0.0),
    ("date", "SAT 19", 16, 600, 1.0),
    ("move", "79%", 15, 400, 0.0),
    ("bpm", "66", 20, 600, 0.0),
];

/// The glyphs the face reaches, baked as the device's build bakes them:
/// the bundled Liberation Sans, four bits of coverage a pixel.
fn blob() -> &'static [u8] {
    let characters: BTreeSet<char> = LABELS.iter().flat_map(|l| l.1.chars()).collect();
    let styles = LABELS
        .iter()
        .map(|&(_, _, px, weight, _)| Style {
            family: String::new(),
            size_64: px * 64,
            weight,
            italic: false,
        })
        .collect();
    let baked = bake(&Request {
        characters,
        styles,
        coverage: Coverage::A4,
        fonts: Vec::new(),
    })
    .expect("the face's glyphs bake");
    Box::leak(baked.bytes.into_boxed_slice())
}

fn load(blob: &'static [u8]) -> (Engine, ObjectId) {
    let engine = Engine::new();
    ljos_bare_ui::register(&engine);
    engine.set_clock(Rc::new(Arc::new(VirtualClock::new())));
    // Before anything is made, as a device's start-up does.
    set_glyphs(&engine, blob).expect("the bake opens");
    let mut project = Project::new(QtTypeOracle);
    project.add_ljos("Main", FACE);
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

fn real(engine: &Engine, obj: ObjectId, name: &str) -> f64 {
    match engine.read_by_name(obj, name) {
        Value::Real(r) => r,
        Value::Int(i) => f64::from(i),
        other => panic!("{name} is {other:?}"),
    }
}

/// Where `obj` is on the screen: its rectangle in the root's coordinates.
fn placed(engine: &Engine, obj: ObjectId) -> Rect {
    let (mut x, mut y) = (0.0, 0.0);
    let mut at = Some(obj);
    while let Some(o) = at {
        x += real(engine, o, "x");
        y += real(engine, o, "y");
        at = engine.visual_parent(o);
    }
    Rect::from_origin_size(
        (x, y),
        Size::new(real(engine, obj, "width"), real(engine, obj, "height")),
    )
}

/// The desktop's layout of a label, as its `Text` asks for one.
fn desktop(text: &mut TextEngine, label: &(&str, &str, u32, u16, f32)) -> Arc<TextLayout> {
    let &(_, s, px, weight, spacing) = label;
    let style = TextStyle {
        pixel_size: px as f32,
        weight: f32::from(weight),
        letter_spacing: spacing,
        ..TextStyle::default()
    };
    text.layout(s, &style, &LayoutParams::default())
}

/// The desktop's glyphs: each outline filled by T's own rasterizer at the
/// exact phase asked for.
#[derive(Default)]
struct Outlines {
    outlines: GlyphOutlines,
    last: AlphaMask,
}

impl GlyphMasks for Outlines {
    fn mask(
        &mut self,
        run: &GlyphRun,
        glyph: u32,
        size_px: f32,
        phase: [f32; 2],
    ) -> Option<GlyphMask<'_>> {
        let mut one = run.clone();
        one.font_size = size_px;
        one.glyphs = vec![PositionedGlyph {
            id: glyph,
            x: 0.0,
            y: 0.0,
        }];
        let at = Point::new(f64::from(phase[0]), f64::from(phase[1]));
        let path = self.outlines.path(&one, at);
        self.last = AlphaMask::of_path(&path, Affine::IDENTITY, FillRule::NonZero);
        Some(self.last.as_glyph([0, 0]))
    }
}

const TEXT: Rgba = Rgba::from_premul(0xe6 as f32 / 255.0, 0xf1 as f32 / 255.0, 1.0, 1.0);

/// The desktop's frame: each label's lines drawn where the device placed the
/// label, on black.
fn desktop_frame(runs: &[(Rect, Arc<TextLayout>)]) -> Vec<u16> {
    let mut tree = RenderTree::new();
    let root = tree.root();
    let side = f64::from(SIDE);
    tree.set_size(root, Size::new(side, side));
    let mut b = DisplayListBuilder::new();
    for (at, layout) in runs {
        for line in &layout.lines {
            for run in &line.runs {
                b.glyphs(
                    Arc::clone(&run.glyphs),
                    Vec2::new(at.x0, at.y0),
                    TEXT,
                    run.decorations,
                );
            }
        }
    }
    tree.set_content(root, Some(b.finish_arc()));
    let snap = tree.compose(Rect::new(0.0, 0.0, side, side), 1);
    let mut t = TileRenderer::new(Outlines::default());
    t.set_background(Rgba::BLACK);
    let side = u32::from(SIDE);
    let mut pixels = vec![0_u16; (side * side) as usize];
    let mut target =
        Rgb565Target::new(&mut pixels, side as usize, PixelRect::whole(side, side)).unwrap();
    t.render(
        &FrameView::new(&snap, 1.0),
        &[PixelRect::whole(side, side)],
        &mut target,
    );
    pixels
}

/// The device's frame, sent to the panel in bands of 16 lines.
fn device_frame(scene: &Scene, blob: &'static [u8]) -> Vec<u16> {
    let mut renderer = TileRenderer::new(BakedGlyphs::new(blob).expect("the bake opens"));
    assert!(!scene.frame().is_empty(), "the first frame draws");
    let side = usize::from(SIDE);
    let mut pixels = vec![0_u16; side * side];
    for (band, rows) in pixels.chunks_mut(side * 16).enumerate() {
        let top = u16::try_from(band * 16).unwrap();
        let height = u16::try_from(rows.len() / side).unwrap();
        let stats = scene.draw(&mut renderer, top, height, rows).expect("draws");
        assert_eq!(stats.not_drawn(), 0, "band {band}: {stats:?}");
    }
    pixels
}

fn rgb(v: u16) -> [u8; 3] {
    let r = (v >> 11) & 0x1f;
    let g = (v >> 5) & 0x3f;
    let b = v & 0x1f;
    [
        ((r << 3) | (r >> 2)) as u8,
        ((g << 2) | (g >> 4)) as u8,
        ((b << 3) | (b >> 2)) as u8,
    ]
}

/// The pixels of `area` bright enough to be text, not the dark card the
/// date sits on: their bounding box, in whole pixels.
fn ink(area: Rect, at: impl Fn(u32, u32) -> [u8; 3]) -> Option<[u32; 4]> {
    let x0 = area.x0.floor().max(0.0) as u32;
    let y0 = area.y0.floor().max(0.0) as u32;
    let x1 = (area.x1.ceil() as u32).min(u32::from(SIDE));
    let y1 = (area.y1.ceil() as u32).min(u32::from(SIDE));
    let mut found: Option<[u32; 4]> = None;
    for y in y0..y1 {
        for x in x0..x1 {
            if at(x, y)[1] < 64 {
                continue;
            }
            found = Some(found.map_or([x, y, x + 1, y + 1], |[a, b, c, d]| {
                [a.min(x), b.min(y), c.max(x + 1), d.max(y + 1)]
            }));
        }
    }
    found
}

fn of(frame: &[u16]) -> impl Fn(u32, u32) -> [u8; 3] + '_ {
    move |x, y| rgb(frame[(y * u32::from(SIDE) + x) as usize])
}

/// The face's labels are as big as the desktop makes them, stand where it
/// puts them, and their ink covers the same pixels within one.
#[test]
fn the_face_labels_match_the_desktop() {
    let blob = blob();
    let (engine, root) = load(blob);
    let mut text = TextEngine::new();
    let mut runs = Vec::new();
    let mut areas = Vec::new();
    for label in &LABELS {
        let obj = find(&engine, root, label.0);
        let Value::Font(font) = engine.read_by_name(obj, "font") else {
            panic!("{} has a font", label.0);
        };
        assert_eq!(
            font.weight,
            i32::from(label.3),
            "{}: Font.DemiBold and Font.Normal resolve",
            label.0
        );
        let want = desktop(&mut text, label);
        let (w, h) = (
            real(&engine, obj, "implicitWidth"),
            real(&engine, obj, "implicitHeight"),
        );
        let baseline = real(&engine, obj, "baselineOffset");
        eprintln!(
            "{}: implicit {w}×{h} baseline {baseline}, desktop {}×{} baseline {}",
            label.0, want.natural_width, want.implicit_height, want.baseline
        );
        // The bake keeps advances in 1/64 pixel, the desktop in floats.
        assert!(
            (w - want.natural_width).abs() <= 1.0 / 32.0,
            "{}: implicitWidth {w}, the desktop's {}",
            label.0,
            want.natural_width
        );
        assert!(
            (h - want.implicit_height).abs() <= 1.0 / 64.0,
            "{}: implicitHeight {h}, the desktop's {}",
            label.0,
            want.implicit_height
        );
        assert!(
            (baseline - want.baseline).abs() <= 1.0 / 64.0,
            "{}: baselineOffset {baseline}, the desktop's {}",
            label.0,
            want.baseline
        );
        let at = placed(&engine, obj);
        runs.push((at, want));
        areas.push(at);
    }

    let scene = Scene::new(&engine, root, ljos_bare_ui::kinds(), SIDE, SIDE).expect("shows");
    let device = device_frame(&scene, blob);
    let desk = desktop_frame(&runs);
    let reference = std::env::var_os("LJOS_TEXT_REFERENCE").map(|p| read_png(Path::new(&p)));
    if let Some(path) = std::env::var_os("LJOS_TEXT_PNG") {
        let path = PathBuf::from(path);
        let side = u32::from(SIDE);
        let whole: Vec<u8> = device.iter().flat_map(|&v| rgb(v)).collect();
        write_png(&path, side, side, &whole);
        let crops = crops(&areas, &device, &desk, reference.as_ref());
        let mut name = path.file_stem().unwrap().to_os_string();
        name.push("-crops.png");
        write_png(&path.with_file_name(name), crops.0, crops.1, &crops.2);
    }
    for (label, at) in LABELS.iter().zip(&areas) {
        let around = at.inflate(4.0, 4.0);
        let d = ink(around, of(&device)).unwrap_or_else(|| panic!("{} is drawn", label.0));
        let k = ink(around, of(&desk)).unwrap_or_else(|| panic!("{} is drawn", label.0));
        let r = reference
            .as_ref()
            .and_then(|(w, px)| ink(around, |x, y| px[(y * w + x) as usize]));
        eprintln!(
            "{}: at {at:?}, ink on the device {d:?}, the desktop {k:?}, the reference {r:?}",
            label.0
        );
        for side in 0..4 {
            assert!(
                d[side].abs_diff(k[side]) <= 1,
                "{}: ink {d:?} on the device, {k:?} on the desktop",
                label.0
            );
        }
    }
}

/// Each label at 4×, in a column of its own: the device, the desktop, and
/// the reference when there is one.
fn crops(
    areas: &[Rect],
    device: &[u16],
    desk: &[u16],
    reference: Option<&(u32, Vec<[u8; 3]>)>,
) -> (u32, u32, Vec<u8>) {
    const ZOOM: u32 = 4;
    const GAP: u32 = 8;
    let boxes: Vec<[u32; 4]> = areas
        .iter()
        .map(|a| {
            let a = a.inflate(6.0, 6.0);
            [
                a.x0.floor() as u32,
                a.y0.floor() as u32,
                a.width().ceil() as u32,
                a.height().ceil() as u32,
            ]
        })
        .collect();
    let rows = if reference.is_some() { 3 } else { 2 };
    let cell_h = boxes.iter().map(|b| b[3]).max().unwrap() * ZOOM;
    let width = boxes.iter().map(|b| b[2] * ZOOM + GAP).sum::<u32>() + GAP;
    let height = rows * (cell_h + GAP) + GAP;
    let mut out = vec![0x30_u8; (width * height * 3) as usize];
    let mut left = GAP;
    for b in &boxes {
        for row in 0..rows {
            let top = GAP + row * (cell_h + GAP);
            for y in 0..b[3] * ZOOM {
                for x in 0..b[2] * ZOOM {
                    let (sx, sy) = (b[0] + x / ZOOM, b[1] + y / ZOOM);
                    let px = match row {
                        0 => of(device)(sx, sy),
                        1 => of(desk)(sx, sy),
                        _ => {
                            let (w, px) = reference.unwrap();
                            px[(sy * w + sx) as usize]
                        }
                    };
                    let i = (((top + y) * width + left + x) * 3) as usize;
                    out[i..i + 3].copy_from_slice(&px);
                }
            }
        }
        left += b[2] * ZOOM + GAP;
    }
    (width, height, out)
}

fn write_png(path: &Path, width: u32, height: u32, rgb: &[u8]) {
    let file = std::fs::File::create(path).expect("the picture is written");
    let mut enc = png::Encoder::new(std::io::BufWriter::new(file), width, height);
    enc.set_color(png::ColorType::Rgb);
    enc.set_depth(png::BitDepth::Eight);
    enc.write_header()
        .and_then(|mut w| w.write_image_data(rgb))
        .expect("the picture is written");
}

/// A picture of the face, as rows of RGB.
fn read_png(path: &Path) -> (u32, Vec<[u8; 3]>) {
    let file = std::fs::File::open(path).expect("the reference opens");
    let mut dec = png::Decoder::new(std::io::BufReader::new(file));
    dec.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = dec.read_info().expect("the reference is a PNG");
    let mut buf = vec![0; reader.output_buffer_size().expect("it fits")];
    let info = reader.next_frame(&mut buf).expect("the reference reads");
    assert_eq!(
        (info.width, info.height),
        (u32::from(SIDE), u32::from(SIDE)),
        "the reference is the face at its size"
    );
    let channels = info.color_type.samples();
    let px = buf[..info.buffer_size()]
        .chunks(channels)
        .map(|c| match channels {
            1 | 2 => [c[0]; 3],
            _ => [c[0], c[1], c[2]],
        })
        .collect();
    (info.width, px)
}
