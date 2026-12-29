//! One input device: what of it a program is told, a finger, a knob or
//! buttons.

use std::ffi::c_ulong;
use std::fs::File;
use std::io;
use std::os::fd::{AsFd, BorrowedFd, OwnedFd};
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;

use ljos_bare::input::Contact;
use ljos_bare::{ButtonEvent, Input, TouchEvent};
use rustix::fs::OFlags;
use rustix::io::Errno;

use crate::sys::{self, input as sy};

/// Events read at a time. A kernel's queue for a touch panel is about as
/// long, and what is left ends the next wait at once.
const EVENTS: usize = 64;

/// The most contacts followed; further ones are no finger of the first.
const SLOTS: i32 = 64;

/// One event as the kernel writes it, without its time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Raw {
    kind: u16,
    code: u16,
    value: i32,
}

impl Raw {
    fn of(bytes: &[u8]) -> Self {
        let at = 2 * size_of::<c_ulong>();
        let two = |at| u16::from_ne_bytes([bytes[at], bytes[at + 1]]);
        Self {
            kind: two(at),
            code: two(at + 2),
            value: i32::from_ne_bytes([bytes[at + 4], bytes[at + 5], bytes[at + 6], bytes[at + 7]]),
        }
    }
}

/// An input device a program is told of.
#[derive(Debug)]
pub struct Device {
    file: OwnedFd,
    decoder: Decoder,
}

/// Whether a device is there still.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Read {
    There,
    Gone,
}

impl Device {
    /// The device at `path`, for a screen of `size`. None when it has
    /// nothing a program is told of: a mouse, a sensor, a lid.
    ///
    /// # Errors
    /// It cannot be opened, or is no input device.
    pub fn open(path: &Path, size: (u16, u16)) -> io::Result<Option<Self>> {
        let file = File::options()
            .read(true)
            .custom_flags(OFlags::NONBLOCK.bits().cast_signed())
            .open(path)?;
        let file = OwnedFd::from(file);
        let Some(mut decoder) = Decoder::of(&Abilities::ask(&file)?, size) else {
            return Ok(None);
        };
        // A finger or a button that is down already began before the
        // program did, and is another's.
        decoder.settle(&State::ask(&file, &decoder)?, &mut |_| {});
        Ok(Some(Self { file, decoder }))
    }

    /// A device whose events come from `file`, as the tests have.
    #[cfg(test)]
    pub fn over(file: OwnedFd, decoder: Decoder) -> Self {
        Self { file, decoder }
    }

    pub fn fd(&self) -> BorrowedFd<'_> {
        self.file.as_fd()
    }

    /// Whether `path` names this device still, and not one made since. A
    /// device that is gone says so itself when it is read.
    pub fn is_at(&self, path: &Path) -> bool {
        let (Ok(open), Ok(now)) = (rustix::fs::fstat(&self.file), rustix::fs::stat(path)) else {
            return true;
        };
        // This one is open, so no other is given its number.
        (open.st_dev, open.st_ino) == (now.st_dev, now.st_ino)
    }

    /// Lifts its finger and lets its buttons go, as it is gone.
    pub fn unplug(&mut self, out: &mut dyn FnMut(Input)) {
        self.decoder.settle(&State::default(), out);
    }

    /// Reads what has come, at most [`EVENTS`], and tells `out` of it. A
    /// device that is gone lifts its finger and lets its buttons go.
    pub fn read(&mut self, out: &mut dyn FnMut(Input)) -> Read {
        let mut bytes = [0; EVENTS * sy::EVENT_BYTES];
        let read = loop {
            match rustix::io::read(&self.file, &mut bytes) {
                Err(Errno::INTR) => {}
                read => break read,
            }
        };
        match read {
            Err(Errno::AGAIN) => Read::There,
            Ok(0) | Err(_) => {
                self.unplug(out);
                Read::Gone
            }
            Ok(read) => {
                for event in bytes[..read].as_chunks::<{ sy::EVENT_BYTES }>().0 {
                    if self.decoder.event(Raw::of(event), out) == Lost::Some {
                        // A device that will not say is as one at rest.
                        let state = State::ask(&self.file, &self.decoder).unwrap_or_default();
                        self.decoder.settle(&state, out);
                    }
                }
                Read::There
            }
        }
    }
}

/// A set of codes, a bit each.
#[derive(Clone, Copy, Debug)]
struct Bits<const N: usize>([u8; N]);

impl<const N: usize> Default for Bits<N> {
    fn default() -> Self {
        Self([0; N])
    }
}

impl<const N: usize> Bits<N> {
    fn has(&self, code: u16) -> bool {
        let code = usize::from(code);
        self.0
            .get(code / 8)
            .is_some_and(|byte| byte & (1 << (code % 8)) != 0)
    }

