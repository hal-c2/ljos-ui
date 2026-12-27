//! What the scenarios in `features/controls/` cannot see of popups.

use std::rc::Rc;
use std::sync::Arc;

use ljos_engine::{Engine, LjosType, MetaRef, ObjectId, Value};
use ljos_quick::{Item, PointerEvent, QuickScene};
use ljos_render::kurbo;
use ljos_runtime::{Clock, Time, VirtualClock};

fn engine() -> Engine {
    let e = Engine::new();
    ljos_quick::register(&e);
    ljos_controls::register(&e);
    // What a test then finds in the log is what its own steps said, not
    // what registering every type of the module did.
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

fn scene(e: &Engine, root: ObjectId) -> QuickScene {
    let mut s = QuickScene::new(kurbo::Size::new(400.0, 400.0));
    s.set_root(e, root).unwrap();
    s
}

/// Frames until the scene asks for no more, and returns its next wake.
fn settle(s: &mut QuickScene, e: &Engine, now: Time) -> Option<Time> {
    ljos_drive::settle_at(e, s, now).unwrap()
}

fn text(e: &Engine, o: ObjectId, name: &str) -> String {
    e.read_by_name(o, name).to_js_string().to_string()
}

fn flag(e: &Engine, o: ObjectId, name: &str) -> bool {
    e.read_by_name(o, name).to_boolean()
}

fn click(s: &mut QuickScene, e: &Engine, x: f64, y: f64) {
    ljos_drive::click_at(e, s, Time::ZERO, kurbo::Point::new(x, y)).unwrap();
}

/// Nothing is waiting: no frame, no wake and no timer.
fn assert_idle(s: &mut QuickScene, e: &Engine, when: &str) {
    assert_eq!(settle(s, e, Time::ZERO), None, "a wake {when}");
    assert!(!s.needs_frame(), "a frame {when}");
    assert_eq!(e.next_timer_deadline(), None, "a timer {when}");
}

const POPUPS: &str = r#"
import QtQuick
import QtQuick.Controls.Basic
Item {
    id: root
    width: 400; height: 400
    Item { objectName: "before"; focus: true; width: 10; height: 10 }
    Popup { objectName: "plain"; width: 50; height: 50 }
    Dialog {
        objectName: "dialog"; title: "Sure?"; modal: true; focus: true
        standardButtons: Dialog.Ok | Dialog.Cancel
    }
    Menu {
        objectName: "menu"
        MenuItem { text: "One" }
        Menu { title: "More"; MenuItem { text: "Deep" } }
    }
    ComboBox { objectName: "combo"; y: 300; model: ["One", "Two"] }
}
"#;

#[test]
fn a_popup_that_is_open_or_closed_schedules_nothing() {
    let e = engine();
    let root = load(&e, POPUPS);
    let mut s = scene(&e, root);
    assert_idle(&mut s, &e, "before anything is open");
    for name in ["plain", "dialog", "menu"] {
        let p = find(&e, root, name);
        e.invoke_by_name(p, "open", &[]).unwrap();
        assert!(flag(&e, p, "opened"), "{name}");
        assert_idle(&mut s, &e, &format!("with {name} open"));
        e.invoke_by_name(p, "close", &[]).unwrap();
        assert_idle(&mut s, &e, &format!("with {name} closed again"));
    }
    click(&mut s, &e, 20.0, 320.0);
    let combo = find(&e, root, "combo");
    assert!(flag(&e, combo, "down"));
    assert_idle(&mut s, &e, "with the combo box open");
    assert_eq!(format!("{:?}", e.take_log()), "[]", "a warning");
}

#[test]
fn a_tool_tip_holds_a_timer_only_while_it_waits() {
    let clock = Arc::new(VirtualClock::new());
    let e = engine();
    e.set_clock(Rc::new(clock.clone()));
    let root = load(
        &e,
        r#"
import QtQuick
import QtQuick.Controls.Basic
Item {
    width: 400; height: 400
    ToolTip { objectName: "tip"; text: "Hint"; delay: 500; timeout: 1000 }
}
"#,
    );
    let mut s = scene(&e, root);
    let tip = find(&e, root, "tip");
    assert_idle(&mut s, &e, "before the tip is asked for");

    // A timer is due within its own coarseness of what was asked.
    let due = |ms: u64| {
        let at = e.next_timer_deadline().expect("a timer");
        let range = Time::from_millis(ms)..Time::from_millis(ms + 20);
        assert!(range.contains(&at), "{at:?} is not {ms} ms");
        at
    };
    e.invoke_by_name(tip, "open", &[]).unwrap();
    let shows = due(500);
    assert!(!flag(&e, tip, "opened"));

    clock.set(shows);
    e.advance_timers(clock.now());
    settle(&mut s, &e, clock.now());
    assert!(flag(&e, tip, "opened"));
    let hides = due(1500);

    clock.set(hides);
    e.advance_timers(clock.now());
    settle(&mut s, &e, clock.now());
    assert!(!flag(&e, tip, "visible"));
    assert_eq!(e.next_timer_deadline(), None);
}

/// What a popup is about to do when `visible` is written is no dependency
/// of the effect that wrote it: closed from elsewhere, the popup stays
/// closed rather than running that effect, and being opened, again. Only
/// a popup with a transition has its writes of `visible` intercepted. It
/// guards the snapshot the interceptor reads: a tracked read of `visible`
/// put into it makes the effect run twice.
#[test]
fn an_effect_that_opens_a_popup_does_not_depend_on_it() {
    let e = engine();
    let root = load(
        &e,
        r#"
import QtQuick
import QtQuick.Controls.Basic
Item {
    width: 400; height: 400
    Popup {
        objectName: "p"; width: 100; height: 100
        enter: Transition { NumberAnimation { property: "opacity"; from: 0; to: 1; duration: 100 } }
    }
}
"#,
    );
    let p = find(&e, root, "p");
    let runs = Rc::new(std::cell::Cell::new(0));
    let counted = runs.clone();
    e.effect(move |e| {
        counted.set(counted.get() + 1);
        e.write_by_name(p, "visible", Value::Bool(true)).unwrap();
    })
    .unwrap();
    assert_eq!(runs.get(), 1);
    assert!(flag(&e, p, "visible"));
    e.invoke_by_name(p, "close", &[]).unwrap();
    assert_eq!(
        runs.get(),
        1,
        "closing the popup ran the effect that opened it"
    );
    assert!(!flag(&e, p, "visible"));
}

/// The same for what only a tool tip's snapshot reads: its delay is no
/// dependency of the effect that showed it. A tracked read of `delay` put
/// into the snapshot makes the effect run again when the delay changes.
/// The tip has a transition, as a Fusion or Material one does, so that
/// its writes of `visible` are intercepted.
#[test]
fn an_effect_that_shows_a_tool_tip_does_not_depend_on_its_delay() {
    let e = engine();
    let root = load(
        &e,
        r#"
import QtQuick
import QtQuick.Controls.Basic
Item {
    width: 400; height: 400
    ToolTip {
        objectName: "tip"; text: "Hint"; delay: 100
        enter: Transition { NumberAnimation { property: "opacity"; from: 0; to: 1; duration: 100 } }
    }
}
"#,
    );
    let tip = find(&e, root, "tip");
    let runs = Rc::new(std::cell::Cell::new(0));
    let counted = runs.clone();
    e.effect(move |e| {
        counted.set(counted.get() + 1);
        e.write_by_name(tip, "visible", Value::Bool(true)).unwrap();
    })
    .unwrap();
    assert_eq!(runs.get(), 1);
    e.write_by_name(tip, "delay", Value::Int(200)).unwrap();
    assert_eq!(runs.get(), 1, "changing the delay ran the effect again");
}

/// The nodes of the tree as (role word, name, modal).
fn nodes(s: &QuickScene) -> Vec<(String, String, bool)> {
    let mut out = Vec::new();
    s.accessibility_tree().walk(|_, _, d| {
        out.push((ljos_a11y::role_word(d.role), d.name.clone(), d.modal));
    });
    out
}

#[test]
fn a_shown_modal_popup_is_modal_to_an_assistive_technology() {
    let e = engine();
    let root = load(&e, POPUPS);
    let mut s = scene(&e, root);
    s.set_accessibility_active(&e, true);
    settle(&mut s, &e, Time::ZERO);
    assert!(nodes(&s).iter().all(|(role, ..)| role != "dialog"));

    let dialog = find(&e, root, "dialog");
    e.invoke_by_name(dialog, "open", &[]).unwrap();
    settle(&mut s, &e, Time::ZERO);
    let dialogs: Vec<_> = nodes(&s)
        .into_iter()
        .filter(|(role, ..)| role == "dialog")
        .collect();
    assert_eq!(dialogs, [("dialog".to_owned(), "Sure?".to_owned(), true)]);

    // One that is not modal leaves the rest of the window reachable.
    e.write_by_name(dialog, "modal", Value::Bool(false))
        .unwrap();
    settle(&mut s, &e, Time::ZERO);
    assert!(nodes(&s).iter().all(|(.., modal)| !modal));
}

#[test]
fn the_keyboard_goes_into_a_popup_and_back() {
    let e = engine();
    let root = load(&e, POPUPS);
    let mut s = scene(&e, root);
    settle(&mut s, &e, Time::ZERO);
    let before = find(&e, root, "before");
    let dialog = find(&e, root, "dialog");
    assert!(flag(&e, before, "activeFocus"));
    e.invoke_by_name(dialog, "open", &[]).unwrap();
    settle(&mut s, &e, Time::ZERO);
    assert!(flag(&e, dialog, "activeFocus"));
    assert!(!flag(&e, before, "activeFocus"));
    e.invoke_by_name(dialog, "close", &[]).unwrap();
    settle(&mut s, &e, Time::ZERO);
    assert!(flag(&e, before, "activeFocus"));
}

const COMBO: &str = r#"
import QtQuick
import QtQuick.Controls.Basic
Item {
    id: root
    width: 400; height: 400
    ListModel {
        id: rows
        objectName: "rows"
        ListElement { name: "Alpha"; code: 10 }
        ListElement { name: "Beta"; code: 20 }
    }
    ComboBox { objectName: "combo"; model: rows; textRole: "name"; valueRole: "code" }
}
"#;

/// The texts of the rows of the combo box's popup, from the top.
fn rows(e: &Engine, combo: ObjectId) -> Vec<String> {
    let popup = e.read_by_name(combo, "popup").as_object().unwrap();
    // The style's popup has a list view, which keeps the rows in its own
    // content item, with the item that marks its current row among them;
    // a popup of the application's may have any item.
    let list = e.read_by_name(popup, "contentItem").as_object().unwrap();
    let content = e
        .read_by_name(list, "contentItem")
        .as_object()
        .unwrap_or(list);
    let mark = e.read_by_name(list, "highlightItem").as_object();
    let mut rows: Vec<(f64, String)> = ljos_quick::child_items(e, content)
        .into_iter()
        .filter(|d| Some(*d) != mark)
        .map(|d| (e.read_by_name(d, "y").to_number(), text(e, d, "text")))
        .collect();
    rows.sort_by(|a, b| a.0.total_cmp(&b.0));
    rows.into_iter().map(|(_, t)| t).collect()
}

fn call(e: &Engine, o: ObjectId, method: &str, args: &[Value]) {
    e.invoke_by_name(o, method, args).unwrap();
}

#[test]
fn a_combo_box_makes_its_rows_when_it_first_opens() {
    let e = engine();
    let root = load(&e, COMBO);
    let mut s = scene(&e, root);
    settle(&mut s, &e, Time::ZERO);
    let combo = find(&e, root, "combo");
    assert!(rows(&e, combo).is_empty());
    click(&mut s, &e, 20.0, 20.0);
    assert_eq!(rows(&e, combo), ["Alpha", "Beta"]);
    // They are kept when it closes.
    click(&mut s, &e, 20.0, 20.0);
    assert!(!flag(&e, combo, "down"));
    assert_eq!(rows(&e, combo), ["Alpha", "Beta"]);
}

#[test]
fn the_rows_of_a_combo_box_follow_its_model() {
    let e = engine();
    let root = load(&e, COMBO);
    let mut s = scene(&e, root);
    let combo = find(&e, root, "combo");
    let model = find(&e, root, "rows");
    settle(&mut s, &e, Time::ZERO);
    click(&mut s, &e, 20.0, 20.0);

    let name = |n: &str| Value::string(n);
    call(
        &e,
        model,
        "setProperty",
        &[Value::Int(1), name("name"), name("Bravo")],
    );
    settle(&mut s, &e, Time::ZERO);
    assert_eq!(rows(&e, combo), ["Alpha", "Bravo"]);

    call(
        &e,
        model,
        "move",
        &[Value::Int(1), Value::Int(0), Value::Int(1)],
    );
    settle(&mut s, &e, Time::ZERO);
    assert_eq!(rows(&e, combo), ["Bravo", "Alpha"]);

    call(&e, model, "remove", &[Value::Int(0)]);
    settle(&mut s, &e, Time::ZERO);
    assert_eq!(rows(&e, combo), ["Alpha"]);
    assert_eq!(text(&e, combo, "currentText"), "Alpha");

    // Another role names the rows, and they say so.
    e.write_by_name(combo, "textRole", name("code")).unwrap();
    settle(&mut s, &e, Time::ZERO);
    assert_eq!(rows(&e, combo), ["10"]);
    assert_eq!(format!("{:?}", e.take_log()), "[]", "a warning");
}

/// The rows stay in the model's order, after whatever else is in the item
/// that holds them, wherever a row is put and whatever came between.
#[test]
fn the_rows_of_a_combo_box_stay_in_order_beside_other_children() {
    let e = engine();
    let root = load(
        &e,
        r#"
import QtQuick
import QtQml
import QtQuick.Controls.Basic
Item {
    function insert(at, n) { m.insert(at, { n: n }) }
    function other(n) { one.createObject(column, { objectName: n }) }
    function names(list) {
        var said = []
        for (var i = 0; i < list.length; i++) said.push(list[i].objectName)
        return said.join(" ")
    }
    function said() { return names(column.children) + " | " + names(column.data) }
    ListModel { id: m; ListElement { n: "b" } ListElement { n: "d" } }
    Component { id: one; Item {} }
    ComboBox {
        id: combo
        model: m
        delegate: Item { required property string n; objectName: n; height: 1 }
        popup: Popup { contentItem: Column { id: column; Item { objectName: "first" } } }
        Component.onCompleted: popup.open()
    }
}
"#,
    );
    let mut s = scene(&e, root);
    settle(&mut s, &e, Time::ZERO);
    let said = |both: &str| {
        let got = e.invoke_by_name(root, "said", &[]).unwrap();
        assert_eq!(got.to_js_string().to_string(), format!("{both} | {both}"));
    };
    said("first b d");
    let insert = |s: &mut QuickScene, at: i32, n: &str| {
        let args = [Value::Int(at), Value::string(n)];
        e.invoke_by_name(root, "insert", &args).unwrap();
        settle(s, &e, Time::ZERO);
    };
    insert(&mut s, 1, "c");
    said("first b c d");
    insert(&mut s, 0, "a");
    said("first a b c d");
    insert(&mut s, 4, "f");
    said("first a b c d f");
    e.invoke_by_name(root, "other", &[Value::string("late")])
        .unwrap();
    insert(&mut s, 4, "e");
    said("first late a b c d e f");
    assert_eq!(format!("{:?}", e.take_log()), "[]", "a warning");
}

/// A child that native code puts among the rows, as a script's cannot be:
/// the next row puts them all in order again, wherever it goes.
#[test]
fn a_child_among_the_rows_of_a_combo_box_comes_before_them_at_the_next_row() {
    let e = engine();
    let root = load(
        &e,
        r#"
import QtQuick
import QtQml
import QtQuick.Controls.Basic
Item {
    function rowsIn() { return column }
    function insert(at, n) { m.insert(at, { n: n }) }
    function remove(at) { m.remove(at) }
    ListModel { id: m; ListElement { n: "b" } ListElement { n: "d" } }
    Item { objectName: "x" }
    Item { objectName: "y" }
    Item { objectName: "z" }
    ComboBox {
        model: m
        delegate: Item { required property string n; objectName: n; height: 1 }
        popup: Popup { contentItem: Column { id: column } }
        Component.onCompleted: popup.open()
    }
}
"#,
    );
    let mut s = scene(&e, root);
    settle(&mut s, &e, Time::ZERO);
    let column = e.invoke_by_name(root, "rowsIn", &[]).unwrap();
    let column = column.as_object().unwrap();
    let listed = |p| -> Vec<(ObjectId, String)> {
        let Value::List(l) = e.read(column, p) else {
            panic!("no list");
        };
        l.iter()
            .filter_map(Value::as_object)
            .map(|o| (o, text(&e, o, "objectName")))
            .collect()
    };
    let said = |want: &str| {
        for p in [Item::CHILDREN.index, Item::DATA.index] {
            let names: Vec<String> = listed(p).into_iter().map(|(_, n)| n).collect();
            assert_eq!(names.join(" "), want);
        }
    };
    let row = |s: &mut QuickScene, name: &str, args: &[Value]| {
        e.invoke_by_name(root, name, args).unwrap();
        settle(s, &e, Time::ZERO);
    };
    let among = |name: &str, before: &str| {
        // The combo box owns its rows, not the column they are in, so
        // `find` does not see them below it.
        let rows = listed(Item::CHILDREN.index);
        let (row, _) = rows.iter().find(|(_, n)| n == before).expect(before);
        let child = find(&e, root, name);
        assert!(
            e.list_insert(column, Item::DATA.index, child, *row)
                .unwrap()
        );
    };
    said("b d");
    among("x", "d");
    said("b x d");
    row(&mut s, "insert", &[Value::Int(1), Value::string("c")]);
    said("x b c d");
    // A row taken out leaves the others in order, and does not hide that
    // something came among them.
    row(&mut s, "remove", &[Value::Int(1)]);
    said("x b d");
    among("y", "d");
    row(&mut s, "remove", &[Value::Int(0)]);
    said("x y d");
    row(&mut s, "insert", &[Value::Int(0), Value::string("a")]);
    said("x y a d");
    // Not beside where the next row goes.
    among("z", "d");
    said("x y a z d");
    row(&mut s, "insert", &[Value::Int(2), Value::string("e")]);
    said("x y z a d e");
    assert_eq!(format!("{:?}", e.take_log()), "[]", "a warning");
}

#[test]
fn a_bound_index_outlives_the_model_change_that_ran_it() {
    let e = engine();
    let root = load(
        &e,
        r#"
import QtQuick
import QtQuick.Controls.Basic
Item {
    function pick(value) {
        combo.opt = { value: value, choices: [{ id: "a" }, { id: "b" }, { id: "c" }] }
    }
    ComboBox {
        id: combo; objectName: "combo"
        property var opt: ({ value: "a", choices: [{ id: "a" }, { id: "b" }, { id: "c" }] })
        model: opt.choices.map(c => c.id)
        currentIndex: opt.choices.findIndex(c => c.id === opt.value)
    }
}
"#,
    );
    let mut s = scene(&e, root);
    let combo = find(&e, root, "combo");
    settle(&mut s, &e, Time::ZERO);
    e.invoke_by_name(root, "pick", &[Value::string("c")])
        .unwrap();
    // However long it is left.
    for _ in 0..3 {
        settle(&mut s, &e, Time::ZERO);
    }
    assert_eq!(text(&e, combo, "currentIndex"), "2");
    assert_eq!(text(&e, combo, "currentText"), "c");
    assert_eq!(text(&e, combo, "displayText"), "c");
    assert!(e.is_bound(combo, ljos_controls::ComboBox::CURRENT_INDEX.index));
}

#[test]
fn a_model_that_outlives_its_combo_box_does_not_reach_it() {
    let e = engine();
    let root = load(&e, COMBO);
    let mut s = scene(&e, root);
    let combo = find(&e, root, "combo");
    let model = find(&e, root, "rows");
    settle(&mut s, &e, Time::ZERO);
    click(&mut s, &e, 20.0, 20.0);
    assert_eq!(rows(&e, combo).len(), 2);
    e.destroy(combo);
    settle(&mut s, &e, Time::ZERO);
    assert!(!e.is_alive(combo));
    call(&e, model, "remove", &[Value::Int(0)]);
    settle(&mut s, &e, Time::ZERO);
    assert_eq!(e.read_by_name(model, "count").to_number(), 1.0);
    assert_eq!(format!("{:?}", e.take_log()), "[]", "a warning");
}

#[test]
fn a_combo_box_given_its_own_popup_has_no_other() {
    let e = engine();
    let root = load(
        &e,
        r#"
import QtQuick
import QtQuick.Controls.Basic
Item {
    width: 400; height: 400
    ComboBox {
        objectName: "combo"; model: 2
        popup: Popup { objectName: "own"; y: 40; width: 80; contentItem: Column {} }
    }
}
"#,
    );
    let mut s = scene(&e, root);
    settle(&mut s, &e, Time::ZERO);
    let combo = find(&e, root, "combo");
    let own = find(&e, root, "own");
    assert_eq!(e.read_by_name(combo, "popup").as_object(), Some(own));
    let popups = e
        .children(combo)
        .into_iter()
        .filter(|c| e.is_alive(*c) && e.property_index(*c, "closePolicy").is_ok())
        .count();
    assert_eq!(popups, 1);
    click(&mut s, &e, 20.0, 20.0);
    assert!(flag(&e, own, "visible"));
    assert_eq!(rows(&e, combo), ["0", "1"]);
}

#[test]
fn a_screen_reader_opens_a_combo_box_and_picks_a_row() {
    let e = engine();
    let root = load(&e, COMBO);
    let mut s = scene(&e, root);
    s.set_accessibility_active(&e, true);
    settle(&mut s, &e, Time::ZERO);
    let combo = find(&e, root, "combo");
    let key = |s: &QuickScene, role: &str, name: &str| {
        let mut found = None;
        s.accessibility_tree().walk(|key, _, d| {
            if found.is_none() && ljos_a11y::role_word(d.role) == role && d.name == name {
                found = Some(key);
            }
        });
        found.unwrap_or_else(|| panic!("no {role} named {name}"))
    };
    let node = key(&s, "combobox", "Alpha");
    assert!(s.accessible_press(&e, node, Time::ZERO));
    settle(&mut s, &e, Time::ZERO);
    assert!(flag(&e, combo, "down"));
    let row = key(&s, "listitem", "Beta");
    assert!(s.accessible_press(&e, row, Time::ZERO));
    settle(&mut s, &e, Time::ZERO);
    assert!(!flag(&e, combo, "down"));
    assert_eq!(text(&e, combo, "currentText"), "Beta");
    assert_eq!(e.read_by_name(combo, "currentValue").to_number(), 20.0);
}

/// The second popup used to look for the overlay while the first was
/// still making it, and made another that no scene showed and that took
/// nothing from the window.
#[test]
fn the_popups_of_a_window_are_in_one_overlay() {
    let e = engine();
    let root = load(
        &e,
        r##"
import QtQuick
import QtQuick.Controls.Basic
ApplicationWindow {
    width: 300; height: 300; visible: true
    palette.button: "#aa0000"
    Popup { objectName: "first" }
    Popup { objectName: "second"; palette.window: "#00aa00" }
}
"##,
    );
    let mut s = scene(&e, root);
    settle(&mut s, &e, Time::ZERO);
    let overlay_of = |name: &str| {
        let popup = find(&e, root, name);
        let Value::Object(content) = e.read_by_name(popup, "contentItem") else {
            panic!("{name} has no content item");
        };
        let item = e.visual_parent(content).expect("a popup item");
        e.visual_parent(item).expect("an overlay")
    };
    let overlay = overlay_of("first");
    assert_eq!(overlay, overlay_of("second"));
    assert_eq!(ljos_quick::layer_host(&e, overlay), Some(root));

    e.write_by_name(root, "palette.button", Value::from("#0000ff"))
        .unwrap();
    for name in ["first", "second"] {
        let popup = find(&e, root, name);
        assert_eq!(
            e.read_by_name(popup, "palette.button")
                .to_js_string()
                .as_str(),
            "#0000ff",
            "{name}"
        );
    }
}

const BAR: &str = r#"
import QtQuick
import QtQuick.Controls.Basic
ApplicationWindow {
    width: 400; height: 400; visible: true
    menuBar: MenuBar {
        objectName: "bar"
        delegate: MenuBarItem { width: 60 }
        Menu { objectName: "file"; title: "File"; MenuItem { text: "New" } }
        MenuBarItem {
            objectName: "own"
            text: "Own"
            menu: Menu { objectName: "edit"; MenuItem { text: "Cut" } }
        }
        Button { objectName: "stray"; text: "Stray" }
    }
    header: ToolBar {}
}
"#;

/// The oracle's driver cannot press on the menu bar of a window, so what
/// a press does there is seen here.
#[test]
fn the_menu_bar_of_a_window_opens_its_menus_under_its_items() {
    let e = engine();
    let root = load(&e, BAR);
    let mut s = scene(&e, root);
    s.set_accessibility_active(&e, true);
    settle(&mut s, &e, Time::ZERO);
    let bar = find(&e, root, "bar");
    let (file, edit) = (find(&e, root, "file"), find(&e, root, "edit"));
    let own = find(&e, root, "own");

    // A menu and an item of the bar's own type are items; a button is not.
    assert_eq!(e.read_by_name(bar, "count"), Value::Int(2));
    assert_eq!(e.read_by_name(own, "x").to_number(), 60.0);
    assert_eq!(e.read_by_name(own, "menuBar"), Value::Object(bar));
    let roles: Vec<_> = nodes(&s)
        .into_iter()
        .map(|(role, name, _)| (role, name))
        .collect();
    assert!(
        roles.contains(&("menubar".to_owned(), String::new())),
        "{roles:?}"
    );
    assert!(
        roles.contains(&("menuitem".to_owned(), "File".to_owned())),
        "{roles:?}"
    );
    assert!(!roles.iter().any(|(_, name)| name == "Stray"), "{roles:?}");

    click(&mut s, &e, 10.0, 20.0);
    assert!(flag(&e, file, "visible"));
    let Value::Object(content) = e.read_by_name(file, "contentItem") else {
        panic!("the menu has no content item");
    };
    let popup_item = e.visual_parent(content).expect("a popup item");
    let at = ljos_quick::scene_transform(&e, popup_item) * kurbo::Point::ZERO;
    assert_eq!((at.x, at.y), (0.0, 40.0));
    assert_idle(&mut s, &e, "with a menu of the bar open");

    // The pointer over another item brings the open menu there.
    s.pointer_event(
        &e,
        &PointerEvent::moved(70.0, 20.0, ljos_quick::MouseButtons::empty(), Time::ZERO),
    );
    settle(&mut s, &e, Time::ZERO);
    assert!(!flag(&e, file, "visible"));
    assert!(flag(&e, edit, "visible"));
    assert!(flag(&e, own, "highlighted"));

    click(&mut s, &e, 300.0, 300.0);
    assert!(!flag(&e, edit, "visible"));
    assert!(!flag(&e, own, "highlighted"));
    assert_idle(&mut s, &e, "after the menus of the bar closed");
}

/// A transition wants frames while it runs and nothing afterwards, and
/// the keyboard is back as soon as the popup starts to go.
#[test]
fn a_popup_wants_frames_only_while_it_comes_and_goes() {
    let e = engine();
    let root = load(
        &e,
        r#"
import QtQuick
import QtQuick.Controls.Basic
Item {
    width: 400; height: 400
    Item { objectName: "before"; focus: true; width: 10; height: 10 }
    Popup {
        objectName: "p"; width: 50; height: 50; focus: true
        enter: Transition { NumberAnimation { property: "opacity"; from: 0; to: 1; duration: 200 } }
        exit: Transition { NumberAnimation { property: "opacity"; to: 0; duration: 200 } }
    }
}
"#,
    );
    let mut s = scene(&e, root);
    let (p, before) = (find(&e, root, "p"), find(&e, root, "before"));
    assert_idle(&mut s, &e, "before the popup is opened");
    let at = Time::from_millis;
    let rests = |s: &mut QuickScene, now: Time, when: &str| {
        assert_eq!(settle(s, &e, now), None, "a wake {when}");
        assert_eq!(ljos_quick::running_animation_count(&e), 0, "{when}");
        assert_eq!(e.next_timer_deadline(), None, "a timer {when}");
    };

    e.invoke_by_name(p, "open", &[]).unwrap();
    assert!(
        settle(&mut s, &e, at(0)).is_some(),
        "no frame while it comes"
    );
    assert!(!flag(&e, p, "opened"));
    assert!(flag(&e, p, "activeFocus"));
    rests(&mut s, at(300), "once it has come");
    assert!(flag(&e, p, "opened"));

    e.invoke_by_name(p, "close", &[]).unwrap();
    assert!(flag(&e, p, "visible"));
    assert!(flag(&e, before, "activeFocus"));
    assert!(
        settle(&mut s, &e, at(300)).is_some(),
        "no frame while it goes"
    );
    rests(&mut s, at(600), "once it has gone");
    assert!(!flag(&e, p, "visible"));
    assert_eq!(e.read_by_name(p, "opacity").to_number(), 1.0);
    assert_eq!(format!("{:?}", e.take_log()), "[]", "a warning");
}

/// A dialog centred in the overlay of its window, the usual way.
fn centred(name: &str) -> String {
    format!(
        r#"Popup {{
            objectName: "{name}"
            parent: Overlay.overlay
            x: Math.round((parent.width - width) / 2)
            y: Math.round((parent.height - height) / 2)
            width: 200; height: 100
            modal: true
        }}"#
    )
}

