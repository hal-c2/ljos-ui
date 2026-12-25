//! A `Rectangle`'s `gradient` on a device: painted from its first stop to
//! its last over the whole rectangle, down or across, as the desktop
//! paints it, and refused with Qt's warnings when it is no gradient.

use std::rc::Rc;
use std::sync::Arc;

use ljos_bare_ui::Scene;
use ljos_compiler::{Project, compile_file};
use ljos_engine::{Engine, MapSource, ObjectId, Value};
use ljos_front::QtTypeOracle;
use ljos_render::{NoGlyphs, TileRenderer};
use ljos_runtime::VirtualClock;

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

/// The pixels of `root` drawn at `w` by `h`, as RGB.
fn drawn(engine: &Engine, root: ObjectId, w: u16, h: u16) -> impl Fn(usize, usize) -> [u8; 3] {
    let scene = Scene::new(engine, root, ljos_bare_ui::kinds(), w, h).expect("scene");
    scene.frame();
    let mut renderer = TileRenderer::new(NoGlyphs);
    let mut pixels = vec![0u16; usize::from(w) * usize::from(h)];
    let mut y = 0;
    for chunk in pixels.chunks_mut(usize::from(w) * 16) {
        let lines = (chunk.len() / usize::from(w)) as u16;
        scene.draw(&mut renderer, y, lines, chunk).expect("draws");
        y += lines;
    }
    move |x, y| {
        let px = pixels[y * usize::from(w) + x];
        let (r, g, b) = ((px >> 11) & 0x1f, (px >> 5) & 0x3f, px & 0x1f);
        [
            ((r << 3) | (r >> 2)) as u8,
            ((g << 2) | (g >> 4)) as u8,
            ((b << 3) | (b >> 2)) as u8,
        ]
    }
}

fn graded(orientation: &str, stops: &str) -> String {
    format!(
        r##"
import Ljos.Ui
Rectangle {{
    width: 64; height: 64; fill: "green"
    gradient: Gradient {{
        orientation: Gradient.{orientation}
        {stops}
    }}
}}
"##
    )
}

const RED_TO_BLUE: &str = r#"GradientStop { position: 0; color: "red" }
        GradientStop { position: 1; color: "blue" }"#;

#[track_caller]
fn red_then_blue(first: [u8; 3], last: [u8; 3], mid: [u8; 3]) {
    assert!(first[0] > 240 && first[2] < 16, "red first: {first:?}");
    assert!(last[2] > 240 && last[0] < 16, "blue last: {last:?}");
    assert!(
        mid[0].abs_diff(mid[2]) < 24 && mid[0] > 100,
        "half of each between: {mid:?}"
    );
}

#[test]
fn a_gradient_is_painted_from_the_top_down() {
    let (engine, root) = load("Main.ljos", &graded("Vertical", RED_TO_BLUE));
    let at = drawn(&engine, root, 64, 64);
    red_then_blue(at(10, 0), at(10, 63), at(10, 32));
    assert_eq!(at(0, 20), at(63, 20), "the same all across");
}

#[test]
fn a_horizontal_gradient_is_painted_from_the_left_across() {
    let (engine, root) = load("Main.ljos", &graded("Horizontal", RED_TO_BLUE));
    let at = drawn(&engine, root, 64, 64);
    red_then_blue(at(0, 10), at(63, 10), at(32, 10));
    assert_eq!(at(20, 0), at(20, 63), "the same all down");
}

#[test]
fn stops_off_the_rectangle_keep_their_colours_beyond_them() {
    let (engine, root) = load(
        "Main.ljos",
        &graded(
            "Vertical",
            r#"GradientStop { position: 0.5; color: "red" }
        GradientStop { position: 1.5; color: "blue" }"#,
        ),
    );
    let at = drawn(&engine, root, 64, 64);
    // Red down to the first stop, and half way to blue at the bottom.
    let top = at(10, 10);
    assert!(
        top[0] > 240 && top[2] < 16,
        "red above the first stop: {top:?}"
    );
    let bottom = at(10, 63);
    assert!(
        bottom[0].abs_diff(bottom[2]) < 24 && bottom[0] > 100,
        "half way at the bottom: {bottom:?}"
    );
}

