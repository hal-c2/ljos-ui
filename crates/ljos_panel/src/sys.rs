//! The kernel's structures and calls that the screen and the input devices
//! are asked through (`linux/drm.h`, `linux/fb.h`, `linux/input.h`), and
//! the one place that makes them.

use std::ffi::{c_ulong, c_void};
use std::os::fd::AsFd;

use rustix::io::Errno;
use rustix::ioctl::{Direction, Ioctl, IoctlOutput, Opcode, ioctl, opcode};

/// A structure the kernel fills in.
///
/// # Safety
/// `repr(C)` as the kernel lays it out, and integers alone, so that
/// whatever bytes the kernel writes are a value of it.
pub unsafe trait Plain {}

// SAFETY: every byte is one.
unsafe impl<const N: usize> Plain for [u8; N] {}
// SAFETY: every four bytes are one.
unsafe impl<const N: usize> Plain for [i32; N] {}
// SAFETY: as above.
unsafe impl Plain for u32 {}

struct Call<'a, T> {
    opcode: Opcode,
    value: &'a mut T,
}

// SAFETY: the pointer is to a `T` that outlives the call, which `call`'s
// caller says is what the opcode reads and writes.
unsafe impl<T: Plain> Ioctl for Call<'_, T> {
    type Output = IoctlOutput;
    const IS_MUTATING: bool = true;

    fn opcode(&self) -> Opcode {
        self.opcode
    }

    fn as_ptr(&mut self) -> *mut c_void {
        std::ptr::from_mut(self.value).cast()
    }

    unsafe fn output_from_ptr(
        out: IoctlOutput,
        _: *mut c_void,
    ) -> rustix::io::Result<Self::Output> {
        Ok(out)
    }
}

/// Makes the call `opcode` with `value`, again when a signal interrupts it.
///
/// # Safety
/// `opcode` reads and writes one `T`, and every address in `value` is of
/// memory of the caller's as large as the counts beside it say, for the
/// length of the call.
pub unsafe fn call<T: Plain>(
    fd: impl AsFd,
    opcode: Opcode,
    value: &mut T,
) -> Result<IoctlOutput, Errno> {
    loop {
        let made = Call {
            opcode,
            value: &mut *value,
        };
        // SAFETY: the caller's.
        match unsafe { ioctl(fd.as_fd(), made) } {
            Err(Errno::INTR) => {}
            done => return done,
        }
    }
}

/// The address the kernel is told of memory to read or fill.
pub fn address<T>(of: &mut [T]) -> u64 {
    of.as_mut_ptr().expose_provenance() as u64
}

/// `linux/drm_mode.h` and what it needs of `linux/drm.h`.
pub mod drm {
    use super::{Opcode, Plain, opcode};

    #[repr(C)]
    #[derive(Clone, Copy, Debug, Default)]
    pub struct Auth {
        pub magic: u32,
    }

    #[repr(C)]
    #[derive(Clone, Copy, Debug, Default)]
    pub struct GetCap {
        pub capability: u64,
        pub value: u64,
    }

    #[repr(C)]
    #[derive(Clone, Copy, Debug, Default)]
    pub struct CardRes {
        pub fb_ids: u64,
        pub crtc_ids: u64,
        pub connector_ids: u64,
        pub encoder_ids: u64,
        pub count_fbs: u32,
        pub count_crtcs: u32,
        pub count_connectors: u32,
        pub count_encoders: u32,
        pub min_width: u32,
        pub max_width: u32,
        pub min_height: u32,
        pub max_height: u32,
    }

    #[repr(C)]
    #[derive(Clone, Copy, Debug, Default)]
    pub struct ModeInfo {
        pub clock: u32,
        pub hdisplay: u16,
        pub hsync_start: u16,
        pub hsync_end: u16,
        pub htotal: u16,
        pub hskew: u16,
        pub vdisplay: u16,
        pub vsync_start: u16,
        pub vsync_end: u16,
        pub vtotal: u16,
        pub vscan: u16,
        pub vrefresh: u32,
        pub flags: u32,
        pub kind: u32,
        pub name: [u8; 32],
    }

    #[repr(C)]
    #[derive(Clone, Copy, Debug, Default)]
    pub struct GetConnector {
        pub encoders: u64,
        pub modes: u64,
        pub props: u64,
        pub prop_values: u64,
        pub count_modes: u32,
        pub count_props: u32,
        pub count_encoders: u32,
        pub encoder_id: u32,
        pub connector_id: u32,
        pub connector_type: u32,
        pub connector_type_id: u32,
        pub connection: u32,
        pub mm_width: u32,
        pub mm_height: u32,
        pub subpixel: u32,
        pub pad: u32,
    }

