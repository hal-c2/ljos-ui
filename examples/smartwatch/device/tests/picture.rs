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
//! may differ a little. An edge may also fall a pixel over, so a pixel
//! counts as drawn when the other picture has its colour within a pixel
//! of it, both ways: what the desktop draws and the device misses, and
//! what the device draws that the desktop does not. Few of the face's own
//! pixels may be either, so a hand or a label that goes missing, moves or
//! changes colour fails, however small it is beside the panel.

use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use critical_section as _;
use ljos_bare::{Band, LineDamage, Program};
use ljos_engine::Engine;
use ljos_example_smartwatch_device::{HEIGHT, WIDTH, load};
use ljos_runtime::{MAX_TIMER_SLACK, Time, VirtualClock};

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
/// The share of the face's pixels (those not the background's colour in
/// the desktop's picture) that may have no match within a pixel in the
/// other picture. Held to the face and not the panel: the panel is mostly
/// background, which would hide a thin hand. The device's picture
/// misses 1.99 % of them today (195 pixels missed and 118 added, of
/// 15,758), and without its second hand 7.51 %:
/// the device draws the same pixels every run, so the bound sits close
/// over the first.
const MAY_MISS: f64 = 0.025;
/// At 09:41:01 the second hand is 6° past 12 and this long from the
/// middle, as the desktop's picture shows it.
const SECOND_HAND: (f64, f64) = (6.0, 200.0);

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

fn delta_e(a: [f64; 3], b: [f64; 3]) -> f64 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}

/// How far the device's picture is from the desktop's.
#[derive(Debug)]
struct Difference {
    /// The desktop's pixels not the background's colour: the face.
    face: usize,
    /// The desktop's pixels with no pixel of their colour within a pixel
    /// in the device's picture.
    missed: usize,
    /// The device's pixels with no pixel of their colour within a pixel in
    /// the desktop's.
    added: usize,
}

impl Difference {
    fn of(device: &[u16], reference: &[[u8; 3]]) -> Self {
        let device: Vec<[f64; 3]> = device.iter().map(|&p| lab(rgb(p))).collect();
        let reference: Vec<[f64; 3]> = reference.iter().map(|&p| lab(p)).collect();
        // The corner is outside the round face: the background.
        let background = reference[0];
        Self {
            face: reference
                .iter()
                .filter(|&&p| delta_e(p, background) > MUCH)
                .count(),
            missed: unmatched(&reference, &device),
            added: unmatched(&device, &reference),
        }
    }

    fn share(&self) -> f64 {
        (self.missed + self.added) as f64 / self.face as f64
    }
}

/// `a`'s pixels with no pixel of their colour within a pixel in `b`.
fn unmatched(a: &[[f64; 3]], b: &[[f64; 3]]) -> usize {
    let (w, h) = (usize::from(WIDTH), usize::from(HEIGHT));
    (0..h)
        .flat_map(|y| (0..w).map(move |x| (x, y)))
        .filter(|&(x, y)| {
            let near = (y.saturating_sub(1)..=(y + 1).min(h - 1)).flat_map(|ny| {
                (x.saturating_sub(1)..=(x + 1).min(w - 1)).map(move |nx| ny * w + nx)
            });
            let mut near = near;
            near.all(|n| delta_e(a[y * w + x], b[n]) > MUCH)
        })
        .count()
}

fn reference() -> Vec<[u8; 3]> {
    read_png(
        &Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../../features/tooling/small-devices/smartwatch-0941.png"),
    )
}

/// The device's face at 09:41, as `ljos render` takes the desktop's.
fn face_at_0941() -> Vec<u16> {
    let mut watch = Watch::start();
    watch.run(SETTLE_MS);
    let _ = watch.damage();
    watch.draw()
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
    let device = face_at_0941();
    keep("device-0941.png", &device);
    let d = Difference::of(&device, &reference());
    eprintln!("{d:?}: {:.2} % of the face", d.share() * 100.0);
    assert!(
        d.share() <= MAY_MISS,
        "{d:?}: {:.2} % of the face's pixels differ by more than ΔE {MUCH} from the \
         desktop's within a pixel; {:.1} % may",
        d.share() * 100.0,
        MAY_MISS * 100.0
    );
}

/// The comparison is fine enough to see the thinnest hand go: the device's
/// face with its second hand painted over is not the desktop's.
#[test]
fn a_face_missing_its_second_hand_is_not_the_desktops() {
    let mut device = face_at_0941();
    let (w, h) = (usize::from(WIDTH), usize::from(HEIGHT));
    let middle = (w as f64 / 2.0, h as f64 / 2.0);
    let (angle, length) = SECOND_HAND;
    let (sin, cos) = angle.to_radians().sin_cos();
    let tip = (middle.0 + length * sin, middle.1 - length * cos);
    let background = device[0];
    let mut painted = 0;
    for y in 0..h {
        for x in 0..w {
            let p = (x as f64 + 0.5, y as f64 + 0.5);
            if near_segment(p, middle, tip) <= 2.5 && device[y * w + x] != background {
                device[y * w + x] = background;
                painted += 1;
            }
        }
    }
    keep("device-0941-no-second-hand.png", &device);
    // Fewer pixels than the panel's 3 %, which a share of the whole panel
    // let through.
    assert!(
        (100..usize::from(WIDTH) * usize::from(HEIGHT) * 3 / 100).contains(&painted),
        "the hand covered {painted} pixels"
    );
    let d = Difference::of(&device, &reference());
    assert!(
        d.share() > MAY_MISS,
        "{d:?}: the face without its second hand passes as the desktop's"
    );
}

/// How far `p` is from the segment `a`–`b`.
fn near_segment(p: (f64, f64), a: (f64, f64), b: (f64, f64)) -> f64 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let t = (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
    ((p.0 - a.0 - t * dx).powi(2) + (p.1 - a.1 - t * dy).powi(2)).sqrt()
}

#[test]
fn time_moves_the_hands_and_nothing_else_wakes_the_watch() {
    let mut watch = Watch::start();
    watch.run(SETTLE_MS);
    let _ = watch.damage();
    let before = watch.draw();

    // The face ticks: each second the hand swings and the heart thumps,
    // for under half of it, and then the face asks for no frame until the
    // next tick. A face that drew or woke every frame never gets there.
    let mut rest = None;
    for _ in 0..1000 / FRAME_MS {
        let wake = watch.screen.next_deadline().expect("a ticking face wakes");
        let ahead = wake.saturating_since(watch.now());
        if ahead > Duration::from_millis(2 * FRAME_MS) {
            rest = Some((wake, ahead));
            break;
        }
        watch.run(FRAME_MS);
    }
    let (wake, ahead) = rest.expect("within a second the face stops asking for frames");
    assert!(
        ahead <= Duration::from_secs(1),
        "the face sleeps {ahead:?}, past the second's tick"
    );
    let _ = watch.damage();
    // Every frame up to the tick changes nothing and moves the wake no
    // nearer. The wake is the tick's latest, its slack past the tick itself
    // so wakes can be shared; a frame inside the slack may run it.
    let short = u64::try_from((ahead - MAX_TIMER_SLACK).as_millis()).expect("under a second") - 1;
    watch.run(short);
    assert!(
        watch.damage().is_empty(),
        "the frames before the tick drew nothing"
    );
    assert_eq!(
        watch.screen.next_deadline(),
        Some(wake),
        "the frames before the tick left the wake where it was"
    );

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
