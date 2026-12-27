//! `MultiEffect` (`QtQuick.Effects`): draws its source item with
//! post-processing applied.
//!
//! Reference:
//!   <https://doc.qt.io/qt-6/qml-qtquick-effects-multieffect.html>
//!   <https://doc.qt.io/qt-6/qml-qt5compat-graphicaleffects-brightnesscontrast.html>
//!
//! The MultiEffect page gives ranges, defaults and the padding rules but
//! describes the colour adjustments, blur and shadow only qualitatively
//! and does not state an order. Where it is silent, Ljós uses the
//! standard formulation named below; the Ljós-only scenarios in
//! `features/items/multi-effect.feature` pin these exact numbers.
//!
//! Pipeline order (Ljós' choice; the docs only say all effects combine
//! into one pass):
//! 1. Sample the source item (`Image`, `Canvas`, or `Rectangle`) and, when
//!    `maskEnabled` is true, compute the mask factor from `maskSource`'s
//!    alpha channel using `maskThresholdMin`, `maskSpreadAtMin`,
//!    `maskThresholdMax`, `maskSpreadAtMax`, and `maskInverted`. The mask
//!    only scales alpha and the adjustments only touch straight colour, so
//!    their relative order does not change the result.
//! 2. Apply colour adjustments in straight-alpha sRGB space in the order:
//!    - `brightness` (`[-1, 1]`, documented range): additive shift,
//!      $c' = \text{clamp}(c + \text{brightness}, 0, 1)$.
//!    - `contrast` (`[-1, 1]`, documented range): midpoint scaling around
//!      $0.5$. BrightnessContrast's page says the decrease is linear and the
//!      increase follows a non-linear curve for very high contrast at the top
//!      of the range; Ljós uses slope $k = 1 + \text{contrast}$ for
//!      $\text{contrast} \le 0$ and $k = 1 / (1 - \text{contrast})$ above.
//!    - `saturation` (`[-1, \infty)`, `-1` = "totally desaturated"): chroma
//!      scaling around Rec. 601 luma $Y = 0.299 r + 0.587 g + 0.114 b$ of the
//!      sRGB channels,
//!      $c' = \text{clamp}(Y + (c - Y)(1 + \text{saturation}), 0, 1)$.
//!    - `colorization` (`[0, 1]`) and `colorizationColor` (documented as an
//!      RGBA colour): linear blend towards `colorizationColor.rgb` scaled by
//!      the same luma, weighted by
//!      $t = \text{clamp}(\text{colorization}, 0, 1) \cdot \text{colorizationColor}.a$:
//!      a white icon takes the colour, a black one stays black.
//!
//!    The luma, and colorization's scaling by it, are measured on qml6 drawing
//!    with OpenGL (`features/items/multi-effect.feature`).
//!
//!    Re-premultiply by the masked alpha.
//! 3. Compute the padded canvas (`itemRect`): when `autoPaddingEnabled` is
//!    true and `blurEnabled` or `shadowEnabled` is true, each side grows by
//!    $\max(\text{blurMax}, 0) \cdot \max(1 + \text{blurMultiplier}, 0)$
//!    (#autoPaddingEnabled-prop: "padded automatically based on blurMax and
//!    blurMultiplier"; verified on qml6 by the @qt-parity itemRect scenario),
//!    plus the manual `paddingRect` (`left = x`, `top = y`, `right = width`,
//!    `bottom = height`), which "is always added to the size".
//! 4. Blur the masked, colour-adjusted foreground on the padded canvas with a
//!    two-pass separable 1D Gaussian of radius
//!    $R_{\text{fg}} = \text{clamp}(\text{blur}, 0, 1) \cdot \text{blurMax} \cdot (1 + \text{blurMultiplier})$
//!    (#blurMax-prop: "the maximum pixel radius that blur with value 1.0 will
//!    reach"; #blurMultiplier-prop: 0.0 is "not multiplied"). The kernel shape
//!    is not documented: Ljós uses $\sigma = R / 2$, truncated at $R$ and
//!    renormalised, at the item's own pixel resolution.
//! 5. When `shadowEnabled` is true, form the shadow alpha from the masked
//!    source alpha scaled by `shadowScale` around the item centre
//!    (#shadowScale-prop) and shifted by `(shadowHorizontalOffset,
//!    shadowVerticalOffset)`, blur it with the same kernel at radius
//!    $R_{\text{sh}} = \text{clamp}(\text{shadowBlur}, 0, 1) \cdot \text{blurMax} \cdot (1 + \text{blurMultiplier})$
//!    (#shadowBlur-prop), tint by `shadowColor` with its alpha multiplied by
//!    `shadowOpacity` (#shadowOpacity-prop), and composite the foreground over
//!    the shadow using Porter-Duff source-over. The foreground blur does not
//!    blur the shadow; each has its own radius.
//!
//! Performance: `EffectPaint::read` runs inside the scene's reactive
//! `content_effect`, so a static `MultiEffect` schedules no frames and
//! recomputes no pixels after its initial build; it reruns only when a
//! property it read (its own, or its source's/mask's paint inputs) changes.
//! Results are additionally memoized in an engine-wide [`Effects`] cache
//! keyed by source/mask image IDs and the exact effect parameters, so two
//! effects with the same inputs share one picture.

use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::Arc;

use ljos_engine::{Color, Cx, Engine, EngineError, LjosObject, ObjectId, Rect, Value, ljos_impl};
use ljos_render::{
    DisplayListBuilder, DrawOp, ImageHandle, RasterConfig, RenderTree, VelloCpuReference,
    WeakImage, kurbo,
};

use crate::canvas::{Canvas, CanvasPicture};
use crate::image::ImagePaint;
use crate::item::{Item, is_a};
use crate::rectangle::{Rectangle, RectanglePaint, to_rgba};

/// `MultiEffect` (`QtQuick.Effects`).
#[derive(Debug, LjosObject)]
#[ljos(module = "QtQuick.Effects", name = "MultiEffect", extends = Item)]
pub struct MultiEffect {
    #[ljos(base)]
    pub item: Item,
    /// The item drawn with the effect applied.
    #[ljos(notify, object = "Item")]
    pub source: Option<ObjectId>,
    /// Pads `itemRect` by `blurMax * (1 + blurMultiplier)` when blur or shadow is enabled.
    #[ljos(notify)]
    pub auto_padding_enabled: bool,
    /// Additional manual padding `(left = x, top = y, right = width, bottom = height)`.
    #[ljos(notify)]
    pub padding_rect: Rect,
    /// Brightness shift in `-1.0..=1.0`.
    #[ljos(notify)]
    pub brightness: f64,
    /// Contrast adjustment in `-1.0..=1.0`.
    #[ljos(notify)]
    pub contrast: f64,
    /// Saturation adjustment (`-1.0` = greyscale, `0.0` = unchanged, `> 0.0` = boosted).
    #[ljos(notify)]
    pub saturation: f64,
    /// Colorization blend factor in `0.0..=1.0`.
    #[ljos(notify)]
    pub colorization: f64,
    /// Target colour for `colorization` (default `#ff0000`).
    #[ljos(notify)]
    pub colorization_color: Color,
    /// Enables the foreground Gaussian blur.
    #[ljos(notify)]
    pub blur_enabled: bool,
    /// Normalized blur strength in `0.0..=1.0`.
    #[ljos(notify)]
    pub blur: f64,
    /// Maximum blur radius in pixels when `blur == 1.0` (default `32`).
    #[ljos(notify)]
    pub blur_max: i32,
    /// Multiplier applied as `1.0 + blurMultiplier` to the blur radius and auto-padding.
    #[ljos(notify)]
    pub blur_multiplier: f64,
    /// Enables the drop shadow under the source.
    #[ljos(notify)]
    pub shadow_enabled: bool,
    /// Opacity multiplier for the drop shadow in `0.0..=1.0`.
    #[ljos(notify)]
    pub shadow_opacity: f64,
    /// Normalized blur strength for the drop shadow in `0.0..=1.0` (default `1.0`).
    #[ljos(notify)]
    pub shadow_blur: f64,
    /// Horizontal offset of the drop shadow in pixels.
    #[ljos(notify)]
    pub shadow_horizontal_offset: f64,
    /// Vertical offset of the drop shadow in pixels.
    #[ljos(notify)]
    pub shadow_vertical_offset: f64,
    /// Colour of the drop shadow (default `#000000`).
    #[ljos(notify)]
    pub shadow_color: Color,
    /// Scale factor of the drop shadow around the item centre (default `1.0`).
    #[ljos(notify)]
    pub shadow_scale: f64,
    /// Applies the alpha mask from `maskSource`.
    #[ljos(notify)]
    pub mask_enabled: bool,
    /// The item whose alpha channel masks the source.
    #[ljos(notify, object = "Item")]
    pub mask_source: Option<ObjectId>,
    /// Mask alphas below this threshold mask the source away.
    #[ljos(notify)]
    pub mask_threshold_min: f64,
    /// Softness of the mask edge at the minimum threshold.
    #[ljos(notify)]
    pub mask_spread_at_min: f64,
    /// Mask alphas above this threshold mask the source away.
    #[ljos(notify)]
    pub mask_threshold_max: f64,
    /// Softness of the mask edge at the maximum threshold.
    #[ljos(notify)]
    pub mask_spread_at_max: f64,
    /// Masks away between the thresholds instead of outside them.
    #[ljos(notify)]
    pub mask_inverted: bool,
    /// Padded geometry of the effect relative to this item.
    #[ljos(notify, readonly)]
    pub item_rect: Rect,
    /// Diagnostic fragment shader name (matches `qml6`'s default `"multieffect_c0"`).
    #[ljos(notify, readonly)]
    pub fragment_shader: String,
    /// Diagnostic vertex shader name (matches `qml6`'s default `"multieffect_c"`).
    #[ljos(notify, readonly)]
    pub vertex_shader: String,
    /// False: source items are sampled directly without an intermediate proxy item.
    #[ljos(notify, readonly)]
    pub has_proxy_source: bool,
}

