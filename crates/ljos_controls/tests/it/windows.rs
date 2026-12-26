//! What the scenarios in `features/window/` cannot see of windows: the
//! side a host talks to.

use std::cell::Cell;
use std::rc::Rc;

use ljos_controls::{
    ApplicationState, FRAMELESS, Modality, ResizeEdges, STAYS_ON_TOP, ScreenSpec, WindowRequest,
    WindowShow, WindowSystem,
};
use ljos_engine::{Engine, ObjectId, Value};
use ljos_quick::keys::key;
use ljos_quick::{Item, KeyEvent, Modifiers, QuickScene, on_screen};
use ljos_render::kurbo;
use ljos_runtime::Time;

fn engine() -> Engine {
    let e = Engine::new();
    ljos_quick::register(&e);
    ljos_controls::register(&e);
    e.take_log();
    e
}

/// An engine whose windows a host shows, and how often the host was told
/// that something changed.
fn hosted() -> (Engine, Rc<Cell<u32>>) {
    let e = engine();
    let told = Rc::new(Cell::new(0));
    let t = told.clone();
    WindowSystem::of(&e).set_host(move || t.set(t.get() + 1));
    (e, told)
}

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
    ljos_drive::settle_at(e, &mut s, Time::ZERO).unwrap();
    s
}

/// The engine's next turn, whatever the clock says: a window declared
/// visible in another is shown a turn after that one.
fn turn(e: &Engine) {
    let due = e.next_timer_deadline().expect("something is due");
    e.advance_timers(due);
}

fn flag(e: &Engine, o: ObjectId, name: &str) -> bool {
    e.read_by_name(o, name).to_boolean()
}

fn int(e: &Engine, o: ObjectId, name: &str) -> i32 {
    e.read_by_name(o, name).to_number() as i32
}

fn call(e: &Engine, o: ObjectId, method: &str) -> Value {
    e.invoke_by_name(o, method, &[])
        .unwrap_or_else(|err| panic!("{method}: {err}"))
}

const TWO: &str = r#"
import QtQuick
Window {
    id: main
    objectName: "main"
    title: "Main"
    width: 320; height: 240
    minimumWidth: 100; maximumHeight: 600
    visible: true
    color: "red"
    TextInput { objectName: "mainInput"; focus: true }
    Window {
        id: tool
        objectName: "tool"
        title: "Tool"
        width: 200; height: 100
        x: 40; y: 50
        flags: Qt.Tool | Qt.FramelessWindowHint | Qt.WindowStaysOnTopHint
        modality: Qt.WindowModal
        property int asked: 0
        property bool refuse: false
        onClosing: (close) => { asked += 1; close.accepted = !refuse }
        TextInput { objectName: "toolInput"; focus: true }
    }
}
"#;

#[test]
fn without_a_host_a_window_stays_where_it_was_declared() {
    let e = engine();
    let main = load(&e, TWO);
    let tool = find(&e, main, "tool");
    assert!(!WindowSystem::of(&e).is_hosted());
    // Among the main window's items.
    let content = ljos_quick::window_root(&e, main);
    assert!(content.is_some());
    assert_eq!(e.visual_parent(tool), content);
    assert_eq!(WindowSystem::of(&e).windows(&e), vec![tool, main]);
}

#[test]
fn a_host_gets_every_window_as_a_tree_of_its_own() {
    let (e, told) = hosted();
    let main = load(&e, TWO);
    let tool = find(&e, main, "tool");
    assert_eq!(e.visual_parent(tool), None, "the tool window was detached");
    assert!(!e.visual_children(main).contains(&tool));
    // Ownership is what it was: the tool window dies with the main one.
    assert_eq!(e.owner(tool), Some(main));
    assert!(told.get() > 0, "the host heard of the windows");
    // Where it was declared still says what it belongs to.
    let sys = WindowSystem::of(&e);
    assert_eq!(sys.spec(&e, tool).unwrap().transient_parent, Some(main));
    assert_eq!(sys.spec(&e, main).unwrap().transient_parent, None);
}

#[test]
fn a_spec_says_what_the_window_wants() {
    let (e, _) = hosted();
    let main = load(&e, TWO);
    let tool = find(&e, main, "tool");
    let sys = WindowSystem::of(&e);

    let m = sys.spec(&e, main).unwrap();
    assert_eq!(m.title, "Main");
    assert_eq!(m.size, [320.0, 240.0]);
    assert_eq!(m.position, None, "nobody gave the main window a place");
    assert_eq!(m.min_size, [100.0, 0.0]);
    assert_eq!(m.max_size, [None, Some(600.0)]);
    assert!(m.visible);
    assert_eq!(m.show, WindowShow::Windowed);
    assert_eq!(m.modality, Modality::NonModal);
    assert_eq!(m.color, [255, 0, 0, 255]);

    let t = sys.spec(&e, tool).unwrap();
    assert!(!t.visible);
    assert_eq!(t.position, Some([40.0, 50.0]));
    assert_ne!(t.flags & FRAMELESS, 0);
    assert_ne!(t.flags & STAYS_ON_TOP, 0);
    assert_eq!(t.flags & ljos_controls::KIND_MASK, 11, "Qt.Tool");
    assert_eq!(t.modality, Modality::Window);

    assert!(sys.spec(&e, find(&e, main, "mainInput")).is_none());
}

#[test]
fn the_host_is_told_when_a_window_wants_something_else() {
    let (e, told) = hosted();
    let main = load(&e, TWO);
    let sys = WindowSystem::of(&e);
    let before = told.get();
    e.write_by_name(main, "title", Value::String("Other".into()))
        .unwrap();
    assert!(told.get() > before);
    assert_eq!(sys.spec(&e, main).unwrap().title, "Other");

    let before = told.get();
    call(&e, main, "showMaximized");
    assert!(told.get() > before);
    assert_eq!(sys.spec(&e, main).unwrap().show, WindowShow::Maximized);
    // The platform decides how large that is: the size is as it was.
    assert_eq!(sys.spec(&e, main).unwrap().size, [320.0, 240.0]);

    // A place given later is a place asked for.
    assert_eq!(sys.spec(&e, main).unwrap().position, None);
    e.write_by_name(main, "x", Value::Int(7)).unwrap();
    assert_eq!(sys.spec(&e, main).unwrap().position, Some([7.0, 0.0]));
}

#[test]
fn a_window_whose_implicit_size_follows_its_other_side_has_the_size_the_platform_gave() {
    // Giving it one side changes the implicit size of the other, which it
    // still follows: it declares no size. Between the second and the third
    // size only the width changes, then only the height: the side the
    // platform gives again as it was still holds. The implicit size is
    // bound from here, as Qt's `Window` has none: a file cannot declare
    // one where Qt's table is read, though Ljós's window is an item
    // underneath.
    for (follows, implicit, of) in [
        (
            "implicitWidth: height * 2",
            Item::IMPLICIT_WIDTH,
            Item::HEIGHT,
        ),
        (
            "implicitHeight: width * 2",
            Item::IMPLICIT_HEIGHT,
            Item::WIDTH,
        ),
    ] {
        let (e, _) = hosted();
        let main = load(&e, "import QtQuick\nWindow { visible: true }\n");
        e.bind(main, implicit.index, move |e| {
            (e.get(main, of).unwrap_or(0.0) * 2.0).into()
        })
        .unwrap();
        let sys = WindowSystem::of(&e);
        for (w, h) in [(320, 240), (500, 240), (500, 400), (320, 400)] {
            sys.resized(&e, main, [f64::from(w), f64::from(h)]);
            let shown = (int(&e, main, "width"), int(&e, main, "height"));
            assert_eq!(shown, (w, h), "{follows}");
            assert_eq!(
                sys.spec(&e, main).unwrap().size,
                [f64::from(w), f64::from(h)],
                "{follows}"
            );
        }
    }
}

