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
//!
//! The picture and the copy given out of it, cut, sized or mirrored, are
//! held within the [`crate::PictureBudget`], with every buffer they are made
//! in, and so is the picture a reader still draws while the next is made.
//! One past it is refused, and its readers fill with their colour, as the
//! desktop's do with no texture, until the item paints differently or the
//! budget changes. A budget that changes keeps each picture that still
//! fits, a frozen one too, and takes again only those it had refused
//! ([`Layers::revalidate`]).

use alloc::vec::Vec;
use core::cell::RefCell;

use ljos_engine::{Engine, LjosType, ObjectId, Value};
use ljos_render::ImageHandle;

use crate::FxHashMap;
use crate::budget::{Owner, PictureBudget, Room};
use crate::item::{Item, LayerProps};

/// The pictures an engine's scene took of layers, by item.
#[derive(Debug, Default)]
pub struct Layers {
    pictures: RefCell<FxHashMap<ObjectId, Picture>>,
    /// The item each reader samples: a picture no reader samples any more
    /// is let go, though its layer stays enabled.
    readers: RefCell<FxHashMap<ObjectId, ObjectId>>,
}

/// A wanted layer's picture.
#[derive(Debug)]
enum Picture {
    /// Not taken yet, or the item has no size.
    Wanted,
    Taken(Taken),
    /// Past the budget: its readers fill with their colour.
    Refused,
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
        let taken = match image {
            Some(picture) => Picture::Taken(Taken {
                picture,
                given: None,
            }),
            None => Picture::Wanted,
        };
        self.pictures.borrow_mut().insert(item, taken);
    }

    /// `item`'s picture did not fit the budget.
    pub(crate) fn refuse(&self, item: ObjectId) {
        self.pictures.borrow_mut().insert(item, Picture::Refused);
    }

    /// Lets `item`'s picture go before it is taken again, and gives its
    /// pixels to be drawn over when nothing else holds them. What a reader
    /// still draws stays until it paints again, so `room` holds it. None
    /// when that does not fit.
    pub(crate) fn retake(&self, item: ObjectId, room: &mut Room) -> Option<Vec<u8>> {
        let old = self.pictures.borrow_mut().insert(item, Picture::Wanted);
        let Some(Picture::Taken(Taken { picture, given })) = old else {
            return Some(Vec::new());
        };
        let drawn = given.as_ref().and_then(|g| still_drawn(g, &picture));
        drop(given);
        if let Some((w, h, bytes)) = drawn {
            room.hold(w, h, bytes)?;
        }
        if picture.holders() == 1 {
            return Some(picture.into_data());
        }
        room.hold(
            picture.width() as usize,
            picture.height() as usize,
            picture.byte_len(),
        )?;
        Some(Vec::new())
    }

    /// Under a budget that changed, in the items' order: each picture taken
    /// is kept when it still fits, a frozen one too, and given out again
    /// under the new budget; one that does not is refused, and taken again
    /// once the item paints differently or the budget changes again. Each
    /// one refused before is wanted again. Gives the items whose readers
    /// paint again, and those taken anew.
    pub(crate) fn revalidate(&self, engine: &Engine) -> (Vec<ObjectId>, Vec<ObjectId>) {
        let budget = engine.extension::<PictureBudget>();
        let items = self.wanted();
        for item in &items {
            budget.release(Owner::Layer(*item));
        }
        let (mut told, mut again) = (Vec::new(), Vec::new());
        let mut pictures = self.pictures.borrow_mut();
        for item in items {
            let Some(picture) = pictures.get_mut(&item) else {
                continue;
            };
            match picture {
                Picture::Wanted => continue,
                Picture::Refused => {
                    *picture = Picture::Wanted;
                    again.push(item);
                }
                Picture::Taken(taken) => {
                    taken.given = None;
                    let p = &taken.picture;
                    let mut room = Room::new(engine, Owner::Layer(item), "layer");
                    let (w, h) = (p.width() as usize, p.height() as usize);
                    if room.hold(w, h, p.byte_len()).is_some() {
                        budget.settle(Owner::Layer(item), p.byte_len(), false);
                    } else {
                        *picture = Picture::Refused;
                        budget.settle(Owner::Layer(item), 0, true);
                    }
                }
            }
            told.push(item);
        }
        (told, again)
    }

    /// Whether `item` has a picture.
    pub(crate) fn has(&self, item: ObjectId) -> bool {
        self.pictures
            .borrow()
            .get(&item)
            .is_some_and(|p| matches!(p, Picture::Taken(_)))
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
            .map(|p| match p {
                Picture::Taken(t) => t.bytes(),
                _ => 0,
            })
            .sum()
    }
}

