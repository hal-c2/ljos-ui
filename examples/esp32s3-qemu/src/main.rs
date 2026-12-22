//! Ljós's no_std core on an ESP32-S3, booted in Espressif's QEMU.
//!
//! The same `ljos_reactive` and `ljos_runtime` a desktop app links, without
//! their `std` feature: a small reactive graph (two properties, a binding
//! that adds them, an effect that records the sum) changes in a job that
//! `ljos_runtime`'s scheduler runs in one frame, timed by the chip's
//! SysTimer. It prints over UART what the graph ended with and the heap's
//! high-water mark, the runtime's and the app's apart, from a counting
//! allocator around esp-alloc's heap: internal SRAM, and the board's PSRAM
//! for the big allocations. On QEMU it then runs a program (the `program`
//! module, the one part another program replaces) on the bare-metal host
//! (`ljos_bare`): the emulator's virtual RGB panel is the host's display,
//! a SYSTIMER alarm the host's timer, and `waiti` its wait. After each
//! frame it sends to the panel it says `shown <n> at <ms>` and how often
//! the core woke since the frame before, so a picture can be taken of each
//! and the wakes counted. Between frames the core sleeps until the alarm
//! for the program's next deadline. `mise run esp32:qemu` builds it, boots
//! it and checks all of that.

#![no_std]
#![no_main]
// `rsil` and `waiti`.
#![feature(asm_experimental_arch)]

extern crate alloc;

use alloc::boxed::Box;
use alloc::rc::Rc;
use alloc::vec::Vec;
use core::alloc::{GlobalAlloc, Layout};
use core::cell::{Cell, RefCell};
use core::time::Duration;

use critical_section::Mutex;
use esp_alloc::MemoryCapability;
use esp_backtrace as _;
use esp_hal::{
    Blocking,
    clock::CpuClock,
    handler, main,
    psram::{Psram, PsramConfig, PsramMode},
    time::Instant,
    timer::{OneShotTimer, systimer::SystemTimer},
};
use esp_println::println;
use ljos_bare::{Host, Mailbox, Seams, Timer, Wait};
use ljos_reactive::{Graph, NodeId};
use ljos_runtime::{
    AllocTag, Clock, CountingAlloc, FnJob, FrameBudget, JobCx, JobPoll, Lane, ProcIdAllocator,
    Scheduler, Time,
};

// The watch replaces the four bands with the `smartwatch` feature.
#[cfg_attr(feature = "smartwatch", path = "watch.rs")]
mod program;

esp_bootloader_esp_idf::esp_app_desc!();

/// esp-alloc's heap, as a type the counting allocator can wrap: the heap is
/// a static, and `GlobalAlloc` is implemented on it, not on a reference.
///
/// It has two regions, internal SRAM first, then PSRAM. An allocation of
/// [`PSRAM_FROM`] bytes or more (a scene, a text layout: big, and touched
/// less often than the runtime's small records) is asked of PSRAM first;
/// anything else of SRAM first; each falls back on the other when its
/// first choice is full. Atomics do not work in PSRAM on the S3
/// (esp-alloc's `psram_allocator` notes), so a type that holds one must
/// stay under that size: the runtime's are a few words each.
struct Heap;

/// Where an allocation starts being asked of PSRAM first. The host's band
/// buffer, a line of a 480-pixel panel 16 times over (15 KiB), stays
/// below it, in the faster SRAM it is drawn into every frame.
const PSRAM_FROM: usize = 16 * 1024;

// SAFETY: every call goes to esp-alloc's heap, which upholds
// `GlobalAlloc`'s contract itself; `alloc_caps` with PSRAM's capability
// returns memory of that heap or null, and `dealloc` frees from any region.
unsafe impl GlobalAlloc for Heap {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        if layout.size() >= PSRAM_FROM {
            // SAFETY: the caller's contract is `alloc`'s.
            let ptr =
                unsafe { esp_alloc::HEAP.alloc_caps(MemoryCapability::External.into(), layout) };
            if !ptr.is_null() {
                return ptr;
            }
        }
        // SAFETY: the caller's contract is `alloc`'s.
        unsafe { esp_alloc::HEAP.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        // SAFETY: the caller's contract is `dealloc`'s.
        unsafe { esp_alloc::HEAP.dealloc(ptr, layout) }
    }

