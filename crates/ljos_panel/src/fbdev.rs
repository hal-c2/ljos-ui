//! A screen on a framebuffer (`/dev/fb0`), for a machine whose display has
//! no DRM driver.

use std::fs::File;
use std::io;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

use ljos_bare::Band;
use rustix::fs::{FlockOperation, flock, major, minor};
use rustix::io::Errno;
use rustix::ioctl::{IntegerSetter, ioctl};

use crate::drm;
use crate::map::{Canvas, Layout};
use crate::pixels::{Field, Format};
use crate::screen::{DRI, DeviceError, Notify, Screen, listed};
use crate::sys::{self, fb};

/// The screen of the framebuffer at `path`.
///
/// # Errors
/// [`DeviceError::NotAScreen`] when it is no framebuffer, and
/// [`DeviceError::Taken`] when another program has the display it shows on.
pub fn open(path: &Path) -> Result<Screen, DeviceError> {
    let file = File::options()
        .read(true)
        .write(true)
        .open(path)
        .map_err(DeviceError::Open)?;
    let (mut fix, mut var) = (fb::Fix::default(), fb::Var::default());
    // SAFETY: the structures of the two calls, which name no memory.
    unsafe {
        sys::call(&file, fb::GET_VAR, &mut var)
            .and_then(|_| sys::call(&file, fb::GET_FIX, &mut fix))
            .map_err(|_| DeviceError::NotAScreen)?;
    }
    let number = file.metadata().map_err(DeviceError::Open)?.rdev();
    let card = card_of(Path::new("/sys"), (major(number), minor(number)));
    free(card, drm::is_held)?;
    lock(&file)?;
    let (layout, len) = layout(&fix, &var, rustix::param::page_size())?;
    let canvas = Canvas::map(&file, 0, len, layout).map_err(|source| DeviceError::Refused {
        what: "the picture's memory",
        source,
    })?;
    // A console left alone turns its screen off. A driver that has no such
    // call has the screen on.
    // SAFETY: the call takes a number, 0 for on.
    let _ = unsafe { ioctl(&file, IntegerSetter::<{ fb::BLANK }>::new_usize(0)) };
    Ok(Screen {
        canvas,
        notify: Box::new(Read { _locked: file }),
    })
}

/// The DRM device whose driver made the framebuffer of the device numbers
/// `number`, as `sys` (`/sys`) says; none of one that no DRM driver made.
/// None either where nothing is at `sys`: a system that small starts no
/// desktop beside its one program.
///
/// # Errors
/// What is there cannot be read, so it may be a DRM device's.
fn card_of(sys: &Path, number: (u32, u32)) -> io::Result<Option<PathBuf>> {
    let made = format!("dev/char/{}:{}/device/drm", number.0, number.1);
    let cards = match listed(&sys.join(made), "card") {
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        cards => cards?,
    };
    let name = cards.first().and_then(|card| card.file_name());
    Ok(name.map(|name| Path::new(DRI).join(name)))
}

/// A framebuffer opens for every program, also while a desktop shows on its
/// display and nothing written to it is seen. The DRM device behind it says
/// whether one does.
///
/// It is asked once, and not kept: a program that kept it would be in the
/// way of a desktop on another virtual terminal, which could not take its
/// display back, for a picture that needs no device but the framebuffer.
fn free(
    card: io::Result<Option<PathBuf>>,
    is_held: impl Fn(&Path) -> io::Result<bool>,
) -> Result<(), DeviceError> {
    let held = card.and_then(|card| card.map_or(Ok(false), |card| is_held(&card)));
    match held {
        Ok(false) => Ok(()),
        Ok(true) => Err(DeviceError::Taken),
        Err(source) => Err(DeviceError::Refused {
            what: "whether another program has the display",
            source,
        }),
    }
}

/// Keeps the framebuffer from another program of this crate, for as long as
/// the file is open. The kernel itself gives one to any number of them.
fn lock(file: &File) -> Result<(), DeviceError> {
    flock(file, FlockOperation::NonBlockingLockExclusive).map_err(|errno| match errno {
        Errno::WOULDBLOCK => DeviceError::Taken,
        errno => DeviceError::Refused {
            what: "keeping the framebuffer to one program",
            source: errno.into(),
        },
    })
}

/// Where the picture is, and how much memory to map for it.
fn layout(fix: &fb::Fix, var: &fb::Var, page: usize) -> Result<(Layout, usize), DeviceError> {
    let field = |f: fb::Bitfield| Field {
        offset: f.offset,
        length: f.length,
    };
    let channels = [var.red, var.green, var.blue, var.transp];
    let colours = channels.map(field);
    // A channel whose lowest bit is the leftmost is written by nothing here.
    let mirrored = channels.iter().any(|c| c.length > 0 && c.msb_right != 0);
    // Of the visuals only this one's pixels are colours: the others' go
    // through colour maps, which nothing here sets.
    let direct = fix.kind == fb::PACKED_PIXELS
        && fix.visual == fb::TRUECOLOR
        && var.grayscale == 0
        && !mirrored;
    let format = direct
        .then(|| Format::of(var.bits_per_pixel, colours))
        .flatten()
        .ok_or_else(|| {
            DeviceError::Format(format!(
                "{} bits a pixel, type {}, visual {}{}",
                var.bits_per_pixel,
                fix.kind,
                fix.visual,
                if mirrored {
                    ", a channel's bits in reverse"
                } else {
                    ""
                }
            ))
        })?;
    // The mapping starts at the page the memory starts in.
    let within = fix.smem_start as usize & (page - 1);
    let pitch = fix.line_length as usize;
    let layout = Layout {
        width: u16::try_from(var.xres).unwrap_or(u16::MAX),
        height: u16::try_from(var.yres).unwrap_or(u16::MAX),
        format,
        start: within + var.yoffset as usize * pitch + var.xoffset as usize * format.bytes(),
        pitch,
    };
    Ok((layout, within + fix.smem_len as usize))
}

