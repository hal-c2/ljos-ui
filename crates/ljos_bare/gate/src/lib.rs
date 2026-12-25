//! The memory gate's program, as a [`Program`] the bare-metal host runs:
//! `Main.ljos`, a face around the smartwatch's own clock
//! (`examples/smartwatch/WallClock.ljos`), compiled into Rust when this
//! crate is built, read where it lies by an engine with no JS engine, with
//! a stand-in painter.
//!
//! Two hosts run it. The gate's binary (`src/main.rs`, `mise run
//! check:memory`) runs it on `ljos_bare`'s stand-in seams and measures the
//! heap; a board's firmware (`examples/esp32s3-board`) runs it on the
//! board's seams and measures it there. So it is a library without `std`,
//! and it charges the allocations its handlers make to the app through
//! whichever counting allocator the host gave it.

#![no_std]

extern crate alloc;

use alloc::rc::Rc;
// `ljos_engine::module!` names `vec!` where it is used.
use alloc::vec;
use alloc::vec::Vec;
use core::cell::RefCell;

use ljos_bare::{Band, ButtonEvent, Input, LineDamage, Phase, Program, TouchEvent};
use ljos_engine::{
    Cx, Engine, EngineError, LjosList, LjosObject, LjosType, MapSource, ObjectId, QtObject, Value,
};
use ljos_runtime::{AllocTag, CountingAlloc, Time};

/// The program's files, as `static`s the engine reads in place (build.rs).
#[allow(clippy::all, clippy::pedantic)]
mod files {
    include!(concat!(env!("OUT_DIR"), "/files.rs"));
}

/// The program's bindings and handlers, compiled to Rust (build.rs).
mod compiled {
    include!(concat!(env!("OUT_DIR"), "/compiled.rs"));
}

/// The wall clock a host pins when it starts the program,
/// 2026-11-18T09:41:00Z: a whole minute, so the clock's seconds count from
/// 0. With no `std` the engine has no wall clock of its own; a host pins one
/// with [`Engine::set_wall_clock_origin`], until it reads the time from an
/// RTC or the network.
pub const WALL_CLOCK_ORIGIN_MS: f64 = 1_794_994_860_000.0;

/// The program's face, the ESP32 track's panel: 480 by 480.
pub const WIDTH: u16 = 480;
pub const HEIGHT: u16 = 480;

#[derive(Debug, LjosObject)]
#[ljos(module = "Ljos.Ui", name = "Item", extends = QtObject, default = "data")]
struct Item {
    #[ljos(base)]
    object: QtObject,
    #[ljos(notify)]
    x: f64,
    #[ljos(notify)]
    y: f64,
    #[ljos(notify)]
    width: f64,
    #[ljos(notify)]
    height: f64,
    #[ljos(notify)]
    visible: bool,
    #[ljos(notify, list, append = item_data_append, holds = "QtObject")]
    data: LjosList,
    #[ljos(notify, list, holds = "Item")]
    children: LjosList,
    #[ljos(list, holds = "QtObject")]
    resources: LjosList,
}

impl Default for Item {
    fn default() -> Self {
        Self {
            object: QtObject::default(),
            x: 0.0,
            y: 0.0,
            width: 0.0,
            height: 0.0,
            // An item is shown until it says otherwise.
            visible: true,
            data: LjosList::default(),
            children: LjosList::default(),
            resources: LjosList::default(),
        }
    }
}

/// Items become visual children; anything else (the timer) a resource.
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

#[derive(Debug, Default, LjosObject)]
#[ljos(module = "Ljos.Ui", name = "Rectangle", extends = Item)]
struct Rectangle {
    #[ljos(base)]
    item: Item,
    #[ljos(notify)]
    fill: ljos_engine::Color,
    #[ljos(notify)]
    radius: f64,
}