    // `alloc_zeroed` and `realloc` are `GlobalAlloc`'s own, built on the
    // two above, so a grown buffer lands where its new size belongs.
}

#[global_allocator]
static ALLOC: CountingAlloc<Heap> = CountingAlloc::new(Heap);

/// Internal SRAM for the heap: the runtime's 256 KiB budget is statics,
/// stacks and this, with room left for the app (the board's adapter takes
/// the same).
const HEAP_BYTES: usize = 160 * 1024;

/// Lines the host draws at a time: a band buffer of 16 lines of the
/// panel's width, 15 KiB for 480 RGB565 pixels a line, where a whole
/// frame would be 450 KiB.
const BAND_ROWS: usize = 16;

/// Nothing here sends the host a message: its wakes are the alarm's.
static MAILBOX: Mailbox<4> = Mailbox::new();

// ---- Timer: the SYSTIMER counter, alarm 0 for the program's deadline ----

/// The runtime's clock and the host's timer: the SYSTIMER's counter, which
/// counts from boot, and its alarm 0 for the program's next deadline.
struct SysTimer;

fn now() -> Time {
    Time::from_micros(Instant::now().duration_since_epoch().as_micros())
}

impl Clock for SysTimer {
    fn now(&self) -> Time {
        now()
    }
}

/// The deadline the host asked for, and the alarm that ends its wait.
static DEADLINE: Mutex<Cell<Option<Time>>> = Mutex::new(Cell::new(None));
static ALARM: Mutex<RefCell<Option<OneShotTimer<'static, Blocking>>>> =
    Mutex::new(RefCell::new(None));

/// Shorter than this, the deadline may pass while the alarm is being set,
/// and a comparator set behind the counter waits for it to wrap.
const MIN_LEG: Duration = Duration::from_micros(50);
/// Half the comparator's 2^52 ticks at 16 MHz (2^47 µs), so "now plus a
/// leg" does not wrap in the chip's first four and a half years; a
/// deadline further off is reached in legs.
const MAX_LEG: Duration = Duration::from_micros(1 << 47);

/// Sets `alarm` for the next leg towards `at`, or stops it when there is
/// no deadline or it is due already (the host reads the clock itself).
fn set_leg(alarm: &mut OneShotTimer<'static, Blocking>, at: Option<Time>) {
    let leg = at
        .map(|at| at.saturating_since(now()))
        .filter(|left| !left.is_zero())
        .map(|left| left.clamp(MIN_LEG, MAX_LEG));
    match leg {
        Some(leg) => alarm
            .schedule(esp_hal::time::Duration::from_micros(leg.as_micros() as u64))
            .expect("a leg fits the comparator"),
        None => alarm.stop(),
    }
}

impl Timer for SysTimer {
    fn now(&self) -> Time {
        now()
    }

    fn wake_at(&mut self, at: Option<Time>) {
        critical_section::with(|cs| {
            DEADLINE.borrow(cs).set(at);
            if let Some(alarm) = ALARM.borrow_ref_mut(cs).as_mut() {
                set_leg(alarm, at);
            }
        });
    }
}

/// The alarm fired: its interrupt has ended the wait. An alarm that fired
/// a leg short of a far deadline sets the next leg.
#[handler]
fn on_alarm() {
    critical_section::with(|cs| {
        if let Some(alarm) = ALARM.borrow_ref_mut(cs).as_mut() {
            alarm.clear_interrupt();
            set_leg(alarm, DEADLINE.borrow(cs).get());
        }
    });
}

// ---- Wait: rsil, ask, waiti ----

/// Times the core woke from `waiti` since the last frame was announced.
static WAKES: Mutex<Cell<u32>> = Mutex::new(Cell::new(0));

/// The core sleeps in `waiti`. `ready` is asked with interrupts masked to
/// level 5 (where esp-hal's own critical sections mask), and `waiti 0`
/// unmasks and sleeps in one instruction, so an interrupt that lands
/// after the question still ends the sleep.
struct Waiti;

