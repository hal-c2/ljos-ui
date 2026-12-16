//! Ljós's no_std core on an ESP32-S3, booted in Espressif's QEMU.
//!
//! The same `ljos_reactive` and `ljos_runtime` a desktop app links, without
//! their `std` feature: a small reactive graph (two properties, a binding
//! that adds them, an effect that records the sum) changes in a job that
//! `ljos_runtime`'s scheduler runs in one frame, timed by the chip's
//! SysTimer. It prints over UART what the graph ended with and the heap's
//! high-water mark, the runtime's and the app's apart, from a counting
//! allocator around esp-alloc's heap. On QEMU it then fills the emulator's
//! virtual RGB panel with four RGB565 bands, so a screenshot can show that
//! pixels written from Rust reach a display. `mise run esp32:qemu` builds
//! it, boots it and checks all of that.

#![no_std]
#![no_main]

extern crate alloc;

use alloc::boxed::Box;
use alloc::rc::Rc;
use alloc::vec::Vec;
use core::alloc::{GlobalAlloc, Layout};
use core::cell::RefCell;
use core::time::Duration;

use esp_backtrace as _;
use esp_hal::{clock::CpuClock, main, time::Instant};
use esp_println::println;
use ljos_reactive::{Graph, NodeId};
use ljos_runtime::{
    AllocTag, Clock, CountingAlloc, FnJob, FrameBudget, JobCx, JobPoll, Lane, ProcIdAllocator,
    Scheduler, Time,
};

esp_bootloader_esp_idf::esp_app_desc!();

/// esp-alloc's heap, as a type the counting allocator can wrap: the heap is
/// a static, and `GlobalAlloc` is implemented on it, not on a reference.
struct Heap;

// SAFETY: every call goes straight to esp-alloc's heap, which upholds
// `GlobalAlloc`'s contract itself.
unsafe impl GlobalAlloc for Heap {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        // SAFETY: the caller's contract is `alloc`'s.
        unsafe { esp_alloc::HEAP.alloc(layout) }
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        // SAFETY: the caller's contract is `alloc_zeroed`'s.
        unsafe { esp_alloc::HEAP.alloc_zeroed(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        // SAFETY: the caller's contract is `dealloc`'s.
        unsafe { esp_alloc::HEAP.dealloc(ptr, layout) }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        // SAFETY: the caller's contract is `realloc`'s.
        unsafe { esp_alloc::HEAP.realloc(ptr, layout, new_size) }
    }
}

#[global_allocator]
static ALLOC: CountingAlloc<Heap> = CountingAlloc::new(Heap);

const HEAP_BYTES: usize = 64 * 1024;

/// The runtime's clock: the SysTimer, which counts from boot.
struct SysTimer;

impl Clock for SysTimer {
    fn now(&self) -> Time {
        Time::from_micros(Instant::now().duration_since_epoch().as_micros())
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
    let _peripherals = esp_hal::init(esp_hal::Config::default().with_cpu_clock(CpuClock::max()));
    esp_alloc::heap_allocator!(size: HEAP_BYTES);
    println!("esp32s3-qemu: boot");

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

    let start = clock.now();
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

    let stats = ALLOC.stats();
    println!(
        "esp32s3-qemu: heap high-water {} B (runtime {} B, app {} B), live {} B in {} allocations; esp-alloc used {} B of {} B",
        stats.total.high_water,
        stats.runtime.high_water,
        stats.app.high_water,
        stats.total.live,
        stats.total.allocations,
        esp_alloc::HEAP.used(),
        HEAP_BYTES,
    );

    if panel::on_qemu() {
        panel::fill_bands();
        println!(
            "esp32s3-qemu: panel {}x{} rgb565, {} bands",
            panel::WIDTH,
            panel::HEIGHT,
            panel::BANDS.len()
        );
    } else {
        println!("esp32s3-qemu: panel none (not QEMU)");
    }

    println!("esp32s3-qemu: idle");
    // Nothing is left to do: the core sleeps in waiti until an interrupt,
    // and none is enabled.
    loop {
        esp_hal::interrupt::wait_for_interrupt();
    }
}

/// QEMU's virtual RGB panel (Espressif's `hw/display/esp_rgb.c`): registers
/// at 0x2100_0000, and a frame buffer of up to 800x600 32-bit pixels at
/// 0x2000_0000. It exists only in the emulator; the board's ST7701S panel is
/// another matter (docs/research/16-small-devices.md).
mod panel {
    use core::ptr;

    pub const WIDTH: u32 = 480;
    pub const HEIGHT: u32 = 480;
    /// Red, green, blue, white, top to bottom, in RGB565.
    pub const BANDS: [u16; 4] = [0xF800, 0x07E0, 0x001F, 0xFFFF];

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
        // SAFETY: the device takes 32-bit writes to its registers; called
        // only once `on_qemu` said the device is there.
        unsafe { ptr::write_volatile((REGS + reg) as *mut u32, value) }
    }

    /// Fills the frame with the bands and asks the device to show it.
    pub fn fill_bands() {
        write(WIN_SIZE, (WIDTH << 16) | HEIGHT);
        write(BPP, 16);
        let band_rows = HEIGHT / BANDS.len() as u32;
        let words_per_row = WIDTH / 2;
        for y in 0..HEIGHT {
            let colour = u32::from(BANDS[(y / band_rows) as usize]);
            // Two little-endian RGB565 pixels a word.
            let pair = colour | (colour << 16);
            for x in 0..words_per_row {
                // SAFETY: 480x480x2 bytes is inside the device's 800x600x4.
                unsafe { ptr::write_volatile(VRAM.add((y * words_per_row + x) as usize), pair) }
            }
        }
        write(UPDATE_FROM, 0);
        write(UPDATE_TO, (WIDTH << 16) | HEIGHT);
        // The device checks the content address against the frame buffer's
        // address space, where it sits at its CPU address, so 0 is refused
        // ("Invalid color content address") and the copy never happens.
        write(UPDATE_CONTENT, VRAM as u32);
        // The copy happens when the display next refreshes (a screenshot
        // is one), which clears the bit; nothing here waits for it.
        write(UPDATE_STATUS, 1);
    }
}
