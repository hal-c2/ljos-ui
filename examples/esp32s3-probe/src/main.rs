//! Board probe for the Elecrow CrowPanel 2.1" rotary display (ESP32-S3R8,
//! ST7701S 480x480 RGB panel, CST826 touch, PCF8574 expander, EC28 knob).
//!
//! It proves each part of the board from bare esp-hal before any Ljós code
//! runs on it: PSRAM maps, the panel shows a test frame streamed from a PSRAM
//! framebuffer, and touch, knob press and knob turns reach the serial log.
//! The pin map and every register value come from the board's schematic, the
//! panel and touch datasheets, and the register list in Elecrow's ESPHome
//! configuration; `BOARD-FACTS.md` in the ESP track's scratch area cites each.

#![no_std]
#![no_main]

extern crate alloc;

use core::cell::RefCell;
use core::sync::atomic::{AtomicI32, AtomicU32, Ordering};

use critical_section::Mutex;
use esp_hal::{
    clock::CpuClock,
    delay::Delay,
    dma::{BurstSize, DmaDescriptor, DmaTxBuffer, Owner, Preparation, aligned::DmaAlignedMut},
    gpio::{Event, Input, InputConfig, Io, Level, Output, OutputConfig, Pull},
    handler,
    i2c::master::{Config as I2cConfig, I2c},
    lcd_cam::{
        LcdCam,
        lcd::{
            ClockMode, Phase, Polarity,
            dpi::{Config as DpiConfig, Dpi, Format, FrameTiming},
        },
    },
    main,
    psram::{Psram, PsramConfig, PsramMode},
    time::{Duration, Rate},
    timer::{PeriodicTimer, timg::TimerGroup},
};
use esp_println::println;

esp_bootloader_esp_idf::esp_app_desc!();

const WIDTH: usize = 480;
const HEIGHT: usize = 480;
const FRAME_BYTES: usize = WIDTH * HEIGHT * 2;

// A DMA descriptor moves at most 4095 bytes. 4032 is the largest multiple of
// 64 below that, so every chunk of the PSRAM framebuffer starts on the 64-byte
// burst the DMA uses for external memory.
const CHUNK: usize = 4032;
const DESCRIPTORS: usize = FRAME_BYTES.div_ceil(CHUNK);

const EXPANDER_DEFAULT: u8 = 0x21;
const TOUCH: u8 = 0x15;

// PCF8574 port bits (schematic U3). Writing 1 makes a pin an input with a
// weak pull-up, so the input pins are always written high.
const TP_RST: u8 = 1 << 0;
const TP_INT: u8 = 1 << 2;
const LCD_POWER_OFF: u8 = 1 << 3;
const LCD_RST: u8 = 1 << 4;
const KNOB_SW: u8 = 1 << 5;
const INPUTS: u8 = (1 << 1) | TP_INT | KNOB_SW | (1 << 6) | (1 << 7);

// The expander's interrupt line is not wired to the ESP32, so touch and the
// knob press can only be sampled. The tick is the slowest rate at which a tap
// still reads as one.
const SAMPLE_PERIOD_MS: u64 = 50;

static TICKS: AtomicU32 = AtomicU32::new(0);
static KNOB_STEPS: AtomicI32 = AtomicI32::new(0);
static TICKER: Mutex<RefCell<Option<PeriodicTimer<'static, esp_hal::Blocking>>>> =
    Mutex::new(RefCell::new(None));
static ENCODER: Mutex<RefCell<Option<(Input<'static>, Input<'static>)>>> =
    Mutex::new(RefCell::new(None));

static mut FRAME_DESCRIPTORS: [DmaDescriptor; DESCRIPTORS] = [DmaDescriptor::EMPTY; DESCRIPTORS];

