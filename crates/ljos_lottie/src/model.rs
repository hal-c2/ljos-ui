//! A Lottie file read into what drawing needs.
//!
//! The JSON is walked by hand rather than derived: the format writes the
//! same property as a number, an array, a keyframe list or an object
//! depending on the exporter and its age, and an unknown or broken part
//! should drop that part, not the whole file. Only a file that is not
//! JSON, or not an animation at all, is an error.

use std::collections::HashMap;
use std::sync::{Arc, OnceLock};

use ljos::item::ImageHandle;

use serde_json::{Map, Value};

use ljos::item::BlendMode;

use crate::anim::{Anim, Blend, Ease, Key};

/// Why a file could not be read as an animation.
#[derive(Debug, thiserror::Error)]
pub enum LoadError {
    /// Not JSON; Qt's warning names the parser's complaint the same way.
    #[error("JSON parse error: \"{0}\"")]
    Json(String),
    /// JSON that lacks what every animation has.
    #[error("not a Lottie animation: no {0}")]
    NotAnimation(&'static str),
}

/// A number property: one or more components.
pub type Prop = Anim<Vec<f64>>;

/// The whole animation.
#[derive(Debug)]
pub struct Composition {
    pub width: f64,
    pub height: f64,
    pub frame_rate: f64,
    pub in_point: f64,
    pub out_point: f64,
    pub layers: Arc<[Layer]>,
    /// Compositions layers can hold, by id.
    pub assets: HashMap<String, Arc<[Layer]>>,
    /// Pictures image layers show, by id.
    pub images: HashMap<String, Arc<Picture>>,
    pub markers: Vec<Marker>,
    /// What was read but is not drawn, for the warning a host may log.
    pub warnings: Vec<String>,
    /// The fonts text layers name and the glyphs they draw.
    pub text: crate::glyphs::Glyphs,
}

/// A picture an image layer shows, read and decoded after the file is: the
/// layer draws nothing until it is. Reading the file never decodes a
/// picture, so a small file carrying a large one stalls no thread that
/// reads it; the host decodes it off the UI thread
/// ([`Composition::decode_carried`] for work already off it).
#[derive(Debug)]
pub struct Picture {
    /// The size the layer gives it, which the pixels are stretched to.
    pub width: f64,
    pub height: f64,
    pub image: OnceLock<ImageHandle>,
    pub source: PictureSource,
}

/// Where a picture's pixels come from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PictureSource {
    /// Carried in the file as a `data:` URL: the image file's bytes, still
    /// encoded.
    Carried(Arc<[u8]>),
    /// A file beside the animation, as [`crate::asset::contained`] names
    /// it: a path below the animation's folder.
    Beside(String),
}

/// A named frame.
#[derive(Clone, Debug, PartialEq)]
pub struct Marker {
    pub name: String,
    pub frame: f64,
}

#[derive(Debug)]
pub struct Layer {
    pub kind: LayerKind,
    /// The layer's number, which `parent` names.
    pub index: Option<i64>,
    pub parent: Option<i64>,
    pub in_point: f64,
    pub out_point: f64,
    pub start_time: f64,
    pub stretch: f64,
    pub transform: Transform,
    /// Turned along the path its position moves on (`ao`).
    pub auto_orient: bool,
    pub hidden: bool,
    /// A track matte's source (`td`): drawn only through the layer it
    /// mattes, never by itself.
    pub matte_source: bool,
    /// The track matte this layer is drawn through (`tt`).
    pub matte: Option<Matte>,
    /// Masks cut the layer's content, in order (`masksProperties`).
    pub masks: Vec<Mask>,
    /// The layer's effects (`ef`), applied in their order.
    pub effects: Vec<Effect>,
    /// How the layer, its effects applied, mixes with the layers below it
    /// (`bm`).
    pub blend: BlendMode,
}

/// How a layer is drawn through another one's picture.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Matte {
    pub mode: MatteMode,
    /// The source's `ind` (`tp`); without it the layer just above is.
    pub source: Option<i64>,
}

/// What of the matte's picture lets the layer through.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MatteMode {
    Alpha,
    AlphaInverted,
    Luma,
    LumaInverted,
}

#[derive(Debug)]
pub struct Mask {
    pub mode: MaskMode,
    pub inverted: bool,
    /// In the layer's own coordinates, as its shapes are.
    pub path: Anim<Bez>,
    pub opacity: Prop,
    /// How far the outline grows (shrinks when negative), in pixels.
    pub expansion: Prop,
}

/// How a mask joins the masks before it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MaskMode {
    None,
    Add,
    Subtract,
    Intersect,
    Lighten,
    Darken,
    Difference,
}

/// One of a layer's effects that is drawn: which it is and its controls,
/// in their order, as the format identifies them, by position.
#[derive(Debug)]
pub struct Effect {
    pub kind: EffectKind,
    /// Whether it is switched on (`en`).
    pub enabled: bool,
    /// Each control's value (`ef[i].v`), a number, a point or a colour.
    pub controls: Vec<Prop>,
}