    #[cfg(test)]
    fn with(mut self, codes: &[u16]) -> Self {
        for &code in codes {
            self.0[usize::from(code) / 8] |= 1 << (code % 8);
        }
        self
    }
}

/// The least and the greatest value of an axis.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Range {
    min: i32,
    max: i32,
}

impl Range {
    /// `value` in pixels of a side of `size`, to the nearest: the least is
    /// the first pixel and the greatest the last, also of a panel that has
    /// fewer places than the side has pixels.
    fn scale(self, value: i32, size: u16) -> u16 {
        let (min, max) = (i64::from(self.min), i64::from(self.max));
        let last = i64::from(size.saturating_sub(1));
        // At least one, for a panel that gives no range.
        let steps = (max - min).max(1);
        let along = (i64::from(value) - min).clamp(0, steps);
        ((along * last + steps / 2) / steps) as u16
    }
}

/// What a device can send.
#[derive(Clone, Copy, Debug, Default)]
struct Abilities {
    properties: Bits<4>,
    keys: Bits<{ sy::KEY_BYTES }>,
    turns: Bits<{ sy::REL_BYTES }>,
    axes: Bits<{ sy::ABS_BYTES }>,
    x: Range,
    y: Range,
    slots: Range,
}

/// The value and the range of the axis `code`.
fn axis(file: &OwnedFd, code: u16) -> io::Result<(i32, Range)> {
    let mut found = [0; 6];
    // SAFETY: the call fills six integers, the kernel's `input_absinfo`.
    unsafe { sys::call(file, sy::axis(code), &mut found) }?;
    let [value, min, max, ..] = found;
    Ok((value, Range { min, max }))
}

impl Abilities {
    fn ask(file: &OwnedFd) -> io::Result<Self> {
        let mut can = Self::default();
        // SAFETY: each call fills at most the bytes its number has the
        // length of.
        unsafe {
            // A kernel older than the properties has none to tell.
            let _ = sys::call(file, sy::PROPERTIES, &mut can.properties.0);
            sys::call(
                file,
                sy::codes::<{ sy::KEY_BYTES }>(sy::EV_KEY),
                &mut can.keys.0,
            )?;
            sys::call(
                file,
                sy::codes::<{ sy::REL_BYTES }>(sy::EV_REL),
                &mut can.turns.0,
            )?;
            sys::call(
                file,
                sy::codes::<{ sy::ABS_BYTES }>(sy::EV_ABS),
                &mut can.axes.0,
            )?;
        }
        if let Some([x, y]) = can.position() {
            can.x = axis(file, x)?.1;
            can.y = axis(file, y)?.1;
        }
        if can.has_slots() {
            can.slots = axis(file, sy::ABS_MT_SLOT)?.1;
        }
        Ok(can)
    }

    /// Whether it tells several fingers apart.
    fn has_slots(&self) -> bool {
        [
            sy::ABS_MT_SLOT,
            sy::ABS_MT_TRACKING_ID,
            sy::ABS_MT_POSITION_X,
            sy::ABS_MT_POSITION_Y,
        ]
        .iter()
        .all(|&code| self.axes.has(code))
    }

    /// The axes a finger's place is on.
    fn position(&self) -> Option<[u16; 2]> {
        if self.has_slots() {
            return Some([sy::ABS_MT_POSITION_X, sy::ABS_MT_POSITION_Y]);
        }
        let single =
            self.axes.has(sy::ABS_X) && self.axes.has(sy::ABS_Y) && self.keys.has(sy::BTN_TOUCH);
        single.then_some([sy::ABS_X, sy::ABS_Y])
    }

    /// Whether a finger on it is a finger on the screen. A touchpad and a
    /// pen's tablet are elsewhere, and move a pointer there is none of.
    fn is_touchscreen(&self) -> bool {
        self.position().is_some()
            && (self.properties.has(sy::PROP_DIRECT)
                || !(self.properties.has(sy::PROP_POINTER)
                    || self.keys.has(sy::BTN_TOOL_FINGER)
                    || self.keys.has(sy::BTN_TOOL_PEN)))
    }

    /// The axis a knob turns, and whether it counts clockwise as less.
    fn knob(&self) -> Option<(u16, bool)> {
        if self.turns.has(sy::REL_X) && self.turns.has(sy::REL_Y) {
            // A mouse, whose wheel is not the program's either.
            return None;
        }
        [
            (sy::REL_DIAL, false),
            // Away from the hand is more, and scrolls up.
            (sy::REL_WHEEL, true),
            (sy::REL_HWHEEL, false),
            (sy::REL_X, false),
            (sy::REL_Y, false),
        ]
        .into_iter()
        .find(|&(code, _)| self.turns.has(code))
    }