impl Wait for Waiti {
    fn wait(&mut self, ready: &dyn Fn() -> bool) {
        // The host waits once a turn is done, so the frame it drew, if
        // any, is on the panel now.
        announce();
        loop {
            let ps: u32;
            // SAFETY: raises the interrupt level and returns the old PS,
            // which is written back below on both paths.
            unsafe { core::arch::asm!("rsil {0}, 5", out(reg) ps) };
            let go = ready();
            if !go {
                // SAFETY: sleeps until an interrupt, with every level
                // unmasked; the handler runs before the next instruction.
                unsafe { core::arch::asm!("waiti 0") };
            }
            // SAFETY: the PS read by `rsil` above.
            unsafe { core::arch::asm!("wsr.ps {0}", "rsync", in(reg) ps) };
            if go {
                return;
            }
            critical_section::with(|cs| {
                let wakes = WAKES.borrow(cs);
                wakes.set(wakes.get().saturating_add(1));
            });
        }
    }
}

// ---- Shown: what reached the panel, for pictures over time ----

/// Frames the panel was sent, and when the last one was.
static SHOWN: Mutex<Cell<(u32, Option<Time>)>> = Mutex::new(Cell::new((0, None)));

/// Says the frame the panel was last sent, once: its number, when it was
/// sent (ms on the program's clock), and how often the core woke since the
/// frame before. A run that takes pictures over time takes one per line.
fn announce() {
    let said = critical_section::with(|cs| {
        let shown = SHOWN.borrow(cs);
        let (frames, sent) = shown.get();
        let sent = sent?;
        shown.set((frames, None));
        Some((frames, sent, WAKES.borrow(cs).replace(0)))
    });
    if let Some((frames, sent, wakes)) = said {
        println!(
            "esp32s3-qemu: shown {frames} at {}, wakes {wakes}",
            sent.as_micros() / 1000
        );
    }
}

/// What the frame's jobs work on.
struct App {
    graph: Graph<i32>,
    a: NodeId,
    b: NodeId,
}