#[main]
fn main() -> ! {
    let peripherals = esp_hal::init(esp_hal::Config::default().with_cpu_clock(CpuClock::max()));
    esp_alloc::heap_allocator!(size: 64 * 1024);
    let delay = Delay::new();

    println!("probe: ESP32-S3 up, CPU at max clock");

    // PSRAM. The board's ESP32-S3R8 has 8 MB of octal PSRAM in the package.
    let psram = Psram::new(
        peripherals.PSRAM,
        PsramConfig {
            mode: PsramMode::OctalSpi,
            ..Default::default()
        },
    );
    let (psram_start, psram_len) = psram.raw_parts();
    println!("psram: mapped {} bytes at {:p}", psram_len, psram_start);
    if psram_len < FRAME_BYTES {
        panic!(
            "psram: {} bytes cannot hold a {} byte frame",
            psram_len, FRAME_BYTES
        );
    }

    // The framebuffer takes the start of PSRAM; the rest becomes heap.
    let frame_offset = psram_start.align_offset(64);
    let frame: &'static mut [u8] =
        unsafe { core::slice::from_raw_parts_mut(psram_start.add(frame_offset), FRAME_BYTES) };
    let heap_start = frame_offset + FRAME_BYTES;
    unsafe {
        esp_alloc::HEAP.add_region(esp_alloc::HeapRegion::new(
            psram_start.add(heap_start),
            psram_len - heap_start,
            esp_alloc::MemoryCapability::External.into(),
        ));
    }
    draw_test_frame(frame);
    println!(
        "frame: {}x{} RGB565, {} bytes in PSRAM",
        WIDTH, HEIGHT, FRAME_BYTES
    );

    // I2C bus: expander, touch.
    let mut i2c = I2c::new(
        peripherals.I2C0,
        I2cConfig::default().with_frequency(Rate::from_khz(100)),
    )
    .expect("i2c config")
    .with_sda(peripherals.GPIO38)
    .with_scl(peripherals.GPIO39);

    let mut expander = EXPANDER_DEFAULT;
    let mut found = [0u8; 16];
    let mut count = 0;
    for address in 0x08u8..0x78 {
        let mut byte = [0u8];
        if i2c.read(address, &mut byte).is_ok() {
            if count < found.len() {
                found[count] = address;
                count += 1;
            }
        }
    }
    println!("i2c: devices at {:02x?}", &found[..count]);
    // The wiki and Elecrow's configuration put the expander at 0x21; the
    // schematic's note says 0x3C. Take whichever PCF8574 address answers.
    if !found[..count].contains(&EXPANDER_DEFAULT) {
        if let Some(&a) = found[..count]
            .iter()
            .find(|&&a| (0x20..=0x27).contains(&a) || (0x38..=0x3f).contains(&a))
        {
            expander = a;
        }
    }
    println!("expander: using 0x{:02x}", expander);

    // Power cycle the panel with it and touch held in reset, then release
    // both. The schematic's PMOS switch turns VDD_LCD on when P3 is low;
    // Elecrow's configuration drives it high, which the schematic contradicts.
    let off = INPUTS | LCD_POWER_OFF;
    let held = INPUTS;
    let released = INPUTS | TP_RST | LCD_RST;
    let _ = i2c.write(expander, &[off]);
    delay.delay_millis(20);
    let _ = i2c.write(expander, &[held]);
    delay.delay_millis(20);
    let _ = i2c.write(expander, &[released]);
    // ST7701S needs 120 ms after reset; CST826 needs 100 ms.
    delay.delay_millis(120);
    println!(
        "expander: wrote 0x{:02x} (panel powered, resets released)",
        released
    );

    // ST7701S register setup over its 3-wire, 9-bit serial port.
    let mut spi = PanelSpi {
        cs: Output::new(peripherals.GPIO16, Level::High, OutputConfig::default()),
        sck: Output::new(peripherals.GPIO2, Level::High, OutputConfig::default()),
        sda: Output::new(peripherals.GPIO1, Level::Low, OutputConfig::default()),
        delay,
    };
    spi.init_st7701s();
    println!("panel: ST7701S init sent");

    // RGB output. 16 lines carry RGB565 into the top bits of the panel's
    // 18-bit bus: data 0-4 blue, 5-10 green, 11-15 red.
    let lcd_cam = LcdCam::new(peripherals.LCD_CAM);
    let config = DpiConfig::default()
        .with_frequency(Rate::from_mhz(18))
        .with_clock_mode(ClockMode {
            polarity: Polarity::IdleLow,
            phase: Phase::ShiftLow,
        })
        .with_format(Format {
            enable_2byte_mode: true,
            ..Default::default()
        })
        .with_timing(FrameTiming {
            horizontal_active_width: WIDTH,
            // hsync 10 + back porch 10 + active + front porch 20
            horizontal_total_width: WIDTH + 40,
            horizontal_blank_front_porch: 20,
            vertical_active_height: HEIGHT,
            // vsync 10 + back porch 10 + active + front porch 8
            vertical_total_height: HEIGHT + 28,
            vertical_blank_front_porch: 20,
            hsync_width: 10,
            vsync_width: 10,
            hsync_position: 0,
        })
        .with_vsync_idle_level(Level::High)
        .with_hsync_idle_level(Level::High)
        .with_de_idle_level(Level::Low)
        .with_disable_black_region(false);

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

    let ring = FrameRing::new(
        unsafe { &mut *core::ptr::addr_of_mut!(FRAME_DESCRIPTORS) },
        frame,
    );
    // The DMA loops the ring and the LCD starts the next frame by itself, so
    // the panel refreshes with no CPU work. The transfer lives until reset.
    let _scanout = match dpi.send(true, ring) {
        Ok(transfer) => transfer,
        Err((error, _, _)) => panic!("dpi: scan-out did not start: {:?}", error),
    };
    println!("panel: scan-out running at 18 MHz pixel clock");

    // The backlight switch is a low-side NPN on GPIO6; high is on.
    let _backlight = Output::new(peripherals.GPIO6, Level::High, OutputConfig::default());
    println!("panel: backlight on");

    let mut touch_id = [0u8; 2];
    let mut touch_fw = [0u8; 2];
    let id_ok = i2c.write_read(TOUCH, &[0xAA], &mut touch_id).is_ok();
    let fw_ok = i2c.write_read(TOUCH, &[0xA6], &mut touch_fw).is_ok();
    println!(
        "touch: CST826 at 0x15 chip {:02x?} ({}), firmware {:02x?} ({})",
        touch_id,
        if id_ok { "read" } else { "no answer" },
        touch_fw,
        if fw_ok { "read" } else { "no answer" },
    );

    // Knob turns are direct GPIO interrupts; the knob's press is on the
    // expander and is sampled with touch.
    let mut io = Io::new(peripherals.IO_MUX);
    io.set_interrupt_handler(on_encoder);
    let pull_up = InputConfig::default().with_pull(Pull::Up);
    let mut encoder_a = Input::new(peripherals.GPIO42, pull_up);
    let encoder_b = Input::new(peripherals.GPIO4, pull_up);
    critical_section::with(|cs| {
        encoder_a.listen(Event::AnyEdge);
        ENCODER.borrow_ref_mut(cs).replace((encoder_a, encoder_b));
    });

    let timers = TimerGroup::new(peripherals.TIMG0);
    let mut ticker = PeriodicTimer::new(timers.timer0);
    ticker.set_interrupt_handler(on_tick);
    critical_section::with(|cs| {
        ticker.listen();
        ticker
            .start(Duration::from_millis(SAMPLE_PERIOD_MS))
            .expect("sample timer");
        TICKER.borrow_ref_mut(cs).replace(ticker);
    });

    print_memory();
    println!("probe: idle, waiting for interrupts");

    let mut last_port = INPUTS;
    let mut last_steps = 0;
    let mut touching = false;
    let mut ticks_since_report = 0u32;
    loop {
        // waiti stops the core until the next interrupt. An interrupt that
        // lands between the checks below and waiti is seen one tick late.
        esp_hal::interrupt::wait_for_interrupt();

        let steps = KNOB_STEPS.load(Ordering::Relaxed);
        if steps != last_steps {
            println!("knob: turned {:+} (total {})", steps - last_steps, steps);
            last_steps = steps;
        }

        let ticks = TICKS.swap(0, Ordering::Relaxed);
        if ticks == 0 {
            continue;
        }

        let mut port = [0u8];
        if i2c.read(expander, &mut port).is_ok() {
            let port = port[0];
            if (port ^ last_port) & KNOB_SW != 0 {
                let pressed = port & KNOB_SW == 0;
                println!("knob: {}", if pressed { "pressed" } else { "released" });
            }
            last_port = port;

            // TP_INT is active low; once it goes high after a touch, read one
            // more time so the release is reported.
            let active = port & TP_INT == 0;
            if active || touching {
                touching = read_touch(&mut i2c);
            }
        }

        ticks_since_report += ticks;
        if ticks_since_report * SAMPLE_PERIOD_MS as u32 >= 30_000 {
            ticks_since_report = 0;
            print_memory();
        }
    }
}

