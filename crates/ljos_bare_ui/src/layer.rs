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
//! A picture may have others in it: a layer's, through a `Shape` in the
//! item, and a [`crate::MultiEffect`]'s. Those are brought up to date before
//! it, and what samples each is told as soon as it is taken, so one taking
//! has them all as the frame shows them.
//!
//! What samples a picture is given it as the desktop's `SourcePaint` gives
//! it: cut to `layer.sourceRect`, sized to `layer.textureSize` (smoothly or
//! to the nearest pixel, by `layer.smooth`), mirrored by
//! `layer.textureMirroring` and repeated by `layer.wrapMode`. One that is
//! not `layer.live` keeps the picture the frame that first takes it ends
//! with, and in it whatever each layer in it gave in that frame: its
//! picture, or the colour its reader fills with when it was not enabled yet
//! or past the budget. Nothing that comes later gets in, as in Qt, and so
//! nothing is asked again for it.
//!
//! The picture and the copy given out of it, cut, sized or mirrored, are
//! held within the [`crate::PictureBudget`], with every buffer they are made
//! in, and so is each picture let go while a reader or the last frame still
//! draws it. One past it is refused, and its readers fill with their
//! colour, as the desktop's do with no texture, until the item paints
//! differently, the budget changes, or a frame frees what the one before
//! held. A budget that changes keeps each picture that still fits, a
//! frozen one too, and takes again only those it had refused
//! ([`Layers::revalidate`]).

use alloc::vec::Vec;
use core::cell::{Cell, RefCell};

use ljos_engine::{Engine, LjosType, ObjectId, Value};
use ljos_render::ImageHandle;

use crate::FxHashMap;
use crate::budget::{Owner, PictureBudget, Room};
use crate::item::{Item, LayerProps};

/// The pictures an engine's scene took of layers, by item.
#[derive(Debug, Default)]
pub struct Layers {
    pictures: RefCell<FxHashMap<ObjectId, Picture>>,
    /// By `Shape`, the paths it draws that sample a layer, and which: a
    /// picture no reader samples any more is let go, though its layer stays
    /// enabled. A path that more than one Shape draws reads for each, as
    /// the picture is drawn in every one of them.
    readers: RefCell<FxHashMap<ObjectId, Vec<Read>>>,
    /// The frame being made, counted by [`Self::next_frame`].
    frame: Cell<u64>,
}

/// What a reader, a `ShapePath`, samples in one `Shape`.
#[derive(Clone, Copy, Debug)]
struct Read {
    reader: ObjectId,
    item: ObjectId,
}

/// A wanted layer's picture.
#[derive(Debug)]
enum Picture {
    /// To be taken before the next frame is composed.
    Wanted,
    /// Taken, of an item with no size: taken again when it paints
    /// differently.
    Empty,
    Taken(Taken),
    /// Past the budget: its readers fill with their colour.
    Refused,
}

/// A picture as the scene took it, and the last one given out of it.
#[derive(Debug)]
struct Taken {
    picture: ImageHandle,
    /// The frame it was taken in.
    frame: u64,
    given: Option<(How, Result<Option<ImageHandle>, NoRoom>)>,
}

impl Layers {
    /// The items whose pictures are wanted, in a fixed order.
    pub(crate) fn wanted(&self) -> Vec<ObjectId> {
        let mut items: Vec<ObjectId> = self.pictures.borrow().keys().copied().collect();
        items.sort_unstable();
        items
    }

    /// The layers read, each with a `Shape` its picture is drawn by.
    pub(crate) fn drawn(&self) -> Vec<(ObjectId, ObjectId)> {
        let readers = self.readers.borrow();
        (readers.iter())
            .flat_map(|(shape, reads)| reads.iter().map(|r| (r.item, *shape)))
            .collect()
    }

    /// Another frame starts: a layer that is not live and has a picture
    /// keeps it from here on.
    pub(crate) fn next_frame(&self) {
        self.frame.set(self.frame.get().wrapping_add(1));
    }

    /// Keeps `image` as `item`'s picture.
    pub(crate) fn put(&self, item: ObjectId, image: Option<ImageHandle>) {
        let taken = match image {
            Some(picture) => Picture::Taken(Taken {
                picture,
                frame: self.frame.get(),
                given: None,
            }),
            None => Picture::Empty,
        };
        self.pictures.borrow_mut().insert(item, taken);
    }

    /// `item`'s picture did not fit the budget.
    pub(crate) fn refuse(&self, item: ObjectId) {
        self.pictures.borrow_mut().insert(item, Picture::Refused);
    }

    /// Whether `item`'s picture is to be taken: a reader asked for it
    /// first, or asked again for one refused.
    pub(crate) fn is_wanted(&self, item: ObjectId) -> bool {
        matches!(self.pictures.borrow().get(&item), Some(Picture::Wanted))
    }

