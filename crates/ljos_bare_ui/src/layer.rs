//! Pictures of items whose layer is enabled, for what samples them: a
//! `ShapePath.fillItem` ([`crate::shapes`]).
//!
//! A reader asks for an item's picture while it paints ([`texture`]); that
//! is what tells the scene the picture is wanted. The scene draws each one
//! wanted before it composes a frame, from a hidden copy of the item's
//! nodes that says when what the item paints changed, and tells the
//! readers by `layer.enabled`, so they paint again with the new picture.
//! A picture is the item's box, a pixel to a pixel, as on the desktop,
//! and what the items in it paint: the item's own place, opacity and
//! visibility are not in it. Nothing is drawn for an item nobody samples,
//! and the item itself is drawn in the scene as it is without a layer.
//!
//! What samples a picture is given it as the desktop's `SourcePaint` gives
//! it: cut to `layer.sourceRect`, sized to `layer.textureSize` (smoothly or
//! to the nearest pixel, by `layer.smooth`), mirrored by
//! `layer.textureMirroring` and repeated by `layer.wrapMode`. One that is
//! not `layer.live` keeps the picture it was first given.

use alloc::vec::Vec;
use core::cell::RefCell;

use ljos_engine::{Engine, LjosType, ObjectId, Value};
use ljos_render::ImageHandle;

use crate::FxHashMap;
use crate::item::{Item, LayerProps};

/// The pictures an engine's scene took of layers, by item; `None` for one
/// wanted and not taken yet.
#[derive(Debug, Default)]
pub struct Layers {
    pictures: RefCell<FxHashMap<ObjectId, Option<Taken>>>,
    /// The item each reader samples: a picture no reader samples any more
    /// is let go, though its layer stays enabled.
    readers: RefCell<FxHashMap<ObjectId, ObjectId>>,
}

/// A picture as the scene took it, and the last one given out of it.
#[derive(Debug)]
struct Taken {
    picture: ImageHandle,
    given: Option<(How, Result<Option<ImageHandle>, NoRoom>)>,
}

impl Layers {
    /// The items whose pictures are wanted, in a fixed order.
    pub(crate) fn wanted(&self) -> Vec<ObjectId> {
        let mut items: Vec<ObjectId> = self.pictures.borrow().keys().copied().collect();
        items.sort_unstable();
        items
    }

    /// Keeps `image` as `item`'s picture.
    pub(crate) fn put(&self, item: ObjectId, image: Option<ImageHandle>) {
        let taken = image.map(|picture| Taken {
            picture,
            given: None,
        });
        self.pictures.borrow_mut().insert(item, taken);
    }

    /// Whether `item` has a picture.
    pub(crate) fn has(&self, item: ObjectId) -> bool {
        self.pictures
            .borrow()
            .get(&item)
            .is_some_and(Option::is_some)
    }

    /// Lets `item`'s picture go, and with it the wish for one, until a
    /// reader asks again.
    pub(crate) fn forget(&self, item: ObjectId) {
        self.pictures.borrow_mut().remove(&item);
    }

    /// `obj` is destroyed: as an item, its picture goes; as a reader, what
    /// it sampled goes with it if nothing else samples that.
    pub(crate) fn gone(&self, obj: ObjectId) {
        self.read_by(obj, None);
        self.readers.borrow_mut().retain(|_, item| *item != obj);
        self.forget(obj);
    }

    /// `reader` samples `item` now, or nothing. The picture it sampled
    /// before goes when no other reader samples it.
    pub(crate) fn read_by(&self, reader: ObjectId, item: Option<ObjectId>) {
        let before = {
            let mut readers = self.readers.borrow_mut();
            match item {
                Some(item) => readers.insert(reader, item),
                None => readers.remove(&reader),
            }
        };
        if let Some(old) = before.filter(|old| Some(*old) != item)
            && !self.readers.borrow().values().any(|i| *i == old)
        {
            self.forget(old);
        }
    }

