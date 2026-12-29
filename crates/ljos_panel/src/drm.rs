//! A screen on DRM, the kernel's own interface to displays.
//!
//! The program has one buffer in memory the display reads ("dumb": no
//! graphics processor is asked for anything), and writes the lines it
//! changed straight into it. A frame therefore costs what it changed, not a
//! whole picture copied or flipped; what a display is reading while its
//! lines are written may show half of the change for one refresh.

use std::fs::File;
use std::io;
use std::os::fd::AsFd;
use std::path::Path;

use ljos_bare::Band;
use rustix::io::Errno;
use rustix::ioctl::Opcode;

use crate::map::{Canvas, Layout};
use crate::pixels::Format;
use crate::screen::{DeviceError, Notify, Screen};
use crate::sys::{self, Plain, drm};

/// The screen of the DRM device at `path`: the first display connected to
/// it, in the mode the display prefers.
///
/// # Errors
/// [`DeviceError::NotAScreen`] when it is no DRM device, or has no display
/// of its own.
pub fn open(path: &Path) -> Result<Screen, DeviceError> {
    let card = File::options()
        .read(true)
        .write(true)
        .open(path)
        .map_err(DeviceError::Open)?;
    let card = Card { file: card };
    let mut dumb = drm::GetCap {
        capability: drm::CAP_DUMB_BUFFER,
        ..Default::default()
    };
    card.ask("whether it has buffers", drm::GET_CAP, &mut dumb)
        .map_err(or_no_screen)?;
    if dumb.value == 0 {
        return Err(DeviceError::NotAScreen);
    }
    let (crtcs, connectors) = card.resources().map_err(or_no_screen)?;
    if crtcs.is_empty() || connectors.is_empty() {
        return Err(DeviceError::NotAScreen);
    }
    let output = card
        .output(&crtcs, &connectors)?
        .ok_or(DeviceError::NoDisplay)?;
    card.show(output)
}

/// Whether another program has the displays of the DRM device at `path`.
///
/// # Errors
/// The device cannot be opened, or does not say.
pub fn is_held(path: &Path) -> io::Result<bool> {
    // The kernel gives a device no program holds to the one that opens it,
    // until it is closed: here, at the end of this.
    let card = File::options().read(true).write(true).open(path)?;
    // SAFETY: the call's own structure, which names no memory.
    let answer = unsafe { sys::call(&card, drm::AUTH_MAGIC, &mut drm::Auth::default()) };
    held(answer.err())
}

/// What a call only the holder may make says of who asks. To the holder it
/// says that there is no program of the number 0 to let in, which there
/// never is. Any other answer is of something else, and tells nothing of a
/// holder.
fn held(answer: Option<Errno>) -> io::Result<bool> {
    match answer {
        None | Some(Errno::INVAL) => Ok(false),
        Some(Errno::ACCESS) => Ok(true),
        Some(errno) => Err(errno.into()),
    }
}

struct Card {
    file: File,
}

/// A display and what drives it.
#[derive(Clone, Copy, Debug)]
struct Output {
    connector: u32,
    crtc: u32,
    mode: drm::ModeInfo,
}

impl Card {
    /// A call whose structure names no memory.
    fn ask<T: Plain>(
        &self,
        what: &'static str,
        opcode: Opcode,
        value: &mut T,
    ) -> Result<(), DeviceError> {
        // SAFETY: each caller passes the structure of the opcode, with no
        // address in it.
        unsafe { sys::call(&self.file, opcode, value) }
            .map(drop)
            .map_err(|errno| refused(what, errno))
    }

