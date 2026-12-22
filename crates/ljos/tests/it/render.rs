//! Pictures of an application without a window (the `render` feature),
//! taken of what `App` builds — native types included.

use std::time::Duration;

use ljos::prelude::*;
use ljos::testing::TestWindow;

#[derive(Debug, Default, LjosObject)]
#[ljos(module = "Example", name = "Swatch")]
pub struct Swatch {
    #[ljos(notify)]
    pub shade: String,
}

fn register(engine: &Engine) {
    engine.register_module(ljos::module!("Example" 1.0 => [Swatch]));
}

fn application(qml: &str) -> (tempfile::TempDir, ljos::App) {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("Main.qml"), qml).unwrap();
    let app = ljos::App::new("Test")
        .register(register)
        .qml_dir(dir.path(), "Main")
        .unwrap();
    (dir, app)
}

/// The RGBA of the pixel at `(x, y)` of a `width`-wide PNG.
fn pixel(png: &[u8], width: usize, x: usize, y: usize) -> [u8; 4] {
    let image = ljos_render::RgbaImage::from_png(png).unwrap();
    assert_eq!(image.width as usize, width);
    let i = (y * width + x) * 4;
    image.data[i..i + 4].try_into().unwrap()
}

#[test]
fn render_png_draws_what_app_build_made_with_a_native_type() {
    let (_dir, app) = application(
        "import QtQuick\nimport Example\nRectangle {\n  width: 20; height: 10\n  Swatch { id: s; shade: \"red\" }\n  color: s.shade\n}\n",
    );
    let (engine, root) = app.build().unwrap();
    let png = ljos::render::render_png(&engine, root, (40, 30), 0).unwrap();
    assert_eq!(pixel(&png, 40, 5, 5), [255, 0, 0, 255]);
    // An item is drawn on white, as a window with no colour shows it.
    assert_eq!(pixel(&png, 40, 30, 20), [255, 255, 255, 255]);
}

#[test]
fn a_picture_installed_before_the_root_lets_its_timers_run() {
    ljos::render::set_fonts(ljos::render::Fonts::Bundled);
    let (_dir, app) = application(
        "import QtQuick\nRectangle {\n  width: 40; height: 30; color: \"red\"\n  Timer { interval: 50; running: true; onTriggered: parent.color = \"blue\" }\n}\n",
    );
    let picture = ljos::render::Picture::new(40, 30).settle(100);
    let engine = app.build_engine();
    picture.install(&engine);
    let root = engine.create_from_url("Main", None, Vec::new()).unwrap();
    // No time has passed: the timer has not fired.
    let still = ljos::render::Picture::new(40, 30);
    still.install(&engine);
    assert_eq!(
        pixel(&still.png(&engine, root).unwrap(), 40, 0, 0),
        [255, 0, 0, 255]
    );
    picture.install(&engine);
    assert_eq!(
        pixel(&picture.png(&engine, root).unwrap(), 40, 0, 0),
        [0, 0, 255, 255]
    );
}

#[test]
fn a_window_keeps_its_colour_unless_asked_not_to() {
    let qml = "import QtQuick\nWindow {\n  color: \"blue\"\n  Rectangle { width: 20; height: 10; color: \"red\" }\n}\n";
    let (_dir, app) = application(qml);
    let (engine, root) = app.build().unwrap();
    let png = ljos::render::render_png(&engine, root, (40, 30), 0).unwrap();
    assert_eq!(pixel(&png, 40, 5, 5), [255, 0, 0, 255]);
    assert_eq!(pixel(&png, 40, 30, 20), [0, 0, 255, 255]);

    let (_dir, app) = application(qml);
    let (engine, root) = app.build().unwrap();
    let picture = ljos::render::Picture::new(40, 30).without_window_colour();
    picture.install(&engine);
    let png = picture.png(&engine, root).unwrap();
    assert_eq!(pixel(&png, 40, 30, 20)[3], 0);
}

#[test]
fn a_picture_waits_for_the_answers_the_scene_was_promised() {
    let (_dir, app) = application(
        "import QtQuick\nRectangle { objectName: \"root\"; width: 40; height: 30; color: \"red\" }\n",
    );
    let (engine, root) = app.build().unwrap();
    // As a fetch is answered: on the Engine thread, after real time has
    // passed that the virtual clock knows nothing of.
    let reply = Platform::of(&engine).expect();
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(200));
        reply.send(move |e| {
            e.write_by_name(root, "color", Value::from("blue")).unwrap();
        });
    });
    let png = ljos::render::render_png(&engine, root, (40, 30), 0).unwrap();
    assert_eq!(pixel(&png, 40, 5, 5), [0, 0, 255, 255]);
}