#[test]
fn a_side_its_author_bound_to_the_other_follows_a_resize_of_that_side() {
    // The platform gives one side again as it was, but the author's
    // binding moves it with the other: the window wants that size, and
    // the spec the host reads says so.
    for (decl, given, wants) in [
        ("width: 400; height: width * 0.75", (600, 300), (600, 450)),
        ("height: 300; width: height * 4 / 3", (400, 450), (600, 450)),
    ] {
        let (e, _) = hosted();
        let main = load(
            &e,
            &format!("import QtQuick\nWindow {{ visible: true; {decl} }}\n"),
        );
        let sys = WindowSystem::of(&e);
        sys.resized(&e, main, [f64::from(given.0), f64::from(given.1)]);
        let shown = (int(&e, main, "width"), int(&e, main, "height"));
        assert_eq!(shown, wants, "{decl}");
        assert_eq!(
            sys.spec(&e, main).unwrap().size,
            [f64::from(wants.0), f64::from(wants.1)],
            "{decl}"
        );
    }
}

#[test]
fn what_the_platform_made_of_a_window_is_what_the_window_says() {
    let (e, _) = hosted();
    let main = load(&e, TWO);
    let sys = WindowSystem::of(&e);

    sys.resized(&e, main, [500.0, 300.0]);
    assert_eq!(int(&e, main, "width"), 500);
    assert_eq!(int(&e, main, "height"), 300);

    sys.moved(&e, main, [12.0, 34.0]);
    assert_eq!(int(&e, main, "x"), 12);
    assert_eq!(int(&e, main, "y"), 34);
    assert_eq!(
        sys.spec(&e, main).unwrap().position,
        None,
        "where the platform put it is not a place the application asked for"
    );

    sys.shown_as(&e, main, WindowShow::Maximized);
    assert_eq!(int(&e, main, "visibility"), 4);
    assert!(flag(&e, main, "visible"));
    sys.shown_as(&e, main, WindowShow::Windowed);
    assert_eq!(int(&e, main, "visibility"), 2);

    // A hidden window is not shown some way.
    let tool = find(&e, main, "tool");
    sys.shown_as(&e, tool, WindowShow::Maximized);
    assert_eq!(int(&e, tool, "visibility"), 0);
}

/// A system that maximizes a window may give it the screen's size before
/// it says the window is maximized. That size is not the one the window
/// goes back to: the size it had as itself is kept.
#[test]
fn a_window_that_names_itself_keeps_its_own_size_through_a_maximize() {
    use ljos_platform::{PathEnv, Platform, kept};
    let (e, _) = hosted();
    let platform = Platform::of(&e);
    let root = std::env::temp_dir().join(format!("ljos-restore-{}", std::process::id()));
    std::fs::create_dir_all(&root).expect("a sandbox to keep the settings in");
    platform.set_env(PathEnv::sandbox("/home/user", root));
    platform.set_application("Example", "Restore");
    let win = load(
        &e,
        "import QtQuick\nWindow { restorationId: \"editor\"; width: 300; height: 200; visible: true }",
    );
    let sys = WindowSystem::of(&e);
    let width = |e: &Engine| kept(e, "Restoration-editor", "width").map(|v| v.to_number());
    // What the window keeps once the host's event is over.
    let next_turn = |e: &Engine| {
        if let Some(due) = e.next_timer_deadline() {
            e.advance_timers(due.max(e.now()));
        }
    };

    sys.resized(&e, win, [400.0, 250.0]);
    next_turn(&e);
    assert_eq!(width(&e), Some(400.0), "a resize as itself is kept");

    sys.resized(&e, win, [1440.0, 900.0]);
    sys.shown_as(&e, win, WindowShow::Maximized);
    next_turn(&e);
    assert_eq!(width(&e), Some(400.0), "the screen's size is not kept");
    assert_eq!(
        kept(&e, "Restoration-editor", "visibility").map(|v| v.to_number()),
        Some(4.0)
    );
    assert_eq!(e.take_log(), Vec::new());
}

#[test]
fn the_user_closing_a_window_asks_the_application() {
    let (e, _) = hosted();
    let main = load(&e, TWO);
    let tool = find(&e, main, "tool");
    let sys = WindowSystem::of(&e);
    call(&e, tool, "show");
    e.write_by_name(tool, "refuse", Value::Bool(true)).unwrap();

    assert!(!sys.request_close(&e, tool));
    assert_eq!(int(&e, tool, "asked"), 1);
    assert!(flag(&e, tool, "visible"));
    assert_eq!(sys.closed_count(), 0);

    e.write_by_name(tool, "refuse", Value::Bool(false)).unwrap();
    assert!(sys.request_close(&e, tool));
    assert!(!flag(&e, tool, "visible"));
    assert_eq!(sys.closed_count(), 1);

    // Hiding is not closing.
    call(&e, main, "hide");
    assert_eq!(sys.closed_count(), 1);
}

#[test]
fn what_is_no_property_reaches_the_host_as_a_request() {
    let (e, told) = hosted();
    let main = load(&e, TWO);
    let sys = WindowSystem::of(&e);
    let before = told.get();
    call(&e, main, "requestActivate");
    call(&e, main, "raise");
    call(&e, main, "lower");
    e.invoke_by_name(main, "alert", &[Value::Int(0)]).unwrap();
    call(&e, main, "update");
    assert!(told.get() > before);
    assert_eq!(
        sys.take_requests(),
        vec![
            (main, WindowRequest::Activate),
            (main, WindowRequest::Raise),
            (main, WindowRequest::Lower),
            (main, WindowRequest::Alert),
            (main, WindowRequest::Update),
        ]
    );
    assert!(sys.take_requests().is_empty());
}

#[test]
fn a_host_is_asked_to_move_or_resize_from_the_press() {
    let (e, _) = hosted();
    let main = load(&e, TWO);
    let sys = WindowSystem::of(&e);
    assert_eq!(call(&e, main, "startSystemMove"), Value::Bool(true));
    let resize = |edges: i32| {
        e.invoke_by_name(main, "startSystemResize", &[Value::Int(edges)])
            .unwrap()
    };
    // Qt.TopEdge | Qt.LeftEdge: a corner.
    assert_eq!(resize(1 | 2), Value::Bool(true));
    // No edge, opposite edges and bits that are no edge ask for nothing.
    for refused in [0, 1 | 8, 2 | 4, 16] {
        assert_eq!(resize(refused), Value::Bool(false), "{refused}");
    }
    let corner = ResizeEdges {
        top: true,
        left: true,
        right: false,
        bottom: false,
    };
    assert_eq!(
        sys.take_requests(),
        vec![
            (main, WindowRequest::StartMove),
            (main, WindowRequest::StartResize(corner))
        ]
    );
}

/// A title bar of the application's own tells the host it was
/// double-clicked; the host does the user's action (#1288).
#[test]
fn a_host_is_told_of_a_title_bar_double_click() {
    let (e, _) = hosted();
    let main = load(&e, TWO);
    let sys = WindowSystem::of(&e);
    assert_eq!(call(&e, main, "titleBarDoubleClicked"), Value::Bool(true));
    assert_eq!(
        sys.take_requests(),
        vec![(main, WindowRequest::TitleBarDoubleClick)]
    );
}