/// Reads the CST826's first touch point and prints it. Returns whether a
/// finger is down.
fn read_touch(i2c: &mut I2c<'_, esp_hal::Blocking>) -> bool {
    let mut regs = [0u8; 5];
    if i2c.write_read(TOUCH, &[0x02], &mut regs).is_err() {
        return false;
    }
    let count = regs[0] & 0x0f;
    let event = regs[1] >> 6;
    let x = (u16::from(regs[1] & 0x0f) << 8) | u16::from(regs[2]);
    let y = (u16::from(regs[3] & 0x0f) << 8) | u16::from(regs[4]);
    let id = regs[3] >> 4;
    let kind = match event {
        0 => "down",
        1 => "up",
        2 => "move",
        _ => "?",
    };
    println!(
        "touch: {} points, #{} {} at ({}, {})",
        count, id, kind, x, y
    );
    count > 0 && event != 1
}

fn print_memory() {
    let internal = esp_alloc::HEAP.free_caps(esp_alloc::MemoryCapability::Internal.into());
    let external = esp_alloc::HEAP.free_caps(esp_alloc::MemoryCapability::External.into());
    println!(
        "memory: internal heap {} bytes free, PSRAM heap {} bytes free",
        internal, external
    );
}

#[handler]
fn on_tick() {
    critical_section::with(|cs| {
        if let Some(ticker) = TICKER.borrow_ref_mut(cs).as_mut() {
            ticker.clear_interrupt();
        }
    });
    TICKS.fetch_add(1, Ordering::Relaxed);
}

