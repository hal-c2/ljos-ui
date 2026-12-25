//! What a native type of the application says of itself to an assistive
//! technology through `ljos::accessible`, with the facade alone.

use ljos::App;
use ljos::accessible::{self, AccessibleDefaults, Role};
use ljos::item;
use ljos::prelude::*;
use ljos::testing::{AccessibleNode, TestWindow};

#[derive(Debug, Default, LjosObject)]
#[ljos(module = "Example", name = "Meter", extends = Item, default = "data")]
pub struct Meter {
    #[ljos(base)]
    pub item: Item,
    #[ljos(notify)]
    pub label: Atom,
    #[ljos(notify)]
    pub value: f64,
}

#[derive(Debug, Default, LjosObject)]
#[ljos(module = "Example", name = "Dial", extends = Meter, default = "data")]
pub struct Dial {
    #[ljos(base)]
    pub meter: Meter,
}

fn label(engine: &Engine, meter: ObjectId) -> String {
    item::prop(engine, meter, Meter::LABEL).to_string()
}

fn value(engine: &Engine, meter: ObjectId) -> String {
    format!("{} of 10", item::prop(engine, meter, Meter::VALUE))
}

const METER: AccessibleDefaults = AccessibleDefaults {
    role: Role::ProgressBar,
    name: label,
    description: value,
};

fn register(engine: &Engine) {
    engine.register_module(ljos::module!("Example" 1.0 => [Meter, Dial]));
    accessible::register_accessible_defaults::<Meter>(engine, METER);
}

/// `types` registered and `main` shown, with an assistive technology
/// listening.
fn open(types: fn(&Engine), main: &str) -> (Engine, TestWindow, ObjectId) {
    let dir = tempfile::tempdir().unwrap();
    let main = format!("import QtQuick\nimport Example\n{main}");
    std::fs::write(dir.path().join("Main.qml"), main).unwrap();
    let engine = App::new("accessible-defaults")
        .register(types)
        .qml_dir(dir.path(), "Main")
        .unwrap()
        .build_engine();
    let mut window = TestWindow::new(&engine, 200.0, 100.0);
    let root = engine.create_from_url("Main", None, Vec::new()).unwrap();
    window.show(root).unwrap();
    window.set_accessibility_active(true).unwrap();
    (engine, window, root)
}

/// The role, the name and the description of the only node there is.
fn told(window: &TestWindow) -> (String, String, String) {
    let tree = window.accessibility_tree();
    let [
        AccessibleNode {
            role,
            name,
            description,
            ..
        },
    ] = &tree.children[..]
    else {
        panic!("one node: {tree:?}");
    };
    (role.clone(), name.clone(), description.clone())
}

fn says(role: &str, name: &str, description: &str) -> (String, String, String) {
    (role.into(), name.into(), description.into())
}

const SPEED: &str = r#"Meter { width: 50; height: 20; label: "Speed"; value: 3 }"#;

#[test]
fn a_type_is_told_with_its_role_name_and_description() {
    let (_, window, _) = open(register, SPEED);
    assert_eq!(told(&window), says("progressindicator", "Speed", "3 of 10"));
}

#[test]
fn a_default_follows_what_it_reads() {
    let (engine, mut window, meter) = open(register, SPEED);
    engine.set(meter, Meter::LABEL, "Heat".into()).unwrap();
    engine.set(meter, Meter::VALUE, 7.0).unwrap();
    window.settle().unwrap();
    assert_eq!(told(&window), says("progressindicator", "Heat", "7 of 10"));
}

#[test]
fn what_the_author_says_is_told_over_the_default() {
    let (engine, mut window, meter) = open(
        register,
        r#"Meter {
            width: 50; height: 20; label: "Speed"; value: 3
            Accessible.role: Accessible.Graphic
            Accessible.name: "How fast"
        }"#,
    );
    assert_eq!(told(&window), says("image", "How fast", "3 of 10"));
    engine.set(meter, Meter::LABEL, "Heat".into()).unwrap();
    window.settle().unwrap();
    assert_eq!(told(&window), says("image", "How fast", "3 of 10"));
}

#[test]
fn a_derived_type_is_told_as_its_base_until_it_has_defaults() {
    let dial = r#"Dial { width: 50; height: 20; label: "Speed"; value: 3 }"#;
    let (_, window, _) = open(register, dial);
    assert_eq!(told(&window), says("progressindicator", "Speed", "3 of 10"));

    fn with_dial(engine: &Engine) {
        register(engine);
        accessible::register_accessible_defaults::<Dial>(
            engine,
            AccessibleDefaults {
                name: |e, dial| format!("{} dial", label(e, dial)),
                ..AccessibleDefaults::new(Role::Dial)
            },
        );
    }
    let (_, window, _) = open(with_dial, dial);
    // A dial's role is a slider's to an assistive technology.
    assert_eq!(told(&window), says("slider", "Speed dial", ""));
}

#[test]
fn a_later_registration_for_a_type_wins() {
    fn twice(engine: &Engine) {
        register(engine);
        accessible::register_accessible_defaults::<Meter>(
            engine,
            AccessibleDefaults::new(Role::Graphic),
        );
    }
    let (_, window, _) = open(twice, SPEED);
    assert_eq!(told(&window), says("image", "", ""));
}