#[test]
fn a_modal_window_keeps_the_user_out_of_the_others() {
    let (e, _) = hosted();
    let main = load(&e, TWO);
    let tool = find(&e, main, "tool");
    let sys = WindowSystem::of(&e);
    assert!(!sys.blocked(&e, main), "the modal window is hidden");
    call(&e, tool, "show");
    assert!(
        sys.blocked(&e, main),
        "window modal over what it belongs to"
    );
    assert!(!sys.blocked(&e, tool));

    // Belonging to nothing, it blocks nothing; application modal, all.
    e.write_by_name(tool, "transientParent", Value::Null)
        .unwrap();
    assert!(!sys.blocked(&e, main));
    e.write_by_name(tool, "modality", Value::Int(2)).unwrap();
    assert!(sys.blocked(&e, main));
    call(&e, tool, "hide");
    assert!(!sys.blocked(&e, main));
}

#[test]
fn each_hosted_window_has_its_own_focus_and_the_active_one_gets_the_keys() {
    let (e, _) = hosted();
    let main = load(&e, TWO);
    let tool = find(&e, main, "tool");
    e.write_by_name(tool, "transientParent", Value::Null)
        .unwrap();
    call(&e, tool, "show");
    let mut main_scene = scene(&e, main);
    let mut tool_scene = scene(&e, tool);
    let (mi, ti) = (find(&e, main, "mainInput"), find(&e, main, "toolInput"));

    // A scene is active until its host says otherwise.
    assert!(flag(&e, mi, "activeFocus"));
    assert!(flag(&e, ti, "activeFocus"));
    assert!(flag(&e, main, "active") && flag(&e, tool, "active"));

    tool_scene.set_window_active(&e, false);
    assert!(flag(&e, mi, "activeFocus"));
    assert!(!flag(&e, ti, "activeFocus"));
    assert!(
        flag(&e, ti, "focus"),
        "it gets the keys back with the window"
    );
    assert!(flag(&e, main, "active"));
    assert!(!flag(&e, tool, "active"));
    assert_eq!(
        e.read_by_name(main, "activeFocusItem").as_object(),
        Some(mi)
    );
    assert_eq!(e.read_by_name(tool, "activeFocusItem").as_object(), None);

    main_scene.set_window_active(&e, false);
    tool_scene.set_window_active(&e, true);
    assert!(!flag(&e, main, "active"));
    assert!(flag(&e, tool, "active"));
    assert_eq!(
        e.read_by_name(tool, "activeFocusItem").as_object(),
        Some(ti)
    );
}

#[test]
fn a_window_is_active_with_the_window_that_belongs_to_it() {
    let (e, _) = hosted();
    let main = load(&e, TWO);
    let tool = find(&e, main, "tool");
    call(&e, tool, "show");
    let mut main_scene = scene(&e, main);
    let _tool_scene = scene(&e, tool);
    main_scene.set_window_active(&e, false);
    assert!(flag(&e, tool, "active"));
    assert!(flag(&e, main, "active"), "the keys are in its tool window");
}

#[test]
fn the_host_says_which_screens_there_are() {
    let (e, _) = hosted();
    let main = load(&e, TWO);
    let sys = WindowSystem::of(&e);
    // Before the host said anything there is one of 800 by 800.
    let first = e.read_by_name(main, "screen").as_object().unwrap();
    assert_eq!(int(&e, first, "width"), 800);

    let laptop = ScreenSpec {
        name: "eDP-1".into(),
        size: [1440.0, 900.0],
        position: [0.0, 0.0],
        scale: 2.0,
    };
    let desk = ScreenSpec {
        name: "DP-3".into(),
        size: [2560.0, 1440.0],
        position: [1440.0, 0.0],
        scale: 1.0,
    };
    sys.set_screens(&e, &[laptop.clone(), desk]);
    // The first display keeps its object and says the new things.
    assert_eq!(e.read_by_name(main, "screen").as_object(), Some(first));
    assert_eq!(int(&e, first, "width"), 1440);
    assert_eq!(e.read_by_name(first, "devicePixelRatio").to_number(), 2.0);
    assert_eq!(
        e.read_by_name(first, "name").to_js_string().as_str(),
        "eDP-1"
    );

    sys.set_window_screen(&e, main, 1);
    let second = e.read_by_name(main, "screen").as_object().unwrap();
    assert_ne!(second, first);
    assert_eq!(int(&e, second, "virtualX"), 1440);

    // The display goes: the window is on the first one again.
    sys.set_screens(&e, &[laptop]);
    assert_eq!(e.read_by_name(main, "screen").as_object(), Some(first));
}

/// An object in no window reads the primary display, and a binding on
/// it is evaluated again while the host is still saying what changed.
#[test]
fn what_is_in_no_window_follows_the_primary_screen() {
    let (e, _) = hosted();
    let root = load(
        &e,
        r#"
import QtQuick
QtObject {
    property int width: Screen.width
    property bool portrait: Screen.width < Screen.height
    property int turned: 0
    onPortraitChanged: turned++
}
"#,
    );
    assert_eq!(int(&e, root, "width"), 800);
    let tall = ScreenSpec {
        size: [1080.0, 1920.0],
        ..ScreenSpec::default()
    };
    WindowSystem::of(&e).set_screens(&e, &[tall]);
    assert_eq!(int(&e, root, "width"), 1080);
    assert!(flag(&e, root, "portrait"));
    assert_eq!(int(&e, root, "turned"), 1);
}

#[test]
fn a_binding_on_the_screen_follows_the_display_it_reads() {
    let (e, _) = hosted();
    // Not an item: its Screen is the primary display's, looked up again
    // as the display changes, by a binding something follows.
    let root = load(
        &e,
        r#"
import QtQuick
QtObject {
    property int w: Screen.width
    property string told: ""
    onWChanged: told += w + " "
}
"#,
    );
    assert_eq!(int(&e, root, "w"), 800);
    let laptop = ScreenSpec {
        size: [1440.0, 900.0],
        ..ScreenSpec::default()
    };
    WindowSystem::of(&e).set_screens(&e, &[laptop]);
    // As qml6, it is told of the first display as it starts.
    assert_eq!(
        e.read_by_name(root, "told").to_js_string().as_str(),
        "800 1440 "
    );
    assert_eq!(int(&e, root, "w"), 1440);
}

#[test]
fn the_application_says_what_the_host_says() {
    let (e, _) = hosted();
    let root = load(
        &e,
        r#"
import QtQuick
Item {
    property int state: Application.state
    property bool active: Application.active
    property int screens: Application.screens.length
    property int args: Application.arguments.length
}
"#,
    );
    let sys = WindowSystem::of(&e);
    // A list from the start: nothing was said of how the program was started.
    assert_eq!(int(&e, root, "args"), 0);
    assert_eq!(int(&e, root, "state"), 4);
    assert!(flag(&e, root, "active"));
    assert_eq!(int(&e, root, "screens"), 1);

    sys.set_application_state(&e, ApplicationState::Inactive);
    assert_eq!(int(&e, root, "state"), 2);
    assert!(!flag(&e, root, "active"));

    sys.set_screens(&e, &[ScreenSpec::default(), ScreenSpec::default()]);
    assert_eq!(int(&e, root, "screens"), 2);
    sys.set_screens(&e, &[ScreenSpec::default()]);
    assert_eq!(int(&e, root, "screens"), 1);
}

#[test]
fn the_application_s_direction_is_the_language_s() {
    let (e, _) = hosted();
    let root = load(
        &e,
        r#"
import QtQuick
Item {
    property int direction: Application.layoutDirection
    property int asked: Qt.application.layoutDirection
}
"#,
    );
    assert_eq!(int(&e, root, "direction"), 0);
    e.set_ui_language("ar");
    assert_eq!(int(&e, root, "direction"), 1, "Qt.RightToLeft");
    assert_eq!(int(&e, root, "asked"), 1, "the same object");
    e.set_ui_language("is_IS");
    assert_eq!(int(&e, root, "direction"), 0);
    assert_eq!(int(&e, root, "asked"), 0);
}

