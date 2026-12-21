//! `MultiEffect` on a device: its drop shadow, which a face with bloom
//! draws as the glow around what it lights.
//!
//! The effect draws its `source` itself, over the shadow, as the desktop's
//! (`ljos_quick`) does, so the source is usually hidden. Here the source is
//! drawn live: the effect's node holds a copy of the source's render
//! subtree (the same display lists, shared, under nodes of its own) whose
//! first content is the shadow, so T draws the source at full quality and
//! in its own paint order, and only the shadow is a picture.
//!
//! The shadow is made only when what the source paints changes:
//!
//! 1. the source is drawn by a tile renderer of its own into a coverage
//!    mask, one byte a pixel, at half the scene's scale when the blur is
//!    wide enough to hide it (twice: over black and over white, since T
//!    writes colours without alpha and the two give the alpha back);
//! 2. the mask is blurred with the desktop's kernel (a Gaussian of σ = R/2,
//!    cut at ⌈R⌉), as integers, along rows and then along columns;
//! 3. the result becomes a white picture whose alpha is the blurred
//!    coverage, drawn under the source tinted by `shadowColor` and
//!    `shadowOpacity`, at the shadow's offset and scale.
//!
//! A colour, opacity, offset or scale change only draws the picture
//! differently. The buffers are kept from one build to the next.
//!
//! What a device cannot do yet is accepted and ignored: the blur of the
//! source itself (`blurEnabled`, `blur`), the colour adjustments
//! (`brightness`, `contrast`, `saturation`, `colorization`) and the mask
//! (`maskEnabled` and what goes with it). Text in a source does not glow:
//! the mask's renderer has no glyphs.

use alloc::string::String;
use alloc::sync::Arc;
// `module!` expands to `vec![…]`, which a crate without std names itself.
use alloc::vec;
use alloc::vec::Vec;

use ljos_engine::{
    Color, Cx, Engine, EngineError, LjosObject, ObjectId, Rect as ItemRect, Value, ljos_impl,
};
use ljos_render::kurbo::{Affine, Rect, Size, Vec2};
use ljos_render::{
    ClipSpec, DisplayListBuilder, DrawOp, FrameView, ImageHandle, NodeId, PixelRect, RenderTree,
    Rgb565Target, Rgba, TileRenderer,
};

use crate::item::Item;
use crate::rectangle::{color_of, to_rgba};

/// `MultiEffect` (`QtQuick.Effects`, and `Ljos.Ui` under the same name).
#[derive(Debug, LjosObject)]
#[ljos(module = "QtQuick.Effects", name = "MultiEffect", extends = Item)]
pub struct MultiEffect {
    #[ljos(base)]
    pub item: Item,
    /// The item drawn, over its shadow.
    #[ljos(notify)]
    pub source: Option<ObjectId>,
    /// Pads `itemRect` by `blurMax * (1 + blurMultiplier)` when blur or
    /// shadow is enabled.
    #[ljos(notify)]
    pub auto_padding_enabled: bool,
    /// More padding: left = x, top = y, right = width, bottom = height.
    #[ljos(notify)]
    pub padding_rect: ItemRect,
    /// Accepted; a device does not adjust colours yet.
    #[ljos(notify)]
    pub brightness: f64,
    /// Accepted; a device does not adjust colours yet.
    #[ljos(notify)]
    pub contrast: f64,
    /// Accepted; a device does not adjust colours yet.
    #[ljos(notify)]
    pub saturation: f64,
    /// Accepted; a device does not adjust colours yet.
    #[ljos(notify)]
    pub colorization: f64,
    /// Accepted; a device does not adjust colours yet.
    #[ljos(notify)]
    pub colorization_color: Color,
    /// Accepted; a device does not blur the source itself yet.
    #[ljos(notify)]
    pub blur_enabled: bool,
    /// Accepted; a device does not blur the source itself yet.
    #[ljos(notify)]
    pub blur: f64,
    /// The widest blur, in pixels, which the shadow's blur is a part of.
    #[ljos(notify)]
    pub blur_max: i32,
    /// Widens every blur and the padding by `1 + blurMultiplier`.
    #[ljos(notify)]
    pub blur_multiplier: f64,
    /// Draws the shadow under the source.
    #[ljos(notify)]
    pub shadow_enabled: bool,
    /// How opaque the shadow is, within `shadowColor`'s alpha.
    #[ljos(notify)]
    pub shadow_opacity: f64,
    /// How much of `blurMax` the shadow is blurred by, 0 to 1.
    #[ljos(notify)]
    pub shadow_blur: f64,
    #[ljos(notify)]
    pub shadow_horizontal_offset: f64,
    #[ljos(notify)]
    pub shadow_vertical_offset: f64,
    #[ljos(notify)]
    pub shadow_color: Color,
    /// The shadow's scale about the effect's centre.
    #[ljos(notify)]
    pub shadow_scale: f64,
    /// Accepted; a device does not mask yet.
    #[ljos(notify)]
    pub mask_enabled: bool,
    /// Accepted; a device does not mask yet.
    #[ljos(notify)]
    pub mask_source: Option<ObjectId>,
    #[ljos(notify)]
    pub mask_threshold_min: f64,
    #[ljos(notify)]
    pub mask_spread_at_min: f64,
    #[ljos(notify)]
    pub mask_threshold_max: f64,
    #[ljos(notify)]
    pub mask_spread_at_max: f64,
    #[ljos(notify)]
    pub mask_inverted: bool,
    /// The effect's area with its padding, in its own coordinates.
    #[ljos(notify, readonly)]
    pub item_rect: ItemRect,
    /// The desktop's names for its programs, which a program may print.
    #[ljos(notify, readonly)]
    pub fragment_shader: String,
    #[ljos(notify, readonly)]
    pub vertex_shader: String,
    /// The source is read where it is, with no copy item between.
    #[ljos(notify, readonly)]
    pub has_proxy_source: bool,
}

