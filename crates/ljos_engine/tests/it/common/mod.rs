//! Test types: an Item-like base, a Rectangle-like derived type with a
//! group, signals and methods, and an attached type.

#![allow(dead_code)]

use ljos_engine::{Color, Cx, EngineError, LjosObject, ljos_impl};

#[derive(Debug, Default, LjosObject)]
#[ljos(module = "Test", name = "Item", default = "data")]
pub struct Item {
    #[ljos(notify)]
    pub x: f64,
    #[ljos(notify)]
    pub y: f64,
    #[ljos(notify)]
    pub width: f64,
    #[ljos(notify)]
    pub height: f64,
    #[ljos(notify, readonly)]
    pub implicit_width: f64,
    #[ljos(notify)]
    pub visible: bool,
    /// Not a property.
    #[ljos(skip)]
    pub layout_passes: u32,
}

#[derive(Debug, Default, LjosObject)]
#[ljos(name = "Border", uncreatable)]
pub struct Border {
    #[ljos(notify)]
    pub width: f64,
    #[ljos(notify)]
    pub color: Color,
}

#[derive(Debug, Default, LjosObject)]
#[ljos(module = "Test", name = "Rectangle", extends = Item)]
pub struct Rectangle {
    #[ljos(base)]
    pub item: Item,
    #[ljos(notify)]
    pub color: Color,
    #[ljos(notify)]
    pub radius: f64,
    #[ljos(group)]
    pub border: Border,
    #[ljos(rename = "antialiasing")]
    pub smooth_edges: bool,
    #[ljos(skip)]
    pub completed_runs: u32,
}

#[ljos_impl]
impl Rectangle {
    #[ljos(signal)]
    fn clicked(x: f64, y: f64);

    #[ljos(signal, name = "doubleClicked")]
    fn double_click();

    /// Reads fields only: borrows the struct.
    #[ljos(invokable)]
    fn area(&self) -> f64 {
        self.item.width * self.item.height
    }

    /// Goes through the engine: may run bindings and handlers.
    #[ljos(invokable)]
    fn grow(cx: &Cx, by: f64) -> Result<f64, EngineError> {
        let r = cx.get(Rectangle::RADIUS)? + by;
        cx.set(Rectangle::RADIUS, r)?;
        Ok(r)
    }

    #[ljos(invokable, name = "setSize")]
    fn set_size(cx: &Cx, w: f64, h: f64) -> Result<(), EngineError> {
        cx.engine.batch(|| {
            cx.set(Item::WIDTH, w)?;
            cx.set(Item::HEIGHT, h)
        })
    }

    #[ljos(invokable)]
    fn fail(&self) -> Result<(), String> {
        Err("nope".into())
    }

    #[ljos(invokable)]
    fn bump(&mut self) {
        self.completed_runs += 10;
    }

    #[ljos(on_complete)]
    fn completed(&mut self) {
        self.completed_runs += 1;
    }

    /// Not exposed.
    pub fn helper(&self) -> f64 {
        self.radius * 2.0
    }
}

/// `Keys`-like attached type. Creatable: the engine makes attached
/// objects with the attached type's constructor.
#[derive(Debug, Default, LjosObject)]
#[ljos(name = "KeysAttached")]
pub struct KeysAttached {
    #[ljos(notify)]
    pub enabled: bool,
}

#[derive(Debug, Default, LjosObject)]
#[ljos(module = "Test", name = "Keys", attached = KeysAttached, uncreatable)]
pub struct Keys {}

pub fn engine() -> ljos_engine::Engine {
    let e = ljos_engine::Engine::new();
    e.register_module(ljos_engine::module!("Test" 1.0 => [Item, Rectangle]));
    e.register_module(ljos_engine::module!("Test" 1.1 => [Keys]));
    e
}