#[test]
fn a_window_that_died_is_no_longer_listed() {
    let (e, _) = hosted();
    let main = load(&e, TWO);
    let tool = find(&e, main, "tool");
    let sys = WindowSystem::of(&e);
    assert_eq!(sys.windows(&e).len(), 2);
    e.destroy_now(tool);
    assert_eq!(sys.windows(&e), vec![main]);
}

/// A root an application replaced (`ljos_quick::roots::replace_root`) is
/// destroyed when its window shows the new one, and deleted a turn later:
/// listed in between, it got a platform window of its own, empty, over
/// the one that showed the new root.
#[test]
fn a_window_that_is_going_is_no_longer_listed() {
    let (e, _) = hosted();
    let main = load(&e, TWO);
    let tool = find(&e, main, "tool");
    let sys = WindowSystem::of(&e);
    e.destroy(tool);
    assert!(e.is_alive(tool), "deleted with the deferred deletes");
    assert_eq!(sys.windows(&e), vec![main]);
}

/// Only what `destroy` was asked of is marked; what it owns goes with it.
#[test]
fn a_window_whose_owner_is_going_is_no_longer_listed() {
    let (e, _) = hosted();
    let main = load(&e, TWO);
    let tool = find(&e, main, "tool");
    e.destroy(main);
    assert!(e.is_alive(tool), "deleted with the deferred deletes");
    assert_eq!(WindowSystem::of(&e).windows(&e), vec![]);
}

#[test]
fn what_is_in_a_window_nothing_shows_is_not_hidden_itself() {
    // doc.qt.io/qt-6/qml-qtquick-item.html#visible-prop: an item is hidden
    // by an item above it, and a window is none.
    let e = engine();
    let driver = e.create_native(ljos_quick::Item::default(), None).unwrap();
    e.complete(driver).unwrap();
    use ljos_compiler::{Project, compile_file};
    let mut project = Project::new(ljos_front::QtTypeOracle);
    project.add(
        "Main",
        r#"
import QtQuick
Window {
    objectName: "w"
    width: 200; height: 100
    Item { objectName: "inside" }
}
"#,
    );
    let c = compile_file(&project, "Main").unwrap_or_else(|d| panic!("{d:?}"));
    let mut files = ljos_engine::MapSource::new();
    files.insert("Main", c.file);
    e.set_component_source(files);
    let w = e.create_from_url("Main", Some(driver), Vec::new()).unwrap();
    ljos_quick::add_data(&e, driver, w).unwrap();
    let _scene = scene(&e, driver);
    assert!(!flag(&e, w, "visible"), "the window is not shown");
    assert!(flag(&e, find(&e, w, "inside"), "visible"));
}

const SHOWN: &str = r#"
import QtQuick
import QtQuick.Controls
ApplicationWindow {
    id: main
    objectName: "main"
    width: 320; height: 240
    visible: true
    TextField { objectName: "mainInput"; focus: true }
    Window {
        id: tool
        objectName: "tool"
        width: 200; height: 100
        visible: true
        transientParent: null
        TextField { objectName: "toolInput"; focus: true }
    }
}
"#;

#[test]
fn a_window_that_is_shown_from_the_start_takes_the_keys_when_its_host_says_so() {
    let (e, _) = hosted();
    let main = load(&e, SHOWN);
    let tool = find(&e, main, "tool");
    let mut main_scene = scene(&e, main);
    let mut tool_scene = scene(&e, tool);
    let ti = find(&e, main, "toolInput");
    main_scene.set_window_active(&e, false);
    tool_scene.set_window_active(&e, false);
    assert!(!flag(&e, tool, "active"));
    tool_scene.set_window_active(&e, true);
    assert!(flag(&e, ti, "activeFocus"));
    assert!(flag(&e, tool, "active"));
    assert!(!flag(&e, main, "active"));
    // And the window it was declared in kept its own.
    tool_scene.set_window_active(&e, false);
    main_scene.set_window_active(&e, true);
    assert!(flag(&e, find(&e, main, "mainInput"), "activeFocus"));
    assert!(flag(&e, main, "active"));
    assert!(!flag(&e, tool, "active"));
}

const GRAB_THEN_OPEN: &str = r#"
import QtQuick
Window {
    id: main
    objectName: "main"
    width: 100; height: 100
    visible: true
    property var got: "not yet"
    Window {
        objectName: "shot"
        width: 40; height: 40
        visible: true
        Rectangle { id: src; width: 20; height: 10; color: "red" }
    }
    Window { id: after; objectName: "after"; width: 40; height: 40 }
    function grab() {
        src.grabToImage(r => { got = r.url; after.show() })
    }
}
"#;

/// A host drops the scene of a window while a grab of an item in it waits
/// for that scene's frame. The grab is settled empty, but its callback is
/// not run under the host while it drops the scene, where a window the
/// callback opens would come after the host listed its windows: it runs
/// where every callback after a frame runs, when the host wakes for the
/// engine's timers, and the host is told of the window it opens there.
#[test]
fn a_grab_whose_window_s_scene_goes_calls_back_where_the_host_frames() {
    let (e, told) = hosted();
    let main = load(&e, GRAB_THEN_OPEN);
    turn(&e);
    let shot = find(&e, main, "shot");
    let after = find(&e, main, "after");
    let mut main_scene = scene(&e, main);
    let shot_scene = scene(&e, shot);
    // The scene that stays keeps the engine's timers, as a host's root
    // window does.
    main_scene.take_timer_wake(&e);
    ljos_drive::settle_at(&e, &mut main_scene, Time::ZERO).unwrap();
    assert!(!main_scene.needs_frame(), "the main window rests");

    call(&e, main, "grab");
    let sys = WindowSystem::of(&e);
    let before = told.get();
    drop(shot_scene);
    assert_eq!(
        e.read_by_name(main, "got").to_js_string().to_string(),
        "not yet",
        "no script runs while the host drops a scene"
    );
    assert_eq!(told.get(), before, "nothing changed under the host");
    assert!(!flag(&e, after, "visible"));
    assert!(main_scene.needs_frame(), "the engine wakes the host");

    // As a host that wakes at the engine's next deadline.
    let due = e.next_timer_deadline().expect("the callback is due");
    e.advance_timers(due);
    // An empty result: its url names no picture.
    assert_eq!(e.read_by_name(main, "got").to_js_string().to_string(), "");
    assert!(told.get() > before, "the host heard of the window");
    assert!(sys.windows(&e).contains(&after));
    assert!(sys.spec(&e, after).is_some_and(|s| s.visible), "it shows");
    ljos_drive::settle_at(&e, &mut main_scene, Time::ZERO).unwrap();
    assert_eq!(e.next_timer_deadline(), None, "nothing is scheduled");
}

/// Bring All to Front, chosen in the system's menu bar, asks the host to
/// raise each window that is shown: the windows are left as they are and
/// the item is not triggered, since the system did what it names (#1286).
#[test]
fn bring_all_to_front_raises_every_shown_window() {
    use slotmap::Key;
    let (e, _) = hosted();
    let main = load(
        &e,
        r#"
import QtQuick
import QtQuick.Controls.Basic
import Ljos
ApplicationWindow {
    id: app
    objectName: "main"
    width: 200; height: 100; visible: true
    property int triggers: 0
    property var frontItem: front
    menuBar: MenuBar {
        Menu {
            title: "Window"
            MenuItem {
                id: front
                text: "Bring All to Front"
                SystemMenu.role: SystemMenu.BringAllToFrontRole
                onTriggered: app.triggers++
            }
        }
    }
    Window { objectName: "shown"; width: 100; height: 100; visible: true }
    Window { objectName: "hidden"; width: 100; height: 100 }
}
"#,
    );
    turn(&e);
    let shown = find(&e, main, "shown");
    let front = e
        .read_by_name(main, "frontItem")
        .as_object()
        .expect("the item");
    let sys = WindowSystem::of(&e);
    sys.take_requests();

    assert!(ljos_controls::system_menu::choose(
        &e,
        front.data().as_ffi()
    ));

    let mut raised: Vec<ObjectId> = sys
        .take_requests()
        .into_iter()
        .filter(|(_, what)| *what == WindowRequest::Raise)
        .map(|(win, _)| win)
        .collect();
    raised.sort();
    let mut want = vec![main, shown];
    want.sort();
    assert_eq!(raised, want);
    assert_eq!(int(&e, main, "visibility"), 2);
    assert_eq!(int(&e, main, "triggers"), 0);
}