impl Default for MultiEffect {
    fn default() -> Self {
        Self {
            item: Item::default(),
            source: None,
            auto_padding_enabled: true,
            padding_rect: ItemRect::default(),
            brightness: 0.0,
            contrast: 0.0,
            saturation: 0.0,
            colorization: 0.0,
            colorization_color: Color::rgba16(65535, 0, 0, 65535),
            blur_enabled: false,
            blur: 0.0,
            blur_max: 32,
            blur_multiplier: 0.0,
            shadow_enabled: false,
            shadow_opacity: 1.0,
            shadow_blur: 1.0,
            shadow_horizontal_offset: 0.0,
            shadow_vertical_offset: 0.0,
            shadow_color: Color::rgba16(0, 0, 0, 65535),
            shadow_scale: 1.0,
            mask_enabled: false,
            mask_source: None,
            mask_threshold_min: 0.0,
            mask_spread_at_min: 0.0,
            mask_threshold_max: 1.0,
            mask_spread_at_max: 0.0,
            mask_inverted: false,
            item_rect: ItemRect::default(),
            fragment_shader: "multieffect_c0".into(),
            vertex_shader: "multieffect_c".into(),
            has_proxy_source: false,
        }
    }
}

#[ljos_impl]
impl MultiEffect {
    /// Emitted when the programs' names change, which they do not here.
    #[ljos(signal)]
    fn shader_changed();

    #[ljos(on_complete)]
    fn completed(cx: &Cx) -> Result<(), EngineError> {
        let obj = cx.this;
        cx.engine
            .bind_initial(obj, MultiEffect::ITEM_RECT.index, move |e| {
                Value::Rect(Arc::new(item_rect(e, obj)))
            })
    }
}

/// Registers `MultiEffect` under `QtQuick.Effects`, and under `Ljos.Ui`,
/// whose name for it is the same.
pub fn register_effect(engine: &Engine) {
    engine.register_module(ljos_engine::module!("QtQuick.Effects" 1.0 => [MultiEffect]));
    engine.register_module(ljos_engine::module!("Ljos.Ui" 1.0 => [MultiEffect]));
}

