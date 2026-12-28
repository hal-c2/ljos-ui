//! What the smartwatch costs a machine with a screen and no window system:
//! the time of its first frame, of drawing every line, and of a frame with a
//! little changed, the memory it has to itself, and the processor's time
//! over an idle stretch.
//!
//! ```sh
//! cargo run --profile small --manifest-path examples/smartwatch/panel/Cargo.toml \
//!     --example measure -- [idle seconds, 60] [width height, 454 454]
//! ```
//!
//! It is the program of `src/main.rs` with memory in the place of a screen
//! and no input devices, so it runs on any machine and takes nobody's
//! display. A real screen adds the write to its memory, which is the
//! display's and not the process's.

use std::error::Error;
use std::time::{Duration, Instant};

use ljos_bare::{Band, Display, Input, LineDamage, Message, Program};
use ljos_bare_ui::Screen;
use ljos_engine::Engine;
use ljos_example_smartwatch_device::{HEIGHT, WIDTH, load};
use ljos_panel::{MAILBOX, Panel};
use ljos_runtime::Time;

/// What the watch waits before it sleeps when it is left alone, and a few
/// seconds for the face to change.
const FALLS_ASLEEP: Duration = Duration::from_secs(20);

/// Lines drawn at a time, as `ljos_panel` draws them.
const BAND_ROWS: u16 = 32;

/// Whole frames timed; the middle one is told.
const WHOLE: usize = 51;

/// A screen that is memory of 16 bits a pixel.
#[derive(Debug)]
struct Memory {
    width: u16,
    height: u16,
    pixels: Vec<u16>,
}

impl Display for Memory {
    fn size(&self) -> (u16, u16) {
        (self.width, self.height)
    }

    fn flush(&mut self, band: Band, pixels: &[u16]) {
        let start = usize::from(band.top) * usize::from(self.width);
        self.pixels[start..start + pixels.len()].copy_from_slice(pixels);
    }
}

/// What one frame took.
#[derive(Clone, Copy, Default)]
struct Frame {
    /// Lines drawn.
    lines: u32,
    /// Finding out what changed, with all the scene is made ready of.
    prepared: Duration,
    /// Drawing the lines.
    drawn: Duration,
}

/// The watch, and what each of its frames took.
struct Timed {
    watch: Screen,
    frames: Vec<Frame>,
}

impl Program for Timed {
    fn input(&mut self, now: Time, input: Input) {
        self.watch.input(now, input);
    }

    fn message(&mut self, now: Time, message: u32) {
        self.watch.message(now, message);
    }

    fn advance(&mut self, now: Time) {
        self.watch.advance(now);
    }

    fn next_deadline(&self) -> Option<Time> {
        self.watch.next_deadline()
    }

    fn damage(&mut self, damage: &mut LineDamage) {
        let start = Instant::now();
        self.watch.damage(damage);
        self.frames.push(Frame {
            prepared: start.elapsed(),
            ..Frame::default()
        });
    }

    fn draw(&mut self, band: Band, width: u16, pixels: &mut [u16]) {
        let start = Instant::now();
        self.watch.draw(band, width, pixels);
        let frame = self.frames.last_mut().expect("drawn after its damage");
        frame.lines += u32::from(band.rows);
        frame.drawn += start.elapsed();
    }
}

fn middle(mut times: Vec<Duration>) -> Duration {
    times.sort();
    times.get(times.len() / 2).copied().unwrap_or_default()
}

/// The kilobytes of `/proc/self/smaps_rollup`'s lines that start so.
fn kilobytes(rollup: &str, names: &[&str]) -> u64 {
    let lines = rollup.lines().filter_map(|line| {
        let (name, rest) = line.split_once(':')?;
        let amount = rest.trim().strip_suffix("kB")?.trim().parse::<u64>().ok()?;
        names.contains(&name).then_some(amount)
    });
    lines.sum()
}