#[main]
fn main() -> ! {
    let peripherals = esp_hal::init(esp_hal::Config::default().with_cpu_clock(CpuClock::max()));
    esp_alloc::heap_allocator!(size: HEAP_BYTES);
    println!("esp32s3-qemu: boot");
    // PSRAM: the ESP32-S3R8's 8 MB, octal; esp32:qemu gives QEMU the same.
    // Kept for the program's life, as its memory is.
    let psram = Psram::new(
        peripherals.PSRAM,
        PsramConfig {
            mode: PsramMode::OctalSpi,
            ..Default::default()
        },
    );
    let (psram_start, psram_bytes) = psram.raw_parts();
    if psram_bytes > 0 {
        // SAFETY: the mapped PSRAM, which nothing else in the program uses.
        unsafe {
            esp_alloc::HEAP.add_region(esp_alloc::HeapRegion::new(
                psram_start,
                psram_bytes,
                MemoryCapability::External.into(),
            ));
        }
    }
    println!(
        "esp32s3-qemu: heap internal {} KiB, psram {} KiB",
        HEAP_BYTES / 1024,
        psram_bytes / 1024
    );

    let clock = SysTimer;
    // The runtime's own parts, charged to the runtime (the allocator's
    // starting tag): the graph's bookkeeping and the scheduler.
    let mut scheduler: Scheduler<App> = Scheduler::new();
    let graph = Graph::new();
    let mut owners = ProcIdAllocator::new();

    // What the app's code does is the app's: its nodes and closures, what
    // its effect keeps, its job.
    let (mut app, sum, seen) = ALLOC.tagged(AllocTag::App, || {
        let root = graph.root();
        let a = graph.property(root, 2).expect("property a");
        let b = graph.property(root, 3).expect("property b");
        let sum = graph
            .binding(root, 0, move |g| g.get(a) + g.get(b))
            .expect("binding sum");
        let seen = Rc::new(RefCell::new(Vec::new()));
        let kept = seen.clone();
        graph
            .effect(root, move |g| kept.borrow_mut().push(g.get(sum)))
            .expect("effect");
        let owner = owners.alloc();
        scheduler.spawn(Box::new(FnJob::new(
            Lane::Visible,
            owner,
            move |cx: &mut JobCx<'_, App>| {
                let g = &cx.ctx.graph;
                // One batch, so the effect sees 9 once and never 7.
                g.batch(|| {
                    g.set(a, 4);
                    g.set(b, 5);
                });
                JobPoll::Done
            },
        )));
        (App { graph, a, b }, sum, seen)
    });

    let start = Clock::now(&clock);
    let report = scheduler.run_frame(
        &mut app,
        FrameBudget::new(start, Duration::from_millis(16)),
        &clock,
    );
    let g = &app.graph;
    let seen = seen.borrow();
    let seen: Vec<_> = seen.iter().map(|v| alloc::format!("{v}")).collect();
    println!(
        "esp32s3-qemu: graph a={} b={} sum={} effect-runs={} seen={}",
        g.get(app.a),
        g.get(app.b),
        g.get(sum),
        seen.len(),
        seen.join(","),
    );
    println!(
        "esp32s3-qemu: frame jobs={} done={} failed={} elapsed={}us",
        report.jobs_polled,
        report.jobs_done,
        report.jobs_failed,
        report.elapsed.as_micros(),
    );

    // The program, and the band buffer for its panel's width: the host's,
    // so the runtime's, like the scheduler.
    let program::Loaded {
        mut program,
        width,
        height,
        shows,
    } = program::load(now());
    let mut buffer = alloc::vec![0u16; usize::from(width) * BAND_ROWS];

    let stats = ALLOC.stats();
    println!(
        "esp32s3-qemu: heap high-water {} B (runtime {} B, app {} B), live {} B in {} allocations ({} made); esp-alloc used {} B of {} B",
        stats.total.high_water,
        stats.runtime.high_water,
        stats.app.high_water,
        stats.total.live,
        stats.total.live_allocations,
        stats.total.allocations,
        esp_alloc::HEAP.used(),
        HEAP_BYTES + psram_bytes,
    );

    if !panel::on_qemu() {
        println!("esp32s3-qemu: panel none (not QEMU)");
        println!("esp32s3-qemu: idle");
        // Nothing is left to do: the core sleeps in waiti until an
        // interrupt, and none is enabled.
        loop {
            esp_hal::interrupt::wait_for_interrupt();
        }
    }

    // SYSTIMER's alarm 0 wakes the core for the program's deadlines.
    let systimer = SystemTimer::new(peripherals.SYSTIMER);
    let mut alarm = OneShotTimer::new(systimer.alarm0);
    alarm.set_interrupt_handler(on_alarm);
    critical_section::with(|cs| {
        alarm.listen();
        ALARM.borrow_ref_mut(cs).replace(alarm);
    });

    let mut display = panel::Panel::new(width, height);
    let mut timer = SysTimer;
    let mut wait = Waiti;
    let seams = Seams {
        display: &mut display,
        timer: &mut timer,
        wait: &mut wait,
        touch: None,
        buttons: None,
    };
    let mut host = Host::new(seams, &MAILBOX, &mut buffer).expect("a band holds a line");
    host.turn(&mut program);
    announce();
    let drawn = host.stats();
    println!("esp32s3-qemu: panel {width}x{height} rgb565, {shows}");
    println!(
        "esp32s3-qemu: host frames={} flushes={} lines={}",
        drawn.frames, drawn.bands, drawn.lines
    );
    println!("esp32s3-qemu: idle");
    host.run(&mut program)
}

/// QEMU's virtual RGB panel (Espressif's `hw/display/esp_rgb.c`): registers
/// at 0x2100_0000, and a frame buffer of up to 800x600 32-bit pixels at
/// 0x2000_0000. It exists only in the emulator; the board's ST7701S panel is
/// another matter (docs/research/16-small-devices.md).
mod panel {
    use core::ptr;

    use ljos_bare::{Band, Display};

    use super::{SHOWN, now};

    /// The device's frame buffer holds 800x600 pixels of 32 bits.
    const VRAM_BYTES: usize = 800 * 600 * 4;

