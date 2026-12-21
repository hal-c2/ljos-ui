//! `import Fixtures`: native types an application would register, for
//! scenarios about what the engine does with such types. No scenario that
//! does not import the module sees them.

use std::sync::Arc;

use ljos::prelude::*;
use ljos_engine::{
    Engine, EngineError, LjosObject, LogLevel, MapSource, ObjectId, ScopedEvent, Version,
    ljos_singleton,
};
use ljos_ir::CompiledFile;
use ljos_quick3d::{ComponentType, Geometry, PrimitiveType, Semantic};

/// One for each window (`features/language/singletons-per-window.feature`).
#[derive(Debug, Default, LjosObject)]
#[ljos(module = "Fixtures", name = "Document")]
#[ljos_singleton(scope = "window")]
pub(super) struct Document {
    #[ljos(notify)]
    pub title: String,
}

/// One for the engine.
#[derive(Debug, Default, LjosObject)]
#[ljos(module = "Fixtures", name = "Session")]
#[ljos_singleton]
pub(super) struct Session {
    #[ljos(notify)]
    pub title: String,
}

/// Setters that do more than store their value, as a WRITE function in Qt
/// may (`features/language/property-setter-writes-others.feature`).
#[derive(Debug, Default, LjosObject)]
#[ljos(module = "Fixtures", name = "Browser", extends = QtObject)]
pub(super) struct Browser {
    #[ljos(base)]
    object: QtObject,
    /// Clears `error` on every write and counts it in `visits`.
    #[ljos(notify, write = Self::keep_root)]
    root_path: String,
    #[ljos(notify)]
    error: String,
    /// Kept at 3 or below by a setter of its own.
    #[ljos(notify, write = Self::keep_visits)]
    visits: i32,
    /// Clears `error` on every write.
    #[ljos(notify, write = Self::keep_zoom)]
    zoom: f64,
    /// Tries to write itself, and logs what it is told.
    #[ljos(notify, write = Self::keep_depth)]
    depth: i32,
}

impl Browser {
    fn keep_root(cx: &Cx, path: String) -> Option<String> {
        cx.set(Self::ERROR, String::new()).ok()?;
        let visits = cx.with(|b: &Self| b.visits).ok()?;
        cx.set(Self::VISITS, visits + 1).ok()?;
        Some(path)
    }

    fn keep_visits(&self, v: i32) -> Option<i32> {
        Some(v.min(3))
    }

    fn keep_zoom(cx: &Cx, zoom: f64) -> Option<f64> {
        cx.set(Self::ERROR, String::new()).ok()?;
        Some(zoom)
    }

    fn keep_depth(cx: &Cx, depth: i32) -> Option<i32> {
        if let Err(e) = cx.set(Self::DEPTH, depth + 1) {
            cx.engine.log(LogLevel::Warning, "qml", e.to_string());
        }
        Some(depth)
    }
}

/// A type with `var` properties and no base, one of them with a setter of
/// its own (`features/components/loader-initial-property-child-bindings.feature`).
#[derive(Debug, LjosObject)]
#[ljos(module = "Fixtures", name = "Holder")]
pub(super) struct Holder {
    /// Counts its writes in `writes`, a moment after each, as a setter
    /// that hands its work to the event loop does.
    #[ljos(notify, write = Self::keep_held)]
    held: Value,
    #[ljos(notify)]
    writes: i32,
    #[ljos(notify)]
    view: Value,
}

impl Default for Holder {
    fn default() -> Self {
        Holder {
            held: Value::Null,
            writes: 0,
            view: Value::Null,
        }
    }
}

impl Holder {
    fn keep_held(cx: &Cx, held: Value) -> Option<Value> {
        let obj = cx.this;
        cx.engine.call_at(cx.engine.now(), move |engine| {
            let writes = engine.with(obj, |h: &Self| h.writes).unwrap_or(0);
            let _ = engine.set_internal(obj, Self::WRITES, writes + 1);
        });
        Some(held)
    }
}

/// A geometry an application provides (`features/quick3d/custom-geometry.feature`):
/// a flat disc of `corners` corners and `radius`, around its origin and
/// facing +Z, as a triangle fan with no indices and no normals.
#[derive(Debug, LjosObject)]
#[ljos(module = "Fixtures", name = "Fan", extends = Geometry)]
pub(super) struct Fan {
    #[ljos(base)]
    geometry: Geometry,
    #[ljos(notify, change = Self::rebuild)]
    corners: i32,
    #[ljos(notify, change = Self::rebuild)]
    radius: f64,
}