/// What the processor has given this thread, the program's only one that
/// does anything.
fn processor() -> Result<Duration, Box<dyn Error>> {
    let told = std::fs::read_to_string("/proc/thread-self/schedstat")?;
    let ran = told.split_whitespace().next().ok_or("an empty schedstat")?;
    Ok(Duration::from_nanos(ran.parse()?))
}

/// Ends a wait `after` from now, so that a loop which nothing else wakes
/// is asked whether to go on.
fn wake(after: Duration) {
    std::thread::spawn(move || {
        std::thread::sleep(after);
        // A full mailbox wakes it as well.
        let _ = MAILBOX.send(Message::App(0));
    });
}

fn main() -> Result<(), Box<dyn Error>> {
    let began = Instant::now();
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    let number = |at: usize, or: u16| args.get(at).map_or(Ok(or), |a| a.parse::<u16>());
    let idle = Duration::from_secs(number(0, 60)?.into());
    let (width, height) = (number(1, WIDTH)?, number(2, HEIGHT)?);
    let pixels = vec![0; usize::from(width) * usize::from(height)];
    let screen_kb = pixels.len() * 2 / 1024;
    let mut panel = Panel::over(Box::new(Memory {
        width,
        height,
        pixels,
    }))?;

    let engine = Engine::new();
    engine.set_clock(panel.clock());
    let mut timed = Timed {
        watch: load(engine, panel.now(), width, height)?,
        frames: Vec::new(),
    };
    println!("loaded after         {:>9.2?}", began.elapsed());
    panel.run_while(&mut timed, |stats| stats.frames == 0);
    println!("first frame after    {:>9.2?}", began.elapsed());

    let mut band = vec![0; usize::from(width) * usize::from(BAND_ROWS)];
    let whole = (0..WHOLE).map(|_| {
        let start = Instant::now();
        let mut top = 0;
        while top < height {
            let rows = BAND_ROWS.min(height - top);
            let lines = &mut band[..usize::from(width) * usize::from(rows)];
            timed.watch.draw(Band { top, rows }, width, lines);
            top += rows;
        }
        start.elapsed()
    });
    let whole = middle(whole.collect());
    println!("drawing it whole     {whole:>9.2?}   {height} lines, once it is prepared");

    // Awake, the second hand moves.
    timed.frames.clear();
    let until = Instant::now() + FALLS_ASLEEP;
    wake(FALLS_ASLEEP);
    panel.run_while(&mut timed, |_| Instant::now() < until);
    let mut damaged = timed.frames.clone();
    damaged.retain(|f| f.lines > 0 && f.lines < height.into());
    println!(
        "a damaged frame      {:>9.2?}   {} lines a frame, {} frames",
        middle(damaged.iter().map(|f| f.prepared + f.drawn).collect()),
        damaged.iter().map(|f| f.lines).sum::<u32>() / (damaged.len() as u32).max(1),
        damaged.len()
    );
    println!(
        "of it, drawing       {:>9.2?}",
        middle(damaged.iter().map(|f| f.drawn).collect())
    );

    let rollup = std::fs::read_to_string("/proc/self/smaps_rollup")?;
    println!(
        "private memory       {:>6} kB   of which its screen is {screen_kb}; {} kB written to",
        kilobytes(&rollup, &["Private_Clean", "Private_Dirty"]),
        kilobytes(&rollup, &["Private_Dirty"]),
    );

    // Asleep, a minute changes the face once.
    timed.frames.clear();
    let (until, before) = (Instant::now() + idle, processor()?);
    wake(idle);
    let stats = panel.run_while(&mut timed, |_| Instant::now() < until);
    let ran = processor()?.saturating_sub(before);
    println!(
        "idle for {idle:.0?}        {ran:>9.2?}   {} wakes for the program's timers, {} for nothing, {} frames",
        stats.timer_wakes, stats.empty_wakes, stats.frames
    );
    if timed.watch.drawn().refused != 0 {
        return Err("a band was not drawn".into());
    }
    Ok(())
}