/// The effects drawn. lottie-web knows an effect by its type (`ty`);
/// After Effects writes those it has no type for as type 5 with their
/// match name (`mn`), the name Skia's Skottie knows them by.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EffectKind {
    /// 20, `ADBE Tint`.
    Tint,
    /// 21, `ADBE Fill`.
    Fill,
    /// 23, `ADBE Tritone`.
    Tritone,
    /// 24, `ADBE Pro Levels2`: Levels (Individual Controls).
    ProLevels,
    /// 25, `ADBE Drop Shadow`.
    DropShadow,
    /// 29, `ADBE Gaussian Blur 2`.
    GaussianBlur,
    /// 35, `ADBE Geometry2`.
    Transform,
    /// `ADBE Easy Levels2`: Levels.
    EasyLevels,
    /// `ADBE Black&White`.
    BlackAndWhite,
    /// `ADBE Threshold2`.
    Threshold,
    /// `ADBE Invert`.
    Invert,
    /// `ADBE Brightness & Contrast 2`.
    BrightnessContrast,
    /// `ADBE HUE SATURATION`.
    HueSaturation,
}

impl EffectKind {
    /// The effect of type `ty` and match name `mn`, if it is drawn. A type
    /// lottie-web knows is that effect, whatever its name; any other is
    /// known by its name.
    pub fn of(ty: i64, mn: Option<&str>) -> Option<Self> {
        Some(match ty {
            20 => Self::Tint,
            21 => Self::Fill,
            23 => Self::Tritone,
            24 => Self::ProLevels,
            25 => Self::DropShadow,
            29 => Self::GaussianBlur,
            35 => Self::Transform,
            _ => match mn? {
                "ADBE Tint" => Self::Tint,
                "ADBE Fill" => Self::Fill,
                "ADBE Tritone" => Self::Tritone,
                "ADBE Pro Levels2" => Self::ProLevels,
                "ADBE Drop Shadow" => Self::DropShadow,
                "ADBE Gaussian Blur 2" => Self::GaussianBlur,
                "ADBE Geometry2" => Self::Transform,
                "ADBE Easy Levels2" => Self::EasyLevels,
                "ADBE Black&White" => Self::BlackAndWhite,
                "ADBE Threshold2" => Self::Threshold,
                "ADBE Invert" => Self::Invert,
                "ADBE Brightness & Contrast 2" => Self::BrightnessContrast,
                "ADBE HUE SATURATION" => Self::HueSaturation,
                _ => return None,
            },
        })
    }
}

#[derive(Debug)]
pub enum LayerKind {
    Shapes(Vec<Shape>),
    Precomp {
        id: String,
        /// Time remapping, in seconds.
        remap: Option<Prop>,
        /// The rectangle it shows its composition in, from its origin.
        width: f64,
        height: f64,
    },
    Solid {
        color: [f64; 4],
        width: f64,
        height: f64,
    },
    Text(Box<crate::text::TextLayer>),
    /// A picture, by the id of its asset.
    Image {
        id: String,
    },
    /// A null layer, or one of a kind not drawn yet (camera).
    Empty,
}

#[derive(Debug, Default)]
pub struct Transform {
    pub anchor: Prop,
    pub position: Position,
    pub scale: Prop,
    pub rotation: Prop,
    /// A 3D layer's turns about x and y, after the one about z, and its
    /// orientation (x, y, z) after those; degrees.
    pub rotation_x: Prop,
    pub rotation_y: Prop,
    pub orientation: Prop,
    pub opacity: Prop,
    pub skew: Prop,
    pub skew_axis: Prop,
}

#[derive(Debug)]
pub enum Position {
    Joined(Prop),
    Split(Prop, Prop),
}

impl Default for Position {
    fn default() -> Self {
        Position::Joined(Prop::default())
    }
}

/// The outline of a free path.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Bez {
    pub closed: bool,
    pub vertices: Vec<[f64; 2]>,
    pub in_tangents: Vec<[f64; 2]>,
    pub out_tangents: Vec<[f64; 2]>,
}

impl Blend for Bez {
    fn blend(&self, to: &Self, progress: &dyn Fn(usize) -> f64) -> Self {
        let u = progress(0);
        let mix = |a: &[[f64; 2]], b: &[[f64; 2]]| -> Vec<[f64; 2]> {
            a.iter()
                .enumerate()
                .map(|(i, p)| {
                    let q = b.get(i).unwrap_or(p);
                    [p[0] + (q[0] - p[0]) * u, p[1] + (q[1] - p[1]) * u]
                })
                .collect()
        };
        Bez {
            closed: self.closed,
            vertices: mix(&self.vertices, &to.vertices),
            in_tangents: mix(&self.in_tangents, &to.in_tangents),
            out_tangents: mix(&self.out_tangents, &to.out_tangents),
        }
    }
}

#[derive(Debug)]
pub struct Gradient {
    /// `true` for radial.
    pub radial: bool,
    pub start: Prop,
    pub end: Prop,
    /// The radial focus: how far towards the edge, in percent, and at
    /// what angle.
    pub highlight: Prop,
    pub angle: Prop,
    /// How many colour stops lead `colors`; opacity stops follow.
    pub count: usize,
    pub colors: Prop,
}

