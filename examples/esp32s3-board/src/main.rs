//! Ljós on the Elecrow CrowPanel 2.1" rotary display (ESP32-S3R8, ST7701S
//! 480x480 RGB panel, CST826 touch, PCF8574 expander, EC28 knob): every
//! `ljos_bare` seam on this board, running the smartwatch
//! (`examples/smartwatch`) in the middle of the round panel.
//!
//! - Display: the LCD_CAM's DPI output streams a 480x480 RGB565 frame from
//!   PSRAM through a ring of DMA descriptors, frame after frame with no CPU
//!   work; `flush` copies a band of lines into that frame and writes them
//!   back from the data cache.
//! - Touch and the knob's press: both sit on the expander, whose interrupt
//!   output is not wired to the chip (schematic U3 pin 14 reaches only the
//!   R18 pull-up), so they are sampled, but only while the user is there:
//!   a SYSTIMER alarm samples every [`SAMPLE_PERIOD`] from boot, from each
//!   knob detent, and while a finger is down or the knob held, then for
//!   [`LINGER`], and then nothing is armed (`ljos_bare::input::Sampler`).
//! - The knob's turns: GPIO interrupts on both encoder lines.
//! - Timer: SYSTIMER's counter, and an alarm for the program's deadline.
//! - Wait: interrupts masked, `ready` asked, `waiti` in one step.
//!
//! It logs over USB-Serial-JTAG: what started, then once a minute (on a
//! turn it was woken for anyway) the heap's high-water mark by owner, the
//! stack's untouched part and what the loop did.
//!
//! The register values, pins and timings come from the board's schematic,
//! the panel's and touch controller's datasheets and the register list in
//! Elecrow's ESPHome configuration (values only); the ESP track's
//! BOARD-FACTS cites each, and docs/research/16-small-devices.md sums up.

#![no_std]
#![no_main]
// `rsil`, `waiti` and reading the stack pointer.
#![feature(asm_experimental_arch)]

extern crate alloc;

use alloc::rc::Rc;
use core::alloc::{GlobalAlloc, Layout};
use core::cell::{Cell, RefCell};
use core::sync::atomic::{AtomicBool, Ordering};
use core::time::Duration;

use critical_section::Mutex;
use esp_alloc::MemoryCapability;
use esp_backtrace as _;
use esp_hal::{
    Blocking,
    clock::CpuClock,
    delay::Delay,
    dma::{BurstSize, DmaDescriptor, DmaTxBuffer, Owner, Preparation, aligned::DmaAlignedMut},
    gpio::{Event, Input as Pin, InputConfig, Io, Level, Output, OutputConfig, Pull},
    handler,
    i2c::master::{Config as I2cConfig, I2c},
    lcd_cam::{
        LcdCam,
        lcd::{
            ClockMode, Phase as ClockPhase, Polarity,
            dpi::{Config as DpiConfig, Dpi, Format, FrameTiming},
        },
    },
    main,
    psram::{Psram, PsramConfig, PsramMode},
    time::{Instant, Rate},
    timer::{OneShotTimer, systimer::SystemTimer},
};
use esp_println::println;
use esp32s3_board::{alarm, cst826, expander};
use ljos_bare::input::{ButtonLevels, Changes, Contact, Quadrature, Sampler};
use ljos_bare::{
    Band, ButtonEvent, Buttons, Display, Host, Mailbox, Seams, Source, Timer, Touch, TouchEvent,
    Wait,
};
use ljos_engine::Engine;
use ljos_runtime::{AllocTag, Clock, CountingAlloc, Time};

esp_bootloader_esp_idf::esp_app_desc!();

/// esp-alloc's heap, as a type the counting allocator can wrap.
///
/// It has two regions, internal SRAM first, then the PSRAM the frame
/// leaves. An allocation of [`PSRAM_FROM`] bytes or more (a scene, a text
/// layout, the engine's tables: big, and touched less often than the
/// runtime's small records) is asked of PSRAM first; anything else of SRAM
/// first; each falls back on the other when its first choice is full. The
/// smartwatch holds megabytes once loaded (6.9 MB in QEMU), which the SRAM
/// alone cannot. Atomics do not work in PSRAM on the S3 (esp-alloc's
/// `psram_allocator` notes), so a type that holds one must stay under that
/// size (the runtime's are a few words each) and the SRAM must not run out:
/// once it does, small allocations land in PSRAM too. QEMU's PSRAM keeps
/// atomics, so only the board can say whether the watch stays clear of
/// that. The QEMU example's heap is the same.
struct Heap;

/// Where an allocation starts being asked of PSRAM first. The host's band
/// buffer (15 KiB) stays below it, in the faster SRAM it is drawn into
/// every frame.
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

/// Internal SRAM for the heap: the runtime's 256 KB budget with room for
/// the app. The PSRAM the frame leaves is the heap's second region
/// ([`Heap`]).
const HEAP_BYTES: usize = 160 * 1024;