/// Whether the last picture of `s` shows an item of this size.
fn draws(s: &QuickScene, width: f64, height: f64) -> bool {
    s.snapshot().is_some_and(|snap| {
        snap.items
            .iter()
            .any(|i| i.size == kurbo::Size::new(width, height) && i.list.is_some())
    })
}

const CONTAINED: &str = r#"
import QtQuick
Window {
    objectName: "main"
    width: 200; height: 100; visible: true
    Item { objectName: "holder" }
    Window { id: shown; objectName: "shown"; Rectangle { width: 17; height: 9; color: "red" } }
    WindowContainer { objectName: "box"; window: shown; width: 30; height: 25 }
}
"#;

/// The host moved a window out of its container into another item, and
/// then the container gave it back: no parent changes as it is let go.
#[test]
fn a_window_let_go_where_it_stays_is_a_window_of_its_own() {
    let e = engine();
    let main = load(&e, CONTAINED);
    let (holder, shown, container) = (
        find(&e, main, "holder"),
        find(&e, main, "shown"),
        find(&e, main, "box"),
    );
    let mut s = scene(&e, main);
    ljos_quick::set_parent_item(&e, shown, Some(holder)).unwrap();
    e.write_by_name(holder, "visible", Value::Bool(false))
        .unwrap();
    ljos_drive::settle_at(&e, &mut s, Time::from_millis(20)).unwrap();
    assert!(!draws(&s, 17.0, 9.0), "contained, it goes with its holder");
    e.write_by_name(container, "window", Value::Null).unwrap();
    ljos_drive::settle_at(&e, &mut s, Time::from_millis(40)).unwrap();
    assert_eq!(e.visual_parent(shown), Some(holder));
    assert!(draws(&s, 17.0, 9.0), "let go, it does not");
}

#[test]
fn a_hosted_window_let_go_is_a_tree_of_its_own_wherever_it_was() {
    let (e, _) = hosted();
    let main = load(&e, CONTAINED);
    let (holder, shown, container) = (
        find(&e, main, "holder"),
        find(&e, main, "shown"),
        find(&e, main, "box"),
    );
    let sys = WindowSystem::of(&e);
    assert_eq!(sys.windows(&e), vec![main]);
    ljos_quick::set_parent_item(&e, shown, Some(holder)).unwrap();
    e.write_by_name(container, "window", Value::Null).unwrap();
    assert_eq!(e.visual_parent(shown), None);
    assert_eq!(sys.windows(&e).len(), 2);
}

/// An item only pictures show (a `Texture.sourceItem` in no window) holds
/// a window: qml6 shows that window, and the picture leaves it out.
#[test]
fn a_window_in_an_item_only_pictures_show_is_drawn() {
    let e = engine();
    let main = load(
        &e,
        r#"
import QtQuick
Rectangle {
    objectName: "main"
    width: 200; height: 100
    property Item source: Item {
        width: 40; height: 40
        Rectangle { width: 13; height: 11; color: "blue" }
        Window {
            visible: true; width: 17; height: 9
            Rectangle { width: 17; height: 9; color: "red" }
        }
    }
}
"#,
    );
    let source = e.read_by_name(main, "source").as_object().expect("an item");
    let mut s = scene(&e, main);
    assert!(!draws(&s, 17.0, 9.0), "nothing shows the source yet");
    let area = ljos_quick::PictureArea::Bounds;
    ljos_quick::item_picture(&e, main, source, area);
    ljos_drive::settle_at(&e, &mut s, Time::from_millis(20)).unwrap();
    assert!(draws(&s, 17.0, 9.0), "the window is drawn");
    assert!(!draws(&s, 13.0, 11.0), "the rest of the source is not");
}

const SWAPPED: &str = r#"
import QtQuick
Item {
    id: top
    // As a test's TestCase: what is above a window does not hide it.
    visible: false
    width: 300; height: 300
    property int shown: 0
    property int unseen: 0
    property int beside: 0
    Window {
        objectName: "win"
        width: 100; height: 100
        onFrameSwapped: top.shown++
        Rectangle { objectName: "box"; width: 10; height: 10; color: "red" }
    }
    Window {
        objectName: "hidden"
        width: 100; height: 100
        onFrameSwapped: top.unseen++
        Rectangle { width: 10; height: 10; color: "red" }
    }
    Window {
        objectName: "other"
        x: 150; width: 100; height: 100
        visible: true
        onFrameSwapped: top.beside++
        Rectangle { width: 10; height: 10; color: "blue" }
    }
}
"#;

/// Without a host the scene's picture is each window's: a window hears
/// `frameSwapped` when what it shows changed, and no other does, whatever
/// is above it.
#[test]
fn a_window_no_host_shows_hears_of_its_own_pictures() {
    let e = engine();
    let mut stage = ljos_drive::Stage::new(&e, 400.0, 400.0);
    let top = load(&e, SWAPPED);
    stage.scene.set_root(&e, top).unwrap();
    stage.drive().settle().unwrap();
    let (win, hidden) = (find(&e, top, "win"), find(&e, top, "hidden"));
    let count = |name| int(&e, top, name);
    assert_eq!(count("shown"), 0, "not shown yet");
    assert_eq!(count("beside"), 1, "shown from the start");

    // A period after `other`'s picture, as on a screen: no time passed
    // since it.
    e.write_by_name(win, "visible", Value::Bool(true)).unwrap();
    stage.drive().settle().unwrap();
    assert_eq!(count("shown"), 0, "not before the next period");
    stage.drive().advance(20).unwrap();
    assert_eq!(count("shown"), 1, "its first picture");
    assert_eq!(count("beside"), 1, "nothing of it changed");

    stage.drive().advance(500).unwrap();
    assert_eq!(count("shown"), 1, "no picture at rest");

    let box_ = find(&e, win, "box");
    let seen = |obj| flag(&e, obj, "visible");
    assert!(
        !seen(top) && seen(win) && seen(box_),
        "the item above hides no window"
    );
    e.write_by_name(box_, "width", Value::Int(40)).unwrap();
    stage.drive().advance(100).unwrap();
    assert_eq!(count("shown"), 2, "what it shows changed");
    assert_eq!(count("beside"), 1, "another window's change");

    call(&e, win, "update");
    stage.drive().advance(100).unwrap();
    assert_eq!(count("shown"), 3, "update() asks for one");

    call(&e, hidden, "update");
    stage.drive().advance(1).unwrap();
    assert_eq!(count("unseen"), 0, "a hidden window draws nothing");
    assert_eq!(count("shown"), 3);
    assert_eq!(count("beside"), 1);
    // The turn that told no one paces nothing: the next picture is told
    // of at once, not a period after it.
    e.write_by_name(box_, "width", Value::Int(50)).unwrap();
    stage.drive().advance(1).unwrap();
    assert_eq!(count("shown"), 4, "not held back by a hidden window");

    stage.drive().advance(100).unwrap();
    e.write_by_name(win, "visible", Value::Bool(false)).unwrap();
    stage.drive().advance(100).unwrap();
    e.write_by_name(win, "visible", Value::Bool(true)).unwrap();
    stage.drive().advance(100).unwrap();
    assert_eq!(count("shown"), 5, "shown again, a picture again");
}