#[derive(Debug)]
pub struct StrokeStyle {
    pub width: Prop,
    pub cap: u8,
    pub join: u8,
    pub miter: f64,
    /// Dash lengths and gaps, alternating, then the offset last.
    pub dashes: Vec<(DashKind, Prop)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DashKind {
    Dash,
    Gap,
    Offset,
}

#[derive(Debug)]
pub enum Paint {
    Color(Prop),
    Gradient(Gradient),
}

#[derive(Debug)]
pub enum Shape {
    Group(Vec<Shape>),
    Rect {
        position: Prop,
        size: Prop,
        roundness: Prop,
    },
    Ellipse {
        position: Prop,
        size: Prop,
    },
    Path(Anim<Bez>),
    /// A rectangle, ellipse, path or star drawn the other way round
    /// (`d` 3), which a trim follows and a non-zero fill counts.
    Reversed(Box<Shape>),
    Star {
        star: bool,
        points: Prop,
        position: Prop,
        rotation: Prop,
        outer: Prop,
        inner: Prop,
        /// How far the sides bend out at the outer points (`os`), and at
        /// the inner ones (`is`), as a percent.
        outer_roundness: Prop,
        inner_roundness: Prop,
    },
    Fill {
        paint: Paint,
        opacity: Prop,
        even_odd: bool,
        /// How the fill mixes with what is drawn below it (`bm`).
        blend: BlendMode,
    },
    Stroke {
        paint: Paint,
        opacity: Prop,
        style: StrokeStyle,
        /// How the stroke mixes with what is drawn below it (`bm`).
        blend: BlendMode,
    },
    Transform(Transform),
    Trim {
        start: Prop,
        end: Prop,
        offset: Prop,
        /// Trimmed one after the other, as one long path.
        sequential: bool,
    },
    /// Reshapes the outlines of the shapes before it in its group.
    Modifier(Modifier),
    /// Draws the shapes before it again, each copy moved on.
    Repeater(Repeater),
    /// A kind not drawn yet (twist).
    Other,
}

/// A shape item that changes the outlines before it, rather than adding one.
#[derive(Debug)]
pub enum Modifier {
    /// Grows (`amount` > 0) or shrinks an outline; `join` is 1 miter,
    /// 2 round, 3 bevel.
    Offset { amount: Prop, join: u8, miter: Prop },
    /// Moves the points towards the centre (negative) or away from it.
    PuckerBloat(Prop),
    /// Ridges along the outline: `size` high, `ridges` per segment,
    /// `kind` 1 corners, 2 smooth.
    ZigZag {
        size: Prop,
        ridges: Prop,
        kind: Prop,
    },
    /// Rounds the corners between straight segments by a radius.
    RoundCorners(Prop),
    /// One outline of the shapes before it: 1 merge, 2 add, 3 subtract,
    /// 4 intersect, 5 exclude.
    Merge(u8),
}

#[derive(Debug)]
pub struct Repeater {
    pub copies: Prop,
    pub offset: Prop,
    /// Each copy drawn over the one before it (`m` 1), or under it (2).
    pub above: bool,
    pub transform: Transform,
    pub start_opacity: Prop,
    pub end_opacity: Prop,
}

impl Shape {
    pub fn is_geometry(&self) -> bool {
        matches!(
            self,
            Shape::Rect { .. }
                | Shape::Ellipse { .. }
                | Shape::Path(_)
                | Shape::Star { .. }
                | Shape::Reversed(_)
        )
    }
}

impl Composition {
    /// Decodes, here and now, the pictures the file carries: for work
    /// already off the UI thread (a tool drawing frames, a parser on the
    /// compute pool). The item never calls it on the UI thread; it decodes
    /// each on the compute pool instead. One that does not decode stays
    /// empty, and says why.
    pub fn decode_carried(&self) -> Vec<String> {
        let mut failed = Vec::new();
        for picture in self.images.values() {
            if let PictureSource::Carried(bytes) = &picture.source
                && picture.image.get().is_none()
            {
                match ljos::item::decode_image(bytes) {
                    Ok(image) => {
                        let _ = picture.image.set(image);
                    }
                    Err(e) => failed.push(format!("an image asset is not drawn: {e}")),
                }
            }
        }
        failed
    }
}

/// Reads `bytes` as a Lottie animation.
pub fn parse(bytes: &[u8]) -> Result<Composition, LoadError> {
    let mut root: Value =
        serde_json::from_slice(bytes).map_err(|e| LoadError::Json(e.to_string()))?;
    let mut warnings = Vec::new();
    crate::expr::settle(&mut root, &mut warnings);
    let root = root.as_object().ok_or(LoadError::NotAnimation("object"))?;
    let num = |k: &'static str| {
        root.get(k)
            .and_then(Value::as_f64)
            .ok_or(LoadError::NotAnimation(k))
    };
    let (width, height) = (num("w")?, num("h")?);
    let (frame_rate, in_point, out_point) = (num("fr")?, num("ip")?, num("op")?);
    let layers_json = root
        .get("layers")
        .and_then(Value::as_array)
        .ok_or(LoadError::NotAnimation("layers"))?;
    let layers = layers_of(layers_json, &mut warnings);
    let mut assets = HashMap::new();
    let mut images = HashMap::new();
    for asset in root
        .get("assets")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        let (Some(id), Some(layers)) = (
            asset.get("id").and_then(Value::as_str),
            asset.get("layers").and_then(Value::as_array),
        ) else {
            if let (Some(id), Some(picture)) = (
                asset.get("id").and_then(Value::as_str),
                asset.as_object().and_then(|a| picture(a, &mut warnings)),
            ) {
                images.insert(id.to_owned(), Arc::new(picture));
            }
            continue;
        };
        assets.insert(id.to_owned(), layers_of(layers, &mut warnings));
    }
    let markers = root
        .get("markers")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|m| {
            Some(Marker {
                name: m.get("cm")?.as_str()?.to_owned(),
                frame: m.get("tm")?.as_f64()?,
            })
        })
        .collect();
    Ok(Composition {
        width,
        height,
        frame_rate,
        in_point,
        out_point,
        layers,
        assets,
        images,
        markers,
        warnings,
        text: crate::glyphs::read(root),
    })
}

