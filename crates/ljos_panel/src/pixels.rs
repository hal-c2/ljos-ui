//! What a screen's memory holds for a pixel, and a line of the program's
//! pixels written as it.

use ljos_bare::rgb888;

/// The bits of a pixel that one colour has.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Field {
    pub offset: u32,
    pub length: u32,
}

impl Field {
    /// All of its bits.
    fn full(self) -> u32 {
        (((1_u64 << self.length) - 1) << self.offset) as u32
    }

    /// `value` of 0 to 255 as the nearest it holds.
    fn of(self, value: u8) -> u32 {
        let max = (1_u32 << self.length) - 1;
        ((u32::from(value) * max + 127) / 255) << self.offset
    }

    fn is_within(self, bits: u32) -> bool {
        self.length <= 16
            && self
                .offset
                .checked_add(self.length)
                .is_some_and(|end| end <= bits)
    }
}

/// A pixel in memory, its first byte the lowest.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    /// As the program draws it.
    Rgb565,
    /// Blue, green, red and a byte the screen does not read.
    Xrgb8888,
    /// Whatever else a framebuffer says it has.
    Fields {
        bytes: usize,
        red: Field,
        green: Field,
        blue: Field,
        /// What says how much shows through, written as nothing does.
        transp: Field,
    },
}

impl Format {
    /// The format of `bits` a pixel with the colours where a framebuffer
    /// says. None for one that is no whole number of bytes, or lacks one.
    pub fn of(bits: u32, [red, green, blue, transp]: [Field; 4]) -> Option<Self> {
        let bytes = match bits {
            // Fifteen bits are kept in sixteen.
            15 | 16 => 2,
            24 => 3,
            32 => 4,
            _ => return None,
        };
        let held = bytes * 8;
        if [red, green, blue]
            .iter()
            .any(|f| f.length == 0 || !f.is_within(held))
            || !transp.is_within(held)
        {
            return None;
        }
        let at = |offset, length| Field { offset, length };
        Some(match (bytes, red, green, blue) {
            (2, r, g, b) if (r, g, b) == (at(11, 5), at(5, 6), at(0, 5)) => Self::Rgb565,
            (4, r, g, b) if (r, g, b) == (at(16, 8), at(8, 8), at(0, 8)) && transp.length == 0 => {
                Self::Xrgb8888
            }
            _ => Self::Fields {
                bytes: bytes as usize,
                red,
                green,
                blue,
                transp,
            },
        })
    }

    /// Bytes a pixel takes.
    pub fn bytes(self) -> usize {
        match self {
            Self::Rgb565 => 2,
            Self::Xrgb8888 => 4,
            Self::Fields { bytes, .. } => bytes,
        }
    }

    /// Writes `pixels`, RGB565 as the program draws them, into `line`,
    /// which holds as many.
    pub fn write(self, pixels: &[u16], line: &mut [u8]) {
        match self {
            Self::Rgb565 => {
                for (to, pixel) in line.as_chunks_mut::<2>().0.iter_mut().zip(pixels) {
                    *to = pixel.to_le_bytes();
                }
            }
            Self::Xrgb8888 => {
                for (to, pixel) in line.as_chunks_mut::<4>().0.iter_mut().zip(pixels) {
                    let [r, g, b] = rgb888(*pixel);
                    *to = [b, g, r, 0xff];
                }
            }
            Self::Fields {
                bytes,
                red,
                green,
                blue,
                transp,
            } => {
                for (to, pixel) in line.chunks_exact_mut(bytes).zip(pixels) {
                    let [r, g, b] = rgb888(*pixel);
                    let held = red.of(r) | green.of(g) | blue.of(b) | transp.full();
                    to.copy_from_slice(&held.to_le_bytes()[..bytes]);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Field, Format};

    const RED: u16 = 0xf800;
    const GREEN: u16 = 0x07e0;
    const BLUE: u16 = 0x001f;

    fn at(offset: u32, length: u32) -> Field {
        Field { offset, length }
    }

    fn written(format: Format, pixels: &[u16]) -> Vec<u8> {
        let mut line = vec![0; pixels.len() * format.bytes()];
        format.write(pixels, &mut line);
        line
    }

    #[test]
    fn the_programs_own_format_is_copied() {
        let format = Format::of(16, [at(11, 5), at(5, 6), at(0, 5), at(0, 0)]).unwrap();
        assert_eq!(format, Format::Rgb565);
        assert_eq!(written(format, &[0x1234, RED]), [0x34, 0x12, 0x00, 0xf8]);
    }

    #[test]
    fn eight_bits_a_colour_are_the_whole_range() {
        let format = Format::of(32, [at(16, 8), at(8, 8), at(0, 8), at(0, 0)]).unwrap();
        assert_eq!(format, Format::Xrgb8888);
        assert_eq!(
            written(format, &[RED, GREEN, BLUE, 0xffff]),
            [
                0, 0, 255, 255, 0, 255, 0, 255, 255, 0, 0, 255, 255, 255, 255, 255
            ]
        );
    }

    #[test]
    fn colours_are_where_a_framebuffer_has_them() {
        // Red first in memory, with what shows through in the last byte.
        let abgr = Format::of(32, [at(0, 8), at(8, 8), at(16, 8), at(24, 8)]).unwrap();
        assert_eq!(
            written(abgr, &[RED, BLUE]),
            [255, 0, 0, 255, 0, 0, 255, 255]
        );
        let rgb24 = Format::of(24, [at(16, 8), at(8, 8), at(0, 8), at(0, 0)]).unwrap();
        assert_eq!(written(rgb24, &[RED, GREEN]), [0, 0, 255, 0, 255, 0]);
        let rgb555 = Format::of(15, [at(10, 5), at(5, 5), at(0, 5), at(0, 0)]).unwrap();
        assert_eq!(written(rgb555, &[0xffff, GREEN]), [0xff, 0x7f, 0xe0, 0x03]);
    }

    /// Red and green swapped is no format with a name here, and every
    /// colour of the program is one it can hold exactly.
    #[test]
    fn a_format_as_deep_as_the_programs_loses_nothing() {
        let bgr565 = Format::of(16, [at(0, 5), at(5, 6), at(11, 5), at(0, 0)]).unwrap();
        for pixel in 0..=u16::MAX {
            let swapped = pixel << 11 | pixel & GREEN | pixel >> 11;
            assert_eq!(
                written(bgr565, &[pixel]),
                swapped.to_le_bytes(),
                "{pixel:#x}"
            );
        }
    }

    #[test]
    fn a_format_that_cannot_be_written_is_none() {
        let rgb = [at(16, 8), at(8, 8), at(0, 8), at(0, 0)];
        for bits in [1, 4, 8, 12, 64] {
            assert_eq!(Format::of(bits, rgb), None, "{bits}");
        }
        // Outside the pixel, and a colour it does not have.
        assert_eq!(Format::of(16, rgb), None);
        assert_eq!(
            Format::of(32, [at(0, 8), at(0, 0), at(8, 8), at(0, 0)]),
            None
        );
        assert_eq!(
            Format::of(32, [at(u32::MAX, 8), at(8, 8), at(0, 8), at(0, 0)]),
            None
        );
    }
}