impl Default for Fan {
    fn default() -> Self {
        Fan {
            geometry: Geometry::default(),
            corners: 6,
            radius: 50.0,
        }
    }
}

impl Fan {
    fn rebuild(cx: &Cx, _: PropIndex) {
        let (Ok(corners), Ok(radius)) = (cx.get(Self::CORNERS), cx.get(Self::RADIUS)) else {
            return;
        };
        let rim = (0..corners.max(0)).flat_map(|k| {
            let a = std::f32::consts::TAU * k as f32 / corners as f32;
            let (s, c) = a.sin_cos();
            [radius as f32 * c, radius as f32 * s, 0.0]
        });
        let mut data: Vec<f32> = vec![0.0; 3];
        data.extend(rim);
        // The fan runs round the rim and shuts on its first corner.
        if corners >= 3 {
            data.extend([radius as f32, 0.0, 0.0]);
        }
        let _ = cx.with_mut(|f: &mut Fan| {
            let g = &mut f.geometry;
            g.clear();
            g.set_vertex_data(data.iter().flat_map(|v| v.to_le_bytes()).collect());
            g.set_stride(12);
            g.add_attribute(Semantic::Position, 0, ComponentType::F32);
            g.set_primitive_type(PrimitiveType::TriangleFan);
        });
        Geometry::update(cx.engine, cx.this);
    }
}

/// A square 100 units across, around its origin and facing +Z, with two
/// UV sets (`features/quick3d/uv-sets.feature`): the first puts every
/// corner in the top left quadrant of a picture, the second spreads the
/// whole picture over it, its top at the square's top. A geometry's v runs
/// up the picture.
#[derive(Debug, Default, LjosObject)]
#[ljos(module = "Fixtures", name = "TwoUvSquare", extends = Geometry)]
pub(super) struct TwoUvSquare {
    #[ljos(base)]
    geometry: Geometry,
}

#[ljos_impl]
impl TwoUvSquare {
    #[ljos(on_complete)]
    fn completed(cx: &Cx) -> Result<(), EngineError> {
        let corners = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)];
        let data: Vec<f32> = corners
            .iter()
            .flat_map(|&(x, y): &(f32, f32)| {
                [
                    50.0 * x,
                    50.0 * y,
                    0.0,
                    0.25,
                    0.75,
                    (x + 1.0) / 2.0,
                    (1.0 + y) / 2.0,
                ]
            })
            .collect();
        let indices: [u16; 6] = [0, 1, 2, 0, 2, 3];
        cx.with_mut(|s: &mut TwoUvSquare| {
            let g = &mut s.geometry;
            g.clear();
            g.set_vertex_data(data.iter().flat_map(|v| v.to_le_bytes()).collect());
            g.set_index_data(indices.iter().flat_map(|i| i.to_le_bytes()).collect());
            g.set_stride(28);
            g.add_attribute(Semantic::Position, 0, ComponentType::F32);
            g.add_attribute(Semantic::TexCoord0, 12, ComponentType::F32);
            g.add_attribute(Semantic::TexCoord1, 20, ComponentType::F32);
            g.add_attribute(Semantic::Index, 0, ComponentType::U16);
            g.set_primitive_type(PrimitiveType::Triangles);
        })?;
        Geometry::update(cx.engine, cx.this);
        Ok(())
    }
}

/// A strip 20 units wide and 100 tall, from its origin up and facing +Z,
/// for a skin of two joints (`features/quick3d/skinning.feature`): its
/// bottom and middle follow the first joint, its top the second.
#[derive(Debug, Default, LjosObject)]
#[ljos(module = "Fixtures", name = "Strip", extends = Geometry)]
pub(super) struct Strip {
    #[ljos(base)]
    geometry: Geometry,
}