/// An image asset: a `data:` URL in `p` is the picture's bytes, kept
/// encoded; any other `p` is a file in the folder `u` names, which must be
/// at or below the animation's own ([`crate::asset`]). One that is neither
/// is not drawn, and says why.
fn picture(o: &Map<String, Value>, warnings: &mut Vec<String>) -> Option<Picture> {
    let path = o.get("p")?.as_str()?;
    // The test `data_url_bytes` makes, so a `DATA:` URL is carried and read.
    let source = if ljos::item::is_data_url(path) {
        match ljos::item::data_url_bytes(path) {
            Ok(bytes) => PictureSource::Carried(Arc::from(bytes)),
            Err(e) => {
                warnings.push(format!("an image asset is not drawn: {e}"));
                return None;
            }
        }
    } else {
        let folder = o.get("u").and_then(Value::as_str).unwrap_or_default();
        match crate::asset::contained(folder, path) {
            Ok(name) => PictureSource::Beside(name),
            Err(e) => {
                warnings.push(format!("an image asset is not drawn: {e}"));
                return None;
            }
        }
    };
    Some(Picture {
        width: f(o, "w", 0.0),
        height: f(o, "h", 0.0),
        image: OnceLock::new(),
        source,
    })
}

fn layers_of(list: &[Value], warnings: &mut Vec<String>) -> Arc<[Layer]> {
    list.iter()
        .filter_map(Value::as_object)
        .map(|l| layer(l, warnings))
        .collect()
}

fn f(o: &Map<String, Value>, k: &str, or: f64) -> f64 {
    o.get(k).and_then(Value::as_f64).unwrap_or(or)
}

fn flag(o: &Map<String, Value>, k: &str) -> bool {
    match o.get(k) {
        Some(Value::Bool(b)) => *b,
        Some(v) => v.as_f64().is_some_and(|n| n != 0.0),
        None => false,
    }
}

pub(crate) fn layer(o: &Map<String, Value>, warnings: &mut Vec<String>) -> Layer {
    let ty = o.get("ty").and_then(Value::as_i64).unwrap_or(-1);
    let kind = match ty {
        4 => LayerKind::Shapes(shapes(o.get("shapes"), warnings)),
        0 => LayerKind::Precomp {
            id: o
                .get("refId")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned(),
            remap: o.get("tm").map(prop),
            width: f(o, "w", 0.0),
            height: f(o, "h", 0.0),
        },
        1 => LayerKind::Solid {
            color: o
                .get("sc")
                .and_then(Value::as_str)
                .and_then(hex_color)
                .unwrap_or([0.0, 0.0, 0.0, 1.0]),
            width: f(o, "sw", 0.0),
            height: f(o, "sh", 0.0),
        },
        3 => LayerKind::Empty,
        2 => LayerKind::Image {
            id: o
                .get("refId")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned(),
        },
        5 => match o.get("t").and_then(Value::as_object) {
            Some(t) => LayerKind::Text(Box::new(crate::text::layer(t, o))),
            None => LayerKind::Empty,
        },
        _ => LayerKind::Empty,
    };
    let matte = match o.get("tt").and_then(Value::as_i64) {
        Some(1) => Some(MatteMode::Alpha),
        Some(2) => Some(MatteMode::AlphaInverted),
        Some(3) => Some(MatteMode::Luma),
        Some(4) => Some(MatteMode::LumaInverted),
        _ => None,
    }
    .map(|mode| Matte {
        mode,
        source: o.get("tp").and_then(Value::as_i64),
    });
    let masks = o
        .get("masksProperties")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_object)
        .map(mask)
        .collect();
    Layer {
        kind,
        index: o.get("ind").and_then(Value::as_i64),
        parent: o.get("parent").and_then(Value::as_i64),
        in_point: f(o, "ip", 0.0),
        out_point: f(o, "op", f64::INFINITY),
        start_time: f(o, "st", 0.0),
        stretch: f(o, "sr", 1.0).max(1e-6),
        transform: o
            .get("ks")
            .and_then(Value::as_object)
            .map(transform)
            .unwrap_or_default(),
        auto_orient: flag(o, "ao"),
        hidden: flag(o, "hd"),
        matte_source: flag(o, "td"),
        matte,
        masks,
        effects: effects(o.get("ef"), warnings),
        blend: blend_mode(o, warnings),
    }
}