/// What was logged as a warning or worse since the last look.
fn warnings(e: &Engine) -> Vec<String> {
    e.take_log()
        .into_iter()
        .filter(|l| l.level >= ljos_engine::LogLevel::Warning)
        .map(|l| l.to_string())
        .collect()
}

/// Shows `root` in a 640 × 480 view.
fn window_scene(e: &Engine, root: ObjectId) -> QuickScene {
    let mut s = QuickScene::new(kurbo::Size::new(640.0, 480.0));
    s.set_root(e, root).unwrap();
    settle(&mut s, e, Time::ZERO);
    s
}

/// Opens each of `popups` in turn, and closes them all again: each of the
/// `centred` ones is in the middle of the window when it opens.
fn opens_centred(
    s: &mut QuickScene,
    e: &Engine,
    root: ObjectId,
    popups: &[&str],
    (x, y): (&str, &str),
) {
    for name in popups {
        let p = find(e, root, name);
        e.invoke_by_name(p, "open", &[]).unwrap();
        settle(s, e, Time::ZERO);
        if text(e, p, "modal") == "true" {
            let at = (text(e, p, "x"), text(e, p, "y"));
            assert_eq!(at, (x.into(), y.into()), "{name}");
        }
    }
    for name in popups.iter().rev() {
        e.invoke_by_name(find(e, root, name), "close", &[]).unwrap();
        settle(s, e, Time::ZERO);
    }
    assert_eq!(warnings(e), Vec::<String>::new(), "once shown");
}

