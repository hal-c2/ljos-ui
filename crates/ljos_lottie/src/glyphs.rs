//! The glyphs text layers draw, one table for both kinds of file.
//!
//! A file may carry its glyphs (`chars`): outlines at size 100 and their
//! advances, by family, style and character. One that does not names
//! fonts (`fonts.list`) the player is to find. Both end in the same table:
//! `chars` are read with the file; for a file without them, [`resolve`]
//! measures every character its text layers show from the fonts the text
//! engine finds (the family the file names, else the engine's own), one
//! character at a time and without kerning, as other players lay Lottie
//! text out. Drawing then needs no font and no text engine.
//!
//! A file that carries `chars` is drawn from them alone, as lottie-web
//! draws it and as the specification allows ("a player might only render
//! characters defined in this list"): a character they lack, or one of
//! another family or style, takes no room and draws nothing.

use std::collections::HashMap;
use std::sync::Arc;

use ljos::item::kurbo::{BezPath, Point};
use ljos::item::{GlyphOutlines, LayoutParams, TextEngine, TextStyle};
use serde_json::{Map, Value};

use crate::model::{Composition, Layer, LayerKind};

/// One glyph at size 100: its outline, baseline at y 0 and y down, and
/// how far it moves the next character.
#[derive(Clone, Debug)]
pub struct Glyph {
    pub advance: f64,
    pub path: Arc<BezPath>,
    /// A glyph drawn by a composition of its own (`data.refId`): a
    /// precomp layer, at size 100, in its own colours.
    pub layer: Option<Arc<Layer>>,
}

/// A font of `fonts.list`.
#[derive(Clone, Debug, Default)]
pub struct Font {
    /// What documents name it by (`fName`).
    pub name: String,
    pub family: String,
    pub style: String,
    /// Baseline to the top of the letters at size 100, as the file gives
    /// it, else as the font found says.
    pub ascent: Option<f64>,
    /// Where the font file is (`fPath`): a `data:` URL is read, other
    /// places are not fetched.
    pub source: Option<String>,
}

/// The glyphs of one family and style.
#[derive(Debug, Default)]
pub struct Face {
    pub family: String,
    pub style: String,
    pub glyphs: HashMap<String, Glyph>,
}

/// Every font and glyph a file's text layers use.
#[derive(Debug, Default)]
pub struct Glyphs {
    pub fonts: Vec<Font>,
    pub faces: Vec<Face>,
    /// The file carries its glyphs (`chars`): no font is measured.
    pub carried: bool,
}

impl Glyphs {
    /// The font a document names: by `fName`, else the first, as
    /// lottie-web picks.
    pub fn font(&self, name: &str) -> Option<&Font> {
        self.fonts
            .iter()
            .find(|f| f.name == name)
            .or(self.fonts.first())
    }

    /// The glyphs of `font`'s family and style.
    pub fn face(&self, font: &Font) -> Option<&Face> {
        self.faces
            .iter()
            .find(|f| f.family == font.family && f.style == font.style)
    }

    fn face_mut(&mut self, family: &str, style: &str) -> &mut Face {
        let i = match self
            .faces
            .iter()
            .position(|f| f.family == family && f.style == style)
        {
            Some(i) => i,
            None => {
                self.faces.push(Face {
                    family: family.to_owned(),
                    style: style.to_owned(),
                    glyphs: HashMap::new(),
                });
                self.faces.len() - 1
            }
        };
        &mut self.faces[i]
    }
}

fn text(o: &Map<String, Value>, k: &str) -> String {
    o.get(k)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned()
}

