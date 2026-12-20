//! The program the example runs: what it draws, and when it draws again.
//!
//! `main` knows only [`load`] and what it returns, so another program (an
//! engine with its scene and a renderer) takes this one's place by
//! replacing this module, and the panel takes the size it names.
//!
//! This one fills the panel with four bands, red, green, blue and white
//! from the top, and moves a black mark down the left edge a step each
//! second, on the host's timer: a picture taken at each frame shows time
//! passing, and between frames there is nothing to do.

use core::time::Duration;

use ljos_bare::{Band, Input, LineDamage, Program};
use ljos_runtime::Time;

/// A program and the panel it draws for.
pub struct Loaded<P> {
    pub program: P,
    pub width: u16,
    pub height: u16,
    /// What the panel shows, for the boot log's panel line.
    pub shows: &'static str,
}

/// The program, started at `start` on the host's clock. What it allocates
/// it allocates here or as it runs, on the global (counting) allocator.
pub fn load(start: Time) -> Loaded<impl Program> {
    Loaded {
        program: Stripes {
            start,
            tick: 0,
            drawn: None,
        },
        width: WIDTH,
        height: HEIGHT,
        shows: "4 bands",
    }
}

const WIDTH: u16 = 480;
const HEIGHT: u16 = 480;
/// Red, green, blue, white, top to bottom, in RGB565.
const BANDS: [u16; 4] = [0xF800, 0x07E0, 0x001F, 0xFFFF];

/// How often the mark moves.
const TICK: Duration = Duration::from_secs(1);
const MARK: u16 = 0x0000;
/// The mark is a square this many pixels a side, this far from the left
/// edge: clear of the middle column, where `esp32:qemu` reads each band.
const MARK_SIZE: u16 = 40;
const MARK_LEFT: u16 = 20;
/// Places down the left edge the mark steps through before it starts at
/// the top again.
const MARK_STEPS: u16 = 8;

struct Stripes {
    start: Time,
    /// Whole ticks since `start`, as of the last advance.
    tick: u32,
    /// The tick the panel shows, once it shows any.
    drawn: Option<u32>,
}

/// The mark's first line at `tick`.
fn mark_top(tick: u32) -> u16 {
    let step = HEIGHT / MARK_STEPS;
    // The remainder is below MARK_STEPS, so it fits.
    (tick % u32::from(MARK_STEPS)) as u16 * step + (step - MARK_SIZE) / 2
}

impl Program for Stripes {
    fn input(&mut self, _now: Time, _input: Input) {}

    fn advance(&mut self, now: Time) {
        let ticks = now.saturating_since(self.start).as_nanos() / TICK.as_nanos();
        self.tick = u32::try_from(ticks).unwrap_or(u32::MAX);
    }

    fn next_deadline(&self) -> Option<Time> {
        Some(self.start + TICK * self.tick.saturating_add(1))
    }

    fn damage(&mut self, damage: &mut LineDamage) {
        match self.drawn {
            None => damage.add_all(HEIGHT),
            Some(drawn) if drawn != self.tick => {
                damage.add(mark_top(drawn), MARK_SIZE);
                damage.add(mark_top(self.tick), MARK_SIZE);
            }
            Some(_) => return,
        }
        self.drawn = Some(self.tick);
    }

    fn draw(&mut self, band: Band, width: u16, pixels: &mut [u16]) {
        let stripe_rows = HEIGHT / BANDS.len() as u16;
        let mark = mark_top(self.tick)..mark_top(self.tick) + MARK_SIZE;
        let left = usize::from(MARK_LEFT);
        for (row, line) in pixels.chunks_exact_mut(usize::from(width)).enumerate() {
            let y = band.top + row as u16;
            line.fill(BANDS[usize::from(y / stripe_rows)]);
            if mark.contains(&y) {
                line[left..left + usize::from(MARK_SIZE)].fill(MARK);
            }
        }
    }
}