    /// What drives displays, and what they are connected to.
    fn resources(&self) -> Result<(Vec<u32>, Vec<u32>), DeviceError> {
        const WHAT: &str = "the displays it has";
        loop {
            let mut counts = drm::CardRes::default();
            self.ask(WHAT, drm::GET_RESOURCES, &mut counts)?;
            let mut crtcs = vec![0; counts.count_crtcs as usize];
            let mut connectors = vec![0; counts.count_connectors as usize];
            let mut lists = drm::CardRes {
                crtc_ids: sys::address(&mut crtcs),
                count_crtcs: counts.count_crtcs,
                connector_ids: sys::address(&mut connectors),
                count_connectors: counts.count_connectors,
                ..Default::default()
            };
            // SAFETY: the two lists are as long as said, and no other is
            // asked for.
            unsafe { sys::call(&self.file, drm::GET_RESOURCES, &mut lists) }
                .map_err(|errno| refused(WHAT, errno))?;
            // A connector may have come between the calls, as a dock's do:
            // there was no room for it, so all are asked for again.
            if lists.count_crtcs > counts.count_crtcs
                || lists.count_connectors > counts.count_connectors
            {
                continue;
            }
            // Or one has gone.
            crtcs.truncate(lists.count_crtcs as usize);
            connectors.truncate(lists.count_connectors as usize);
            return Ok((crtcs, connectors));
        }
    }

    /// The first display that is connected; without one, the first that
    /// cannot tell and has modes all the same.
    fn output(&self, crtcs: &[u32], connectors: &[u32]) -> Result<Option<Output>, DeviceError> {
        let mut unsure = None;
        for &connector in connectors {
            let (found, modes, encoders) = match self.connector(connector) {
                Ok(found) => found,
                // Unplugged since the list was read.
                Err(Errno::NOENT) => continue,
                Err(errno) => return Err(refused("what is connected", errno)),
            };
            if found.connection == drm::DISCONNECTED {
                continue;
            }
            let Some(mode) = mode_of(&modes) else {
                continue;
            };
            let Some(crtc) = self.crtc(found.encoder_id, &encoders, crtcs) else {
                continue;
            };
            let output = Output {
                connector,
                crtc,
                mode,
            };
            if found.connection == drm::CONNECTED {
                return Ok(Some(output));
            }
            unsure.get_or_insert(output);
        }
        Ok(unsure)
    }

    #[allow(clippy::type_complexity)]
    fn connector(
        &self,
        id: u32,
    ) -> Result<(drm::GetConnector, Vec<drm::ModeInfo>, Vec<u32>), Errno> {
        // With no room for modes the kernel looks at what is plugged in
        // now, not at what it last saw.
        let mut found = drm::GetConnector {
            connector_id: id,
            ..Default::default()
        };
        // SAFETY: every count is zero, so no address is read.
        unsafe { sys::call(&self.file, drm::GET_CONNECTOR, &mut found) }?;
        if found.count_modes == 0 {
            return Ok((found, Vec::new(), Vec::new()));
        }
        let mut modes = vec![drm::ModeInfo::default(); found.count_modes as usize];
        let mut encoders = vec![0; found.count_encoders as usize];
        let mut lists = drm::GetConnector {
            connector_id: id,
            modes: sys::address(&mut modes),
            count_modes: found.count_modes,
            encoders: sys::address(&mut encoders),
            count_encoders: found.count_encoders,
            ..Default::default()
        };
        // SAFETY: the lists are as long as said, and the kernel fills one
        // only when all of it fits.
        unsafe { sys::call(&self.file, drm::GET_CONNECTOR, &mut lists) }?;
        if lists.count_modes as usize > modes.len() {
            modes.clear();
        }
        if lists.count_encoders as usize > encoders.len() {
            encoders.clear();
        }
        modes.truncate(lists.count_modes as usize);
        encoders.truncate(lists.count_encoders as usize);
        Ok((lists, modes, encoders))
    }

    /// What drives the display now, through the encoder `current`, or
    /// what can.
    fn crtc(&self, current: u32, encoders: &[u32], crtcs: &[u32]) -> Option<u32> {
        let encoder = |id| {
            let mut found = drm::GetEncoder {
                encoder_id: id,
                ..Default::default()
            };
            self.ask("an encoder", drm::GET_ENCODER, &mut found)
                .ok()
                .map(|()| found)
        };
        if current != 0
            && let Some(found) = encoder(current)
            && found.crtc_id != 0
        {
            return Some(found.crtc_id);
        }
        encoders
            .iter()
            .filter_map(|&id| encoder(id))
            .find_map(|found| crtc_among(found.possible_crtcs, crtcs))
    }