impl Taken {
    /// The picture's bytes, and those of the copy given out of it.
    fn bytes(&self) -> usize {
        let given = match &self.given {
            Some((_, Ok(Some(g)))) if g.id() != self.picture.id() => g.byte_len(),
            _ => 0,
        };
        self.picture.byte_len() + given
    }

    /// The picture given as `how` says, in place of the copy given before,
    /// within `room`: the picture stays while it is made, and so does the
    /// copy before when a reader still draws it.
    fn give(&mut self, how: How, room: &mut Room) -> Result<Option<ImageHandle>, NoRoom> {
        let before = self.given.take();
        let drawn = before.as_ref().and_then(|g| still_drawn(g, &self.picture));
        drop(before);
        let p = &self.picture;
        let (w, h) = (p.width() as usize, p.height() as usize);
        let image = room
            .hold(w, h, p.byte_len())
            .and_then(|()| drawn.map_or(Some(()), |(w, h, b)| room.hold(w, h, b)))
            .ok_or(NoRoom)
            .and_then(|()| how.give(p, room));
        self.given = Some((how, image.clone()));
        image
    }
}

/// The size and bytes of the copy given out of `picture`, when it is a copy
/// of its own and something besides `given` holds it: a reader that has
/// not painted again since.
fn still_drawn(
    given: &(How, Result<Option<ImageHandle>, NoRoom>),
    picture: &ImageHandle,
) -> Option<(usize, usize, usize)> {
    match given {
        (_, Ok(Some(g))) if g.id() != picture.id() && g.holders() > 1 => {
            Some((g.width() as usize, g.height() as usize, g.byte_len()))
        }
        _ => None,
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

    /// `picture` as it is given, a pixel to a logical pixel, cut, sized
    /// and mirrored: `Ok(None)` when it is cut to nothing, [`NoRoom`] when
    /// `room`, the picture budget, refuses a copy or a buffer it is made
    /// in. Each is asked for before its memory is taken, as the size is the
    /// app's and an allocation that fails aborts a device.
    fn give(&self, picture: &ImageHandle, room: &mut Room) -> Result<Option<ImageHandle>, NoRoom> {
        let (pw, ph) = (picture.width(), picture.height());
        // Clamped to the picture, as the desktop's source rectangle is.
        let [x, y, w, h] = match self.rect {
            Some([x, y, w, h]) => {
                let at = |v: f64| libm::round(v.max(0.0)) as u32;
                let (x, y) = (at(x), at(y));
                let x1 = x.saturating_add(at(w)).min(pw);
                let y1 = y.saturating_add(at(h)).min(ph);
                if x >= x1 || y >= y1 {
                    return Ok(None);
                }
                [x, y, x1 - x, y1 - y]
            }
            None => [0, 0, pw, ph],
        };
        if w == 0 || h == 0 {
            return Ok(None);
        }
        let whole = [x, y, w, h] == [0, 0, pw, ph];
        let flip = self.flip[0] || self.flip[1];
        let Some((dw, dh)) = self.size.filter(|s| *s != (w, h)) else {
            if whole && !flip {
                return Ok(Some(picture.clone()));
            }
            return copy(picture, [x, y, w, h], self.flip, room).map(Some);
        };
        let cut = match whole {
            true => picture.clone(),
            false => copy(picture, [x, y, w, h], [false; 2], room)?,
        };
        let sized = match self.smooth {
            true => smooth(&cut, dw, dh, room)?,
            false => nearest(&cut, dw, dh, room)?,
        };
        drop(cut);
        match flip {
            true => copy(&sized, [0, 0, dw, dh], self.flip, room).map(Some),
            false => Ok(Some(sized)),
        }
    }
}

/// A picture given at a size the device cannot hold: the reader is left
/// its fill colour and the UI goes on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct NoRoom;

/// The `w` by `h` of `p` at `x`, `y`, which is inside it, mirrored across
/// and down by `flip`, in memory `room` holds.
fn copy(
    p: &ImageHandle,
    [x, y, w, h]: [u32; 4],
    flip: [bool; 2],
    room: &mut Room,
) -> Result<ImageHandle, NoRoom> {
    let (x, y, cw, ch) = (x as usize, y as usize, w as usize, h as usize);
    let mut data = room.pixels(cw, ch, 4).ok_or(NoRoom)?;
    let src = p.data();
    let stride = p.width() as usize * 4;
    for (r, out) in data.chunks_exact_mut(cw * 4).enumerate() {
        let row = if flip[1] { ch - 1 - r } else { r };
        let start = (y + row) * stride + x * 4;
        let from = &src[start..start + cw * 4];
        if flip[0] {
            let pixels = from.as_chunks::<4>().0.iter().rev();
            for (o, px) in out.as_chunks_mut::<4>().0.iter_mut().zip(pixels) {
                *o = *px;
            }
        } else {
            out.copy_from_slice(from);
        }
    }
    ImageHandle::from_premultiplied(w, h, data).map_err(|_| NoRoom)
}

/// `p` resampled smoothly to `w` by `h`, once `room` holds what
/// [`ImageHandle::resized`] takes: the row pass's four floats a pixel, the
/// picture, and each axis's spans and weights.
fn smooth(p: &ImageHandle, w: u32, h: u32, room: &mut Room) -> Result<ImageHandle, NoRoom> {
    let (sw, sh) = (p.width() as usize, p.height() as usize);
    let (dw, dh) = (w as usize, h as usize);
    let bytes = (|| {
        let mid = dw.checked_mul(sh)?.checked_mul(16)?;
        let out = dw.checked_mul(dh)?.checked_mul(4)?;
        let spans = dw.checked_add(dh)?.checked_mul(32)?;
        let weights = sw.checked_add(sh)?.checked_mul(4)?;
        mid.checked_add(out)?
            .checked_add(spans)?
            .checked_add(weights)
    })();
    room.admit(dw, dh, bytes).ok_or(NoRoom)?;
    p.resized(w, h).ok_or(NoRoom)
}

/// `p` sized to `w` by `h`, each pixel the one nearest its centre: what an
/// unsmoothed texture of that size shows, in memory `room` holds.
fn nearest(p: &ImageHandle, w: u32, h: u32, room: &mut Room) -> Result<ImageHandle, NoRoom> {
    let (sw, sh) = (p.width(), p.height());
    if sw == 0 || sh == 0 || w == 0 || h == 0 {
        return Err(NoRoom);
    }
    let mut data = room.pixels(w as usize, h as usize, 4).ok_or(NoRoom)?;
    let src = p.data();
    let stride = sw as usize * 4;
    let at = |d: usize, from: u32, to: u32| {
        let s = (d as f64 + 0.5) * f64::from(from) / f64::from(to);
        (s as u32).min(from - 1) as usize
    };
    for (y, row) in data.chunks_exact_mut(w as usize * 4).enumerate() {
        let sy = at(y, sh, h);
        for (x, px) in row.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            let i = sy * stride + at(x, sw, w) * 4;
            px.copy_from_slice(&src[i..i + 4]);
        }
    }
    ImageHandle::from_premultiplied(w, h, data).map_err(|_| NoRoom)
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
    let taken = match pictures.entry(item).or_insert(Picture::Wanted) {
        Picture::Taken(taken) => taken,
        Picture::Wanted => return Texture::Pending,
        Picture::Refused => return Texture::None,
    };
    let image = match &taken.given {
        Some((given, image)) if *given == how => image.clone(),
        _ => {
            let mut room = Room::new(engine, Owner::Layer(item), "layer.textureSize");
            let image = taken.give(how, &mut room);
            let refused = room.is_refused();
            engine
                .extension::<PictureBudget>()
                .settle(Owner::Layer(item), taken.bytes(), refused);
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
