//! `MultiEffect` on a device: its drop shadow, which a face with bloom
//! draws as the glow around what it lights, the blur of the source, its
//! colour adjustments and its mask.
//!
//! The effect draws its `source` itself, over the shadow, as the desktop's
//! (`ljos_quick`) does, so the source is usually hidden. When the effect
//! leaves the source's pixels as they are, the source is drawn live: the
//! effect's node holds a copy of the source's render subtree (the same
//! display lists, shared, under nodes of its own) whose first content is
//! the shadow, so T draws the source at full quality and in its own paint
//! order, and only the shadow is a picture.
//!
//! The shadow is made only when what the source paints changes:
//!
//! 1. the source is drawn by T into a coverage mask, one byte a pixel, at
//!    half the scene's scale when the blur is wide enough to hide it and
//!    the source draws no text (baked glyphs come in one size), twice:
//!    over black and over white, since T writes colours without alpha and
//!    the two give the alpha back;
//! 2. the mask is blurred with the desktop's kernel (a Gaussian of σ = R/2,
//!    cut at ⌈R⌉), as integers, along rows and then along columns;
//! 3. the result becomes a coverage picture ([`CoverageImage`], a quarter
//!    of a white picture's memory), drawn under the source in
//!    `shadowColor` at `shadowOpacity`, at the shadow's offset and scale.
//!
//! A colour, opacity, offset or scale change only draws the picture
//! differently. The buffers are kept from one build to the next. T is the
//! screen's own when [`crate::Scene::frame_with`] is given it, so text in
//! a source glows with the screen's glyphs.
//!
//! An effect that blurs its source (`blurEnabled`, `blur`), adjusts its
//! colours (`brightness`, `contrast`, `saturation`, `colorization`) or
//! masks it (`maskEnabled`) changes the source's pixels, so the source is
//! a picture too, made as the desktop makes it: drawn over black and over
//! white into premultiplied RGBA, masked by the mask source's coverage and
//! adjusted pixel by pixel, padded and blurred; the shadow is then made
//! from its alpha before the blur. The live copy is hidden then.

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
    ClipSpec, CoverageImage, DisplayListBuilder, DrawOp, FrameSnapshot, FrameView, GlyphMasks,
    ImageHandle, NodeId, PixelRect, RenderTree, Rgb565Target, Rgba, TileRenderer,
};

use crate::budget::{Owner, PictureBudget, Room};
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
    /// Added to each colour channel, -1 to 1.
    #[ljos(notify)]
    pub brightness: f64,
    /// Spreads (above 0) or flattens (below) the colours about the middle.
    #[ljos(notify)]
    pub contrast: f64,
    /// -1 is grey; above 0 the colours are stronger.
    #[ljos(notify)]
    pub saturation: f64,
    /// How far the colours turn into `colorizationColor`, 0 to 1.
    #[ljos(notify)]
    pub colorization: f64,
    #[ljos(notify)]
    pub colorization_color: Color,
    /// Blurs the source itself, by `blur` of `blurMax`.
    #[ljos(notify)]
    pub blur_enabled: bool,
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
    /// Lets the source through where `maskSource` covers it, by the
    /// thresholds and spreads below.
    #[ljos(notify)]
    pub mask_enabled: bool,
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

/// What the scene needs of an effect to draw it, read in one go (tracked:
/// the scene reads it in an effect of its own).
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
    /// The source's own blur radius in pixels, 0 when it is not blurred.
    pub blur: f64,
    pub adjust: Adjust,
    /// The mask's thresholds, when the mask is enabled.
    pub mask: Option<MaskShape>,
    /// The item whose coverage masks the source, when the mask is enabled.
    pub mask_source: Option<ObjectId>,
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
            blur: 0.0,
            adjust: Adjust::default(),
            mask: None,
            mask_source: None,
        }
    }
}

impl Params {
    /// Whether there is a shadow to see, as on the desktop: a shadow
    /// scaled to nothing or flipped by a negative (or NaN) scale is none.
    pub(crate) fn shows(&self) -> bool {
        self.shadow && self.opacity > 0.0 && !self.color.is_transparent() && self.scale > 0.0
    }

    /// Whether the effect changes the source's pixels, so that the source
    /// is drawn from a picture rather than live.
    pub(crate) fn changes_source(&self) -> bool {
        self.blur > 0.0 || !self.adjust.is_identity() || self.mask.is_some()
    }

    /// What the pictures are made from, besides the source's pixels, with
    /// the source stretched by `stretch` to the effect's size.
    fn recipe(&self, stretch: (f64, f64)) -> Recipe {
        if self.changes_source() {
            let shadow = self.shows();
            Recipe {
                radius: if shadow { self.radius } else { 0.0 },
                shadow,
                source: Some((self.blur, self.adjust, self.mask)),
                stretch,
            }
        } else {
            Recipe {
                radius: self.radius,
                shadow: true,
                source: None,
                stretch,
            }
        }
    }
}

/// What a glow's pictures were made with.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Recipe {
    radius: f64,
    shadow: bool,
    /// The source's blur, adjustment and mask, when it is a picture.
    source: Option<(f64, Adjust, Option<MaskShape>)>,
    /// How much the effect stretches the source, across and down: the
    /// blurs are as wide as asked in the effect's pixels.
    stretch: (f64, f64),
}

/// `brightness`, `contrast`, `saturation` and `colorization`, applied in
/// that order to straight colours, as the desktop applies them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Adjust {
    pub brightness: f64,
    pub contrast: f64,
    pub saturation: f64,
    pub colorization: f64,
    /// `colorizationColor`, straight, each channel 0 to 1.
    pub colorization_color: [f64; 4],
}

impl Default for Adjust {
    fn default() -> Self {
        Self {
            brightness: 0.0,
            contrast: 0.0,
            saturation: 0.0,
            colorization: 0.0,
            colorization_color: [1.0, 0.0, 0.0, 1.0],
        }
    }
}

impl Adjust {
    pub(crate) fn is_identity(&self) -> bool {
        self.brightness == 0.0
            && self.contrast == 0.0
            && self.saturation == 0.0
            && (self.colorization <= 0.0 || self.colorization_color[3] <= 0.0)
    }

