//! What the scenarios in `features/controls/` cannot see of the value
//! controls: that the animations of the Basic style stop when there is
//! nothing to show, so an idle window costs nothing.

use ljos_engine::{Engine, ObjectId, Value};
use ljos_quick::{PointerEvent, QuickScene};
use ljos_render::kurbo;
use ljos_runtime::Time;

fn engine() -> Engine {
    let e = Engine::new();
    ljos_quick::register(&e);
    ljos_controls::register(&e);
    e.take_log();
    e
}

/// Compiles `source` as `Main.qml` and creates it.
fn load(e: &Engine, source: &str) -> ObjectId {
    use ljos_compiler::{Project, compile_file};
    let mut project = Project::new(ljos_front::QtTypeOracle);
    project.add("Main", source);
    let c = compile_file(&project, "Main").unwrap_or_else(|d| panic!("{d:?}"));
    assert!(!c.has_errors(), "{:?}", c.diagnostics);
    let mut files = ljos_engine::MapSource::new();
    files.insert("Main", c.file);
    e.set_component_source(files);
    e.create_from_url("Main", None, Vec::new())
        .unwrap_or_else(|err| panic!("Main.qml: {err}"))
}

fn find(e: &Engine, root: ObjectId, name: &str) -> ObjectId {
    ljos_drive::find_below(e, root, name).unwrap_or_else(|| panic!("no object named {name}"))
}

/// A scene of `body` in an item, with its first frame drawn.
fn start(body: &str) -> (Engine, QuickScene, ObjectId) {
    let e = engine();
    let root = load(
        &e,
        &format!(
            "import QtQuick\nimport QtQuick.Controls.Basic\nItem {{\n    \
             width: 400; height: 400\n{body}\n}}\n"
        ),
    );
    let mut s = QuickScene::new(kurbo::Size::new(400.0, 400.0));
    s.set_root(&e, root).unwrap();
    s.frame(&e, Time::ZERO);
    (e, s, root)
}

/// Frames from `from` to `to`, one every 16 ms, as a display would ask
/// for them while something moves.
fn run(s: &mut QuickScene, e: &Engine, from: u64, to: u64) {
    let mut t = from;
    while t <= to {
        s.frame(e, Time::from_millis(t));
        t += 16;
    }
}

/// Nothing moves and nothing will: no animation, no frame, no wake.
#[track_caller]
fn assert_idle(s: &mut QuickScene, e: &Engine, now: u64, when: &str) {
    let out = s.frame(e, Time::from_millis(now));
    assert_eq!(ljos_quick::running_animation_count(e), 0, "{when}");
    assert!(!s.needs_frame(), "a frame {when}");
    assert_eq!(out.next_wake, None, "a wake {when}");
}

fn set(e: &Engine, o: ObjectId, name: &str, v: Value) {
    e.write_by_name(o, name, v).unwrap();
}

