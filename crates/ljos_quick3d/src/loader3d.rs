//! `Loader3D`: a node that makes one node from a `Component` or a file,
//! as `Loader` makes an item, and lets it go when it is switched off or
//! told to load something else.
//!
//! It is a `Loader` in all but what it holds: it loads now or in the
//! background, gives `setSource`'s properties to what it makes, says how
//! the load went in the same `Status`, and is the boundary of what it
//! made (`ljos::loader`). What it made is its child, in its `data`, so it
//! moves with it; the scene leaves a node out while it is still being
//! made ([`crate::source`]).

use ljos::ljos_engine::{Migrate, WriteKind};
use ljos::loader::{self, CarriedCall, LoaderRun, Loads, loader_status};
use ljos::prelude::*;

use ljos::item::Item;

use crate::{Node, Object3D};

/// `Loader3D` (QtQuick3D).
#[derive(Debug, LjosObject)]
#[ljos(
    module = "QtQuick3D",
    name = "Loader3D",
    extends = Node,
    enums = ljos::loader::loader_enums
)]
pub struct Loader3D {
    #[ljos(base)]
    pub node: Node,
    #[ljos(notify)]
    pub source: Url,
    #[ljos(notify, reset, object = "Component")]
    pub source_component: Option<ObjectId>,
    #[ljos(notify)]
    pub active: bool,
    #[ljos(notify)]
    pub asynchronous: bool,
    #[ljos(notify, readonly, object = "Object3D")]
    pub item: Option<ObjectId>,
    /// `ljos::loader::loader_status`.
    #[ljos(notify, readonly, enumeration = "Status")]
    pub status: i32,
    /// 0 while there is nothing to load or the node is being made, 1 once
    /// it is made or has failed.
    #[ljos(notify, readonly)]
    pub progress: f64,
    #[ljos(skip)]
    run: LoaderRun,
}

impl Default for Loader3D {
    fn default() -> Self {
        Self {
            node: Node::default(),
            source: Url::default(),
            source_component: None,
            active: true,
            asynchronous: false,
            item: None,
            status: loader_status::NULL,
            progress: 0.0,
            run: LoaderRun::default(),
        }
    }
}

#[ljos_impl]
impl Loader3D {
    #[ljos(signal)]
    fn loaded();

    #[ljos(on_complete)]
    fn completed(cx: &Cx) -> Result<(), EngineError> {
        loader::watch::<Loader3D>(cx)?;
        loader::start::<Loader3D>(cx);
        Ok(())
    }

    /// `setSource(source, properties)`: loads `source` and gives the new
    /// node `properties` before it completes. They are used again when the
    /// Loader3D is switched off and on.
    #[ljos(invokable, name = "setSource")]
    fn set_source(cx: &Cx, source: Url, properties: Value) {
        loader::set_source::<Loader3D>(cx, source, properties);
    }
}

impl Loads for Loader3D {
    const NAME: &'static str = "Loader3D";
    const SOURCE: PropIndex = Loader3D::SOURCE.index;
    const SOURCE_COMPONENT: PropIndex = Loader3D::SOURCE_COMPONENT.index;
    const ACTIVE: PropIndex = Loader3D::ACTIVE.index;
    const ASYNCHRONOUS: PropIndex = Loader3D::ASYNCHRONOUS.index;
    const ITEM: PropIndex = Loader3D::ITEM.index;
    const STATUS: PropIndex = Loader3D::STATUS.index;
    const PROGRESS: PropIndex = Loader3D::PROGRESS.index;

    fn run(&mut self) -> &mut LoaderRun {
        &mut self.run
    }

    fn run_ref(&self) -> &LoaderRun {
        &self.run
    }

    fn forget_item(&mut self) {
        self.item = None;
    }

    fn detach(e: &Engine, me: ObjectId, obj: ObjectId) {
        // Out of the list the scene walks now; destroyed at the next frame.
        let _ = e.list_remove(me, Object3D::DATA.index, obj);
        if e.is::<Item>(obj) {
            let _ = e.write(obj, Item::PARENT.index, Value::Null, WriteKind::Host);
        }
    }
}

impl Migrate for Loader3D {
    const VERSION: u32 = 1;
    type State = CarriedCall;

    fn snapshot(engine: &Engine, obj: ObjectId) -> Option<CarriedCall> {
        loader::snapshot::<Loader3D>(engine, obj)
    }

    fn migrate(
        engine: &Engine,
        obj: ObjectId,
        _from: u32,
        state: CarriedCall,
    ) -> Result<(), String> {
        loader::migrate::<Loader3D>(engine, obj, state)
    }
}

/// The node a Loader3D shows: its item once it is made, nothing while it
/// is made in the background.
pub(crate) fn shown(e: &Engine, obj: ObjectId) -> bool {
    !e.has_half_made() || !e.is_half_made(obj)
}

pub(crate) fn register(engine: &Engine) {
    loader::register_loader::<Loader3D>(engine);
}