/// The blend mode `o` names (`bm`). The format numbers them as W3C
/// Compositing and Blending Level 1 lists them, which is the order of
/// [`BlendMode`]'s numbers, then 16 for add (`plus-lighter`) and 17 for
/// hard mix, which no standard defines and which is drawn as normal.
pub(crate) fn blend_mode(o: &Map<String, Value>, warnings: &mut Vec<String>) -> BlendMode {
    let Some(n) = o.get("bm").and_then(Value::as_u64) else {
        return BlendMode::Normal;
    };
    match usize::try_from(n).ok().and_then(|n| BlendMode::ALL.get(n)) {
        Some(mode) => *mode,
        None => {
            warnings.push(format!("blend mode {n} is drawn as normal"));
            BlendMode::Normal
        }
    }
}

fn mask(o: &Map<String, Value>) -> Mask {
    let mode = match o.get("mode").and_then(Value::as_str) {
        Some("n") => MaskMode::None,
        Some("s") => MaskMode::Subtract,
        Some("i") => MaskMode::Intersect,
        Some("l") => MaskMode::Lighten,
        Some("d") => MaskMode::Darken,
        Some("f") => MaskMode::Difference,
        // Add is After Effects' default, and what a mask without a mode
        // does in every player.
        _ => MaskMode::Add,
    };
    Mask {
        mode,
        inverted: o.get("inv").is_some_and(flag_value),
        path: o
            .get("pt")
            .map(|v| bez_prop(v, owner_closed(o, "pt")))
            .unwrap_or_default(),
        opacity: o.get("o").map(prop).unwrap_or(Anim::Static(vec![100.0])),
        expansion: o.get("x").map(prop).unwrap_or_default(),
    }
}

fn effects(list: Option<&Value>, warnings: &mut Vec<String>) -> Vec<Effect> {
    let Some(list) = list.and_then(Value::as_array) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for o in list.iter().filter_map(Value::as_object) {
        let ty = o.get("ty").and_then(Value::as_i64).unwrap_or(-1);
        let mn = o.get("mn").and_then(Value::as_str);
        // `en` is left out by some exporters: an effect is on unless it
        // says it is off.
        let enabled = o.get("en").is_none_or(|_| flag(o, "en"));
        let Some(kind) = EffectKind::of(ty, mn) else {
            // Expression controls (type 5, "ADBE Slider Control" and the
            // like) hold values for expressions and draw nothing
            // themselves.
            let control = ty == 5 && mn.is_none_or(|mn| mn.ends_with(" Control"));
            if enabled && !control {
                let name = mn
                    .or_else(|| o.get("nm").and_then(Value::as_str))
                    .unwrap_or("?");
                warnings.push(format!("effect {ty} ({name}) is not drawn"));
            }
            continue;
        };
        let controls = o
            .get("ef")
            .and_then(Value::as_array)
            .map(|c| {
                c.iter()
                    .map(|c| c.get("v").map(prop).unwrap_or_default())
                    .collect()
            })
            .unwrap_or_default();
        out.push(Effect {
            kind,
            enabled,
            controls,
        });
    }
    out
}

fn hex_color(s: &str) -> Option<[f64; 4]> {
    let s = s.strip_prefix('#')?;
    let v = u32::from_str_radix(s.get(..6)?, 16).ok()?;
    let c = |shift: u32| f64::from((v >> shift) & 0xff) / 255.0;
    Some([c(16), c(8), c(0), 1.0])
}

fn transform(o: &Map<String, Value>) -> Transform {
    let get = |k: &str, or: &[f64]| o.get(k).map(prop).unwrap_or(Anim::Static(or.to_vec()));
    let position = match o.get("p").and_then(Value::as_object) {
        Some(p) if flag(p, "s") => Position::Split(
            p.get("x").map(prop).unwrap_or_default(),
            p.get("y").map(prop).unwrap_or_default(),
        ),
        _ => Position::Joined(get("p", &[0.0, 0.0])),
    };
    Transform {
        anchor: get("a", &[0.0, 0.0]),
        position,
        scale: get("s", &[100.0, 100.0]),
        // A 3D layer turns about z with `rz`.
        rotation: o
            .get("r")
            .or_else(|| o.get("rz"))
            .map(prop)
            .unwrap_or(Anim::Static(vec![0.0])),
        rotation_x: get("rx", &[0.0]),
        rotation_y: get("ry", &[0.0]),
        orientation: get("or", &[0.0, 0.0, 0.0]),
        opacity: get("o", &[100.0]),
        skew: get("sk", &[0.0]),
        skew_axis: get("sa", &[0.0]),
    }
}

pub(crate) fn shapes(list: Option<&Value>, warnings: &mut Vec<String>) -> Vec<Shape> {
    list.and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_object)
        .filter(|s| !flag(s, "hd"))
        .map(|s| {
            let shape = shape(s, warnings);
            // 3 is the only direction that reverses: 1 is the usual one,
            // and the 2 After Effects writes for its default (outside the
            // format's schema) draws as 1 in its pictures.
            let reversed = s.get("d").and_then(Value::as_u64) == Some(3);
            if reversed && shape.is_geometry() {
                Shape::Reversed(Box::new(shape))
            } else {
                shape
            }
        })
        .collect()
}