/// Reads `fonts.list` and `chars` of a file's root.
pub fn read(root: &Map<String, Value>) -> Glyphs {
    let mut glyphs = Glyphs::default();
    let list = root
        .get("fonts")
        .and_then(|f| f.get("list"))
        .and_then(Value::as_array);
    for f in list.into_iter().flatten().filter_map(Value::as_object) {
        glyphs.fonts.push(Font {
            name: text(f, "fName"),
            family: text(f, "fFamily"),
            style: text(f, "fStyle"),
            ascent: f.get("ascent").and_then(Value::as_f64),
            source: f
                .get("fPath")
                .and_then(Value::as_str)
                .filter(|p| !p.is_empty())
                .map(str::to_owned),
        });
    }
    let chars = root.get("chars").and_then(Value::as_array);
    glyphs.carried = chars.is_some();
    for c in chars.into_iter().flatten().filter_map(Value::as_object) {
        let Some(ch) = c.get("ch").and_then(Value::as_str) else {
            continue;
        };
        let data = c.get("data").and_then(Value::as_object);
        let shapes = data.and_then(|d| d.get("shapes"));
        let path = crate::render::outline(&crate::model::shapes(shapes, &mut Vec::new()), 0.0);
        // A glyph drawn by a composition of its own (`data.refId`, `t` 1)
        // is that composition as a precomp layer, as lottie-web draws it.
        let layer = data.filter(|d| d.contains_key("refId")).map(|d| {
            let mut d = d.clone();
            d.insert("ty".to_owned(), Value::from(0));
            Arc::new(crate::model::layer(&d, &mut Vec::new()))
        });
        let glyph = Glyph {
            advance: c.get("w").and_then(Value::as_f64).unwrap_or(0.0),
            path: Arc::new(path),
            layer,
        };
        glyphs
            .face_mut(&text(c, "fFamily"), &text(c, "style"))
            .glyphs
            .insert(ch.to_owned(), glyph);
    }
    glyphs
}

/// The weight and slant a style name (`fStyle`) says.
pub fn weight_and_italic(style: &str) -> (f32, bool) {
    let s = style.to_ascii_lowercase().replace([' ', '-', '_'], "");
    let italic = s.contains("italic") || s.contains("oblique");
    // Longest names first: "extrabold" holds "bold".
    let weights: [(&str, f32); 14] = [
        ("hairline", 100.0),
        ("thin", 100.0),
        ("extralight", 200.0),
        ("ultralight", 200.0),
        ("light", 300.0),
        ("medium", 500.0),
        ("semibold", 600.0),
        ("demibold", 600.0),
        ("demi", 600.0),
        ("extrabold", 800.0),
        ("ultrabold", 800.0),
        ("bold", 700.0),
        ("heavy", 900.0),
        ("black", 900.0),
    ];
    let weight = weights
        .iter()
        .find(|(name, _)| s.contains(name))
        .map_or(400.0, |(_, w)| *w);
    (weight, italic)
}

/// The text of every document of the text layers in `layers`, with the
/// font each names.
fn texts<'a>(layers: &'a [Layer], out: &mut Vec<(&'a str, String, u8)>) {
    for layer in layers {
        if let LayerKind::Text(t) = &layer.kind {
            for (_, d) in &t.documents {
                out.push((d.font.as_str(), d.text.clone(), d.caps));
            }
        }
    }
}

/// The characters `text` is drawn as: what [`crate::typeset`] splits it
/// into, and the capitals of each when the document asks for them.
pub fn characters(text: &str, caps: u8) -> Vec<String> {
    let mut out = Vec::new();
    for c in crate::typeset::clusters(text) {
        if caps != 0 {
            out.push(c.to_uppercase());
        }
        out.push(c);
    }
    out
}