    /// The keys that are buttons to a program.
    fn buttons(&self) -> Bits<{ sy::KEY_BYTES }> {
        // A keyboard's keys are text, which a program is not told of yet
        // (G17), and not a button each.
        let keyboard = self.keys.has(sy::KEY_A) && self.keys.has(sy::KEY_Z);
        let mut buttons = Bits::default();
        for code in 1..(sy::KEY_BYTES * 8) as u16 {
            let is_button = match code {
                // The system's, not the program's.
                sy::KEY_POWER | sy::KEY_SLEEP | sy::KEY_WAKEUP | sy::KEY_SUSPEND => false,
                // A mouse's, and what a touch panel or a tablet says of
                // the finger or the pen.
                sy::BTN_LEFT..=sy::BTN_TASK | sy::BTN_TOOL_PEN..=sy::BTN_GEAR_UP => false,
                sy::KEY_ESC | sy::KEY_BACK => true,
                _ => !keyboard,
            };
            if is_button && self.keys.has(code) {
                buttons.0[usize::from(code) / 8] |= 1 << (code % 8);
            }
        }
        buttons
    }
}

/// What a device is at, asked for where its events do not say: when it is
/// opened, and after the kernel dropped some.
#[derive(Debug, Default)]
struct State {
    down: Bits<{ sy::KEY_BYTES }>,
    /// Each slot's contact and place; the one slot of a device that has
    /// none is in contact when it says so by [`sy::BTN_TOUCH`].
    slots: Vec<(Option<i32>, [i32; 2])>,
    slot: i32,
}

impl State {
    fn ask(file: &OwnedFd, decoder: &Decoder) -> io::Result<Self> {
        let mut state = Self::default();
        // SAFETY: the call fills at most the bytes its number has the
        // length of.
        unsafe { sys::call(file, sy::KEYS_DOWN, &mut state.down.0) }?;
        let Some(touch) = &decoder.touch else {
            return Ok(state);
        };
        if !touch.multi {
            let place = [axis(file, sy::ABS_X)?.0, axis(file, sy::ABS_Y)?.0];
            let contact = state.down.has(sy::BTN_TOUCH).then_some(0);
            state.slots.push((contact, place));
            return Ok(state);
        }
        state.slot = axis(file, sy::ABS_MT_SLOT)?.0;
        let count = touch.slots.len();
        let values = |code: u16| -> io::Result<[i32; SLOTS as usize + 1]> {
            // The code that is asked for, then a value a slot.
            let mut values = [0; SLOTS as usize + 1];
            values[0] = code.into();
            let bytes = (count + 1) * size_of::<i32>();
            // SAFETY: the call fills the bytes its number has the length
            // of, and a decoder has no more than `SLOTS` slots.
            unsafe { sys::call(file, sy::slots(bytes), &mut values) }?;
            Ok(values)
        };
        let ids = values(sy::ABS_MT_TRACKING_ID)?;
        let x = values(sy::ABS_MT_POSITION_X)?;
        let y = values(sy::ABS_MT_POSITION_Y)?;
        state.slots = (1..=count)
            .map(|at| ((ids[at] >= 0).then_some(ids[at]), [x[at], y[at]]))
            .collect();
        Ok(state)
    }
}

/// Whether the kernel dropped events, so that the device's state is to be
/// asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Lost {
    None,
    Some,
}

/// Makes what a program is told of a device's events.
#[derive(Debug)]
pub struct Decoder {
    touch: Option<Finger>,
    knob: Option<Knob>,
    buttons: Bits<{ sy::KEY_BYTES }>,
    /// The buttons a program was told are down.
    held: Vec<u16>,
    /// Within a report the kernel dropped events of.
    dropped: bool,
}

#[derive(Debug)]
struct Knob {
    axis: u16,
    reversed: bool,
    turned: i32,
}

/// One slot of a touch panel: a finger, or none.
#[derive(Clone, Copy, Debug, Default)]
struct Slot {
    /// The number the panel gave this contact.
    contact: Option<i32>,
    place: [i32; 2],
}

/// The one finger a program is told of: the first down, until it lifts.
#[derive(Debug)]
struct Finger {
    multi: bool,
    x: Range,
    y: Range,
    size: (u16, u16),
    slots: Vec<Slot>,
    /// The slot events are of.
    slot: usize,
    /// The finger that is followed: its slot and its contact.
    follows: Option<(usize, i32)>,
    /// The contacts that began while another was followed, or before the
    /// program did. They are no finger of its until they lift.
    ignored: Vec<(usize, i32)>,
    /// The contacts that began in this report, in the order they came.
    begun: Vec<(usize, i32)>,
    contact: Contact,
    /// Counts the contacts of a panel that does not number them.
    next: i32,
}