/// Lines the host draws at a time: 480 x 16 RGB565, 15 KiB. A band's rows
/// are 960 bytes, so each band starts on a 64-byte cache line of the
/// frame and its write-back touches only its own lines.
const BAND_ROWS: usize = 16;

/// The panel: 480 by 480 (BOARD-FACTS, the P021B002 datasheet).
const WIDTH: u16 = 480;
const HEIGHT: u16 = 480;

/// 2026-11-18T09:41:00Z, the wall clock's start until the firmware reads
/// the time from an RTC or the network: with no `std` the engine has none
/// of its own. It is the moment the desktop's reference picture of the
/// watch is taken at, so the board's face can be held against it.
const WALL_CLOCK_ORIGIN_MS: f64 = 1_794_994_860_000.0;

const FRAME_BYTES: usize = WIDTH as usize * HEIGHT as usize * 2;
/// A DMA descriptor moves at most 4095 bytes; 4032 is the largest multiple
/// of the 64-byte PSRAM burst below that.
const CHUNK: usize = 4032;
const DESCRIPTORS: usize = FRAME_BYTES.div_ceil(CHUNK);

/// How often touch and the knob's press are read while sampling: a tap
/// lasts longer, and a slide reads as a dozen points a second or more.
const SAMPLE_PERIOD: Duration = Duration::from_millis(20);
/// How long sampling goes on after the last sign of the user.
const LINGER: Duration = Duration::from_secs(10);
/// Encoder edges per detent: the EC28A has 15 pulses (60 edges) and 30
/// detents a turn.
const EDGES_PER_DETENT: u8 = 2;
/// The knob's lines at a detent. With two edges a detent, the detents are
/// where both contacts agree, open or closed; open reads high on the
/// pulled-up pins.
const KNOB_REST: (bool, bool) = (true, true);

/// How often the firmware reports, on a turn it ran anyway.
const REPORT_EVERY: Duration = Duration::from_secs(60);
/// What the unused stack is painted with.
const STACK_PAINT: u32 = 0xA5A5_A5A5;
/// Left unpainted below the stack pointer while painting: the painter's
/// own frame and the register-window spill area under it.
const STACK_MARGIN: usize = 1024;
/// Left unpainted above the stack's lowest address: esp-hal keeps its stack
/// guard word 60 bytes up (`stack-guard-offset`) under a data watchpoint,
/// which a write there would trip.
const STACK_GUARD_ROOM: usize = 64;

static MAILBOX: Mailbox<8> = Mailbox::new();

// ---- Timer: the SYSTIMER counter, alarm 0 for the program's deadline ----

/// The SYSTIMER's counter, as the host's time and the runtime's clock.
struct SysTimer;

static CLOCK: SysTimer = SysTimer;

fn now() -> Time {
    Time::from_micros(Instant::now().duration_since_epoch().as_micros())
}

fn hal(d: Duration) -> esp_hal::time::Duration {
    esp_hal::time::Duration::from_micros(d.as_micros() as u64)
}

impl Clock for SysTimer {
    fn now(&self) -> Time {
        now()
    }
}

/// The deadline the host asked for, and the alarm that ends its wait.
static DEADLINE: Mutex<Cell<Option<Time>>> = Mutex::new(Cell::new(None));
static DEADLINE_ALARM: Mutex<RefCell<Option<OneShotTimer<'static, Blocking>>>> =
    Mutex::new(RefCell::new(None));

/// Sets `alarm` for the next leg towards `at`, or stops it.
fn set_leg(alarm: &mut OneShotTimer<'static, Blocking>, at: Option<Time>) {
    match at.and_then(|at| alarm::next_leg(now(), at)) {
        // A timeout the comparator cannot hold is clamped by `next_leg`.
        Some(leg) => alarm.schedule(hal(leg)).expect("a leg fits the comparator"),
        None => alarm.stop(),
    }
}

struct DeadlineTimer;

impl Timer for DeadlineTimer {
    fn now(&self) -> Time {
        now()
    }

    fn wake_at(&mut self, at: Option<Time>) {
        critical_section::with(|cs| {
            DEADLINE.borrow(cs).set(at);
            if let Some(alarm) = DEADLINE_ALARM.borrow_ref_mut(cs).as_mut() {
                set_leg(alarm, at);
            }
        });
    }
}

/// The deadline's alarm fired: its interrupt has ended the wait, and the
/// host reads the clock itself. An alarm that fired a leg short of a far
/// deadline sets the next leg.
#[handler]
fn on_deadline() {
    critical_section::with(|cs| {
        if let Some(alarm) = DEADLINE_ALARM.borrow_ref_mut(cs).as_mut() {
            alarm.clear_interrupt();
            set_leg(alarm, DEADLINE.borrow(cs).get());
        }
    });
}

// ---- Wait: rsil, ask, waiti ----

/// The core sleeps in `waiti`. `ready` is asked with interrupts masked to
/// level 5 (where esp-hal's own critical sections mask), and `waiti 0`
/// unmasks and sleeps in one instruction, so an interrupt that lands
/// after the question still ends the sleep.
struct Waiti;