    /// Puts an empty picture on `output`, as deep as the device prefers.
    fn show(self, output: Output) -> Result<Screen, DeviceError> {
        let mut depth = drm::GetCap {
            capability: drm::CAP_DUMB_PREFERRED_DEPTH,
            ..Default::default()
        };
        // A device that does not say takes thirty-two bits.
        let _ = self.ask("the depth", drm::GET_CAP, &mut depth);
        let mut formats = [Format::Xrgb8888, Format::Rgb565];
        if depth.value == 16 {
            formats.reverse();
        }
        let buffer = first_shown(formats, |format| self.show_in(&output, format))?;
        Ok(Screen {
            canvas: buffer.canvas,
            notify: Box::new(Dirty {
                file: self.file,
                fb: buffer.id,
                clips: Vec::new(),
                width: output.mode.hdisplay,
                takes: true,
            }),
        })
    }

    /// Puts an empty picture of `format` on `output`. A device may make a
    /// buffer in a format that this display's own picture cannot have, and
    /// says so only here.
    fn show_in(&self, output: &Output, format: Format) -> Result<Buffer, DeviceError> {
        let buffer = self.buffer(output, format)?;
        let mut connector = [output.connector];
        let mut set = drm::Crtc {
            set_connectors: sys::address(&mut connector),
            count_connectors: 1,
            crtc_id: output.crtc,
            fb_id: buffer.id,
            mode_valid: 1,
            mode: output.mode,
            ..Default::default()
        };
        // SAFETY: the list is of one connector, as said.
        let shown = unsafe { sys::call(&self.file, drm::SET_CRTC, &mut set) };
        if let Err(errno) = shown {
            let mut id = buffer.id;
            let _ = self.ask("the picture back", drm::REMOVE_FB, &mut id);
            self.give_back(buffer.handle);
            return Err(match errno {
                Errno::ACCESS | Errno::PERM | Errno::BUSY => DeviceError::Taken,
                errno => refused("the picture on the display", errno),
            });
        }
        Ok(buffer)
    }

    /// Lets go of a buffer's memory, which is large, when another is tried.
    fn give_back(&self, handle: u32) {
        let mut gone = drm::DestroyDumb { handle };
        let _ = self.ask("the memory back", drm::DESTROY_DUMB, &mut gone);
    }

    /// A buffer as large as the mode, which the device can show.
    fn buffer(&self, output: &Output, format: Format) -> Result<Buffer, DeviceError> {
        let (width, height) = (output.mode.hdisplay, output.mode.vdisplay);
        let mut made = drm::CreateDumb {
            width: width.into(),
            height: height.into(),
            bpp: format.bytes() as u32 * 8,
            ..Default::default()
        };
        self.ask("memory for the picture", drm::CREATE_DUMB, &mut made)?;
        self.buffer_in(&made, format, (width, height))
            .inspect_err(|_| self.give_back(made.handle))
    }

    fn buffer_in(
        &self,
        made: &drm::CreateDumb,
        format: Format,
        (width, height): (u16, u16),
    ) -> Result<Buffer, DeviceError> {
        let mut fb = drm::FbCmd2 {
            width: width.into(),
            height: height.into(),
            pixel_format: match format {
                Format::Rgb565 => drm::RGB565,
                _ => drm::XRGB8888,
            },
            ..Default::default()
        };
        fb.handles[0] = made.handle;
        fb.pitches[0] = made.pitch;
        // Mapped first: a buffer the display was given is one more thing
        // to take back.
        let mut map = drm::MapDumb {
            handle: made.handle,
            ..Default::default()
        };
        self.ask("where the picture's memory is", drm::MAP_DUMB, &mut map)?;
        let layout = Layout {
            width,
            height,
            format,
            start: 0,
            pitch: made.pitch as usize,
        };
        let canvas = usize::try_from(made.size)
            .map_err(|_| io::ErrorKind::OutOfMemory.into())
            .and_then(|size| Canvas::map(&self.file, map.offset, size, layout))
            .map_err(|source| DeviceError::Refused {
                what: "the picture's memory",
                source,
            })?;
        self.ask("the picture's format", drm::ADD_FB2, &mut fb)?;
        Ok(Buffer {
            id: fb.fb_id,
            handle: made.handle,
            canvas,
        })
    }
}