/// Measures from fonts every character the text layers of `comp` show
/// that its glyph table lacks. Fonts the file carries in `data:` URLs are
/// registered in a scope of `engine` ([`TextEngine::scoped`]) that lasts
/// only while they are measured: what the composition keeps is outlines,
/// and no other file naming the same family finds this one's fonts.
pub fn resolve(comp: &mut Composition, engine: &mut TextEngine) {
    let mut wanted = Vec::new();
    texts(&comp.layers, &mut wanted);
    for layers in comp.assets.values() {
        texts(layers, &mut wanted);
    }
    if wanted.is_empty() || comp.text.carried {
        return;
    }
    let glyphs = &mut comp.text;
    // A document naming a font the list lacks, in a file with no list:
    // the name is taken as the family.
    if glyphs.fonts.is_empty()
        && let Some((name, _, _)) = wanted.first()
    {
        glyphs.fonts.push(Font {
            name: (*name).to_owned(),
            family: (*name).to_owned(),
            ..Font::default()
        });
    }
    // Families a file's own font files give, by font name.
    let mut families: HashMap<String, String> = HashMap::new();
    let mut scope: Option<TextEngine> = None;
    for font in &glyphs.fonts {
        if let Some(bytes) = font.source.as_deref().and_then(data_url)
            && let Ok(names) = scope
                .get_or_insert_with(|| engine.scoped())
                .register_font(bytes)
            && let Some(first) = names.into_iter().next()
        {
            families.insert(font.name.clone(), first);
        }
    }
    let engine = match &mut scope {
        Some(scope) => scope,
        None => engine,
    };
    let mut outlines = GlyphOutlines::new();
    for (name, text, caps) in wanted {
        let Some(font) = glyphs.font(name).cloned() else {
            continue;
        };
        let (weight, italic) = weight_and_italic(&font.style);
        let style = TextStyle {
            family: Arc::from(
                families
                    .get(&font.name)
                    .map_or(font.family.as_str(), String::as_str),
            ),
            pixel_size: 100.0,
            weight,
            italic,
            ..TextStyle::default()
        };
        if font.ascent.is_none() {
            let ascent = engine.font_metrics(&style).ascent;
            if let Some(f) = glyphs.fonts.iter_mut().find(|f| f.name == font.name) {
                f.ascent = Some(ascent);
            }
        }
        let face = glyphs.face_mut(&font.family, &font.style);
        for ch in characters(&text, caps) {
            if crate::typeset::is_break(&ch) || face.glyphs.contains_key(&ch) {
                continue;
            }
            let glyph = measure(engine, &mut outlines, &style, &ch);
            face.glyphs.insert(ch, glyph);
        }
    }
}

/// [`resolve`] with the fonts Ljós bundles alone: the same glyphs on every
/// machine, whatever fonts it has, for pictures compared pixel by pixel.
pub fn resolve_bundled(comp: &mut Composition) {
    thread_local! {
        static ENGINE: std::cell::RefCell<Option<TextEngine>> =
            const { std::cell::RefCell::new(None) };
    }
    if !has_text(comp) {
        return;
    }
    ENGINE.with_borrow_mut(|engine| resolve(comp, engine.get_or_insert_with(TextEngine::new)));
}

/// Whether any layer of `comp` is a text layer.
pub fn has_text(comp: &Composition) -> bool {
    let text = |layers: &[Layer]| layers.iter().any(|l| matches!(l.kind, LayerKind::Text(_)));
    text(&comp.layers) || comp.assets.values().any(|l| text(l))
}

/// One character's glyph from the font `style` finds, at size 100.
fn measure(
    engine: &mut TextEngine,
    outlines: &mut GlyphOutlines,
    style: &TextStyle,
    ch: &str,
) -> Glyph {
    let layout = engine.layout(ch, style, &LayoutParams::default());
    let mut path = BezPath::new();
    for line in &layout.lines {
        for run in &line.runs {
            let p = outlines.path(&run.glyphs, Point::new(0.0, -line.baseline));
            path.extend(p.iter());
        }
    }
    Glyph {
        advance: layout.advance,
        path: Arc::new(path),
        layer: None,
    }
}

/// The bytes a `data:` URL holds in base64; `None` for any other place.
fn data_url(url: &str) -> Option<Vec<u8>> {
    let rest = url.strip_prefix("data:")?;
    let (meta, data) = rest.split_once(',')?;
    if !meta.ends_with(";base64") {
        return None;
    }
    base64(data)
}

