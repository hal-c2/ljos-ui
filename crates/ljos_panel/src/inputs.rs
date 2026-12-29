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

/// What is watched for in a directory on the way to the devices': the next
/// one on the way, and its own end.
const WAY: WatchFlags = WatchFlags::CREATE
    .union(WatchFlags::MOVED_TO)
    .union(WatchFlags::MOVE_SELF)
    .union(WatchFlags::ONLYDIR);

/// What is watched for in the devices' own. A device is given to its group
/// after it is made, which is when it can be opened.
const DEVICES: WatchFlags = WAY.union(WatchFlags::ATTRIB).union(WatchFlags::DELETE);

/// Every device of a directory that has something for a program.
#[derive(Debug)]
pub struct Inputs {
    dir: PathBuf,
    /// Tells of devices that come. None only of [`Inputs::none`].
    watch: Option<Watch>,
    size: (u16, u16),
    devices: Vec<Plugged>,
    refused: Vec<(PathBuf, io::Error)>,
    said: Said,
}

/// The watch over the directory. While that is not there, as on a machine
/// whose first input device is plugged in later, it is over the nearest one
/// above it that is.
#[derive(Debug)]
struct Watch {
    file: OwnedFd,
    /// What the kernel calls the watch. One that was set before may have
    /// left events.
    id: i32,
    /// The name on the way to the directory that is missing in the one
    /// that is watched. None when that is the directory.
    missing: Option<OsString>,
    /// Whether it could not be set where it belongs: what it would tell of
    /// may be missed, so it is tried again whenever anything is read.
    unset: bool,
}

impl Watch {
    fn over(dir: &Path) -> io::Result<Self> {
        let file = inotify::init(CreateFlags::CLOEXEC | CreateFlags::NONBLOCK)?;
        let (id, missing) = nearest(&file, dir)?;
        Ok(Self {
            file,
            id,
            missing,
            unset: false,
        })
    }

    /// Sets the watch again, after something on the way came or went.
    fn again(&mut self, dir: &Path) -> io::Result<()> {
        let before = self.id;
        self.unset = true;
        // The one there is stays until there is another. A directory that is
        // watched already keeps its watch.
        (self.id, self.missing) = nearest(&self.file, dir)?;
        self.unset = false;
        if self.id != before {
            // Refused where the directory that was watched is gone: its
            // watch went with it.
            let _ = inotify::remove_watch(&self.file, before);
        }
        Ok(())
    }
}

