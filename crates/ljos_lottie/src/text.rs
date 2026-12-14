//! Text layers (`ty` 5): what the file says of them, read.
//!
//! A text layer holds documents (the text, its font, size, colours and
//! box) that take turns at their keyframes, animators that move, turn,
//! scale and colour a range of its characters, and perhaps a path the
//! characters ride along. Every character is drawn as a glyph outline: one
//! the file carries in `chars`, or one read from a font ([`crate::glyphs`])
//! into the same table, so both are laid out and animated by the same code
//! ([`crate::layout`]).

use serde_json::{Map, Value};

use crate::anim::Anim;
use crate::model::{Bez, Prop, bez_prop, owner_closed, prop};

/// A text layer's contents.
#[derive(Debug, Default)]
pub struct TextLayer {
    /// The documents and the frame each starts at, in order. A document
    /// holds until the next: text is never blended.
    pub documents: Vec<(f64, Document)>,
    pub animators: Vec<Animator>,
    /// The path the characters follow, if any.
    pub path: Option<TextPath>,
    /// Where a character turns and scales about (`m.a`), as a share of
    /// its group's size.
    pub alignment: Prop,
    /// What a character's anchor is taken from (`m.g`): 1 characters,
    /// 2 words, 3 lines, 4 all.
    pub grouping: u8,
}

impl TextLayer {
    /// The document shown at frame `t`.
    pub fn document(&self, t: f64) -> Option<&Document> {
        let i = self.documents.partition_point(|(at, _)| *at <= t);
        self.documents.get(i.saturating_sub(1)).map(|(_, d)| d)
    }
}

/// One text document (`t.d.k[].s`).
#[derive(Clone, Debug, PartialEq)]
pub struct Document {
    pub text: String,
    /// The font's `fName` in `fonts.list`.
    pub font: String,
    pub size: f64,
    /// 0 left, 1 right, 2 centre, 3 to 5 justified with the last line
    /// left, right or centred, 6 justified throughout.
    pub justify: u8,
    /// Extra space after each character, in thousandths of an em.
    pub tracking: f64,
    pub line_height: f64,
    /// How far up the baseline moves.
    pub baseline_shift: f64,
    pub fill: Option<[f64; 4]>,
    pub stroke: Option<[f64; 4]>,
    pub stroke_width: f64,
    /// The stroke is drawn over the fill rather than under it.
    pub stroke_over_fill: bool,
    /// How the stroke turns a corner: 1 mitred, 2 round, 3 bevelled
    /// (Skottie's `lj`). Round when the file says nothing, as lottie-web
    /// strokes every letter.
    pub line_join: u8,
    /// A paragraph box: its top left and size. Text in a box wraps at
    /// its width.
    pub box_position: Option<[f64; 2]>,
    pub box_size: Option<[f64; 2]>,
    /// 0 as written, 1 all capitals, 2 small capitals.
    pub caps: u8,
}

impl Default for Document {
    fn default() -> Self {
        Self {
            text: String::new(),
            font: String::new(),
            size: 10.0,
            justify: 0,
            tracking: 0.0,
            line_height: 12.0,
            baseline_shift: 0.0,
            fill: None,
            stroke: None,
            stroke_width: 0.0,
            stroke_over_fill: false,
            line_join: 2,
            box_position: None,
            box_size: None,
            caps: 0,
        }
    }
}

/// An animator: properties that apply to the characters its selectors
/// pick, by how much each is picked.
#[derive(Debug, Default)]
pub struct Animator {
    pub selectors: Vec<Selector>,
    pub props: AnimatedProps,
}

/// What an animator changes; `None` for what it leaves alone.
#[derive(Debug, Default)]
pub struct AnimatedProps {
    pub anchor: Option<Prop>,
    pub position: Option<Prop>,
    pub scale: Option<Prop>,
    pub skew: Option<Prop>,
    pub skew_axis: Option<Prop>,
    pub rotation: Option<Prop>,
    /// Turns about x and y, for a 3D layer; drawn flat as a scale by the
    /// cosine.
    pub rotation_x: Option<Prop>,
    pub rotation_y: Option<Prop>,
    pub opacity: Option<Prop>,
    pub fill_opacity: Option<Prop>,
    pub stroke_opacity: Option<Prop>,
    pub fill_color: Option<Prop>,
    pub stroke_color: Option<Prop>,
    pub fill_hue: Option<Prop>,
    pub fill_saturation: Option<Prop>,
    pub fill_brightness: Option<Prop>,
    pub stroke_width: Option<Prop>,
    pub tracking: Option<Prop>,
}