/// A framebuffer reads its memory by itself, or its driver sees the writes.
#[derive(Debug)]
struct Read {
    /// Open for its lock ([`lock`]).
    _locked: File,
}

impl Notify for Read {
    fn wrote(&mut self, _: Band) {}

    fn shown(&mut self) {}
}

#[cfg(test)]
mod tests {
    use std::fs::File;
    use std::io;
    use std::path::{Path, PathBuf};

    use super::{card_of, free, layout, lock};
    use crate::map::Layout;
    use crate::pixels::Format;
    use crate::screen::DeviceError;
    use crate::sys::fb::{Bitfield, Fix, TRUECOLOR, Var};

    fn screen() -> (Fix, Var) {
        let at = |offset, length| Bitfield {
            offset,
            length,
            msb_right: 0,
        };
        let fix = Fix {
            smem_start: 0x8000_0100,
            smem_len: 2 * 256 * 48,
            visual: TRUECOLOR,
            line_length: 256,
            ..Fix::default()
        };
        let var = Var {
            xres: 100,
            yres: 48,
            yoffset: 48,
            xoffset: 1,
            bits_per_pixel: 16,
            red: at(11, 5),
            green: at(5, 6),
            blue: at(0, 5),
            ..Var::default()
        };
        (fix, var)
    }

    /// The second page is shown, of memory that starts within a page.
    #[test]
    fn the_picture_is_where_the_screen_reads_it() {
        let (fix, var) = screen();
        let (found, len) = layout(&fix, &var, 4096).unwrap();
        let expected = Layout {
            width: 100,
            height: 48,
            format: Format::Rgb565,
            start: 0x100 + 48 * 256 + 2,
            pitch: 256,
        };
        assert_eq!(found, expected);
        assert_eq!(len, 0x100 + 2 * 256 * 48);
    }

    #[test]
    fn a_screen_of_pixels_it_cannot_write_is_told_of() {
        let (fix, var) = screen();
        for (fix, var) in [
            (Fix { visual: 3, ..fix }, var),
            // Direct colour: as true colour, but through colour maps.
            (Fix { visual: 4, ..fix }, var),
            (Fix { kind: 1, ..fix }, var),
            (
                fix,
                Var {
                    bits_per_pixel: 8,
                    ..var
                },
            ),
            (
                fix,
                Var {
                    grayscale: 1,
                    ..var
                },
            ),
            (
                fix,
                Var {
                    red: Bitfield {
                        msb_right: 1,
                        ..var.red
                    },
                    ..var
                },
            ),
        ] {
            assert!(matches!(
                layout(&fix, &var, 4096),
                Err(DeviceError::Format(_))
            ));
        }
    }

    #[test]
    fn a_framebuffer_is_of_the_display_its_driver_drives() {
        let sys = tempfile::tempdir().unwrap();
        let device = sys.path().join("dev/char/29:0/device/drm");
        for name in ["card1", "card1-HDMI-A-1", "renderD128"] {
            std::fs::create_dir_all(device.join(name)).unwrap();
        }
        std::fs::create_dir_all(sys.path().join("dev/char/29:1/device")).unwrap();
        let card = card_of(sys.path(), (29, 0)).unwrap();
        assert_eq!(card.as_deref(), Some(Path::new("/dev/dri/card1")));
        // One of another kind of driver, and one the system does not have.
        assert_eq!(card_of(sys.path(), (29, 1)).unwrap(), None);
        assert_eq!(card_of(sys.path(), (29, 2)).unwrap(), None);
        // One whose driver is there and cannot be read may be a display's.
        let unread = sys.path().join("dev/char/29:3/device");
        std::fs::create_dir_all(&unread).unwrap();
        std::fs::write(unread.join("drm"), "").unwrap();
        let card = card_of(sys.path(), (29, 3));
        assert!(card.is_err(), "{card:?}");
        assert!(matches!(
            free(card, |_| Ok(false)),
            Err(DeviceError::Refused { .. })
        ));
    }

    #[test]
    fn a_framebuffer_of_a_display_another_program_has_is_refused() {
        let card = || Ok(Some(PathBuf::from("card1")));
        assert!(matches!(
            free(card(), |_| Ok(true)),
            Err(DeviceError::Taken)
        ));
        assert!(free(card(), |_| Ok(false)).is_ok());
        assert!(free(Ok(None), |_| Ok(true)).is_ok());
        // One that will not say is not taken for free.
        let silent = free(card(), |_| Err(io::ErrorKind::PermissionDenied.into()));
        assert!(matches!(silent, Err(DeviceError::Refused { .. })));
    }

    #[test]
    fn a_framebuffer_is_one_programs_at_a_time() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("fb0");
        std::fs::write(&path, "").unwrap();
        let first = File::open(&path).unwrap();
        lock(&first).unwrap();
        let second = File::open(&path).unwrap();
        assert!(matches!(lock(&second), Err(DeviceError::Taken)));
        drop(first);
        lock(&second).unwrap();
    }
}