/// `itemRect`: the effect's box padded on each side, as the desktop pads it.
fn item_rect(e: &Engine, obj: ObjectId) -> ItemRect {
    let num = |p: ljos_engine::PropIndex| e.read(obj, p).to_number();
    let flag = |p: ljos_engine::PropIndex| e.read(obj, p).to_boolean();
    let w = num(Item::WIDTH.index).max(0.0);
    let h = num(Item::HEIGHT.index).max(0.0);
    let padded = flag(MultiEffect::AUTO_PADDING_ENABLED.index)
        && (flag(MultiEffect::BLUR_ENABLED.index) || flag(MultiEffect::SHADOW_ENABLED.index));
    let auto = if padded {
        num(MultiEffect::BLUR_MAX.index).max(0.0)
            * (1.0 + num(MultiEffect::BLUR_MULTIPLIER.index)).max(0.0)
    } else {
        0.0
    };
    let extra = match e.read(obj, MultiEffect::PADDING_RECT.index) {
        Value::Rect(r) => *r,
        _ => ItemRect::default(),
    };
    let (l, t, r, b) = (
        auto + extra.x,
        auto + extra.y,
        auto + extra.width,
        auto + extra.height,
    );
    ItemRect {
        x: -l,
        y: -t,
        width: (w + l + r).max(0.0),
        height: (h + t + b).max(0.0),
    }
}

/// What the scene needs of an effect to draw its shadow, read in one go
/// (tracked: the scene reads it in an effect of its own).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Params {
    pub source: Option<ObjectId>,
    pub size: Size,
    pub shadow: bool,
    pub color: Rgba,
    pub opacity: f32,
    /// The shadow's blur radius in pixels: `shadowBlur` of `blurMax`,
    /// widened by `blurMultiplier`, as on the desktop.
    pub radius: f64,
    pub offset: Vec2,
    pub scale: f64,
    /// `itemRect`, in the effect's coordinates: what it draws is cut to
    /// it, as the desktop draws into a canvas of that size.
    pub area: Rect,
}

impl Default for Params {
    fn default() -> Self {
        Self {
            source: None,
            size: Size::ZERO,
            shadow: false,
            color: Rgba::TRANSPARENT,
            opacity: 0.0,
            radius: 0.0,
            offset: Vec2::ZERO,
            scale: 1.0,
            area: Rect::ZERO,
        }
    }
}

impl Params {
    /// Whether there is a shadow to see, as on the desktop: a shadow
    /// scaled to nothing or flipped by a negative (or NaN) scale is none.
    pub(crate) fn shows(&self) -> bool {
        self.shadow && self.opacity > 0.0 && !self.color.is_transparent() && self.scale > 0.0
    }
}

/// Reads `obj`'s shadow.
pub(crate) fn params(e: &Engine, obj: ObjectId) -> Params {
    let num = |p: ljos_engine::PropIndex| e.read(obj, p).to_number();
    let radius = num(MultiEffect::SHADOW_BLUR.index).clamp(0.0, 1.0)
        * num(MultiEffect::BLUR_MAX.index).max(0.0)
        * (1.0 + num(MultiEffect::BLUR_MULTIPLIER.index)).max(0.0);
    Params {
        source: e.read(obj, MultiEffect::SOURCE.index).as_object(),
        size: Size::new(
            num(Item::WIDTH.index).max(0.0),
            num(Item::HEIGHT.index).max(0.0),
        ),
        shadow: e.read(obj, MultiEffect::SHADOW_ENABLED.index).to_boolean(),
        color: to_rgba(color_of(&e.read(obj, MultiEffect::SHADOW_COLOR.index))),
        opacity: num(MultiEffect::SHADOW_OPACITY.index).clamp(0.0, 1.0) as f32,
        radius: if radius.is_finite() { radius } else { 0.0 },
        offset: Vec2::new(
            num(MultiEffect::SHADOW_HORIZONTAL_OFFSET.index),
            num(MultiEffect::SHADOW_VERTICAL_OFFSET.index),
        ),
        scale: num(MultiEffect::SHADOW_SCALE.index),
        area: {
            let r = item_rect(e, obj);
            Rect::new(r.x, r.y, r.x + r.width, r.y + r.height)
        },
    }
}

/// One effect's shadow: the node under the effect's that draws it and the
/// copy of its source, and the picture last made.
#[derive(Debug)]
pub(crate) struct Glow {
    /// The effect's own node.
    pub node: NodeId,
    /// Under `node`, drawn before what else is in it: the shadow as its
    /// content, the copy of the source as its child.
    pub holder: NodeId,
    pub params: Params,
    /// The params and the source's stretch the holder's content was last
    /// drawn with.
    drawn: Option<(Params, Affine)>,
    /// The copy of the source, under `holder`.
    copy: Option<NodeId>,
    /// What the source paints changed since the mask was made.
    stale: bool,
    /// The radius the picture was made at.
    made_at: Option<f64>,
    /// The picture, and the rectangle of the source it covers.
    picture: Option<(ImageHandle, Rect)>,
    /// The picture before it, whose pixels the next one reuses once nothing
    /// draws it any more.
    spare: Option<ImageHandle>,
}