/// Which characters an animator applies to, and how much: a range
/// selector (`t` 0).
#[derive(Debug)]
pub struct Selector {
    pub start: Prop,
    pub end: Prop,
    pub offset: Prop,
    /// 1: start, end and offset in percent; 2: in characters (or words,
    /// lines).
    pub units: u8,
    /// 1 characters, 2 characters but not spaces, 3 words, 4 lines.
    pub based_on: u8,
    /// 1 square, 2 ramp up, 3 ramp down, 4 triangle, 5 round, 6 smooth.
    pub shape: u8,
    /// How much, in percent.
    pub amount: Prop,
    pub ease_high: Prop,
    pub ease_low: Prop,
    pub smoothness: Prop,
    /// How it joins the selectors before it: 1 add, 2 subtract,
    /// 3 intersect, 4 min, 5 max, 6 difference.
    pub mode: u8,
    pub randomize: bool,
}

/// Text on a path (`t.p`): the characters follow one of the layer's
/// masks.
#[derive(Debug)]
pub struct TextPath {
    /// The outline of the mask it names in the layer's `masksProperties`.
    pub shape: Anim<Bez>,
    pub first_margin: Prop,
    pub last_margin: Prop,
    pub reversed: Prop,
    /// Spread the text from the first margin to the last.
    pub force_alignment: Prop,
    /// Turn each character with the path.
    pub perpendicular: Prop,
}

fn int(o: &Map<String, Value>, k: &str, or: u8) -> u8 {
    o.get(k)
        .and_then(Value::as_f64)
        .filter(|v| v.is_finite() && *v >= 0.0 && *v <= 255.0)
        .map_or(or, |v| v as u8)
}

fn num(o: &Map<String, Value>, k: &str, or: f64) -> f64 {
    o.get(k).and_then(Value::as_f64).unwrap_or(or)
}

fn static_prop(v: f64) -> Prop {
    Anim::Static(vec![v])
}

/// What a colour's numbers are out of: 1, or 255 in some exporters'
/// files, which any of its components (alpha too) above 1 gives away.
/// Every component is divided by it.
pub(crate) fn colour_scale(c: &[f64]) -> f64 {
    if c.iter().take(4).any(|x| *x > 1.0) {
        255.0
    } else {
        1.0
    }
}

/// A colour given as three or four numbers, 0 to 1 (or 0 to 255 in some
/// exporters' files).
fn colour(v: Option<&Value>) -> Option<[f64; 4]> {
    let a = v?.as_array()?;
    let c: Vec<f64> = a.iter().filter_map(Value::as_f64).collect();
    if c.len() < 3 {
        return None;
    }
    let scale = colour_scale(&c);
    Some([
        c[0] / scale,
        c[1] / scale,
        c[2] / scale,
        (c.get(3).copied().unwrap_or(scale) / scale).min(1.0),
    ])
}

fn pair(v: Option<&Value>) -> Option<[f64; 2]> {
    let a = v?.as_array()?;
    Some([a.first()?.as_f64()?, a.get(1)?.as_f64()?])
}

/// Reads a text document (`t.d.k[].s`).
pub fn document(o: &Map<String, Value>) -> Document {
    let size = num(o, "s", 10.0);
    let text = o
        .get("t")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned();
    Document {
        text,
        font: o
            .get("f")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned(),
        size,
        justify: int(o, "j", 0),
        tracking: num(o, "tr", 0.0),
        line_height: num(o, "lh", size * 1.2),
        baseline_shift: num(o, "ls", 0.0),
        fill: colour(o.get("fc")),
        stroke: colour(o.get("sc")),
        stroke_width: num(o, "sw", 0.0),
        stroke_over_fill: o.get("of").is_some_and(|v| match v {
            Value::Bool(b) => *b,
            v => v.as_f64().is_some_and(|n| n != 0.0),
        }),
        line_join: int(o, "lj", 2),
        box_position: pair(o.get("ps")),
        box_size: pair(o.get("sz")).filter(|s| s[0] > 0.0 || s[1] > 0.0),
        caps: int(o, "ca", 0),
    }
}

/// Reads a text layer's `t`; `layer` is the whole layer, whose masks a
/// path names.
pub fn layer(t: &Map<String, Value>, layer: &Map<String, Value>) -> TextLayer {
    let mut documents = Vec::new();
    if let Some(d) = t.get("d").and_then(Value::as_object) {
        match d.get("k") {
            Some(Value::Array(keys)) => {
                for k in keys.iter().filter_map(Value::as_object) {
                    let Some(s) = k.get("s").and_then(Value::as_object) else {
                        continue;
                    };
                    documents.push((num(k, "t", 0.0), document(s)));
                }
            }
            // A single document, not keyed.
            Some(Value::Object(s)) => documents.push((0.0, document(s))),
            _ => {}
        }
    }
    documents.sort_by(|a, b| a.0.total_cmp(&b.0));
    let animators = t
        .get("a")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_object)
        .map(animator)
        .collect();
    let more = t.get("m").and_then(Value::as_object);
    TextLayer {
        documents,
        animators,
        path: t
            .get("p")
            .and_then(Value::as_object)
            .and_then(|p| text_path(p, layer)),
        alignment: more
            .and_then(|m| m.get("a"))
            .map(prop)
            .unwrap_or_else(|| Anim::Static(vec![0.0, 0.0])),
        grouping: more.map_or(1, |m| int(m, "g", 1)),
    }
}