fn base64(s: &str) -> Option<Vec<u8>> {
    let value = |c: u8| -> Option<u32> {
        Some(match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' | b'-' => 62,
            b'/' | b'_' => 63,
            _ => return None,
        } as u32)
    };
    let mut out = Vec::with_capacity(s.len() * 3 / 4);
    let (mut acc, mut bits) = (0u32, 0u32);
    for c in s.bytes() {
        if c == b'=' {
            break;
        }
        if c.is_ascii_whitespace() {
            continue;
        }
        acc = (acc << 6) | value(c)?;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
            acc &= (1 << bits) - 1;
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn style_names_give_weights() {
        assert_eq!(weight_and_italic("Regular"), (400.0, false));
        assert_eq!(weight_and_italic("Bold Italic"), (700.0, true));
        assert_eq!(weight_and_italic("ExtraBold"), (800.0, false));
        assert_eq!(weight_and_italic("Black"), (900.0, false));
        assert_eq!(weight_and_italic("Demi"), (600.0, false));
    }

    #[test]
    fn data_urls_are_decoded() {
        assert_eq!(
            data_url("data:font/ttf;base64,SGVsbG8=").as_deref(),
            Some(&b"Hello"[..])
        );
        assert_eq!(data_url("https://fonts.example/x.ttf"), None);
    }

    fn base64_of(bytes: &[u8]) -> String {
        const A: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        let mut out = String::new();
        for chunk in bytes.chunks(3) {
            let n = chunk
                .iter()
                .enumerate()
                .fold(0u32, |n, (i, b)| n | u32::from(*b) << (16 - 8 * i));
            for k in 0..=chunk.len() {
                out.push(A[(n >> (18 - 6 * k) & 63) as usize] as char);
            }
        }
        out
    }

    /// A file with no glyphs of its own whose one text layer shows U+F8F0
    /// in font family "Ljos Symbols Test", which `embedded` carries as a
    /// `data:` URL. That font has the character at 600 units of 1000.
    fn symbols_file(embedded: bool) -> Composition {
        let path = if embedded {
            let bytes = include_bytes!("../../../features/text/fonts/LjosSymbolsTest-Regular.ttf");
            format!(r#","fPath":"data:font/ttf;base64,{}""#, base64_of(bytes))
        } else {
            String::new()
        };
        let json = format!(
            r#"{{"fr":10,"ip":0,"op":10,"w":100,"h":100,
            "fonts":{{"list":[{{"fName":"S","fFamily":"Ljos Symbols Test",
                "fStyle":"Regular","ascent":75{path}}}]}},
            "layers":[{{"ty":5,"ip":0,"op":10,"st":0,"ks":{{}},
                "t":{{"d":{{"k":[{{"t":0,"s":{{"t":"\uf8f0","f":"S","s":100}}}}]}},
                "a":[],"m":{{"g":1,"a":{{"k":[0,0]}}}},"p":{{}}}}}}]}}"#
        );
        crate::model::parse(json.as_bytes()).unwrap()
    }

    fn advance_of(comp: &Composition) -> f64 {
        comp.text.faces[0].glyphs["\u{f8f0}"].advance
    }

    /// Whether `comp` measured U+F8F0 with the test font's 600 units:
    /// the engine places advances on a 1/64 pixel grid, so within that.
    fn has_the_test_fonts_advance(comp: &Composition) -> bool {
        (advance_of(comp) - 60.0).abs() < 1.0 / 32.0
    }

    #[test]
    fn a_files_own_font_draws_its_text_and_no_other_files() {
        let mut engine = TextEngine::new();
        let mut own = symbols_file(true);
        resolve(&mut own, &mut engine);
        assert!(has_the_test_fonts_advance(&own), "{}", advance_of(&own));
        // The font went with the measuring: the engine never had it.
        assert!(!engine.has_family("Ljos Symbols Test"));
        // A later file naming the family without carrying it falls back,
        // as it would had the first never been read.
        let mut other = symbols_file(false);
        resolve(&mut other, &mut engine);
        let mut alone = symbols_file(false);
        resolve(&mut alone, &mut TextEngine::new());
        assert_eq!(advance_of(&other), advance_of(&alone));
        assert!(
            !has_the_test_fonts_advance(&other),
            "{}",
            advance_of(&other)
        );
    }

    #[test]
    fn the_bundled_engine_gives_a_file_the_same_glyphs_whatever_came_before() {
        let mut first = symbols_file(false);
        resolve_bundled(&mut first);
        resolve_bundled(&mut symbols_file(true));
        let mut after = symbols_file(false);
        resolve_bundled(&mut after);
        assert_eq!(advance_of(&first), advance_of(&after));
    }

    #[test]
    fn a_font_glyph_sits_on_the_baseline() {
        let mut engine = TextEngine::new();
        let style = TextStyle {
            pixel_size: 100.0,
            ..TextStyle::default()
        };
        let g = measure(&mut engine, &mut GlyphOutlines::new(), &style, "H");
        let b = ljos::item::kurbo::Shape::bounding_box(&*g.path);
        assert!(b.y1.abs() < 1.0, "the baseline is y 0: {b:?}");
        assert!(b.y0 < -60.0 && b.y0 > -80.0, "a capital rises: {b:?}");
        assert!(g.advance > 60.0 && g.advance < 80.0, "{}", g.advance);
    }
}
