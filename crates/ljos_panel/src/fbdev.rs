//! A screen on a framebuffer (`/dev/fb0`), for a machine whose display has
//! no DRM driver.

use std::fs::File;
use std::path::Path;

use ljos_bare::Band;
use rustix::ioctl::{IntegerSetter, ioctl};

use crate::map::{Canvas, Layout};
use crate::pixels::{Field, Format};
use crate::screen::{DeviceError, Notify, Screen};
use crate::sys::{self, fb};

/// The screen of the framebuffer at `path`.
///
/// # Errors
/// [`DeviceError::NotAScreen`] when it is no framebuffer.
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
        notify: Box::new(Read),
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
    let direct = fix.kind == fb::PACKED_PIXELS
        && matches!(fix.visual, fb::TRUECOLOR | fb::DIRECTCOLOR)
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
struct Read;

impl Notify for Read {
    fn wrote(&mut self, _: Band) {}

    fn shown(&mut self) {}
}

#[cfg(test)]
mod tests {
    use super::layout;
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
}