    #[repr(C)]
    #[derive(Clone, Copy, Debug, Default)]
    pub struct GetEncoder {
        pub encoder_id: u32,
        pub encoder_type: u32,
        pub crtc_id: u32,
        pub possible_crtcs: u32,
        pub possible_clones: u32,
    }

    #[repr(C)]
    #[derive(Clone, Copy, Debug, Default)]
    pub struct CreateDumb {
        pub height: u32,
        pub width: u32,
        pub bpp: u32,
        pub flags: u32,
        pub handle: u32,
        pub pitch: u32,
        pub size: u64,
    }

    #[repr(C)]
    #[derive(Clone, Copy, Debug, Default)]
    pub struct MapDumb {
        pub handle: u32,
        pub pad: u32,
        pub offset: u64,
    }

    #[repr(C)]
    #[derive(Clone, Copy, Debug, Default)]
    pub struct DestroyDumb {
        pub handle: u32,
    }

    #[repr(C)]
    #[derive(Clone, Copy, Debug, Default)]
    pub struct FbCmd2 {
        pub fb_id: u32,
        pub width: u32,
        pub height: u32,
        pub pixel_format: u32,
        pub flags: u32,
        pub handles: [u32; 4],
        pub pitches: [u32; 4],
        pub offsets: [u32; 4],
        pub modifier: [u64; 4],
    }

    #[repr(C)]
    #[derive(Clone, Copy, Debug, Default)]
    pub struct Crtc {
        pub set_connectors: u64,
        pub count_connectors: u32,
        pub crtc_id: u32,
        pub fb_id: u32,
        pub x: u32,
        pub y: u32,
        pub gamma_size: u32,
        pub mode_valid: u32,
        pub mode: ModeInfo,
    }

    #[repr(C)]
    #[derive(Clone, Copy, Debug, Default)]
    pub struct DirtyCmd {
        pub fb_id: u32,
        pub flags: u32,
        pub color: u32,
        pub num_clips: u32,
        pub clips: u64,
    }

    #[repr(C)]
    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
    pub struct ClipRect {
        pub x1: u16,
        pub y1: u16,
        pub x2: u16,
        pub y2: u16,
    }

    macro_rules! plain {
        ($($t:ty),*) => { $(
            // SAFETY: `repr(C)`, integers alone, as the header has it.
            unsafe impl Plain for $t {}
        )* };
    }
    plain!(
        Auth,
        GetCap,
        CardRes,
        GetConnector,
        GetEncoder,
        CreateDumb,
        MapDumb,
        DestroyDumb,
        FbCmd2,
        Crtc,
        DirtyCmd
    );

    pub const GET_CAP: Opcode = opcode::read_write::<GetCap>(b'd', 0x0c);
    /// Only the program that holds the device may make it.
    pub const AUTH_MAGIC: Opcode = opcode::write::<Auth>(b'd', 0x11);
    pub const GET_RESOURCES: Opcode = opcode::read_write::<CardRes>(b'd', 0xa0);
    pub const SET_CRTC: Opcode = opcode::read_write::<Crtc>(b'd', 0xa2);
    pub const GET_ENCODER: Opcode = opcode::read_write::<GetEncoder>(b'd', 0xa6);
    pub const GET_CONNECTOR: Opcode = opcode::read_write::<GetConnector>(b'd', 0xa7);
    /// Takes the number of a framebuffer that is to go.
    pub const REMOVE_FB: Opcode = opcode::read_write::<u32>(b'd', 0xaf);
    pub const DIRTY_FB: Opcode = opcode::read_write::<DirtyCmd>(b'd', 0xb1);
    pub const CREATE_DUMB: Opcode = opcode::read_write::<CreateDumb>(b'd', 0xb2);
    pub const MAP_DUMB: Opcode = opcode::read_write::<MapDumb>(b'd', 0xb3);
    pub const DESTROY_DUMB: Opcode = opcode::read_write::<DestroyDumb>(b'd', 0xb4);
    pub const ADD_FB2: Opcode = opcode::read_write::<FbCmd2>(b'd', 0xb8);

    pub const CAP_DUMB_BUFFER: u64 = 1;
    pub const CAP_DUMB_PREFERRED_DEPTH: u64 = 3;
    pub const CONNECTED: u32 = 1;
    pub const DISCONNECTED: u32 = 2;
    /// A mode the display itself says it is made for.
    pub const MODE_PREFERRED: u32 = 8;
    /// The most rectangles one [`DIRTY_FB`] takes.
    pub const MAX_CLIPS: usize = 256;
    pub const XRGB8888: u32 = u32::from_le_bytes(*b"XR24");
    pub const RGB565: u32 = u32::from_le_bytes(*b"RG16");
}