/// A handler that changes the window it is told of draws once a display
/// period, as on a screen, and the scene still comes to rest between.
#[test]
fn a_window_that_draws_on_each_picture_draws_once_a_period() {
    let e = engine();
    let mut stage = ljos_drive::Stage::new(&e, 400.0, 400.0);
    let top = load(
        &e,
        r#"
import QtQuick
Window {
    id: win
    width: 100; height: 100
    visible: true
    property int shown: 0
    onFrameSwapped: shown++
    Rectangle { width: win.shown % 50 + 1; height: 10; color: "red" }
}
"#,
    );
    stage.scene.set_root(&e, top).unwrap();
    stage.drive().settle().unwrap();
    let first = int(&e, top, "shown");
    assert!(first >= 1, "{first}");
    stage.drive().advance(1000).unwrap();
    let second = int(&e, top, "shown") - first;
    assert!((50..=70).contains(&second), "{second} pictures in a second");
}

/// A picture is told of a period after the last, and is then asked
/// again: a window a `WindowContainer` took in since is an item of the
/// container's window, no window of its own to tell.
#[test]
fn a_window_a_container_took_in_is_not_told_of_its_own_picture() {
    let e = engine();
    let mut stage = ljos_drive::Stage::new(&e, 400.0, 400.0);
    let top = load(
        &e,
        r#"
import QtQuick
Item {
    id: top
    width: 300; height: 300
    property int shown: 0
    WindowContainer { objectName: "holder"; width: 100; height: 100 }
    Window {
        objectName: "win"
        width: 100; height: 100
        visible: true
        onFrameSwapped: top.shown++
        Rectangle { objectName: "box"; width: 10; height: 10; color: "red" }
    }
}
"#,
    );
    stage.scene.set_root(&e, top).unwrap();
    stage.drive().settle().unwrap();
    let (win, holder) = (find(&e, top, "win"), find(&e, top, "holder"));
    assert_eq!(int(&e, top, "shown"), 1, "its first picture");

    // The picture is made now and told of a period later.
    e.write_by_name(find(&e, win, "box"), "width", Value::Int(40))
        .unwrap();
    stage.drive().settle().unwrap();
    e.write_by_name(holder, "window", Value::Object(win))
        .unwrap();
    stage.drive().advance(100).unwrap();
    assert_eq!(int(&e, top, "shown"), 1, "taken in before it was told");
}

/// `update()` asks the scene that shows the window for a picture; a
/// window no scene shows has none to be told of.
#[test]
fn update_is_answered_by_a_picture_that_holds_the_window() {
    let e = engine();
    let mut stage = ljos_drive::Stage::new(&e, 400.0, 400.0);
    let top = load(
        &e,
        r#"
import QtQuick
Item {
    id: top
    property int shown: 0
    property int away: 0
    Item {
        objectName: "stage"
        width: 300; height: 300
        Window {
            objectName: "win"
            width: 100; height: 100
            visible: true
            onFrameSwapped: top.shown++
        }
    }
    Window {
        objectName: "elsewhere"
        width: 100; height: 100
        visible: true
        onFrameSwapped: top.away++
    }
}
"#,
    );
    stage.scene.set_root(&e, find(&e, top, "stage")).unwrap();
    stage.drive().settle().unwrap();
    stage.drive().advance(100).unwrap();
    assert_eq!(int(&e, top, "shown"), 1, "its first picture");
    assert_eq!(int(&e, top, "away"), 0, "no scene shows it");

    call(&e, find(&e, top, "elsewhere"), "update");
    stage.drive().advance(100).unwrap();
    assert_eq!(int(&e, top, "away"), 0, "no picture holds it");

    call(&e, find(&e, top, "win"), "update");
    stage.drive().advance(100).unwrap();
    assert_eq!(int(&e, top, "shown"), 2, "the picture it asked for");
}

/// A window goes by its own say only while it is a window of its own:
/// taken in by a container, it can be seen as the container can, though it
/// was declared in it all along, and given back it goes by its own say
/// again. Its items read visible and enabled throughout, as on Qt.
#[test]
fn a_window_taken_in_goes_by_its_container() {
    let e = engine();
    let mut stage = ljos_drive::Stage::new(&e, 400.0, 400.0);
    let top = load(
        &e,
        r#"
import QtQuick
Item {
    width: 300; height: 300
    WindowContainer {
        objectName: "holder"
        width: 100; height: 100
        visible: false
        enabled: false
        Window {
            objectName: "win"
            width: 100; height: 100
            visible: true
            Rectangle { objectName: "box"; width: 10; height: 10 }
        }
    }
}
"#,
    );
    stage.scene.set_root(&e, top).unwrap();
    stage.drive().settle().unwrap();
    let (holder, win) = (find(&e, top, "holder"), find(&e, top, "win"));
    let box_ = find(&e, win, "box");
    let on = || flag(&e, box_, "visible") && flag(&e, box_, "enabled");
    assert!(on() && on_screen(&e, box_), "a window of its own");

    e.write_by_name(holder, "window", Value::Object(win))
        .unwrap();
    stage.drive().settle().unwrap();
    assert!(on() && !on_screen(&e, box_), "a window of the container");

    e.write_by_name(holder, "window", Value::Null).unwrap();
    stage.drive().settle().unwrap();
    assert!(on() && !on_screen(&e, box_), "as its container left it");
    call(&e, win, "show");
    assert!(on() && on_screen(&e, box_), "its own again");
}

/// The items of a hidden window read `visible: true`, so what runs by it
/// runs on; none of it may wake the host while nobody can see it.
#[test]
fn a_hidden_window_wakes_nobody() {
    for (what, item) in [
        (
            "an animation",
            "Rectangle { id: r; width: 9; height: 9; NumberAnimation on x { running: r.visible; \
             from: 0; to: 50; duration: 100; loops: Animation.Infinite } }",
        ),
        (
            "a busy indicator",
            "BusyIndicatorImpl { width: 40; height: 40; running: true; pen: \"red\"; fill: \"red\" }",
        ),
        (
            "a cursor",
            "TextInput { width: 40; text: \"a\"; cursorVisible: true }",
        ),
    ] {
        let e = engine();
        let mut stage = ljos_drive::Stage::new(&e, 400.0, 400.0);
        let top = load(
            &e,
            &format!(
                "import QtQuick\nimport QtQuick.Controls.Basic.impl\nWindow {{\n\
                 visible: true; width: 300; height: 300\n\
                 Window {{ objectName: \"win\"; width: 100; height: 100\n{item} }}\n}}"
            ),
        );
        stage.scene.set_root(&e, top).unwrap();
        stage.drive().settle().unwrap();
        let win = find(&e, top, "win");
        assert!(!wakes(&e, &mut stage), "{what} in a window never shown");

        call(&e, win, "show");
        stage.drive().settle().unwrap();
        assert!(wakes(&e, &mut stage), "{what} in a shown window");

        call(&e, win, "hide");
        stage.drive().settle().unwrap();
        assert!(!wakes(&e, &mut stage), "{what} in a window hidden again");
    }
}

/// Whether the scene, at rest, asks to be woken.
fn wakes(e: &Engine, stage: &mut ljos_drive::Stage) -> bool {
    let out = stage.scene.frame(e, e.now());
    stage.scene.needs_frame() || out.next_wake.is_some()
}

