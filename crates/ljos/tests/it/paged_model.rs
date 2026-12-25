//! A list model that reads its rows a page at a time, as a remote listing
//! or a long log is written: a view that reaches its last row asks for
//! more after it has laid its rows out, once for however many passes
//! reached the end before it asked.

use std::cell::{Cell, RefCell};
use std::ops::Range;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use ljos::item::kurbo;
use ljos::prelude::*;
use ljos_quick::QuickScene;
use ljos_runtime::{Clock as _, VirtualClock};

#[derive(Default)]
struct Log {
    total: usize,
    page: usize,
    /// Read the page at once, rather than 100 ms later.
    at_once: bool,
    read: Cell<usize>,
    /// The rows whose role `shown` is false.
    hidden: Range<usize>,
    fetches: Cell<u32>,
    /// How many listen to the model.
    heard_by: Cell<i32>,
    listeners: ModelListeners,
}

/// The model as the engine holds it; the test keeps the `Rc<Log>`.
struct Paged(Rc<Log>);

impl Log {
    fn read_page(&self, engine: &Engine) {
        let first = self.read.get();
        let count = self.page.min(self.total - first);
        self.read.set(first + count);
        let change = ModelChange::RowsInserted { first, count };
        self.listeners.emit(engine, &change);
    }
}

impl ItemModel for Paged {
    fn row_count(&self) -> usize {
        self.0.read.get()
    }

    fn role_names(&self) -> Vec<Atom> {
        vec![Atom::intern("line"), Atom::intern("shown")]
    }

    fn data(&self, _: &Engine, row: usize, role: &str) -> Value {
        match role {
            "shown" => Value::Bool(!self.0.hidden.contains(&row)),
            _ => Value::from(format!("line {row}").as_str()),
        }
    }

    // Says so even while a page is on the way: the view must not ask
    // again for every pass before it is read.
    fn can_fetch_more(&self) -> bool {
        self.0.read.get() < self.0.total
    }

    fn fetch_more(&self, engine: &Engine) {
        self.0.fetches.set(self.0.fetches.get() + 1);
        if self.0.at_once {
            self.0.read_page(engine);
            return;
        }
        let me = self.0.clone();
        engine.call_at(engine.now() + Duration::from_millis(100), move |engine| {
            me.read_page(engine);
        });
    }

    fn subscribe(&self, listener: ModelListener) -> u64 {
        self.0.heard_by.set(self.0.heard_by.get() + 1);
        self.0.listeners.add(listener)
    }

    fn unsubscribe(&self, id: u64) {
        self.0.heard_by.set(self.0.heard_by.get() - 1);
        self.0.listeners.remove(id);
    }
}

#[derive(Debug, Default, LjosObject)]
#[ljos(module = "Example", name = "Lines")]
pub struct Lines {}

#[ljos_impl]
impl Lines {}

const MAIN: &str = r#"
import QtQuick
import Example
Item {
    property alias lines: l
    property alias view: lv
    Lines { id: l }
    ListView {
        id: lv; width: 100; height: 100; cacheBuffer: 0
        delegate: Item { width: 100; height: 20; required property string line }
    }
    function show() { lv.model = l }
}
"#;

struct App {
    engine: Engine,
    clock: Arc<VirtualClock>,
    // A model's new rows are laid out when the scene is next polished, so
    // a pass must polish as a frame does.
    scene: RefCell<QuickScene>,
    root: ObjectId,
    view: ObjectId,
}

impl App {
    fn new(log: &Rc<Log>) -> Self {
        Self::of(log, MAIN)
    }