/// `Ljos.Core`'s `Object`, a plain object of properties: the smartwatch's
/// clock is one. The desktop's `ljos_quick` registers it with the rest of
/// `Ljos.Core`; a host with no `std` registers what its program uses.
#[derive(Debug, Default, LjosObject)]
#[ljos(module = "Ljos.Core", name = "Object", extends = QtObject)]
struct Object {
    #[ljos(base)]
    object: QtObject,
}

/// A rectangle as the painter fills it, in panel pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Fill {
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    rgb565: u16,
}

impl Fill {
    /// The panel lines it covers, as `(top, rows)`; `None` off the panel.
    fn lines(self) -> Option<(u16, u16)> {
        let top = self.y.clamp(0, i32::from(HEIGHT));
        let end = (self.y + self.height).clamp(0, i32::from(HEIGHT));
        (end > top).then(|| (top as u16, (end - top) as u16))
    }
}

/// What the scene showed at the last frame, and the lines that changed
/// since.
#[derive(Debug, Default)]
struct Painted {
    fills: Vec<Option<Fill>>,
    damage: LineDamage,
}

/// Why the program did not start.
#[derive(Debug, thiserror::Error)]
pub enum LoadError {
    #[error("the compiled program: {0}")]
    Compiled(EngineError),
    #[error("Main.ljos does not load without a JS engine: {0}")]
    Create(EngineError),
    #[error("the painter's effect: {0}")]
    Painter(EngineError),
}

/// The engine, its scene and a stand-in painter, as the host runs them.
/// `A` is the host's allocator, which the counting allocator wraps.
pub struct Gate<A: 'static> {
    engine: Engine,
    root: ObjectId,
    painted: Rc<RefCell<Painted>>,
    alloc: &'static CountingAlloc<A>,
}

impl<A> core::fmt::Debug for Gate<A> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("Gate")
            .field("root", &self.root)
            .finish_non_exhaustive()
    }
}

fn rgb565(v: &Value) -> Option<u16> {
    match v {
        Value::Color(c) if c.is_valid() => {
            let [r, g, b, a] = c.to_rgba8();
            (a > 0)
                .then(|| (u16::from(r >> 3) << 11) | (u16::from(g >> 2) << 5) | u16::from(b >> 3))
        }
        _ => None,
    }
}

/// The scene's rectangles, back to front, read so that an effect running
/// it is told when any of them moves, resizes, recolours or hides.
fn read_fills(e: &Engine, obj: ObjectId, at: (f64, f64), out: &mut Vec<Option<Fill>>) {
    let x = at.0 + e.read_by_name(obj, "x").to_number();
    let y = at.1 + e.read_by_name(obj, "y").to_number();
    let shown = e.read_by_name(obj, "visible").to_boolean();
    let fill = if e.is::<Rectangle>(obj) && shown {
        rgb565(&e.read_by_name(obj, "fill")).map(|rgb565| Fill {
            x: x as i32,
            y: y as i32,
            width: e.read_by_name(obj, "width").to_number() as i32,
            height: e.read_by_name(obj, "height").to_number() as i32,
            rgb565,
        })
    } else {
        None
    };
    out.push(fill);
    if shown {
        for child in e.visual_children(obj) {
            read_fills(e, child, (x, y), out);
        }
    }
}

