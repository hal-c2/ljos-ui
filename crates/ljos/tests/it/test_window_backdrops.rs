//! A `TestWindow` says what each new picture's backdrops cost a painter
//! that keeps their blurred pictures (#1290): an application asserts that
//! idle time draws no backdrop and that content changing away from the
//! glass blurs nothing again.

use ljos::App;
use ljos::prelude::{Engine, ObjectId, Value};
use ljos::testing::{BackdropFrame, TestWindow};

const MAIN: &str = r#"
import QtQuick
import Ljos.Ui
Rectangle {
    width: 200; height: 200
    property alias under: under.color
    property alias corner: corner.color
    property bool streaming: false
    property int ticks: 0
    Rectangle { id: under; width: 200; height: 120; color: "black" }
    Rectangle { id: corner; x: 180; y: 180; width: 20; height: 20; color: "white" }
    Text { x: 0; y: 150; text: parent.ticks }
    Timer {
        interval: 16; repeat: true; running: parent.streaming
        onTriggered: parent.ticks++
    }
    BackdropEffect { x: 20; y: 20; width: 60; height: 60; radius: 10; blur: 10 }
}
"#;

fn open() -> (Engine, TestWindow, ObjectId) {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("Main.ljos"), MAIN).unwrap();
    let source = ljos::dev::compile(dir.path(), None, ljos::dev::OnError::Fail).unwrap();
    let engine = App::new("backdrops").source(source).build_engine();
    let mut window = TestWindow::new(&engine, 200.0, 200.0);
    let root = engine.create_from_url("Main", None, Vec::new()).unwrap();
    window.show(root).unwrap();
    (engine, window, root)
}

fn total(frames: &[BackdropFrame]) -> BackdropFrame {
    let mut sum = BackdropFrame::default();
    for f in frames {
        sum += *f;
    }
    sum
}

#[test]
fn the_first_picture_blurs_the_glass_and_idle_time_draws_none() {
    let (_engine, mut window, _root) = open();
    let shown = total(&window.backdrop_frames());
    assert_eq!(shown.redrawn, 1, "{shown:?}");
    assert!(shown.blur_passes > 0, "{shown:?}");
    window.advance(1000).unwrap();
    assert_eq!(window.backdrop_frames(), Vec::new());
}

#[test]
fn content_changing_away_from_the_glass_blurs_nothing_again() {
    let (engine, mut window, root) = open();
    window.backdrop_frames();
    engine
        .write_by_name(root, "corner", Value::from("red"))
        .unwrap();
    window.settle().unwrap();
    let away = window.backdrop_frames();
    assert!(!away.is_empty());
    assert!(
        away.iter()
            .all(|f| f.shown == 1 && f.redrawn == 0 && f.blur_passes == 0),
        "{away:?}"
    );
}

#[test]
fn streaming_content_under_no_glass_draws_no_blur() {
    let (engine, mut window, root) = open();
    window.backdrop_frames();
    engine
        .write_by_name(root, "streaming", Value::Bool(true))
        .unwrap();
    window.advance(500).unwrap();
    let streamed = window.backdrop_frames();
    assert!(streamed.len() > 10, "{} pictures", streamed.len());
    assert_eq!(total(&streamed).blur_passes, 0, "{streamed:?}");
}

#[test]
fn a_change_beneath_the_glass_blurs_it_again() {
    let (engine, mut window, root) = open();
    window.backdrop_frames();
    engine
        .write_by_name(root, "under", Value::from("white"))
        .unwrap();
    window.settle().unwrap();
    let beneath = total(&window.backdrop_frames());
    assert_eq!(beneath.redrawn, 1, "{beneath:?}");
    assert!(beneath.blur_passes > 0, "{beneath:?}");
}
