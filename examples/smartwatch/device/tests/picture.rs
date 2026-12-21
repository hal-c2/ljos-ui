//! The watch a device draws is the watch the desktop draws.
//!
//! `features/tooling/small-devices/smartwatch-0941.png` is the desktop's
//! picture of the face, which the scenarios hold the watch to as well,
//! made with
//!
//! ```text
//! TZ=UTC ljos render examples/smartwatch --entry Main.ljos --size 454x454 \
//!     --now 2026-11-18T09:41:00Z --out smartwatch-0941.png
//! ```
//!
//! which lets 1.5 s pass on a virtual clock before it takes it. Here the
//! device's build of the watch (no JS engine, `ljos_bare_ui`'s screen, the
//! baked glyphs) is run on the same clock for as long and drawn in bands,
//! as a panel draws, and the two are compared pixel by pixel in CIELAB:
//! RGB565 bands a gradient and the bake's coverage is 4 bits, so a pixel
//! may differ a little; few may differ much.

use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;

use critical_section as _;
use ljos_bare::{Band, LineDamage, Program};
use ljos_engine::Engine;
use ljos_example_smartwatch_device::{HEIGHT, WIDTH, load};
use ljos_runtime::{Time, VirtualClock};

/// 2026-11-18T09:41:00Z, the desktop picture's `--now`.
const WALL_CLOCK_MS: f64 = 1_794_994_860_000.0;
/// Where the virtual clock starts: any time but zero.
const T0_MS: u64 = 1_000;
/// How long `ljos render` lets pass before its picture.
const SETTLE_MS: u64 = 1_500;
/// A frame, as a 60 Hz panel would ask for one.
const FRAME_MS: u64 = 16;
/// Lines a band has: a device draws a few at a time.
const BAND_ROWS: u16 = 32;

/// A pixel differs much past this (CIE76): plainly another colour.
const MUCH: f64 = 10.0;
/// The share of pixels that may differ much.
const MAY_DIFFER: f64 = 0.03;

/// A 2.1" round panel's side, larger than the face.
const BOARD: u16 = 480;

struct Watch {
    clock: Arc<VirtualClock>,
    /// Milliseconds on `clock`.
    ms: u64,
    screen: ljos_bare_ui::Screen,
    width: u16,
    height: u16,
}

impl Watch {
    fn start() -> Self {
        Self::on(WIDTH, HEIGHT)
    }

    /// The watch on a panel `width` by `height`.
    fn on(width: u16, height: u16) -> Self {
        let clock = Arc::new(VirtualClock::new());
        clock.set(Time::from_millis(T0_MS));
        let engine = Engine::new();
        engine.set_clock(Rc::new(clock.clone()));
        engine.set_wall_clock_origin(Some(WALL_CLOCK_MS));
        // The desktop's picture is UTC's (`TZ=UTC`); left to the host's
        // zone the hour hand would be wherever this machine is.
        engine.set_utc_offset(Some(0));
        let screen =
            load(engine, Time::from_millis(T0_MS), width, height).expect("the watch loads");
        Self {
            clock,
            ms: T0_MS,
            screen,
            width,
            height,
        }
    }

    /// Lets `ms` pass, a frame at a time, as a host's loop does.
    fn run(&mut self, ms: u64) {
        let end = self.ms + ms;
        while self.ms < end {
            self.ms = (self.ms + FRAME_MS).min(end);
            let now = self.now();
            self.clock.set(now);
            self.screen.advance(now);
        }
    }

    fn now(&self) -> Time {
        Time::from_millis(self.ms)
    }

    /// The lines changed since the last frame.
    fn damage(&mut self) -> LineDamage {
        let mut damage = LineDamage::new();
        self.screen.damage(&mut damage);
        damage
    }

    /// The whole panel, drawn band by band.
    fn draw(&mut self) -> Vec<u16> {
        let width = usize::from(self.width);
        let mut pixels = vec![0u16; width * usize::from(self.height)];
        let mut top = 0;
        while top < self.height {
            let rows = BAND_ROWS.min(self.height - top);
            let start = usize::from(top) * width;
            let band = &mut pixels[start..start + usize::from(rows) * width];
            self.screen.draw(Band { top, rows }, self.width, band);
            top += rows;
        }
        assert_eq!(self.screen.drawn().refused, 0, "every band is drawn");
        pixels
    }
}

fn rgb(pixel: u16) -> [u8; 3] {
    // Each channel's high bits again in its low bits, as a panel shows
    // full white as white.
    let r = (pixel >> 11) & 0x1f;
    let g = (pixel >> 5) & 0x3f;
    let b = pixel & 0x1f;
    [
        ((r << 3) | (r >> 2)) as u8,
        ((g << 2) | (g >> 4)) as u8,
        ((b << 3) | (b >> 2)) as u8,
    ]
}

