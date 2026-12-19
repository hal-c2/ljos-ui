//! The memory gate: a typed program, with no JS engine linked, run through
//! `ljos_bare`'s loop on its stand-in seams, while a counting allocator
//! measures the heap as the device's program measures it
//! (`examples/esp32s3-qemu`).
//!
//! The crates it links are built without `std` (the binary itself has
//! std, for printing and the system's allocator, as a test does). The
//! program is the smartwatch's clock (`examples/smartwatch/WallClock.ljos`)
//! in a face (build.rs says why not the whole watch yet), compiled ahead of
//! time as an app's build compiles it. It runs the program's start, ten
//! seconds of the clock, a tap and a press of a button, then checks:
//!
//! - that the program did what it was scripted to (no JS engine, so a
//!   handler only QuickJS could run would have refused to load);
//! - that the runtime's heap high-water mark is under the budget, 256 KB
//!   unless `--budget` says otherwise;
//! - that it is the number pinned below, give or take [`ALLOWANCE`]: a
//!   rise fails and names what to look for, a drop fails until it is
//!   pinned, so the number only goes down by being written down.
//!
//! What is runtime and what is app follows `ljos_runtime`'s one rule: the
//! app is charged for its objects and what they hold, reported beside the
//! runtime; the runtime for the program it loaded and the machinery that
//! runs it (the engine, the loaded files and their caches, compiled code's
//! tables, timers, the painter and every effect or watch, the host and its
//! band buffer). The program's start, input and clock run in App scopes;
//! the runtime's work inside them marks itself as the runtime's, once
//! `main` gives the allocator to `ljos_runtime::set_alloc_counter`.
//!
//! The numbers are the host's (64-bit pointers, the system allocator's
//! sizes as asked): an upper bound for a 32-bit device, where a pointer is
//! half the size.

use std::alloc::System;
use std::cell::RefCell;
use std::process::ExitCode;
use std::rc::Rc;
use std::time::Duration;

use ljos_bare::testing::Bench;
use ljos_bare::{
    Band, ButtonEvent, Host, Input, LineDamage, Mailbox, Phase, Program, Seams, TouchEvent,
};
use ljos_engine::{
    Cx, Engine, EngineError, LjosList, LjosObject, LjosType, MapSource, ObjectId, QtObject, Value,
};
use ljos_runtime::{AllocTag, CountingAlloc, Time};

#[global_allocator]
static ALLOC: CountingAlloc<System> = CountingAlloc::new(System);

/// The compiled program (build.rs).
static PACK: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/main.pack"));

/// The program's bindings and handlers, compiled to Rust (build.rs).
mod compiled {
    include!(concat!(env!("OUT_DIR"), "/compiled.rs"));
}

/// The runtime's heap high-water mark, in bytes, as measured on
/// 2026-12-19 (x86_64-unknown-linux-gnu, rustc 1.98.1). A
/// change that lowers it lowers this with it.
const PINNED_RUNTIME: usize = 125_134;
/// How far the measurement may stray from the pin, in bytes, before the
/// gate asks for a look: allocation sizes are exact, but a dependency's
/// small change of layout should not fail a build that changed nothing of
/// ours.
const ALLOWANCE: usize = 1024;
/// What a device gives the runtime: the ESP32 track's budget
/// (docs/research/16-small-devices.md).
const BUDGET: usize = 256 * 1024;

const WIDTH: u16 = 480;
const HEIGHT: u16 = 480;
/// Lines the band buffer holds: 15 KiB of RGB565 at 480 wide.
const BAND_ROWS: u16 = 16;
/// The stretch the program runs for: ten seconds of the clock, and half a
/// second more, so the last tick is not the stretch's end.
const STRETCH_MS: u64 = 10_500;
/// The wall clock when the stretch starts, 2026-11-18T09:41:00Z: a whole
/// minute, so the clock's seconds read 0 to 10. With no `std` the engine has
/// no wall clock of its own; a device pins it from its RTC as this does.
const WALL_CLOCK_ORIGIN_MS: f64 = 1_794_994_860_000.0;
/// Frames the script makes: the first, one a tick (the hand moves), one
/// for each touch event (the mark shows, moves, hides) and one for the
/// press (the bar grows). The release changes nothing to see.
const FRAMES: u32 = 1 + 10 + 3 + 1;

static MAILBOX: Mailbox<8> = Mailbox::new();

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
    #[ljos(notify, list, append = item_data_append)]
    data: LjosList,
    #[ljos(notify, list)]
    children: LjosList,
    #[ljos(list)]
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