impl Wait for Waiti {
    fn wait(&mut self, ready: &dyn Fn() -> bool) {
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
        }
    }
}

// ---- Display: a PSRAM frame the DPI output streams ----

/// The frame, scanned out by DMA for ever and written by `flush`.
///
/// Held as a pointer, never as a slice: the scan-out's `prepare` made its
/// own view of the same PSRAM, so a `&mut` kept here for the program's
/// life would alias it. Each `flush` makes a slice of its band alone,
/// which lives only for that call; the DMA's reads are the hardware's,
/// not a Rust reference.
struct Frame {
    /// FRAME_BYTES / 2 pixels of PSRAM that nothing else in the program
    /// writes.
    pixels: *mut u16,
    /// The longest `flush` so far, copy and cache write-back.
    longest_flush: Duration,
}

impl Display for Frame {
    fn size(&self) -> (u16, u16) {
        (WIDTH, HEIGHT)
    }

    fn flush(&mut self, band: Band, pixels: &[u16]) {
        let start = now();
        let first = usize::from(band.top) * usize::from(WIDTH);
        assert!(
            first + pixels.len() <= FRAME_BYTES / 2,
            "esp32s3-board: a band past the frame's end"
        );
        // SAFETY: inside the frame (checked above), and the only reference
        // to it while this call runs: `Frame` keeps none between calls and
        // nothing else in the program makes one once scan-out has started.
        let lines =
            unsafe { core::slice::from_raw_parts_mut(self.pixels.add(first), pixels.len()) };
        lines.copy_from_slice(pixels);
        // The DMA reads PSRAM, not the cache. The band's lines start and
        // end on cache lines (960-byte rows), so this writes back nothing
        // but them.
        // SAFETY: the band's lines are this frame's and no one else's data
        // shares their cache lines.
        unsafe { DmaAlignedMut::new_unchecked(lines) }.writeback();
        self.longest_flush = self.longest_flush.max(now().saturating_since(start));
    }
}

/// The frame as a ring of DMA descriptors: the last links back to the
/// first, so the DMA streams frame after frame without software.
struct FrameRing {
    descriptors: &'static mut [DmaDescriptor],
    frame: *mut u8,
}

impl FrameRing {
    fn new(descriptors: &'static mut [DmaDescriptor], frame: *mut u8) -> Self {
        let n = descriptors.len();
        let base = descriptors.as_mut_ptr();
        for (i, d) in descriptors.iter_mut().enumerate() {
            let offset = i * CHUNK;
            let len = CHUNK.min(FRAME_BYTES - offset);
            d.set_size(len);
            d.set_length(len);
            d.set_suc_eof(false);
            d.set_owner(Owner::Dma);
            // SAFETY: `offset` is inside the frame.
            d.buffer = unsafe { frame.add(offset) };
            // SAFETY: `(i + 1) % n` is inside the descriptors.
            d.next = unsafe { base.add((i + 1) % n) };
        }
        Self { descriptors, frame }
    }
}

// SAFETY: the descriptors are 'static and owned by the ring, and so by the
// transfer, while the DMA reads them; the frame is 'static PSRAM that the
// DMA only reads. `Frame` writes it from the CPU while it streams, which
// at worst shows a band half-new for one refresh. The CPU's views of the
// frame never overlap in time: `prepare`'s lasts for the call, inside
// `send`, and `Frame` is made after it and holds a pointer, not a view.
unsafe impl DmaTxBuffer for FrameRing {
    type View = FrameRing;
    type Final = FrameRing;

    fn prepare(&mut self) -> Preparation {
        // SAFETY: the frame is FRAME_BYTES of PSRAM, 64-aligned, and shares
        // its cache lines with nothing; no other reference to it is live
        // (the impl's comment), and this one ends with the call.
        let frame = unsafe { core::slice::from_raw_parts_mut(self.frame, FRAME_BYTES) };
        // SAFETY: as above.
        unsafe { DmaAlignedMut::new_unchecked(frame) }.writeback();
        Preparation {
            start: self.descriptors.as_mut_ptr(),
            accesses_psram: true,
            burst_align: Some(BurstSize::Size64),
            // Descriptors are never handed back, so their owner bit means
            // nothing here.
            check_owner: Some(false),
            auto_write_back: false,
        }
    }

    fn into_view(self) -> Self::View {
        self
    }

    fn from_view(view: Self::View) -> Self::Final {
        view
    }
}

static mut FRAME_DESCRIPTORS: [DmaDescriptor; DESCRIPTORS] = [DmaDescriptor::EMPTY; DESCRIPTORS];

/// The ST7701S's 3-wire serial port: each word is a D/C bit then 8 bits,
/// MSB first, sampled on the rising edge of SCK.
struct PanelSpi<'d> {
    cs: Output<'d>,
    sck: Output<'d>,
    sda: Output<'d>,
    delay: Delay,
}