fn shape(o: &Map<String, Value>, warnings: &mut Vec<String>) -> Shape {
    let get = |k: &str| o.get(k).map(prop).unwrap_or_default();
    let int = |k: &str, or: u8| {
        o.get(k)
            .and_then(Value::as_u64)
            .and_then(|v| u8::try_from(v).ok())
            .unwrap_or(or)
    };
    match o.get("ty").and_then(Value::as_str).unwrap_or_default() {
        "gr" => Shape::Group(shapes(o.get("it"), warnings)),
        "rc" => Shape::Rect {
            position: get("p"),
            size: get("s"),
            roundness: get("r"),
        },
        "el" => Shape::Ellipse {
            position: get("p"),
            size: get("s"),
        },
        "sh" => Shape::Path(
            o.get("ks")
                .map(|v| bez_prop(v, owner_closed(o, "ks")))
                .unwrap_or_default(),
        ),
        "sr" => Shape::Star {
            star: int("sy", 1) == 1,
            points: get("pt"),
            position: get("p"),
            rotation: get("r"),
            outer: get("or"),
            inner: get("ir"),
            outer_roundness: get("os"),
            inner_roundness: get("is"),
        },
        "fl" => Shape::Fill {
            paint: Paint::Color(get("c")),
            opacity: o.get("o").map(prop).unwrap_or(Anim::Static(vec![100.0])),
            even_odd: int("r", 1) == 2,
            blend: blend_mode(o, warnings),
        },
        "gf" => Shape::Fill {
            paint: Paint::Gradient(gradient(o)),
            opacity: o.get("o").map(prop).unwrap_or(Anim::Static(vec![100.0])),
            even_odd: int("r", 1) == 2,
            blend: blend_mode(o, warnings),
        },
        "st" | "gs" => Shape::Stroke {
            paint: if o.get("ty").and_then(Value::as_str) == Some("gs") {
                Paint::Gradient(gradient(o))
            } else {
                Paint::Color(get("c"))
            },
            opacity: o.get("o").map(prop).unwrap_or(Anim::Static(vec![100.0])),
            style: StrokeStyle {
                width: get("w"),
                cap: int("lc", 2),
                join: int("lj", 2),
                miter: f(o, "ml", 4.0),
                dashes: o
                    .get("d")
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                    .filter_map(|d| {
                        let kind = match d.get("n")?.as_str()? {
                            "d" => DashKind::Dash,
                            "g" => DashKind::Gap,
                            "o" => DashKind::Offset,
                            _ => return None,
                        };
                        Some((kind, prop(d.get("v")?)))
                    })
                    .collect(),
            },
            blend: blend_mode(o, warnings),
        },
        "tr" => Shape::Transform(transform(o)),
        "tm" => Shape::Trim {
            start: get("s"),
            end: o.get("e").map(prop).unwrap_or(Anim::Static(vec![100.0])),
            offset: get("o"),
            sequential: int("m", 1) == 2,
        },
        "op" => Shape::Modifier(Modifier::Offset {
            amount: get("a"),
            join: int("lj", 1),
            miter: o.get("ml").map(prop).unwrap_or(Anim::Static(vec![4.0])),
        }),
        "pb" => Shape::Modifier(Modifier::PuckerBloat(get("a"))),
        "zz" => Shape::Modifier(Modifier::ZigZag {
            size: get("s"),
            ridges: get("r"),
            kind: o.get("pt").map(prop).unwrap_or(Anim::Static(vec![1.0])),
        }),
        "rd" => Shape::Modifier(Modifier::RoundCorners(get("r"))),
        "mm" => Shape::Modifier(Modifier::Merge(int("mm", 1))),
        "rp" => {
            let tr = o.get("tr").and_then(Value::as_object);
            let tr_get = |k: &str, or: f64| {
                tr.and_then(|t| t.get(k))
                    .map(prop)
                    .unwrap_or(Anim::Static(vec![or]))
            };
            Shape::Repeater(Repeater {
                copies: get("c"),
                offset: get("o"),
                above: int("m", 1) != 2,
                transform: transform(tr.unwrap_or(&Map::new())),
                start_opacity: tr_get("so", 100.0),
                end_opacity: tr_get("eo", 100.0),
            })
        }
        "tw" => {
            // No spec or reference picture says how a twist bends the
            // outline, so the shapes are drawn as they are.
            warnings
                .push("a twist (tw) is not drawn: the shapes before it keep their outline".into());
            Shape::Other
        }
        other => {
            warnings.push(format!("shapes of type {other:?} are not drawn"));
            Shape::Other
        }
    }
}

fn gradient(o: &Map<String, Value>) -> Gradient {
    let get = |k: &str| o.get(k).map(prop).unwrap_or_default();
    let g = o.get("g").and_then(Value::as_object);
    Gradient {
        radial: o.get("t").and_then(Value::as_i64) == Some(2),
        start: get("s"),
        end: get("e"),
        highlight: get("h"),
        angle: get("a"),
        count: g
            .and_then(|g| g.get("p"))
            .and_then(Value::as_u64)
            .map_or(0, |n| n as usize),
        colors: g.and_then(|g| g.get("k")).map(prop).unwrap_or_default(),
    }
}

/// Numbers as a list: a number is one component.
fn numbers(v: &Value) -> Option<Vec<f64>> {
    match v {
        Value::Number(n) => Some(vec![n.as_f64()?]),
        Value::Array(a) => a.iter().map(Value::as_f64).collect(),
        _ => None,
    }
}

fn ease(v: Option<&Value>) -> Ease {
    let Some(o) = v.and_then(Value::as_object) else {
        return Ease::default();
    };
    Ease {
        x: o.get("x").and_then(numbers).unwrap_or_default(),
        y: o.get("y").and_then(numbers).unwrap_or_default(),
    }
}