/// Watches `dir`, or the nearest directory above it that is there: the
/// watch, and the name that is missing in that one.
fn nearest(file: &OwnedFd, dir: &Path) -> io::Result<(i32, Option<OsString>)> {
    'way: loop {
        let mut missing: Option<&Path> = None;
        for at in dir.ancestors() {
            let what = if missing.is_none() { DEVICES } else { WAY };
            match inotify::add_watch(file, at, what) {
                Ok(id) => {
                    let Some(missing) = missing else {
                        return Ok((id, None));
                    };
                    // Made between the two calls, which nothing tells of.
                    if missing.is_dir() {
                        inotify::remove_watch(file, id)?;
                        continue 'way;
                    }
                    let name = missing.file_name().unwrap_or_default();
                    return Ok((id, Some(name.to_owned())));
                }
                // A file may be where a directory will be.
                Err(Errno::NOENT | Errno::NOTDIR) => missing = Some(at),
                Err(errno) => return Err(errno.into()),
            }
        }
        return Err(Errno::NOENT.into());
    }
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
    /// of `size`. `dir` may come later too.
    ///
    /// # Errors
    /// The directory, or without it the nearest one above it, cannot be
    /// watched.
    pub fn of(dir: &Path, size: (u16, u16)) -> io::Result<Self> {
        let mut inputs = Self {
            dir: dir.to_owned(),
            watch: Some(Watch::over(dir)?),
            size,
            ..Self::none()
        };
        // After the watch: a device that comes in between is seen twice,
        // not missed.
        inputs.look();
        Ok(inputs)
    }

    /// The devices that could not be opened, and why; the directory, if it
    /// can no longer be watched.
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
            .chain(self.watch.iter().map(|watch| watch.file.as_fd()))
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
        if woken.watch || self.watch.as_ref().is_some_and(|watch| watch.unset) {
            self.changed();
        }
    }

    /// Reads what changed in the directory, or on the way to it.
    fn changed(&mut self) {
        let Some(mut watch) = self.watch.take() else {
            return;
        };
        // Whether the directory is another than it was, or none.
        let mut moved = watch.unset;
        let mut space = [MaybeUninit::uninit(); 4096];
        let mut reader = inotify::Reader::new(&watch.file, &mut space);
        // Until there is no more, or no more can be read.
        while let Ok(event) = reader.next() {
            let what = event.events();
            // More came than the kernel keeps: any of it may be lost.
            if what.contains(ReadFlags::QUEUE_OVERFLOW) {
                moved = true;
            }
            if event.wd() != watch.id {
                continue;
            }
            if what.intersects(ReadFlags::IGNORED | ReadFlags::MOVE_SELF) {
                moved = true;
            }
            let Some(name) = event.file_name() else {
                continue;
            };
            let name = OsStr::from_bytes(name.to_bytes());
            if let Some(missing) = &watch.missing {
                moved |= name == missing;
            } else if what.contains(ReadFlags::DELETE) {
                // An open device says itself that it is gone.
                self.forgive(name);
            } else {
                self.plug(name);
            }
        }
        if moved {
            self.refused.clear();
            if let Err(why) = watch.again(&self.dir) {
                self.refused.push((self.dir.clone(), why));
            }
            // After the watch, as at the start.
            self.look();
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
            self.plug(&name);
        }
    }

    /// Opens the device `name`, unless it is open. One of that name that is
    /// another device is gone.
    fn plug(&mut self, name: &OsStr) {
        // Beside `event3` there are `mouse1` and `js0`, the same devices
        // said another way, and directories of links to them.
        if !name.as_bytes().starts_with(b"event") {
            return;
        }
        let path = self.dir.join(name);
        if let Some(at) = self.devices.iter().position(|open| open.name == name) {
            // The event that tells of a device may come after it was found.
            if self.devices[at].device.is_at(&path) {
                return;
            }
            let Plugged { name, mut device } = self.devices.remove(at);
            device.unplug(&mut |input| self.said.take(&name, input));
        }
        self.forgive(name);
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
    use std::ffi::{OsStr, OsString};
    use std::fs::File;
    use std::os::fd::AsFd;

    use ljos_bare::{Input, Phase, TouchEvent};
    use rustix::event::{EventfdFlags, Timespec, eventfd};

    use super::{Inputs, Said, Woken};
    use crate::evdev::Device;
    use crate::evdev::tests::two_buttons;

    /// The files that were opened as devices. A plain file is none, which
    /// is how one that comes is seen here without one.
    fn names(inputs: &Inputs) -> Vec<OsString> {
        let refused = inputs.refused().iter();
        refused
            .map(|(path, _)| path.file_name().unwrap().to_owned())
            .collect()
    }

    /// Sleeps and reads until the files are `expected`.
    fn wait_for(inputs: &mut Inputs, expected: &str) {
        let never = eventfd(0, EventfdFlags::CLOEXEC).unwrap();
        // Long enough for a machine under load; it ends at the change.
        let minute = Timespec {
            tv_sec: 60,
            tv_nsec: 0,
        };
        while names(inputs) != [expected] {
            let woken = inputs.sleep(never.as_fd(), Some(&minute)).unwrap();
            assert!(woken.watch && !woken.other, "{:?}", names(inputs));
            inputs.read(&woken);
        }
    }

    #[test]
    fn a_device_that_comes_later_is_found() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("event0"), "").unwrap();
        std::fs::write(dir.path().join("mouse0"), "").unwrap();
        let mut inputs = Inputs::of(dir.path(), (10, 10)).unwrap();
        assert_eq!(names(&inputs), ["event0"]);
        std::fs::write(dir.path().join("event1"), "").unwrap();
        std::fs::remove_file(dir.path().join("event0")).unwrap();
        wait_for(&mut inputs, "event1");
    }

    /// The directory is made with the first device and goes with the last.
    #[test]
    fn a_directory_that_comes_later_is_found_each_time() {
        let dir = tempfile::tempdir().unwrap();
        let input = dir.path().join("dev/input");
        let mut inputs = Inputs::of(&input, (10, 10)).unwrap();
        assert!(inputs.devices.is_empty() && inputs.refused().is_empty());

        std::fs::create_dir_all(&input).unwrap();
        std::fs::write(input.join("event0"), "").unwrap();
        wait_for(&mut inputs, "event0");

        std::fs::remove_dir_all(&input).unwrap();
        std::fs::create_dir(&input).unwrap();
        std::fs::write(input.join("event1"), "").unwrap();
        wait_for(&mut inputs, "event1");

        std::fs::rename(&input, dir.path().join("elsewhere")).unwrap();
        std::fs::create_dir(&input).unwrap();
        std::fs::write(input.join("event2"), "").unwrap();
        wait_for(&mut inputs, "event2");
    }

    #[test]
    fn a_file_in_the_way_of_the_directory_is_waited_out() {
        let dir = tempfile::tempdir().unwrap();
        let way = dir.path().join("dev");
        let input = way.join("input");
        std::fs::write(&way, "").unwrap();
        let mut inputs = Inputs::of(&input, (10, 10)).unwrap();
        assert!(inputs.refused().is_empty());

        std::fs::remove_file(&way).unwrap();
        std::fs::create_dir_all(&input).unwrap();
        std::fs::write(input.join("event0"), "").unwrap();
        wait_for(&mut inputs, "event0");
    }

    /// Nothing tells of the directory then, so it is looked for again when
    /// anything else is read.
    #[test]
    fn a_watch_that_cannot_be_set_is_tried_again() {
        let dir = tempfile::tempdir().unwrap();
        let way = dir.path().join("dev");
        let input = way.join("input");
        std::fs::create_dir_all(&input).unwrap();
        let mut inputs = Inputs::of(&input, (10, 10)).unwrap();

        std::fs::remove_dir_all(&way).unwrap();
        // A link to itself leads nowhere, which is no missing directory.
        std::os::unix::fs::symlink(&way, &way).unwrap();
        inputs.changed();
        assert_eq!(names(&inputs), ["input"]);

        std::fs::remove_file(&way).unwrap();
        std::fs::create_dir_all(&input).unwrap();
        std::fs::write(input.join("event0"), "").unwrap();
        inputs.read(&Woken {
            other: true,
            ..Woken::default()
        });
        assert_eq!(names(&inputs), ["event0"]);

        std::fs::remove_file(input.join("event0")).unwrap();
        std::fs::write(input.join("event1"), "").unwrap();
        wait_for(&mut inputs, "event1");
    }

    #[test]
    fn a_device_is_plugged_once_until_it_is_another() {
        let dir = tempfile::tempdir().unwrap();
        let mut inputs = Inputs::of(dir.path(), (10, 10)).unwrap();
        let path = dir.path().join("event0");
        std::fs::write(&path, "").unwrap();
        // Found before the event that tells of it is read.
        let open = File::open(&path).unwrap();
        inputs.add("event0", Device::over(open.into(), two_buttons()));
        inputs.changed();
        assert_eq!(inputs.devices.len(), 1);
        assert!(inputs.refused().is_empty());

        std::fs::remove_file(&path).unwrap();
        std::fs::write(&path, "").unwrap();
        inputs.changed();
        assert!(inputs.devices.is_empty());
        assert_eq!(names(&inputs), ["event0"]);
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