    /// Adjusts straight channels, each 0 to 1.
    pub(crate) fn apply(&self, r: f64, g: f64, b: f64) -> (f64, f64, f64) {
        let mut r = (r + self.brightness).clamp(0.0, 1.0);
        let mut g = (g + self.brightness).clamp(0.0, 1.0);
        let mut b = (b + self.brightness).clamp(0.0, 1.0);
        // Lowering contrast is linear; raising it a curve that reaches a
        // step at 1, as on the desktop.
        if self.contrast != 0.0 {
            let c = self.contrast.clamp(-1.0, 1.0);
            let k = if c <= 0.0 {
                1.0 + c
            } else {
                1.0 / (1.0 - c).max(1e-6)
            };
            r = ((r - 0.5) * k + 0.5).clamp(0.0, 1.0);
            g = ((g - 0.5) * k + 0.5).clamp(0.0, 1.0);
            b = ((b - 0.5) * k + 0.5).clamp(0.0, 1.0);
        }
        if self.saturation != 0.0 {
            let y = luma(r, g, b);
            let s = (1.0 + self.saturation).max(0.0);
            r = (y + (r - y) * s).clamp(0.0, 1.0);
            g = (y + (g - y) * s).clamp(0.0, 1.0);
            b = (y + (b - y) * s).clamp(0.0, 1.0);
        }
        let t = self.colorization.clamp(0.0, 1.0) * self.colorization_color[3].clamp(0.0, 1.0);
        if t > 0.0 {
            let y = luma(r, g, b);
            let [cr, cg, cb, _] = self.colorization_color;
            r = (r + (cr * y - r) * t).clamp(0.0, 1.0);
            g = (g + (cg * y - g) * t).clamp(0.0, 1.0);
            b = (b + (cb * y - b) * t).clamp(0.0, 1.0);
        }
        (r, g, b)
    }
}

/// Rec. 601 luma, which saturation and colorization work from.
fn luma(r: f64, g: f64, b: f64) -> f64 {
    0.299 * r + 0.587 * g + 0.114 * b
}

/// The mask's window of coverage: `maskThresholdMin` to
/// `maskThresholdMax`, each edge softened over its spread.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct MaskShape {
    pub min: f64,
    pub spread_min: f64,
    pub max: f64,
    pub spread_max: f64,
    pub inverted: bool,
}

impl MaskShape {
    /// How much of the source a mask coverage of `a` (0 to 1) lets
    /// through: the coverage itself inside the window, nothing outside.
    pub(crate) fn factor(&self, a: f64) -> f64 {
        let lo = edge(a, self.min, self.spread_min);
        // At the maximum itself the pixel is kept; only above it is it
        // masked away.
        let hi = if self.spread_max <= 0.0 {
            if a > self.max { 0.0 } else { 1.0 }
        } else {
            1.0 - edge(a, self.max, self.spread_max)
        };
        let inside = lo.min(hi).clamp(0.0, 1.0);
        let inside = if self.inverted { 1.0 - inside } else { inside };
        a * inside
    }
}