fn pair(v: Option<&Value>) -> Option<[f64; 2]> {
    let n = numbers(v?)?;
    Some([*n.first()?, *n.get(1)?])
}

/// Whether `k` is a keyframe list rather than a value.
fn keyframes(o: &Map<String, Value>) -> Option<&Vec<Value>> {
    let k = o.get("k")?.as_array()?;
    let keyed = match o.get("a") {
        Some(a) => flag_value(a),
        None => k.first().is_some_and(|f| f.get("t").is_some()),
    };
    keyed.then_some(k).filter(|k| !k.is_empty())
}

pub(crate) fn flag_value(v: &Value) -> bool {
    match v {
        Value::Bool(b) => *b,
        v => v.as_f64().is_some_and(|n| n != 0.0),
    }
}

/// A keyed or static property, its values read by `value`.
fn anim<T: Blend>(v: &Value, value: impl Fn(&Value) -> Option<T>, or: T) -> Anim<T> {
    let Some(o) = v.as_object() else {
        return Anim::Static(value(v).unwrap_or(or));
    };
    let Some(list) = keyframes(o) else {
        return Anim::Static(o.get("k").and_then(&value).unwrap_or(or));
    };
    let mut keys: Vec<Key<T>> = Vec::with_capacity(list.len());
    for k in list {
        let t = k.get("t").and_then(Value::as_f64).unwrap_or(0.0);
        let start = k.get("s").and_then(&value);
        let end = k.get("e").and_then(&value);
        // A key without a value starts where the one before it ended.
        let Some(start) = start.or_else(|| {
            keys.last()
                .map(|p| p.end.clone().unwrap_or_else(|| p.start.clone()))
        }) else {
            continue;
        };
        keys.push(Key {
            t,
            start,
            end,
            hold: k.get("h").is_some_and(flag_value),
            out_ease: ease(k.get("o")),
            in_ease: ease(k.get("i")),
            spatial: pair(k.get("to")).zip(pair(k.get("ti"))),
        });
    }
    if keys.is_empty() {
        return Anim::Static(or);
    }
    Anim::Keyed(keys)
}

/// A number property.
pub fn prop(v: &Value) -> Prop {
    anim(v, numbers, Vec::new())
}

/// Whether the outline `owner` holds under `key` is closed, as `owner`
/// says it: files before bodymovin 4.4.18 write it on a mask's `cl` or a
/// path shape's `closed`, not on the outline's own `c`. Anything else
/// says nothing (a shape's `cl` is a CSS class).
pub(crate) fn owner_closed(owner: &Map<String, Value>, key: &str) -> Option<bool> {
    let flag = match (key, owner.get("ty")) {
        ("pt", None) => "cl",
        ("ks", Some(ty)) if ty == "sh" => "closed",
        _ => return None,
    };
    owner.get(flag).map(flag_value)
}

/// An outline property. `closed` is what its owner (a mask's `cl`, a path
/// shape's `closed`) says, for an outline that does not say it itself:
/// files written before bodymovin 4.4.18 keep it there.
pub(crate) fn bez_prop(v: &Value, closed: Option<bool>) -> Anim<Bez> {
    // A keyframe's value is the outline wrapped in an array of one.
    anim(
        v,
        |v| bez(v.as_array().and_then(|a| a.first()).unwrap_or(v), closed),
        Bez::default(),
    )
}

