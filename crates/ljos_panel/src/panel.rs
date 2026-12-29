//! The panel: a screen, the inputs beside it, and the loop that runs a
//! program on them.

use std::cell::{Cell, RefCell};
use std::fmt;
use std::io;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use ljos_bare::{Display, Host, HostStats, Program, Seams};
use ljos_runtime::{Clock, SystemClock, Time};
use thiserror::Error;

use crate::inputs::Inputs;
use crate::screen::{self, DeviceError};
use crate::wait::{Alarm, Fingers, Knobs, MAILBOX, Seat, Shared, Sleep};

/// Where the kernel puts the input devices.
const INPUT: &str = "/dev/input";

/// Lines drawn before they are written to the screen. More would keep a
/// larger buffer for no fewer pixels; a machine with a screen of its own
/// has caches that this many lines of any panel stay within.
const BAND_ROWS: u16 = 32;

/// Why there is no panel.
#[derive(Debug, Error)]
#[non_exhaustive]
pub enum PanelError {
    /// No device of the machine's is a screen: each there is, and why.
    #[error("no screen was found{}", listed(.0))]
    NoScreen(Vec<(PathBuf, DeviceError)>),
    /// The device that was named is no screen.
    #[error("{} is no screen: {error}", path.display())]
    Screen {
        path: PathBuf,
        #[source]
        error: DeviceError,
    },
    /// The display has no pixel to show a program on.
    #[error("the display has no pixels: it is {width} by {height}")]
    NoPixels { width: u16, height: u16 },
    /// The input devices cannot be waited for.
    #[error("the input devices of {} cannot be watched: {error}", path.display())]
    Input {
        path: PathBuf,
        #[source]
        error: io::Error,
    },
    /// The process can make nothing to wait on.
    #[error("a wait cannot be set up: {0}")]
    Wait(#[source] io::Error),
    /// The process has a panel already, whose program has the messages.
    #[error("this process has a panel already")]
    Second,
}

fn listed(refused: &[(PathBuf, DeviceError)]) -> String {
    if refused.is_empty() {
        return ": there is no /dev/dri/card* and no /dev/fb*".to_owned();
    }
    let each = refused
        .iter()
        .map(|(path, why)| format!("\n  {}: {why}", path.display()));
    each.collect()
}

/// A screen with no window system, and the inputs beside it.
pub struct Panel {
    display: Box<dyn Display>,
    inputs: Shared,
    clock: SystemClock,
    seat: Seat,
}

impl fmt::Debug for Panel {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Panel")
            .field("size", &self.display.size())
            .field("inputs", &self.inputs)
            .finish_non_exhaustive()
    }
}

impl Panel {
    /// The machine's first screen, and every input device it has or is
    /// given later.
    ///
    /// # Errors
    /// There is none this user can open, or another program shows on it.
    pub fn open() -> Result<Self, PanelError> {
        Self::over(Box::new(screen::first().map_err(PanelError::NoScreen)?))?
            .with_input_from(Path::new(INPUT))
    }

    /// The screen of the device at `path` (`/dev/dri/card1`, `/dev/fb0`),
    /// and every input device.
    ///
    /// # Errors
    /// It is no screen, cannot be opened, or another program shows on it.
    pub fn open_on(path: &Path) -> Result<Self, PanelError> {
        let screen = screen::open(path).map_err(|error| PanelError::Screen {
            path: path.to_owned(),
            error,
        })?;
        Self::over(Box::new(screen))?.with_input_from(Path::new(INPUT))
    }

    /// A display of the caller's, with no input: one on a bus of its own
    /// that has no driver in the kernel, or memory to measure with.
    ///
    /// # Errors
    /// The display has no pixels, or the process has a panel already or is
    /// out of descriptors.
    pub fn over(display: Box<dyn Display>) -> Result<Self, PanelError> {
        let (width, height) = display.size();
        if width == 0 || height == 0 {
            return Err(PanelError::NoPixels { width, height });
        }
        let seat = Seat::take()
            .map_err(PanelError::Wait)?
            .ok_or(PanelError::Second)?;
        Ok(Self {
            display,
            inputs: Rc::new(RefCell::new(Inputs::none())),
            clock: SystemClock::new(),
            seat,
        })
    }

    /// With the input devices of `dir`, in the place of those it has. A
    /// directory that is not there has none.
    ///
    /// # Errors
    /// The directory cannot be watched for devices that come.
    pub fn with_input_from(self, dir: &Path) -> Result<Self, PanelError> {
        let inputs = Inputs::of(dir, self.size()).map_err(|error| PanelError::Input {
            path: dir.to_owned(),
            error,
        })?;
        self.inputs.replace(inputs);
        Ok(self)
    }

    /// Pixels across and down.
    pub fn size(&self) -> (u16, u16) {
        self.display.size()
    }

    /// The clock the panel waits by, for the program's engine.
    pub fn clock(&self) -> Rc<dyn Clock> {
        Rc::new(self.clock)
    }

