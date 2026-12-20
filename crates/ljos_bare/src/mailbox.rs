//! The one way into the loop from an interrupt handler (rule 7): a queue
//! of fixed capacity, shaped like `ljos_runtime::UiHandle`, that refuses
//! a message when full rather than growing or blocking.
//!
//! An interrupt handler must not allocate, take the engine or wait, so it
//! sends small `Copy` messages. A touch panel's interrupt sends
//! [`Message::Ready`], and the loop reads the panel itself; an alarm needs
//! no message at all, since the loop reads the clock when it wakes.
//!
//! A message from an interrupt on the loop's own core wakes it by being an
//! interrupt. One from another core (a radio's task on the second core of
//! a dual-core chip) is not, so the mailbox wakes the loop itself: each
//! message it takes calls the waker the board gave [`Mailbox::set_waker`],
//! which raises an interrupt on the loop's core. A board with such a
//! producer must give one, or what it sends waits for the next alarm or
//! input, and with neither armed, for ever.

use core::cell::{Cell, RefCell};

use critical_section::Mutex;
use thiserror::Error;

use crate::seams::Input;

/// A device that has input waiting.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Source {
    Touch,
    Buttons,
}

/// What the loop is told.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Message {
    /// The device has input to read. One is queued however often it is
    /// sent before the loop reads it.
    Ready(Source),
    /// Input read already, by a handler that had it in hand.
    Input(Input),
    /// The program's own: a value it gives meaning to.
    App(u32),
}

/// The mailbox was full; the message is handed back.
#[derive(Debug, Error, PartialEq, Eq)]
#[error("the mailbox is full")]
pub struct Full(pub Message);

impl Full {
    pub fn into_inner(self) -> Message {
        self.0
    }
}

/// What replaces what: a message sent with a key replaces the queued one
/// with that key, so a stream of positions keeps the newest.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Key {
    None,
    Ready(Source),
    App(u32),
}

#[derive(Clone, Copy, Debug)]
struct Slot {
    key: Key,
    message: Message,
}

#[derive(Debug)]
struct Ring<const N: usize> {
    slots: [Option<Slot>; N],
    head: usize,
    len: usize,
    refused: u32,
}

impl<const N: usize> Ring<N> {
    fn find(&mut self, key: Key) -> Option<&mut Slot> {
        if key == Key::None {
            return None;
        }
        let at = (0..self.len)
            .map(|i| (self.head + i) % N)
            .find(|&i| self.slots[i].is_some_and(|s| s.key == key))?;
        self.slots[at].as_mut()
    }

    fn push(&mut self, key: Key, message: Message) -> Result<(), Full> {
        if let Some(slot) = self.find(key) {
            slot.message = message;
            return Ok(());
        }
        if self.len == N {
            self.refused = self.refused.saturating_add(1);
            return Err(Full(message));
        }
        self.slots[(self.head + self.len) % N] = Some(Slot { key, message });
        self.len += 1;
        Ok(())
    }

    fn pop(&mut self) -> Option<Message> {
        if self.len == 0 {
            return None;
        }
        let slot = self.slots[self.head].take();
        self.head = (self.head + 1) % N;
        self.len -= 1;
        slot.map(|s| s.message)
    }
}

/// A bounded queue of [`Message`]s, safe to send to from an interrupt.
///
/// Made in a `static` (`static MAILBOX: Mailbox<8> = Mailbox::new();`), so
/// a handler reaches it without the loop handing it a reference.
#[derive(Debug)]
pub struct Mailbox<const N: usize> {
    ring: Mutex<RefCell<Ring<N>>>,
    waker: Mutex<Cell<Option<Waker>>>,
}

/// What raises an interrupt on the loop's core ([`Mailbox::set_waker`]).
pub type Waker = fn();

impl<const N: usize> Default for Mailbox<N> {
    fn default() -> Self {
        Self::new()
    }
}

impl<const N: usize> Mailbox<N> {
    pub const fn new() -> Self {
        Self {
            ring: Mutex::new(RefCell::new(Ring {
                slots: [None; N],
                head: 0,
                len: 0,
                refused: 0,
            })),
            waker: Mutex::new(Cell::new(None)),
        }
    }

    /// Has each message the mailbox takes call `waker`, which ends the
    /// loop's [`Wait::wait`](crate::Wait::wait) as an interrupt would.
    /// Wakes from another core need it (the module's doc); the
    /// [`Wait`](crate::Wait) contract (a sleep ends on an interrupt that
    /// came while masked) makes a wake between the loop's last look and
    /// its sleep safe.
    pub fn set_waker(&self, waker: Waker) {
        critical_section::with(|cs| self.waker.borrow(cs).set(Some(waker)));
    }

    /// Wakes the loop for a message just taken, outside the critical
    /// section: a waker may itself take one.
    fn taken(&self, sent: Result<(), Full>) -> Result<(), Full> {
        if sent.is_ok()
            && let Some(wake) = critical_section::with(|cs| self.waker.borrow(cs).get())
        {
            wake();
        }
        sent
    }

    fn with<R>(&self, f: impl FnOnce(&mut Ring<N>) -> R) -> R {
        critical_section::with(|cs| f(&mut self.ring.borrow(cs).borrow_mut()))
    }

    /// Queues `message`, or hands it back when the mailbox is full: the
    /// sender drops it, keeps it for later or sends a coalesced one.
    ///
    /// # Errors
    ///
    /// [`Full`] when `N` messages are waiting.
    pub fn send(&self, message: Message) -> Result<(), Full> {
        let key = match message {
            Message::Ready(source) => Key::Ready(source),
            _ => Key::None,
        };
        self.taken(self.with(|r| r.push(key, message)))
    }

    /// Queues `message` in place of the waiting one sent with the same
    /// `key`, so a burst takes one slot and the loop sees the last.
    ///
    /// # Errors
    ///
    /// [`Full`] when nothing waits under `key` and `N` messages are
    /// waiting.
    pub fn send_coalesced(&self, key: u32, message: Message) -> Result<(), Full> {
        self.taken(self.with(|r| r.push(Key::App(key), message)))
    }

    /// Says `source` has input to read. Never refused for want of room
    /// when the same source is already waiting.
    ///
    /// # Errors
    ///
    /// [`Full`] when the mailbox is full of other messages.
    pub fn ready(&self, source: Source) -> Result<(), Full> {
        self.send(Message::Ready(source))
    }

    /// The oldest waiting message.
    pub fn pop(&self) -> Option<Message> {
        self.with(Ring::pop)
    }

    pub fn len(&self) -> usize {
        self.with(|r| r.len)
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub const fn capacity(&self) -> usize {
        N
    }

    /// How many messages were refused for want of room, since the start.
    pub fn refused(&self) -> u32 {
        self.with(|r| r.refused)
    }
}