impl PanelSpi<'_> {
    fn word(&mut self, data: bool, byte: u8) {
        let bits = (u16::from(data) << 8) | u16::from(byte);
        for bit in (0..9).rev() {
            self.sck.set_low();
            self.sda.set_level(Level::from(bits & (1 << bit) != 0));
            self.delay.delay_micros(1);
            self.sck.set_high();
            self.delay.delay_micros(1);
        }
    }

    fn command(&mut self, command: u8, params: &[u8]) {
        self.cs.set_low();
        self.word(false, command);
        for &p in params {
            self.word(true, p);
        }
        self.cs.set_high();
        self.delay.delay_micros(2);
    }

    fn init_st7701s(&mut self) {
        // Software reset, then the panel vendor's register values.
        self.command(0x01, &[]);
        self.delay.delay_millis(120);
        for (command, params) in ST7701S_INIT {
            self.command(*command, params);
        }
        // Sleep out needs 120 ms before display on.
        self.command(0x11, &[]);
        self.delay.delay_millis(120);
        self.command(0x29, &[]);
        self.delay.delay_millis(50);
    }
}

/// The ST7701S's registers for this glass. Only the values are Elecrow's
/// (their ESPHome configuration); no drawing code was read.
const ST7701S_INIT: &[(u8, &[u8])] = &[
    // Command bank 2, page 0: display line, porch, inversion, gamma.
    (0xFF, &[0x77, 0x01, 0x00, 0x00, 0x10]),
    (0xCC, &[0x10]),
    (0xCD, &[0x08]),
    (
        0xB0,
        &[
            0x02, 0x13, 0x1B, 0x0D, 0x10, 0x05, 0x08, 0x07, 0x07, 0x24, 0x04, 0x11, 0x0E, 0x2C,
            0x33, 0x1D,
        ],
    ),
    (
        0xB1,
        &[
            0x05, 0x13, 0x1B, 0x0D, 0x11, 0x05, 0x08, 0x07, 0x07, 0x24, 0x04, 0x11, 0x0E, 0x2C,
            0x33, 0x1D,
        ],
    ),
    // Command bank 2, page 1: power.
    (0xFF, &[0x77, 0x01, 0x00, 0x00, 0x11]),
    (0xB0, &[0x5D]),
    (0xB1, &[0x43]),
    (0xB2, &[0x81]),
    (0xB3, &[0x80]),
    (0xB5, &[0x43]),
    (0xB7, &[0x85]),
    (0xB8, &[0x20]),
    (0xC1, &[0x78]),
    (0xC2, &[0x78]),
    (0xD0, &[0x88]),
    // Gate driver timing.
    (0xE0, &[0x00, 0x00, 0x02]),
    (
        0xE1,
        &[
            0x03, 0xA0, 0x00, 0x00, 0x04, 0xA0, 0x00, 0x00, 0x00, 0x20, 0x20,
        ],
    ),
    (0xE2, &[0x00; 13]),
    (0xE3, &[0x00, 0x00, 0x11, 0x00]),
    (0xE4, &[0x22, 0x00]),
    (
        0xE5,
        &[
            0x05, 0xEC, 0xA0, 0xA0, 0x07, 0xEE, 0xA0, 0xA0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
            0x00, 0x00,
        ],
    ),
    (0xE6, &[0x00, 0x00, 0x11, 0x00]),
    (0xE7, &[0x22, 0x00]),
    (
        0xE8,
        &[
            0x06, 0xED, 0xA0, 0xA0, 0x08, 0xEF, 0xA0, 0xA0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
            0x00, 0x00,
        ],
    ),
    (0xEB, &[0x00, 0x00, 0x40, 0x40, 0x00, 0x00, 0x00]),
    (
        0xED,
        &[
            0xFF, 0xFF, 0xFF, 0xBA, 0x0A, 0xBF, 0x45, 0xFF, 0xFF, 0x54, 0xFB, 0xA0, 0xAB, 0xFF,
            0xFF, 0xFF,
        ],
    ),
    (0xEF, &[0x10, 0x0D, 0x04, 0x08, 0x3F, 0x1F]),
    // Command bank 2, page 3.
    (0xFF, &[0x77, 0x01, 0x00, 0x00, 0x13]),
    (0xEF, &[0x08]),
    // Back to command bank 0: memory access order, 18-bit pixels (the 16
    // data lines are the bus's top bits).
    (0xFF, &[0x77, 0x01, 0x00, 0x00, 0x00]),
    (0x36, &[0x00]),
    (0x3A, &[0x60]),
];

// ---- Touch and the knob's press: sampled through the expander ----

/// Set by the sample alarm, taken by the touch seam's next read.
static SAMPLE_DUE: AtomicBool = AtomicBool::new(false);
static SAMPLE_ALARM: Mutex<RefCell<Option<OneShotTimer<'static, Blocking>>>> =
    Mutex::new(RefCell::new(None));

#[handler]
fn on_sample() {
    critical_section::with(|cs| {
        if let Some(alarm) = SAMPLE_ALARM.borrow_ref_mut(cs).as_mut() {
            alarm.clear_interrupt();
        }
    });
    SAMPLE_DUE.store(true, Ordering::Release);
    // Told once however many samples wait, and never refused.
    MAILBOX.ready(Source::Touch);
}