#[ljos_impl]
impl Strip {
    #[ljos(on_complete)]
    fn completed(cx: &Cx) -> Result<(), EngineError> {
        let mut data = Vec::new();
        for (y, joint) in [(0.0f32, 0u32), (50.0, 0), (100.0, 1)] {
            for x in [-10.0f32, 10.0] {
                for v in [x, y, 0.0, 0.0, 0.0, 1.0] {
                    data.extend(v.to_le_bytes());
                }
                for j in [joint, 0, 0, 0] {
                    data.extend(j.to_le_bytes());
                }
                for w in [1.0f32, 0.0, 0.0, 0.0] {
                    data.extend(w.to_le_bytes());
                }
            }
        }
        let indices: [u16; 12] = [0, 1, 3, 0, 3, 2, 2, 3, 5, 2, 5, 4];
        cx.with_mut(|s: &mut Strip| {
            let g = &mut s.geometry;
            g.clear();
            g.set_vertex_data(data);
            g.set_index_data(indices.iter().flat_map(|i| i.to_le_bytes()).collect());
            g.set_stride(56);
            g.add_attribute(Semantic::Position, 0, ComponentType::F32);
            g.add_attribute(Semantic::Normal, 12, ComponentType::F32);
            g.add_attribute(Semantic::Joint, 24, ComponentType::U32);
            g.add_attribute(Semantic::Weight, 40, ComponentType::F32);
            g.add_attribute(Semantic::Index, 0, ComponentType::U16);
            g.set_primitive_type(PrimitiveType::Triangles);
        })?;
        Geometry::update(cx.engine, cx.this);
        Ok(())
    }
}

/// A `Document` the application made itself, titled `title`.
pub(super) fn document(engine: &Engine, title: &str) -> Result<ObjectId, EngineError> {
    engine.create_native(
        Document {
            title: title.to_owned(),
        },
        None,
    )
}

/// The title of the `Document` `obj`.
pub(super) fn title(engine: &Engine, obj: ObjectId) -> Result<String, EngineError> {
    engine.with::<Document, _>(obj, |d| d.title.clone())
}

pub(super) fn register(engine: &Engine) {
    engine.register_singleton::<Document>("Fixtures", Version::new(1, 0));
    engine.register_singleton::<Session>("Fixtures", Version::new(1, 0));
    engine.register_module(
        ljos::module!("Fixtures" 1.0 => [Browser, Holder, Fan, TwoUvSquare, Strip]),
    );
    register_files(engine);
}

/// The types of the module a library writes in QML, as a style writes its
/// controls: what a scenario learns of such a type whose file does not
/// load (`features/components/library-types-that-do-not-load.feature`).
/// Each is the file's key, its text, and whether the library carries it
/// compiled for an IR version this engine does not read, as a library
/// built before the engine was would.
const LIBRARY: &[(&str, &str, bool)] = &[
    // A binding only the JavaScript engine runs, so a program built
    // without it cannot load the file.
    (
        "Fixtures/Matcher",
        "import QtQuick\nItem {\n    property bool matched: /^a+$/.test(\"aaa\")\n}\n",
        false,
    ),
    ("Fixtures/Stale", "import QtQuick\nItem { }\n", true),
];

fn register_files(engine: &Engine) {
    // Compiled once: every scenario's engine registers the module.
    static COMPILED: std::sync::OnceLock<Vec<(&str, Arc<CompiledFile>)>> =
        std::sync::OnceLock::new();
    let compiled = COMPILED.get_or_init(|| {
        let mut project = ljos_compiler::Project::new(ljos_front::QtTypeOracle);
        for (key, source, _) in LIBRARY {
            project.add(key, *source);
        }
        LIBRARY
            .iter()
            .map(|(key, _, stale)| {
                let c = ljos_compiler::compile_file(&project, key)
                    .unwrap_or_else(|d| panic!("the fixture {key} does not compile: {d:?}"));
                assert!(!c.has_errors(), "the fixture {key}: {:?}", c.diagnostics);
                let mut file = c.file;
                if *stale {
                    file.version = 0;
                }
                (*key, Arc::new(file))
            })
            .collect()
    });
    let mut library = MapSource::new();
    for (key, file) in compiled {
        library.insert(*key, file.clone());
    }
    engine.add_component_library(library);
    for (key, _) in compiled {
        if let Err(e) = engine.register_file_type("Fixtures", Version::new(1, 0), key) {
            panic!("the fixture {key}: {e}");
        }
    }
}

/// What a scenario reads in the log: when a window's `Document` is made
/// and when it goes.
pub(super) fn log_documents(engine: &Engine) {
    engine.on_scoped_singleton(|e, s| {
        if s.is::<Document>() {
            let said = match s.event {
                ScopedEvent::Made => "Document made",
                ScopedEvent::Dropped => "Document dropped",
            };
            e.log(LogLevel::Info, "", said);
        }
    });
}
