//! A screen's memory, mapped and written a band of lines at a time.

use std::ffi::c_void;
use std::io;
use std::os::fd::AsFd;
use std::ptr::NonNull;

use ljos_bare::Band;
use rustix::mm::{MapFlags, ProtFlags, mmap, munmap};

use crate::pixels::Format;

/// Memory shared with a device, or with whoever has the same file.
#[derive(Debug)]
struct Mapped {
    at: NonNull<c_void>,
    len: usize,
}

impl Mapped {
    fn new(fd: impl AsFd, offset: u64, len: usize) -> io::Result<Self> {
        if len == 0 {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        // SAFETY: the kernel chooses the address, so nothing of the
        // program's is mapped over.
        let at = unsafe {
            mmap(
                std::ptr::null_mut(),
                len,
                ProtFlags::READ | ProtFlags::WRITE,
                MapFlags::SHARED,
                fd,
                offset,
            )?
        };
        let at = NonNull::new(at).ok_or(io::ErrorKind::Other)?;
        Ok(Self { at, len })
    }

    fn bytes(&mut self) -> &mut [u8] {
        // SAFETY: `len` bytes are mapped to read and write until the drop,
        // nothing else here has their address, and a byte the device
        // writes is a byte still.
        unsafe { std::slice::from_raw_parts_mut(self.at.as_ptr().cast(), self.len) }
    }
}

impl Drop for Mapped {
    fn drop(&mut self) {
        // SAFETY: what `new` mapped, and `bytes` lends for no longer than
        // `self` lives.
        let unmapped = unsafe { munmap(self.at.as_ptr(), self.len) };
        debug_assert!(unmapped.is_ok(), "{unmapped:?}");
    }
}

/// Where the picture is in a screen's memory.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Layout {
    pub width: u16,
    pub height: u16,
    pub format: Format,
    /// The first pixel's byte.
    pub start: usize,
    /// Bytes from one line to the next.
    pub pitch: usize,
}

impl Layout {
    /// Bytes from the memory's start to the picture's end. None when a
    /// line is longer than the step to the next, or there is no pixel.
    fn end(&self) -> Option<usize> {
        let line = usize::from(self.width) * self.format.bytes();
        if line == 0 || line > self.pitch {
            return None;
        }
        usize::from(self.height)
            .checked_sub(1)?
            .checked_mul(self.pitch)?
            .checked_add(line)?
            .checked_add(self.start)
    }
}

/// The picture in a screen's memory.
#[derive(Debug)]
pub struct Canvas {
    memory: Mapped,
    layout: Layout,
}

impl Canvas {
    /// Maps `len` bytes of `fd` at `offset`, where the picture is as
    /// `layout` says.
    ///
    /// # Errors
    /// The picture is not within them, or they cannot be mapped.
    pub fn map(fd: impl AsFd, offset: u64, len: usize, layout: Layout) -> io::Result<Self> {
        if layout.end().is_none_or(|end| end > len) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "the picture is larger than its memory",
            ));
        }
        Ok(Self {
            memory: Mapped::new(fd, offset, len)?,
            layout,
        })
    }

    pub fn size(&self) -> (u16, u16) {
        (self.layout.width, self.layout.height)
    }

    /// Writes the lines of `band` from `pixels`, a picture's width each.
    /// Lines below the picture are left out.
    pub fn write(&mut self, band: Band, pixels: &[u16]) {
        let Layout {
            width,
            height,
            format,
            start,
            pitch,
        } = self.layout;
        debug_assert!(
            pixels.len() >= usize::from(width) * usize::from(band.rows),
            "{} pixels are too few for {} lines of {width}",
            pixels.len(),
            band.rows
        );
        let bytes = usize::from(width) * format.bytes();
        let memory = self.memory.bytes();
        let lines = pixels.chunks_exact(usize::from(width));
        for (y, line) in (band.top..band.end().min(height)).zip(lines) {
            let at = start + usize::from(y) * pitch;
            format.write(line, &mut memory[at..at + bytes]);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::fs::File;
    use std::os::unix::fs::FileExt;

    use ljos_bare::Band;
    use rustix::fs::{MemfdFlags, memfd_create};

    use super::{Canvas, Layout};
    use crate::pixels::Format;

    fn memory(len: u64) -> File {
        let file = File::from(memfd_create("screen", MemfdFlags::CLOEXEC).unwrap());
        file.set_len(len).unwrap();
        file
    }

    /// Lines longer in memory than on the screen, and a picture that
    /// starts within it, as a framebuffer panned to its second page has.
    #[test]
    fn a_band_lands_on_its_own_lines_and_nowhere_else() {
        let file = memory(4 + 3 * 8);
        let layout = Layout {
            width: 2,
            height: 3,
            format: Format::Rgb565,
            start: 4,
            pitch: 8,
        };
        let mut canvas = Canvas::map(&file, 0, 28, layout).unwrap();
        assert_eq!(canvas.size(), (2, 3));
        // Two lines from the second on, and one more, which is below.
        let band = Band { top: 1, rows: 3 };
        canvas.write(band, &[0x0101, 0x0202, 0x0303, 0x0404, 0x0505, 0x0606]);
        let mut bytes = [0; 28];
        file.read_exact_at(&mut bytes, 0).unwrap();
        let mut expected = [0; 28];
        expected[12..16].copy_from_slice(&[1, 1, 2, 2]);
        expected[20..24].copy_from_slice(&[3, 3, 4, 4]);
        assert_eq!(bytes, expected);
    }

    #[test]
    fn a_picture_larger_than_its_memory_is_refused() {
        let file = memory(4096);
        let layout = Layout {
            width: 10,
            height: 10,
            format: Format::Xrgb8888,
            start: 0,
            pitch: 40,
        };
        assert!(Canvas::map(&file, 0, 400, layout).is_ok());
        assert!(Canvas::map(&file, 0, 399, layout).is_err());
        for wrong in [
            Layout { start: 1, ..layout },
            Layout {
                pitch: 39,
                ..layout
            },
            Layout {
                pitch: usize::MAX,
                ..layout
            },
            Layout { width: 0, ..layout },
            Layout {
                height: 0,
                ..layout
            },
        ] {
            assert!(Canvas::map(&file, 0, 400, wrong).is_err(), "{wrong:?}");
        }
    }
}
