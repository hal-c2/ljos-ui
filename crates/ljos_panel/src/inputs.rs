//! The input devices a machine has, as they come and go, and what they
//! said that the program has not read yet.

use std::collections::VecDeque;
use std::ffi::{OsStr, OsString};
use std::io;
use std::mem::MaybeUninit;
use std::os::fd::{AsFd, BorrowedFd, OwnedFd};
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};

use ljos_bare::{ButtonEvent, Input, Phase, Source, TouchEvent};
use rustix::event::{PollFd, PollFlags, Timespec, poll};
use rustix::fs::inotify::{self, CreateFlags, ReadFlags, WatchFlags};
use rustix::io::Errno;

use crate::evdev::{Device, Read};

/// Every device of a directory that has something for a program.
#[derive(Debug)]
pub struct Inputs {
    dir: PathBuf,
    /// Tells of devices that come. None without the directory: the machine
    /// has no input.
    watch: Option<OwnedFd>,
    size: (u16, u16),
    devices: Vec<Plugged>,
    refused: Vec<(PathBuf, io::Error)>,
    said: Said,
}

#[derive(Debug)]
struct Plugged {
    name: OsString,
    device: Device,
}

/// What was said, in order, until it is read.
#[derive(Debug, Default)]
struct Said {
    touches: VecDeque<TouchEvent>,
    buttons: VecDeque<ButtonEvent>,
    /// The device whose finger is down. A program is told of one finger.
    finger: Option<OsString>,
}

impl Said {
    fn take(&mut self, by: &OsStr, input: Input) {
        let touch = match input {
            Input::Button(event) => return self.buttons.push_back(event),
            Input::Touch(event) => event,
        };
        match (touch.phase, &self.finger) {
            (Phase::Down, None) => self.finger = Some(by.to_owned()),
            (Phase::Up, Some(of)) if of == by => self.finger = None,
            (Phase::Move, Some(of)) if of == by => {}
            _ => return,
        }
        match self.touches.back_mut() {
            // Where a finger was between two frames is not drawn.
            Some(last) if last.phase == Phase::Move && touch.phase == Phase::Move => *last = touch,
            _ => self.touches.push_back(touch),
        }
    }
}

/// What ended a wait.
#[derive(Debug, Default)]
pub struct Woken {
    /// The descriptor beside the devices has something to read.
    pub other: bool,
    watch: bool,
    /// The places in the list of the devices that have.
    devices: Vec<usize>,
}

impl Inputs {
    /// No input at all.
    pub fn none() -> Self {
        Self {
            dir: PathBuf::new(),
            watch: None,
            size: (0, 0),
            devices: Vec::new(),
            refused: Vec::new(),
            said: Said::default(),
        }
    }

    /// The devices `dir` has now and those it is given later, for a screen
    /// of `size`.
    ///
    /// # Errors
    /// The directory is there and cannot be watched.
    pub fn of(dir: &Path, size: (u16, u16)) -> io::Result<Self> {
        let watch = inotify::init(CreateFlags::CLOEXEC | CreateFlags::NONBLOCK)?;
        // A device is given to its group after it is made, which is when
        // it can be opened.
        let of = WatchFlags::CREATE
            | WatchFlags::MOVED_TO
            | WatchFlags::ATTRIB
            | WatchFlags::DELETE
            | WatchFlags::ONLYDIR;
        let watch = match inotify::add_watch(&watch, dir, of) {
            Ok(_) => Some(watch),
            Err(Errno::NOENT) => None,
            Err(errno) => return Err(errno.into()),
        };
        let mut inputs = Self {
            dir: dir.to_owned(),
            watch,
            size,
            ..Self::none()
        };
        // After the watch: a device that comes in between is seen twice,
        // not missed.
        inputs.look();
        Ok(inputs)
    }

    /// The devices that could not be opened, and why.
    pub fn refused(&self) -> &[(PathBuf, io::Error)] {
        &self.refused
    }

    pub fn touch(&mut self) -> Option<TouchEvent> {
        self.said.touches.pop_front()
    }

    pub fn button(&mut self) -> Option<ButtonEvent> {
        self.said.buttons.pop_front()
    }

    /// The kinds of input there is something to read of.
    pub fn ready(&self) -> impl Iterator<Item = Source> {
        let touch = (!self.said.touches.is_empty()).then_some(Source::Touch);
        let buttons = (!self.said.buttons.is_empty()).then_some(Source::Buttons);
        touch.into_iter().chain(buttons)
    }

    /// Sleeps until a device, or `other`, has something to read, a device
    /// comes, `timeout` is over, or a signal is handled.
    pub fn sleep(&self, other: BorrowedFd<'_>, timeout: Option<&Timespec>) -> io::Result<Woken> {
        let on = |fd| PollFd::from_borrowed_fd(fd, PollFlags::IN);
        let mut fds: Vec<_> = [other]
            .into_iter()
            .chain(self.devices.iter().map(|plugged| plugged.device.fd()))
            .chain(self.watch.iter().map(AsFd::as_fd))
            .map(on)
            .collect();
        match poll(&mut fds, timeout) {
            Ok(_) => {}
            Err(Errno::INTR) => return Ok(Woken::default()),
            Err(errno) => return Err(errno.into()),
        }
        let has = |fd: &PollFd<'_>| !fd.revents().is_empty();
        let devices = &fds[1..=self.devices.len()];
        Ok(Woken {
            other: has(&fds[0]),
            watch: fds.get(1 + devices.len()).is_some_and(has),
            devices: (0..devices.len()).filter(|&at| has(&devices[at])).collect(),
        })
    }

