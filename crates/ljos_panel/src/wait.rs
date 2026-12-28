//! The one wait of a program: for its inputs, a message, or its next
//! deadline, whichever is first.

use std::cell::{Cell, RefCell};
use std::io;
use std::os::fd::{AsFd, OwnedFd};
use std::rc::Rc;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};

use ljos_bare::{ButtonEvent, Buttons, Mailbox, Timer, Touch, TouchEvent, Wait};
use ljos_runtime::{Clock, SystemClock, Time};
use rustix::event::{EventfdFlags, Timespec, eventfd};

use crate::inputs::Inputs;

/// How many messages wait for a program before [`MAILBOX`] refuses one.
pub const MESSAGES: usize = 64;

/// The program's messages, from any thread.
pub static MAILBOX: Mailbox<MESSAGES> = Mailbox::new();

/// What a message ends the wait through. A mailbox's waker is told
/// nothing but that it is called, so there is one for the process.
static WAKE: OnceLock<OwnedFd> = OnceLock::new();

/// Whether the program sleeps, or is about to. A message to one that is
/// awake costs no call to the kernel.
static SLEEPING: AtomicBool = AtomicBool::new(false);

/// Whether a panel has the mailbox.
static TAKEN: AtomicBool = AtomicBool::new(false);

fn wake() {
    if SLEEPING.load(Ordering::SeqCst)
        && let Some(wake) = WAKE.get()
    {
        // The one refusal is of a count that is full, which wakes too.
        let _ = rustix::io::write(wake, &1_u64.to_ne_bytes());
    }
}

/// The right to the process's one mailbox, given back when dropped.
#[derive(Debug)]
pub struct Seat {
    wake: &'static OwnedFd,
}

impl Seat {
    /// None while another has it.
    pub fn take() -> io::Result<Option<Self>> {
        if WAKE.get().is_none() {
            let made = eventfd(0, EventfdFlags::CLOEXEC | EventfdFlags::NONBLOCK)?;
            // Another thread's is as good.
            let _ = WAKE.set(made);
        }
        let Some(wake) = WAKE.get() else {
            return Ok(None);
        };
        if TAKEN.swap(true, Ordering::SeqCst) {
            return Ok(None);
        }
        MAILBOX.set_waker(self::wake);
        Ok(Some(Self { wake }))
    }
}

impl Drop for Seat {
    fn drop(&mut self) {
        TAKEN.store(false, Ordering::SeqCst);
    }
}

/// The inputs, which the loop reads through one seam and waits for through
/// another.
pub type Shared = Rc<RefCell<Inputs>>;

#[derive(Debug)]
pub struct Fingers(pub Shared);

impl Touch for Fingers {
    fn read(&mut self) -> Option<TouchEvent> {
        self.0.borrow_mut().touch()
    }
}

#[derive(Debug)]
pub struct Knobs(pub Shared);

impl Buttons for Knobs {
    fn read(&mut self) -> Option<ButtonEvent> {
        self.0.borrow_mut().button()
    }
}

/// The deadline the loop sleeps until, which the wait reads: nothing is
/// armed in the kernel but the wait's own timeout.
#[derive(Debug)]
pub struct Alarm {
    pub clock: SystemClock,
    pub at: Rc<Cell<Option<Time>>>,
}

impl Timer for Alarm {
    fn now(&self) -> Time {
        self.clock.now()
    }

    fn wake_at(&mut self, at: Option<Time>) {
        self.at.set(at);
    }
}

#[derive(Debug)]
pub struct Sleep<'a> {
    pub seat: &'a Seat,
    pub inputs: Shared,
    pub clock: SystemClock,
    pub at: Rc<Cell<Option<Time>>>,
}

impl Wait for Sleep<'_> {
    fn wait(&mut self, ready: &dyn Fn() -> bool) {
        loop {
            // Before the look at the mailbox: a message that comes after
            // the look finds the program asleep and wakes it, and one that
            // came before is seen.
            SLEEPING.store(true, Ordering::SeqCst);
            if ready() {
                SLEEPING.store(false, Ordering::SeqCst);
                return;
            }
            let timeout = self.at.get().map(|at| {
                let left = at.saturating_since(self.clock.now());
                Timespec {
                    tv_sec: left.as_secs().try_into().unwrap_or(i64::MAX),
                    tv_nsec: left.subsec_nanos().into(),
                }
            });
            let woken = self
                .inputs
                .borrow()
                .sleep(self.seat.wake.as_fd(), timeout.as_ref());
            SLEEPING.store(false, Ordering::SeqCst);
            // A program that cannot sleep would spin, and hear no input. It
            // ends instead, and what started it starts it again.
            let woken = woken.unwrap_or_else(|why| panic!("the wait for input failed: {why}"));
            if woken.other {
                let mut count = [0; 8];
                let _ = rustix::io::read(self.seat.wake, &mut count);
            }
            let mut inputs = self.inputs.borrow_mut();
            inputs.read(&woken);
            for source in inputs.ready() {
                MAILBOX.ready(source);
            }
        }
    }
}