/// The engine, its scene and a stand-in painter, as the host runs them.
struct Gate {
    engine: Engine,
    root: ObjectId,
    painted: Rc<RefCell<Painted>>,
}

impl std::fmt::Debug for Gate {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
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

impl Gate {
    fn start(engine: Engine, root: ObjectId) -> Result<Self, EngineError> {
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
        })
    }

    fn write(&self, name: &str, value: Value) {
        if let Err(e) = self.engine.write_by_name(self.root, name, value) {
            panic!("the program has no writable `{name}`: {e}");
        }
    }

    fn number(&self, name: &str) -> f64 {
        self.engine.read_by_name(self.root, name).to_number()
    }
}

impl Program for Gate {
    fn input(&mut self, _now: Time, input: Input) {
        // The handlers it runs are the app's.
        let _app = ALLOC.enter(AllocTag::App);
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
        let _app = ALLOC.enter(AllocTag::App);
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

/// The virtual clock, as the runtime's host clock: `ljos_runtime` without
/// std reads the time from what the host gives it.
fn give_host_clock(clock: ljos_runtime::VirtualClock) {
    let clock: &'static ljos_runtime::VirtualClock = Box::leak(Box::new(clock));
    if ljos_runtime::set_host_clock(clock).is_err() {
        unreachable!("the gate gives the host clock once");
    }
}

fn budget_from_args() -> Result<usize, String> {
    let mut args = std::env::args().skip(1);
    let mut budget = BUDGET;
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--budget" => {
                let n = args.next().ok_or("--budget needs a number of bytes")?;
                budget = n
                    .parse()
                    .map_err(|_| format!("--budget {n} is not a number of bytes"))?;
            }
            other => return Err(format!("{other} is not one of the gate's arguments")),
        }
    }
    Ok(budget)
}

