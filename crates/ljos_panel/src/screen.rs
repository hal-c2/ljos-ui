//! The screens a machine has: which one a program is shown on, and what is
//! told to it of what the program drew.

use std::io;
use std::path::{Path, PathBuf};

use ljos_bare::{Band, Display};
use thiserror::Error;

use crate::map::Canvas;
use crate::{drm, fbdev};

/// Where the kernel puts the devices of DRM and of framebuffers.
pub(crate) const DRI: &str = "/dev/dri";
const DEV: &str = "/dev";

/// Why a device is no screen for a program.
#[derive(Debug, Error)]
#[non_exhaustive]
pub enum DeviceError {
    /// It cannot be opened: it is not there, or this user may not.
    #[error("it cannot be opened: {0}")]
    Open(#[source] io::Error),
    /// It is no device that shows a picture, or one with no picture of its
    /// own (a graphics processor whose display is another device).
    #[error("it shows no picture")]
    NotAScreen,
    /// Nothing is connected to it.
    #[error("no display is connected to it")]
    NoDisplay,
    /// Another program has the display.
    #[error(
        "another program has the display: a desktop, or a program like this one. One has it at a time"
    )]
    Taken,
    /// Its pixels are in a format this does not write.
    #[error("its pixels are in a format this does not write: {0}")]
    Format(String),
    /// The kernel refused a call.
    #[error("{what}: {source}")]
    Refused {
        what: &'static str,
        source: io::Error,
    },
}

/// What a device is told once its memory is written.
pub(crate) trait Notify: std::fmt::Debug {
    /// The lines of `band` are written.
    fn wrote(&mut self, band: Band);
    /// The frame is whole.
    fn shown(&mut self);
}

/// A screen a program is shown on: its memory, and what makes a change of
/// it seen.
#[derive(Debug)]
pub(crate) struct Screen {
    pub canvas: Canvas,
    pub notify: Box<dyn Notify>,
}

impl Display for Screen {
    fn size(&self) -> (u16, u16) {
        self.canvas.size()
    }

    fn flush(&mut self, band: Band, pixels: &[u16]) {
        self.canvas.write(band, pixels);
        self.notify.wrote(band);
    }

    fn shown(&mut self) {
        self.notify.shown();
    }
}

/// The screen of the device at `path`: a DRM device's, or a framebuffer's.
pub(crate) fn open(path: &Path) -> Result<Screen, DeviceError> {
    match drm::open(path) {
        Err(DeviceError::NotAScreen) => fbdev::open(path),
        opened => opened,
    }
}

/// The first screen a program can be shown on: those of DRM first, then
/// the framebuffers. Else every device there is, with why it is none.
pub(crate) fn first() -> Result<Screen, Vec<(PathBuf, DeviceError)>> {
    first_of(devices(Path::new(DRI), "card").chain(devices(Path::new(DEV), "fb")))
}

fn first_of(paths: impl Iterator<Item = PathBuf>) -> Result<Screen, Vec<(PathBuf, DeviceError)>> {
    let mut refused = Vec::new();
    for path in paths {
        match open(&path) {
            Ok(screen) => return Ok(screen),
            Err(why) => refused.push((path, why)),
        }
    }
    Err(refused)
}

/// The devices in `dir`, as [`listed`]; none of one that cannot be read.
pub(crate) fn devices(dir: &Path, name: &str) -> impl Iterator<Item = PathBuf> {
    listed(dir, name).unwrap_or_default().into_iter()
}

/// The entries of `dir` named `name` and a number, by the number.
pub(crate) fn listed(dir: &Path, name: &str) -> io::Result<Vec<PathBuf>> {
    let mut found: Vec<(u32, PathBuf)> = Vec::new();
    for entry in std::fs::read_dir(dir)? {
        let entry = entry?;
        let file = entry.file_name();
        let number = file.to_str().and_then(|file| file.strip_prefix(name));
        if let Some(number) = number.and_then(|number| number.parse().ok()) {
            found.push((number, entry.path()));
        }
    }
    found.sort();
    Ok(found.into_iter().map(|(_, path)| path).collect())
}

#[cfg(test)]
mod tests {
    use super::{DeviceError, devices, first_of, open};

    #[test]
    fn devices_are_taken_by_their_numbers() {
        let dir = tempfile::tempdir().unwrap();
        for name in ["card10", "card2", "renderD128", "card", "cardx", "by-path"] {
            std::fs::write(dir.path().join(name), "").unwrap();
        }
        let found: Vec<_> = devices(dir.path(), "card").collect();
        assert_eq!(found, [dir.path().join("card2"), dir.path().join("card10")]);
        assert_eq!(devices(&dir.path().join("none"), "card").count(), 0);
    }

    #[test]
    fn a_device_that_is_no_screen_is_told_of() {
        let dir = tempfile::tempdir().unwrap();
        let (file, absent) = (dir.path().join("card0"), dir.path().join("card1"));
        std::fs::write(&file, "").unwrap();
        assert!(matches!(open(&file), Err(DeviceError::NotAScreen)));
        assert!(matches!(open(&absent), Err(DeviceError::Open(_))));
        let refused = first_of([file.clone(), absent.clone()].into_iter()).unwrap_err();
        let paths: Vec<_> = refused.into_iter().map(|(path, _)| path).collect();
        assert_eq!(paths, [file, absent]);
    }
}
