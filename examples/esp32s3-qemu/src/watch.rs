//! The smartwatch (`examples/smartwatch`) in `program`'s place, with the
//! `smartwatch` feature: the same `load` and [`Loaded`] `main` knows, so
//! nothing else in the example changes for it.
//!
//! The watch is compiled when this is built (its `device` crate's build
//! script) and runs on an engine with no JS engine and no `std`. The host
//! gives it what `std` would: the SYSTIMER as its clock, and a wall clock
//! pinned to a moment, as the board's firmware does until it reads the time
//! from an RTC or the network.

use alloc::rc::Rc;

use ljos_bare::Program;
use ljos_engine::Engine;
use ljos_runtime::{AllocTag, Time};

use crate::{ALLOC, SysTimer};

/// A program and the panel it draws for.
pub struct Loaded<P> {
    pub program: P,
    pub width: u16,
    pub height: u16,
    /// What the panel shows, for the boot log's panel line.
    pub shows: &'static str,
}

/// 2026-11-18T09:41:00Z, the moment the desktop's reference picture of the
/// face is taken at (`examples/smartwatch/device/tests`), so the pictures
/// QEMU takes are of the same time.
const WALL_CLOCK_ORIGIN_MS: f64 = 1_794_994_860_000.0;

/// The clock timers and animations read when the engine has no `std`.
static CLOCK: SysTimer = SysTimer;

/// The watch, started at `start` on the host's clock, at the panel size it
/// is written for.
pub fn load(start: Time) -> Loaded<impl Program> {
    if ljos_runtime::set_host_clock(&CLOCK).is_err() {
        unreachable!("the example gives the host clock once");
    }
    // What the runtime makes to run the watch's objects is the runtime's,
    // even under the app's tag (the memory gate's rule).
    if ljos_runtime::set_alloc_counter(&ALLOC).is_err() {
        unreachable!("the example gives the allocator once");
    }
    let engine = Engine::new();
    engine.set_clock(Rc::new(SysTimer));
    // After the clock: the origin is the wall clock at the engine's now.
    engine.set_wall_clock_origin(Some(WALL_CLOCK_ORIGIN_MS));
    // The panel is the face's own size: its pictures compare with the
    // desktop's pixel for pixel.
    let (width, height) = (
        ljos_example_smartwatch_device::WIDTH,
        ljos_example_smartwatch_device::HEIGHT,
    );
    let program = ALLOC
        .tagged(AllocTag::App, || {
            ljos_example_smartwatch_device::load(engine, start, width, height)
        })
        .unwrap_or_else(|e| panic!("esp32s3-qemu: the watch did not load: {e}"));
    Loaded {
        program,
        width,
        height,
        shows: "smartwatch",
    }
}