    // QEMU writes "QEMU" into this APB_CTRL word (SYSCON_DATE_REG - 4) at
    // reset; on the chip it is a reserved word that reads 0. Espressif's
    // esp_lcd_qemu_rgb driver tells the two apart the same way.
    const ORIGIN: *const u32 = 0x6002_63F8 as *const u32;
    const QEMU: u32 = 0x5145_4D55;

    const REGS: usize = 0x2100_0000;
    const WIN_SIZE: usize = 0x04;
    const UPDATE_FROM: usize = 0x08;
    const UPDATE_TO: usize = 0x0C;
    const UPDATE_CONTENT: usize = 0x10;
    const UPDATE_STATUS: usize = 0x14;
    const BPP: usize = 0x18;
    const VRAM: *mut u32 = 0x2000_0000 as *mut u32;

    pub fn on_qemu() -> bool {
        // SAFETY: a readable word of APB_CTRL on the chip and in QEMU.
        unsafe { ptr::read_volatile(ORIGIN) == QEMU }
    }

    fn write(reg: usize, value: u32) {
        // SAFETY: the device takes 32-bit writes to its registers; a
        // `Panel` is made only once `on_qemu` said the device is there.
        unsafe { ptr::write_volatile((REGS + reg) as *mut u32, value) }
    }

    fn read(reg: usize) -> u32 {
        // SAFETY: as `write`, for reads.
        unsafe { ptr::read_volatile((REGS + reg) as *const u32) }
    }

    /// The panel as the host's display: each band lands in the frame
    /// buffer at its own lines, and the device is asked to copy them.
    pub struct Panel {
        width: u16,
        height: u16,
        /// The lines asked for since the device last copied.
        pending: (u16, u16),
    }

    impl Panel {
        /// The panel at the program's size. Its pixels go two to a word,
        /// so a line must be an even number of them.
        pub fn new(width: u16, height: u16) -> Self {
            assert!(
                width.is_multiple_of(2)
                    && usize::from(width) * usize::from(height) * 2 <= VRAM_BYTES,
                "QEMU's panel takes an even width and up to 800x600 32-bit pixels, not {width}x{height}"
            );
            write(WIN_SIZE, (u32::from(width) << 16) | u32::from(height));
            write(BPP, 16);
            Self {
                width,
                height,
                pending: (0, 0),
            }
        }
    }

    impl Display for Panel {
        fn size(&self) -> (u16, u16) {
            (self.width, self.height)
        }

        fn flush(&mut self, band: Band, pixels: &[u16]) {
            let words_per_row = usize::from(self.width) / 2;
            let first = usize::from(band.top) * words_per_row;
            // Two little-endian RGB565 pixels a word.
            for (i, pair) in pixels.as_chunks::<2>().0.iter().enumerate() {
                let word = u32::from(pair[0]) | (u32::from(pair[1]) << 16);
                // SAFETY: the panel's pixels fit the frame buffer (`new`),
                // and the host sends only lines on the panel.
                unsafe { ptr::write_volatile(VRAM.add(first + i), word) }
            }
            // The device copies when the display next refreshes (a
            // screenshot is one) and then clears the status bit. Until it
            // has, one request stands for every band sent since, so it
            // grows to cover them all.
            let (top, end) = if read(UPDATE_STATUS) & 1 != 0 {
                (self.pending.0.min(band.top), self.pending.1.max(band.end()))
            } else {
                (band.top, band.end())
            };
            self.pending = (top, end);
            write(UPDATE_FROM, u32::from(top));
            write(UPDATE_TO, (u32::from(self.width) << 16) | u32::from(end));
            // The device checks the content address against the frame
            // buffer's address space, where it sits at its CPU address, so
            // 0 is refused ("Invalid color content address"); the window's
            // pixels start at its first line.
            // SAFETY: the first line of the window is inside VRAM.
            let content = unsafe { VRAM.add(usize::from(top) * words_per_row) };
            write(UPDATE_CONTENT, content as u32);
            write(UPDATE_STATUS, 1);
            // A frame's bands come one after another before the host
            // waits; the wait says the frame, once.
            critical_section::with(|cs| {
                let shown = SHOWN.borrow(cs);
                let (frames, sent) = shown.get();
                let frames = if sent.is_none() { frames + 1 } else { frames };
                shown.set((frames, Some(now())));
            });
        }
    }
}