impl Default for MultiEffect {
    fn default() -> Self {
        Self {
            item: Item::default(),
            source: None,
            auto_padding_enabled: true,
            padding_rect: Rect::default(),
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
            item_rect: Rect::default(),
            fragment_shader: "multieffect_c0".into(),
            vertex_shader: "multieffect_c".into(),
            has_proxy_source: false,
        }
    }
}

#[ljos_impl]
impl MultiEffect {
    /// Emitted when the diagnostic shader name changes.
    #[ljos(signal)]
    fn shader_changed();

    #[ljos(on_complete)]
    fn completed(cx: &Cx) -> Result<(), EngineError> {
        let obj = cx.this;
        cx.engine
            .bind_initial(obj, MultiEffect::ITEM_RECT.index, move |e| {
                Value::Rect(Arc::new(compute_item_rect(e, obj)))
            })?;
        Ok(())
    }
}

/// Registers module `QtQuick.Effects`.
pub(crate) fn register(engine: &Engine) {
    use crate::backdrop::{BackdropEffect, BackdropGroup};
    use crate::rectangular_shadow::RectangularShadow;
    // `BackdropEffect` and `BackdropGroup` are Ljós's, beside Qt's own
    // effects so that a compat file reaches them with the import it has.
    engine.register_module(ljos_engine::module!("QtQuick.Effects" 1.0 => [
        MultiEffect, RectangularShadow, BackdropEffect, BackdropGroup,
    ]));
    crate::rectangular_shadow::register_paint(engine);
    crate::backdrop::register_paint(engine);
}

/// Padding on each side `(left, top, right, bottom)` in item coordinates.
///
/// Reference: <https://doc.qt.io/qt-6/qml-qtquick-effects-multieffect.html#itemRect-prop>
/// and `#paddingRect-prop`.
fn compute_padding(e: &Engine, obj: ObjectId) -> (f64, f64, f64, f64) {
    let auto_enabled = e
        .read(obj, MultiEffect::AUTO_PADDING_ENABLED.index)
        .to_boolean();
    let blur_enabled = e.read(obj, MultiEffect::BLUR_ENABLED.index).to_boolean();
    let shadow_enabled = e.read(obj, MultiEffect::SHADOW_ENABLED.index).to_boolean();
    let blur_max = e.read(obj, MultiEffect::BLUR_MAX.index).to_number();
    let blur_mult = e.read(obj, MultiEffect::BLUR_MULTIPLIER.index).to_number();
    let pad_rect = match e.read(obj, MultiEffect::PADDING_RECT.index) {
        Value::Rect(r) => *r,
        _ => Rect::default(),
    };
    let auto_pad = if auto_enabled && (blur_enabled || shadow_enabled) {
        blur_max.max(0.0) * (1.0 + blur_mult).max(0.0)
    } else {
        0.0
    };
    (
        auto_pad + pad_rect.x,
        auto_pad + pad_rect.y,
        auto_pad + pad_rect.width,
        auto_pad + pad_rect.height,
    )
}

/// Computes `itemRect` from the item's `width`, `height`, `autoPaddingEnabled`,
/// `blurEnabled`, `shadowEnabled`, `blurMax`, `blurMultiplier`, and `paddingRect`.
fn compute_item_rect(e: &Engine, obj: ObjectId) -> Rect {
    let w = e.read(obj, Item::WIDTH.index).to_number().max(0.0);
    let h = e.read(obj, Item::HEIGHT.index).to_number().max(0.0);
    let (pl, pt, pr, pb) = compute_padding(e, obj);
    Rect {
        x: -pl,
        y: -pt,
        width: (w + pl + pr).max(0.0),
        height: (h + pt + pb).max(0.0),
    }
}

/// Engine-wide cache of composed `MultiEffect` images, keyed by input image IDs
/// and quantized effect parameters so static or repeated effects do not
/// recompute pixels.
#[derive(Default)]
struct Effects(RefCell<HashMap<EffectKey, Composed>>);

/// A picture in use and the shadow it was made with.
type Composed = (WeakImage, Option<std::sync::Weak<[f32]>>);

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct EffectKey {
    source_id: u64,
    mask_id: Option<u64>,
    width: u32,
    height: u32,
    pad: [u32; 4],
    mask: Option<[u64; 5]>,
    adjust: [u64; 5],
    colorization_rgba: [u16; 4],
    fg_blur_bits: u64,
    shadow: Option<ShadowKey>,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct ShadowKey {
    blur_bits: u64,
    opacity_bits: u64,
    offset_x_bits: u64,
    offset_y_bits: u64,
    scale_bits: u64,
    color_rgba: [u16; 4],
}

/// What a `MultiEffect` paints: the composited picture and its destination
/// rectangle in item coordinates (including any padding).
#[derive(Clone, Debug)]
pub struct EffectPaint {
    image: Option<ImageHandle>,
    pad: [f64; 4],
    inputs: Option<Arc<EffectInputs>>,
    /// The blurred shadow the picture was made with, kept so that the
    /// next picture of the same shape finds it.
    _shadow: Option<Held>,
}

/// A shadow kept in [`Shadows`] by the picture made with it.
#[derive(Clone)]
struct Held(Arc<[f32]>);

impl std::fmt::Debug for Held {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Held({} values)", self.0.len())
    }
}

/// What an effect was given besides its source's pixels.
#[derive(Clone, Debug)]
struct EffectInputs {
    source: ObjectId,
    /// Whether the scene draws the source from its subtree.
    source_from_scene: bool,
    /// The picture of the source read from its own paint, kept while the
    /// mask waits for the scene to draw it.
    source_img: Option<ImageHandle>,
    /// The mask item the scene draws from its subtree, when its own paint
    /// is no picture of it.
    scene_mask: Option<ObjectId>,
    mask_img: Option<ImageHandle>,
    mask_params: Option<Mask>,
    adjust: ColourAdjust,
    col_c: Color,
    fg_blur_radius: f64,
    shadow: Option<ShadowParams>,
    item_w: f64,
    item_h: f64,
    pad_px: [u32; 4],
    pad: [f64; 4],
}