    /// Bytes of the pictures held.
    pub fn bytes(&self) -> usize {
        self.pictures
            .borrow()
            .values()
            .flatten()
            .map(|t| {
                let given = match &t.given {
                    Some((_, Ok(Some(g)))) if g.id() != t.picture.id() => g.byte_len(),
                    _ => 0,
                };
                t.picture.byte_len() + given
            })
            .sum()
    }
}

/// How a layer's picture is given to what samples it: the desktop's
/// `SourcePaint::read_layer`.
#[derive(Clone, Copy, Debug, PartialEq)]
struct How {
    /// `sourceRect`, when it has an area: x, y, width, height.
    rect: Option<[f64; 4]>,
    /// `textureSize` in pixels, when both sides are one or more.
    size: Option<(u32, u32)>,
    smooth: bool,
    wrap: [bool; 2],
    flip: [bool; 2],
}

impl How {
    /// How `item`'s layer says (tracked).
    fn read(engine: &Engine, item: ObjectId) -> Self {
        let props = LayerProps::get();
        let rect = match engine.read(item, props.source_rect) {
            Value::Rect(r) if r.width > 0.0 && r.height > 0.0 => {
                Some([r.x, r.y, r.width, r.height])
            }
            _ => None,
        };
        let size = match engine.read(item, props.texture_size) {
            Value::Size(s) if s.width >= 1.0 && s.height >= 1.0 => {
                Some((libm::round(s.width) as u32, libm::round(s.height) as u32))
            }
            _ => None,
        };
        let wrap = engine.read(item, props.wrap_mode).to_number() as i32;
        let mirror = engine.read(item, props.texture_mirroring).to_number() as i32;
        Self {
            rect,
            size,
            smooth: engine.read(item, props.smooth).to_boolean(),
            wrap: [wrap & 1 != 0, wrap & 2 != 0],
            flip: [mirror & 1 != 0, mirror & 2 == 0],
        }
    }

    /// `picture`, a pixel to a logical pixel, cut, sized and mirrored.
    /// `picture`, as it is given: `Ok(None)` when it is cut to nothing,
    /// [`NoRoom`] when the size it is given at cannot be held.
    fn give(&self, picture: &ImageHandle) -> Result<Option<ImageHandle>, NoRoom> {
        let cut = match self.rect {
            Some([x, y, w, h]) => {
                let at = |v: f64| libm::round(v.max(0.0)) as u32;
                match picture.cropped(at(x), at(y), at(w), at(h)) {
                    Some(cut) => cut,
                    None => return Ok(None),
                }
            }
            None => picture.clone(),
        };
        let sized = match self.size {
            Some((w, h)) if (w, h) != (cut.width(), cut.height()) => {
                // The size is the app's, and what `resized` and `flipped`
                // allocate aborts the device when it cannot be had, so it
                // is asked for first: the picture, its mirrored copy and,
                // smoothed, the row pass's four floats a pixel.
                let out = (w as usize).checked_mul(h as usize).ok_or(NoRoom)?;
                let rows = match self.smooth {
                    true => (w as usize)
                        .checked_mul(cut.height() as usize)
                        .ok_or(NoRoom)?,
                    false => 0,
                };
                let bytes = out
                    .checked_mul(8)
                    .zip(rows.checked_mul(16))
                    .and_then(|(o, r)| o.checked_add(r))
                    .ok_or(NoRoom)?;
                room_for(bytes)?;
                let sized = if self.smooth {
                    cut.resized(w, h)
                } else {
                    nearest(&cut, w, h)
                };
                match sized {
                    Some(sized) => sized,
                    None => return Ok(None),
                }
            }
            _ => cut,
        };
        Ok(Some(sized.flipped(self.flip[0], self.flip[1])))
    }
}

/// A picture given at a size the device cannot hold: the reader is left
/// its fill colour and the UI goes on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct NoRoom;