struct Buffer {
    id: u32,
    /// Its memory's.
    handle: u32,
    canvas: Canvas,
}

/// What `show` gives for the first of `formats` it can show. Of two that
/// are refused the reason is the first's, the one the device prefers; a
/// display another program has is not asked for again in another format.
fn first_shown<T>(
    [first, second]: [Format; 2],
    show: impl Fn(Format) -> Result<T, DeviceError>,
) -> Result<T, DeviceError> {
    match show(first) {
        Err(why) if !matches!(why, DeviceError::Taken) => match show(second) {
            Err(DeviceError::Taken) => Err(DeviceError::Taken),
            Err(_) => Err(why),
            shown => shown,
        },
        shown => shown,
    }
}

fn refused(what: &'static str, errno: Errno) -> DeviceError {
    DeviceError::Refused {
        what,
        source: errno.into(),
    }
}

/// What `why` says of a device asked whether it shows a picture at all: a
/// file, a terminal and a device with no display refuse the question.
fn or_no_screen(why: DeviceError) -> DeviceError {
    let DeviceError::Refused { source, .. } = &why else {
        return why;
    };
    match Errno::from_io_error(source) {
        Some(Errno::NOTTY | Errno::OPNOTSUPP | Errno::INVAL | Errno::NOSYS) => {
            DeviceError::NotAScreen
        }
        _ => why,
    }
}

/// The mode a display is made for, or the first it has.
fn mode_of(modes: &[drm::ModeInfo]) -> Option<drm::ModeInfo> {
    modes
        .iter()
        .find(|mode| mode.kind & drm::MODE_PREFERRED != 0)
        .or(modes.first())
        .copied()
}

/// The first of `crtcs` whose place in the list is a bit of `possible`.
fn crtc_among(possible: u32, crtcs: &[u32]) -> Option<u32> {
    crtcs
        .iter()
        .zip(0..u32::BITS)
        .find(|&(_, place)| possible & (1 << place) != 0)
        .map(|(&crtc, _)| crtc)
}

/// Tells the device which lines changed. One that reads its memory at every
/// refresh takes no such call and is not asked twice; one that sends the
/// picture over a wire (a small SPI or USB panel) shows nothing without it.
#[derive(Debug)]
struct Dirty {
    file: File,
    fb: u32,
    /// The lines written since the last frame, as whole rectangles.
    clips: Vec<drm::ClipRect>,
    width: u16,
    takes: bool,
}

impl Notify for Dirty {
    fn wrote(&mut self, band: Band) {
        if self.takes {
            add_clip(&mut self.clips, self.width, band);
        }
    }

    fn shown(&mut self) {
        if self.clips.is_empty() {
            return;
        }
        let mut dirty = drm::DirtyCmd {
            fb_id: self.fb,
            num_clips: self.clips.len() as u32,
            clips: sys::address(&mut self.clips),
            ..Default::default()
        };
        // SAFETY: the rectangles are as many as said.
        let told = unsafe { sys::call(self.file.as_fd(), drm::DIRTY_FB, &mut dirty) };
        self.clips.clear();
        // Any other refusal (the display is another program's while its
        // terminal is shown) is of this frame alone.
        if matches!(told, Err(Errno::NOSYS | Errno::OPNOTSUPP)) {
            self.takes = false;
        }
    }
}

