//! Ljós on a Linux machine with a screen and no window system: the `panel`
//! tier (docs/research/17-size-tiers.md §2.1).
//!
//! The program is the one a microcontroller runs, a [`ljos_bare::Program`]
//! (`ljos_bare_ui`'s `Screen`), and [`Panel`] gives it what a board gives
//! it there: a display on the kernel's own interface to screens (DRM, or a
//! framebuffer where there is no DRM), touch and buttons from the input
//! devices (evdev), and one wait that ends when an input, a message or the
//! program's next deadline is due. Nothing polls (rule 6).
//!
//! ```no_run
//! # fn load(_: std::rc::Rc<dyn ljos_runtime::Clock>, _: ljos_runtime::Time, _: (u16, u16))
//! #     -> Box<dyn ljos_bare::Program> { unimplemented!() }
//! # fn main() -> Result<(), ljos_panel::PanelError> {
//! let panel = ljos_panel::Panel::open()?;
//! // The engine's clock is the panel's, so a deadline means the same to
//! // both: `engine.set_clock(panel.clock())`.
//! let mut screen = load(panel.clock(), panel.now(), panel.size());
//! panel.run(&mut *screen)
//! # }
//! ```
//!
//! # What it needs
//!
//! The screen's device (`/dev/dri/card*`, or `/dev/fb*`) and the input
//! devices (`/dev/input/event*`), which a distribution gives to the groups
//! `video` and `input`. One program has the display at a time: one started
//! while a desktop or another such program shows on it is refused
//! ([`DeviceError::Taken`]), on that display's framebuffer too. The kernel
//! keeps no owner of a framebuffer that no DRM driver made: on one of those
//! only the programs of this crate see each other. A framebuffer is looked
//! at when it is opened, not held: a desktop started later on its display
//! takes the display, and shows in the program's place until it ends. An
//! input device that is
//! plugged in later is found then, the first one too.
//!
//! It leaves the virtual terminal alone. What a login prompt or the
//! kernel's console writes is not shown while a program has a DRM display;
//! over a framebuffer it is, so a machine made for one program starts it as
//! a service in the prompt's place, and its kernel with
//! `vt.global_cursor_default=0`.
//!
//! A program of one's own that tells buttons apart has a key's number in
//! [`ljos_bare::ButtonEvent`]: its code in the kernel's
//! `input-event-codes.h`.
//!
//! The picture is not turned: a panel mounted on its side shows the program
//! on its side.
//!
//! # From another thread
//!
//! [`MAILBOX`] takes a message for the program from any thread, and ends
//! the wait: `ljos_panel::MAILBOX.send(Message::App(1))`.

#![cfg(target_os = "linux")]

// Linked for the critical section of std that it gives `ljos_bare`, which
// guards [`MAILBOX`].
use critical_section as _;

mod drm;
mod evdev;
mod fbdev;
mod inputs;
mod map;
mod panel;
mod pixels;
mod screen;
mod sys;
mod wait;

pub use panel::{Panel, PanelError};
pub use screen::DeviceError;
pub use wait::{MAILBOX, MESSAGES};