impl EffectPaint {
    /// Reads the effect's properties and the pixels of its source (and
    /// mask), all tracked, and composes the picture.
    pub fn read(e: &Engine, obj: ObjectId) -> Self {
        let item_w = e.read(obj, Item::WIDTH.index).to_number();
        let item_h = e.read(obj, Item::HEIGHT.index).to_number();
        let (pl, pt, pr, pb) = compute_padding(e, obj);
        let pad_px = [
            pl.round().max(0.0) as u32,
            pt.round().max(0.0) as u32,
            pr.round().max(0.0) as u32,
            pb.round().max(0.0) as u32,
        ];
        let pad = [
            f64::from(pad_px[0]),
            f64::from(pad_px[1]),
            f64::from(pad_px[2]),
            f64::from(pad_px[3]),
        ];

        let num = |p: ljos_engine::PropIndex| e.read(obj, p).to_number();
        let flag = |p: ljos_engine::PropIndex| e.read(obj, p).to_boolean();
        let color = |p: ljos_engine::PropIndex| match e.read(obj, p) {
            Value::Color(c) => c,
            _ => Color::TRANSPARENT,
        };

        let mask_enabled = flag(MultiEffect::MASK_ENABLED.index);
        let mask_params = mask_enabled.then(|| Mask {
            min: num(MultiEffect::MASK_THRESHOLD_MIN.index),
            spread_min: num(MultiEffect::MASK_SPREAD_AT_MIN.index),
            max: num(MultiEffect::MASK_THRESHOLD_MAX.index),
            spread_max: num(MultiEffect::MASK_SPREAD_AT_MAX.index),
            inverted: flag(MultiEffect::MASK_INVERTED.index),
        });

        let col_c = color(MultiEffect::COLORIZATION_COLOR.index);
        let adjust = ColourAdjust {
            brightness: num(MultiEffect::BRIGHTNESS.index),
            contrast: num(MultiEffect::CONTRAST.index),
            saturation: num(MultiEffect::SATURATION.index),
            colorization: num(MultiEffect::COLORIZATION.index),
            colorization_color: [
                f64::from(col_c.r) / 65535.0,
                f64::from(col_c.g) / 65535.0,
                f64::from(col_c.b) / 65535.0,
                f64::from(col_c.a) / 65535.0,
            ],
        };

        let blur_enabled = flag(MultiEffect::BLUR_ENABLED.index);
        let blur = num(MultiEffect::BLUR.index);
        let blur_max = num(MultiEffect::BLUR_MAX.index).max(0.0);
        let blur_mult = (1.0 + num(MultiEffect::BLUR_MULTIPLIER.index)).max(0.0);
        let fg_blur_radius = if blur_enabled {
            blur.clamp(0.0, 1.0) * blur_max * blur_mult
        } else {
            0.0
        };

        let shadow_enabled = flag(MultiEffect::SHADOW_ENABLED.index);
        let shadow_opacity = num(MultiEffect::SHADOW_OPACITY.index);
        let shadow_blur = num(MultiEffect::SHADOW_BLUR.index);
        let shadow_hx = num(MultiEffect::SHADOW_HORIZONTAL_OFFSET.index);
        let shadow_vy = num(MultiEffect::SHADOW_VERTICAL_OFFSET.index);
        let shadow_col = color(MultiEffect::SHADOW_COLOR.index);
        let shadow_scale = num(MultiEffect::SHADOW_SCALE.index);
        let shadow = shadow_enabled.then(|| ShadowParams {
            blur_radius: shadow_blur.clamp(0.0, 1.0) * blur_max * blur_mult,
            opacity: shadow_opacity.clamp(0.0, 1.0),
            offset_x: shadow_hx,
            offset_y: shadow_vy,
            scale: shadow_scale,
            color: shadow_col,
        });

        let source_obj = obj_prop(e, obj, MultiEffect::SOURCE.index);
        let mask_obj = if mask_enabled {
            obj_prop(e, obj, MultiEffect::MASK_SOURCE.index)
        } else {
            None
        };
        // A source with items in it, or one whose own paint is no picture
        // of it (a Shape, a Text, a layered Item), is drawn by the scene
        // from its subtree, in the frame this paint is shown in: a picture
        // of the source alone would be made only to be thrown away, at each
        // write of a colour. A mask is drawn so too.
        let source_pic = source_obj.map(|src| own_picture(e, src));
        let (mask_img, scene_mask) = if mask_enabled {
            match mask_obj.map(|m| (m, own_picture(e, m))) {
                Some((_, Picture::Own(img))) => (Some(img), None),
                Some((m, Picture::FromScene)) => (None, Some(m)),
                Some((_, Picture::NotYet)) | None => return Self::none(None),
            }
        } else {
            (None, None)
        };
        let Some(source) = source_obj else {
            return Self::none(None);
        };
        let source_from_scene = matches!(source_pic, Some(Picture::FromScene));
        let source_img = match source_pic {
            Some(Picture::Own(img)) => Some(img),
            _ => None,
        };
        let inputs = Arc::new(EffectInputs {
            source,
            source_from_scene,
            source_img: source_img.clone(),
            scene_mask,
            mask_img,
            mask_params,
            adjust,
            col_c,
            fg_blur_radius,
            shadow,
            item_w,
            item_h,
            pad_px,
            pad,
        });
        match source_img {
            Some(img) if scene_mask.is_none() => Self::finish(e, &inputs, img),
            // What the scene draws from a subtree comes in
            // [`EffectPaint::with_pictures`].
            _ => Self::none(Some(inputs)),
        }
    }

    fn none(inputs: Option<Arc<EffectInputs>>) -> Self {
        Self {
            image: None,
            pad: [0.0; 4],
            inputs,
            _shadow: None,
        }
    }

    /// The item it draws, when it has one.
    pub(crate) fn source(&self) -> Option<ObjectId> {
        self.inputs.as_ref().map(|i| i.source)
    }

    /// The source item when the scene draws it from its subtree.
    pub(crate) fn scene_source(&self) -> Option<ObjectId> {
        self.inputs
            .as_ref()
            .filter(|i| i.source_from_scene)
            .map(|i| i.source)
    }

    /// The mask item when the scene draws it from its subtree.
    pub(crate) fn scene_mask(&self) -> Option<ObjectId> {
        self.inputs.as_ref().and_then(|i| i.scene_mask)
    }

    /// The same effect drawn from the pictures the scene made of the
    /// source and of the mask ([`Self::scene_source`],
    /// [`Self::scene_mask`]), each of the item with all it shows: its
    /// children are part of what the effect draws, as they are of the
    /// texture Qt renders the item into.
    pub(crate) fn with_pictures(
        &self,
        e: &Engine,
        source_img: Option<ImageHandle>,
        mask_img: Option<ImageHandle>,
    ) -> Self {
        let Some(inputs) = &self.inputs else {
            return self.clone();
        };
        let Some(source_img) = source_img.or_else(|| inputs.source_img.clone()) else {
            return self.clone();
        };
        if inputs.scene_mask.is_none() {
            return Self::finish(e, inputs, source_img);
        }
        let Some(mask_img) = mask_img else {
            // A mask that shows nothing lets nothing through.
            return Self::none(Some(Arc::clone(inputs)));
        };
        let with_mask = Arc::new(EffectInputs {
            mask_img: Some(mask_img),
            ..(**inputs).clone()
        });
        let mut paint = Self::finish(e, &with_mask, source_img);
        // What it reads stays what [`Self::read`] gave, so that the scene
        // draws the mask again when it changes.
        paint.inputs = Some(Arc::clone(inputs));
        paint
    }