#[test]
fn the_overlay_of_a_window_is_there_while_its_tree_is_made() {
    for window in ["Window", "ApplicationWindow"] {
        let e = engine();
        let root = load(
            &e,
            &format!(
                r#"
import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Window
{window} {{
    width: 640; height: 480
    Item {{
        anchors.fill: parent
        {top}
        Column {{ Item {{ Item {{ {deep} }} }} }}
    }}
    Popup {{
        objectName: "outer"; width: 300; height: 300
        Item {{ {inner} }}
    }}
}}
"#,
                top = centred("top"),
                deep = centred("deep"),
                inner = centred("inner"),
            ),
        );
        assert_eq!(warnings(&e), Vec::<String>::new(), "{window}");
        let mut s = window_scene(&e, root);
        opens_centred(&mut s, &e, root, &["top"], ("220", "190"));
        opens_centred(&mut s, &e, root, &["deep"], ("220", "190"));
        opens_centred(&mut s, &e, root, &["outer", "inner"], ("220", "190"));
    }
}

#[test]
fn a_window_made_later_has_its_overlay_while_its_tree_is_made() {
    let e = engine();
    let root = load(
        &e,
        &format!(
            r#"
import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Window
Window {{
    id: root
    width: 640; height: 480; visible: true
    Component {{
        id: later
        Window {{ width: 300; height: 200; visible: true; Item {{ {made} }} }}
    }}
    Loader {{
        objectName: "loader"; active: false
        sourceComponent: Window {{ width: 300; height: 200; visible: true; Item {{ {loaded} }} }}
    }}
    function make() {{ return later.createObject(root) }}
}}
"#,
            made = centred("made"),
            loaded = centred("loaded"),
        ),
    );
    let mut s = window_scene(&e, root);
    assert_eq!(warnings(&e), Vec::<String>::new(), "at the start");
    let made = e.invoke_by_name(root, "make", &[]).unwrap();
    assert!(made.as_object().is_some(), "createObject made nothing");
    assert_eq!(warnings(&e), Vec::<String>::new(), "after createObject");
    let loader = find(&e, root, "loader");
    e.write_by_name(loader, "active", Value::Bool(true))
        .unwrap();
    assert_eq!(warnings(&e), Vec::<String>::new(), "after the Loader");
    // Without a host a window declared in another one's tree is shown in
    // that tree, and its popups are in the middle of it, not of the other.
    settle(&mut s, &e, Time::ZERO);
    opens_centred(&mut s, &e, root, &["made"], ("50", "50"));
    opens_centred(&mut s, &e, root, &["loaded"], ("50", "50"));
}