fn arm_sample(at: Option<Time>) {
    critical_section::with(|cs| {
        if let Some(alarm) = SAMPLE_ALARM.borrow_ref_mut(cs).as_mut() {
            set_leg(alarm, at);
        }
    });
}

/// The I2C bus's side of input: the expander's port and the touch
/// controller's report, read on each sample, and when to sample next.
struct Bus {
    i2c: I2c<'static, Blocking>,
    expander: u8,
    contact: Contact,
    /// The buttons held at the last sample.
    held: u8,
    /// Whether the last sample's reads failed, leaving `contact` and
    /// `held` as they were.
    read_failed: bool,
    sampler: Sampler,
    samples: u32,
}

impl Bus {
    /// Reads the port, then the touch report.
    ///
    /// The report is read on every sample, not only while the
    /// controller's interrupt line (expander P2) is low: if the line is a
    /// pulse rather than a level held until the report is read, a tap's
    /// pulse can start and end between two samples, and gating on it
    /// would lose the tap. A read with no finger costs one short I2C
    /// transfer, and only while sampling.
    fn sample(&mut self) -> Option<TouchEvent> {
        self.samples += 1;
        self.read_failed = true;
        let mut port = [expander::RUNNING];
        if self.i2c.read(self.expander, &mut port).is_err() {
            return None;
        }
        let held = expander::buttons_held(port[0]);
        if held != self.held {
            self.held = held;
            MAILBOX.ready(Source::Buttons);
        }
        let mut report = [0u8; cst826::REPORT_LEN];
        if self
            .i2c
            .write_read(cst826::ADDRESS, &[cst826::REPORT], &mut report)
            .is_err()
        {
            // A read that failed says nothing about the finger: lifting it
            // here would end a drag the user is still making. The touch
            // stays as it was and the next sample reads again, as a failed
            // expander read above leaves the buttons.
            return None;
        }
        self.read_failed = false;
        let point = cst826::point(&report).map(|(x, y)| (x.min(WIDTH - 1), y.min(HEIGHT - 1)));
        self.contact.update(point)
    }

    /// The user is there (a knob detent): sample if not sampling already.
    fn wake(&mut self) {
        if let Some(at) = self.sampler.wake(now()) {
            arm_sample(Some(at));
        }
    }
}

struct TouchSeam<'a> {
    bus: &'a RefCell<Bus>,
}

impl Touch for TouchSeam<'_> {
    fn read(&mut self) -> Option<TouchEvent> {
        if !SAMPLE_DUE.swap(false, Ordering::Acquire) {
            return None;
        }
        let mut bus = self.bus.borrow_mut();
        let event = bus.sample();
        // A failed read is no sign of the user: what it left in place is
        // the last good sample's, not what is there now. Counting it as
        // use would keep a bus that has stopped answering sampled every
        // period for ever; as it is, the linger bounds the retries, and
        // the next wake (a detent) tries again.
        let busy = !bus.read_failed && (bus.contact.is_down() || bus.held != 0);
        let next = bus.sampler.sampled(now(), busy);
        arm_sample(next);
        event
    }
}

// ---- The knob: turns by GPIO interrupt, its press through the bus ----

struct Knob {
    a: Pin<'static>,
    b: Pin<'static>,
    quadrature: Quadrature,
}

static KNOB: Mutex<RefCell<Option<Knob>>> = Mutex::new(RefCell::new(None));
/// Detents turned and not yet read, clockwise positive.
static DETENTS: Mutex<Cell<i32>> = Mutex::new(Cell::new(0));
/// Whether a detent was turned since the last read. Apart from `DETENTS`
/// because a detent one way and one back sum to nothing, and the user
/// who turned them is still there.
static TURNED: Mutex<Cell<bool>> = Mutex::new(Cell::new(false));

#[handler]
fn on_knob() {
    critical_section::with(|cs| {
        let mut knob = KNOB.borrow_ref_mut(cs);
        let Some(knob) = knob.as_mut() else {
            return;
        };
        knob.a.clear_interrupt();
        knob.b.clear_interrupt();
        let detents = knob.quadrature.update(knob.a.is_high(), knob.b.is_high());
        if detents != 0 {
            let pending = DETENTS.borrow(cs);
            pending.set(pending.get() + i32::from(detents));
            TURNED.borrow(cs).set(true);
            // Only a whole detent wakes the loop: half of one is no news.
            MAILBOX.ready(Source::Buttons);
        }
    });
}

struct ButtonSeam<'a> {
    bus: &'a RefCell<Bus>,
    levels: ButtonLevels,
    pending: Option<Changes>,
    turned: i32,
}