    fn finish(e: &Engine, inputs: &Arc<EffectInputs>, source_img: ImageHandle) -> Self {
        let EffectInputs {
            mask_img,
            mask_params,
            adjust,
            col_c,
            fg_blur_radius,
            shadow,
            item_w,
            item_h,
            pad_px,
            pad,
            ..
        } = (**inputs).clone();
        let inputs = Some(Arc::clone(inputs));

        let has_spatial = fg_blur_radius > 0.0 || shadow.is_some() || pad_px.iter().any(|&p| p > 0);

        // Fast path: nothing enabled at all -> draw the source image directly.
        if !has_spatial && mask_params.is_none() && adjust.is_identity() {
            return Self {
                image: Some(source_img),
                pad: [0.0; 4],
                inputs,
                _shadow: None,
            };
        }

        let target_w = if has_spatial {
            item_w.round().max(0.0) as u32
        } else {
            source_img.width()
        };
        let target_h = if has_spatial {
            item_h.round().max(0.0) as u32
        } else {
            source_img.height()
        };
        if target_w == 0 || target_h == 0 {
            return Self::none(inputs);
        }

        let key = EffectKey {
            source_id: source_img.id(),
            mask_id: mask_img.as_ref().map(ImageHandle::id),
            width: target_w,
            height: target_h,
            pad: if has_spatial { pad_px } else { [0; 4] },
            mask: mask_params.map(|m| {
                [
                    m.min.to_bits(),
                    m.spread_min.to_bits(),
                    m.max.to_bits(),
                    m.spread_max.to_bits(),
                    u64::from(m.inverted),
                ]
            }),
            adjust: [
                adjust.brightness.to_bits(),
                adjust.contrast.to_bits(),
                adjust.saturation.to_bits(),
                adjust.colorization.to_bits(),
                u64::from(!adjust.is_identity()),
            ],
            colorization_rgba: [col_c.r, col_c.g, col_c.b, col_c.a],
            fg_blur_bits: fg_blur_radius.to_bits(),
            shadow: shadow.as_ref().map(|s| ShadowKey {
                blur_bits: s.blur_radius.to_bits(),
                opacity_bits: s.opacity.to_bits(),
                offset_x_bits: s.offset_x.to_bits(),
                offset_y_bits: s.offset_y.to_bits(),
                scale_bits: s.scale.to_bits(),
                color_rgba: [s.color.r, s.color.g, s.color.b, s.color.a],
            }),
        };

        let cache = e.extension::<Effects>();
        if let Some((hit, shadow)) = cache.0.borrow().get(&key).and_then(|(img, sh)| {
            Some((
                img.upgrade()?,
                sh.as_ref().and_then(std::sync::Weak::upgrade),
            ))
        }) {
            return Self {
                image: Some(hit),
                pad: if has_spatial { pad } else { [0.0; 4] },
                inputs,
                _shadow: shadow.map(Held),
            };
        }

        let composed = compose_effect(
            &source_img,
            mask_img.as_ref(),
            mask_params,
            adjust,
            (target_w, target_h),
            if has_spatial { pad_px } else { [0; 4] },
            fg_blur_radius,
            shadow,
            &e.extension::<Shadows>(),
        );

        let (image, shadow) = composed.unzip();
        let shadow = shadow.flatten();
        if let Some(img) = &image {
            let mut map = cache.0.borrow_mut();
            map.retain(|_, (v, _)| v.is_alive());
            map.insert(key, (img.downgrade(), shadow.as_ref().map(Arc::downgrade)));
        }

        Self {
            image,
            pad: if has_spatial { pad } else { [0.0; 4] },
            inputs,
            _shadow: shadow.map(Held),
        }
    }

    pub fn paint(&self, size: kurbo::Size, out: &mut DisplayListBuilder) {
        let Some(image) = &self.image else { return };
        if size.width <= 0.0 || size.height <= 0.0 {
            return;
        }
        let [pl, pt, pr, pb] = self.pad;
        let dst = kurbo::Rect::new(-pl, -pt, size.width + pr, size.height + pb);
        if dst.width() <= 0.0 || dst.height() <= 0.0 {
            return;
        }
        out.push(DrawOp::Image {
            image: image.clone(),
            src: image.rect(),
            dst,
            tile: None,
            mirror: [false; 2],
            smooth: true,
            opacity: 1.0,
            tint: None,
        });
    }
}

fn obj_prop(e: &Engine, obj: ObjectId, prop: ljos_engine::PropIndex) -> Option<ObjectId> {
    match e.read(obj, prop) {
        Value::Object(id) => Some(id),
        _ => None,
    }
}

/// Extracts an [`ImageHandle`] from a source or mask item (`Image`, `Canvas`,
/// or `Rectangle`), tracking its reactive paint inputs.
/// The pixels of a composed item and what it shows (from
/// [`RenderTree::compose_subtree`]), one per logical pixel.
pub(crate) fn picture(snap: &ljos_render::FrameSnapshot) -> Option<ImageHandle> {
    picture_at(snap, 1.0)
}

/// The same, `scale` pixels per logical pixel.
pub(crate) fn picture_at(snap: &ljos_render::FrameSnapshot, scale: f32) -> Option<ImageHandle> {
    if snap.viewport.width() < 1.0 || snap.viewport.height() < 1.0 {
        return None;
    }
    let mut r = VelloCpuReference::new(RasterConfig::default());
    let rgba = r.render(&ljos_render::FrameView::new(snap, scale)).ok()?;
    ImageHandle::from_straight(rgba.width, rgba.height, rgba.data).ok()
}

/// What a source or a mask item gives an effect.
enum Picture {
    /// A picture read from its own paint.
    Own(ImageHandle),
    /// The scene draws it from its subtree: it has items in it, its own
    /// paint is no picture of it, or what it paints follows the scale of
    /// the display, which only the scene knows.
    FromScene,
    /// An `Image` or a `Canvas` with nothing to show yet.
    NotYet,
}

fn own_picture(e: &Engine, item: ObjectId) -> Picture {
    if !e.visual_children(item).is_empty() {
        return Picture::FromScene;
    }
    // One with no parent is in no scene (a source written in the effect
    // itself), and is drawn here for a display of one pixel to the logical.
    if is_a::<Rectangle>(e, item)
        && e.visual_parent(item).is_some()
        && RectanglePaint::read(e, item).follows_scale()
    {
        return Picture::FromScene;
    }
    if let Some(img) = read_item_image(e, item) {
        return Picture::Own(img);
    }
    if is_a::<crate::image::Image>(e, item) || is_a::<Canvas>(e, item) {
        Picture::NotYet
    } else {
        Picture::FromScene
    }
}

pub(crate) fn read_item_image(e: &Engine, item: ObjectId) -> Option<ImageHandle> {
    if is_a::<crate::image::Image>(e, item) {
        return ImagePaint::read(e, item).image().cloned();
    }
    if is_a::<Canvas>(e, item) {
        let mut b = DisplayListBuilder::new();
        CanvasPicture::read(e, item).paint(kurbo::Size::ZERO, &mut b);
        return b.finish().ops().iter().find_map(|op| match op {
            DrawOp::Image { image, .. } => Some(image.clone()),
            _ => None,
        });
    }
    if is_a::<Rectangle>(e, item) {
        let w = e.read(item, Item::WIDTH.index).to_number().round().max(0.0) as u32;
        let h = e
            .read(item, Item::HEIGHT.index)
            .to_number()
            .round()
            .max(0.0) as u32;
        if w == 0 || h == 0 {
            return None;
        }
        let rp = RectanglePaint::read(e, item);
        if rp.radii.iter().all(|&r| r <= 0.0) && rp.border_width <= 0.0 && rp.gradient.is_none() {
            return ImageHandle::filled(w, h, to_rgba(rp.color).to_premul_u8()).ok();
        }
        let size = kurbo::Size::new(f64::from(w), f64::from(h));
        let mut tree = RenderTree::new();
        let mut b = DisplayListBuilder::new();
        rp.paint(size, 1.0, &mut b);
        tree.set_content(tree.root(), Some(b.finish_arc()));
        let snap = tree.compose(kurbo::Rect::from_origin_size((0.0, 0.0), size), 0);
        let mut r = VelloCpuReference::new(RasterConfig::default());
        let rgba = r.render(&ljos_render::FrameView::new(&snap, 1.0)).ok()?;
        return ImageHandle::from_straight(rgba.width, rgba.height, rgba.data).ok();
    }
    ImagePaint::read(e, item).image().cloned()
}

#[derive(Clone, Copy, Debug)]
struct Mask {
    min: f64,
    spread_min: f64,
    max: f64,
    spread_max: f64,
    inverted: bool,
}