impl Glow {
    pub(crate) fn new(node: NodeId, holder: NodeId) -> Self {
        Self {
            node,
            holder,
            params: Params::default(),
            drawn: None,
            copy: None,
            stale: true,
            made_at: None,
            picture: None,
            spare: None,
        }
    }

    /// Brings the shadow and the copy of the source up to date with
    /// `source`, the source's node (None when it is not shown), before a
    /// frame is composed, when it is `needed`: shown, or drawn by an effect
    /// that is. Says whether it made a new picture.
    pub(crate) fn update(
        &mut self,
        tree: &mut RenderTree,
        source: Option<NodeId>,
        maker: &mut MaskMaker,
        needed: bool,
    ) -> bool {
        if !needed {
            return false;
        }
        let Some(source) = source.filter(|s| tree.contains(*s)) else {
            let copy = self.copy.take();
            if let Some(copy) = copy {
                let _ = tree.remove(copy);
            }
            // The shadow drawn last is of a source no longer there; with
            // the same parameters and an identity map `draw` would keep it.
            if copy.is_some() || self.picture.is_some() {
                self.drawn = None;
            }
            self.picture = None;
            self.made_at = None;
            self.stale = true;
            self.draw(tree);
            return false;
        };
        let copy = *self.copy.get_or_insert_with(|| tree.add_child(self.holder));
        self.stale |= copy_root(tree, source, copy, self.holder, self.params.size);
        let want = self.params.shows();
        let mut made = false;
        if want && (self.stale || self.made_at != Some(self.params.radius)) {
            // The picture before last is no longer drawn by any frame, so
            // its memory is the new one's; the last stays drawn until the
            // frame being made replaces it.
            let reuse = self.spare.take();
            let picture = maker.make(tree, source, self.params.radius, reuse);
            self.spare = core::mem::replace(&mut self.picture, picture).map(|(image, _)| image);
            self.made_at = Some(self.params.radius);
            self.stale = false;
            self.drawn = None;
            made = true;
        }
        self.draw(tree);
        made
    }

    /// Adds what it holds to `memory`.
    pub(crate) fn count(&self, memory: &mut GlowMemory) {
        if let Some((image, _)) = &self.picture {
            memory.pictures += image.byte_len();
            memory.largest = memory.largest.max((image.width(), image.height()));
        }
        memory.pictures += self.spare.as_ref().map_or(0, ImageHandle::byte_len);
    }

    /// Puts the shadow in the holder's content, when it is drawn
    /// differently from last time.
    fn draw(&mut self, tree: &mut RenderTree) {
        let p = self.params;
        let map = self.copy.and_then(|c| tree.node(c)).map(|n| n.local());
        let map = map.unwrap_or(Affine::IDENTITY);
        if self.drawn == Some((p, map)) {
            return;
        }
        self.drawn = Some((p, map));
        let shown = p.shows();
        let content = match (&self.picture, shown) {
            (Some((image, area)), true) => {
                let centre = Vec2::new(p.size.width / 2.0, p.size.height / 2.0);
                let scale = if p.scale.is_finite() { p.scale } else { 1.0 };
                let place = Affine::translate(p.offset + centre)
                    * Affine::scale(scale)
                    * Affine::translate(-centre)
                    * map;
                let dst = place.transform_rect_bbox(*area);
                let mut out = DisplayListBuilder::new();
                out.push(DrawOp::Image {
                    image: image.clone(),
                    src: image.rect(),
                    dst,
                    tile: None,
                    mirror: [false, false],
                    smooth: true,
                    opacity: 1.0,
                    tint: Some(p.color.with_opacity(p.opacity)),
                });
                Some(out.finish_arc())
            }
            _ => None,
        };
        tree.set_size(self.holder, p.size);
        tree.set_clip(self.holder, Some(ClipSpec::rect(p.area)));
        tree.set_content(self.holder, content);
    }
}