fn lab([r, g, b]: [u8; 3]) -> [f64; 3] {
    fn linear(c: u8) -> f64 {
        let c = f64::from(c) / 255.0;
        if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    }
    fn f(t: f64) -> f64 {
        if t > 216.0 / 24389.0 {
            t.cbrt()
        } else {
            (24389.0 / 27.0 * t + 16.0) / 116.0
        }
    }
    let (r, g, b) = (linear(r), linear(g), linear(b));
    // sRGB to XYZ, D65, over the white point.
    let x = (0.4124 * r + 0.3576 * g + 0.1805 * b) / 0.950_47;
    let y = 0.2126 * r + 0.7152 * g + 0.0722 * b;
    let z = (0.0193 * r + 0.1192 * g + 0.9505 * b) / 1.088_83;
    let (fx, fy, fz) = (f(x), f(y), f(z));
    [116.0 * fy - 16.0, 500.0 * (fx - fy), 200.0 * (fy - fz)]
}

fn delta_e(a: [u8; 3], b: [u8; 3]) -> f64 {
    let (a, b) = (lab(a), lab(b));
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}

fn read_png(path: &Path) -> Vec<[u8; 3]> {
    let file = std::fs::File::open(path).expect("the reference opens");
    let mut dec = png::Decoder::new(std::io::BufReader::new(file));
    dec.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = dec.read_info().expect("the reference is a PNG");
    let mut buf = vec![0; reader.output_buffer_size().expect("it fits")];
    let info = reader.next_frame(&mut buf).expect("the reference reads");
    assert_eq!(
        (info.width, info.height),
        (u32::from(WIDTH), u32::from(HEIGHT)),
        "the reference is the face at the panel's size"
    );
    let channels = info.color_type.samples();
    buf[..info.buffer_size()]
        .chunks(channels)
        .map(|c| match channels {
            1 | 2 => [c[0]; 3],
            _ => [c[0], c[1], c[2]],
        })
        .collect()
}

/// Writes the device's picture where `SMARTWATCH_DEVICE_PICTURE` names,
/// for a person to look at beside the desktop's.
fn keep(name: &str, pixels: &[u16]) {
    keep_sized(name, pixels, WIDTH, HEIGHT);
}

fn keep_sized(name: &str, pixels: &[u16], width: u16, height: u16) {
    let Some(dir) = std::env::var_os("SMARTWATCH_DEVICE_PICTURE") else {
        return;
    };
    let path = PathBuf::from(dir).join(name);
    let rgb: Vec<u8> = pixels.iter().flat_map(|&p| rgb(p)).collect();
    let file = std::fs::File::create(&path).expect("the picture is written");
    let mut enc = png::Encoder::new(
        std::io::BufWriter::new(file),
        u32::from(width),
        u32::from(height),
    );
    enc.set_color(png::ColorType::Rgb);
    enc.set_depth(png::BitDepth::Eight);
    enc.write_header()
        .and_then(|mut w| w.write_image_data(&rgb))
        .expect("the picture is written");
}

#[test]
fn the_face_is_the_desktops() {
    let mut watch = Watch::start();
    watch.run(SETTLE_MS);
    let _ = watch.damage();
    let device = watch.draw();
    keep("device-0941.png", &device);

    let reference = read_png(
        &Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../../features/tooling/small-devices/smartwatch-0941.png"),
    );
    let much = device
        .iter()
        .zip(&reference)
        .filter(|&(&d, &r)| delta_e(rgb(d), r) > MUCH)
        .count();
    let share = much as f64 / device.len() as f64;
    eprintln!(
        "{much} pixels ({:.2} %) differ by more than ΔE {MUCH}",
        share * 100.0
    );
    assert!(
        share <= MAY_DIFFER,
        "{much} pixels ({:.2} %) differ by more than ΔE {MUCH} from the desktop's face; \
         {:.0} % may",
        share * 100.0,
        MAY_DIFFER * 100.0
    );
}

#[test]
fn time_moves_the_hands_and_nothing_else_wakes_the_watch() {
    let mut watch = Watch::start();
    watch.run(SETTLE_MS);
    let _ = watch.damage();
    let before = watch.draw();

    // The face ticks: it asks to be woken, and not every frame.
    let wake = watch.screen.next_deadline().expect("a ticking face wakes");
    assert!(wake > watch.now(), "the next wake is ahead");

    watch.run(60_000);
    let damage = watch.damage();
    assert!(!damage.is_empty(), "a minute on, the hands have moved");
    let after = watch.draw();
    keep("device-0942.png", &after);
    assert_ne!(before, after, "a minute on, the face is another");
}

#[test]
fn a_larger_panel_shows_the_face_in_its_middle() {
    let mut own = Watch::start();
    own.run(SETTLE_MS);
    let _ = own.damage();
    let face = own.draw();

    let mut board = Watch::on(BOARD, BOARD);
    board.run(SETTLE_MS);
    let _ = board.damage();
    let panel = board.draw();
    keep_sized("device-0941-480.png", &panel, BOARD, BOARD);

    let margin = usize::from((BOARD - WIDTH) / 2);
    let side = usize::from(BOARD);
    let middle: Vec<u16> = panel
        .chunks_exact(side)
        .skip(margin)
        .take(usize::from(HEIGHT))
        .flat_map(|line| &line[margin..margin + usize::from(WIDTH)])
        .copied()
        .collect();
    assert!(
        middle == face,
        "the 480 panel's middle is the face as its own panel draws it"
    );
    // Around it the panel is one colour: nothing of the face spills over.
    let top_lines = &panel[..margin * side];
    assert!(
        top_lines.iter().all(|&p| p == panel[0]),
        "the margin above the face is one colour"
    );
}