/// `linux/fb.h`.
pub mod fb {
    use super::{Opcode, Plain, c_ulong};

    #[repr(C)]
    #[derive(Clone, Copy, Debug, Default)]
    pub struct Fix {
        pub id: [u8; 16],
        pub smem_start: c_ulong,
        pub smem_len: u32,
        pub kind: u32,
        pub type_aux: u32,
        pub visual: u32,
        pub xpanstep: u16,
        pub ypanstep: u16,
        pub ywrapstep: u16,
        pub line_length: u32,
        pub mmio_start: c_ulong,
        pub mmio_len: u32,
        pub accel: u32,
        pub capabilities: u16,
        pub reserved: [u16; 2],
    }

    #[repr(C)]
    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
    pub struct Bitfield {
        pub offset: u32,
        pub length: u32,
        pub msb_right: u32,
    }

    #[repr(C)]
    #[derive(Clone, Copy, Debug, Default)]
    pub struct Var {
        pub xres: u32,
        pub yres: u32,
        pub xres_virtual: u32,
        pub yres_virtual: u32,
        pub xoffset: u32,
        pub yoffset: u32,
        pub bits_per_pixel: u32,
        pub grayscale: u32,
        pub red: Bitfield,
        pub green: Bitfield,
        pub blue: Bitfield,
        pub transp: Bitfield,
        /// The timings, the rotation and what is reserved, none of it read.
        pub rest: [u32; 20],
    }

    // SAFETY: `repr(C)`, integers alone, as the header has it.
    unsafe impl Plain for Fix {}
    // SAFETY: as above.
    unsafe impl Plain for Var {}

    pub const GET_VAR: Opcode = 0x4600;
    pub const GET_FIX: Opcode = 0x4602;
    pub const BLANK: Opcode = 0x4611;

    pub const PACKED_PIXELS: u32 = 0;
    pub const TRUECOLOR: u32 = 2;
}

/// `linux/input.h`.
pub mod input {
    use super::{Direction, Opcode, c_ulong, opcode};

    /// Bytes of one event: two words of time, then type, code and value.
    pub const EVENT_BYTES: usize = 2 * size_of::<c_ulong>() + 8;

    /// The keys that are down, a bit each.
    pub const KEYS_DOWN: Opcode = opcode::read::<[u8; KEY_BYTES]>(b'E', 0x18);
    /// What kind of device it is, a bit for each `PROP_*`.
    pub const PROPERTIES: Opcode = opcode::read::<[u8; 4]>(b'E', 0x09);

    /// The codes of `kind` the device can send, a bit each, in `N` bytes.
    pub const fn codes<const N: usize>(kind: u16) -> Opcode {
        opcode::read::<[u8; N]>(b'E', 0x20 + kind as u8)
    }

    /// The value and the range of the absolute axis `code`.
    pub const fn axis(code: u16) -> Opcode {
        opcode::read::<[i32; 6]>(b'E', 0x40 + code as u8)
    }

    /// One multi-touch value of every slot, after the code it is asked by,
    /// in `bytes`.
    pub const fn slots(bytes: usize) -> Opcode {
        opcode::from_components(Direction::Read, b'E', 0x0a, bytes)
    }

    pub const KEY_BYTES: usize = 0x300 / 8;
    pub const REL_BYTES: usize = 0x10 / 8;
    pub const ABS_BYTES: usize = 0x40 / 8;

    pub const EV_SYN: u16 = 0;
    pub const EV_KEY: u16 = 1;
    pub const EV_REL: u16 = 2;
    pub const EV_ABS: u16 = 3;
    pub const SYN_REPORT: u16 = 0;
    pub const SYN_DROPPED: u16 = 3;

    pub const PROP_POINTER: u16 = 0;
    pub const PROP_DIRECT: u16 = 1;

    pub const REL_X: u16 = 0;
    pub const REL_Y: u16 = 1;
    pub const REL_HWHEEL: u16 = 6;
    pub const REL_DIAL: u16 = 7;
    pub const REL_WHEEL: u16 = 8;

    pub const ABS_X: u16 = 0;
    pub const ABS_Y: u16 = 1;
    pub const ABS_MT_SLOT: u16 = 0x2f;
    pub const ABS_MT_POSITION_X: u16 = 0x35;
    pub const ABS_MT_POSITION_Y: u16 = 0x36;
    pub const ABS_MT_TRACKING_ID: u16 = 0x39;