/// Whether `node` and every node it is in are shown.
pub(crate) fn shows(tree: &RenderTree, mut node: NodeId) -> bool {
    loop {
        let Some(n) = tree.node(node) else {
            return false;
        };
        if n.is_unseen() {
            return false;
        }
        match n.parent() {
            Some(p) => node = p,
            None => return true,
        }
    }
}

/// Copies the source's root into `copy`: what the effect draws of it is its
/// picture stretched to the effect's size and cut to its own box, without
/// its place, opacity or visibility. Says whether what it paints changed.
fn copy_root(tree: &mut RenderTree, src: NodeId, copy: NodeId, skip: NodeId, to: Size) -> bool {
    let Some(n) = tree.node(src) else {
        return false;
    };
    let size = n.size();
    let clip = Some(n.clip().copied().unwrap_or_else(|| ClipSpec::bounds(size)));
    let content_clip = n.content_clip().copied();
    let content = n.content().cloned();
    let stretch = |to: f64, from: f64| if from > 0.0 { to / from } else { 1.0 };
    let map = Affine::scale_non_uniform(
        stretch(to.width, size.width),
        stretch(to.height, size.height),
    );
    let Some(c) = tree.node(copy) else {
        return false;
    };
    // Where the copy is drawn does not change the picture, which is in the
    // source's coordinates.
    let moved = c.local() != map;
    let changed = c.size() != size
        || c.clip() != clip.as_ref()
        || c.content_clip() != content_clip.as_ref()
        || !same(c.content(), content.as_ref());
    if moved {
        tree.set_local(copy, map);
    }
    if changed {
        tree.set_size(copy, size);
        tree.set_clip(copy, clip);
        tree.set_content_clip(copy, content_clip);
        if !same(tree.node(copy).and_then(|c| c.content()), content.as_ref()) {
            tree.set_content(copy, content);
        }
    }
    copy_children(tree, src, copy, skip) || changed
}

/// Copies the nodes under `src` into those under `copy`, one for one,
/// leaving out `skip` (the effect's own holder, when the effect is in its
/// source). Says whether anything shown changed.
fn copy_children(tree: &mut RenderTree, src: NodeId, copy: NodeId, skip: NodeId) -> bool {
    let mut changed = false;
    let mut at = 0;
    let count = tree.node(src).map_or(0, |n| n.children().len());
    for i in 0..count {
        let Some(kid) = tree.node(src).and_then(|n| n.children().get(i).copied()) else {
            break;
        };
        if kid == skip {
            continue;
        }
        let mine = match tree.node(copy).and_then(|n| n.children().get(at).copied()) {
            Some(mine) => mine,
            None => {
                changed = true;
                tree.add_child(copy)
            }
        };
        changed |= copy_node(tree, kid, mine, skip);
        at += 1;
    }
    while let Some(extra) = tree.node(copy).and_then(|n| n.children().get(at).copied()) {
        let _ = tree.remove(extra);
        changed = true;
    }
    changed
}

/// Copies node `src` into `copy`, and what is under it when it shows.
fn copy_node(tree: &mut RenderTree, src: NodeId, copy: NodeId, skip: NodeId) -> bool {
    let Some(n) = tree.node(src) else {
        return false;
    };
    let (local, size, opacity, visible, z) = (n.local(), n.size(), n.opacity(), n.visible(), n.z());
    let clip = n.clip().copied();
    let content_clip = n.content_clip().copied();
    let content = n.content().cloned();
    let unseen = n.is_unseen();
    let Some(c) = tree.node(copy) else {
        return false;
    };
    let was_unseen = c.is_unseen();
    let changed = c.local() != local
        || c.size() != size
        || c.opacity() != opacity
        || c.visible() != visible
        || c.z() != z
        || c.clip() != clip.as_ref()
        || c.content_clip() != content_clip.as_ref()
        || !same(c.content(), content.as_ref());
    if changed {
        tree.set_local(copy, local);
        tree.set_size(copy, size);
        tree.set_opacity(copy, opacity);
        tree.set_visible(copy, visible);
        tree.set_z(copy, z);
        tree.set_clip(copy, clip);
        tree.set_content_clip(copy, content_clip);
        if !same(tree.node(copy).and_then(|c| c.content()), content.as_ref()) {
            tree.set_content(copy, content);
        }
    }
    // What changes in a part that does not show cannot change the picture;
    // it is copied when the part shows again.
    if unseen {
        return changed && !was_unseen;
    }
    copy_children(tree, src, copy, skip) || changed
}