/// `on_screen` asked in an effect is asked again as the window, and not
/// the item, changes.
#[test]
fn on_screen_follows_the_windows_an_item_is_in() {
    let e = engine();
    let top = load(
        &e,
        r#"
import QtQuick
Window {
    visible: true
    Window {
        objectName: "win"
        Item { objectName: "plain" }
    }
    Item {
        objectName: "holder"
        visible: false
        Window {
            visible: true
            Item { objectName: "deep" }
        }
    }
}
"#,
    );
    turn(&e);
    let _s = scene(&e, top);
    let seen = |name: &str| {
        let item = find(&e, top, name);
        let told = Rc::new(Cell::new((false, 0)));
        let t = told.clone();
        e.effect_in(item, move |e| t.set((on_screen(e, item), t.get().1 + 1)))
            .unwrap();
        told
    };
    let (plain, deep) = (seen("plain"), seen("deep"));
    assert_eq!(plain.get(), (false, 1));
    assert_eq!(deep.get(), (true, 1), "a window of its own");

    let win = find(&e, top, "win");
    call(&e, win, "show");
    assert_eq!(plain.get(), (true, 2));
    call(&e, win, "hide");
    assert_eq!(plain.get(), (false, 3));

    let holder = find(&e, top, "holder");
    e.write_by_name(holder, "visible", Value::Bool(true))
        .unwrap();
    assert_eq!(
        deep.get(),
        (true, 1),
        "it never asked what its window is in"
    );
}

/// A turn whose window was hidden after its picture was made tells no
/// one, and so paces nothing: another window's next picture is told of
/// at once, not a display period after that turn.
#[test]
fn a_turn_that_told_no_one_holds_back_no_picture() {
    let e = engine();
    let mut stage = ljos_drive::Stage::new(&e, 400.0, 400.0);
    let top = load(
        &e,
        r#"
import QtQuick
Item {
    id: top
    width: 300; height: 300
    property int shown: 0
    property int beside: 0
    Window {
        objectName: "win"
        width: 100; height: 100
        visible: true
        onFrameSwapped: top.shown++
        Rectangle { objectName: "box"; width: 10; height: 10; color: "red" }
    }
    Window {
        objectName: "other"
        x: 150; width: 100; height: 100
        visible: true
        onFrameSwapped: top.beside++
        Rectangle { objectName: "otherBox"; width: 10; height: 10; color: "blue" }
    }
}
"#,
    );
    stage.scene.set_root(&e, top).unwrap();
    stage.drive().settle().unwrap();
    let (win, other) = (find(&e, top, "win"), find(&e, top, "other"));
    let count = |name| int(&e, top, name);
    assert_eq!((count("shown"), count("beside")), (1, 1), "first pictures");

    // Its picture is made within the period, so it is told a period
    // after the last; it is hidden before that turn, which tells no one.
    e.write_by_name(find(&e, win, "box"), "width", Value::Int(40))
        .unwrap();
    stage.drive().settle().unwrap();
    e.write_by_name(win, "visible", Value::Bool(false)).unwrap();
    stage.drive().advance(20).unwrap();
    assert_eq!(count("shown"), 1, "hidden before it was told");

    // A period has passed since the last window was told: the next
    // picture is told of at once. Paced from the turn that told no one,
    // it would wait most of another period.
    e.write_by_name(find(&e, other, "otherBox"), "width", Value::Int(40))
        .unwrap();
    stage.drive().settle().unwrap();
    stage.drive().advance(1).unwrap();
    assert_eq!(
        count("beside"),
        2,
        "not held back by the turn that told no one"
    );
}

/// A window in a hidden item of another window is drawn on its own there
/// and told of its own pictures, and the window around it is not. Taken in
/// by a container it is part of that window, which is told instead, and
/// given back it is told again.
#[test]
fn a_window_in_an_item_hears_of_its_own_pictures_and_the_one_around_it_does_not() {
    let e = engine();
    let mut stage = ljos_drive::Stage::new(&e, 400.0, 400.0);
    let main = load(
        &e,
        r#"
import QtQuick
Window {
    id: main
    width: 300; height: 300
    visible: true
    property int around: 0
    property int inside: 0
    onFrameSwapped: around++
    Item {
        visible: false
        Window {
            objectName: "win"
            width: 100; height: 100
            visible: true
            onFrameSwapped: main.inside++
            Rectangle { objectName: "box"; width: 17; height: 9; color: "red" }
        }
    }
    WindowContainer { objectName: "holder"; width: 100; height: 100 }
}
"#,
    );
    stage.scene.set_root(&e, main).unwrap();
    stage.drive().settle().unwrap();
    stage.drive().advance(100).unwrap();
    let (win, holder) = (find(&e, main, "win"), find(&e, main, "holder"));
    let box_ = find(&e, win, "box");
    let count = |name| int(&e, main, name);
    assert_eq!((count("around"), count("inside")), (1, 1), "first pictures");
    assert!(draws(&stage.scene, 17.0, 9.0), "drawn, its item hidden");

    // Which of the two hear of a change in the window.
    let mut told = |width: i32| {
        let before = (count("around"), count("inside"));
        e.write_by_name(box_, "width", Value::Int(width)).unwrap();
        stage.drive().advance(100).unwrap();
        assert!(draws(&stage.scene, f64::from(width), 9.0));
        (count("around") - before.0, count("inside") - before.1)
    };
    assert_eq!(told(20), (0, 1), "a window of its own");
    assert_eq!(told(21), (0, 1), "each picture of it");
    let give = |window| e.write_by_name(holder, "window", window).unwrap();
    give(Value::Object(win));
    told(22);
    assert_eq!(told(23), (1, 0), "an item of the window around it");
    give(Value::Null);
    told(24);
    assert_eq!(told(25), (0, 1), "its own again");
}

/// Two windows are due in one turn, and each one's handler destroys the
/// item the other is declared in: whichever is told first takes the other
/// with it, which hears nothing more.
#[test]
fn a_window_whose_owner_an_earlier_handler_destroyed_is_not_told() {
    let e = engine();
    let mut stage = ljos_drive::Stage::new(&e, 400.0, 400.0);
    let top = load(
        &e,
        r#"
import QtQuick
Item {
    id: top
    width: 300; height: 300
    property int told: 0
    Item {
        objectName: "left"
        Window {
            objectName: "leftWin"
            width: 100; height: 100
            visible: true
            onFrameSwapped: top.told++
        }
    }
    Item {
        objectName: "right"
        Window {
            objectName: "rightWin"
            x: 150; width: 100; height: 100
            visible: true
            onFrameSwapped: top.told++
        }
    }
}
"#,
    );
    for (win, other) in [("leftWin", "right"), ("rightWin", "left")] {
        let (win, other) = (find(&e, top, win), find(&e, top, other));
        let swapped = e.signal_index(win, "frameSwapped").unwrap();
        e.connect(win, swapped, move |e, _| {
            e.destroy(other);
        })
        .unwrap();
    }
    stage.scene.set_root(&e, top).unwrap();
    stage.drive().settle().unwrap();
    stage.drive().advance(100).unwrap();
    assert_eq!(int(&e, top, "told"), 1);
}