impl Decoder {
    fn of(can: &Abilities, size: (u16, u16)) -> Option<Self> {
        let touch = can.is_touchscreen().then(|| {
            let multi = can.has_slots();
            let count = if multi {
                can.slots.max.saturating_add(1).clamp(1, SLOTS)
            } else {
                1
            };
            Finger {
                multi,
                x: can.x,
                y: can.y,
                size,
                slots: vec![Slot::default(); count as usize],
                slot: 0,
                follows: None,
                ignored: Vec::new(),
                begun: Vec::new(),
                contact: Contact::new(),
                next: 0,
            }
        });
        let knob = can.knob().map(|(axis, reversed)| Knob {
            axis,
            reversed,
            turned: 0,
        });
        let buttons = can.buttons();
        let any = touch.is_some() || knob.is_some() || buttons.0.iter().any(|&byte| byte != 0);
        any.then_some(Self {
            touch,
            knob,
            buttons,
            held: Vec::new(),
            dropped: false,
        })
    }

    fn event(&mut self, event: Raw, out: &mut dyn FnMut(Input)) -> Lost {
        let Raw { kind, code, value } = event;
        match (kind, code) {
            (sy::EV_SYN, sy::SYN_DROPPED) => self.dropped = true,
            (sy::EV_SYN, sy::SYN_REPORT) if self.dropped => {
                self.dropped = false;
                return Lost::Some;
            }
            // What is left of a report that is not whole.
            _ if self.dropped => {}
            (sy::EV_SYN, sy::SYN_REPORT) => self.report(out),
            (sy::EV_KEY, sy::BTN_TOUCH) => {
                if let Some(touch) = self.touch.as_mut().filter(|touch| !touch.multi) {
                    let contact = (value != 0).then(|| touch.number());
                    touch.slots[0].contact = contact;
                    touch.begun.extend(contact.map(|id| (0, id)));
                }
            }
            (sy::EV_KEY, _) => self.key(code, value, out),
            (sy::EV_REL, _) => {
                if let Some(knob) = self.knob.as_mut().filter(|knob| knob.axis == code) {
                    knob.turned = knob.turned.saturating_add(value);
                }
            }
            (sy::EV_ABS, _) => {
                if let Some(touch) = &mut self.touch {
                    touch.moved(code, value, out);
                }
            }
            _ => {}
        }
        Lost::None
    }

    fn key(&mut self, code: u16, value: i32, out: &mut dyn FnMut(Input)) {
        let held = self.held.iter().position(|&held| held == code);
        match (value, held) {
            (1, None) if self.buttons.has(code) => {
                self.held.push(code);
                out(Input::Button(ButtonEvent::Press(code)));
            }
            (0, Some(at)) => {
                self.held.remove(at);
                out(Input::Button(ButtonEvent::Release(code)));
            }
            // Held long enough to repeat, or pressed before the program
            // was there.
            _ => {}
        }
    }

    /// The report is whole: what moved and turned in it is told.
    fn report(&mut self, out: &mut dyn FnMut(Input)) {
        if let Some(touch) = &mut self.touch {
            touch.report(out);
        }
        if let Some(knob) = &mut self.knob {
            let turned = std::mem::take(&mut knob.turned);
            let turned = turned.clamp(-i32::from(i16::MAX), i16::MAX.into()) as i16;
            if turned != 0 {
                let turned = if knob.reversed { -turned } else { turned };
                out(Input::Button(ButtonEvent::Turn(turned)));
            }
        }
    }

    /// Takes the device to be at `state`. What was down and is not is let
    /// go of; what is down and was not began unseen, and is not told of.
    fn settle(&mut self, state: &State, out: &mut dyn FnMut(Input)) {
        self.held.retain(|&code| {
            let down = state.down.has(code);
            if !down {
                out(Input::Button(ButtonEvent::Release(code)));
            }
            down
        });
        if let Some(knob) = &mut self.knob {
            knob.turned = 0;
        }
        if let Some(touch) = &mut self.touch {
            touch.settle(state, out);
        }
    }
}

impl Finger {
    /// A number for a contact the panel gave none.
    fn number(&mut self) -> i32 {
        self.next = self.next.wrapping_add(1) & i32::MAX;
        self.next
    }