#[test]
fn a_hosted_window_has_its_overlay_while_its_tree_is_made() {
    let e = engine();
    ljos_controls::WindowSystem::of(&e).set_host(|| {});
    let root = load(
        &e,
        &format!(
            r#"
import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Window
Window {{
    width: 640; height: 480
    Item {{ {main} }}
    Window {{ objectName: "toolWindow"; width: 300; height: 200; Item {{ {tool} }} }}
}}
"#,
            main = centred("main"),
            tool = centred("tool"),
        ),
    );
    assert_eq!(warnings(&e), Vec::<String>::new());
    // Each window is a tree of its own, with an overlay of its own.
    let overlay = |name: &str| e.read_by_name(find(&e, root, name), "parent").as_object();
    let window = find(&e, root, "toolWindow");
    let (main, tool) = (overlay("main"), overlay("tool"));
    assert!(main.is_some() && tool.is_some(), "{main:?} {tool:?}");
    assert_ne!(main, tool);
    assert_eq!(ljos_quick::window_item(&e, tool.unwrap()), window);
    let x = |name: &str| text(&e, find(&e, root, name), "x");
    assert_eq!((x("main"), x("tool")), ("220".into(), "50".into()));
}

#[test]
fn a_loose_window_keeps_its_overlay_in_the_tree_it_is_put_in() {
    // A timer is due at a whole step of the clock after it is asked for:
    // on the wall clock a frame in the same step would not run it.
    let clock = Arc::new(VirtualClock::new());
    let e = engine();
    e.set_clock(Rc::new(clock.clone()));
    let root = load(
        &e,
        &format!(
            r#"
import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Window
Item {{
    id: root
    width: 640; height: 480
    Component {{
        id: later
        Window {{ width: 300; height: 200; visible: true; Item {{ {loose} }}
            Popup {{
                objectName: "outer"; width: 300; height: 300
                Item {{ {inner} }}
            }}
        }}
    }}
    function make() {{ return later.createObject(null) }}
}}
"#,
            loose = centred("loose"),
            inner = centred("inner"),
        ),
    );
    let mut s = window_scene(&e, root);
    let made = e.invoke_by_name(root, "make", &[]).unwrap();
    let made = made.as_object().expect("createObject made nothing");
    assert_eq!(warnings(&e), Vec::<String>::new(), "after createObject");
    // The window is put in once the work that made it is over: at the
    // timer step after.
    clock.advance(ljos_runtime::TIMER_GRANULARITY);
    settle(&mut s, &e, clock.now());
    assert_eq!(
        e.visual_parent(made),
        Some(root),
        "the window was not put in"
    );
    assert_eq!(warnings(&e), Vec::<String>::new(), "once put in");
    let middle = ("50", "50");
    opens_centred(&mut s, &e, made, &["loose", "outer", "inner"], middle);
}