/// Whether `bytes` can be had now.
fn room_for(bytes: usize) -> Result<(), NoRoom> {
    let mut probe: Vec<u8> = Vec::new();
    probe.try_reserve_exact(bytes).map_err(|_| NoRoom)
}

/// `p` sized to `w` by `h`, each pixel the one nearest its centre: what an
/// unsmoothed texture of that size shows.
fn nearest(p: &ImageHandle, w: u32, h: u32) -> Option<ImageHandle> {
    let (sw, sh) = (p.width(), p.height());
    if sw == 0 || sh == 0 || w == 0 || h == 0 {
        return None;
    }
    let len = (w as usize).checked_mul(h as usize)?.checked_mul(4)?;
    let mut data = Vec::new();
    data.try_reserve_exact(len).ok()?;
    for y in 0..h {
        let sy = ((f64::from(y) + 0.5) * f64::from(sh) / f64::from(h)) as u32;
        for x in 0..w {
            let sx = ((f64::from(x) + 0.5) * f64::from(sw) / f64::from(w)) as u32;
            data.extend_from_slice(&p.pixel(sx.min(sw - 1), sy.min(sh - 1)));
        }
    }
    ImageHandle::from_premultiplied(w, h, data).ok()
}

/// What an item gives a reader that samples it.
#[derive(Clone, Debug)]
pub(crate) enum Texture {
    /// Not a picture: its layer is not enabled, it is no item, or the
    /// size its picture is given at cannot be held.
    None,
    /// A picture the scene has not taken yet, or one that is cut to
    /// nothing.
    Pending,
    /// The picture as it is sampled.
    Picture {
        image: ImageHandle,
        smooth: bool,
        /// Whether it repeats across and down.
        repeat: [bool; 2],
    },
}

/// What `item` gives `reader`, which samples it (tracked), asking the
/// scene for its picture when its layer is enabled.
pub(crate) fn texture(engine: &Engine, reader: ObjectId, item: ObjectId) -> Texture {
    let layers = engine.extension::<Layers>();
    if !engine.is_alive(item) || !engine.untrack(|| engine.inherits(item, Item::static_meta())) {
        layers.read_by(reader, None);
        return Texture::None;
    }
    if !engine.read(item, LayerProps::get().enabled).to_boolean() {
        layers.read_by(reader, None);
        return Texture::None;
    }
    layers.read_by(reader, Some(item));
    // Followed, though the picture does not depend on it: a layer made
    // live again paints what sampled it again, and so the scene takes the
    // picture the item paints by now.
    let _ = engine.read(item, LayerProps::get().live);
    let how = How::read(engine, item);
    let mut pictures = layers.pictures.borrow_mut();
    let Some(taken) = pictures.entry(item).or_insert(None) else {
        return Texture::Pending;
    };
    let image = match &taken.given {
        Some((given, image)) if *given == how => image.clone(),
        _ => {
            let image = how.give(&taken.picture);
            taken.given = Some((how, image.clone()));
            image
        }
    };
    match image {
        Ok(Some(image)) => Texture::Picture {
            image,
            smooth: how.smooth,
            repeat: how.wrap,
        },
        Ok(None) => Texture::Pending,
        Err(NoRoom) => Texture::None,
    }
}

/// `reader` samples no layer now: one whose fill is a colour or a
/// gradient, or that is gone.
pub(crate) fn unread(engine: &Engine, reader: ObjectId) {
    engine.extension::<Layers>().read_by(reader, None);
}

/// Whether `item`'s layer is enabled, read without following it.
pub(crate) fn enabled(engine: &Engine, item: ObjectId) -> bool {
    engine.is_alive(item)
        && engine.untrack(|| engine.read(item, LayerProps::get().enabled).to_boolean())
}

/// Whether `item`'s layer takes a new picture when what it paints
/// changes, read without following it.
pub(crate) fn live(engine: &Engine, item: ObjectId) -> bool {
    engine.untrack(|| engine.read(item, LayerProps::get().live).to_boolean())
}