    /// Lets `item`'s picture go before it is taken again, and gives its
    /// pixels to be drawn over when nothing else holds them. What a reader
    /// or the last frame still draws is left to `budget`, which counts it
    /// until they let it go too.
    pub(crate) fn retake(&self, item: ObjectId, budget: &PictureBudget) -> Vec<u8> {
        let old = self.pictures.borrow_mut().insert(item, Picture::Wanted);
        let Some(Picture::Taken(taken)) = old else {
            return Vec::new();
        };
        let Taken { picture, given, .. } = taken;
        leave_given(given, &picture, budget);
        if picture.holders() == 1 {
            return picture.into_data();
        }
        budget.leave_image(picture);
        Vec::new()
    }

    /// Lets each refused picture, and each copy refused, be asked for
    /// again: the frame before held what they did not fit beside, and has
    /// let it go. Gives the items whose readers paint again.
    pub(crate) fn ask_again(&self) -> Vec<ObjectId> {
        let mut told = Vec::new();
        for (item, picture) in self.pictures.borrow_mut().iter_mut() {
            match picture {
                Picture::Refused => *picture = Picture::Wanted,
                Picture::Taken(taken) if matches!(taken.given, Some((_, Err(NoRoom)))) => {
                    taken.given = None;
                }
                _ => continue,
            }
            told.push(*item);
        }
        told.sort_unstable();
        told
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
                Picture::Wanted | Picture::Empty => continue,
                Picture::Refused => {
                    *picture = Picture::Wanted;
                    again.push(item);
                }
                Picture::Taken(taken) => {
                    // A reader still draws the copy until it paints again,
                    // with the copy given under the new budget.
                    leave_given(taken.given.take(), &taken.picture, &budget);
                    let p = &taken.picture;
                    let mut room = Room::new(engine, Owner::Layer(item), "layer");
                    let (w, h) = (p.width() as usize, p.height() as usize);
                    if room.hold(w, h, p.byte_len()).is_some() {
                        budget.settle(Owner::Layer(item), p.byte_len(), false);
                    } else {
                        if let Picture::Taken(taken) = core::mem::replace(picture, Picture::Refused)
                        {
                            budget.leave_image(taken.picture);
                        }
                        budget.settle(Owner::Layer(item), 0, true);
                    }
                }
            }
            told.push(item);
        }
        (told, again)
    }

    /// Whether `item` is still sampled.
    pub(crate) fn is_sampled(&self, item: ObjectId) -> bool {
        self.pictures.borrow().contains_key(&item)
    }

    /// Whether `item` has a picture from a frame before, which stays when
    /// its layer is not live. One taken in this frame may be taken again in
    /// it, with a picture that fits only once the frame has let others go.
    pub(crate) fn has_from_before(&self, item: ObjectId) -> bool {
        self.pictures
            .borrow()
            .get(&item)
            .is_some_and(|p| matches!(p, Picture::Taken(t) if t.frame != self.frame.get()))
    }

    /// Lets `item`'s picture go, and with it the wish for one and its
    /// share of `budget`, until a reader asks again. What a reader or the
    /// last frame still draws is left to `budget`.
    pub(crate) fn forget(&self, item: ObjectId, budget: &PictureBudget) {
        let old = self.pictures.borrow_mut().remove(&item);
        if let Some(Picture::Taken(taken)) = old {
            leave_given(taken.given, &taken.picture, budget);
            budget.leave_image(taken.picture);
        }
        budget.release(Owner::Layer(item));
    }

    /// `item` is no longer shown: its picture goes, left to `budget` while
    /// something still draws it, and it is taken again once the item is
    /// shown again and a reader still samples it.
    pub(crate) fn let_go(&self, item: ObjectId, budget: &PictureBudget) {
        let mut pictures = self.pictures.borrow_mut();
        if let Some(picture) = pictures.get_mut(&item)
            && let Picture::Taken(taken) = core::mem::replace(picture, Picture::Wanted)
        {
            leave_given(taken.given, &taken.picture, budget);
            budget.leave_image(taken.picture);
        }
        budget.release(Owner::Layer(item));
    }

    /// `obj` is destroyed: as an item, its picture goes; as a reader or a
    /// `Shape`, what it sampled goes with it if nothing else samples that.
    pub(crate) fn gone(&self, obj: ObjectId, budget: &PictureBudget) {
        let mut dropped = Vec::new();
        {
            let mut readers = self.readers.borrow_mut();
            dropped.extend(readers.remove(&obj).into_iter().flatten().map(|r| r.item));
            readers.retain(|_, reads| {
                reads.retain(|r| {
                    if r.reader == obj {
                        dropped.push(r.item);
                    }
                    r.reader != obj && r.item != obj
                });
                !reads.is_empty()
            });
        }
        for item in dropped {
            self.forget_unread(item, budget);
        }
        self.forget(obj, budget);
    }

    /// `reader` samples `item` in `shape` now, or nothing. The picture it
    /// sampled there before goes when nothing else samples it.
    fn read_by(
        &self,
        shape: ObjectId,
        reader: ObjectId,
        item: Option<ObjectId>,
        budget: &PictureBudget,
    ) {
        let before = {
            let mut readers = self.readers.borrow_mut();
            let mut before = None;
            if let Some(reads) = readers.get_mut(&shape)
                && let Some(at) = reads.iter().position(|r| r.reader == reader)
            {
                before = Some(reads.swap_remove(at).item);
                if reads.is_empty() && item.is_none() {
                    readers.remove(&shape);
                }
            }
            if let Some(item) = item {
                let reads = readers.entry(shape).or_default();
                reads.push(Read { reader, item });
            }
            before
        };
        if let Some(old) = before.filter(|old| Some(*old) != item) {
            self.forget_unread(old, budget);
        }
    }

    /// `shape` draws `paths` and no other: what one it drew before sampled
    /// there goes when nothing else samples it.
    pub(crate) fn drawn_by(&self, shape: ObjectId, paths: &[ObjectId], budget: &PictureBudget) {
        let left: Vec<ObjectId> = match self.readers.borrow().get(&shape) {
            Some(reads) => (reads.iter().map(|r| r.reader))
                .filter(|reader| !paths.contains(reader))
                .collect(),
            None => return,
        };
        for reader in left {
            self.read_by(shape, reader, None, budget);
        }
    }

    /// Lets `item`'s picture go when no reader samples it.
    fn forget_unread(&self, item: ObjectId, budget: &PictureBudget) {
        let read = (self.readers.borrow().values().flatten()).any(|r| r.item == item);
        if !read {
            self.forget(item, budget);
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

    /// The picture given as `how` says within `room`, which the copy
    /// given before was left to the budget for: the picture stays while it
    /// is made.
    fn give(&mut self, how: How, room: &mut Room) -> Result<Option<ImageHandle>, NoRoom> {
        let p = &self.picture;
        let (w, h) = (p.width() as usize, p.height() as usize);
        let image = room
            .hold(w, h, p.byte_len())
            .ok_or(NoRoom)
            .and_then(|()| how.give(p, room));
        self.given = Some((how, image.clone()));
        image
    }
}

/// Lets the copy `given` out of `picture` go, left to `budget` while a
/// reader or the last frame still draws it. The picture given as it is
/// stays with the picture.
fn leave_given(
    given: Option<(How, Result<Option<ImageHandle>, NoRoom>)>,
    picture: &ImageHandle,
    budget: &PictureBudget,
) {
    if let Some((_, Ok(Some(g)))) = given
        && g.id() != picture.id()
    {
        budget.leave_image(g);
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

/// `p` resampled smoothly to `w` by `h`, once `room` holds the most
/// [`ImageHandle::resized`] takes, which asks for each buffer fallibly.
fn smooth(p: &ImageHandle, w: u32, h: u32, room: &mut Room) -> Result<ImageHandle, NoRoom> {
    room.admit(w as usize, h as usize, p.resize_bytes(w, h))
        .ok_or(NoRoom)?;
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

/// What `item` gives `reader`, which samples it in `shape` (tracked), asking
/// the scene for its picture when its layer is enabled.
pub(crate) fn texture(
    engine: &Engine,
    shape: ObjectId,
    reader: ObjectId,
    item: ObjectId,
) -> Texture {
    let layers = engine.extension::<Layers>();
    let budget = engine.extension::<PictureBudget>();
    if !engine.is_alive(item) || !engine.untrack(|| engine.inherits(item, Item::static_meta())) {
        layers.read_by(shape, reader, None, &budget);
        return Texture::None;
    }
    if !engine.read(item, LayerProps::get().enabled).to_boolean() {
        layers.read_by(shape, reader, None, &budget);
        return Texture::None;
    }
    layers.read_by(shape, reader, Some(item), &budget);
    // Followed, though the picture does not depend on it: a layer made
    // live again paints what sampled it again, and so the scene takes the
    // picture the item paints by now.
    let _ = engine.read(item, LayerProps::get().live);
    let how = How::read(engine, item);
    let mut pictures = layers.pictures.borrow_mut();
    let taken = match pictures.entry(item).or_insert(Picture::Wanted) {
        Picture::Taken(taken) => taken,
        Picture::Wanted | Picture::Empty => return Texture::Pending,
        Picture::Refused => return Texture::None,
    };
    let image = match &taken.given {
        Some((given, image)) if *given == how => image.clone(),
        _ => {
            // Left before the room is asked for, so the new copy is not
            // given the memory a reader still draws.
            leave_given(taken.given.take(), &taken.picture, &budget);
            let mut room = Room::new(engine, Owner::Layer(item), "layer.textureSize");
            let image = taken.give(how, &mut room);
            let refused = room.is_refused();
            budget.settle(Owner::Layer(item), taken.bytes(), refused);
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

/// `reader` samples no layer in `shape` now: its fill is a colour or a
/// gradient.
pub(crate) fn unread(engine: &Engine, shape: ObjectId, reader: ObjectId) {
    let budget = engine.extension::<PictureBudget>();
    let layers = engine.extension::<Layers>();
    layers.read_by(shape, reader, None, &budget);
}

/// `shape` draws `paths` now, and what it drew before samples nothing in it.
pub(crate) fn drawn_by(engine: &Engine, shape: ObjectId, paths: &[ObjectId]) {
    let budget = engine.extension::<PictureBudget>();
    let layers = engine.extension::<Layers>();
    layers.drawn_by(shape, paths, &budget);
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