/// An item moved into the overlay of a `Window` in a tree nothing shows
/// yet stays there: that the item is no longer under the window's content
/// doesn't make it look for another overlay (hal-c2/ljos-ui#751).
#[test]
fn an_item_in_the_overlay_of_an_unshown_tree_stays_there() {
    let e = engine();
    let root = load(
        &e,
        r#"
import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Window
Item {
    width: 640; height: 480
    Window {
        objectName: "window"
        Rectangle { objectName: "moved"; parent: Overlay.overlay; width: 10; height: 10 }
    }
}
"#,
    );
    let moved = find(&e, root, "moved");
    let overlay = e
        .read_by_name(moved, "parent")
        .as_object()
        .expect("the item has no parent");
    // The overlay is in the window's items, not the top item's.
    let window = find(&e, root, "window");
    let content = e.read_by_name(window, "contentItem").as_object();
    assert!(content.is_some_and(|c| c != overlay && c != window));
    assert_eq!(e.read_by_name(overlay, "parent").as_object(), content);
    assert_eq!(ljos_quick::layer_of(&e, root), None);
    assert_eq!(warnings(&e), Vec::<String>::new(), "while made");
    let _s = window_scene(&e, root);
    assert_eq!(e.read_by_name(moved, "parent").as_object(), Some(overlay));
    assert_eq!(warnings(&e), Vec::<String>::new(), "once shown");
}