    fn moved(&mut self, code: u16, value: i32, out: &mut dyn FnMut(Input)) {
        let slot = self.slot;
        let axis = match (self.multi, code) {
            (true, sy::ABS_MT_SLOT) => {
                self.slot = usize::try_from(value).unwrap_or(usize::MAX);
                return;
            }
            (true, sy::ABS_MT_TRACKING_ID) => {
                let contact = (value >= 0).then_some(value);
                if let Some(at) = self.slots.get_mut(slot) {
                    at.contact = contact;
                    self.begun.extend(contact.map(|id| (slot, id)));
                    // It came while another was followed, which may lift
                    // later in the same report.
                    if let (Some(id), Some((of, _))) = (contact, self.follows)
                        && of != slot
                    {
                        self.ignored.push((slot, id));
                    }
                }
                // Another finger in the slot of the one that is followed,
                // within one report: that one lifted.
                if self
                    .follows
                    .is_some_and(|(of, was)| of == slot && contact != Some(was))
                {
                    self.lift(out);
                }
                return;
            }
            (true, sy::ABS_MT_POSITION_X) | (false, sy::ABS_X) => 0,
            (true, sy::ABS_MT_POSITION_Y) | (false, sy::ABS_Y) => 1,
            _ => return,
        };
        if let Some(at) = self.slots.get_mut(slot) {
            at.place[axis] = value;
        }
    }

    fn report(&mut self, out: &mut dyn FnMut(Input)) {
        let slots = &self.slots;
        let is_down = |&(slot, contact): &(usize, i32)| slots[slot].contact == Some(contact);
        self.ignored.retain(is_down);
        if self.follows.is_some_and(|followed| !is_down(&followed)) {
            self.lift(out);
        }
        let mut begun = std::mem::take(&mut self.begun);
        for this in begun.drain(..) {
            let gone = self.slots[this.0].contact != Some(this.1);
            if gone || self.follows == Some(this) || self.ignored.contains(&this) {
                continue;
            }
            if self.follows.is_none() {
                self.follows = Some(this);
            } else {
                self.ignored.push(this);
            }
        }
        // Its memory is for the next report's.
        self.begun = begun;
        if let Some((slot, _)) = self.follows {
            let [x, y] = self.slots[slot].place;
            let place = (self.x.scale(x, self.size.0), self.y.scale(y, self.size.1));
            tell(self.contact.update(Some(place)), out);
        }
    }

    fn lift(&mut self, out: &mut dyn FnMut(Input)) {
        self.follows = None;
        tell(self.contact.update(None), out);
    }

    fn settle(&mut self, state: &State, out: &mut dyn FnMut(Input)) {
        for (at, slot) in self.slots.iter_mut().enumerate() {
            let (contact, place) = state.slots.get(at).copied().unwrap_or_default();
            // A panel that does not number its contacts has the one it had.
            let same = !self.multi && contact.is_some() && slot.contact.is_some();
            if !same {
                slot.contact = contact;
            }
            slot.place = place;
        }
        self.slot = usize::try_from(state.slot).unwrap_or(usize::MAX);
        let followed = self
            .follows
            .filter(|&(slot, contact)| self.slots[slot].contact == Some(contact));
        self.ignored = self
            .slots
            .iter()
            .enumerate()
            .filter_map(|(at, slot)| Some((at, slot.contact?)))
            .filter(|&this| Some(this) != followed)
            .collect();
        self.begun.clear();
        self.report(out);
    }
}

fn tell(event: Option<TouchEvent>, out: &mut dyn FnMut(Input)) {
    if let Some(event) = event {
        out(Input::Touch(event));
    }
}

#[cfg(test)]
pub mod tests {
    use ljos_bare::{ButtonEvent, Input, Phase, TouchEvent};

    use super::{Abilities, Bits, Decoder, Lost, Range, Raw, State, sy};

    fn touchscreen() -> Abilities {
        Abilities {
            properties: Bits::default().with(&[sy::PROP_DIRECT]),
            keys: Bits::default().with(&[sy::BTN_TOUCH]),
            axes: Bits::default().with(&[
                sy::ABS_X,
                sy::ABS_Y,
                sy::ABS_MT_SLOT,
                sy::ABS_MT_TRACKING_ID,
                sy::ABS_MT_POSITION_X,
                sy::ABS_MT_POSITION_Y,
            ]),
            x: Range { min: 0, max: 990 },
            y: Range { min: 0, max: 990 },
            slots: Range { min: 0, max: 4 },
            ..Abilities::default()
        }
    }

    fn keys(codes: &[u16]) -> Abilities {
        Abilities {
            keys: Bits::default().with(codes),
            ..Abilities::default()
        }
    }

    /// A decoder of two buttons, for the tests of the loop.
    pub fn two_buttons() -> Decoder {
        Decoder::of(&keys(&[60, 61]), (100, 100)).unwrap()
    }

    /// The bytes of a key's press or release, as the kernel writes them.
    pub fn key_bytes(code: u16, value: i32) -> Vec<u8> {
        [(sy::EV_KEY, code, value), (sy::EV_SYN, sy::SYN_REPORT, 0)]
            .into_iter()
            .flat_map(|(kind, code, value)| {
                let mut bytes = vec![0; sy::EVENT_BYTES - 8];
                bytes.extend(kind.to_ne_bytes());
                bytes.extend(code.to_ne_bytes());
                bytes.extend(value.to_ne_bytes());
                bytes
            })
            .collect()
    }