/// 0 below `at - spread / 2`, 1 above `at + spread / 2`, smooth between; a
/// step at `at` (kept) when there is no spread.
fn edge(a: f64, at: f64, spread: f64) -> f64 {
    let spread = spread.clamp(0.0, 1.0);
    if spread <= 0.0 {
        return if a >= at { 1.0 } else { 0.0 };
    }
    let t = ((a - (at - spread / 2.0)) / spread).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Reads `obj`'s shadow, blur, adjustment and mask.
pub(crate) fn params(e: &Engine, obj: ObjectId) -> Params {
    let num = |p: ljos_engine::PropIndex| e.read(obj, p).to_number();
    let flag = |p: ljos_engine::PropIndex| e.read(obj, p).to_boolean();
    let finite = |v: f64| if v.is_finite() { v } else { 0.0 };
    let widest = num(MultiEffect::BLUR_MAX.index).max(0.0)
        * (1.0 + num(MultiEffect::BLUR_MULTIPLIER.index)).max(0.0);
    let radius = num(MultiEffect::SHADOW_BLUR.index).clamp(0.0, 1.0) * widest;
    let blur = if flag(MultiEffect::BLUR_ENABLED.index) {
        num(MultiEffect::BLUR.index).clamp(0.0, 1.0) * widest
    } else {
        0.0
    };
    let masked = flag(MultiEffect::MASK_ENABLED.index);
    let colorization = color_of(&e.read(obj, MultiEffect::COLORIZATION_COLOR.index));
    let channel = |c: u16| f64::from(c) / 65535.0;
    Params {
        source: e.read(obj, MultiEffect::SOURCE.index).as_object(),
        size: Size::new(
            num(Item::WIDTH.index).max(0.0),
            num(Item::HEIGHT.index).max(0.0),
        ),
        shadow: flag(MultiEffect::SHADOW_ENABLED.index),
        color: to_rgba(color_of(&e.read(obj, MultiEffect::SHADOW_COLOR.index))),
        opacity: num(MultiEffect::SHADOW_OPACITY.index).clamp(0.0, 1.0) as f32,
        radius: finite(radius),
        offset: Vec2::new(
            num(MultiEffect::SHADOW_HORIZONTAL_OFFSET.index),
            num(MultiEffect::SHADOW_VERTICAL_OFFSET.index),
        ),
        scale: num(MultiEffect::SHADOW_SCALE.index),
        area: {
            let r = item_rect(e, obj);
            Rect::new(r.x, r.y, r.x + r.width, r.y + r.height)
        },
        blur: finite(blur),
        adjust: Adjust {
            brightness: finite(num(MultiEffect::BRIGHTNESS.index)),
            contrast: finite(num(MultiEffect::CONTRAST.index)),
            saturation: finite(num(MultiEffect::SATURATION.index)),
            colorization: finite(num(MultiEffect::COLORIZATION.index)),
            colorization_color: [
                channel(colorization.r),
                channel(colorization.g),
                channel(colorization.b),
                channel(colorization.a),
            ],
        },
        mask: masked.then(|| MaskShape {
            min: finite(num(MultiEffect::MASK_THRESHOLD_MIN.index)),
            spread_min: finite(num(MultiEffect::MASK_SPREAD_AT_MIN.index)),
            max: finite(num(MultiEffect::MASK_THRESHOLD_MAX.index)),
            spread_max: finite(num(MultiEffect::MASK_SPREAD_AT_MAX.index)),
            inverted: flag(MultiEffect::MASK_INVERTED.index),
        }),
        mask_source: if masked {
            e.read(obj, MultiEffect::MASK_SOURCE.index).as_object()
        } else {
            None
        },
    }
}

/// One effect's drawing: the node under the effect's that draws it and the
/// copy of its source, and the pictures last made.
#[derive(Debug)]
pub(crate) struct Glow {
    /// The effect's own node.
    pub node: NodeId,
    /// Under `node`, drawn before what else is in it: the shadow (and the
    /// source's picture) as its content, the copy of the source as its
    /// child.
    pub holder: NodeId,
    pub params: Params,
    /// The params and the source's stretch the holder's content was last
    /// drawn with.
    drawn: Option<(Params, Affine)>,
    /// The copy of the source, under `holder`.
    copy: Option<NodeId>,
    /// Under `holder`, hidden: a copy of the mask source, kept only to see
    /// when what it paints changes.
    mask_copy: Option<NodeId>,
    /// What the source or the mask paints changed since the pictures were
    /// made.
    stale: bool,
    /// What the pictures were made with.
    made_with: Option<Recipe>,
    /// The shadow, and the rectangle of the source it covers.
    picture: Option<(CoverageImage, Rect)>,
    /// The shadow before it, whose pixels the next one reuses once nothing
    /// draws it any more.
    spare: Option<CoverageImage>,
    /// The source as the effect changed it, when it does, and the
    /// rectangle of the source it covers.
    changed: Option<(ImageHandle, Rect)>,
    /// The pictures last asked for did not fit the scene's budget
    /// ([`crate::budget`]): the source is drawn as it is, without them.
    refused: bool,
}

impl Glow {
    pub(crate) fn new(node: NodeId, holder: NodeId) -> Self {
        Self {
            node,
            holder,
            params: Params::default(),
            drawn: None,
            copy: None,
            mask_copy: None,
            stale: true,
            made_with: None,
            picture: None,
            spare: None,
            changed: None,
            refused: false,
        }
    }

    /// Brings the shadow, the copy of the source and the source's picture
    /// up to date with `source`, the source's node (None when it is not
    /// shown), and `mask`, the mask source's, before a frame is composed,
    /// when it is `needed`: shown, or drawn by an effect that is. `renderer`
    /// draws the pictures, which `engine`'s budget must hold for effect
    /// `obj`. Says whether it made new ones.
    #[expect(clippy::too_many_arguments, reason = "one call, from the scene")]
    pub(crate) fn update<G: GlyphMasks>(
        &mut self,
        engine: &Engine,
        obj: ObjectId,
        tree: &mut RenderTree,
        source: Option<NodeId>,
        mask: Option<NodeId>,
        maker: &mut MaskMaker,
        renderer: &mut TileRenderer<G>,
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
            self.forget_mask(tree);
            // The shadow drawn last is of a source no longer there; with
            // the same parameters and an identity map `draw` would keep it.
            if copy.is_some() || self.picture.is_some() || self.changed.is_some() {
                self.drawn = None;
            }
            // The last frame draws them until the next one replaces it.
            let budget = engine.extension::<PictureBudget>();
            if let Some((picture, _)) = self.picture.take() {
                budget.leave_coverage(picture);
            }
            if let Some((changed, _)) = self.changed.take() {
                budget.leave_image(changed);
            }
            self.made_with = None;
            self.refused = false;
            self.stale = true;
            self.draw(tree);
            return false;
        };
        let copy = *self.copy.get_or_insert_with(|| tree.add_child(self.holder));
        self.stale |= copy_root(tree, source, copy, self.holder, self.params.size);
        let mask = mask.filter(|m| self.params.mask.is_some() && tree.contains(*m));
        self.stale |= self.follow_mask(tree, mask);
        let p = self.params;
        let stretch = tree.node(copy).map_or((1.0, 1.0), |n| {
            let [sx, _, _, sy, _, _] = n.local().as_coeffs();
            (sx, sy)
        });
        let recipe = p.recipe(stretch);
        let want = p.shows() || p.changes_source();
        let mut made = false;
        if want && (self.stale || self.made_with != Some(recipe)) {
            // The shadow before last is no longer drawn by any frame, so
            // its memory is the new one's; the last stays drawn until the
            // frame being made replaces it. One something still draws is
            // left to the budget, which counts it until that lets it go.
            let budget = engine.extension::<PictureBudget>();
            let reuse = match self.spare.take() {
                Some(spare) if spare.holders() > 1 => {
                    budget.leave_coverage(spare);
                    None
                }
                spare => spare,
            };
            let mut room = Room::new(engine, Owner::Effect(obj), "MultiEffect");
            // What it draws now stays until the frame being made replaces
            // it, the shadow as the next one's spare: the new ones cannot
            // have that memory.
            let drawn = [
                self.picture
                    .as_ref()
                    .map(|(i, _)| (i.width(), i.height(), i.byte_len())),
                self.changed
                    .as_ref()
                    .map(|(i, _)| (i.width(), i.height(), i.byte_len())),
            ];
            let held = drawn
                .into_iter()
                .flatten()
                .try_for_each(|(w, h, bytes)| room.hold(w as usize, h as usize, bytes));
            // Drawn from the copies, which leave this effect's own holder
            // out when the effect is in its source or its mask.
            let mask = mask.and(self.mask_copy);
            let (shadow, changed) = if held.is_none() {
                (None, None)
            } else if p.changes_source() {
                maker.change(tree, renderer, copy, mask, &p, stretch, reuse, &mut room)
            } else {
                let shadow = maker.make(tree, renderer, copy, p.radius, stretch, reuse, &mut room);
                (shadow, None)
            };
            self.refused = room.is_refused();
            if self.refused {
                // Drawn without its pictures, it holds none: what the last
                // frame still draws is left to the budget.
                self.leave_all(&budget);
            } else {
                self.spare = core::mem::replace(&mut self.picture, shadow).map(|(image, _)| image);
                if let Some((before, _)) = core::mem::replace(&mut self.changed, changed) {
                    budget.leave_image(before);
                }
            }
            self.made_with = Some(recipe);
            self.stale = false;
            self.drawn = None;
            made = true;
        }
        self.draw(tree);
        made
    }

    /// Keeps the hidden copy of `mask` up to date, or lets it go when there
    /// is none. Says whether what the mask paints changed.
    fn follow_mask(&mut self, tree: &mut RenderTree, mask: Option<NodeId>) -> bool {
        let Some(mask) = mask else {
            return self.forget_mask(tree);
        };
        let mut changed = false;
        let copy = match self.mask_copy {
            Some(copy) if tree.contains(copy) => copy,
            _ => {
                let copy = tree.add_child(self.holder);
                tree.set_visible(copy, false);
                self.mask_copy = Some(copy);
                changed = true;
                copy
            }
        };
        let size = tree.node(mask).map_or(Size::ZERO, |n| n.size());
        copy_root(tree, mask, copy, self.holder, size) || changed
    }

    /// Lets the copy of the mask go. Says whether there was one.
    fn forget_mask(&mut self, tree: &mut RenderTree) -> bool {
        match self.mask_copy.take() {
            Some(copy) => {
                let _ = tree.remove(copy);
                true
            }
            None => false,
        }
    }

    /// Adds what it holds to `memory`.
    pub(crate) fn count(&self, memory: &mut GlowMemory) {
        if let Some((image, _)) = &self.picture {
            memory.largest = memory.largest.max((image.width(), image.height()));
        }
        if let Some((image, _)) = &self.changed {
            memory.largest = memory.largest.max((image.width(), image.height()));
        }
        memory.pictures += self.bytes();
    }

    /// Bytes of the pictures it holds.
    pub(crate) fn bytes(&self) -> usize {
        self.picture
            .as_ref()
            .map_or(0, |(image, _)| image.byte_len())
            + self.spare.as_ref().map_or(0, CoverageImage::byte_len)
            + self
                .changed
                .as_ref()
                .map_or(0, |(image, _)| image.byte_len())
    }

    /// Whether the pictures it last asked for were refused.
    pub(crate) fn is_refused(&self) -> bool {
        self.refused
    }

    /// Whether the pictures it last asked for were refused, which it asks
    /// for again before the next frame: what they did not fit beside was
    /// let go.
    pub(crate) fn ask_again(&mut self) -> bool {
        if self.refused {
            self.stale = true;
        }
        self.refused
    }

    /// Lets its pictures go, left to `budget` while the last frame or the
    /// holder's content still draws them.
    pub(crate) fn leave_all(&mut self, budget: &PictureBudget) {
        if let Some((picture, _)) = self.picture.take() {
            budget.leave_coverage(picture);
        }
        if let Some(spare) = self.spare.take() {
            budget.leave_coverage(spare);
        }
        if let Some((changed, _)) = self.changed.take() {
            budget.leave_image(changed);
        }
    }

    /// Lets its pictures go under a budget that changed, and makes them
    /// again the next time it is drawn: one refused may fit now, and one
    /// held may not. One not drawn holds none until it is. What the last
    /// frame still draws is left to `budget`.
    pub(crate) fn let_go(&mut self, tree: &mut RenderTree, budget: &PictureBudget) {
        self.leave_all(budget);
        self.made_with = None;
        self.refused = false;
        self.stale = true;
        self.drawn = None;
        // The holder's content holds the pictures too.
        self.draw(tree);
    }

    /// Puts the shadow, and the source's picture when the source is one,
    /// in the holder's content, when it is drawn differently from last
    /// time.
    fn draw(&mut self, tree: &mut RenderTree) {
        let p = self.params;
        let map = self.copy.and_then(|c| tree.node(c)).map(|n| n.local());
        let map = map.unwrap_or(Affine::IDENTITY);
        if self.drawn == Some((p, map)) {
            return;
        }
        self.drawn = Some((p, map));
        // Without its pictures, the effect draws its source as it is.
        let live = !p.changes_source() || self.refused;
        if let Some(copy) = self.copy
            && tree.node(copy).is_some_and(|n| n.visible() != live)
        {
            tree.set_visible(copy, live);
        }
        let mut out = DisplayListBuilder::new();
        let mut drawn = false;
        if let (Some((image, area)), true) = (&self.picture, p.shows()) {
            let centre = Vec2::new(p.size.width / 2.0, p.size.height / 2.0);
            let scale = if p.scale.is_finite() { p.scale } else { 1.0 };
            let place = Affine::translate(p.offset + centre)
                * Affine::scale(scale)
                * Affine::translate(-centre)
                * map;
            out.push(DrawOp::Coverage {
                image: image.clone(),
                src: image.rect(),
                dst: place.transform_rect_bbox(*area),
                smooth: true,
                color: p.color.with_opacity(p.opacity),
            });
            drawn = true;
        }
        if let (Some((image, area)), false) = (&self.changed, live) {
            out.push(DrawOp::Image {
                image: image.clone(),
                src: image.rect(),
                dst: map.transform_rect_bbox(*area),
                tile: None,
                mirror: [false; 2],
                smooth: true,
                opacity: 1.0,
                tint: None,
            });
            drawn = true;
        }
        tree.set_size(self.holder, p.size);
        tree.set_clip(self.holder, Some(ClipSpec::rect(p.area)));
        tree.set_content(self.holder, drawn.then(|| out.finish_arc()));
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
pub(crate) fn copy_root(
    tree: &mut RenderTree,
    src: NodeId,
    copy: NodeId,
    skip: NodeId,
    to: Size,
) -> bool {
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

/// A picture and the rectangle of the source's coordinates it covers.
type Placed<T> = Option<(T, Rect)>;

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

/// How far, in a picture's own pixels, the blur reaches each way at most,
/// however far the effect shrinks its source: [`MAX_REACH`] alone grows with
/// the shrinking, and a box shrunk to almost nothing would ask for a mask
/// past counting. A blur shrunk further than a quarter is cut nearer.
const MAX_PICTURE_REACH: usize = 4 * MAX_REACH as usize;

/// A blur of radius `r` in the effect's pixels along one axis of a picture
/// at `scale` of the source, which the effect stretches by `stretch` along
/// it: the radius in the picture's pixels, and how many of them it reaches
/// each way.
fn along(r: f64, scale: f64, stretch: f64) -> Blur {
    let s = if stretch.is_finite() && stretch > 0.0 {
        scale / stretch
    } else {
        scale
    };
    let r = r * s;
    let reach = (libm::ceil(r) as usize)
        .min(libm::ceil(MAX_REACH * s) as usize)
        .min(MAX_PICTURE_REACH);
    Blur { r, reach }
}

/// A blur along one axis, in a picture's pixels.
#[derive(Clone, Copy, Debug)]
struct Blur {
    r: f64,
    reach: usize,
}

impl Blur {
    /// The pixels a picture blurred so is padded with on each side: what
    /// the blur spreads into, and one for the edge.
    fn pad(self) -> usize {
        self.reach.saturating_add(1)
    }

    /// The weights its kernel has: one each way as far as it reaches, and
    /// the centre's ([`kernel`]).
    fn taps(self) -> usize {
        if self.r < 0.5 || self.reach == 0 {
            return 1;
        }
        (libm::ceil(self.r) as usize)
            .min(self.reach)
            .saturating_mul(2)
            .saturating_add(1)
    }
}

/// A picture `inner` pixels wide padded by `pad` on each side, when that is
/// a size there is.
fn padded(inner: usize, pad: usize) -> Option<usize> {
    inner.checked_add(pad.checked_mul(2)?)
}

/// How far in from a picture's left and top edges what is drawn into it
/// starts.
#[derive(Clone, Copy, Debug, Default)]
struct Pad {
    x: usize,
    y: usize,
}

/// Makes the scene's pictures: buffers shared by every effect in it and
/// kept from one picture to the next, and a renderer of its own for a
/// scene framed without the screen's.
#[derive(Debug, Default)]
pub(crate) struct MaskMaker {
    /// The renderer [`crate::Scene::frame`] draws with, which has no
    /// glyphs; made the first time it is needed.
    own: Option<TileRenderer>,
    /// One band of the source as T draws it.
    band: Vec<u16>,
    /// The coverage, one byte a pixel.
    mask: Vec<u8>,
    /// One row or column of the mask before it is blurred.
    line: Vec<u8>,
    /// The blur's weights across, summing to `1 << 16`.
    kernel: Vec<u32>,
    /// And down.
    kernel_down: Vec<u32>,
    /// How many pictures it made.
    pub made: u64,
}

/// Where a subtree paints, in the pixels of its picture.
struct Painted {
    x0: u32,
    y0: u32,
    width: usize,
    height: usize,
}

/// What `snapshot` paints, cut to its box as the desktop's picture of it is,
/// with a pixel for the edges' anti-aliasing, and whether any of it is
/// text. None when it paints nothing.
fn painted(snapshot: &FrameSnapshot) -> Option<(Rect, bool)> {
    let mut painted: Option<Rect> = None;
    let mut text = false;
    for item in &snapshot.items {
        let Some(list) = &item.list else { continue };
        let b = list.bounds();
        if b.area() <= 0.0 {
            continue;
        }
        text |= list
            .ops()
            .iter()
            .any(|op| matches!(op, DrawOp::Glyphs { .. } | DrawOp::Text { .. }));
        let b = item.world.transform_rect_bbox(b).inflate(1.0, 1.0);
        painted = Some(painted.map_or(b, |p| p.union(b)));
    }
    let painted = painted?.intersect(snapshot.viewport);
    (painted.area() > 0.0).then_some((painted, text))
}

impl Painted {
    /// Where `snapshot` paints, at the scale `scale_for` picks given
    /// whether it draws text, and that scale.
    fn of(snapshot: &FrameSnapshot, scale_for: impl FnOnce(bool) -> f64) -> Option<(Self, f64)> {
        let (painted, text) = painted(snapshot)?;
        let scale = scale_for(text);
        let x0 = libm::floor(painted.x0 * scale).max(0.0) as u32;
        let y0 = libm::floor(painted.y0 * scale).max(0.0) as u32;
        let x1 = libm::ceil(painted.x1 * scale) as u32;
        let y1 = libm::ceil(painted.y1 * scale) as u32;
        let (width, height) = (
            x1.saturating_sub(x0) as usize,
            y1.saturating_sub(y0) as usize,
        );
        (width > 0 && height > 0).then_some((
            Self {
                x0,
                y0,
                width,
                height,
            },
            scale,
        ))
    }
}

impl MaskMaker {
    /// Bytes it keeps between pictures.
    pub(crate) fn bytes(&self) -> usize {
        self.own.as_ref().map_or(0, TileRenderer::buffer_bytes) + self.work_bytes()
    }

    /// Bytes of the buffers pictures are made in, which the picture budget
    /// holds: its own renderer draws the scene's frame, as the screen's
    /// does, and is not one.
    pub(crate) fn work_bytes(&self) -> usize {
        self.band.capacity() * 2
            + self.mask.capacity()
            + self.line.capacity()
            + (self.kernel.capacity() + self.kernel_down.capacity()) * 4
    }

    /// Lets the buffers pictures are made in go, under a budget that may
    /// not hold them: the next picture asks for them again.
    pub(crate) fn trim(&mut self) {
        self.band = Vec::new();
        self.mask = Vec::new();
        self.line = Vec::new();
        self.kernel = Vec::new();
        self.kernel_down = Vec::new();
    }

    /// Its own renderer, lent out for a frame.
    pub(crate) fn take_renderer(&mut self) -> TileRenderer {
        self.own
            .take()
            .unwrap_or_else(|| TileRenderer::default().with_tile_pixels(MASK_TILE_PIXELS))
    }

    /// Takes its renderer back.
    pub(crate) fn keep_renderer(&mut self, renderer: TileRenderer) {
        self.own = Some(renderer);
    }

    /// The shadow of the subtree at `source` blurred by `radius`, which
    /// the effect stretches by `stretch`: a coverage picture, and the
    /// rectangle of the source's coordinates it covers. `reuse`'s pixels
    /// are written over when nothing else holds them. None when the source
    /// paints nothing, or `room` does not hold the picture.
    #[expect(clippy::too_many_arguments, reason = "one call, from the glow")]
    fn make<G: GlyphMasks>(
        &mut self,
        tree: &mut RenderTree,
        renderer: &mut TileRenderer<G>,
        source: NodeId,
        radius: f64,
        stretch: (f64, f64),
        reuse: Option<CoverageImage>,
        room: &mut Room<'_>,
    ) -> Option<(CoverageImage, Rect)> {
        self.made += 1;
        let snapshot = tree.compose_subtree(source)?;
        // Baked glyphs come in the one size they were baked at.
        let (at, scale) = Painted::of(&snapshot, |text| {
            if radius >= HALF_SCALE_FROM && !text {
                0.5
            } else {
                1.0
            }
        })?;
        let (across, down) = (
            along(radius, scale, stretch.0),
            along(radius, scale, stretch.1),
        );
        let pad = Pad {
            x: across.pad(),
            y: down.pad(),
        };
        let (Some(mw), Some(mh)) = (padded(at.width, pad.x), padded(at.height, pad.y)) else {
            return room.refuse(at.width, at.height, usize::MAX);
        };
        room.fill(&mut self.mask, mw, mh, 1)?;
        let view = FrameView::new(&snapshot, scale as f32);
        self.cover(renderer, &view, &at, pad, mw, room)?;
        drop(snapshot);
        self.blur(mw, mh, across, down, room)?;
        let image = self.picture(reuse, mw, mh, room)?;
        let origin = |p: u32, pad: usize| (f64::from(p) - pad as f64) / scale;
        let area = Rect::new(
            origin(at.x0, pad.x),
            origin(at.y0, pad.y),
            origin(at.x0, pad.x) + mw as f64 / scale,
            origin(at.y0, pad.y) + mh as f64 / scale,
        );
        Some((image, area))
    }

    /// The source as an effect that changes its pixels draws it, as the
    /// desktop makes it: masked by `mask`'s coverage, adjusted, padded and
    /// blurred, with its shadow made from its alpha before the blur, each
    /// blur as wide as asked once the effect stretches the source by
    /// `stretch`. Each with the rectangle of the source's coordinates it
    /// covers. Nothing when the source paints nothing, a mask is asked for
    /// and there is none to let it through, or `room` does not hold them.
    #[expect(clippy::too_many_arguments, reason = "one call, from the glow")]
    fn change<G: GlyphMasks>(
        &mut self,
        tree: &mut RenderTree,
        renderer: &mut TileRenderer<G>,
        source: NodeId,
        mask: Option<NodeId>,
        p: &Params,
        stretch: (f64, f64),
        reuse: Option<CoverageImage>,
        room: &mut Room<'_>,
    ) -> (Placed<CoverageImage>, Placed<ImageHandle>) {
        self.made += 1;
        if p.mask.is_some() && mask.is_none() {
            return (None, None);
        }
        let Some(snapshot) = tree.compose_subtree(source) else {
            return (None, None);
        };
        let Some((at, _)) = Painted::of(&snapshot, |_| 1.0) else {
            return (None, None);
        };
        let whole = snapshot.viewport;
        let (across, down) = (along(p.blur, 1.0, stretch.0), along(p.blur, 1.0, stretch.1));
        let pad = if p.blur > 0.0 {
            Pad {
                x: across.pad(),
                y: down.pad(),
            }
        } else {
            Pad::default()
        };
        let (Some(cw), Some(ch)) = (padded(at.width, pad.x), padded(at.height, pad.y)) else {
            room.refuse::<()>(at.width, at.height, usize::MAX);
            return (None, None);
        };
        let Some(mut pixels) = room.pixels(cw, ch, 4) else {
            return (None, None);
        };
        let view = FrameView::new(&snapshot, 1.0);
        if rgba(
            renderer,
            &mut self.band,
            &view,
            &at,
            &mut pixels,
            cw,
            pad,
            room,
        )
        .is_none()
        {
            return (None, None);
        }
        drop(snapshot);
        if let (Some(shape), Some(mask)) = (p.mask, mask) {
            let Some(size) = self.cover_whole(tree, renderer, mask, room) else {
                return (None, None);
            };
            let sw = (libm::round(whole.width()) as usize).max(1);
            let sh = (libm::round(whole.height()) as usize).max(1);
            adjust_pixels(&mut pixels, cw, pad, &at, &p.adjust, |x, y| {
                let mx = (x * size.0 / sw).min(size.0 - 1);
                let my = (y * size.1 / sh).min(size.1 - 1);
                shape.factor(f64::from(self.mask[my * size.0 + mx]) / 255.0)
            });
        } else {
            adjust_pixels(&mut pixels, cw, pad, &at, &p.adjust, |_, _| 1.0);
        }
        let origin_of = |pad: Pad| {
            (
                f64::from(at.x0) - pad.x as f64,
                f64::from(at.y0) - pad.y as f64,
            )
        };
        let shadow = if p.shows() {
            let (sx, sy) = (
                along(p.radius, 1.0, stretch.0),
                along(p.radius, 1.0, stretch.1),
            );
            let spad = Pad {
                x: sx.pad(),
                y: sy.pad(),
            };
            let size = padded(at.width, spad.x).zip(padded(at.height, spad.y));
            let Some((mw, mh)) = size else {
                room.refuse::<()>(at.width, at.height, usize::MAX);
                return (None, None);
            };
            room.fill(&mut self.mask, mw, mh, 1).and_then(|()| {
                for row in 0..at.height {
                    let from = ((pad.y + row) * cw + pad.x) * 4;
                    let to = (spad.y + row) * mw + spad.x;
                    for col in 0..at.width {
                        self.mask[to + col] = pixels[from + col * 4 + 3];
                    }
                }
                self.blur(mw, mh, sx, sy, room)?;
                let (x, y) = origin_of(spad);
                self.picture(reuse, mw, mh, room)
                    .map(|image| (image, Rect::new(x, y, x + mw as f64, y + mh as f64)))
            })
        } else {
            None
        };
        if p.blur > 0.0 {
            if self.kernels(across, down, cw.max(ch), room).is_none() {
                return (None, None);
            }
            blur_rgba(
                &mut pixels,
                cw,
                ch,
                [&self.kernel, &self.kernel_down],
                &mut self.line,
            );
        }
        let (x, y) = origin_of(pad);
        let image = ImageHandle::from_premultiplied(cw as u32, ch as u32, pixels)
            .ok()
            .map(|image| (image, Rect::new(x, y, x + cw as f64, y + ch as f64)));
        (shadow, image)
    }

    /// The picture of the whole of the subtree at `node`, at its own size
    /// and a pixel to a pixel: what an item whose layer is enabled gives
    /// what samples it. None when it has no size, or `room` does not hold
    /// it.
    pub(crate) fn layer_picture<G: GlyphMasks>(
        &mut self,
        tree: &mut RenderTree,
        renderer: &mut TileRenderer<G>,
        node: NodeId,
        reuse: Vec<u8>,
        room: &mut Room<'_>,
    ) -> Option<ImageHandle> {
        self.made += 1;
        let snapshot = tree.compose_subtree(node)?;
        let (w, h) = (
            libm::round(snapshot.viewport.width()) as usize,
            libm::round(snapshot.viewport.height()) as usize,
        );
        if w == 0 || h == 0 {
            return None;
        }
        let at = Painted {
            x0: 0,
            y0: 0,
            width: w,
            height: h,
        };
        let mut pixels = room.picture(reuse, w, h, 4)?;
        let view = FrameView::new(&snapshot, 1.0);
        rgba(
            renderer,
            &mut self.band,
            &view,
            &at,
            &mut pixels,
            w,
            Pad::default(),
            room,
        )?;
        ImageHandle::from_premultiplied(u32::try_from(w).ok()?, u32::try_from(h).ok()?, pixels).ok()
    }

    /// Draws the coverage of the whole of the subtree at `node` into the
    /// mask, at its own size, and gives that size. None when it is empty,
    /// or `room` does not hold it.
    fn cover_whole<G: GlyphMasks>(
        &mut self,
        tree: &mut RenderTree,
        renderer: &mut TileRenderer<G>,
        node: NodeId,
        room: &mut Room<'_>,
    ) -> Option<(usize, usize)> {
        let snapshot = tree.compose_subtree(node)?;
        let (w, h) = (
            libm::round(snapshot.viewport.width()) as usize,
            libm::round(snapshot.viewport.height()) as usize,
        );
        if w == 0 || h == 0 {
            return None;
        }
        room.fill(&mut self.mask, w, h, 1)?;
        let at = Painted {
            x0: 0,
            y0: 0,
            width: w,
            height: h,
        };
        self.cover(
            renderer,
            &FrameView::new(&snapshot, 1.0),
            &at,
            Pad::default(),
            w,
            room,
        )?;
        Some((w, h))
    }

    /// Draws `at` of `view` into the mask, `pad` pixels in from its edges
    /// (`mw` to a row): coverage is what drawing over white lets through
    /// less than drawing over black does. None when `room` does not hold
    /// the band it is drawn in.
    fn cover<G: GlyphMasks>(
        &mut self,
        renderer: &mut TileRenderer<G>,
        view: &FrameView<'_>,
        at: &Painted,
        pad: Pad,
        mw: usize,
        room: &mut Room<'_>,
    ) -> Option<()> {
        let Self { band, mask, .. } = self;
        let width = at.width;
        bands(renderer, band, view, at, room, |pass, row, line| {
            let start = (pad.y + row) * mw + pad.x;
            for (m, p) in mask[start..start + width].iter_mut().zip(line) {
                let g = green(*p);
                *m = match pass {
                    0 => g,
                    _ => 255 - g.saturating_sub(*m),
                };
            }
        })
    }

    /// Makes the kernels of `across` and `down`, and a line `longest`
    /// long, in memory `room` holds. None when it does not.
    fn kernels(
        &mut self,
        across: Blur,
        down: Blur,
        longest: usize,
        room: &mut Room<'_>,
    ) -> Option<()> {
        room.fill(&mut self.kernel, across.taps(), 1, 1)?;
        room.fill(&mut self.kernel_down, down.taps(), 1, 1)?;
        room.fill(&mut self.line, longest, 1, 1)?;
        kernel(&mut self.kernel, across.r, across.reach);
        kernel(&mut self.kernel_down, down.r, down.reach);
        Some(())
    }

    /// Blurs the mask, `mw` by `mh`, along its rows by `across` and then
    /// its columns by `down`, each a Gaussian cut where it reaches. None
    /// when `room` does not hold its kernels and line.
    fn blur(
        &mut self,
        mw: usize,
        mh: usize,
        across: Blur,
        down: Blur,
        room: &mut Room<'_>,
    ) -> Option<()> {
        self.kernels(across, down, mw.max(mh), room)?;
        if self.kernel.len() > 1 {
            let half = self.kernel.len() / 2;
            for y in 0..mh {
                let row = &mut self.mask[y * mw..(y + 1) * mw];
                self.line[..mw].copy_from_slice(row);
                pass(&self.line[..mw], &self.kernel, half, |x, v| row[x] = v);
            }
        }
        if self.kernel_down.len() > 1 {
            let half = self.kernel_down.len() / 2;
            for x in 0..mw {
                for y in 0..mh {
                    self.line[y] = self.mask[y * mw + x];
                }
                let mask = &mut self.mask;
                pass(&self.line[..mh], &self.kernel_down, half, |y, v| {
                    mask[y * mw + x] = v;
                });
            }
        }
        Some(())
    }

    /// The mask as a coverage picture, a byte a pixel, in `reuse`'s memory
    /// when nothing else holds it. None when `room` does not hold it.
    fn picture(
        &self,
        reuse: Option<CoverageImage>,
        mw: usize,
        mh: usize,
        room: &mut Room<'_>,
    ) -> Option<CoverageImage> {
        let reuse = match reuse {
            Some(old) if old.holders() == 1 => old.into_data(),
            _ => Vec::new(),
        };
        let mut pixels = room.picture(reuse, mw, mh, 1)?;
        pixels.copy_from_slice(&self.mask[..mw * mh]);
        CoverageImage::new(u32::try_from(mw).ok()?, u32::try_from(mh).ok()?, pixels).ok()
    }
}

/// Draws `at` of `view` with `renderer` a band at a time, over black and
/// then over white, giving each line drawn to `put` with the pass (0 over
/// black) and its row within `at`. The renderer's background is put back.
/// None when `room` does not hold the band.
fn bands<G: GlyphMasks>(
    renderer: &mut TileRenderer<G>,
    band: &mut Vec<u16>,
    view: &FrameView<'_>,
    at: &Painted,
    room: &mut Room<'_>,
    mut put: impl FnMut(usize, usize, &[u16]),
) -> Option<()> {
    let (dw, dh) = (at.width, at.height);
    let rows = (BAND_PIXELS / dw.max(1)).clamp(1, dh.max(1));
    room.fill(band, dw, rows, 1)?;
    let before = renderer.background();
    let mut top = 0;
    'bands: while top < dh {
        let n = rows.min(dh - top);
        let area = PixelRect {
            x: at.x0,
            y: at.y0 + top as u32,
            width: dw as u32,
            height: n as u32,
        };
        for (pass, background) in [Rgba::BLACK, Rgba::WHITE].into_iter().enumerate() {
            renderer.set_background(background);
            let Ok(mut target) = Rgb565Target::new(&mut band[..dw * n], dw, area) else {
                break 'bands;
            };
            renderer.render(view, &[area], &mut target);
            for (r, line) in band[..dw * n].chunks_exact(dw).enumerate() {
                put(pass, top + r, line);
            }
        }
        top += n;
    }
    renderer.set_background(before);
    Some(())
}

/// Draws `at` of `view` into `pixels`, premultiplied RGBA `cw` to a row,
/// `pad` pixels in from its edges: the colour is what is drawn over black,
/// and the alpha what drawing over white lets through less, both as
/// precise as the panel's 16 bits. None when `room` does not hold the band
/// it is drawn in.
#[expect(clippy::too_many_arguments, reason = "the picture and where in it")]
fn rgba<G: GlyphMasks>(
    renderer: &mut TileRenderer<G>,
    band: &mut Vec<u16>,
    view: &FrameView<'_>,
    at: &Painted,
    pixels: &mut [u8],
    cw: usize,
    pad: Pad,
    room: &mut Room<'_>,
) -> Option<()> {
    let width = at.width;
    bands(renderer, band, view, at, room, |pass, row, line| {
        let start = ((pad.y + row) * cw + pad.x) * 4;
        for (px, &c) in pixels[start..start + width * 4]
            .as_chunks_mut::<4>()
            .0
            .iter_mut()
            .zip(line)
        {
            let [r, g, b] = rgb(c);
            if pass == 0 {
                // Over black, a premultiplied colour is itself.
                px[..3].copy_from_slice(&[r, g, b]);
            } else {
                let a = 255 - g.saturating_sub(px[1]);
                px[3] = a;
                for v in &mut px[..3] {
                    *v = (*v).min(a);
                }
            }
        }
    })
}

/// Masks and adjusts the `at.width` by `at.height` premultiplied pixels
/// `pad` in from the edges of `pixels` (`cw` to a row), as the desktop
/// does: `factor` is what the mask lets through at a pixel of the source.
fn adjust_pixels(
    pixels: &mut [u8],
    cw: usize,
    pad: Pad,
    at: &Painted,
    adjust: &Adjust,
    mut factor: impl FnMut(usize, usize) -> f64,
) {
    let identity = adjust.is_identity();
    for row in 0..at.height {
        for col in 0..at.width {
            let i = ((pad.y + row) * cw + pad.x + col) * 4;
            let px = &mut pixels[i..i + 4];
            if px[3] == 0 {
                continue;
            }
            let f = factor(at.x0 as usize + col, at.y0 as usize + row);
            if f <= 0.0 {
                px.fill(0);
                continue;
            }
            if identity {
                if f < 1.0 {
                    for v in px.iter_mut() {
                        *v = libm::round(f64::from(*v) * f) as u8;
                    }
                }
                continue;
            }
            let a = f64::from(px[3]);
            let straight = |v: u8| (f64::from(v) / a).clamp(0.0, 1.0);
            let (r, g, b) = adjust.apply(straight(px[0]), straight(px[1]), straight(px[2]));
            let out = a / 255.0 * f * 255.0;
            let put = |v: f64| libm::round(v * out).clamp(0.0, 255.0) as u8;
            px.copy_from_slice(&[put(r), put(g), put(b), put(1.0)]);
        }
    }
}

/// Blurs premultiplied `pixels`, `w` by `h`, channel by channel along rows
/// with the first of `kernels` and then columns with the second, outside
/// the picture transparent.
fn blur_rgba(pixels: &mut [u8], w: usize, h: usize, kernels: [&[u32]; 2], line: &mut [u8]) {
    let [across, down] = kernels;
    if across.len() <= 1 && down.len() <= 1 {
        return;
    }
    // Made `w.max(h)` long beforehand, within the budget.
    debug_assert!(line.len() >= w.max(h));
    for c in 0..4 {
        if across.len() > 1 {
            let half = across.len() / 2;
            for y in 0..h {
                for x in 0..w {
                    line[x] = pixels[(y * w + x) * 4 + c];
                }
                pass(&line[..w], across, half, |x, v| {
                    pixels[(y * w + x) * 4 + c] = v
                });
            }
        }
        if down.len() > 1 {
            let half = down.len() / 2;
            for x in 0..w {
                for y in 0..h {
                    line[y] = pixels[(y * w + x) * 4 + c];
                }
                pass(&line[..h], down, half, |y, v| {
                    pixels[(y * w + x) * 4 + c] = v
                });
            }
        }
    }
    // Rounding can lift a colour a step past its alpha.
    for px in pixels.as_chunks_mut::<4>().0 {
        let a = px[3];
        for v in &mut px[..3] {
            *v = (*v).min(a);
        }
    }
}

/// The channels of an RGB565 pixel, widened to eight bits.
fn rgb(p: u16) -> [u8; 3] {
    let five = |v: u16| ((u32::from(v & 0x1f) * 255 + 15) / 31) as u8;
    [five(p >> 11), green(p), five(p)]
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
    fn a_blur_reaches_no_further_however_far_its_source_is_shrunk() {
        for stretch in [1e-20, 1e-3, f64::MIN_POSITIVE] {
            let blur = along(8.0, 0.5, stretch);
            assert!(blur.reach <= MAX_PICTURE_REACH, "{stretch}: {blur:?}");
            assert!(padded(20, blur.pad()).is_some(), "{stretch}: {blur:?}");
            assert!(
                blur.taps() <= 2 * MAX_PICTURE_REACH + 1,
                "{stretch}: {blur:?}"
            );
        }
        assert_eq!(
            along(8.0, 0.5, 1.0).reach,
            4,
            "a blur not shrunk is as wide as asked"
        );
    }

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
        let reach = |r, scale| along(r, scale, 1.0).reach;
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
    fn a_source_the_effect_stretches_is_blurred_as_far_across_the_effect() {
        // Drawn twice as wide as the source, a blur of 8 is 4 of the
        // source's pixels across and 8 down, as the desktop's blur at the
        // effect's size is.
        let (across, down) = (along(8.0, 1.0, 2.0), along(8.0, 1.0, 1.0));
        assert_eq!((across.r, across.reach), (4.0, 4));
        assert_eq!((down.r, down.reach), (8.0, 8));
        // A stretch of nothing leaves the blur as asked.
        assert_eq!(along(8.0, 1.0, 0.0).reach, 8);
        assert_eq!(along(8.0, 1.0, f64::NAN).reach, 8);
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
