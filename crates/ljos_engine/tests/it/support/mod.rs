//! QML test harness: compiles source strings with `ljos_compiler` and runs
//! them on an engine with small `QtQuick`-named test types. The real
//! QtQuick lives in `ljos_quick`; these stand-ins keep the engine's tests
//! independent of it.

#![allow(dead_code)]

use std::rc::Rc;
use std::sync::Arc;

use ljos_compiler::{Project, compile_file};
use ljos_engine::{
    Color, Cx, Engine, EngineError, LjosList, LjosObject, LjosType, LogEntry, LogLevel, MapSource,
    ObjectId, QtObject, Value, ljos_impl,
};
use ljos_front::QtTypeOracle;
use ljos_runtime::{Clock, Time, VirtualClock};

#[derive(Debug, Default, LjosObject)]
#[ljos(module = "QtQuick", name = "Item", extends = QtObject, default = "data")]
pub struct Item {
    #[ljos(base)]
    pub object: QtObject,
    #[ljos(notify)]
    pub x: f64,
    #[ljos(notify)]
    pub y: f64,
    #[ljos(notify)]
    pub width: f64,
    #[ljos(notify)]
    pub height: f64,
    #[ljos(notify)]
    pub visible: bool,
    #[ljos(notify, list, append = item_data_append, holds = "QtObject")]
    pub data: LjosList,
    #[ljos(notify, list, holds = "Item")]
    pub children: LjosList,
    #[ljos(list, holds = "QtObject")]
    pub resources: LjosList,
}

/// Items become visual children; anything else is a resource.
fn item_data_append(cx: &Cx, child: ObjectId) -> Result<(), EngineError> {
    let e = cx.engine;
    let is_item = e
        .meta_of(child)
        .is_some_and(|m| m.inherits(Item::static_meta()));
    if is_item {
        e.list_push(cx.this, Item::CHILDREN.index, child)?;
        e.set_visual_parent(child, Some(cx.this))?;
    } else {
        e.list_push(cx.this, Item::RESOURCES.index, child)?;
    }
    e.list_push(cx.this, Item::DATA.index, child)
}

#[ljos_impl]
impl Item {
    #[ljos(on_complete)]
    fn completed(cx: &Cx) -> Result<(), EngineError> {
        // A native completion hook runs before any onCompleted handler.
        let _ = cx;
        Ok(())
    }
}

#[derive(Debug, Default, LjosObject)]
#[ljos(name = "QQuickPen", uncreatable)]
pub struct Pen {
    #[ljos(notify)]
    pub width: f64,
    #[ljos(notify)]
    pub color: Color,
}

#[derive(Debug, Default, LjosObject)]
#[ljos(module = "QtQuick", name = "Rectangle", extends = Item)]
pub struct Rectangle {
    #[ljos(base)]
    pub item: Item,
    #[ljos(notify)]
    pub color: Color,
    #[ljos(notify)]
    pub radius: f64,
    #[ljos(group)]
    pub border: Pen,
}

/// A fresh engine with QtQuick test types and a virtual clock at 0.
pub struct Harness {
    pub engine: Engine,
    pub clock: Arc<VirtualClock>,
}

pub fn engine() -> Harness {
    let engine = Engine::new();
    engine.register_module(ljos_engine::module!("QtQuick" 2.0 => [Item, Rectangle]));
    let clock = Arc::new(VirtualClock::new());
    engine.set_clock(Rc::new(clock.clone()));
    Harness { engine, clock }
}

impl Harness {
    /// Compiles `files` (`("Main", source)`, or `("Main.ljos", source)` for
    /// one in Ljós's API) and makes them loadable.
    pub fn files(&self, files: &[(&str, &str)]) {
        self.engine.set_component_source(compile(files));
    }

    /// Compiles `source` as `Main.qml` and creates it.
    pub fn load(&self, source: &str) -> ObjectId {
        self.files(&[("Main", source)]);
        self.engine
            .create_from_url("Main", None, Vec::new())
            .expect("Main.qml creates")
    }

    /// Compiles `source` as `Main.ljos`, in Ljós's API, and creates it.
    pub fn load_ljos(&self, source: &str) -> ObjectId {
        self.files(&[("Main.ljos", source)]);
        self.engine
            .create_from_url("Main", None, Vec::new())
            .expect("Main.ljos creates")
    }

    /// The first object (depth first from `root`) whose objectName is
    /// `name`.
    pub fn find(&self, root: ObjectId, name: &str) -> ObjectId {
        find(&self.engine, root, name).unwrap_or_else(|| panic!("no object named {name}"))
    }

    /// The property as native code reads it: an array a script holds in
    /// a `var` is a list of what it holds now.
    pub fn get(&self, obj: ObjectId, prop: &str) -> Value {
        self.engine.plain(&self.engine.read_by_name(obj, prop))
    }

    pub fn num(&self, obj: ObjectId, prop: &str) -> f64 {
        self.get(obj, prop).to_number()
    }

    /// Assigns from JavaScript, as `obj.prop = value` would.
    pub fn set(&self, obj: ObjectId, prop: &str, value: Value) {
        self.engine.write_by_name(obj, prop, value).expect("write");
    }

    /// Lets `ms` milliseconds of application time pass.
    pub fn pass_ms(&self, ms: u64) {
        // In steps, as a host wakes at each deadline.
        let end = self.clock.now() + std::time::Duration::from_millis(ms);
        loop {
            match self.engine.next_timer_deadline() {
                Some(t) if t <= end => {
                    self.clock.set(t);
                    self.engine.advance_timers(t);
                }
                _ => break,
            }
        }
        self.clock.set(end);
        self.engine.advance_timers(end);
    }

    /// Console output and warnings so far, as text.
    pub fn log(&self) -> Vec<String> {
        self.engine
            .take_log()
            .into_iter()
            .map(|e| e.message)
            .collect()
    }

    pub fn log_entries(&self) -> Vec<LogEntry> {
        self.engine.take_log()
    }

    pub fn warnings(&self) -> Vec<String> {
        self.engine
            .take_log()
            .into_iter()
            .filter(|e| e.level >= LogLevel::Warning)
            .map(|e| e.message)
            .collect()
    }
}

pub fn find(engine: &Engine, root: ObjectId, name: &str) -> Option<ObjectId> {
    let mut stack = vec![root];
    while let Some(o) = stack.pop() {
        if engine.read_by_name(o, "objectName").to_js_string().as_str() == name {
            return Some(o);
        }
        let mut kids = engine.children(o);
        kids.reverse();
        stack.extend(kids);
    }
    None
}

/// Compiles each of `files`: a key without an extension is a `.qml` file,
/// one that ends in `.ljos` is in Ljós's API. The extension alone says which
/// (docs/DIALECT.md §4.23), and the file loads by its key without it.
pub fn compile(files: &[(&str, &str)]) -> MapSource {
    let mut project = Project::new(QtTypeOracle);
    let keys: Vec<&str> = files
        .iter()
        .map(|(k, s)| match k.strip_suffix(".ljos") {
            Some(key) => {
                project.add_ljos(key, *s);
                key
            }
            None => {
                project.add(k, *s);
                *k
            }
        })
        .collect();
    let mut source = MapSource::new();
    for k in keys {
        let c = compile_file(&project, k).unwrap_or_else(|d| panic!("{k}: {d:?}"));
        assert!(!c.has_errors(), "{k}: {:?}", c.diagnostics);
        source.insert(k, c.file);
    }
    source
}

pub fn time_ms(ms: u64) -> Time {
    Time::from_millis(ms)
}