/// Adds the lines of `band` to `clips`: to the last of them where they
/// follow it, or where there is room for no more.
fn add_clip(clips: &mut Vec<drm::ClipRect>, width: u16, band: Band) {
    let full = clips.len() == drm::MAX_CLIPS;
    match clips.last_mut() {
        Some(last) if full || last.y2 == band.top => {
            last.y1 = last.y1.min(band.top);
            last.y2 = last.y2.max(band.end());
        }
        _ => clips.push(drm::ClipRect {
            x1: 0,
            y1: band.top,
            x2: width,
            y2: band.end(),
        }),
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use ljos_bare::Band;
    use rustix::io::Errno;

    use super::{add_clip, crtc_among, first_shown, held, mode_of, refused};
    use crate::pixels::Format;
    use crate::screen::DeviceError;
    use crate::sys::drm::{ClipRect, MAX_CLIPS, MODE_PREFERRED, ModeInfo};

    fn mode(hdisplay: u16, kind: u32) -> ModeInfo {
        ModeInfo {
            hdisplay,
            kind,
            ..ModeInfo::default()
        }
    }

    #[test]
    fn a_device_is_held_when_the_holders_call_is_not_allowed() {
        assert!(held(Some(Errno::ACCESS)).unwrap());
        for answer in [None, Some(Errno::INVAL)] {
            assert!(!held(answer).unwrap(), "{answer:?}");
        }
        // Neither says that the display is free.
        for answer in [Errno::PERM, Errno::NOTTY, Errno::NODEV] {
            let error = held(Some(answer)).unwrap_err();
            assert_eq!(error.raw_os_error(), Some(answer.raw_os_error()));
        }
    }

    #[test]
    fn a_format_the_display_refuses_is_followed_by_the_other() {
        const FORMATS: [Format; 2] = [Format::Xrgb8888, Format::Rgb565];
        fn refuse(what: &'static str) -> Result<Format, DeviceError> {
            Err(refused(what, Errno::INVAL))
        }
        let tried = Cell::new(0);
        let shown = |answers: [fn() -> Result<Format, DeviceError>; 2]| {
            tried.set(0);
            first_shown(FORMATS, |format| {
                let at = tried.replace(tried.get() + 1);
                assert_eq!(format, FORMATS[at]);
                answers[at]()
            })
        };
        let first = shown([|| Ok(Format::Xrgb8888), || unreachable!()]);
        assert!(matches!(first, Ok(Format::Xrgb8888)));
        let second = shown([|| refuse("first"), || Ok(Format::Rgb565)]);
        assert!(matches!(second, Ok(Format::Rgb565)));
        let neither = shown([|| refuse("first"), || refuse("second")]);
        assert!(matches!(
            neither,
            Err(DeviceError::Refused { what: "first", .. })
        ));
        // Another program has it, in whatever format.
        let taken = shown([|| Err(DeviceError::Taken), || unreachable!()]);
        assert!(matches!(taken, Err(DeviceError::Taken)));
        assert_eq!(tried.get(), 1);
    }

    #[test]
    fn a_display_shows_the_mode_it_prefers() {
        let chosen = |modes: &[ModeInfo]| mode_of(modes).map(|mode| mode.hdisplay);
        assert_eq!(chosen(&[]), None);
        assert_eq!(chosen(&[mode(800, 0), mode(640, 0)]), Some(800));
        let preferred = [mode(800, 0), mode(480, MODE_PREFERRED | 0x40)];
        assert_eq!(chosen(&preferred), Some(480));
    }

    #[test]
    fn what_can_drive_a_display_is_named_by_its_place() {
        assert_eq!(crtc_among(0b110, &[31, 32, 33]), Some(32));
        assert_eq!(crtc_among(0b1000, &[31, 32, 33]), None);
        assert_eq!(crtc_among(0, &[31]), None);
    }

    #[test]
    fn lines_that_follow_each_other_are_one_rectangle() {
        let clip = |y1, y2| ClipRect {
            x1: 0,
            y1,
            x2: 9,
            y2,
        };
        let mut clips = Vec::new();
        for (top, rows) in [(0, 4), (4, 4), (10, 1)] {
            add_clip(&mut clips, 9, Band { top, rows });
        }
        assert_eq!(clips, [clip(0, 8), clip(10, 11)]);
        for at in 0..1000 {
            add_clip(
                &mut clips,
                9,
                Band {
                    top: 20 + at * 2,
                    rows: 1,
                },
            );
        }
        assert_eq!(clips.len(), MAX_CLIPS);
        // The last holds every line there was no rectangle for.
        assert_eq!(clips[MAX_CLIPS - 1].y2, 20 + 999 * 2 + 1);
    }
}