/// What plays as a LottieAnimation does: it asks for its next tick after
/// the last one, on whatever clock the engine has.
fn play(engine: &Engine, root: ObjectId, next: Time) {
    const TICK: Duration = Duration::from_millis(16);
    engine.call_at(next, move |e| {
        let ticks = e.read_by_name(root, "ticks").to_number();
        e.write_by_name(root, "ticks", Value::from(ticks + 1.0))
            .unwrap();
        let mut at = next;
        while at + TICK <= e.now() {
            at += TICK;
        }
        play(e, root, at + TICK);
    });
}

const TICKING: &str = "import QtQuick\nRectangle { property int ticks: 0; property int fired: 0; width: 40; height: 30; Timer { interval: 100; repeat: true; running: true; onTriggered: parent.fired++ } }\n";

/// The application of `TICKING` in a window, with something playing.
fn ticking() -> (tempfile::TempDir, Engine, TestWindow, ObjectId) {
    let (dir, app) = application(TICKING);
    let engine = app.build_engine();
    let mut window = TestWindow::new(&engine, 40.0, 30.0);
    let root = engine.create_from_url("Main", None, Vec::new()).unwrap();
    window.show(root).unwrap();
    play(&engine, root, window.now() + Duration::from_millis(16));
    (dir, engine, window, root)
}

/// Runs `test` on a thread of its own and fails when it is not done in a
/// minute: what it tests is that a call returns.
fn in_time(test: fn()) {
    let (done, wait) = std::sync::mpsc::channel();
    let thread = std::thread::spawn(move || {
        test();
        let _ = done.send(());
    });
    match wait.recv_timeout(Duration::from_secs(60)) {
        Err(std::sync::mpsc::RecvTimeoutError::Timeout) => panic!("it never returns"),
        _ => thread.join().unwrap(),
    }
}

#[test]
fn a_window_goes_on_after_a_picture_was_taken_of_its_root() {
    in_time(|| {
        let (_dir, engine, mut window, root) = ticking();
        let before = window.now();
        ljos::render::render_png(&engine, root, (40, 30), 0).unwrap();
        assert_eq!(engine.now(), before);
        window.advance(1000).unwrap();
        assert_eq!(engine.now(), window.now());
        assert_eq!(engine.read_by_name(root, "fired").to_number(), 10.0);
        assert_eq!(engine.read_by_name(root, "ticks").to_number(), 62.0);
    });
}

#[test]
fn the_time_a_picture_lets_pass_is_not_the_windows() {
    in_time(|| {
        let (_dir, engine, mut window, root) = ticking();
        let before = window.now();
        ljos::render::render_png(&engine, root, (40, 30), 250).unwrap();
        assert_eq!(engine.read_by_name(root, "fired").to_number(), 2.0);
        assert_eq!((engine.now(), window.now()), (before, before));
        // The third run was armed for 300 ms after the call.
        window.advance(299).unwrap();
        assert_eq!(engine.read_by_name(root, "fired").to_number(), 2.0);
        window.advance(1).unwrap();
        assert_eq!(engine.read_by_name(root, "fired").to_number(), 3.0);
    });
}

#[test]
fn a_picture_that_cannot_be_taken_gives_the_clock_back_too() {
    in_time(|| {
        let (_dir, engine, mut window, root) = ticking();
        let before = window.now();
        // Not an item: refused before anything is drawn.
        let timer = engine
            .create_by_name("QtQml", "Timer", None)
            .expect("a Timer");
        assert!(ljos::render::render_png(&engine, timer, (40, 30), 0).is_err());
        assert_eq!(engine.now(), before);
        window.advance(500).unwrap();
        assert_eq!(engine.now(), window.now());
        assert_eq!(engine.read_by_name(root, "fired").to_number(), 5.0);
    });
}

/// An engine left on a picture's clock, which stands still, while the
/// window's moves: what plays asks for its next tick at a time past, and
/// letting time pass ends all the same.
#[test]
fn time_passes_in_a_window_whose_engine_is_on_another_clock() {
    in_time(|| {
        let (_dir, engine, mut window, root) = ticking();
        ljos::render::Picture::new(40, 30).install(&engine);
        play_at_rest(&engine, root, window.now() + Duration::from_millis(16));
        // It may not come to rest, and says so; it returns.
        let _ = window.advance(1000);
    });
}

/// As a LottieAnimation asks when its clock has not moved: again for the
/// tick it has just had.
fn play_at_rest(engine: &Engine, root: ObjectId, at: Time) {
    engine.call_at(at, move |e| {
        let _ = e.read_by_name(root, "ticks");
        play_at_rest(e, root, at);
    });
}