impl Buttons for ButtonSeam<'_> {
    fn read(&mut self) -> Option<ButtonEvent> {
        let (detents, turned) = critical_section::with(|cs| {
            (
                DETENTS.borrow(cs).replace(0),
                TURNED.borrow(cs).replace(false),
            )
        });
        if turned {
            // A turn is the user, whatever it came to: listen for touch
            // and the press too.
            self.bus.borrow_mut().wake();
        }
        if detents != 0 {
            self.turned += detents;
            let turn = detents.clamp(i32::from(i16::MIN), i32::from(i16::MAX)) as i16;
            return Some(ButtonEvent::Turn(turn));
        }
        let held = self.bus.borrow().held;
        let changes = self.pending.get_or_insert_with(|| self.levels.update(held));
        let event = changes.next();
        if event.is_none() {
            self.pending = None;
        }
        event
    }
}

// ---- Stack watermark ----

unsafe extern "C" {
    /// The lowest address of the main stack, which grows down to it.
    static _stack_end_cpu0: u32;
}

/// Where painting starts: above the stack guard.
fn stack_bottom() -> usize {
    (&raw const _stack_end_cpu0) as usize + STACK_GUARD_ROOM
}

fn stack_pointer() -> usize {
    let sp: usize;
    // SAFETY: reads a register.
    unsafe { core::arch::asm!("mov {0}, sp", out(reg) sp) };
    sp
}

/// Paints the stack below what is in use, so its untouched part can be
/// measured later. Returns the bytes painted.
fn paint_stack() -> usize {
    let bottom = stack_bottom();
    let top = stack_pointer() - STACK_MARGIN;
    let mut at = bottom;
    while at < top {
        // SAFETY: between the stack's lowest address and well below the
        // live frames; nothing else uses it.
        unsafe { core::ptr::write_volatile(at as *mut u32, STACK_PAINT) };
        at += 4;
    }
    top - bottom
}

/// The bytes at the bottom of the stack still painted: what it never
/// grew into.
fn untouched_stack(painted: usize) -> usize {
    let bottom = stack_bottom();
    let mut at = bottom;
    // SAFETY: as in `paint_stack`; reading below the live frames.
    while at < bottom + painted
        && unsafe { core::ptr::read_volatile(at as *const u32) } == STACK_PAINT
    {
        at += 4;
    }
    at - bottom
}

// ---- The program ----