    pub fn now(&self) -> Time {
        self.clock.now()
    }

    /// The input devices that could not be opened, each with why, in one
    /// line: a user outside the group `input` has a screen that hears
    /// nothing.
    pub fn refused_inputs(&self) -> Vec<String> {
        let inputs = self.inputs.borrow();
        let refused = inputs.refused().iter();
        refused
            .map(|(path, why)| format!("{}: {why}", path.display()))
            .collect()
    }

    /// Runs `program`, for good.
    pub fn run(mut self, program: &mut dyn Program) -> ! {
        loop {
            self.run_while(program, |_| true);
        }
    }

    /// Runs `program` until `keep` says no. It is asked before each wait,
    /// with what the loop has done since this call.
    pub fn run_while(
        &mut self,
        program: &mut dyn Program,
        keep: impl FnMut(&HostStats) -> bool,
    ) -> HostStats {
        let (width, height) = self.size();
        let rows = height.clamp(1, BAND_ROWS);
        let mut buffer = vec![0; usize::from(width) * usize::from(rows)];
        let at = Rc::new(Cell::new(None));
        let mut timer = Alarm {
            clock: self.clock,
            at: Rc::clone(&at),
        };
        let mut wait = Sleep {
            seat: &self.seat,
            inputs: Rc::clone(&self.inputs),
            clock: self.clock,
            at,
        };
        let (mut touch, mut buttons) = (
            Fingers(Rc::clone(&self.inputs)),
            Knobs(Rc::clone(&self.inputs)),
        );
        let seams = Seams {
            display: &mut *self.display,
            timer: &mut timer,
            wait: &mut wait,
            touch: Some(&mut touch),
            buttons: Some(&mut buttons),
        };
        let mut host = Host::new(seams, &MAILBOX, &mut buffer)
            .expect("a display with pixels has a line the buffer holds");
        host.run_while(program, keep);
        host.stats()
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::io::Write as _;
    use std::rc::Rc;
    use std::sync::{Mutex, MutexGuard, PoisonError};
    use std::time::Duration;

    use ljos_bare::{Band, ButtonEvent, Display, Input, LineDamage, Message, Program};
    use ljos_runtime::Time;
    use rustix::pipe::{PipeFlags, pipe_with};

    use super::{Panel, PanelError};
    use crate::evdev::Device;
    use crate::evdev::tests::{key_bytes, two_buttons};
    use crate::wait::MAILBOX;

    /// A process has one panel, and its tests run at once.
    fn alone() -> MutexGuard<'static, ()> {
        static ONE: Mutex<()> = Mutex::new(());
        ONE.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Four pixels wide, and keeps what it is sent.
    #[derive(Clone, Debug)]
    struct Memory {
        height: u16,
        sent: Rc<RefCell<Vec<u16>>>,
    }

    impl Memory {
        fn of(height: u16) -> Self {
            Self {
                height,
                sent: Rc::default(),
            }
        }
    }

    impl Default for Memory {
        fn default() -> Self {
            Self::of(70)
        }
    }

    impl Display for Memory {
        fn size(&self) -> (u16, u16) {
            (4, self.height)
        }

        fn flush(&mut self, _: Band, pixels: &[u16]) {
            self.sent.borrow_mut().extend(pixels);
        }
    }

    /// Notes what it is told, and draws the count of it.
    #[derive(Debug, Default)]
    struct Notes {
        inputs: Vec<Input>,
        messages: Vec<u32>,
        due: Option<Time>,
        ran: Vec<Time>,
        changed: bool,
    }

    impl Program for Notes {
        fn input(&mut self, _: Time, input: Input) {
            self.inputs.push(input);
        }

        fn message(&mut self, _: Time, message: u32) {
            self.messages.push(message);
            self.changed = true;
        }

        fn advance(&mut self, now: Time) {
            if self.due.is_some_and(|due| due <= now) {
                self.due = None;
                self.ran.push(now);
            }
        }

        fn next_deadline(&self) -> Option<Time> {
            self.due
        }

        fn damage(&mut self, lines: &mut LineDamage) {
            if std::mem::take(&mut self.changed) {
                lines.add(0, 70);
            }
        }

        fn draw(&mut self, _: Band, _: u16, pixels: &mut [u16]) {
            pixels.fill(self.messages.len() as u16);
        }
    }

    /// The wait is one: it ends once for the message, and what it draws is
    /// every line of the display.
    #[test]
    fn a_message_from_another_thread_ends_the_wait() {
        let _alone = alone();
        let memory = Memory::default();
        let mut panel = Panel::over(Box::new(memory.clone())).unwrap();
        let mut notes = Notes::default();
        let sender = std::thread::spawn(|| {
            std::thread::sleep(Duration::from_millis(50));
            MAILBOX.send(Message::App(7)).unwrap();
        });
        let stats = panel.run_while(&mut notes, |stats| stats.frames == 0);
        sender.join().unwrap();
        assert_eq!(notes.messages, [7]);
        assert_eq!((stats.wakes, stats.empty_wakes), (1, 0));
        assert_eq!(*memory.sent.borrow(), [1; 4 * 70]);
    }

    /// Fewer lines than the buffer has on a taller one: each is sent once.
    #[test]
    fn a_display_of_one_line_is_drawn_whole() {
        let _alone = alone();
        let memory = Memory::of(1);
        let mut panel = Panel::over(Box::new(memory.clone())).unwrap();
        MAILBOX.send(Message::App(7)).unwrap();
        let mut notes = Notes::default();
        let stats = panel.run_while(&mut notes, |stats| stats.frames == 0);
        assert_eq!(stats.lines, 1);
        assert_eq!(*memory.sent.borrow(), [1; 4]);
    }

    #[test]
    fn a_deadline_ends_the_wait_when_it_is_due() {
        let _alone = alone();
        let mut panel = Panel::over(Box::new(Memory::default())).unwrap();
        let due = panel.now().saturating_add(Duration::from_millis(30));
        let mut notes = Notes {
            due: Some(due),
            ..Notes::default()
        };
        let stats = panel.run_while(&mut notes, |stats| stats.timer_wakes == 0);
        assert!(notes.ran[0] >= due, "{:?} {due:?}", notes.ran);
        assert_eq!((stats.wakes, stats.empty_wakes), (1, 0));
    }

    #[test]
    fn a_device_is_heard_until_it_is_unplugged() {
        let _alone = alone();
        let mut panel = Panel::over(Box::new(Memory::default())).unwrap();
        let (read, write) = pipe_with(PipeFlags::NONBLOCK | PipeFlags::CLOEXEC).unwrap();
        let device = Device::over(read, two_buttons());
        panel.inputs.borrow_mut().add("event0", device);
        let mut device = std::fs::File::from(write);
        let button = |event| Input::Button(event);

        device.write_all(&key_bytes(60, 1)).unwrap();
        let mut notes = Notes::default();
        let stats = panel.run_while(&mut notes, |stats| stats.input_wakes == 0);
        assert_eq!(notes.inputs, [button(ButtonEvent::Press(60))]);
        assert_eq!((stats.wakes, stats.empty_wakes), (1, 0));

        // Its button is let go of with it, and the wait goes on without it.
        drop(device);
        panel.run_while(&mut notes, |stats| stats.input_wakes == 0);
        assert_eq!(notes.inputs[1..], [button(ButtonEvent::Release(60))]);
        notes.due = Some(panel.now().saturating_add(Duration::from_millis(10)));
        let stats = panel.run_while(&mut notes, |stats| stats.timer_wakes == 0);
        assert_eq!(stats.wakes, 1);
    }

    #[test]
    fn a_process_has_one_panel() {
        let _alone = alone();
        let panel = Panel::over(Box::new(Memory::default())).unwrap();
        let second = Panel::over(Box::new(Memory::default()));
        assert!(matches!(second, Err(PanelError::Second)));
        drop(panel);
        assert!(Panel::over(Box::new(Memory::default())).is_ok());
    }

    #[test]
    fn a_display_with_no_pixels_is_refused() {
        #[derive(Debug)]
        struct Flat(u16, u16);

        impl Display for Flat {
            fn size(&self) -> (u16, u16) {
                (self.0, self.1)
            }

            fn flush(&mut self, _: Band, _: &[u16]) {}
        }

        let _alone = alone();
        for (width, height) in [(0, 70), (4, 0)] {
            let told = Panel::over(Box::new(Flat(width, height))).unwrap_err();
            assert_eq!(
                told.to_string(),
                format!("the display has no pixels: it is {width} by {height}")
            );
        }
        assert!(Panel::over(Box::new(Flat(4, 1))).is_ok());
    }

    #[test]
    fn a_device_that_is_no_screen_is_named() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("card0");
        std::fs::write(&file, "").unwrap();
        let told = Panel::open_on(&file).unwrap_err().to_string();
        assert_eq!(
            told,
            format!("{} is no screen: it shows no picture", file.display())
        );
    }

    /// On a real device, which a test cannot take from whoever sits at the
    /// machine: `modprobe vkms` makes one that shows nowhere, and
    /// `LJOS_PANEL_TEST_DEVICE=/dev/dri/card2` names it.
    #[test]
    #[ignore = "needs a DRM or framebuffer device of its own"]
    fn a_program_is_shown_on_a_device() {
        let _alone = alone();
        let device = std::env::var_os("LJOS_PANEL_TEST_DEVICE").expect("LJOS_PANEL_TEST_DEVICE");
        let mut panel = Panel::open_on(device.as_ref()).unwrap();
        let (width, height) = panel.size();
        assert!(width > 0 && height > 0);
        MAILBOX.send(Message::App(1)).unwrap();
        let mut notes = Notes::default();
        let stats = panel.run_while(&mut notes, |stats| stats.frames == 0);
        assert_eq!(stats.lines, u32::from(height.min(70)));
    }
}