fn same<T>(a: Option<&Arc<T>>, b: Option<&Arc<T>>) -> bool {
    match (a, b) {
        (Some(a), Some(b)) => Arc::ptr_eq(a, b),
        (None, None) => true,
        _ => false,
    }
}

/// What a scene's shadows hold.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GlowMemory {
    /// Bytes of the pictures: each shadow's, and the one before it, whose
    /// memory the next is made in.
    pub pictures: usize,
    /// Bytes of what makes them, shared by every shadow in the scene: the
    /// renderer's tile, the band it draws, the mask and the blur's line.
    pub buffers: usize,
    /// The largest picture held, in pixels.
    pub largest: (u32, u32),
    /// How many pictures were made.
    pub made: u64,
}

/// Lines of the mask drawn at once: what the band T draws into holds this
/// many pixels.
const BAND_PIXELS: usize = 2048;

/// The pixels a tile of the mask's renderer holds.
const MASK_TILE_PIXELS: usize = 1024;

/// A radius from which the mask is made at half the scene's scale: a blur
/// this wide hides the coarser edge.
const HALF_SCALE_FROM: f64 = 4.0;

/// How far, in the scene's pixels, the blur reaches each way at most: the
/// desktop cuts its kernel there, and it bounds the mask a program's radius
/// can ask for.
const MAX_REACH: f64 = 256.0;

/// How many of the mask's pixels a blur of radius `r` reaches each way,
/// with the mask at `scale` of the scene.
fn reach(r: f64, scale: f64) -> usize {
    (libm::ceil(r) as usize).min(libm::ceil(MAX_REACH * scale) as usize)
}

/// Makes the scene's shadows: a renderer and buffers shared by every effect
/// in it and kept from one picture to the next.
#[derive(Debug)]
pub(crate) struct MaskMaker {
    renderer: TileRenderer,
    /// One band of the source as T draws it.
    band: Vec<u16>,
    /// The coverage, one byte a pixel.
    mask: Vec<u8>,
    /// One row or column of the mask before it is blurred.
    line: Vec<u8>,
    /// The blur's weights, summing to `1 << 16`.
    kernel: Vec<u32>,
    /// How many pictures it made.
    pub made: u64,
}

impl Default for MaskMaker {
    fn default() -> Self {
        Self {
            renderer: TileRenderer::default().with_tile_pixels(MASK_TILE_PIXELS),
            band: Vec::new(),
            mask: Vec::new(),
            line: Vec::new(),
            kernel: Vec::new(),
            made: 0,
        }
    }
}

impl MaskMaker {
    /// Bytes it keeps between pictures.
    pub(crate) fn bytes(&self) -> usize {
        self.renderer.buffer_bytes()
            + self.band.capacity() * 2
            + self.mask.capacity()
            + self.line.capacity()
            + self.kernel.capacity() * 4
    }