/// A window put in a scene once its picture was composed is not in that
/// picture, though the scene's root is above it by then: it hears of the
/// next one, which holds it.
#[test]
fn a_window_hears_of_no_picture_made_before_it_joined_the_scene() {
    let e = engine();
    let mut stage = ljos_drive::Stage::new(&e, 400.0, 400.0);
    let top = load(
        &e,
        r#"
import QtQuick
Item {
    id: top
    width: 300; height: 300
    property int shown: 0
    property Item away: Item {
        Window {
            id: win
            objectName: "win"
            width: 100; height: 100
            visible: true
            onFrameSwapped: top.shown++
        }
    }
    function take() { win.parent = top; return "red" }
    // What an item draws is read once a picture shows the item.
    Rectangle { width: 10; height: 10; color: top.take() }
}
"#,
    );
    let away = e.read_by_name(top, "away").as_object().expect("an item");
    let win = find(&e, away, "win");
    stage.scene.set_root(&e, top).unwrap();
    let now = stage.drive().now();
    stage.scene.frame(&e, now);
    assert_eq!(e.visual_parent(win), Some(top), "put there by the frame");
    assert!(
        stage.scene.node_of(win).is_none(),
        "after the scene took its items in"
    );
    e.advance_timers(e.now());
    assert_eq!(int(&e, top, "shown"), 0, "the picture was without it");

    stage.drive().advance(100).unwrap();
    assert_eq!(int(&e, top, "shown"), 1, "the first that holds it");
}

const WAITING: &str = r#"
import QtQuick
Window {
    id: main
    width: 300; height: 300; visible: true
    property bool wanted: true
    function tell() { inner.visible = true }
    Window {
        objectName: "outer"
        width: 100; height: 100
        Window {
            id: inner
            objectName: "inner"
            visible: main.wanted; width: 60; height: 40
            Rectangle { width: 17; height: 9; color: "red" }
        }
    }
}
"#;

/// A write is one, though its window waits to be shown: it takes the
/// place of the binding that was there.
#[test]
fn what_a_waiting_window_is_told_takes_the_place_of_its_binding() {
    for told in [false, true] {
        let e = engine();
        let mut stage = ljos_drive::Stage::new(&e, 400.0, 400.0);
        let main = load(&e, WAITING);
        stage.scene.set_root(&e, main).unwrap();
        stage.drive().settle().unwrap();
        let (outer, inner) = (find(&e, main, "outer"), find(&e, main, "inner"));
        if told {
            call(&e, main, "tell");
        }
        assert!(!flag(&e, inner, "visible"), "it waits");
        e.write_by_name(main, "wanted", Value::Bool(false)).unwrap();
        call(&e, outer, "show");
        stage.drive().settle().unwrap();
        assert_eq!(flag(&e, inner, "visible"), told);
    }
}

/// A host is given a window that waits once the window it belongs to is
/// there, not before, and nothing polls for that.
#[test]
fn a_host_is_told_of_a_waiting_window_after_the_one_it_belongs_to() {
    let (e, told) = hosted();
    let main = load(&e, WAITING);
    let (outer, inner) = (find(&e, main, "outer"), find(&e, main, "inner"));
    let sys = WindowSystem::of(&e);
    let given = |win| sys.spec(&e, win).is_some_and(|s| s.visible);
    assert!(!given(inner));
    assert_eq!(
        e.next_timer_deadline(),
        None,
        "nothing is due while it waits"
    );

    call(&e, outer, "show");
    assert!(given(outer) && !given(inner), "a turn later");
    let before = told.get();
    turn(&e);
    assert!(given(inner));
    assert!(told.get() > before, "the host heard of it");
    assert_eq!(e.next_timer_deadline(), None, "nothing is due after");
}

/// The turn that would show the windows that wait finds the window they
/// belong to hidden again.
#[test]
fn a_window_shown_and_hidden_in_one_turn_shows_none_that_wait_for_it() {
    let (e, _) = hosted();
    let main = load(&e, WAITING);
    let (outer, inner) = (find(&e, main, "outer"), find(&e, main, "inner"));
    call(&e, outer, "show");
    call(&e, outer, "hide");
    turn(&e);
    assert!(!flag(&e, inner, "visible"));
}

/// What a window in a container is told holds for a turn: then it is what
/// its container is again, and at rest.
#[test]
fn a_window_in_a_container_has_its_own_say_for_a_turn() {
    for (container, method) in [(true, "hide"), (false, "show")] {
        let (e, _) = hosted();
        let main = load(
            &e,
            &format!(
                "import QtQuick\nWindow {{ visible: true; width: 200; height: 100\n\
                 Window {{ id: held; objectName: \"held\"; width: 30; height: 25 }}\n\
                 WindowContainer {{ visible: {container}; window: held }} }}"
            ),
        );
        let held = find(&e, main, "held");
        assert_eq!(flag(&e, held, "visible"), container);
        assert_eq!(e.next_timer_deadline(), None, "at rest");
        call(&e, held, method);
        assert_eq!(flag(&e, held, "visible"), !container, "{method}");
        turn(&e);
        assert_eq!(flag(&e, held, "visible"), container, "as its container");
        assert_eq!(e.next_timer_deadline(), None, "at rest again");
    }
}

/// With no host the scene draws the root it was given, a `Window` that is
/// not shown too. A hidden window declared in it is not taken for it
/// (#1698).
#[test]
fn only_the_scene_s_own_root_is_drawn_without_being_shown() {
    for top in ["Item", "Window"] {
        let e = engine();
        let mut stage = ljos_drive::Stage::new(&e, 400.0, 400.0);
        let root = load(
            &e,
            &format!(
                "import QtQuick\n{top} {{ width: 300; height: 300\n\
                 Rectangle {{ width: 13; height: 11; color: \"blue\" }}\n\
                 Item {{ Window {{ objectName: \"win\"; width: 100; height: 100\n\
                 Rectangle {{ width: 17; height: 9; color: \"red\" }} }} }} }}"
            ),
        );
        stage.scene.set_root(&e, root).unwrap();
        stage.drive().settle().unwrap();
        let win = find(&e, root, "win");
        assert!(draws(&stage.scene, 13.0, 11.0), "{top}: the root");
        assert!(!draws(&stage.scene, 17.0, 9.0), "{top}: never shown");
        call(&e, win, "show");
        stage.drive().settle().unwrap();
        assert!(draws(&stage.scene, 17.0, 9.0), "{top}: shown");
        call(&e, win, "hide");
        stage.drive().settle().unwrap();
        assert!(!draws(&stage.scene, 17.0, 9.0), "{top}: hidden again");
    }
}

#[test]
fn a_modal_popup_keeps_the_shortcuts_of_its_own_scene_only() {
    let e = engine();
    let main = load(
        &e,
        r#"
import QtQuick
import QtQuick.Controls.Basic
Item {
    id: main
    width: 400; height: 400
    property int fired: 0
    property int besideFired: 0
    Shortcut { sequence: "Ctrl+K"; onActivated: main.fired += 1 }
    property Item second: Item {
        width: 400; height: 400
        Shortcut { sequence: "Ctrl+J"; onActivated: main.besideFired += 1 }
        Window {
            visible: true
            width: 100; height: 100
            Popup { objectName: "popup"; modal: true; visible: true; width: 50; height: 50 }
        }
    }
}
"#,
    );
    let second = (e.read_by_name(main, "second").as_object()).expect("the second scene's root");
    let mut first_scene = scene(&e, main);
    let mut second_scene = scene(&e, second);
    let popup = find(&e, second, "popup");
    assert!(flag(&e, popup, "opened"));

    let ctrl = |k: i32| KeyEvent::press(k).with_modifiers(Modifiers::CONTROL);
    let (j, k) = (key::A + 9, key::A + 10);
    first_scene.key_event(&e, &ctrl(k));
    assert_eq!(
        int(&e, main, "fired"),
        1,
        "a popup of another scene is open"
    );
    second_scene.key_event(&e, &ctrl(j));
    assert_eq!(int(&e, main, "besideFired"), 0, "the popup is modal");

    call(&e, popup, "close");
    ljos_drive::settle_at(&e, &mut second_scene, Time::ZERO).unwrap();
    assert!(!flag(&e, popup, "visible"));
    second_scene.key_event(&e, &ctrl(j));
    assert_eq!(int(&e, main, "besideFired"), 1);
}