impl Mask {
    /// The factor a mask alpha of `a` (0..=1) scales the source by:
    /// the alpha itself inside the threshold window, nothing outside
    /// it, each edge softened over its spread.
    fn factor(self, a: f64) -> f64 {
        let lo = edge(a, self.min, self.spread_min);
        // At the maximum itself the pixel is kept; only above it is it
        // masked away, so the upper edge only bites past `max`.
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

/// 0 below `at - spread/2`, 1 above `at + spread/2`, smooth between;
/// a step at `at` when the spread is 0 (at the threshold itself the
/// pixel is kept).
fn edge(a: f64, at: f64, spread: f64) -> f64 {
    let spread = spread.clamp(0.0, 1.0);
    if spread <= 0.0 {
        return if a >= at { 1.0 } else { 0.0 };
    }
    let t = ((a - (at - spread / 2.0)) / spread).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Colour adjustment parameters (`brightness`, `contrast`, `saturation`,
/// `colorization` / `colorizationColor`).
///
/// Reference: <https://doc.qt.io/qt-6/qml-qtquick-effects-multieffect.html>
#[derive(Clone, Copy, Debug)]
struct ColourAdjust {
    brightness: f64,
    contrast: f64,
    saturation: f64,
    colorization: f64,
    colorization_color: [f64; 4],
}

impl Default for ColourAdjust {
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

impl ColourAdjust {
    fn is_identity(self) -> bool {
        self.brightness == 0.0
            && self.contrast == 0.0
            && self.saturation == 0.0
            && (self.colorization <= 0.0 || self.colorization_color[3] <= 0.0)
    }

    /// Applies `brightness` -> `contrast` -> `saturation` -> `colorization` to
    /// straight-alpha sRGB channels in `0.0..=1.0`.
    fn apply(self, r: f64, g: f64, b: f64) -> (f64, f64, f64) {
        // 1. Brightness: the docs give only the range (#brightness-prop);
        //    an additive shift is the standard formulation.
        let mut r = (r + self.brightness).clamp(0.0, 1.0);
        let mut g = (g + self.brightness).clamp(0.0, 1.0);
        let mut b = (b + self.brightness).clamp(0.0, 1.0);

        // 2. Contrast: BrightnessContrast#contrast-prop says decrease is
        //    linear and increase a non-linear curve reaching very high
        //    contrast at the top; 1/(1 - c) is the curve Ljós picks.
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

        // 3. Saturation: #saturation-prop gives -1 as "totally desaturated"
        //    and no upper bound; qml6 scales chroma around Rec. 601 luma.
        if self.saturation != 0.0 {
            let luma = luma(r, g, b);
            let s = (1.0 + self.saturation).max(0.0);
            r = (luma + (r - luma) * s).clamp(0.0, 1.0);
            g = (luma + (g - luma) * s).clamp(0.0, 1.0);
            b = (luma + (b - luma) * s).clamp(0.0, 1.0);
        }

        // 4. Colorization: as qml6 draws it, a blend towards colorizationColor
        //    times the luma, weighted by colorization * colorizationColor.a.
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

/// Rec. 601 luma of sRGB channels, which `saturation` and `colorization`
/// work from on qml6.
fn luma(r: f64, g: f64, b: f64) -> f64 {
    0.299 * r + 0.587 * g + 0.114 * b
}

#[derive(Clone, Copy, Debug)]
struct ShadowParams {
    blur_radius: f64,
    opacity: f64,
    offset_x: f64,
    offset_y: f64,
    scale: f64,
    color: Color,
}

/// Applies the mask and colour adjustments to `source`, returning a
/// premultiplied RGBA8 image at `source`'s dimensions.
fn mask_and_adjust(
    source: &ImageHandle,
    mask: Option<&ImageHandle>,
    mask_params: Option<Mask>,
    adjust: ColourAdjust,
) -> Option<ImageHandle> {
    let (w, h) = (source.width(), source.height());
    if w == 0 || h == 0 {
        return None;
    }
    let mask_pair = match (mask, mask_params) {
        (Some(m), Some(mp)) => {
            if m.width() == 0 || m.height() == 0 {
                return None;
            }
            Some((m.data(), m.width(), m.height(), mp))
        }
        _ => None,
    };

    if mask_pair.is_none() && adjust.is_identity() {
        return Some(source.clone());
    }

    let src = source.data();
    let mut out = Vec::with_capacity(src.len());
    let identity_colour = adjust.is_identity();

    for y in 0..h {
        for x in 0..w {
            let mask_f = match mask_pair {
                Some((ref msk, mw, mh, m)) => {
                    let mx = x * mw / w;
                    let my = y * mh / h;
                    let a =
                        f64::from(msk[(my as usize * mw as usize + mx as usize) * 4 + 3]) / 255.0;
                    m.factor(a)
                }
                None => 1.0,
            };

            let i = (y as usize * w as usize + x as usize) * 4;
            let pa = src[i + 3];
            if pa == 0 || mask_f <= 0.0 {
                out.extend_from_slice(&[0, 0, 0, 0]);
                continue;
            }

            if identity_colour {
                for c in 0..4 {
                    out.push((f64::from(src[i + c]) * mask_f).round() as u8);
                }
            } else {
                let inv_a = 1.0 / f64::from(pa);
                let r = (f64::from(src[i]) * inv_a).clamp(0.0, 1.0);
                let g = (f64::from(src[i + 1]) * inv_a).clamp(0.0, 1.0);
                let b = (f64::from(src[i + 2]) * inv_a).clamp(0.0, 1.0);
                let (r, g, b) = adjust.apply(r, g, b);
                let out_a = (f64::from(pa) / 255.0) * mask_f;
                let scale = out_a * 255.0;
                out.push((r * scale).round().clamp(0.0, 255.0) as u8);
                out.push((g * scale).round().clamp(0.0, 255.0) as u8);
                out.push((b * scale).round().clamp(0.0, 255.0) as u8);
                out.push(scale.round().clamp(0.0, 255.0) as u8);
            }
        }
    }
    ImageHandle::from_premultiplied(w, h, out).ok()
}

/// Composes the full `MultiEffect` pipeline (mask, colour adjustments, padded
/// canvas, foreground Gaussian blur, and drop shadow).
#[allow(clippy::too_many_arguments)]
fn compose_effect(
    source: &ImageHandle,
    mask: Option<&ImageHandle>,
    mask_params: Option<Mask>,
    adjust: ColourAdjust,
    target_size: (u32, u32),
    pad: [u32; 4],
    fg_blur_radius: f64,
    shadow: Option<ShadowParams>,
    shadows: &Shadows,
) -> Option<(ImageHandle, Option<Arc<[f32]>>)> {
    let adjusted = mask_and_adjust(source, mask, mask_params, adjust)?;
    let has_spatial = fg_blur_radius > 0.0 || shadow.is_some() || pad.iter().any(|&p| p > 0);
    if !has_spatial {
        return Some((adjusted, None));
    }

    let (w, h) = (target_size.0 as usize, target_size.1 as usize);
    let base = adjusted.resized(target_size.0, target_size.1)?;
    let base_data = base.data();

    let [pl, pt, pr, pb] = [
        pad[0] as usize,
        pad[1] as usize,
        pad[2] as usize,
        pad[3] as usize,
    ];
    let cw = w.checked_add(pl)?.checked_add(pr)?;
    let ch = h.checked_add(pt)?.checked_add(pb)?;
    if cw == 0 || ch == 0 {
        return None;
    }

    // Place the (masked, colour-adjusted) source at `(pl, pt)` inside the
    // `cw x ch` padded canvas.
    let mut fg = vec![0u8; cw * ch * 4];
    for y in 0..h {
        let src_row = &base_data[y * w * 4..(y + 1) * w * 4];
        let dst_off = ((pt + y) * cw + pl) * 4;
        fg[dst_off..dst_off + w * 4].copy_from_slice(src_row);
    }

    if fg_blur_radius > 0.0 {
        fg = gaussian_blur_rgba(&fg, cw, ch, fg_blur_radius);
    }

    let mut kept = None;
    if let Some(sh) = shadow
        && sh.opacity > 0.0
        && sh.color.a > 0
        && sh.scale > 0.0
    {
        let canvas = Padded {
            w,
            h,
            pl,
            pt,
            cw,
            ch,
        };
        let sh_alpha = shadows.alpha(&base_data, canvas, sh);

        let col_r = f64::from(sh.color.r) / 65535.0;
        let col_g = f64::from(sh.color.g) / 65535.0;
        let col_b = f64::from(sh.color.b) / 65535.0;
        let col_a = (f64::from(sh.color.a) / 65535.0) * sh.opacity;

        // A pixel the same as the one before, over the same shadow, comes
        // out the same; most of a shadow's pixels are one of a few.
        let mut last: Option<(u32, [u8; 4], [u8; 4])> = None;
        for (i, a) in sh_alpha.iter().enumerate() {
            let p = i * 4;
            // Opaque foreground hides the shadow: source-over leaves it as it is.
            if fg[p + 3] == 255 {
                continue;
            }
            let sa = (f64::from(*a) * col_a).clamp(0.0, 1.0);
            if sa <= 0.0 {
                continue;
            }
            let px = [fg[p], fg[p + 1], fg[p + 2], fg[p + 3]];
            if let Some((la, lpx, out)) = last
                && la == a.to_bits()
                && lpx == px
            {
                fg[p..p + 4].copy_from_slice(&out);
                continue;
            }
            let fa = f64::from(fg[p + 3]) / 255.0;
            let inv_fa = 1.0 - fa;
            let sa_255 = sa * 255.0;
            let sr = col_r * sa_255;
            let sg = col_g * sa_255;
            let sb = col_b * sa_255;

            fg[p] = (f64::from(fg[p]) + sr * inv_fa).round().clamp(0.0, 255.0) as u8;
            fg[p + 1] = (f64::from(fg[p + 1]) + sg * inv_fa)
                .round()
                .clamp(0.0, 255.0) as u8;
            fg[p + 2] = (f64::from(fg[p + 2]) + sb * inv_fa)
                .round()
                .clamp(0.0, 255.0) as u8;
            fg[p + 3] = (f64::from(fg[p + 3]) + sa_255 * inv_fa)
                .round()
                .clamp(0.0, 255.0) as u8;
            last = Some((a.to_bits(), px, [fg[p], fg[p + 1], fg[p + 2], fg[p + 3]]));
        }
        kept = Some(sh_alpha);
    }

    let image = ImageHandle::from_premultiplied(cw as u32, ch as u32, fg).ok()?;
    Some((image, kept))
}

/// Where a `w x h` source sits in its `cw x ch` padded canvas.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct Padded {
    w: usize,
    h: usize,
    pl: usize,
    pt: usize,
    cw: usize,
    ch: usize,
}

/// The blurred shadows in use, by what a shadow is made of: its source's
/// alpha, where that sits, and the shadow's offset, scale and blur. Its
/// colour and opacity are not part of it, nor the colours of the source,
/// so an effect whose source changes only its colours or text, or whose
/// shadow changes only its colour, blurs nothing again, and equal shapes
/// share one shadow.
#[derive(Default)]
struct Shadows(RefCell<HashMap<ShadowAlphaKey, std::sync::Weak<[f32]>>>);

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct ShadowAlphaKey {
    alpha: Vec<u8>,
    canvas: Padded,
    blur_bits: u64,
    offset_x_bits: u64,
    offset_y_bits: u64,
    scale_bits: u64,
}

impl Shadows {
    /// The shadow's alpha over the padded canvas, blurred: the one in use
    /// when there is one, else made (and kept while it is in use).
    fn alpha(&self, base: &[u8], c: Padded, sh: ShadowParams) -> Arc<[f32]> {
        let key = ShadowAlphaKey {
            alpha: base.iter().skip(3).step_by(4).copied().collect(),
            canvas: c,
            blur_bits: sh.blur_radius.to_bits(),
            offset_x_bits: sh.offset_x.to_bits(),
            offset_y_bits: sh.offset_y.to_bits(),
            scale_bits: sh.scale.to_bits(),
        };
        if let Some(hit) = self.0.borrow().get(&key).and_then(std::sync::Weak::upgrade) {
            return hit;
        }
        let made: Arc<[f32]> = shadow_alpha(base, c, sh).into();
        let mut map = self.0.borrow_mut();
        map.retain(|_, v| v.strong_count() > 0);
        map.insert(key, Arc::downgrade(&made));
        made
    }

    #[cfg(test)]
    fn len(&self) -> usize {
        self.0
            .borrow()
            .values()
            .filter(|v| v.strong_count() > 0)
            .count()
    }
}

/// The source's alpha scaled about its centre and offset, over the padded
/// canvas, then blurred.
fn shadow_alpha(base: &[u8], c: Padded, sh: ShadowParams) -> Vec<f32> {
    let Padded {
        w,
        h,
        pl,
        pt,
        cw,
        ch,
    } = c;
    let mut sh_alpha = vec![0.0f32; cw * ch];
    let center_x = pl as f64 + w as f64 * 0.5;
    let center_y = pt as f64 + h as f64 * 0.5;
    let inv_scale = 1.0 / sh.scale;

    // Which source column each canvas column samples is the same on
    // every row.
    let columns: Vec<Option<usize>> = (0..cw)
        .map(|cx| {
            let px = cx as f64 + 0.5;
            let sx = (px - sh.offset_x - center_x) * inv_scale + w as f64 * 0.5;
            (sx >= 0.0 && sx < w as f64).then(|| sx.floor() as usize)
        })
        .collect();
    for cy in 0..ch {
        let py = cy as f64 + 0.5;
        let sy = (py - sh.offset_y - center_y) * inv_scale + h as f64 * 0.5;
        if sy < 0.0 || sy >= h as f64 {
            continue;
        }
        let sy_i = sy.floor() as usize;
        let out = &mut sh_alpha[cy * cw..(cy + 1) * cw];
        for (o, sx_i) in out.iter_mut().zip(&columns) {
            if let Some(sx_i) = sx_i {
                *o = f32::from(base[(sy_i * w + sx_i) * 4 + 3]) / 255.0;
            }
        }
    }

    if sh.blur_radius > 0.0 {
        sh_alpha = gaussian_blur_alpha(&sh_alpha, cw, ch, sh.blur_radius);
    }
    sh_alpha
}

/// Builds a normalized 1D Gaussian kernel of half-width $r = \lceil R \rceil$
/// and standard deviation $\sigma = R / 2$.
fn gaussian_kernel(radius: f64) -> Option<(usize, Vec<f32>)> {
    if !radius.is_finite() || radius <= 0.0 {
        return None;
    }
    let r = (radius.ceil() as usize).min(256);
    if r == 0 {
        return None;
    }
    let sigma = (radius / 2.0).max(0.5);
    let two_sigma_sq = 2.0 * sigma * sigma;
    let mut weights = Vec::with_capacity(2 * r + 1);
    let mut sum = 0.0f64;
    let r_i = r as isize;
    for k in -r_i..=r_i {
        let d = k as f64;
        let w = (-d * d / two_sigma_sq).exp();
        weights.push(w);
        sum += w;
    }
    let norm = weights.into_iter().map(|w| (w / sum) as f32).collect();
    Some((r, norm))
}

/// Two-pass separable 1D Gaussian blur over a premultiplied RGBA8 buffer of
/// size `w x h`, with transparent (`0`) boundary outside `0..w` and `0..h`.
fn gaussian_blur_rgba(src: &[u8], w: usize, h: usize, radius: f64) -> Vec<u8> {
    let Some((r, kernel)) = gaussian_kernel(radius) else {
        return src.to_vec();
    };
    let src: Vec<f32> = src.iter().map(|&c| f32::from(c)).collect();
    let mid = blur_passes(&src, w, h, 4, r, &kernel);
    mid.iter()
        .map(|&c| c.round().clamp(0.0, 255.0) as u8)
        .collect()
}

/// Two-pass separable 1D Gaussian blur over a single-channel alpha buffer in
/// `0.0..=1.0`, with `0.0` outside `0..w` and `0..h`.
fn gaussian_blur_alpha(src: &[f32], w: usize, h: usize, radius: f64) -> Vec<f32> {
    let Some((r, kernel)) = gaussian_kernel(radius) else {
        return src.to_vec();
    };
    blur_passes(src, w, h, 1, r, &kernel)
}

/// Blurs along the rows, then along the columns, of `w x h` pixels of
/// `channels` values each.
///
/// Each pass adds one tap at a time to a whole run of pixels rather than
/// summing one pixel's taps at a time: the column pass then reads rows
/// one after another instead of a value from each, and the loops are the
/// compiler's to vectorise. A pixel still sums its taps from the first to
/// the last, from 0.0, so the numbers are the ones a pixel at a time gives.
///
/// A shape's rows are mostly the same as the row before (the straight
/// sides of a rectangle, the empty padding), and the same row blurs to
/// the same numbers: the row pass blurs it once, and the column pass
/// works out once each row whose taps all fall on the same row.
fn blur_passes(
    src: &[f32],
    w: usize,
    h: usize,
    channels: usize,
    r: usize,
    kernel: &[f32],
) -> Vec<f32> {
    let row = w * channels;
    let mut mid = vec![0.0f32; src.len()];
    if row == 0 {
        return mid;
    }
    let line = |y: usize| y * row..(y + 1) * row;
    let same = |v: &[f32], a: usize, b: usize| {
        v[line(a)]
            .iter()
            .zip(&v[line(b)])
            .all(|(x, y)| x.to_bits() == y.to_bits())
    };
    for y in 0..h {
        if y > 0 && same(src, y - 1, y) {
            mid.copy_within(line(y - 1), y * row);
        } else {
            taps(&mut mid[line(y)], &src[line(y)], r, kernel, channels);
        }
    }

    // `run[y]`: the first of the rows up to `y` that are all the same as `y`.
    let mut run = vec![0usize; h];
    for y in 1..h {
        run[y] = if same(&mid, y - 1, y) { run[y - 1] } else { y };
    }
    let mut out = vec![0.0f32; src.len()];
    for y in 0..h {
        // Rows `y - 1 - r ..= y + r`, all inside and all the same: row
        // `y` sums what row `y - 1` summed.
        if y > r && y + r < h && run[y + r] + r < y {
            out.copy_within(line(y - 1), y * row);
            continue;
        }
        let o = &mut out[line(y)];
        for sy in y.saturating_sub(r)..=(y + r).min(h - 1) {
            let weight = kernel[sy + r - y];
            for (o, m) in o.iter_mut().zip(&mid[line(sy)]) {
                *o += m * weight;
            }
        }
    }
    debug_assert_eq!(out.len(), w * h * channels);
    out
}

/// `out[i] += src[i + k * step] * kernel[k + r]` for `k` from `-r` to `r`,
/// wherever `i + k * step` is inside `src`: one pass of the blur along a
/// line of pixels `step` values apart, with nothing outside the line.
fn taps(out: &mut [f32], src: &[f32], r: usize, kernel: &[f32], step: usize) {
    let n = src.len();
    for (i, &weight) in kernel.iter().enumerate() {
        let shift = i.abs_diff(r) * step;
        if shift >= n {
            continue;
        }
        let (out, src) = if i < r {
            (&mut out[shift..], &src[..n - shift])
        } else {
            (&mut out[..n - shift], &src[shift..])
        };
        for (o, s) in out.iter_mut().zip(src) {
            *o += s * weight;
        }
    }
}

/// The source scaled per pixel by the mask, sampled to the source's
/// size. `None` only if the composed picture cannot be made (a size
/// the image type refuses).
#[cfg(test)]
fn masked(source: &ImageHandle, mask: &ImageHandle, m: Mask) -> Option<ImageHandle> {
    mask_and_adjust(source, Some(mask), Some(m), ColourAdjust::default())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_default_window_keeps_the_alpha() {
        let m = Mask {
            min: 0.0,
            spread_min: 0.0,
            max: 1.0,
            spread_max: 0.0,
            inverted: false,
        };
        assert_eq!(m.factor(0.0), 0.0);
        assert_eq!(m.factor(0.5), 0.5);
        assert_eq!(m.factor(1.0), 1.0);
    }

    #[test]
    fn outside_the_window_is_masked_away() {
        let m = Mask {
            min: 0.6,
            spread_min: 0.0,
            max: 0.4,
            spread_max: 0.0,
            inverted: false,
        };
        assert_eq!(
            m.factor(0.5),
            0.0,
            "below the minimum and above the maximum"
        );
        let wide = Mask { max: 1.0, ..m };
        assert_eq!(wide.factor(0.5), 0.0, "below the minimum alone");
        assert_eq!(wide.factor(0.6), 0.6, "at the minimum, kept");
    }

    #[test]
    fn a_composite_scales_premultiplied_pixels() {
        let red = ImageHandle::filled(2, 1, [255, 0, 0, 255]).unwrap();
        let half = ImageHandle::filled(1, 1, [255, 255, 255, 128]).unwrap();
        let m = Mask {
            min: 0.0,
            spread_min: 0.0,
            max: 1.0,
            spread_max: 0.0,
            inverted: false,
        };
        let out = masked(&red, &half, m).unwrap();
        assert_eq!(out.pixel(0, 0), [128, 0, 0, 128]);
        assert_eq!(out.pixel(1, 0), [128, 0, 0, 128]);
    }

    #[test]
    fn colour_adjustments_follow_documented_formulas() {
        let red = ImageHandle::filled(1, 1, [255, 0, 0, 255]).unwrap();

        // Brightness -0.5 -> #800000, +0.5 -> #ff8080
        let dark = mask_and_adjust(
            &red,
            None,
            None,
            ColourAdjust {
                brightness: -0.5,
                ..ColourAdjust::default()
            },
        )
        .unwrap();
        assert_eq!(dark.pixel(0, 0), [128, 0, 0, 255]);

        let bright = mask_and_adjust(
            &red,
            None,
            None,
            ColourAdjust {
                brightness: 0.5,
                ..ColourAdjust::default()
            },
        )
        .unwrap();
        assert_eq!(bright.pixel(0, 0), [255, 128, 128, 255]);

        // Contrast -0.5 -> #bf4040, -1.0 -> #808080
        let low_c = mask_and_adjust(
            &red,
            None,
            None,
            ColourAdjust {
                contrast: -0.5,
                ..ColourAdjust::default()
            },
        )
        .unwrap();
        assert_eq!(low_c.pixel(0, 0), [191, 64, 64, 255]);

        // Saturation -1.0 -> Rec. 601 luma of red (0.299 * 255 = 76) -> #4c4c4c
        let desat = mask_and_adjust(
            &red,
            None,
            None,
            ColourAdjust {
                saturation: -1.0,
                ..ColourAdjust::default()
            },
        )
        .unwrap();
        assert_eq!(desat.pixel(0, 0), [76, 76, 76, 255]);

        // Colorization 0.5 towards blue (0, 0, 1, 1) times red's luma -> #800026
        let col = mask_and_adjust(
            &red,
            None,
            None,
            ColourAdjust {
                colorization: 0.5,
                colorization_color: [0.0, 0.0, 1.0, 1.0],
                ..ColourAdjust::default()
            },
        )
        .unwrap();
        assert_eq!(col.pixel(0, 0), [128, 0, 38, 255]);
    }

    #[test]
    fn gaussian_blur_preserves_symmetry_and_centre_peak() {
        let red = ImageHandle::filled(5, 5, [255, 0, 0, 255]).unwrap();
        let blurred = compose_effect(
            &red,
            None,
            None,
            ColourAdjust::default(),
            (5, 5),
            [4, 4, 4, 4],
            2.0,
            None,
            &Shadows::default(),
        )
        .unwrap()
        .0;
        assert_eq!((blurred.width(), blurred.height()), (13, 13));
        // Centre (6, 6) stays full red; 4 cardinal inner edges and 4 outer neighbours match.
        assert_eq!(blurred.pixel(6, 6), [255, 0, 0, 255]);
        let inner = blurred.pixel(4, 6);
        assert_eq!(inner, [179, 0, 0, 179]);
        assert_eq!(blurred.pixel(8, 6), inner);
        assert_eq!(blurred.pixel(6, 4), inner);
        assert_eq!(blurred.pixel(6, 8), inner);
        let outer = blurred.pixel(3, 6);
        assert_eq!(outer, [76, 0, 0, 76]);
        assert_eq!(blurred.pixel(9, 6), outer);
        assert_eq!(blurred.pixel(6, 3), outer);
        assert_eq!(blurred.pixel(6, 9), outer);
    }

    // The blur as it was first written, one output pixel at a time: the
    // faster one must give exactly its numbers.
    fn tap_by_tap_rgba(src: &[u8], w: usize, h: usize, radius: f64) -> Vec<u8> {
        let Some((r, kernel)) = gaussian_kernel(radius) else {
            return src.to_vec();
        };
        let r_i = r as isize;
        let w_i = w as isize;
        let h_i = h as isize;

        let mut mid = vec![0.0f32; w * h * 4];
        for y in 0..h {
            let row_off = y * w * 4;
            for x in 0..w {
                let mut acc = [0.0f32; 4];
                let k_min = (-r_i).max(-(x as isize));
                let k_max = r_i.min(w_i - 1 - x as isize);
                for k in k_min..=k_max {
                    let weight = kernel[(k + r_i) as usize];
                    let sx = (x as isize + k) as usize;
                    let p = row_off + sx * 4;
                    acc[0] += f32::from(src[p]) * weight;
                    acc[1] += f32::from(src[p + 1]) * weight;
                    acc[2] += f32::from(src[p + 2]) * weight;
                    acc[3] += f32::from(src[p + 3]) * weight;
                }
                let dst = row_off + x * 4;
                mid[dst..dst + 4].copy_from_slice(&acc);
            }
        }

        let mut out = vec![0u8; w * h * 4];
        for y in 0..h {
            let k_min = (-r_i).max(-(y as isize));
            let k_max = r_i.min(h_i - 1 - y as isize);
            for x in 0..w {
                let mut acc = [0.0f32; 4];
                for k in k_min..=k_max {
                    let weight = kernel[(k + r_i) as usize];
                    let sy = (y as isize + k) as usize;
                    let p = (sy * w + x) * 4;
                    acc[0] += mid[p] * weight;
                    acc[1] += mid[p + 1] * weight;
                    acc[2] += mid[p + 2] * weight;
                    acc[3] += mid[p + 3] * weight;
                }
                let dst = (y * w + x) * 4;
                out[dst] = acc[0].round().clamp(0.0, 255.0) as u8;
                out[dst + 1] = acc[1].round().clamp(0.0, 255.0) as u8;
                out[dst + 2] = acc[2].round().clamp(0.0, 255.0) as u8;
                out[dst + 3] = acc[3].round().clamp(0.0, 255.0) as u8;
            }
        }
        out
    }

    fn tap_by_tap_alpha(src: &[f32], w: usize, h: usize, radius: f64) -> Vec<f32> {
        let Some((r, kernel)) = gaussian_kernel(radius) else {
            return src.to_vec();
        };
        let r_i = r as isize;
        let w_i = w as isize;
        let h_i = h as isize;

        let mut mid = vec![0.0f32; w * h];
        for y in 0..h {
            let row_off = y * w;
            for x in 0..w {
                let mut acc = 0.0f32;
                let k_min = (-r_i).max(-(x as isize));
                let k_max = r_i.min(w_i - 1 - x as isize);
                for k in k_min..=k_max {
                    let weight = kernel[(k + r_i) as usize];
                    let sx = (x as isize + k) as usize;
                    acc += src[row_off + sx] * weight;
                }
                mid[row_off + x] = acc;
            }
        }

        let mut out = vec![0.0f32; w * h];
        for y in 0..h {
            let k_min = (-r_i).max(-(y as isize));
            let k_max = r_i.min(h_i - 1 - y as isize);
            for x in 0..w {
                let mut acc = 0.0f32;
                for k in k_min..=k_max {
                    let weight = kernel[(k + r_i) as usize];
                    let sy = (y as isize + k) as usize;
                    acc += mid[sy * w + x] * weight;
                }
                out[y * w + x] = acc;
            }
        }
        out
    }

    fn noise(n: usize, seed: u32) -> impl Iterator<Item = u32> {
        let mut x = seed;
        (0..n).map(move |_| {
            x ^= x << 13;
            x ^= x >> 17;
            x ^= x << 5;
            x
        })
    }

    #[test]
    fn the_blur_gives_the_same_numbers_as_one_pixel_at_a_time() {
        for (w, h, radius) in [
            (1, 1, 1.0),
            (3, 2, 5.0),
            (17, 9, 2.5),
            (40, 31, 7.0),
            (64, 3, 32.0),
        ] {
            let rgba: Vec<u8> = noise(w * h * 4, 7 + w as u32).map(|x| x as u8).collect();
            assert_eq!(
                gaussian_blur_rgba(&rgba, w, h, radius),
                tap_by_tap_rgba(&rgba, w, h, radius),
                "{w}x{h} r{radius}"
            );
            let alpha: Vec<f32> = noise(w * h, 3 + h as u32)
                .map(|x| (x % 1000) as f32 / 999.0)
                .collect();
            let fast = gaussian_blur_alpha(&alpha, w, h, radius);
            let slow = tap_by_tap_alpha(&alpha, w, h, radius);
            assert!(
                fast.iter()
                    .zip(&slow)
                    .all(|(a, b)| a.to_bits() == b.to_bits()),
                "{w}x{h} r{radius}"
            );
        }
    }

    /// A shape of rows that repeat, as a rounded rectangle's are: empty
    /// rows, a few rows of corner, and the same row many times.
    fn shape(w: usize, h: usize) -> Vec<f32> {
        (0..h)
            .flat_map(|y| {
                (0..w).map(move |x| {
                    let edge = y.min(h - 1 - y);
                    if edge < 3 || x < 2 || x + 2 >= w {
                        0.0
                    } else if edge < 6 {
                        ((x + edge) % 5) as f32 / 4.0
                    } else {
                        0.75
                    }
                })
            })
            .collect()
    }

    #[test]
    fn rows_that_repeat_blur_to_the_numbers_one_pixel_at_a_time_gives() {
        for (w, h, radius) in [(20, 40, 3.0), (9, 30, 6.5), (12, 12, 8.0), (30, 200, 32.0)] {
            let alpha = shape(w, h);
            let fast = gaussian_blur_alpha(&alpha, w, h, radius);
            let slow = tap_by_tap_alpha(&alpha, w, h, radius);
            assert!(
                fast.iter()
                    .zip(&slow)
                    .all(|(a, b)| a.to_bits() == b.to_bits()),
                "{w}x{h} r{radius}"
            );
            let rgba: Vec<u8> = alpha
                .iter()
                .flat_map(|&a| {
                    let v = (a * 255.0) as u8;
                    [v, v / 2, 0, v]
                })
                .collect();
            assert_eq!(
                gaussian_blur_rgba(&rgba, w, h, radius),
                tap_by_tap_rgba(&rgba, w, h, radius),
                "{w}x{h} r{radius}"
            );
        }
    }

    #[test]
    fn sources_of_one_shape_share_a_shadow_whatever_their_colours() {
        let shadows = Shadows::default();
        let shadow = ShadowParams {
            blur_radius: 8.0,
            opacity: 0.5,
            offset_x: 0.0,
            offset_y: 0.0,
            scale: 1.0,
            color: Color::rgba16(0, 0, 0, 65535),
        };
        let compose = |colour: [u8; 4], shadow: ShadowParams| {
            let src = ImageHandle::filled(20, 10, colour).unwrap();
            compose_effect(
                &src,
                None,
                None,
                ColourAdjust::default(),
                (20, 10),
                [8, 8, 8, 8],
                0.0,
                Some(shadow),
                &shadows,
            )
            .unwrap()
        };
        let (_, red) = compose([255, 0, 0, 255], shadow);
        let green_shadow = ShadowParams {
            color: Color::rgba16(0, 65535, 0, 65535),
            ..shadow
        };
        let (_, green) = compose([0, 0, 255, 255], green_shadow);
        assert!(Arc::ptr_eq(red.as_ref().unwrap(), green.as_ref().unwrap()));
        assert_eq!(shadows.len(), 1);
        let (_, moved) = compose(
            [0, 0, 255, 255],
            ShadowParams {
                offset_x: 2.0,
                ..shadow
            },
        );
        assert!(!Arc::ptr_eq(red.as_ref().unwrap(), moved.as_ref().unwrap()));
        assert_eq!(shadows.len(), 2);
        drop((red, green, moved));
        assert_eq!(shadows.len(), 0, "a shadow no picture uses is not kept");
    }

    fn item<T: ljos_engine::LjosType + Default>(e: &Engine, parent: Option<ObjectId>) -> ObjectId {
        let o = e.create_native(T::default(), parent).unwrap();
        if let Some(p) = parent {
            crate::add_data(e, p, o).unwrap();
        }
        e.complete(o).unwrap();
        o
    }

    /// A card of a rounded rectangle with an item on it, and a shadow.
    fn card(e: &Engine, with_item: bool) -> (ObjectId, ObjectId) {
        let root = item::<Item>(e, None);
        let src = item::<Rectangle>(e, Some(root));
        for (name, v) in [("width", 60.0), ("height", 80.0), ("radius", 8.0)] {
            e.write_by_name(src, name, Value::Real(v)).unwrap();
        }
        if with_item {
            item::<Rectangle>(e, Some(src));
        }
        let fx = item::<MultiEffect>(e, Some(root));
        e.write_by_name(fx, "source", Value::Object(src)).unwrap();
        for (name, v) in [("width", 60.0), ("height", 80.0)] {
            e.write_by_name(fx, name, Value::Real(v)).unwrap();
        }
        e.write_by_name(fx, "shadowEnabled", Value::Bool(true))
            .unwrap();
        (src, fx)
    }

    #[test]
    fn a_source_with_items_in_it_is_left_to_the_scene_to_draw() {
        let e = Engine::new();
        crate::register(&e);
        let (src, fx) = card(&e, true);
        let paint = EffectPaint::read(&e, fx);
        assert!(paint.image.is_none(), "no picture of the source alone");
        assert_eq!(paint.source(), Some(src), "the scene is told what to draw");

        let (_, fx) = card(&e, false);
        assert!(EffectPaint::read(&e, fx).image.is_some());
    }
}
