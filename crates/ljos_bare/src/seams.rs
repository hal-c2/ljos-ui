//! What a board gives the host: a display, input, a timer and a way to
//! sleep. Each is a trait the host calls through `dyn`, so a program links
//! one copy of the loop whatever board it runs on.

use ljos_runtime::Time;

/// Whole lines of the display, `rows` of them from `top`: what a frame
/// sends to the display in one go.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Band {
    pub top: u16,
    pub rows: u16,
}

impl Band {
    /// The line after the band's last.
    pub fn end(self) -> u16 {
        self.top.saturating_add(self.rows)
    }
}

/// A screen that takes RGB565 pixels a band of lines at a time.
///
/// The pixels are drawn into a buffer the caller owns (a static in the
/// chip's fastest RAM, say), so the host never holds a whole frame: a
/// 480 by 480 panel is 450 KiB of RGB565, more than a small device's heap.
pub trait Display {
    /// Width and height in pixels.
    fn size(&self) -> (u16, u16);

    /// Shows `pixels` on the lines `band` covers: `band.rows` rows of
    /// the display's width each, top to bottom, in the panel's native
    /// RGB565 order. Returns once the buffer may be drawn into again; a
    /// display that sends by DMA waits for the transfer here.
    fn flush(&mut self, band: Band, pixels: &[u16]);
}

/// Where a touch is in its life.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Phase {
    Down,
    Move,
    Up,
}

/// One reading of a touch panel, in display pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct TouchEvent {
    pub phase: Phase,
    pub x: u16,
    pub y: u16,
}

/// A touch panel's readings, read when its interrupt said it had some.
pub trait Touch {
    /// The next reading, or `None` once there are no more.
    fn read(&mut self) -> Option<TouchEvent>;
}

/// Buttons and a rotary encoder. Buttons are numbered by the board's
/// adapter, which knows what each one is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ButtonEvent {
    Press(u8),
    Release(u8),
    /// An encoder turned this many detents; clockwise is positive.
    Turn(i16),
}

/// Buttons or an encoder, read when their interrupt said there is news.
pub trait Buttons {
    /// The next event, or `None` once there are no more.
    fn read(&mut self) -> Option<ButtonEvent>;
}

/// Input as a program sees it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Input {
    Touch(TouchEvent),
    Button(ButtonEvent),
}

/// A monotonic clock with an alarm.
pub trait Timer {
    /// Time since the device started.
    fn now(&self) -> Time;

    /// Arms the alarm for `at`, replacing what was armed; `None` disarms
    /// it. The alarm's interrupt only has to end a [`Wait::wait`]: the
    /// host reads the clock again when it wakes.
    fn wake_at(&mut self, at: Option<Time>);
}

/// Sleeping until there is something to do.
pub trait Wait {
    /// Returns once `ready` is true. In between the core sleeps, waking
    /// for interrupts (an armed alarm, input, a message) and asking
    /// `ready` again after each.
    ///
    /// `ready` must be asked with interrupts masked and the core put to
    /// sleep in the same step (RISC-V's `wfi` and Xtensa's `waiti` both
    /// wake on an interrupt that is pending though masked): an interrupt
    /// that lands between the question and the sleep must still end the
    /// sleep, or the device sleeps through it.
    ///
    /// A message from another core is no interrupt on this one: the board
    /// gives the mailbox a waker that raises one
    /// ([`Mailbox::set_waker`](crate::Mailbox::set_waker)).
    fn wait(&mut self, ready: &dyn Fn() -> bool);
}
