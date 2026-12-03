//! The shell's `dev` feature: a project on disk is shown in a window, a
//! save is applied to it with its state kept, a mistake is shown in the
//! overlay while the application runs on, and a watched window that
//! nobody edits runs nothing.
//!
//! The tests wait for the watcher as the window does: asleep until egui
//! is asked for a repaint.
#![cfg(feature = "dev")]

use std::{
    fs,
    path::PathBuf,
    sync::{Arc, mpsc},
    time::Duration,
};

use egui::{Vec2, ViewportId};
use egui_kittest::{Harness, kittest::Queryable as _};
use ljos_engine::{Engine, ObjectId, Value};
use ljos_runtime::SystemClock;
use ljos_shell::{ShellApp, ShellConfig};

/// Long enough for a debug build on a loaded machine; a wake ends the
/// wait at once.
const PATIENCE: Duration = Duration::from_secs(30);

struct Window {
    // Dropped first: the watcher's thread ends before the directory goes.
    h: Harness<'static, ShellApp<()>>,
    woke: mpsc::Receiver<()>,
    dir: PathBuf,
    _tmp: tempfile::TempDir,
}

fn window(main: &str) -> Window {
    window_with(main, |setup, entry| setup.watch(entry))
}

/// As [`window`], the root made by `watch`.
fn window_with(
    main: &str,
    watch: impl FnOnce(
        &mut ljos_shell::Setup<'_, ()>,
        &std::path::Path,
    ) -> Result<ObjectId, ljos_shell::SetupError>
    + 'static,
) -> Window {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().canonicalize().unwrap();
    fs::write(dir.join("Main.qml"), main).unwrap();
    let (tx, woke) = mpsc::channel();
    let entry = dir.join("Main.qml");
    let h = Harness::builder()
        .with_size(Vec2::new(320.0, 200.0))
        .with_max_steps(8)
        .build_eframe(move |cc| {
            // What a real window's event loop sleeps on.
            cc.egui_ctx.set_request_repaint_callback(move |_| {
                let _ = tx.send(());
            });
            ShellApp::new(
                &cc.egui_ctx,
                &ShellConfig::default(),
                Arc::new(SystemClock::new()),
                |setup| watch(setup, &entry),
            )
            .unwrap()
        });
    let mut w = Window {
        h,
        woke,
        dir,
        _tmp: tmp,
    };
    w.h.run();
    w
}

impl Window {
    fn save(&self, text: &str) {
        fs::write(self.dir.join("Main.qml"), text).unwrap();
    }

    /// Runs frames as a window does, one batch per wake, until `done`.
    fn until(&mut self, done: impl Fn(&ShellApp<()>) -> bool) {
        while !done(self.h.state()) {
            self.woke
                .recv_timeout(PATIENCE)
                .expect("the watcher woke the window");
            self.h.run();
        }
    }

    fn engine(&self) -> &Engine {
        self.h.state().engine()
    }

    fn root(&self) -> ObjectId {
        self.h
            .state()
            .view()
            .scene()
            .root()
            .expect("a root is shown")
    }

    fn find(&self, name: &str) -> Option<ObjectId> {
        fn below(e: &Engine, obj: ObjectId, name: &str) -> Option<ObjectId> {
            if e.read_by_name(obj, "objectName").to_js_string().as_ref() == name {
                return Some(obj);
            }
            e.children(obj).into_iter().find_map(|c| below(e, c, name))
        }
        below(self.engine(), self.root(), name)
    }

    fn num(&self, name: &str, property: &str) -> f64 {
        let obj = self
            .find(name)
            .unwrap_or_else(|| panic!("no object named {name}"));
        self.engine().read_by_name(obj, property).to_number()
    }

    fn repaint_delay(&self) -> Duration {
        self.h.output().viewport_output[&ViewportId::ROOT].repaint_delay
    }
}

const MAIN: &str = r#"import QtQuick
Item {
  objectName: "root"
  property int taps: 0
  Rectangle { objectName: "box"; width: 10; height: 10; color: "green" }
}
"#;

const BROKEN: &str = r#"import QtQuick
Item {
  objectName: "root"
  property int taps: 0
  Rectangle { objectName: "box"; width: 10 +; height: 10 }
}
"#;

