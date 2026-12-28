//! The loop: a turn when something is due, a sleep when nothing is.

use core::fmt;

use ljos_runtime::Time;
use thiserror::Error;

use crate::damage::LineDamage;
use crate::mailbox::{Mailbox, Message, Source};
use crate::seams::{Band, Buttons, Display, Input, Timer, Touch, Wait};

/// What the host runs: an engine with its scene and a renderer, as a
/// scene crate puts them together. The host calls it from one place, so
/// none of it needs to be `Send`.
pub trait Program {
    /// Input arrived, read at `now`.
    fn input(&mut self, now: Time, input: Input);

    /// A [`Message::App`] arrived.
    fn message(&mut self, now: Time, message: u32) {
        let _ = (now, message);
    }

    /// Runs what is due at `now`: timers, animations, deferred calls.
    fn advance(&mut self, now: Time);

    /// When [`advance`](Self::advance) must next run, or `None` when
    /// nothing is scheduled. A running animation names its next frame.
    fn next_deadline(&self) -> Option<Time>;

    /// Adds the lines that changed since the last frame to `damage`.
    fn damage(&mut self, damage: &mut LineDamage);

    /// Draws the lines of `band` into `pixels`: `band.rows` rows of
    /// `width` RGB565 pixels.
    fn draw(&mut self, band: Band, width: u16, pixels: &mut [u16]);
}

/// Why a host could not be made.
#[derive(Clone, Copy, Debug, Error, PartialEq, Eq)]
pub enum HostError {
    /// The band buffer cannot hold one line of the display.
    #[error("a band buffer of {pixels} pixels cannot hold a line of {width}")]
    BufferTooSmall { pixels: usize, width: u16 },
}

/// What one turn did.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Turn {
    /// Input was read and given to the program.
    pub input: bool,
    /// A [`Message::App`] was given to the program.
    pub message: bool,
    /// A deadline was due and the program advanced.
    pub advanced: bool,
    /// Lines were drawn and sent to the display.
    pub framed: bool,
}

/// What the loop has done since it started: how often it woke, and for
/// what. A wake that found nothing to do is how polling would show.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct HostStats {
    /// Times [`Wait::wait`] returned.
    pub wakes: u32,
    /// Wakes whose turn read input.
    pub input_wakes: u32,
    /// Wakes whose turn took a message, and no input.
    pub message_wakes: u32,
    /// Wakes whose turn ran a due deadline, and no input or message.
    pub timer_wakes: u32,
    /// Wakes whose turn found nothing to do.
    pub empty_wakes: u32,
    /// Turns that sent lines to the display.
    pub frames: u32,
    pub bands: u32,
    pub lines: u32,
}

/// The seams a host drives. Touch and buttons are optional: a board may
/// have either, both or neither.
pub struct Seams<'a> {
    pub display: &'a mut dyn Display,
    pub timer: &'a mut dyn Timer,
    pub wait: &'a mut dyn Wait,
    pub touch: Option<&'a mut dyn Touch>,
    pub buttons: Option<&'a mut dyn Buttons>,
}

impl fmt::Debug for Seams<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Seams")
            .field("display", &self.display.size())
            .field("touch", &self.touch.is_some())
            .field("buttons", &self.buttons.is_some())
            .finish_non_exhaustive()
    }
}

/// The loop: runs a turn when input, a message or a deadline is due,
/// sleeps in [`Wait::wait`] otherwise.
pub struct Host<'a, const N: usize> {
    seams: Seams<'a>,
    mailbox: &'a Mailbox<N>,
    buffer: &'a mut [u16],
    width: u16,
    height: u16,
    damage: LineDamage,
    stats: HostStats,
    /// The last [`Wait::wait`] returned and its turn has not run yet.
    woke: bool,
}

impl<const N: usize> fmt::Debug for Host<'_, N> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Host")
            .field("seams", &self.seams)
            .field("size", &(self.width, self.height))
            .field("band_rows", &self.band_rows())
            .field("stats", &self.stats)
            .finish_non_exhaustive()
    }
}

impl<'a, const N: usize> Host<'a, N> {
    /// A host over `seams`, taking messages from `mailbox` and drawing
    /// into `buffer`: as many whole lines as it holds make a band.
    ///
    /// # Errors
    ///
    /// [`HostError::BufferTooSmall`] when `buffer` holds less than a line.
    pub fn new(
        seams: Seams<'a>,
        mailbox: &'a Mailbox<N>,
        buffer: &'a mut [u16],
    ) -> Result<Self, HostError> {
        let (width, height) = seams.display.size();
        if width == 0 || buffer.len() < usize::from(width) {
            return Err(HostError::BufferTooSmall {
                pixels: buffer.len(),
                width,
            });
        }
        Ok(Self {
            seams,
            mailbox,
            buffer,
            width,
            height,
            damage: LineDamage::new(),
            stats: HostStats::default(),
            woke: false,
        })
    }