    pub const KEY_ESC: u16 = 1;
    pub const KEY_A: u16 = 30;
    pub const KEY_Z: u16 = 44;
    pub const KEY_POWER: u16 = 116;
    pub const KEY_SLEEP: u16 = 142;
    pub const KEY_WAKEUP: u16 = 143;
    pub const KEY_BACK: u16 = 158;
    pub const KEY_SUSPEND: u16 = 205;
    pub const BTN_LEFT: u16 = 0x110;
    pub const BTN_TASK: u16 = 0x117;
    pub const BTN_TOOL_PEN: u16 = 0x140;
    pub const BTN_TOOL_FINGER: u16 = 0x145;
    pub const BTN_TOUCH: u16 = 0x14a;
    pub const BTN_GEAR_UP: u16 = 0x151;
}

#[cfg(test)]
mod tests {
    use std::mem::offset_of;

    use super::{drm, fb, input};

    /// Sizes the kernel's headers give, which are part of each call's
    /// number: a structure of another size is another call.
    #[test]
    fn structures_are_as_large_as_the_kernels() {
        assert_eq!(size_of::<drm::Auth>(), 4);
        assert_eq!(size_of::<drm::GetCap>(), 16);
        assert_eq!(size_of::<drm::CardRes>(), 64);
        assert_eq!(size_of::<drm::ModeInfo>(), 68);
        assert_eq!(size_of::<drm::GetConnector>(), 80);
        assert_eq!(size_of::<drm::GetEncoder>(), 20);
        assert_eq!(size_of::<drm::CreateDumb>(), 32);
        assert_eq!(size_of::<drm::MapDumb>(), 16);
        assert_eq!(size_of::<drm::Crtc>(), 104);
        assert_eq!(size_of::<drm::DirtyCmd>(), 24);
        assert_eq!(size_of::<drm::ClipRect>(), 8);
        assert_eq!(size_of::<fb::Var>(), 160);
        #[cfg(target_pointer_width = "64")]
        {
            assert_eq!(size_of::<drm::FbCmd2>(), 104);
            assert_eq!(size_of::<fb::Fix>(), 80);
            assert_eq!(input::EVENT_BYTES, 24);
        }
        #[cfg(target_pointer_width = "32")]
        {
            assert_eq!(size_of::<fb::Fix>(), 68);
            assert_eq!(input::EVENT_BYTES, 16);
        }
        assert_eq!(offset_of!(drm::GetConnector, encoder_id), 44);
        assert_eq!(offset_of!(drm::GetConnector, connection), 60);
        assert_eq!(offset_of!(drm::ModeInfo, vrefresh), 24);
        assert_eq!(offset_of!(drm::ModeInfo, kind), 32);
        assert_eq!(offset_of!(drm::Crtc, mode), 36);
        assert_eq!(offset_of!(drm::FbCmd2, handles), 20);
        assert_eq!(offset_of!(drm::FbCmd2, pitches), 36);
        assert_eq!(offset_of!(drm::CreateDumb, pitch), 20);
        assert_eq!(offset_of!(drm::CreateDumb, size), 24);
        assert_eq!(offset_of!(fb::Var, red), 32);
        assert_eq!(offset_of!(fb::Var, transp), 68);
    }

    /// The numbers the headers of x86-64 give; the processors that encode
    /// a call another way (mips, powerpc, sparc) have others.
    #[cfg(target_arch = "x86_64")]
    #[test]
    fn calls_have_the_kernels_numbers() {
        for (ours, kernels) in [
            (drm::GET_CAP, 0xc010_640c_u32),
            (drm::AUTH_MAGIC, 0x4004_6411),
            (drm::GET_RESOURCES, 0xc040_64a0),
            (drm::SET_CRTC, 0xc068_64a2),
            (drm::GET_ENCODER, 0xc014_64a6),
            (drm::GET_CONNECTOR, 0xc050_64a7),
            (drm::REMOVE_FB, 0xc004_64af),
            (drm::DIRTY_FB, 0xc018_64b1),
            (drm::CREATE_DUMB, 0xc020_64b2),
            (drm::MAP_DUMB, 0xc010_64b3),
            (drm::DESTROY_DUMB, 0xc004_64b4),
            (drm::ADD_FB2, 0xc068_64b8),
            (input::PROPERTIES, 0x8004_4509),
            (input::KEYS_DOWN, 0x8060_4518),
            (input::slots(132), 0x8084_450a),
            (
                input::codes::<{ input::KEY_BYTES }>(input::EV_KEY),
                0x8060_4521,
            ),
            (input::axis(input::ABS_MT_SLOT), 0x8018_456f),
        ] {
            assert_eq!(ours as u64, kernels as u64, "{kernels:#x}");
        }
        assert_eq!(drm::XRGB8888, 0x3432_5258);
        assert_eq!(drm::RGB565, 0x3631_4752);
    }
}