#[test]
fn a_save_is_applied_to_the_window_with_its_state_kept() {
    let mut w = window(MAIN);
    assert_eq!(w.h.state().reloads(), Some(0));
    let root = w.root();
    w.engine()
        .write_by_name(root, "taps", Value::Int(3))
        .unwrap();

    // A signal more on the root: a new root is made and shown.
    w.save(
        &MAIN
            .replacen("{\n", "{\n  signal remade\n", 1)
            .replace("width: 10;", "width: 5 * 10;"),
    );
    w.until(|app| app.reloads() == Some(1));

    assert_eq!(w.num("box", "width"), 50.0);
    assert_eq!(w.num("root", "taps"), 3.0);
    assert_ne!(w.root(), root, "the new root is what is shown");
    assert!(!w.engine().is_alive(root));
    // The new root fills the window as the old one did.
    assert_eq!(w.num("root", "width"), 320.0);
    assert_eq!(w.num("root", "height"), 200.0);
    assert!(w.h.state().reload_overlay().is_none());
}

#[test]
fn a_mistake_is_shown_while_the_application_runs_on() {
    let mut w = window(MAIN);
    assert!(w.h.query_by_label("Reload failed").is_none());

    w.save(BROKEN);
    w.until(|app| app.reload_overlay().is_some());
    let overlay = w.h.state().reload_overlay().unwrap();
    assert!(
        overlay.location.starts_with("Main.qml:5"),
        "{}",
        overlay.location
    );
    // On screen, where the file and line are; the application under it
    // is as it was.
    assert!(w.h.query_by_label("Reload failed").is_some());
    assert!(w.h.query_by_label(&overlay.location).is_some());
    assert_eq!(w.num("box", "width"), 10.0);
    assert_eq!(w.h.state().reloads(), Some(0));
    // The overlay is text, not an animation.
    w.h.run();
    assert_eq!(w.repaint_delay(), Duration::MAX);

    w.save(&MAIN.replace("width: 10;", "width: 60;"));
    w.until(|app| app.reloads() == Some(1));
    assert!(w.h.state().reload_overlay().is_none());
    w.h.run();
    assert!(w.h.query_by_label("Reload failed").is_none());
    assert_eq!(w.num("box", "width"), 60.0);
}

#[test]
fn a_project_that_does_not_compile_opens_with_the_overlay() {
    let mut w = window(BROKEN);
    assert!(w.h.query_by_label("Reload failed").is_some());
    assert!(w.find("box").is_none());
    let empty = w.root();

    w.save(MAIN);
    w.until(|app| app.reloads() == Some(1));
    w.h.run();
    assert!(w.h.query_by_label("Reload failed").is_none());
    assert_eq!(w.num("box", "width"), 10.0);
    assert_eq!(w.num("root", "width"), 320.0);
    assert_eq!(w.num("root", "height"), 200.0);
    assert!(!w.engine().is_alive(empty), "the empty root is gone");
}

#[test]
fn a_watched_window_that_nobody_edits_runs_nothing() {
    let mut w = window(MAIN);
    w.h.run();
    let frames = w.h.state().view().stats().frames;
    while w.woke.try_recv().is_ok() {}
    for _ in 0..200 {
        w.h.step();
        assert_eq!(w.repaint_delay(), Duration::MAX);
    }
    assert_eq!(w.h.state().view().stats().frames, frames);
    // Nor does the watcher ask for a frame.
    assert!(w.woke.recv_timeout(Duration::from_millis(500)).is_err());
}

#[test]
fn a_window_that_is_not_watched_has_no_reloads() {
    let h: Harness<'static, ShellApp<()>> = Harness::builder().build_eframe(|cc| {
        ShellApp::new(
            &cc.egui_ctx,
            &ShellConfig::default(),
            Arc::new(SystemClock::new()),
            |setup| {
                let e = setup.engine();
                let root = e
                    .create_native(ljos_quick::Item::default(), None)
                    .map_err(|e| e.to_string())?;
                e.complete(root).map_err(|e| e.to_string())?;
                Ok(root)
            },
        )
        .unwrap()
    });
    assert_eq!(h.state().reloads(), None);
    assert!(h.state().reload_overlay().is_none());
}

/// A type the program registers, which no table of Qt's types has.
#[derive(Debug, Default, ljos::prelude::LjosObject)]
#[ljos(module = "Example", name = "Stepper")]
pub struct Stepper {
    #[ljos(notify)]
    pub step: i32,
}