    /// Lines a band holds.
    pub fn band_rows(&self) -> u16 {
        u16::try_from(self.buffer.len() / usize::from(self.width)).unwrap_or(u16::MAX)
    }

    pub fn stats(&self) -> HostStats {
        self.stats
    }

    /// One turn: hands the program what the mailbox holds, advances it if
    /// a deadline is due, and draws and sends the lines it damaged.
    pub fn turn(&mut self, program: &mut dyn Program) -> Turn {
        let now = self.seams.timer.now();
        let mut turn = Turn::default();
        while let Some(message) = self.mailbox.pop() {
            match message {
                Message::Ready(Source::Touch) => {
                    if let Some(touch) = self.seams.touch.as_deref_mut() {
                        while let Some(event) = touch.read() {
                            program.input(now, Input::Touch(event));
                            turn.input = true;
                        }
                    }
                }
                Message::Ready(Source::Buttons) => {
                    if let Some(buttons) = self.seams.buttons.as_deref_mut() {
                        while let Some(event) = buttons.read() {
                            program.input(now, Input::Button(event));
                            turn.input = true;
                        }
                    }
                }
                Message::Input(input) => {
                    program.input(now, input);
                    turn.input = true;
                }
                Message::App(value) => {
                    program.message(now, value);
                    turn.message = true;
                }
            }
        }
        // After input: a handler may have queued work due at once.
        if program.next_deadline().is_some_and(|d| d <= now) {
            program.advance(now);
            turn.advanced = true;
        }
        program.damage(&mut self.damage);
        if !self.damage.is_empty() && self.frame(program) {
            turn.framed = true;
        }
        turn
    }

    /// Draws and sends the damaged bands, and says whether any reached the
    /// display: damage wholly below the panel sends none, and a frame that
    /// sent nothing is not one.
    fn frame(&mut self, program: &mut dyn Program) -> bool {
        let rows = self.band_rows();
        let width = usize::from(self.width);
        let mut sent = false;
        for band in self.damage.bands(self.height, rows) {
            let pixels = &mut self.buffer[..width * usize::from(band.rows)];
            program.draw(band, self.width, pixels);
            self.seams.display.flush(band, pixels);
            self.stats.bands += 1;
            self.stats.lines += u32::from(band.rows);
            sent = true;
        }
        if sent {
            self.seams.display.shown();
            self.stats.frames += 1;
        }
        self.damage.clear();
        sent
    }

    /// A turn, then, when nothing is due at once, one sleep until
    /// something is: the alarm is armed for the program's next deadline
    /// and [`Wait::wait`] returns on it, on input or on a message.
    pub fn step(&mut self, program: &mut dyn Program) {
        self.counted_turn(program);
        self.sleep(program);
    }

    /// Steps until `keep` says no. It is asked between the turn and the
    /// sleep, with what the loop has done so far, so a loop that ends does
    /// not first wait for something that never comes.
    pub fn run_while(
        &mut self,
        program: &mut dyn Program,
        mut keep: impl FnMut(&HostStats) -> bool,
    ) {
        loop {
            self.counted_turn(program);
            if !keep(&self.stats) {
                return;
            }
            self.sleep(program);
        }
    }

    /// A turn, and what the wake before it was for.
    fn counted_turn(&mut self, program: &mut dyn Program) {
        let turn = self.turn(program);
        if core::mem::take(&mut self.woke) {
            let s = &mut self.stats;
            match turn {
                t if t.input => s.input_wakes += 1,
                t if t.message => s.message_wakes += 1,
                t if t.advanced => s.timer_wakes += 1,
                // A turn draws what is damaged before the loop sleeps, so
                // a wake with no input, message or deadline had no cause.
                _ => s.empty_wakes += 1,
            }
        }
    }

    /// One sleep until something is due, or none when it is already.
    fn sleep(&mut self, program: &mut dyn Program) {
        let next = program.next_deadline();
        let now = self.seams.timer.now();
        if next.is_some_and(|d| d <= now) || !self.mailbox.is_empty() {
            // More is due already: no sleep, so no wake to count.
            return;
        }
        self.seams.timer.wake_at(next);
        let Seams { timer, wait, .. } = &mut self.seams;
        let timer: &dyn Timer = &**timer;
        let mailbox = self.mailbox;
        wait.wait(&|| !mailbox.is_empty() || next.is_some_and(|d| timer.now() >= d));
        self.stats.wakes += 1;
        self.woke = true;
    }

    /// Steps for ever: the program's whole life on a device.
    pub fn run(&mut self, program: &mut dyn Program) -> ! {
        loop {
            self.step(program);
        }
    }
}
