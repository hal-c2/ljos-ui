//! Where a program's root sits on a panel of another size than its own.

use std::rc::Rc;
use std::sync::Arc;

use ljos_bare_ui::fit;
use ljos_compiler::{Project, compile_file};
use ljos_engine::{Engine, MapSource, ObjectId};
use ljos_front::QtTypeOracle;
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

/// The root's x, y, width and height on a panel of `size`.
fn placed(root: &str, size: (u16, u16)) -> [f64; 4] {
    let (engine, root) = load(&format!("import Ljos.Ui\n{root}\n"));
    fit(&engine, root, size.0, size.1).expect("a place");
    ["x", "y", "width", "height"].map(|name| engine.read_by_name(root, name).to_number())
}

#[test]
fn a_root_with_no_size_of_its_own_has_the_panels() {
    assert_eq!(placed("Item {}", (320, 240)), [0.0, 0.0, 320.0, 240.0]);
    assert_eq!(
        placed("Item { height: 40 }", (320, 240)),
        [0.0, 100.0, 320.0, 40.0]
    );
}

#[test]
fn a_root_with_its_own_size_sits_in_the_middle_in_whole_pixels() {
    let root = "Item { width: 100; height: 101 }";
    assert_eq!(placed(root, (100, 101)), [0.0, 0.0, 100.0, 101.0]);
    assert_eq!(placed(root, (120, 120)), [10.0, 9.0, 100.0, 101.0]);
    assert_eq!(placed(root, (80, 80)), [-10.0, -10.0, 100.0, 101.0]);
}

#[test]
fn a_root_with_a_place_of_its_own_has_the_panels_all_the_same() {
    let root = "Item { x: 20; y: 5; width: 100; height: 101 }";
    assert_eq!(placed(root, (100, 101)), [0.0, 0.0, 100.0, 101.0]);
    assert_eq!(placed(root, (120, 120)), [10.0, 9.0, 100.0, 101.0]);
    assert_eq!(
        placed("Item { x: 20 }", (320, 240)),
        [0.0, 0.0, 320.0, 240.0]
    );
}

/// A `Behavior` would take the root there from where it was made, and the
/// place would be worked out from the size it left.
#[test]
fn a_root_that_animates_its_size_and_place_has_the_panels_at_once() {
    let animated = |names: &[&str]| {
        names
            .iter()
            .map(|name| format!("Behavior on {name} {{ NumberAnimation {{ duration: 1000 }} }}\n"))
            .collect::<String>()
    };
    let size = animated(&["width", "height"]);
    assert_eq!(
        placed(&format!("Item {{ height: 100\n{size} }}"), (320, 240)),
        [0.0, 70.0, 320.0, 100.0]
    );
    let place = animated(&["x", "y"]);
    assert_eq!(
        placed(
            &format!("Item {{ x: 9; width: 100; height: 100\n{place} }}"),
            (320, 240)
        ),
        [110.0, 70.0, 100.0, 100.0]
    );
}

/// A place that is bound does not follow what it is bound to once the root
/// has its own.
#[test]
fn a_root_whose_place_is_bound_has_the_panels_all_the_same() {
    assert_eq!(
        placed("Item { width: 100; x: height }", (100, 100)),
        [0.0, 0.0, 100.0, 100.0]
    );
    assert_eq!(
        placed("Item { x: y; height: 40 }", (320, 240)),
        [0.0, 100.0, 320.0, 40.0]
    );
}