fn right_click(s: &mut QuickScene, e: &Engine, x: f64, y: f64) {
    let right = ljos_quick::MouseButtons::RIGHT;
    s.pointer_event(e, &PointerEvent::press(x, y, Time::ZERO).with_button(right));
    s.pointer_event(
        e,
        &PointerEvent::release(x, y, Time::ZERO).with_button(right),
    );
    settle(s, e, Time::ZERO);
}

#[test]
fn an_editor_makes_its_edit_menu_once_and_rests_when_it_closes() {
    let e = engine();
    let root = load(
        &e,
        r#"
import QtQuick
import QtQuick.Controls.Basic
Item {
    width: 400; height: 400
    property var menu: null
    function look() { menu = field.ContextMenu.menu }
    function shut() { field.ContextMenu.menu.close() }
    TextField { id: field; width: 200; height: 40 }
}
"#,
    );
    let mut s = scene(&e, root);
    settle(&mut s, &e, Time::ZERO);
    assert_eq!(
        e.read_by_name(root, "menu"),
        Value::Null,
        "before a request"
    );

    right_click(&mut s, &e, 50.0, 20.0);
    call(&e, root, "look", &[]);
    let Value::Object(menu) = e.read_by_name(root, "menu") else {
        panic!("no edit menu after a right-click: {:?}", e.take_log());
    };
    assert!(flag(&e, menu, "opened"), "the edit menu is not open");
    // Undo, Redo, Cut, Copy, Paste, Delete, Select All and two separators.
    assert_eq!(e.read_by_name(menu, "count"), Value::from(9.0));

    call(&e, root, "shut", &[]);
    for _ in 0..8 {
        if settle(&mut s, &e, Time::ZERO).is_none() {
            break;
        }
    }
    assert!(!flag(&e, menu, "opened"), "the edit menu did not close");
    assert_idle(&mut s, &e, "once the edit menu is closed");

    right_click(&mut s, &e, 50.0, 20.0);
    call(&e, root, "look", &[]);
    assert_eq!(
        e.read_by_name(root, "menu"),
        Value::Object(menu),
        "a second request made another menu"
    );
    assert!(flag(&e, menu, "opened"), "the edit menu did not open again");
    assert_eq!(warnings(&e), Vec::<String>::new());
}