fn main() -> ExitCode {
    let budget = match budget_from_args() {
        Ok(b) => b,
        Err(why) => {
            eprintln!("ljos_bare gate: {why}; usage: ljos_bare_gate [--budget <bytes>]");
            return ExitCode::from(2);
        }
    };
    // Without it the runtime's work inside an App scope is charged to the
    // app, and the budget leaves it out.
    if ljos_runtime::set_alloc_counter(&ALLOC).is_err() {
        eprintln!("ljos_bare gate: the allocator was given to the runtime twice");
        return ExitCode::FAILURE;
    }
    // What the process holds before the program starts (its arguments,
    // std's own) is no part of it.
    ALLOC.reset_high_water();
    let before = ALLOC.stats();

    let bench = Bench::new(WIDTH, HEIGHT, Time::from_millis(STRETCH_MS));
    // A tap with a slide, then a press of the button.
    let touch = |phase, x, y| Input::Touch(TouchEvent { phase, x, y });
    bench.input_at(Time::from_millis(2_500), touch(Phase::Down, 300, 120));
    bench.input_at(Time::from_millis(2_550), touch(Phase::Move, 310, 130));
    bench.input_at(Time::from_millis(2_600), touch(Phase::Up, 310, 130));
    bench.press_at(Time::from_millis(4_200), Duration::from_millis(150), 0);
    give_host_clock(bench.clock());

    let engine = Engine::new();
    engine.set_clock(Rc::new(bench.clock()));
    engine.set_wall_clock_origin(Some(WALL_CLOCK_ORIGIN_MS));
    engine.register_module(ljos_engine::module!("Ljos.Ui" 1.0 => [Item, Rectangle]));
    engine.register_module(ljos_engine::module!("Ljos.Core" 1.0 => [
        Object,
        ljos_engine::ClockType,
        ljos_engine::InstantType
    ]));
    let files = match MapSource::from_static_pack(PACK) {
        Ok(f) => f,
        Err(e) => {
            eprintln!("ljos_bare gate: the embedded pack does not read: {e}");
            return ExitCode::FAILURE;
        }
    };
    // Before the files load: a file is matched to its code when it first
    // runs.
    if let Err(e) = engine.register_compiled(compiled::COMPILED) {
        eprintln!("ljos_bare gate: the compiled program: {e}");
        return ExitCode::FAILURE;
    }
    engine.set_component_source(files);
    let created = ALLOC.tagged(AllocTag::App, || {
        engine.create_from_url("Main", None, Vec::new())
    });
    let root = match created {
        Ok(root) => root,
        Err(e) => {
            eprintln!("ljos_bare gate: Main.ljos does not load without a JS engine: {e}");
            return ExitCode::FAILURE;
        }
    };
    let mut gate = match Gate::start(engine, root) {
        Ok(g) => g,
        Err(e) => {
            eprintln!("ljos_bare gate: the painter's effect: {e}");
            return ExitCode::FAILURE;
        }
    };

    let mut display = bench.display();
    let mut timer = bench.timer();
    let mut wait = bench.wait(&MAILBOX);
    let mut touch = bench.touch();
    let mut buttons = bench.buttons();
    let mut buffer = vec![0u16; usize::from(WIDTH) * usize::from(BAND_ROWS)];
    let mut host = match Host::new(
        Seams {
            display: &mut display,
            timer: &mut timer,
            wait: &mut wait,
            touch: Some(&mut touch),
            buttons: Some(&mut buttons),
        },
        &MAILBOX,
        &mut buffer,
    ) {
        Ok(h) => h,
        Err(e) => {
            eprintln!("ljos_bare gate: {e}");
            return ExitCode::FAILURE;
        }
    };
    while !bench.done() {
        host.step(&mut gate);
    }
    let stats = host.stats();
    let idle = ALLOC.stats();
    let (seconds, presses) = (gate.number("seconds"), gate.number("presses"));
    let log = gate.engine.take_log();

    let runtime = idle.runtime.high_water.saturating_sub(before.runtime.live);
    let app = idle.app.high_water;
    println!(
        "ljos_bare gate: runtime high-water {runtime} B (budget {budget} B, pinned {PINNED_RUNTIME} B, allowance {ALLOWANCE} B)"
    );
    println!("ljos_bare gate: app high-water {app} B");
    println!(
        "ljos_bare gate: live at idle: runtime {} B, app {} B, in {} allocations",
        idle.runtime.live.saturating_sub(before.runtime.live),
        idle.app.live,
        idle.total.allocations,
    );
    println!(
        "ljos_bare gate: {STRETCH_MS} ms: {} wakes ({} timer, {} input, {} with nothing to do), {} frames, {} bands, {} lines",
        stats.wakes,
        stats.timer_wakes,
        stats.input_wakes,
        stats.empty_wakes,
        stats.frames,
        stats.bands,
        stats.lines,
    );
    println!("ljos_bare gate: program seconds={seconds} presses={presses}");
    for entry in &log {
        println!("ljos_bare gate: the program logged: {}", entry.message);
    }

    let mut failed = false;
    // Ten ticks of the clock, one press, a frame for each change seen,
    // and no wake without a cause.
    if seconds != 10.0
        || presses != 1.0
        || stats.empty_wakes != 0
        || stats.timer_wakes != 10
        || stats.frames != FRAMES
    {
        eprintln!(
            "ljos_bare gate: the program did not run as scripted: 10 seconds, 1 press, 10 timer wakes, none empty and {FRAMES} frames were expected"
        );
        failed = true;
    }
    if !under_budget(runtime, budget) {
        eprintln!(
            "ljos_bare gate: {runtime} B is not under the runtime's budget of {budget} bytes"
        );
        failed = true;
    }
    if runtime > PINNED_RUNTIME + ALLOWANCE {
        eprintln!(
            "ljos_bare gate: the runtime's high-water mark rose to {runtime} B from the pinned {PINNED_RUNTIME} B: find what grew, or pin the new number in crates/ljos_bare/gate/src/main.rs (PINNED_RUNTIME) and say why"
        );
        failed = true;
    } else if runtime + ALLOWANCE < PINNED_RUNTIME {
        eprintln!(
            "ljos_bare gate: the runtime's high-water mark dropped to {runtime} B from the pinned {PINNED_RUNTIME} B: pin it in crates/ljos_bare/gate/src/main.rs (PINNED_RUNTIME)"
        );
        failed = true;
    }
    if failed {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}

/// Whether the runtime's high-water mark keeps within its budget: the
/// mark must stay under it, as the module says, so a mark that reaches the
/// budget fails as one past it does.
fn under_budget(runtime: usize, budget: usize) -> bool {
    runtime < budget
}

#[cfg(test)]
mod tests {
    use super::{BUDGET, under_budget};

    #[test]
    fn a_mark_that_reaches_the_budget_fails_as_one_past_it_does() {
        assert!(under_budget(BUDGET - 1, BUDGET));
        assert!(!under_budget(BUDGET, BUDGET));
        assert!(!under_budget(BUDGET + 1, BUDGET));
    }
}