#[test]
fn a_busy_indicator_moves_only_while_it_runs_and_is_shown() {
    let (e, mut s, root) = start(r#"BusyIndicator { objectName: "busy" }"#);
    let busy = find(&e, root, "busy");
    run(&mut s, &e, 0, 100);
    assert!(ljos_quick::running_animation_count(&e) > 0, "running");

    // It fades out, then stops.
    set(&e, busy, "running", Value::Bool(false));
    run(&mut s, &e, 116, 600);
    assert_idle(&mut s, &e, 616, "after it stopped running");

    set(&e, busy, "running", Value::Bool(true));
    run(&mut s, &e, 632, 1000);
    assert!(ljos_quick::running_animation_count(&e) > 0, "running again");

    set(&e, busy, "visible", Value::Bool(false));
    run(&mut s, &e, 1016, 1500);
    assert_idle(&mut s, &e, 1516, "while hidden");
}

#[test]
fn an_indeterminate_progress_bar_moves_only_while_it_is_shown() {
    let (e, mut s, root) = start(
        r#"ProgressBar { objectName: "bar"; indeterminate: true }
           ProgressBar { y: 40; value: 0.5 }"#,
    );
    let bar = find(&e, root, "bar");
    run(&mut s, &e, 0, 100);
    assert!(ljos_quick::running_animation_count(&e) > 0, "indeterminate");

    set(&e, bar, "indeterminate", Value::Bool(false));
    run(&mut s, &e, 116, 200);
    assert_idle(&mut s, &e, 216, "with a value");

    set(&e, bar, "indeterminate", Value::Bool(true));
    run(&mut s, &e, 232, 300);
    assert!(
        ljos_quick::running_animation_count(&e) > 0,
        "indeterminate again"
    );

    set(&e, bar, "visible", Value::Bool(false));
    run(&mut s, &e, 316, 400);
    assert_idle(&mut s, &e, 416, "while hidden");
}

#[test]
fn a_delay_button_is_still_once_its_progress_is_full() {
    let (e, mut s, root) = start(r#"DelayButton { objectName: "b"; delay: 200 }"#);
    let b = find(&e, root, "b");
    s.pointer_event(&e, &PointerEvent::press(20.0, 20.0, Time::ZERO));
    run(&mut s, &e, 0, 300);
    assert_eq!(e.read_by_name(b, "progress").to_number(), 1.0);
    assert_idle(&mut s, &e, 316, "while held at full");

    s.pointer_event(
        &e,
        &PointerEvent::release(20.0, 20.0, Time::from_millis(320)),
    );
    assert!(e.read_by_name(b, "checked").to_boolean());
    assert_idle(&mut s, &e, 336, "once checked");
}

#[test]
fn a_delay_buttons_hold_keeps_its_time_when_reduced_motion_comes_on_mid_run() {
    // Beside it a plain animation of the same length, which reduced motion
    // does retime: the hold keeps time, the movement does not.
    let (e, mut s, root) = start(
        r#"DelayButton { objectName: "b"; delay: 1000 }
Item {
    objectName: "moved"; y: 100
    NumberAnimation on x { from: 0; to: 1000; duration: 1000 }
}"#,
    );
    let b = find(&e, root, "b");
    let moved = find(&e, root, "moved");
    s.pointer_event(&e, &PointerEvent::press(20.0, 20.0, Time::ZERO));
    run(&mut s, &e, 0, 304);
    ljos_quick::update_system_prefs(&e, |p| p.reduced_motion = true);
    run(&mut s, &e, 320, 608);

    let progress = e.read_by_name(b, "progress").to_number();
    assert!(
        (progress - 0.6).abs() < 0.05,
        "the hold is {progress} of the way at 600 ms of 1000"
    );
    let x = e.read_by_name(moved, "x").to_number();
    assert!(
        (x - 608.0).abs() > 50.0,
        "the plain animation was not retimed: x is {x} at 608 ms"
    );

    run(&mut s, &e, 624, 1100);
    assert_eq!(e.read_by_name(b, "progress").to_number(), 1.0);
}

#[test]
fn a_page_indicator_is_still_once_its_dots_have_faded() {
    let (e, mut s, root) = start(r#"PageIndicator { objectName: "p"; count: 4 }"#);
    let p = find(&e, root, "p");
    assert_idle(&mut s, &e, 0, "at first");
    set(&e, p, "currentIndex", Value::Int(2));
    run(&mut s, &e, 16, 300);
    assert_idle(&mut s, &e, 316, "after the change");
}

/// Every control by its name in `module`, read from the files the module
/// has, so a control added to it is asked too.
fn control_names(directory: &str) -> Vec<String> {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("qml")
        .join(directory);
    let mut names: Vec<String> = std::fs::read_dir(&dir)
        .unwrap_or_else(|e| panic!("{}: {e}", dir.display()))
        .flatten()
        .filter_map(|f| {
            let name = f.file_name().into_string().ok()?;
            let stem = name.strip_suffix(".qml")?;
            (stem != "Theme").then(|| stem.to_string())
        })
        .collect();
    names.sort();
    names
}

/// What a control needs to have something to tell.
fn filled(name: &str) -> &'static str {
    match name {
        "ComboBox" => r#"model: ["One", "Two"]"#,
        "PageIndicator" => "count: 3",
        "ScrollBar" | "ScrollIndicator" => "size: 0.5",
        "Tumbler" => "model: 3",
        "TextField" | "TextArea" | "SearchField" => r#"text: "words""#,
        _ => "",
    }
}

/// Whether a node of this role holds something besides its name: ARIA's
/// roles with a value, and the fields a person types in.
fn holds_a_value(role: ljos_a11y::accesskit::Role) -> bool {
    use ljos_a11y::accesskit::Role;
    matches!(
        role,
        Role::ComboBox
            | Role::EditableComboBox
            | Role::Meter
            | Role::MultilineTextInput
            | Role::PasswordInput
            | Role::ProgressIndicator
            | Role::ScrollBar
            | Role::SearchInput
            | Role::Slider
            | Role::SpinButton
            | Role::TextInput
    )
}

/// Whether a node of this role is on or off.
fn is_on_or_off(role: ljos_a11y::accesskit::Role) -> bool {
    use ljos_a11y::accesskit::Role;
    matches!(role, Role::CheckBox | Role::RadioButton | Role::Switch)
}

/// hal-c2/ljos-ui#1743: a combo box said its name and not what is chosen,
/// and nothing noticed. A control whose role holds a value and that gives
/// neither a number, words nor a text fails here, the day it is added.
#[test]
fn every_control_that_holds_a_value_tells_it() {
    let mut silent = Vec::new();
    for (module, directory, must_hold) in [
        (
            "QtQuick.Controls.Basic",
            "QtQuick/Controls/Basic",
            &[
                "CheckBox",
                "CheckDelegate",
                "ComboBox",
                "Dial",
                "DoubleSpinBox",
                "PageIndicator",
                "ProgressBar",
                "RadioButton",
                "RadioDelegate",
                "RangeSlider",
                "ScrollBar",
                "ScrollIndicator",
                "SearchField",
                "Slider",
                "SpinBox",
                "Switch",
                "SwitchDelegate",
                "TextArea",
                "TextField",
                "Tumbler",
            ][..],
        ),
        (
            "Ljos.Controls",
            "Ljos/Controls",
            &[
                "CheckBox",
                "ComboBox",
                "ProgressBar",
                "RadioButton",
                "RangeSlider",
                "ScrollBar",
                "SearchField",
                "Slider",
                "SpinBox",
                "Switch",
                "TextArea",
                "TextField",
            ][..],
        ),
    ] {
        let mut told = Vec::new();
        for name in control_names(directory) {
            // It says that something goes on, and nobody knows how far.
            if name == "BusyIndicator" {
                continue;
            }
            // By its own import alone: a name the two modules share is
            // `module`'s here. What cannot be made in an item (a window, a
            // delegate a view gives its data) holds no value of its own.
            let source = format!(
                "import QtQuick\nimport {module}\nItem {{\n    width: 400; height: 400\n    \
                 {name} {{ {} }}\n}}\n",
                filled(&name)
            );
            let e = engine();
            let Some(root) = try_load(&e, &source) else {
                continue;
            };
            let mut s = QuickScene::new(kurbo::Size::new(400.0, 400.0));
            s.set_root(&e, root).unwrap();
            s.set_accessibility_active(&e, true);
            s.frame(&e, Time::ZERO);
            s.accessibility_tree().walk(|_, _, d| {
                let tells = if holds_a_value(d.role) {
                    d.range.is_some() || !d.value_text.is_empty() || d.text.is_some()
                } else if is_on_or_off(d.role) {
                    d.toggled.is_some()
                } else {
                    return;
                };
                if tells {
                    told.push(name.clone());
                } else {
                    silent.push(format!("{module}.{name}: {:?} {:?}", d.role, d.name));
                }
            });
        }
        // Asked at all, and not passed over because it could not be made
        // or was not in the tree.
        for name in must_hold {
            assert!(
                told.iter().any(|t| t == name),
                "{module}.{name} told no value; those that did: {told:?}"
            );
        }
    }
    assert!(silent.is_empty(), "\n{}", silent.join("\n"));
}

/// [`load`], or `None` when the file cannot be made.
fn try_load(e: &Engine, source: &str) -> Option<ObjectId> {
    use ljos_compiler::{Project, compile_file};
    let mut project = Project::new(ljos_front::QtTypeOracle);
    project.add("Main", source);
    let c = compile_file(&project, "Main").ok()?;
    if c.has_errors() {
        return None;
    }
    let mut files = ljos_engine::MapSource::new();
    files.insert("Main", c.file);
    e.set_component_source(files);
    e.create_from_url("Main", None, Vec::new()).ok()
}