#[test]
fn a_type_the_program_registers_is_known_to_the_watched_files() {
    const OWN: &str = r#"import QtQuick
import Example
Item {
  objectName: "root"
  property int taps: 0
  Stepper { id: stepper; step: 2 }
  Rectangle { objectName: "box"; width: 10 * stepper.step; height: 10 }
}
"#;
    let mut w = window_with(OWN, |setup, entry| {
        setup
            .engine()
            .register_module(ljos::module!("Example" 1.0 => [Stepper]));
        let oracle = ljos::dev::EngineOracle::from_engine(setup.engine());
        setup.watch_with(entry, None, Vec::new(), oracle)
    });
    assert!(w.h.state().reload_overlay().is_none());
    assert_eq!(w.num("box", "width"), 20.0);

    w.save(&OWN.replace("step: 2", "step: 3"));
    w.until(|app| app.reloads() == Some(1));
    assert!(w.h.state().reload_overlay().is_none());
    assert_eq!(w.num("box", "width"), 30.0);
}

/// The issue's application: QML in `user/`, `lib/` and `app/`, told to
/// the setup once, as `ljos::App::qml_dirs` tells it, and watched without
/// the setup closure naming them again.
#[test]
fn the_directories_the_application_gave_are_all_watched() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().canonicalize().unwrap();
    let files = [
        (
            "app/Main.qml",
            "import QtQuick\nimport Lib\nItem { objectName: \"main\"; Badge { objectName: \"box\" } }\n",
        ),
        ("lib/Lib/qmldir", "module Lib\nBadge 1.0 Badge.qml\n"),
        (
            "lib/Lib/Badge.qml",
            "import QtQuick\nRectangle { width: 10; height: 10 }\n",
        ),
    ];
    for root in ["user", "lib", "app"] {
        fs::create_dir_all(dir.join(root)).unwrap();
    }
    for (name, text) in files {
        fs::create_dir_all(dir.join(name).parent().unwrap()).unwrap();
        fs::write(dir.join(name), text).unwrap();
    }
    let (tx, woke) = mpsc::channel();
    let roots = ["user", "lib", "app"].map(|r| dir.join(r));
    let h = Harness::builder()
        .with_size(Vec2::new(320.0, 200.0))
        .with_max_steps(8)
        .build_eframe(move |cc| {
            cc.egui_ctx.set_request_repaint_callback(move |_| {
                let _ = tx.send(());
            });
            ShellApp::new(
                &cc.egui_ctx,
                &ShellConfig::default(),
                Arc::new(SystemClock::new()),
                move |setup| {
                    setup.set_qml_dirs(roots);
                    setup.watch_qml_dirs(&["override", "Main"])
                },
            )
            .unwrap()
        });
    let mut w = Window {
        h,
        woke,
        dir,
        _tmp: tmp,
    };
    w.h.run();
    assert!(w.h.state().reload_overlay().is_none());
    assert_eq!(w.num("box", "width"), 10.0);

    fs::write(
        w.dir.join("lib/Lib/Badge.qml"),
        "import QtQuick\nRectangle { width: 30; height: 10 }\n",
    )
    .unwrap();
    w.until(|app| app.reloads() == Some(1));
    assert_eq!(w.num("box", "width"), 30.0);

    fs::write(
        w.dir.join("user/override.qml"),
        "import QtQuick\nItem { objectName: \"override\" }\n",
    )
    .unwrap();
    w.until(|app| app.reloads() == Some(2));
    assert!(w.find("override").is_some());
    assert!(w.find("main").is_none());
}

#[test]
fn watching_the_application_s_directories_needs_some() {
    let h: Harness<'static, ShellApp<()>> = Harness::builder().build_eframe(|cc| {
        let made = ShellApp::<()>::new(
            &cc.egui_ctx,
            &ShellConfig::default(),
            Arc::new(SystemClock::new()),
            |setup| setup.watch_qml_dirs(&["Main"]),
        );
        let Err(e) = made else {
            panic!("a watch over no directories was made");
        };
        assert!(e.to_string().contains("no QML directories"), "{e}");
        ShellApp::new(
            &cc.egui_ctx,
            &ShellConfig::default(),
            Arc::new(SystemClock::new()),
            |setup| {
                let e = setup.engine();
                let root = e
                    .create_native(ljos_quick::Item::default(), None)
                    .map_err(|e| e.to_string())?;
                e.complete(root).map_err(|e| e.to_string())?;
                Ok(root)
            },
        )
        .unwrap()
    });
    assert_eq!(h.state().reloads(), None);
}