fn bez(v: &Value, closed: Option<bool>) -> Option<Bez> {
    let o = v.as_object()?;
    let points = |k: &str| -> Vec<[f64; 2]> {
        o.get(k)
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .map(|p| pair(Some(p)).unwrap_or([0.0, 0.0]))
            .collect()
    };
    Some(Bez {
        closed: o.get("c").map(flag_value).or(closed).unwrap_or(false),
        vertices: points("v"),
        in_tangents: points("i"),
        out_tangents: points("o"),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reading_a_file_decodes_no_picture_it_carries() {
        // A picture of any size the file carries is kept as its encoded
        // bytes: whoever reads the file, on whichever thread, decodes none.
        let png = "iVBORw0KGgoAAAANSUhEUgAAAAIAAAACCAYAAABytg0kAAAAEElEQVR42mNgYPj/H4KhDAA/0gf5XBPgQgAAAABJRU5ErkJggg==";
        let json = format!(
            r#"{{"fr":10,"ip":0,"op":10,"w":100,"h":100,
            "assets":[{{"id":"pic","w":40,"h":40,"e":1,"u":"","p":"data:image/png;base64,{png}"}}],
            "layers":[{{"ty":2,"refId":"pic","ip":0,"op":10,"st":0,"ks":{{}}}}]}}"#
        );
        let c = parse(json.as_bytes()).unwrap();
        let picture = &c.images["pic"];
        assert!(picture.image.get().is_none());
        let PictureSource::Carried(bytes) = &picture.source else {
            panic!("{:?}", picture.source)
        };
        assert!(bytes.starts_with(b"\x89PNG"), "{:?}", &bytes[..8]);
        // Decoded where the caller says, it is there.
        assert!(c.decode_carried().is_empty());
        assert_eq!(
            picture.image.get().map(|i| (i.width(), i.height())),
            Some((2, 2))
        );
    }

    #[test]
    fn a_data_url_in_capitals_is_carried_and_read() {
        let png = "iVBORw0KGgoAAAANSUhEUgAAAAIAAAACCAYAAABytg0kAAAAEElEQVR42mNgYPj/H4KhDAA/0gf5XBPgQgAAAABJRU5ErkJggg==";
        let json = format!(
            r#"{{"fr":10,"ip":0,"op":10,"w":100,"h":100,
            "assets":[{{"id":"pic","w":40,"h":40,"e":1,"u":"","p":"DATA:image/png;base64,{png}"}}],
            "layers":[{{"ty":2,"refId":"pic","ip":0,"op":10,"st":0,"ks":{{}}}}]}}"#
        );
        let c = parse(json.as_bytes()).unwrap();
        assert!(c.warnings.is_empty(), "{:?}", c.warnings);
        let PictureSource::Carried(bytes) = &c.images["pic"].source else {
            panic!("{:?}", c.images["pic"].source)
        };
        assert!(bytes.starts_with(b"\x89PNG"));
    }

    #[test]
    fn a_picture_named_outside_the_file_s_folder_is_not_kept_and_warns() {
        let json = br#"{"fr":10,"ip":0,"op":10,"w":100,"h":100,
            "assets":[{"id":"out","w":40,"h":40,"u":"../","p":"secret.png"},
                      {"id":"in","w":40,"h":40,"u":"images/","p":"a.png"}],
            "layers":[]}"#;
        let c = parse(json).unwrap();
        assert!(!c.images.contains_key("out"));
        assert_eq!(
            c.images["in"].source,
            PictureSource::Beside("images/a.png".to_owned())
        );
        assert_eq!(
            c.warnings,
            ["an image asset is not drawn: \"../secret.png\" is outside the animation's folder"]
        );
    }

    #[test]
    fn not_json_is_a_parse_error() {
        let err = parse(br#"{"v":"5.7.0","fr":10,"#).unwrap_err();
        assert!(matches!(err, LoadError::Json(_)));
        assert!(err.to_string().starts_with("JSON parse error"));
    }

    #[test]
    fn json_that_is_no_animation_is_refused() {
        assert!(matches!(parse(b"{}"), Err(LoadError::NotAnimation(_))));
        assert!(matches!(parse(b"[1, 2]"), Err(LoadError::NotAnimation(_))));
    }

    #[test]
    fn an_animation_without_layers_is_still_one() {
        let c = parse(br#"{"fr":30,"ip":0,"op":60,"w":10,"h":20,"layers":[]}"#).unwrap();
        assert_eq!((c.width, c.height, c.frame_rate), (10.0, 20.0, 30.0));
        assert!(c.layers.is_empty());
    }

    #[test]
    fn values_are_read_in_every_shape_the_format_allows() {
        let num = prop(&serde_json::json!({"a": 0, "k": 5}));
        assert_eq!(num, Anim::Static(vec![5.0]));
        let bare = prop(&serde_json::json!([1, 2]));
        assert_eq!(bare, Anim::Static(vec![1.0, 2.0]));
        let keyed = prop(&serde_json::json!({"k": [{"t": 0, "s": [0]}, {"t": 10, "s": [10]}]}));
        assert_eq!(keyed.num(5.0, 0, -1.0), 5.0);
        let old = prop(&serde_json::json!({"a": 1, "k": [{"t": 0, "s": [0], "e": [4]}, {"t": 4}]}));
        assert_eq!(old.num(2.0, 0, -1.0), 2.0);
        assert_eq!(old.num(9.0, 0, -1.0), 4.0);
    }

    /// After Effects writes expression controls and the effects a player
    /// need not know as type 5: a control holds values and draws nothing,
    /// so it is passed over quietly; a known match name is drawn; any
    /// other type 5 is an effect not drawn, and says so.
    #[test]
    fn type_5_effects_are_controls_known_effects_or_a_warning() {
        let list = serde_json::json!([
            {"ty": 5, "nm": "Size", "mn": "ADBE Slider Control", "en": 1, "ef": []},
            {"ty": 5, "nm": "Unnamed", "en": 1, "ef": []},
            {"ty": 5, "nm": "Invert", "mn": "ADBE Invert", "en": 1, "ef": []},
            {"ty": 5, "nm": "Glow", "mn": "ADBE Glo2", "en": 1, "ef": []},
            {"ty": 5, "nm": "Off", "mn": "ADBE Glo2", "en": 0, "ef": []},
        ]);
        let mut warnings = Vec::new();
        let drawn = effects(Some(&list), &mut warnings);
        assert_eq!(warnings, ["effect 5 (ADBE Glo2) is not drawn"]);
        let kinds: Vec<_> = drawn.iter().map(|e| e.kind).collect();
        assert_eq!(kinds, [EffectKind::Invert]);
    }

    #[test]
    fn markers_and_assets_are_kept() {
        let c = parse(
            br#"{"fr":10,"ip":0,"op":20,"w":100,"h":100,
                "markers":[{"tm":5,"cm":"middle","dr":0}],
                "assets":[{"id":"inner","layers":[]}],"layers":[]}"#,
        )
        .unwrap();
        assert_eq!(c.markers[0].name, "middle");
        assert!(c.assets.contains_key("inner"));
    }
}