#[test]
fn one_stop_paints_its_colour_and_none_paints_the_fill() {
    let (engine, root) = load(
        "Main.ljos",
        &graded(
            "Vertical",
            r#"GradientStop { position: 0.3; color: "blue" }"#,
        ),
    );
    let at = drawn(&engine, root, 64, 64);
    assert_eq!(at(10, 0), [0, 0, 255], "the one stop's colour");
    assert_eq!(at(10, 63), [0, 0, 255]);

    let (engine, root) = load("Main.ljos", &graded("Vertical", ""));
    let at = drawn(&engine, root, 64, 64);
    let green = at(10, 10);
    assert!(
        green[1] > 120 && green[0] < 8 && green[2] < 8,
        "the fill: {green:?}"
    );
}

fn warnings(engine: &Engine) -> Vec<String> {
    engine
        .take_log()
        .into_iter()
        .map(|entry| entry.message.to_string())
        .filter(|m| m.contains("gradient"))
        .collect()
}

#[test]
fn what_is_no_gradient_is_refused_with_qts_warning_and_reads_undefined() {
    let (engine, root) = load(
        "Main.qml",
        r#"
import QtQuick
Rectangle {
    width: 64; height: 64; color: "green"
    gradient: "NoSuchPreset"
}
"#,
    );
    assert_eq!(
        warnings(&engine),
        ["QML Rectangle: No such gradient preset 'NoSuchPreset'"]
    );
    assert!(matches!(
        engine.read_by_name(root, "gradient"),
        Value::Undefined
    ));
    let at = drawn(&engine, root, 64, 64);
    let green = at(10, 10);
    assert!(green[1] > 120 && green[0] < 8, "the fill: {green:?}");

    // Written later, a number is a preset's too, and a whole one.
    engine
        .write_by_name(root, "gradient", Value::Real(3.7))
        .expect("gradient");
    assert_eq!(
        warnings(&engine),
        ["QML Rectangle: No such gradient preset '3'"]
    );
    assert!(matches!(
        engine.read_by_name(root, "gradient"),
        Value::Undefined
    ));

    // An object that is no Gradient.
    engine
        .write_by_name(root, "gradient", Value::Object(root))
        .expect("gradient");
    let told = warnings(&engine);
    assert!(
        told.len() == 1 && told[0].ends_with("to gradient property"),
        "{told:?}"
    );

    // Nothing is no refusal.
    engine
        .write_by_name(root, "gradient", Value::Null)
        .expect("gradient");
    assert!(warnings(&engine).is_empty());
    assert!(matches!(engine.read_by_name(root, "gradient"), Value::Null));
}

#[test]
fn a_gradient_turned_the_other_way_says_it_was_updated() {
    let (engine, root) = load("Main.ljos", &graded("Vertical", RED_TO_BLUE));
    let gradient = engine
        .read_by_name(root, "gradient")
        .as_object()
        .expect("a gradient");
    let told = Rc::new(std::cell::Cell::new(0));
    let count = told.clone();
    engine
        .connect_by_name(gradient, "updated", move |_, _| count.set(count.get() + 1))
        .expect("updated");
    engine
        .write_by_name(gradient, "orientation", Value::Real(1.0))
        .expect("orientation");
    assert_eq!(told.get(), 1, "a new orientation paints something else");
}

/// A device's pixels are the logical ones, so a border is a whole number of
/// them wide unless `pixelAligned` is off, and turning that off draws the
/// default border on a rectangle that was given none.
#[test]
fn a_border_is_a_whole_number_of_pixels_wide_unless_told_otherwise() {
    let border = |lines: &str| {
        let main = format!(
            "import Ljos.Ui\nRectangle {{ width: 16; height: 16; fill: \"white\"; {lines} }}"
        );
        let (engine, root) = load("Main.ljos", &main);
        let at = drawn(&engine, root, 16, 16);
        // How much of each of the first three pixels the border covers.
        [0, 1, 2].map(|x| match at(x, 8)[1] {
            255 => "none",
            0 => "all",
            _ => "some",
        })
    };
    assert_eq!(border(""), ["none"; 3]);
    assert_eq!(border("border.width: 0.4"), ["none"; 3]);
    assert_eq!(border("border.width: 1.4"), ["all", "none", "none"]);
    assert_eq!(border("border.width: 1.5"), ["all", "all", "none"]);
    assert_eq!(
        border("border.width: 1.4; border.pixelAligned: false; antialiasing: true"),
        ["all", "some", "none"]
    );
    assert_eq!(border("border.pixelAligned: true"), ["none"; 3]);
    assert_eq!(
        border("border.pixelAligned: false"),
        ["all", "none", "none"]
    );
}