    /// Reads what the devices of `woken` have, and opens those that came.
    pub fn read(&mut self, woken: &Woken) {
        // From the last, so that one that is gone moves none before it.
        for &at in woken.devices.iter().rev() {
            let Plugged { name, device } = &mut self.devices[at];
            if device.read(&mut |input| self.said.take(name, input)) == Read::Gone {
                self.devices.remove(at);
            }
        }
        // After the devices: one that went and came back has its old
        // self's fingers lifted first.
        if woken.watch {
            self.changed();
        }
    }

    /// Reads what changed in the directory.
    fn changed(&mut self) {
        let Some(watch) = self.watch.take() else {
            return;
        };
        let mut space = [MaybeUninit::uninit(); 4096];
        let mut reader = inotify::Reader::new(&watch, &mut space);
        // Until there is no more, or no more can be read.
        while let Ok(event) = reader.next() {
            let what = event.events();
            if what.contains(ReadFlags::QUEUE_OVERFLOW) {
                self.look();
            }
            let Some(name) = event.file_name() else {
                continue;
            };
            let name = OsStr::from_bytes(name.to_bytes());
            if what.contains(ReadFlags::DELETE) {
                // An open device says itself that it is gone.
                self.forgive(name);
            } else {
                self.plug(
                    name,
                    what.intersects(ReadFlags::CREATE | ReadFlags::MOVED_TO),
                );
            }
        }
        self.watch = Some(watch);
    }

    /// Opens every device that is there and not open.
    fn look(&mut self) {
        let mut names: Vec<_> = std::fs::read_dir(&self.dir)
            .into_iter()
            .flatten()
            .flatten()
            .map(|entry| entry.file_name())
            .collect();
        names.sort();
        for name in names {
            self.plug(&name, false);
        }
    }

    /// Opens the device `name`; a `new` one also where one of that name is
    /// open, which is then gone.
    fn plug(&mut self, name: &OsStr, new: bool) {
        // Beside `event3` there are `mouse1` and `js0`, the same devices
        // said another way, and directories of links to them.
        if !name.as_bytes().starts_with(b"event") {
            return;
        }
        if let Some(at) = self.devices.iter().position(|open| open.name == name) {
            if !new {
                return;
            }
            let Plugged { name, mut device } = self.devices.remove(at);
            device.unplug(&mut |input| self.said.take(&name, input));
        }
        self.forgive(name);
        let path = self.dir.join(name);
        match Device::open(&path, self.size) {
            Ok(Some(device)) => self.devices.push(Plugged {
                name: name.to_owned(),
                device,
            }),
            Ok(None) => {}
            // Gone again.
            Err(why) if why.kind() == io::ErrorKind::NotFound => {}
            Err(why) => self.refused.push((path, why)),
        }
    }

    fn forgive(&mut self, name: &OsStr) {
        self.refused
            .retain(|(path, _)| path.file_name() != Some(name));
    }

    /// Adds a device whose events come from elsewhere than the directory.
    #[cfg(test)]
    pub fn add(&mut self, name: &str, device: Device) {
        self.devices.push(Plugged {
            name: name.into(),
            device,
        });
    }
}

#[cfg(test)]
mod tests {
    use std::ffi::OsStr;
    use std::os::fd::AsFd;

    use ljos_bare::{Input, Phase, TouchEvent};
    use rustix::event::{EventfdFlags, Timespec, eventfd};

    use super::{Inputs, Said};

    /// A plain file is no input device, which is how one that comes is
    /// seen here without one.
    #[test]
    fn a_device_that_comes_later_is_found() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("event0"), "").unwrap();
        std::fs::write(dir.path().join("mouse0"), "").unwrap();
        let mut inputs = Inputs::of(dir.path(), (10, 10)).unwrap();
        let names = |inputs: &Inputs| -> Vec<_> {
            let refused = inputs.refused().iter();
            refused
                .map(|(path, _)| path.file_name().unwrap().to_owned())
                .collect()
        };
        assert_eq!(names(&inputs), ["event0"]);

        let never = eventfd(0, EventfdFlags::CLOEXEC).unwrap();
        // Long enough for a machine under load; it ends at the change.
        let minute = Timespec {
            tv_sec: 60,
            tv_nsec: 0,
        };
        std::fs::write(dir.path().join("event1"), "").unwrap();
        std::fs::remove_file(dir.path().join("event0")).unwrap();
        while names(&inputs) != ["event1"] {
            let woken = inputs.sleep(never.as_fd(), Some(&minute)).unwrap();
            assert!(woken.watch && !woken.other, "{:?}", names(&inputs));
            inputs.read(&woken);
        }
    }

    #[test]
    fn a_machine_with_no_input_devices_has_no_input() {
        let dir = tempfile::tempdir().unwrap();
        let inputs = Inputs::of(&dir.path().join("input"), (10, 10)).unwrap();
        assert!(inputs.watch.is_none() && inputs.refused().is_empty());
    }

    #[test]
    fn one_finger_is_down_at_a_time() {
        let mut said = Said::default();
        let mut touch = |by: &str, phase, x| {
            let event = TouchEvent { phase, x, y: 0 };
            said.take(OsStr::new(by), Input::Touch(event));
        };
        touch("event0", Phase::Down, 1);
        touch("event1", Phase::Down, 2);
        touch("event0", Phase::Move, 3);
        touch("event1", Phase::Move, 4);
        touch("event0", Phase::Move, 5);
        touch("event1", Phase::Up, 6);
        touch("event0", Phase::Up, 7);
        touch("event1", Phase::Down, 8);
        let told: Vec<_> = said.touches.iter().map(|t| (t.phase, t.x)).collect();
        assert_eq!(
            told,
            [
                (Phase::Down, 1),
                // The moves of one wait are the last of them.
                (Phase::Move, 5),
                (Phase::Up, 7),
                (Phase::Down, 8)
            ]
        );
    }
}