/// A native handler of what a popup says may destroy it there and then
/// (QML's `destroy()` waits for the handler to end, as Qt's does,
/// `popup-parity.feature`); the popup does nothing more to itself after
/// that, however it was told to show or hide.
#[test]
fn a_popup_destroyed_by_what_it_says_does_nothing_more() {
    const SOURCE: &str = r#"
import QtQuick
import QtQuick.Controls.Basic
Item {
    width: 400; height: 400
    Item { objectName: "before"; focus: true; width: 10; height: 10 }
    Popup {
        objectName: "p"; width: 50; height: 50
        modal: true; focus: true
        enter: null; exit: null
    }
}"#;
    type Act<'a> = &'a dyn Fn(&Engine, ObjectId);
    let cases: [(&str, &str, Act); 4] = [
        ("open()", "aboutToShow", &|e, p| {
            e.invoke_by_name(p, "open", &[]).unwrap();
        }),
        ("visible = true", "aboutToShow", &|e, p| {
            e.write_by_name(p, "visible", Value::Bool(true)).unwrap();
        }),
        ("close()", "aboutToHide", &|e, p| {
            e.invoke_by_name(p, "close", &[]).unwrap();
        }),
        ("visible = false", "aboutToHide", &|e, p| {
            e.write_by_name(p, "visible", Value::Bool(false)).unwrap();
        }),
    ];
    for (how, signal, act) in cases {
        let e = engine();
        let root = load(&e, SOURCE);
        let mut s = scene(&e, root);
        settle(&mut s, &e, Time::ZERO);
        let p = find(&e, root, "p");
        if signal == "aboutToHide" {
            e.invoke_by_name(p, "open", &[]).unwrap();
            settle(&mut s, &e, Time::ZERO);
        }
        e.connect_by_name(p, signal, move |e, _| {
            e.destroy_now(p);
        })
        .unwrap();
        act(&e, p);
        settle(&mut s, &e, Time::ZERO);
        assert!(!e.is_alive(p), "{how}");
        assert_eq!(warnings(&e), Vec::<String>::new(), "{how}");
    }
}