    fn feed(decoder: &mut Decoder, events: &[(u16, u16, i32)]) -> Vec<Input> {
        let mut told = Vec::new();
        for &(kind, code, value) in events {
            let raw = Raw { kind, code, value };
            assert_eq!(
                decoder.event(raw, &mut |input| told.push(input)),
                Lost::None
            );
        }
        told
    }

    const REPORT: (u16, u16, i32) = (sy::EV_SYN, sy::SYN_REPORT, 0);

    fn slot(slot: i32) -> (u16, u16, i32) {
        (sy::EV_ABS, sy::ABS_MT_SLOT, slot)
    }

    fn contact(id: i32) -> (u16, u16, i32) {
        (sy::EV_ABS, sy::ABS_MT_TRACKING_ID, id)
    }

    fn x(at: i32) -> (u16, u16, i32) {
        (sy::EV_ABS, sy::ABS_MT_POSITION_X, at)
    }

    fn y(at: i32) -> (u16, u16, i32) {
        (sy::EV_ABS, sy::ABS_MT_POSITION_Y, at)
    }

    fn touch(phase: Phase, x: u16, y: u16) -> Input {
        Input::Touch(TouchEvent { phase, x, y })
    }

    #[test]
    fn events_are_read_from_the_kernels_bytes() {
        let bytes = key_bytes(0x130, 1);
        assert_eq!(bytes.len(), 2 * sy::EVENT_BYTES);
        let raw = Raw::of(&bytes);
        assert_eq!((raw.kind, raw.code, raw.value), (sy::EV_KEY, 0x130, 1));
    }

    #[test]
    fn a_place_is_scaled_to_the_screen() {
        let range = Range {
            min: -100,
            max: 3999,
        };
        assert_eq!(range.scale(-100, 480), 0);
        assert_eq!(range.scale(3999, 480), 479);
        assert_eq!(range.scale(1950, 480), 240);
        // Out of the range a panel gives, and a panel that gives none.
        assert_eq!(range.scale(9999, 480), 479);
        assert_eq!(range.scale(i32::MIN, 480), 0);
        assert_eq!(Range::default().scale(5, 480), 479);
        assert_eq!(Range::default().scale(0, 480), 0);
        assert_eq!(range.scale(3999, 0), 0);
    }

    #[test]
    fn a_panel_of_few_places_reaches_both_edges() {
        let range = Range { min: 0, max: 99 };
        let at = [0, 1, 50, 98, 99].map(|value| range.scale(value, 480));
        assert_eq!(at, [0, 5, 242, 474, 479]);
        // One place for each pixel is that pixel.
        let same = Range { min: 0, max: 479 };
        assert!((0..480).all(|value| i32::from(same.scale(value, 480)) == value));
    }

    #[test]
    fn the_first_finger_is_followed_until_it_lifts() {
        let mut decoder = Decoder::of(&touchscreen(), (100, 199)).unwrap();
        let told = feed(&mut decoder, &[contact(7), x(500), y(500), REPORT]);
        assert_eq!(told, [touch(Phase::Down, 50, 100)]);
        // A second finger is not told of, nor when the first is gone.
        let told = feed(
            &mut decoder,
            &[slot(1), contact(8), x(0), y(0), slot(0), x(600), REPORT],
        );
        assert_eq!(told, [touch(Phase::Move, 60, 100)]);
        let told = feed(&mut decoder, &[contact(-1), REPORT]);
        assert_eq!(told, [touch(Phase::Up, 60, 100)]);
        assert_eq!(feed(&mut decoder, &[slot(1), x(300), REPORT]), []);
        // The next to come down is: the kernel sends no place that did not
        // change.
        let told = feed(&mut decoder, &[slot(0), contact(9), y(100), REPORT]);
        assert_eq!(told, [touch(Phase::Down, 60, 20)]);
    }

    /// What came first in the report is what decides.
    #[test]
    fn a_finger_that_comes_as_the_first_lifts_is_new_only_after_it() {
        let first = [contact(7), x(500), y(500), REPORT];
        let comes = [slot(1), contact(8), x(900), y(900)];
        let lifts = [slot(0), contact(-1)];

        let mut decoder = Decoder::of(&touchscreen(), (100, 100)).unwrap();
        feed(&mut decoder, &first);
        let told = feed(&mut decoder, &[&comes[..], &lifts, &[REPORT]].concat());
        assert_eq!(told, [touch(Phase::Up, 50, 50)]);
        // It stays another's until it lifts too.
        let told = feed(&mut decoder, &[slot(1), x(300), REPORT]);
        assert_eq!(told, []);
        assert_eq!(feed(&mut decoder, &[contact(-1), REPORT]), []);
        let told = feed(&mut decoder, &[contact(9), REPORT]);
        assert_eq!(told, [touch(Phase::Down, 30, 90)]);

        let mut decoder = Decoder::of(&touchscreen(), (100, 100)).unwrap();
        feed(&mut decoder, &first);
        let told = feed(&mut decoder, &[&lifts[..], &comes, &[REPORT]].concat());
        assert_eq!(told, [touch(Phase::Up, 50, 50), touch(Phase::Down, 90, 90)]);
    }

