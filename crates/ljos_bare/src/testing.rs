//! Every seam on one fake clock, for tests and the memory gate.
//!
//! A [`Bench`] is a stretch of time with input scripted at set moments.
//! Its [`FakeWait`] does what a sleeping core does, without the sleep: it
//! moves the clock to whichever comes first of the alarm the loop armed
//! and the next scripted input, delivers the input as an interrupt would
//! (into the device's queue, and [`Mailbox::ready`]), and logs the wake
//! with its cause. Nothing else moves the clock, so a loop that polled
//! would show as wakes with no cause, and the log says when each wake was.

use alloc::collections::VecDeque;
use alloc::rc::Rc;
use alloc::vec;
use alloc::vec::Vec;
use core::cell::RefCell;

use ljos_runtime::{Clock, Time, VirtualClock};

use crate::mailbox::{Mailbox, Source};
use crate::seams::{
    Band, ButtonEvent, Buttons, Display, Input, Phase, Timer, Touch, TouchEvent, Wait,
};

/// Why the fake core woke.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cause {
    /// The alarm the loop armed.
    Alarm,
    /// Scripted input arrived.
    Input,
    /// The stretch ended with nothing armed before it.
    End,
}

/// One wake of the fake core.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Wake {
    pub at: Time,
    pub cause: Cause,
}

#[derive(Debug)]
struct World {
    clock: VirtualClock,
    end: Time,
    done: bool,
    armed: Option<Time>,
    /// Every time the loop armed the alarm for, in order.
    armings: Vec<Option<Time>>,
    script: VecDeque<(Time, Input)>,
    touch: VecDeque<TouchEvent>,
    buttons: VecDeque<ButtonEvent>,
    wakes: Vec<Wake>,
    width: u16,
    height: u16,
    /// The panel's pixels, when the bench keeps them.
    frame: Option<Vec<u16>>,
    flushed: Vec<Band>,
}

/// A stretch of fake time and the seams that live in it.
#[derive(Clone, Debug)]
pub struct Bench {
    world: Rc<RefCell<World>>,
}

impl Bench {
    /// A `width` by `height` display, the clock at zero, and the stretch
    /// ending at `end`.
    pub fn new(width: u16, height: u16, end: Time) -> Self {
        Self {
            world: Rc::new(RefCell::new(World {
                clock: VirtualClock::new(),
                end,
                done: false,
                armed: None,
                armings: Vec::new(),
                script: VecDeque::new(),
                touch: VecDeque::new(),
                buttons: VecDeque::new(),
                wakes: Vec::new(),
                width,
                height,
                frame: None,
                flushed: Vec::new(),
            })),
        }
    }

    /// Keeps what the display was sent, so a test can read pixels back.
    /// Off by default: a 480 by 480 panel's frame would be most of what
    /// the memory gate measures.
    #[must_use]
    pub fn keeping_pixels(self) -> Self {
        {
            let mut w = self.world.borrow_mut();
            let len = usize::from(w.width) * usize::from(w.height);
            w.frame = Some(vec![0; len]);
        }
        self
    }

    /// The clock every seam reads, to give an engine too.
    pub fn clock(&self) -> VirtualClock {
        self.world.borrow().clock.clone()
    }

    pub fn now(&self) -> Time {
        self.world.borrow().clock.now()
    }

    pub fn timer(&self) -> FakeTimer {
        FakeTimer {
            world: self.world.clone(),
        }
    }

    pub fn wait<'a, const N: usize>(&self, mailbox: &'a Mailbox<N>) -> FakeWait<'a, N> {
        FakeWait {
            world: self.world.clone(),
            mailbox,
            refused: [false; 2],
        }
    }

    pub fn touch(&self) -> FakeTouch {
        FakeTouch {
            world: self.world.clone(),
        }
    }

    pub fn buttons(&self) -> FakeButtons {
        FakeButtons {
            world: self.world.clone(),
        }
    }

    pub fn display(&self) -> FakeDisplay {
        FakeDisplay {
            world: self.world.clone(),
        }
    }

    /// Scripts `input` to arrive at `at`.
    pub fn input_at(&self, at: Time, input: Input) {
        let mut w = self.world.borrow_mut();
        let i = w.script.partition_point(|(t, _)| *t <= at);
        w.script.insert(i, (at, input));
    }

    /// Scripts a tap: down at `at`, up `held` later.
    pub fn tap_at(&self, at: Time, held: core::time::Duration, x: u16, y: u16) {
        let touch = |phase| Input::Touch(TouchEvent { phase, x, y });
        self.input_at(at, touch(Phase::Down));
        self.input_at(at.saturating_add(held), touch(Phase::Up));
    }

    /// Scripts a press of button `id` at `at`, released `held` later.
    pub fn press_at(&self, at: Time, held: core::time::Duration, id: u8) {
        self.input_at(at, Input::Button(ButtonEvent::Press(id)));
        self.input_at(
            at.saturating_add(held),
            Input::Button(ButtonEvent::Release(id)),
        );
    }

    /// Whether the stretch has ended.
    pub fn done(&self) -> bool {
        self.world.borrow().done
    }

    /// Every wake so far, in order.
    pub fn wakes(&self) -> Vec<Wake> {
        self.world.borrow().wakes.clone()
    }

    /// Every time the loop armed the alarm for (`None`: disarmed).
    pub fn armings(&self) -> Vec<Option<Time>> {
        self.world.borrow().armings.clone()
    }

    /// The bands sent to the display since the last call.
    pub fn take_flushed(&self) -> Vec<Band> {
        core::mem::take(&mut self.world.borrow_mut().flushed)
    }

    /// The pixel at `x`, `y` as last sent; `None` unless the bench keeps
    /// pixels.
    pub fn pixel(&self, x: u16, y: u16) -> Option<u16> {
        let w = self.world.borrow();
        let i = usize::from(y) * usize::from(w.width) + usize::from(x);
        w.frame.as_ref()?.get(i).copied()
    }
}