#[handler]
fn on_encoder() {
    critical_section::with(|cs| {
        if let Some((a, b)) = ENCODER.borrow_ref_mut(cs).as_mut() {
            if a.is_interrupt_set() {
                // On each edge of A, B equal to A means one way, B differing
                // means the other.
                let step = if a.is_high() == b.is_high() { -1 } else { 1 };
                KNOB_STEPS.fetch_add(step, Ordering::Relaxed);
                a.clear_interrupt();
            }
        }
    });
}

/// Red, green and blue bands with a white circle outline over them, drawn
/// pixel by pixel into an RGB565 frame.
fn draw_test_frame(frame: &mut [u8]) {
    const RED: u16 = 0b11111_000000_00000;
    const GREEN: u16 = 0b00000_111111_00000;
    const BLUE: u16 = 0b00000_000000_11111;
    const WHITE: u16 = 0xffff;

    let centre = (WIDTH as i32 - 1) / 2;
    let radius = 200i32;
    let (inner, outer) = ((radius - 2).pow(2), (radius + 2).pow(2));
    for y in 0..HEIGHT {
        let band = match y * 3 / HEIGHT {
            0 => RED,
            1 => GREEN,
            _ => BLUE,
        };
        for x in 0..WIDTH {
            let dx = x as i32 - centre;
            let dy = y as i32 - centre;
            let d = dx * dx + dy * dy;
            let colour = if d >= inner && d <= outer {
                WHITE
            } else {
                band
            };
            let i = (y * WIDTH + x) * 2;
            frame[i..i + 2].copy_from_slice(&colour.to_le_bytes());
        }
    }
}

/// The framebuffer as a ring of DMA descriptors: the last links back to the
/// first, so the DMA streams frame after frame without software.
struct FrameRing {
    descriptors: &'static mut [DmaDescriptor],
    frame: &'static mut [u8],
}

impl FrameRing {
    fn new(descriptors: &'static mut [DmaDescriptor], frame: &'static mut [u8]) -> Self {
        let n = descriptors.len();
        let base = descriptors.as_mut_ptr();
        let data = frame.as_mut_ptr();
        for (i, d) in descriptors.iter_mut().enumerate() {
            let offset = i * CHUNK;
            let len = CHUNK.min(frame.len() - offset);
            d.set_size(len);
            d.set_length(len);
            d.set_suc_eof(false);
            d.set_owner(Owner::Dma);
            d.buffer = unsafe { data.add(offset) };
            d.next = unsafe { base.add((i + 1) % n) };
        }
        Self { descriptors, frame }
    }
}

// SAFETY: the descriptors and the frame are 'static and stay owned by the
// ring, and so by the transfer, while the DMA reads them.
unsafe impl DmaTxBuffer for FrameRing {
    type View = FrameRing;
    type Final = FrameRing;

    fn prepare(&mut self) -> Preparation {
        // The frame was written through the data cache; the DMA reads PSRAM.
        unsafe { DmaAlignedMut::new_unchecked(&mut *self.frame) }.writeback();
        Preparation {
            start: self.descriptors.as_mut_ptr(),
            accesses_psram: true,
            burst_align: Some(BurstSize::Size64),
            // Descriptors are never handed back, so the owner bit is not a
            // signal here.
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
        // Software reset, then the panel vendor's register values. Only the
        // values are taken from Elecrow's ESPHome configuration.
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
    // Back to command bank 0: memory access order, 18-bit pixels.
    (0xFF, &[0x77, 0x01, 0x00, 0x00, 0x00]),
    (0x36, &[0x00]),
    (0x3A, &[0x60]),
];