    /// The shadow of the subtree at `source` blurred by `radius`: a white
    /// picture whose alpha is the blurred coverage, and the rectangle of
    /// the source's coordinates it covers. `reuse`'s pixels are written
    /// over when nothing else holds them. None when the source paints
    /// nothing.
    fn make(
        &mut self,
        tree: &mut RenderTree,
        source: NodeId,
        radius: f64,
        reuse: Option<ImageHandle>,
    ) -> Option<(ImageHandle, Rect)> {
        self.made += 1;
        let snapshot = tree.compose_subtree(source)?;
        let whole = snapshot.viewport;
        // What the source paints, cut to its box as the desktop's picture of
        // it is, with a pixel for the edges' anti-aliasing.
        let mut painted: Option<Rect> = None;
        for item in &snapshot.items {
            let Some(list) = &item.list else { continue };
            let b = list.bounds();
            if b.area() <= 0.0 {
                continue;
            }
            let b = item.world.transform_rect_bbox(b).inflate(1.0, 1.0);
            painted = Some(painted.map_or(b, |p| p.union(b)));
        }
        let painted = painted?.intersect(whole);
        if painted.area() <= 0.0 {
            return None;
        }
        let scale = if radius >= HALF_SCALE_FROM { 0.5 } else { 1.0 };
        let r = radius * scale;
        let reach = reach(r, scale);
        let pad = reach + 1;
        let x0 = libm::floor(painted.x0 * scale).max(0.0) as u32;
        let y0 = libm::floor(painted.y0 * scale).max(0.0) as u32;
        let x1 = libm::ceil(painted.x1 * scale) as u32;
        let y1 = libm::ceil(painted.y1 * scale) as u32;
        let (dw, dh) = ((x1 - x0) as usize, (y1 - y0) as usize);
        if dw == 0 || dh == 0 {
            return None;
        }
        let (mw, mh) = (dw + 2 * pad, dh + 2 * pad);
        self.mask.clear();
        self.mask.resize(mw * mh, 0);
        self.cover(
            &FrameView::new(&snapshot, scale as f32),
            x0,
            y0,
            dw,
            dh,
            pad,
            mw,
        );
        drop(snapshot);
        self.blur(mw, mh, r, reach);
        let pixels = match reuse {
            Some(old) if old.holders() == 1 => old.into_data(),
            _ => Vec::new(),
        };
        let image = self.picture(pixels, mw, mh)?;
        let origin = |p: u32| (f64::from(p) - pad as f64) / scale;
        let area = Rect::new(
            origin(x0),
            origin(y0),
            origin(x0) + mw as f64 / scale,
            origin(y0) + mh as f64 / scale,
        );
        Some((image, area))
    }

    /// Draws `dw` by `dh` device pixels of `view` from `(x0, y0)` into the
    /// mask, `pad` pixels in from its edges: coverage is what drawing over
    /// white lets through less than drawing over black does.
    #[allow(clippy::too_many_arguments)]
    fn cover(
        &mut self,
        view: &FrameView<'_>,
        x0: u32,
        y0: u32,
        dw: usize,
        dh: usize,
        pad: usize,
        mw: usize,
    ) {
        let rows = (BAND_PIXELS / dw).clamp(1, dh);
        self.band.resize(dw * rows, 0);
        let mut top = 0;
        while top < dh {
            let n = rows.min(dh - top);
            let area = PixelRect {
                x: x0,
                y: y0 + top as u32,
                width: dw as u32,
                height: n as u32,
            };
            for (pass, background) in [Rgba::BLACK, Rgba::WHITE].into_iter().enumerate() {
                self.renderer.set_background(background);
                let Ok(mut target) = Rgb565Target::new(&mut self.band[..dw * n], dw, area) else {
                    return;
                };
                self.renderer.render(view, &[area], &mut target);
                for (r, line) in self.band[..dw * n].chunks_exact(dw).enumerate() {
                    let start = (pad + top + r) * mw + pad;
                    for (m, p) in self.mask[start..start + dw].iter_mut().zip(line) {
                        let g = green(*p);
                        *m = match pass {
                            0 => g,
                            _ => 255 - g.saturating_sub(*m),
                        };
                    }
                }
            }
            top += n;
        }
    }

    /// Blurs the mask, `mw` by `mh`, along its rows and then its columns
    /// with a Gaussian of radius `r` cut `reach` pixels each way.
    fn blur(&mut self, mw: usize, mh: usize, r: f64, reach: usize) {
        kernel(&mut self.kernel, r, reach);
        if self.kernel.len() <= 1 {
            return;
        }
        let half = self.kernel.len() / 2;
        self.line.resize(mw.max(mh), 0);
        for y in 0..mh {
            let row = &mut self.mask[y * mw..(y + 1) * mw];
            self.line[..mw].copy_from_slice(row);
            pass(&self.line[..mw], &self.kernel, half, |x, v| row[x] = v);
        }
        for x in 0..mw {
            for y in 0..mh {
                self.line[y] = self.mask[y * mw + x];
            }
            let mask = &mut self.mask;
            pass(&self.line[..mh], &self.kernel, half, |y, v| {
                mask[y * mw + x] = v;
            });
        }
    }

    /// The mask as a white picture with its alpha, premultiplied, in
    /// `pixels`' memory.
    fn picture(&self, mut pixels: Vec<u8>, mw: usize, mh: usize) -> Option<ImageHandle> {
        pixels.clear();
        pixels.reserve_exact(mw * mh * 4);
        pixels.extend(self.mask.iter().flat_map(|&a| [a, a, a, a]));
        ImageHandle::from_premultiplied(mw as u32, mh as u32, pixels).ok()
    }
}