/// A menu 120 wide at `x` whose one item opens a sub-menu of the same
/// width.
fn mirrored_menu(x: f64) -> String {
    format!(
        r#"import QtQuick
import QtQuick.Controls.Basic
Item {{
    width: 400; height: 400
    Menu {{
        objectName: "m"
        x: {x}; y: 220; width: 120
        Menu {{ objectName: "sub"; title: "More"; width: 120; MenuItem {{ text: "Deep" }} }}
    }}
}}"#
    )
}

/// Where a mirrored menu puts its cascading sub-menu, as `x` relative to
/// the item that opened it. QML cannot make a menu read `mirrored` on
/// Ljós yet (#346), so the test mirrors the menu's item from Rust.
fn sub_menu_x_of_mirrored_menu(x: f64) -> f64 {
    let e = engine();
    let root = load(&e, &mirrored_menu(x));
    let mut s = scene(&e, root);
    let m = find(&e, root, "m");
    let sub = find(&e, root, "sub");
    let item = ljos_controls::popup_item(&e, m).unwrap();
    let meta = MetaRef::Static(ljos_quick::LayoutMirroring::static_meta());
    let att = e.attached_object(item, &meta).unwrap();
    e.write_by_name(att, "enabled", Value::Bool(true)).unwrap();
    call(&e, m, "open", &[]);
    settle(&mut s, &e, Time::ZERO);
    assert!(flag(&e, m, "mirrored"));
    click(&mut s, &e, x + 60.0, 240.0);
    settle(&mut s, &e, Time::ZERO);
    assert!(flag(&e, sub, "visible"));
    e.read_by_name(sub, "x").to_number()
}

#[test]
fn a_mirrored_menu_opens_its_sub_menu_on_the_left() {
    // Beside the item on its left, overlapping it by `overlap` (1). Not
    // mirrored, it would fit on the right (at 259, up to 379).
    assert_eq!(sub_menu_x_of_mirrored_menu(140.0), -119.0);
}

#[test]
fn a_mirrored_menu_by_the_left_edge_opens_its_sub_menu_on_the_right() {
    // On the left it would start at -109; it goes across to the right,
    // where it fits.
    assert_eq!(sub_menu_x_of_mirrored_menu(10.0), 119.0);
}

/// `x` of `p` once the scene of `source` has come to rest, the root made
/// before any scene shows it, as `ljos render` makes it.
fn x_opened_before_the_scene(source: &str) -> (f64, f64) {
    let e = engine();
    let root = load(&e, source);
    let mut s = scene(&e, root);
    settle(&mut s, &e, Time::ZERO);
    let p = find(&e, root, "p");
    let item = ljos_controls::popup_item(&e, p).unwrap();
    (
        e.read_by_name(p, "x").to_number(),
        e.read_by_name(item, "x").to_number(),
    )
}

#[test]
fn a_popup_opened_before_its_scene_follows_a_size_its_window_gives() {
    let follows = |x: &str, rest: &str| {
        x_opened_before_the_scene(&format!(
            r#"
import QtQuick
import QtQuick.Controls.Basic
Item {{
    id: root
    width: 400; height: 300
    readonly property real w: c.Window.width
    Popup {{
        id: p; objectName: "p"; {rest}
        x: {x}; width: 200; height: 100
        contentItem: Rectangle {{ id: c }}
    }}
    Component.onCompleted: p.open()
}}"#
        ))
    };
    assert_eq!(follows("root.w - 100", ""), (300.0, 300.0), "a property");
    assert_eq!(
        follows("c.Window.width - 100", ""),
        (300.0, 300.0),
        "the content's window"
    );
    assert_eq!(
        follows(
            "(parent?.width ?? 0) / 2 - width / 2",
            "parent: Overlay.overlay"
        ),
        (100.0, 100.0),
        "the overlay"
    );
}