fn animator(o: &Map<String, Value>) -> Animator {
    let selectors = match o.get("s") {
        Some(Value::Array(list)) => list
            .iter()
            .filter_map(Value::as_object)
            .filter_map(selector)
            .collect(),
        Some(Value::Object(s)) => selector(s).into_iter().collect(),
        _ => Vec::new(),
    };
    let a = o.get("a").and_then(Value::as_object);
    let get = |k: &str| a.and_then(|a| a.get(k)).map(prop);
    Animator {
        selectors,
        props: AnimatedProps {
            anchor: get("a"),
            position: get("p"),
            scale: get("s"),
            skew: get("sk"),
            skew_axis: get("sa"),
            rotation: get("r").or_else(|| get("rz")),
            rotation_x: get("rx"),
            rotation_y: get("ry"),
            opacity: get("o"),
            fill_opacity: get("fo"),
            stroke_opacity: get("so"),
            fill_color: get("fc"),
            stroke_color: get("sc"),
            fill_hue: get("fh"),
            fill_saturation: get("fs"),
            fill_brightness: get("fb"),
            stroke_width: get("sw"),
            tracking: get("t"),
        },
    }
}

fn selector(o: &Map<String, Value>) -> Option<Selector> {
    // Only range selectors (`t` 0) are read; an expression selector
    // (`t` 1) picks nothing.
    if o.get("t").and_then(Value::as_f64).unwrap_or(0.0) != 0.0 {
        return None;
    }
    let get = |k: &str, or: f64| o.get(k).map(prop).unwrap_or_else(|| static_prop(or));
    Some(Selector {
        start: get("s", 0.0),
        end: get("e", 100.0),
        offset: get("o", 0.0),
        units: int(o, "r", 1),
        based_on: int(o, "b", 1),
        shape: int(o, "sh", 1),
        amount: get("a", 100.0),
        ease_high: get("xe", 0.0),
        ease_low: get("ne", 0.0),
        smoothness: get("sm", 100.0),
        mode: int(o, "m", 1),
        randomize: o.get("rn").and_then(Value::as_f64).unwrap_or(0.0) != 0.0,
    })
}

fn text_path(o: &Map<String, Value>, layer: &Map<String, Value>) -> Option<TextPath> {
    let mask = usize::try_from(o.get("m").and_then(Value::as_u64)?).ok()?;
    let mask = layer
        .get("masksProperties")
        .and_then(Value::as_array)
        .and_then(|masks| masks.get(mask))
        .and_then(Value::as_object)?;
    let shape = mask
        .get("pt")
        .map(|v| bez_prop(v, owner_closed(mask, "pt")))?;
    let get = |k: &str| o.get(k).map(prop).unwrap_or_else(|| static_prop(0.0));
    Some(TextPath {
        shape,
        first_margin: get("f"),
        last_margin: get("l"),
        reversed: get("r"),
        force_alignment: get("a"),
        perpendicular: get("p"),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(json: &str) -> Option<[f64; 4]> {
        colour(Some(&serde_json::from_str::<Value>(json).unwrap()))
    }

    #[test]
    fn a_text_paths_outline_is_closed_as_its_mask_says() {
        let layer: Value = serde_json::from_str(
            r#"{"masksProperties":[{"cl":true,"pt":{"a":0,"k":{"v":[[0,0],[1,0],[1,1]],"i":[[0,0],[0,0],[0,0]],"o":[[0,0],[0,0],[0,0]]}}}]}"#,
        )
        .unwrap();
        let p: Value = serde_json::from_str(r#"{"m":0}"#).unwrap();
        let path = text_path(p.as_object().unwrap(), layer.as_object().unwrap()).unwrap();
        match path.shape {
            Anim::Static(b) => assert!(b.closed, "a mask's cl closes an outline without c"),
            Anim::Keyed(_) => panic!("a static outline"),
        }
    }

    #[test]
    fn a_colour_out_of_255_scales_every_component_alpha_too() {
        let [r, g, b, a] = read("[255,0,0,128]").unwrap();
        assert_eq!((r, g, b), (1.0, 0.0, 0.0));
        assert!((a - 128.0 / 255.0).abs() < 1e-9, "alpha {a}");
        // Only alpha above 1 still says the colour is out of 255.
        let [r, _, _, a] = read("[0,0,0,128]").unwrap();
        assert_eq!(r, 0.0);
        assert!((a - 128.0 / 255.0).abs() < 1e-9, "alpha {a}");
        assert_eq!(read("[255,0,0]"), Some([1.0, 0.0, 0.0, 1.0]));
        assert_eq!(read("[1,0,0,0.5]"), Some([1.0, 0.0, 0.0, 0.5]));
        assert_eq!(read("[1,0.5,0]"), Some([1.0, 0.5, 0.0, 1.0]));
    }
}