    fn of(log: &Rc<Log>, main: &str) -> Self {
        let engine = ljos::engine();
        let clock = Arc::new(VirtualClock::new());
        engine.set_clock(Rc::new(Arc::clone(&clock)));
        engine.register_module(ljos::module!("Example" 1.0 => [Lines]));
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("Main.qml"), main).unwrap();
        let source = ljos::dev::compile_dir_with(dir.path(), &engine).unwrap();
        let root = ljos::create_root(&engine, source, "Main").unwrap();
        let lines = engine.read_by_name(root, "lines").as_object().unwrap();
        let view = engine.read_by_name(root, "view").as_object().unwrap();
        engine
            .set_object_model(lines, Some(Rc::new(Paged(log.clone()))))
            .unwrap();
        engine.invoke_by_name(root, "show", &[]).unwrap();
        let mut scene = QuickScene::new(kurbo::Size::new(100.0, 100.0));
        scene.set_root(&engine, root).unwrap();
        Self {
            engine,
            clock,
            scene: RefCell::new(scene),
            root,
            view,
        }
    }

    fn pass_ms(&self, ms: u64) {
        self.clock.set(self.clock.now() + Duration::from_millis(ms));
        self.engine.advance_timers(self.clock.now());
        self.scene.borrow_mut().lay_out(&self.engine);
    }

    fn end(&self) {
        self.engine
            .invoke_by_name(self.view, "positionViewAtEnd", &[])
            .unwrap();
    }

    fn count(&self) -> i32 {
        self.engine.read_by_name(self.view, "count").to_number() as i32
    }
}

#[test]
fn a_list_view_asks_once_for_however_many_passes_reach_the_end() {
    let log = Rc::new(Log {
        total: 50,
        page: 20,
        ..Log::default()
    });
    let app = App::new(&log);
    // The view asks after its pass, not in it.
    assert_eq!(log.fetches.get(), 0);
    // More passes that reach the end before it asks.
    for h in [120.0, 140.0, 100.0] {
        let h = Value::from(h);
        app.engine.write_by_name(app.view, "height", h).unwrap();
    }
    app.pass_ms(0);
    assert_eq!(log.fetches.get(), 1);
    app.pass_ms(100);
    assert_eq!(app.count(), 20);
    // The view does not reach row 19, so it does not ask.
    app.pass_ms(200);
    assert_eq!((log.fetches.get(), app.count()), (1, 20));

    app.engine
        .invoke_by_name(app.view, "positionViewAtEnd", &[])
        .unwrap();
    app.pass_ms(0);
    assert_eq!(log.fetches.get(), 2);
    app.pass_ms(100);
    assert_eq!(app.count(), 40);
}

#[test]
fn a_model_that_reads_at_once_fills_the_view_and_no_more() {
    let log = Rc::new(Log {
        total: 50,
        page: 2,
        at_once: true,
        ..Log::default()
    });
    let app = App::new(&log);
    for _ in 0..10 {
        app.pass_ms(0);
    }
    // Five rows fill the view; a page more is read only while the last
    // row read is in sight.
    let count = app.count();
    assert!((5..=8).contains(&count), "{count} rows");
    assert_eq!(log.fetches.get() as i32, count / 2);
}

/// [`MAIN`] with `between` between the lines and the view.
fn with(between: &str) -> String {
    let main = MAIN.replace("import Example", "import QtQml.Models\nimport Example");
    let main = main.replace("lv.model = l", "between.model = l; lv.model = between");
    let line = "Lines { id: l }";
    main.replace(line, &format!("{line}\n    {between}"))
}

const PROXY: &str = "SortFilterProxyModel { id: between }";
const DELEGATES: &str = "DelegateModel { id: between; delegate: lv.delegate }";
const SHOWN: &str = r#"SortFilterProxyModel {
        id: between; filters: [ ValueFilter { roleName: "shown"; value: true } ]
    }"#;

#[test]
fn a_model_behind_another_is_read_on() {
    for between in [PROXY, DELEGATES] {
        let log = Rc::new(Log {
            total: 50,
            page: 20,
            ..Log::default()
        });
        let app = App::of(&log, &with(between));
        app.pass_ms(0);
        app.pass_ms(100);
        assert_eq!(app.count(), 20, "{between}");
        app.end();
        app.pass_ms(0);
        app.pass_ms(100);
        assert_eq!((log.fetches.get(), app.count()), (2, 40), "{between}");
    }
}