impl<A: 'static> Gate<A> {
    /// Loads `Main.ljos` into `engine`, whose clock and wall clock the host
    /// has set, charging the objects it makes to the app on `alloc`.
    pub fn load(engine: Engine, alloc: &'static CountingAlloc<A>) -> Result<Self, LoadError> {
        engine.register_module(ljos_engine::module!("Ljos.Ui" 1.0 => [Item, Rectangle]));
        engine.register_module(ljos_engine::module!("Ljos.Core" 1.0 => [
            Object,
            ljos_engine::ClockType,
            ljos_engine::InstantType
        ]));
        // Before the files load: a file is matched to its code when it first
        // runs.
        engine
            .register_compiled(compiled::COMPILED)
            .map_err(LoadError::Compiled)?;
        let files = MapSource::from_placed(files::FILES);
        engine.set_component_source(files);
        let root = alloc
            .tagged(AllocTag::App, || {
                engine.create_from_url("Main", None, Vec::new())
            })
            .map_err(LoadError::Create)?;
        Self::start(engine, root, alloc).map_err(LoadError::Painter)
    }

    fn start(
        engine: Engine,
        root: ObjectId,
        alloc: &'static CountingAlloc<A>,
    ) -> Result<Self, EngineError> {
        let painted = Rc::new(RefCell::new(Painted::default()));
        let seen = painted.clone();
        engine.effect(move |e| {
            let mut fills = Vec::new();
            read_fills(e, root, (0.0, 0.0), &mut fills);
            let mut p = seen.borrow_mut();
            let p = &mut *p;
            if p.fills.len() != fills.len() {
                p.damage.add_all(HEIGHT);
            } else {
                for (old, new) in p.fills.iter().zip(&fills) {
                    if old != new {
                        let lines = [old, new].into_iter().flatten().filter_map(|f| f.lines());
                        for (top, rows) in lines {
                            p.damage.add(top, rows);
                        }
                    }
                }
            }
            p.fills = fills;
        })?;
        Ok(Self {
            engine,
            root,
            painted,
            alloc,
        })
    }

    /// The engine the program runs in.
    pub fn engine(&self) -> &Engine {
        &self.engine
    }

    /// One of the program's numbers (`seconds`, `presses`).
    pub fn number(&self, name: &str) -> f64 {
        self.engine.read_by_name(self.root, name).to_number()
    }

    fn write(&self, name: &str, value: Value) {
        if let Err(e) = self.engine.write_by_name(self.root, name, value) {
            panic!("the program has no writable `{name}`: {e}");
        }
    }
}

impl<A: 'static> Program for Gate<A> {
    fn input(&mut self, _now: Time, input: Input) {
        // The handlers it runs are the app's.
        let _app = self.alloc.enter(AllocTag::App);
        match input {
            Input::Touch(TouchEvent { phase, x, y }) => self.engine.batch(|| {
                self.write("touchX", Value::from(f64::from(x)));
                self.write("touchY", Value::from(f64::from(y)));
                self.write("touching", Value::Bool(phase != Phase::Up));
            }),
            Input::Button(ButtonEvent::Press(_)) => self.write("buttonDown", Value::Bool(true)),
            Input::Button(ButtonEvent::Release(_)) => self.write("buttonDown", Value::Bool(false)),
            Input::Button(ButtonEvent::Turn(_)) => {}
        }
    }

    fn advance(&mut self, now: Time) {
        let _app = self.alloc.enter(AllocTag::App);
        self.engine.advance_timers(now);
    }

    fn next_deadline(&self) -> Option<Time> {
        self.engine.next_timer_deadline()
    }

    fn damage(&mut self, damage: &mut LineDamage) {
        let mut p = self.painted.borrow_mut();
        for &(top, end) in p.damage.ranges() {
            damage.add(top, end - top);
        }
        p.damage.clear();
    }

    // E8: T plugs in here. With ljos_render's tile renderer (#1480) this
    // becomes a `TileRenderer` drawing the scene into an `Rgb565Target` over
    // `pixels`, with text from baked glyphs (`ljos_glyphs`, #1484) as its
    // `GlyphMasks`; until then flat fills stand in, so the gate measures
    // the loop, the engine and the band buffer, not a renderer's tables.
    fn draw(&mut self, band: Band, width: u16, pixels: &mut [u16]) {
        pixels.fill(0);
        let p = self.painted.borrow();
        let width = usize::from(width);
        for f in p.fills.iter().flatten() {
            let Some((top, rows)) = f.lines() else {
                continue;
            };
            let from = top.max(band.top);
            let to = (top + rows).min(band.end());
            let left = f.x.clamp(0, width as i32) as usize;
            let right = (f.x + f.width).clamp(0, width as i32) as usize;
            for y in from..to {
                let row = usize::from(y - band.top) * width;
                pixels[row + left..row + right].fill(f.rgb565);
            }
        }
    }
}