    /// Two fingers of one report: the first the panel tells of, whatever
    /// its slot.
    #[test]
    fn of_two_fingers_in_one_report_the_first_is_followed() {
        let mut decoder = Decoder::of(&touchscreen(), (100, 100)).unwrap();
        let second_slot = [slot(1), contact(8), x(900), y(900)];
        let first_slot = [slot(0), contact(7), x(100), y(100)];
        let told = feed(
            &mut decoder,
            &[&second_slot[..], &first_slot, &[REPORT]].concat(),
        );
        assert_eq!(told, [touch(Phase::Down, 90, 90)]);
        // The other is no finger of the program's, nor once the first is up.
        assert_eq!(feed(&mut decoder, &[x(200), REPORT]), []);
        let told = feed(&mut decoder, &[slot(1), contact(-1), REPORT]);
        assert_eq!(told, [touch(Phase::Up, 90, 90)]);
        assert_eq!(feed(&mut decoder, &[slot(0), x(300), REPORT]), []);
    }

    /// One that came and went within the report is not the first.
    #[test]
    fn a_finger_gone_within_its_report_is_not_followed() {
        let mut decoder = Decoder::of(&touchscreen(), (100, 100)).unwrap();
        let gone = [slot(1), contact(8), x(900), y(900)];
        let stays = [slot(0), contact(7), x(100), y(100)];
        let lifts = [slot(1), contact(-1), REPORT];
        let told = feed(&mut decoder, &[&gone[..], &stays, &lifts].concat());
        assert_eq!(told, [touch(Phase::Down, 10, 10)]);
    }

    #[test]
    fn a_finger_in_the_slot_of_another_is_a_new_one() {
        let mut decoder = Decoder::of(&touchscreen(), (100, 100)).unwrap();
        feed(&mut decoder, &[contact(7), x(500), y(500), REPORT]);
        let told = feed(&mut decoder, &[contact(8), x(900), REPORT]);
        assert_eq!(told, [touch(Phase::Up, 50, 50), touch(Phase::Down, 90, 50)]);
    }

    #[test]
    fn a_panel_of_one_contact_is_touched_by_its_button() {
        let mut can = touchscreen();
        can.axes = Bits::default().with(&[sy::ABS_X, sy::ABS_Y]);
        can.properties = Bits::default();
        let mut decoder = Decoder::of(&can, (100, 100)).unwrap();
        let at = |x, y| [(sy::EV_ABS, sy::ABS_X, x), (sy::EV_ABS, sy::ABS_Y, y)];
        let button = |down| (sy::EV_KEY, sy::BTN_TOUCH, down);
        let [x, y] = at(100, 200);
        assert_eq!(
            feed(&mut decoder, &[button(1), x, y, REPORT]),
            [touch(Phase::Down, 10, 20)]
        );
        assert_eq!(
            feed(&mut decoder, &[button(0), REPORT]),
            [touch(Phase::Up, 10, 20)]
        );
        assert_eq!(
            feed(&mut decoder, &[button(1), REPORT]),
            [touch(Phase::Down, 10, 20)]
        );
    }

    #[test]
    fn a_touchpad_a_tablet_and_a_mouse_are_no_input() {
        let without = |properties: &[u16], tools: &[u16]| {
            let mut can = touchscreen();
            can.properties = Bits::default().with(properties);
            can.keys = can.keys.with(tools);
            can
        };
        let mouse = Abilities {
            turns: Bits::default().with(&[sy::REL_X, sy::REL_Y, sy::REL_WHEEL]),
            ..keys(&[sy::BTN_LEFT])
        };
        for can in [
            without(&[sy::PROP_POINTER], &[sy::BTN_TOOL_FINGER]),
            without(&[], &[sy::BTN_TOOL_PEN]),
            mouse,
            keys(&[sy::KEY_POWER]),
            Abilities::default(),
        ] {
            assert!(Decoder::of(&can, (100, 100)).is_none(), "{can:?}");
        }
        // A panel a pen may touch too is still one for fingers.
        let both = without(&[sy::PROP_DIRECT], &[sy::BTN_TOOL_PEN]);
        assert!(Decoder::of(&both, (100, 100)).is_some());
    }