/// The fake clock and alarm.
#[derive(Debug)]
pub struct FakeTimer {
    world: Rc<RefCell<World>>,
}

impl Timer for FakeTimer {
    fn now(&self) -> Time {
        self.world.borrow().clock.now()
    }

    fn wake_at(&mut self, at: Option<Time>) {
        let mut w = self.world.borrow_mut();
        w.armed = at;
        w.armings.push(at);
    }
}

/// The fake core's sleep: moves the clock to the next thing that would
/// wake it.
#[derive(Debug)]
pub struct FakeWait<'m, const N: usize> {
    world: Rc<RefCell<World>>,
    mailbox: &'m Mailbox<N>,
    /// Sources whose news the full mailbox refused, touch's then the
    /// buttons'.
    refused: [bool; 2],
}

const SOURCES: [Source; 2] = [Source::Touch, Source::Buttons];

impl<const N: usize> FakeWait<'_, N> {
    /// Says the source has input to read, and remembers a refusal: a
    /// device's data-ready line stays raised until its reading is taken,
    /// so news a full mailbox refused is late, never lost.
    fn tell(&mut self, source: usize) {
        self.refused[source] = self.mailbox.ready(SOURCES[source]).is_err();
    }
}

impl<const N: usize> Wait for FakeWait<'_, N> {
    fn wait(&mut self, ready: &dyn Fn() -> bool) {
        // A line still raised fires again as the core goes to sleep, once
        // the loop has taken what the mailbox held.
        for source in 0..SOURCES.len() {
            if self.refused[source] {
                self.tell(source);
            }
        }
        while !ready() {
            let mut w = self.world.borrow_mut();
            if w.done {
                return;
            }
            let now = w.clock.now();
            let input = w.script.front().map(|(t, _)| (*t).max(now));
            let alarm = w.armed.map(|t| t.max(now));
            let (at, cause) = match (alarm, input) {
                (Some(a), Some(i)) if a < i => (a, Cause::Alarm),
                (_, Some(i)) => (i, Cause::Input),
                (Some(a), None) => (a, Cause::Alarm),
                (None, None) => (w.end, Cause::End),
            };
            if at > w.end || cause == Cause::End {
                let end = w.end;
                w.clock.set(end);
                w.done = true;
                w.wakes.push(Wake {
                    at: end,
                    cause: Cause::End,
                });
                return;
            }
            w.clock.set(at);
            w.wakes.push(Wake { at, cause });
            if cause == Cause::Input {
                // What an interrupt handler does: the device queues the
                // reading, the handler says the device has some.
                let mut sources = (false, false);
                while w.script.front().is_some_and(|(t, _)| *t <= at) {
                    let Some((_, input)) = w.script.pop_front() else {
                        break;
                    };
                    match input {
                        Input::Touch(e) => {
                            w.touch.push_back(e);
                            sources.0 = true;
                        }
                        Input::Button(e) => {
                            w.buttons.push_back(e);
                            sources.1 = true;
                        }
                    }
                }
                drop(w);
                // The reading stays queued on the device whether or not
                // the mailbox takes the news.
                if sources.0 {
                    self.tell(0);
                }
                if sources.1 {
                    self.tell(1);
                }
            }
        }
    }
}

/// The fake touch panel's queue of readings.
#[derive(Debug)]
pub struct FakeTouch {
    world: Rc<RefCell<World>>,
}

impl Touch for FakeTouch {
    fn read(&mut self) -> Option<TouchEvent> {
        self.world.borrow_mut().touch.pop_front()
    }
}

/// The fake buttons' queue of events.
#[derive(Debug)]
pub struct FakeButtons {
    world: Rc<RefCell<World>>,
}

impl Buttons for FakeButtons {
    fn read(&mut self) -> Option<ButtonEvent> {
        self.world.borrow_mut().buttons.pop_front()
    }
}

/// The fake panel: records each band it is sent, and its pixels when the
/// bench keeps them.
#[derive(Debug)]
pub struct FakeDisplay {
    world: Rc<RefCell<World>>,
}

impl Display for FakeDisplay {
    fn size(&self) -> (u16, u16) {
        let w = self.world.borrow();
        (w.width, w.height)
    }

    fn flush(&mut self, band: Band, pixels: &[u16]) {
        let mut w = self.world.borrow_mut();
        assert!(
            band.end() <= w.height,
            "band {band:?} runs past the panel's {} lines",
            w.height
        );
        let width = usize::from(w.width);
        assert_eq!(
            pixels.len(),
            width * usize::from(band.rows),
            "a band is whole lines"
        );
        if let Some(frame) = w.frame.as_mut() {
            let at = usize::from(band.top) * width;
            frame[at..at + pixels.len()].copy_from_slice(pixels);
        }
        w.flushed.push(band);
    }
}
