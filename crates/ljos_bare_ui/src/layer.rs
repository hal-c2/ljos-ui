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

use alloc::vec::Vec;
use core::cell::RefCell;

use ljos_engine::{Engine, LjosType, ObjectId};
use ljos_render::ImageHandle;

use crate::FxHashMap;
use crate::item::{Item, LayerProps};

/// The pictures an engine's scene took of layers, by item; `None` for one
/// wanted and not taken yet.
#[derive(Debug, Default)]
pub struct Layers {
    pictures: RefCell<FxHashMap<ObjectId, Option<ImageHandle>>>,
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
        self.pictures.borrow_mut().insert(item, image);
    }

    /// Lets `item`'s picture go, and with it the wish for one, until a
    /// reader asks again.
    pub(crate) fn forget(&self, item: ObjectId) {
        self.pictures.borrow_mut().remove(&item);
    }

    /// Bytes of the pictures held.
    pub fn bytes(&self) -> usize {
        self.pictures
            .borrow()
            .values()
            .flatten()
            .map(ImageHandle::byte_len)
            .sum()
    }
}

/// What an item gives a reader that samples it.
#[derive(Clone, Debug)]
pub(crate) enum Texture {
    /// Not a picture: its layer is not enabled, or it is no item.
    None,
    /// A picture the scene has not taken yet.
    Pending,
    /// The picture, and whether it is sampled smoothly.
    Picture(ImageHandle, bool),
}

/// What `item` gives a reader that samples it (tracked), asking the scene
/// for its picture when its layer is enabled.
pub(crate) fn texture(engine: &Engine, item: ObjectId) -> Texture {
    if !engine.is_alive(item) || !engine.untrack(|| engine.inherits(item, Item::static_meta())) {
        return Texture::None;
    }
    let props = LayerProps::get();
    if !engine.read(item, props.enabled).to_boolean() {
        return Texture::None;
    }
    let smooth = engine.read(item, props.smooth).to_boolean();
    let layers = engine.extension::<Layers>();
    let mut pictures = layers.pictures.borrow_mut();
    match pictures.entry(item).or_insert(None) {
        Some(image) => Texture::Picture(image.clone(), smooth),
        None => Texture::Pending,
    }
}

/// Whether `item`'s layer is enabled, read without following it.
pub(crate) fn enabled(engine: &Engine, item: ObjectId) -> bool {
    engine.is_alive(item)
        && engine.untrack(|| engine.read(item, LayerProps::get().enabled).to_boolean())
}