#[main]
fn main() -> ! {
    let painted_stack = paint_stack();
    let peripherals = esp_hal::init(esp_hal::Config::default().with_cpu_clock(CpuClock::max()));
    esp_alloc::heap_allocator!(size: HEAP_BYTES);
    let delay = Delay::new();
    println!("esp32s3-board: boot");

    // PSRAM: the ESP32-S3R8's 8 MB, octal. The frame takes its start.
    let psram = Psram::new(
        peripherals.PSRAM,
        PsramConfig {
            mode: PsramMode::OctalSpi,
            ..Default::default()
        },
    );
    let (psram_start, psram_len) = psram.raw_parts();
    let frame_offset = psram_start.align_offset(64);
    assert!(
        psram_len >= frame_offset + FRAME_BYTES,
        "esp32s3-board: {psram_len} B of PSRAM cannot hold a {FRAME_BYTES} B frame"
    );
    // SAFETY: inside the mapped PSRAM, 64-aligned, and used for nothing
    // else for the program's life.
    let frame_ptr = unsafe { psram_start.add(frame_offset) };
    // Black before scan-out starts, written through the pointer so no view
    // of the frame outlives this line (`Frame`'s doc).
    // SAFETY: as above.
    unsafe { core::ptr::write_bytes(frame_ptr, 0, FRAME_BYTES) };
    // The rest of PSRAM is the heap's, for what is big ([`Heap`]).
    let heap_offset = (frame_offset + FRAME_BYTES).next_multiple_of(64);
    let psram_heap = psram_len.saturating_sub(heap_offset);
    if psram_heap > 0 {
        // SAFETY: the mapped PSRAM past the frame, which nothing else in
        // the program uses.
        unsafe {
            esp_alloc::HEAP.add_region(esp_alloc::HeapRegion::new(
                psram_start.add(heap_offset),
                psram_heap,
                MemoryCapability::External.into(),
            ));
        }
    }
    println!(
        "esp32s3-board: psram {psram_len} B, frame {FRAME_BYTES} B at {frame_ptr:p}, heap {psram_heap} B"
    );

    // The I2C bus: the expander, then touch.
    let mut i2c = I2c::new(
        peripherals.I2C0,
        // The PCF8574 is a 100 kHz part.
        I2cConfig::default().with_frequency(Rate::from_khz(100)),
    )
    .expect("i2c config")
    .with_sda(peripherals.GPIO38)
    .with_scl(peripherals.GPIO39);
    let mut found = [0u8; 16];
    let mut count = 0;
    for address in 0x08u8..0x78 {
        if count < found.len() && i2c.read(address, &mut [0u8]).is_ok() {
            found[count] = address;
            count += 1;
        }
    }
    let found = &found[..count];
    let Some(expander) = expander::choose(found) else {
        panic!("esp32s3-board: no PCF8574 among the I2C devices at {found:02x?}");
    };
    println!("esp32s3-board: i2c devices {found:02x?}, expander 0x{expander:02x}");
    // Every step is checked: a panel whose power or reset write was lost
    // stays dark with nothing to say why, so stop here and say it.
    if let Err(failed) = expander::power_up(
        |port| i2c.write(expander, &[port]),
        |wait| delay.delay_millis(wait.as_millis() as u32),
    ) {
        panic!(
            "esp32s3-board: the expander at 0x{expander:02x} did not take port 0x{:02x} in {} tries ({:?}), so the panel is not started",
            failed.port,
            expander::WRITE_TRIES,
            failed.error
        );
    }

    let mut spi = PanelSpi {
        cs: Output::new(peripherals.GPIO16, Level::High, OutputConfig::default()),
        sck: Output::new(peripherals.GPIO2, Level::High, OutputConfig::default()),
        sda: Output::new(peripherals.GPIO1, Level::Low, OutputConfig::default()),
        delay,
    };
    spi.init_st7701s();

    // RGB565 onto the panel's 18-bit bus: data 0-4 blue, 5-10 green,
    // 11-15 red. Porches and clock from ESPHome's tested configuration,
    // under the datasheet's 30 MHz.
    let config = DpiConfig::default()
        .with_frequency(Rate::from_mhz(18))
        .with_clock_mode(ClockMode {
            polarity: Polarity::IdleLow,
            phase: ClockPhase::ShiftLow,
        })
        .with_format(Format {
            enable_2byte_mode: true,
            ..Default::default()
        })
        .with_timing(FrameTiming {
            horizontal_active_width: WIDTH as usize,
            horizontal_total_width: WIDTH as usize + 40,
            horizontal_blank_front_porch: 20,
            vertical_active_height: HEIGHT as usize,
            vertical_total_height: HEIGHT as usize + 28,
            vertical_blank_front_porch: 20,
            hsync_width: 10,
            vsync_width: 10,
            hsync_position: 0,
        })
        .with_vsync_idle_level(Level::High)
        .with_hsync_idle_level(Level::High)
        .with_de_idle_level(Level::Low)
        .with_disable_black_region(false);
    let lcd_cam = LcdCam::new(peripherals.LCD_CAM);
    let dpi = Dpi::new(lcd_cam.lcd, peripherals.DMA_CH0, config)
        .expect("dpi config")
        .with_vsync(peripherals.GPIO7)
        .with_hsync(peripherals.GPIO15)
        .with_de(peripherals.GPIO40)
        .with_pclk(peripherals.GPIO41)
        .with_data0(peripherals.GPIO5)
        .with_data1(peripherals.GPIO45)
        .with_data2(peripherals.GPIO48)
        .with_data3(peripherals.GPIO47)
        .with_data4(peripherals.GPIO21)
        .with_data5(peripherals.GPIO14)
        .with_data6(peripherals.GPIO13)
        .with_data7(peripherals.GPIO12)
        .with_data8(peripherals.GPIO11)
        .with_data9(peripherals.GPIO10)
        .with_data10(peripherals.GPIO9)
        .with_data11(peripherals.GPIO46)
        .with_data12(peripherals.GPIO3)
        .with_data13(peripherals.GPIO8)
        .with_data14(peripherals.GPIO18)
        .with_data15(peripherals.GPIO17);
    // SAFETY: the descriptors are used by this ring alone, once.
    let descriptors = unsafe { &mut *core::ptr::addr_of_mut!(FRAME_DESCRIPTORS) };
    let ring = FrameRing::new(descriptors, frame_ptr);
    // The transfer lives until reset: the DMA loops the ring and the LCD
    // starts each frame by itself.
    let scanout = match dpi.send(true, ring) {
        Ok(transfer) => transfer,
        Err((error, _, _)) => panic!("esp32s3-board: scan-out did not start: {error:?}"),
    };
    core::mem::forget(scanout);
    // The backlight's low-side switch; high is on. Held to the end of
    // `main`, which never returns, so the pin stays an output.
    let _backlight = Output::new(peripherals.GPIO6, Level::High, OutputConfig::default());
    println!("esp32s3-board: panel 480x480 rgb565 at 18 MHz, backlight on");

    let mut chip = [0u8; 2];
    match i2c.write_read(cst826::ADDRESS, &[0xAA], &mut chip) {
        Ok(()) => println!("esp32s3-board: touch CST826 chip {chip:02x?}"),
        Err(e) => println!("esp32s3-board: touch CST826 did not answer: {e:?}"),
    }

    // SYSTIMER: alarm 0 for the program's deadline, alarm 1 for samples.
    let systimer = SystemTimer::new(peripherals.SYSTIMER);
    let mut deadline = OneShotTimer::new(systimer.alarm0);
    deadline.set_interrupt_handler(on_deadline);
    let mut sample = OneShotTimer::new(systimer.alarm1);
    sample.set_interrupt_handler(on_sample);
    critical_section::with(|cs| {
        deadline.listen();
        sample.listen();
        DEADLINE_ALARM.borrow_ref_mut(cs).replace(deadline);
        SAMPLE_ALARM.borrow_ref_mut(cs).replace(sample);
    });

    // The knob's two lines, each edge an interrupt.
    let mut io = Io::new(peripherals.IO_MUX);
    io.set_interrupt_handler(on_knob);
    let pull_up = InputConfig::default().with_pull(Pull::Up);
    let mut a = Pin::new(peripherals.GPIO42, pull_up);
    let mut b = Pin::new(peripherals.GPIO4, pull_up);
    critical_section::with(|cs| {
        // Read now, the knob may be between detents (turned during boot):
        // the detents stay at the resting levels, and counting waits for
        // one.
        let quadrature = Quadrature::new(KNOB_REST.0, KNOB_REST.1, EDGES_PER_DETENT)
            .reading(a.is_high(), b.is_high());
        a.listen(Event::AnyEdge);
        b.listen(Event::AnyEdge);
        KNOB.borrow_ref_mut(cs).replace(Knob { a, b, quadrature });
    });

    if ljos_runtime::set_host_clock(&CLOCK).is_err() {
        unreachable!("the firmware gives the host clock once");
    }
    // The heap by owner follows the gate's rule: what the runtime makes to
    // run the app's objects is the runtime's, even under the app's scope.
    if ljos_runtime::set_alloc_counter(&ALLOC).is_err() {
        unreachable!("the firmware gives the allocator once");
    }
    let engine = Engine::new();
    engine.set_clock(Rc::new(SysTimer));
    // The watch's clock reads the wall clock, which an engine with no `std`
    // has only as a host pins it.
    engine.set_wall_clock_origin(Some(WALL_CLOCK_ORIGIN_MS));
    let before = ALLOC.stats();

    // The program: the watch, its own 454 pixels in the middle of the
    // panel's 480. What it makes is the app's.
    let loaded = ALLOC.tagged(AllocTag::App, || {
        ljos_example_smartwatch_device::load(engine, now(), WIDTH, HEIGHT)
    });
    let mut program = match loaded {
        Ok(watch) => watch,
        Err(e) => panic!("esp32s3-board: {e}"),
    };

    let bus = RefCell::new(Bus {
        i2c,
        expander,
        contact: Contact::new(),
        held: 0,
        read_failed: false,
        sampler: Sampler::new(SAMPLE_PERIOD, LINGER),
        samples: 0,
    });
    // Starting is a sign of the user: listen for a while.
    bus.borrow_mut().wake();

    let mut buffer = alloc::vec![0u16; usize::from(WIDTH) * BAND_ROWS];
    let mut display = Frame {
        // The frame is u16-aligned since it is 64-aligned.
        pixels: frame_ptr.cast::<u16>(),
        longest_flush: Duration::ZERO,
    };
    let mut timer = DeadlineTimer;
    let mut wait = Waiti;
    let mut touch = TouchSeam { bus: &bus };
    let mut buttons = ButtonSeam {
        bus: &bus,
        levels: ButtonLevels::new(),
        pending: None,
        turned: 0,
    };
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
        Ok(host) => host,
        Err(e) => panic!("esp32s3-board: {e}"),
    };
    host.turn(&mut program);
    let started = ALLOC.stats();
    println!(
        "esp32s3-board: started, heap high-water {} B (runtime {} B, app {} B), {} B before the program",
        started.total.high_water,
        started.runtime.high_water,
        started.app.high_water,
        before.total.high_water,
    );
    println!("esp32s3-board: idle");

    let mut reported = now();
    loop {
        host.step(&mut program);
        let at = now();
        if at.saturating_since(reported) < REPORT_EVERY {
            continue;
        }
        reported = at;
        let heap = ALLOC.stats();
        let loop_stats = host.stats();
        let bus = bus.borrow();
        println!(
            "esp32s3-board: {} s: heap high-water {} B (runtime {} B, app {} B), live {} B in {} allocations ({} made); esp-alloc used {} B of {} B",
            at.as_micros() / 1_000_000,
            heap.total.high_water,
            heap.runtime.high_water,
            heap.app.high_water,
            heap.total.live,
            heap.total.live_allocations,
            heap.total.allocations,
            esp_alloc::HEAP.used(),
            HEAP_BYTES + psram_heap,
        );
        println!(
            "esp32s3-board: stack {} B never used of {} B painted",
            untouched_stack(painted_stack),
            painted_stack,
        );
        println!(
            "esp32s3-board: {} wakes ({} timer, {} input, {} message, {} with nothing to do), {} frames, {} bands, {} lines; {} samples, sampling {}",
            loop_stats.wakes,
            loop_stats.timer_wakes,
            loop_stats.input_wakes,
            loop_stats.message_wakes,
            loop_stats.empty_wakes,
            loop_stats.frames,
            loop_stats.bands,
            loop_stats.lines,
            bus.samples,
            bus.sampler.is_sampling(),
        );
        // A band the renderer refused is lines left as they were.
        let drawn = program.drawn();
        println!(
            "esp32s3-board: watch drew {} bands, refused {}",
            drawn.bands, drawn.refused,
        );
    }
}
