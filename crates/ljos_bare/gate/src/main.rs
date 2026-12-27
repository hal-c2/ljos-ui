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
//! The program is the crate's library (`src/lib.rs`), which a board's
//! firmware runs too.
//!
//! The numbers are the host's (64-bit pointers, the system allocator's
//! sizes as asked): an upper bound for a 32-bit device, where a pointer is
//! half the size.

use std::alloc::System;
use std::process::ExitCode;
use std::rc::Rc;
use std::time::Duration;

use ljos_bare::testing::Bench;
use ljos_bare::{Host, Input, Mailbox, Phase, Seams, TouchEvent};
use ljos_bare_gate::{Gate, HEIGHT, WALL_CLOCK_ORIGIN_MS, WIDTH};
use ljos_engine::Engine;
use ljos_runtime::{CountingAlloc, Time};

#[global_allocator]
static ALLOC: CountingAlloc<System> = CountingAlloc::new(System);

/// The runtime's heap high-water mark, in bytes, as measured on
/// 2026-12-27 (x86_64-unknown-linux-gnu, rustc 1.98.1). A
/// change that lowers it lowers this with it.
///
/// What holds it: 15,360 the band buffer; 5,143 the descriptions of the
/// types the program uses (`Item` 2,354, `Component` 1,776, `Rectangle`
/// 714, `QtObject` 299); 5,128 the registry's entries for every type; the
/// rest the engine's own tables and the loaded program. A type the program
/// never uses holds only its entry: descriptions of those are what a rise
/// was until 2026-12-27 (92,974 before, #1898).
const PINNED_RUNTIME: usize = 47_752;
/// How far the measurement may stray from the pin, in bytes, before the
/// gate asks for a look: allocation sizes are exact, but a dependency's
/// small change of layout should not fail a build that changed nothing of
/// ours.
const ALLOWANCE: usize = 1024;
/// What a device gives the runtime: the ESP32 track's budget
/// (docs/research/16-small-devices.md).
const BUDGET: usize = 256 * 1024;

/// Lines the band buffer holds: 15 KiB of RGB565 at 480 wide.
const BAND_ROWS: u16 = 16;
/// The stretch the program runs for: ten seconds of the clock, and half a
/// second more, so the last tick is not the stretch's end.
const STRETCH_MS: u64 = 10_500;
/// Frames the script makes: the first, one a tick (the hand moves), one
/// for each touch event (the mark shows, moves, hides) and one for the
/// press (the bar grows). The release changes nothing to see.
const FRAMES: u32 = 1 + 10 + 3 + 1;

static MAILBOX: Mailbox<8> = Mailbox::new();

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
    let mut gate = match Gate::load(engine, &ALLOC) {
        Ok(g) => g,
        Err(e) => {
            eprintln!("ljos_bare gate: {e}");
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
    let log = gate.engine().take_log();

    let runtime = idle.runtime.high_water.saturating_sub(before.runtime.live);
    let app = idle.app.high_water;
    println!(
        "ljos_bare gate: runtime high-water {runtime} B (budget {budget} B, pinned {PINNED_RUNTIME} B, allowance {ALLOWANCE} B)"
    );
    println!("ljos_bare gate: app high-water {app} B");
    println!(
        "ljos_bare gate: live at idle: runtime {} B, app {} B, in {} allocations ({} made)",
        idle.runtime.live.saturating_sub(before.runtime.live),
        idle.app.live,
        idle.total.live_allocations,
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