/// The green of an RGB565 pixel, widened to eight bits.
fn green(p: u16) -> u8 {
    let g = u32::from((p >> 5) & 0x3f);
    ((g * 255 + 31) / 63) as u8
}

/// The desktop's blur for radius `r`: a Gaussian of σ = r / 2, cut at ⌈r⌉
/// or at `reach`, whichever is nearer, and scaled to sum to one, as integers
/// summing to `1 << 16`.
fn kernel(out: &mut Vec<u32>, r: f64, reach: usize) {
    out.clear();
    if r < 0.5 || reach == 0 {
        out.push(1 << 16);
        return;
    }
    let half = (libm::ceil(r) as usize).min(reach) as i32;
    let sigma = (r / 2.0).max(0.5);
    let weight = |i: i32| {
        let x = f64::from(i) / sigma;
        libm::exp(-0.5 * x * x)
    };
    let total: f64 = (-half..=half).map(weight).sum();
    let mut sum = 0u32;
    for i in -half..=half {
        let w = libm::round(weight(i) / total * 65536.0) as u32;
        out.push(w);
        sum += w;
    }
    // What rounding lost or gained goes to the centre, so a flat area stays
    // as it was.
    let centre = half as usize;
    out[centre] = (out[centre] + (1 << 16)).saturating_sub(sum);
}

/// One pass of the blur along `line`, giving each blurred value to `put`.
fn pass(line: &[u8], kernel: &[u32], half: usize, mut put: impl FnMut(usize, u8)) {
    let n = line.len();
    for i in 0..n {
        let from = i.saturating_sub(half);
        let to = (i + half + 1).min(n);
        let mut acc = 0u32;
        for (j, &v) in line[from..to].iter().enumerate() {
            acc += u32::from(v) * kernel[from + j + half - i];
        }
        put(i, ((acc + (1 << 15)) >> 16).min(255) as u8);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_kernel_sums_to_one_and_falls_off_as_a_gaussian() {
        let mut k = Vec::new();
        kernel(&mut k, 7.0, usize::MAX);
        assert_eq!(k.len(), 15);
        assert_eq!(k.iter().sum::<u32>(), 1 << 16);
        assert!(k.windows(2).take(7).all(|w| w[0] <= w[1]));
        kernel(&mut k, 0.0, usize::MAX);
        assert_eq!(k, [1 << 16]);
    }

    #[test]
    fn a_blur_wider_than_the_desktops_is_cut_where_the_desktop_cuts_it() {
        assert_eq!(reach(3.0, 1.0), 3);
        assert_eq!(reach(1000.0, 1.0), 256);
        // A mask at half the scene's scale reaches as far across the scene.
        assert_eq!(reach(1000.0, 0.5), 128);
        assert_eq!(reach(f64::MAX, 0.5), 128);
        let mut k = Vec::new();
        kernel(&mut k, 1000.0, reach(1000.0, 1.0));
        assert_eq!(k.len(), 2 * 256 + 1);
        assert_eq!(k.iter().sum::<u32>(), 1 << 16);
        // Still the Gaussian of the radius asked for, only cut: its σ is
        // 500, so the weights 256 pixels out are still most of the centre's.
        assert!(k[0] * 10 > k[256] * 7);
    }

    #[test]
    fn a_flat_line_stays_flat_and_an_edge_spreads_by_the_radius() {
        let mut k = Vec::new();
        kernel(&mut k, 3.0, usize::MAX);
        let half = k.len() / 2;
        let flat = [200u8; 16];
        let mut out = [0u8; 16];
        pass(&flat, &k, half, |i, v| out[i] = v);
        assert!(out[half..16 - half].iter().all(|&v| v == 200));
        let mut edge = [0u8; 16];
        edge[8] = 255;
        pass(&edge, &k, half, |i, v| out[i] = v);
        assert_eq!(out[8 - half - 1], 0);
        assert!(out[8 - half] > 0);
    }

    #[test]
    fn green_widens_to_the_whole_byte() {
        assert_eq!(green(0x07e0), 255);
        assert_eq!(green(0), 0);
    }
}