#[test]
fn a_page_that_brings_no_row_is_followed_by_the_next() {
    // The last of the two has its rows through the first.
    let behind = |last: &str| {
        let first = SHOWN.replace("id: between;", "id: some; model: l;");
        with(&format!("{first}\n    {last}")).replace("between.model = l;", "between.model = some;")
    };
    for main in [
        with(SHOWN),
        behind(DELEGATES),
        behind(PROXY),
        with(SHOWN).replace("ListView {", "TableView {").replace(
            "cacheBuffer: 0",
            "property int count: rows; columnWidthProvider: () => 100; rowHeightProvider: () => 20; \
             function positionViewAtEnd() { contentY = 20 * rows - 100 }",
        ),
    ] {
        for at_once in [false, true] {
            // First the page at the end of the rows, then the first page of all.
            for hidden in [20..60, 0..20] {
                let log = Rc::new(Log {
                    total: 100,
                    page: 20,
                    at_once,
                    hidden: hidden.clone(),
                    ..Log::default()
                });
                let app = App::of(&log, &main);
                let case = format!("{main}\nat once: {at_once}, hidden: {hidden:?}");
                for _ in 0..4 {
                    app.pass_ms(0);
                    app.pass_ms(100);
                }
                assert_eq!(app.count(), 20, "{case}");
                if hidden.start == 0 {
                    assert_eq!(log.fetches.get(), 2, "{case}");
                    continue;
                }
                assert_eq!(log.fetches.get(), 1, "{case}");
                app.end();
                for _ in 0..4 {
                    app.pass_ms(0);
                    app.pass_ms(100);
                }
                // Two pages with nothing to show, and the one after them.
                assert_eq!((log.fetches.get(), app.count()), (4, 40), "{case}");
            }
        }
    }
}

#[test]
fn a_view_away_from_the_end_is_not_laid_out_for_rows_it_does_not_show() {
    let log = Rc::new(Log {
        total: 100,
        page: 20,
        hidden: 20..60,
        ..Log::default()
    });
    let app = App::of(&log, &with(SHOWN));
    app.pass_ms(0);
    app.pass_ms(100);
    app.pass_ms(0);
    // Somebody else reads the next page.
    log.read_page(&app.engine);
    for _ in 0..4 {
        app.pass_ms(100);
    }
    assert_eq!((log.fetches.get(), app.count()), (1, 20));
}

#[test]
fn a_read_asked_of_one_source_is_not_made_on_the_next() {
    let main = with(PROXY).replace(
        "Lines { id: l }",
        "Lines { id: l }\n    property alias others: o\n    Lines { id: o }",
    );
    let main = main.replace(
        "function show()",
        "function change() {
        lv.positionViewAtEnd(); between.model = o; lv.positionViewAtBeginning()
    }
    function show()",
    );
    let lines = |read| {
        Rc::new(Log {
            total: 100,
            page: 20,
            read: Cell::new(read),
            ..Log::default()
        })
    };
    // The next one has rows past the end of the view, or has none yet.
    for (read, asked) in [(20, 0), (0, 1)] {
        let (log, next) = (lines(20), lines(read));
        let app = App::of(&log, &main);
        let others = app.engine.read_by_name(app.root, "others");
        let model: Rc<dyn ItemModel> = Rc::new(Paged(next.clone()));
        app.engine
            .set_object_model(others.as_object().unwrap(), Some(model))
            .unwrap();
        app.pass_ms(0);
        assert_eq!(log.fetches.get(), 0);
        app.engine.invoke_by_name(app.root, "change", &[]).unwrap();
        for _ in 0..4 {
            app.pass_ms(0);
            app.pass_ms(100);
        }
        assert_eq!((log.fetches.get(), next.fetches.get()), (0, asked));
        assert_eq!(app.count(), 20);
    }
}

#[test]
fn a_view_that_goes_no_longer_hears_of_the_rows_behind_its_proxy() {
    let log = Rc::new(Log {
        total: 100,
        page: 20,
        hidden: 0..100,
        ..Log::default()
    });
    let app = App::of(&log, &with(SHOWN));
    app.pass_ms(0);
    // The proxy, and the view behind it.
    assert_eq!(log.heard_by.get(), 2);
    app.engine.destroy(app.view);
    app.pass_ms(0);
    assert_eq!(log.heard_by.get(), 1);
}