    #[test]
    fn a_knob_turns_as_far_as_a_report_says() {
        let turned = |axis: u16, by: &[i32]| {
            let can = Abilities {
                turns: Bits::default().with(&[axis]),
                ..Abilities::default()
            };
            let mut decoder = Decoder::of(&can, (100, 100)).unwrap();
            let mut events: Vec<_> = by.iter().map(|&by| (sy::EV_REL, axis, by)).collect();
            events.push(REPORT);
            feed(&mut decoder, &events)
        };
        let turn = |by| Input::Button(ButtonEvent::Turn(by));
        assert_eq!(turned(sy::REL_DIAL, &[2, 1]), [turn(3)]);
        assert_eq!(turned(sy::REL_WHEEL, &[1]), [turn(-1)]);
        assert_eq!(turned(sy::REL_X, &[-4]), [turn(-4)]);
        assert_eq!(turned(sy::REL_DIAL, &[1, -1]), []);
        assert_eq!(turned(sy::REL_DIAL, &[i32::MAX, 9]), [turn(i16::MAX)]);
    }

    #[test]
    fn a_button_is_pressed_once_and_released_once() {
        let mut decoder = two_buttons();
        let key = |value| (sy::EV_KEY, 60, value);
        // Released first: it was down before the program was there.
        let told = feed(
            &mut decoder,
            &[
                key(0),
                REPORT,
                key(1),
                REPORT,
                key(2),
                REPORT,
                key(0),
                REPORT,
            ],
        );
        let button = |event| Input::Button(event);
        assert_eq!(
            told,
            [
                button(ButtonEvent::Press(60)),
                button(ButtonEvent::Release(60))
            ]
        );
    }

    /// A key past the first 256 keeps its whole code: cut to a byte, a game
    /// pad's south button would be the letter B.
    #[test]
    fn two_keys_256_apart_are_two_buttons() {
        let (letter, south) = (0x30, 0x130);
        let mut decoder = Decoder::of(&keys(&[letter, south]), (100, 100)).unwrap();
        let mut told = |code, value| feed(&mut decoder, &[(sy::EV_KEY, code, value), REPORT]);
        let press = |code| [Input::Button(ButtonEvent::Press(code))];
        let release = |code| [Input::Button(ButtonEvent::Release(code))];
        assert_eq!(told(letter, 1), press(letter));
        assert_eq!(told(south, 1), press(south));
        assert_eq!(told(letter, 0), release(letter));
        assert_eq!(told(south, 0), release(south));
    }

    #[test]
    fn a_keyboard_has_two_buttons() {
        let all: Vec<u16> = (1..100).chain([sy::KEY_BACK]).collect();
        let mut decoder = Decoder::of(&keys(&all), (100, 100)).unwrap();
        let mut pressed = |code| feed(&mut decoder, &[(sy::EV_KEY, code, 1), REPORT]).len();
        assert_eq!(pressed(sy::KEY_ESC), 1);
        assert_eq!(pressed(sy::KEY_BACK), 1);
        assert_eq!(pressed(sy::KEY_A), 0);
        assert_eq!(pressed(28), 0);
    }

    /// The kernel's queue ran over: the device is asked what it is at, and
    /// what was let go of in between is let go of here.
    #[test]
    fn what_was_missed_is_made_up_for() {
        let mut can = touchscreen();
        can.keys = can.keys.with(&[60, 61]);
        let mut decoder = Decoder::of(&can, (100, 100)).unwrap();
        feed(&mut decoder, &[contact(7), x(500), y(500), REPORT]);
        for code in [60, 61] {
            feed(&mut decoder, &[(sy::EV_KEY, code, 1), REPORT]);
        }
        let dropped = [(sy::EV_SYN, sy::SYN_DROPPED, 0), contact(-1)];
        assert_eq!(feed(&mut decoder, &dropped), []);
        let raw = Raw {
            kind: sy::EV_SYN,
            code: sy::SYN_REPORT,
            value: 0,
        };
        assert_eq!(decoder.event(raw, &mut |_| {}), Lost::Some);

        // The finger moved; one button is up; another finger came.
        let mut state = State {
            down: Bits::default().with(&[61]),
            slots: vec![(Some(7), [600, 500]), (Some(8), [0, 0])],
            slot: 1,
        };
        let mut told = Vec::new();
        decoder.settle(&state, &mut |input| told.push(input));
        let released = Input::Button(ButtonEvent::Release(60));
        assert_eq!(told, [released, touch(Phase::Move, 60, 50)]);
        // Events go on in the slot the device is at.
        assert_eq!(feed(&mut decoder, &[x(100), REPORT]), []);

        // And when it is gone, everything is.
        state = State::default();
        told.clear();
        decoder.settle(&state, &mut |input| told.push(input));
        let released = Input::Button(ButtonEvent::Release(61));
        assert_eq!(told, [released, touch(Phase::Up, 60, 50)]);
    }
}
