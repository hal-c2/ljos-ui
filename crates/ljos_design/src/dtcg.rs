//! A theme as Design Tokens: the JSON format of the W3C Design Tokens
//! Community Group (DTCG, 2025.10), which design tools read and write.
//!
//! This is an adapter at the edge, for a design tool to read a theme or
//! hand one over; what an application runs with is the theme file
//! ([`crate::theme`]), and nothing at run time reads Design Tokens.
//!
//! The file's groups are the singletons of `Ljos.Design` and its tokens
//! their roles, as a theme file has them:
//!
//! ```json
//! {
//!   "Colors": {
//!     "accent": {
//!       "$type": "color",
//!       "light": { "$value": { "colorSpace": "srgb", "components": [0.4157, 0.1059, 0.6039], "hex": "#6a1b9a" } },
//!       "dark": { "$value": { "colorSpace": "srgb", "components": [0.8078, 0.5765, 0.8471], "hex": "#ce93d8" } }
//!     }
//!   },
//!   "Corners": { "medium": { "$type": "dimension", "$value": { "value": 10, "unit": "px" } } },
//!   "Motion": { "enterPanel": { "$type": "duration", "$value": { "value": 220, "unit": "ms" } } }
//! }
//! ```
//!
//! A colour the same in light and dark with no high-contrast variant is
//! one token; any other is a group of its variants. A size is a
//! `dimension` in px, a duration a `duration` in ms, a weight a
//! `fontWeight`, a curve a `cubicBezier`, and the rest a `number`. DTCG's
//! `cubicBezier` is one segment; a curve of more is kept whole under
//! `$extensions."dev.ljos".bezierCurve`, with the `$value` an outline a
//! tool that knows one segment can show.
//!
//! [`import`] reads what design tools write too: a group's `$type`,
//! references to any token of the file (`"{palette.purple}"`), a colour
//! as a hex string or in another space with a hex fallback, a duration
//! in seconds and a dimension written `"20px"`. A group that is not a
//! singleton is read only as what a role refers to; one nothing refers
//! to is refused, so a misspelt singleton is told. Each value is then
//! held to what a theme file holds it to, with the same words.

use crate::color::Srgba;
use crate::theme::{
    self, Entry, Json, Kind, NOT_ROLES, Pos, Read, Reader, RoleSpec, Setting, Spanned, Theme,
    ThemeError, Variants, json_number, json_string,
};

/// The key of `$extensions` Ljós keeps what DTCG has no type for under.
pub const EXTENSION: &str = "dev.ljos";

/// The file name design tools give Design Tokens.
pub const FILE: &str = "theme.tokens.json";

/// The DTCG type of a role.
pub fn token_type(spec: &RoleSpec) -> &'static str {
    match spec.kind {
        Kind::Color => "color",
        Kind::Curve => "cubicBezier",
        Kind::Real { .. } => "number",
        Kind::Int { .. } if spec.singleton == "Motion" => "duration",
        Kind::Int { .. } if spec.singleton == "Typography" && spec.name.ends_with("Weight") => {
            "fontWeight"
        }
        Kind::Int { .. } => "dimension",
    }
}

/// The theme as Design Tokens: a group for each singleton in the order the
/// theme first sets one, and a token for each role in the order it was
/// read.
pub fn export(theme: &Theme) -> String {
    let specs = theme::roles();
    let mut groups: Vec<(String, Vec<(String, Out)>)> = Vec::new();
    for e in &theme.entries {
        let Some(spec) = specs
            .iter()
            .find(|r| r.singleton == e.singleton && r.name == e.name)
        else {
            continue;
        };
        let token = token(spec, e);
        match groups.iter_mut().find(|(s, _)| s.as_str() == e.singleton) {
            Some((_, tokens)) => tokens.push((e.name.clone(), token)),
            None => groups.push((e.singleton.to_owned(), vec![(e.name.clone(), token)])),
        }
    }
    let root = Out::Obj(
        groups
            .into_iter()
            .map(|(name, tokens)| (name, Out::Obj(tokens)))
            .collect(),
    );
    let mut s = String::new();
    root.write(0, &mut s);
    s.push('\n');
    s
}

fn token(spec: &RoleSpec, e: &Entry) -> Out {
    let ty = token_type(spec);
    let typed = |value: Out| {
        Out::Obj(vec![
            ("$type".to_owned(), Out::Str(ty.to_owned())),
            ("$value".to_owned(), value),
        ])
    };
    match &e.value {
        Setting::Color(v) => match v {
            Variants {
                light: Some(l),
                dark: Some(d),
                light_high: None,
                dark_high: None,
            } if l == d => typed(color_value(l)),
            _ => {
                let mut members = vec![("$type".to_owned(), Out::Str(ty.to_owned()))];
                for (name, c) in [
                    ("light", &v.light),
                    ("dark", &v.dark),
                    ("lightHigh", &v.light_high),
                    ("darkHigh", &v.dark_high),
                ] {
                    if let Some(c) = c {
                        members.push((
                            name.to_owned(),
                            Out::Obj(vec![("$value".to_owned(), color_value(c))]),
                        ));
                    }
                }
                Out::Obj(members)
            }
        },
        Setting::Int(n) => match ty {
            "dimension" => typed(measure(f64::from(*n), "px")),
            "duration" => typed(measure(f64::from(*n), "ms")),
            _ => typed(Out::Num(f64::from(*n))),
        },
        Setting::Real(n) => typed(Out::Num(*n)),
        Setting::Curve(c) => {
            let one = c.len() == 6 && [c[0], c[2]].iter().all(|x| (0.0..=1.0).contains(x));
            // The first segment's control points, with x where DTCG takes
            // it: what a tool that knows one segment shows of a longer
            // curve.
            let outline = Out::Arr(
                [c[0].clamp(0.0, 1.0), c[1], c[2].clamp(0.0, 1.0), c[3]]
                    .into_iter()
                    .map(Out::Num)
                    .collect(),
            );
            if one {
                typed(outline)
            } else {
                let Out::Obj(mut members) = typed(outline) else {
                    unreachable!("typed makes an object")
                };
                members.push((
                    "$extensions".to_owned(),
                    Out::Obj(vec![(
                        EXTENSION.to_owned(),
                        Out::Obj(vec![(
                            "bezierCurve".to_owned(),
                            Out::Arr(c.iter().copied().map(Out::Num).collect()),
                        )]),
                    )]),
                ));
                Out::Obj(members)
            }
        }
    }
}

fn measure(value: f64, unit: &str) -> Out {
    Out::Obj(vec![
        ("value".to_owned(), Out::Num(value)),
        ("unit".to_owned(), Out::Str(unit.to_owned())),
    ])
}

/// A theme's colour, `#rrggbb` or `#aarrggbb`, as a DTCG sRGB colour: the
/// channels from 0 to 1 to four places, which is enough to give each
/// 8-bit channel back, and the hex fallback DTCG names.
fn color_value(hex: &str) -> Out {
    let h = hex.trim_start_matches('#');
    let (alpha, rgb) = if h.len() == 8 {
        (&h[..2], &h[2..])
    } else {
        ("ff", h)
    };
    let byte = |s: &str| u8::from_str_radix(s, 16).unwrap_or(0);
    let unit = |b: u8| (f64::from(b) / 255.0 * 10_000.0).round() / 10_000.0;
    let channel = |i: usize| rgb.get(i..i + 2).map_or(0, byte);
    let mut members = vec![
        ("colorSpace".to_owned(), Out::Str("srgb".to_owned())),
        (
            "components".to_owned(),
            Out::Arr(
                [channel(0), channel(2), channel(4)]
                    .into_iter()
                    .map(|b| Out::Num(unit(b)))
                    .collect(),
            ),
        ),
    ];
    let a = byte(alpha);
    if a != 255 {
        members.push(("alpha".to_owned(), Out::Num(unit(a))));
    }
    members.push(("hex".to_owned(), Out::Str(format!("#{rgb}"))));
    Out::Obj(members)
}

/// JSON to write.
enum Out {
    Num(f64),
    Str(String),
    Arr(Vec<Out>),
    Obj(Vec<(String, Out)>),
}

impl Out {
    /// A value with no object in it is written on one line: a colour, a
    /// dimension, a curve. The rest one member a line.
    fn flat(&self) -> bool {
        match self {
            Out::Num(_) | Out::Str(_) => true,
            Out::Arr(items) => items.iter().all(|i| matches!(i, Out::Num(_) | Out::Str(_))),
            Out::Obj(members) => members.iter().all(|(_, v)| !matches!(v, Out::Obj(_))),
        }
    }

    fn write(&self, indent: usize, s: &mut String) {
        match self {
            Out::Num(n) => s.push_str(&json_number(*n)),
            Out::Str(t) => s.push_str(&json_string(t)),
            Out::Arr(items) => {
                s.push('[');
                for (i, item) in items.iter().enumerate() {
                    if i > 0 {
                        s.push_str(", ");
                    }
                    item.write(indent, s);
                }
                s.push(']');
            }
            Out::Obj(members) if members.is_empty() => s.push_str("{}"),
            Out::Obj(members) if self.flat() => {
                s.push_str("{ ");
                for (i, (k, v)) in members.iter().enumerate() {
                    if i > 0 {
                        s.push_str(", ");
                    }
                    s.push_str(&json_string(k));
                    s.push_str(": ");
                    v.write(indent, s);
                }
                s.push_str(" }");
            }
            Out::Obj(members) => {
                s.push_str("{\n");
                for (i, (k, v)) in members.iter().enumerate() {
                    s.push_str(&"  ".repeat(indent + 1));
                    s.push_str(&json_string(k));
                    s.push_str(": ");
                    v.write(indent + 1, s);
                    if i + 1 < members.len() {
                        s.push(',');
                    }
                    s.push('\n');
                }
                s.push_str(&"  ".repeat(indent));
                s.push('}');
            }
        }
    }
}

/// Reads Design Tokens as a theme. `file` names it in errors. Every
/// mistake is told, the first in the file first.
///
/// # Errors
/// The text is not JSON, names a singleton or a role the module does not
/// have, has a token Ljós cannot read (a unit other than px, ms or s, a
/// colour with neither sRGB channels nor a hex fallback, a reference that
/// names no token or comes back to itself), or gives a role a value a
/// theme file could not give it.
pub fn import(file: &str, text: &str) -> Result<Theme, Vec<ThemeError>> {
    let error = |at: Pos, message: String| ThemeError {
        file: file.to_owned(),
        line: at.line,
        column: at.column,
        message,
    };
    let doc = Reader::new(text)
        .document()
        .map_err(|(at, message)| vec![error(at, message)])?;
    let Json::Object(groups) = &doc.value else {
        return Err(vec![error(
            doc.at,
            "Design Tokens are an object of groups: Colors, Corners, Motion, Spacing or \
             Typography"
                .to_owned(),
        )]);
    };
    let specs = theme::roles();
    let root_type = own_type(&doc);
    let mut tokens = Tokens {
        root: &doc,
        referred: Vec::new(),
    };
    let mut entries = Vec::new();
    let mut errors = Vec::new();
    let mut warnings = Vec::new();
    let mut others = Vec::new();
    let mut seen = Vec::new();
    for (section, at, body) in groups {
        if section.starts_with('$') {
            continue;
        }
        let Some((singleton, old)) = theme::singleton_of(section) else {
            others.push((section, *at));
            continue;
        };
        if let Some(message) = theme::set_twice(&mut seen, singleton, section) {
            errors.push(error(*at, message));
            continue;
        }
        if let Some(old) = old {
            warnings.push(error(*at, theme::renamed_warning(old, singleton)));
        }
        let Json::Object(members) = &body.value else {
            errors.push(error(
                body.at,
                format!("{singleton} is a group of the roles it sets"),
            ));
            continue;
        };
        let group_type = own_type(body).or(root_type);
        for (name, at, node) in members {
            if name.starts_with('$') {
                continue;
            }
            if let Some((_, _, why)) = NOT_ROLES
                .iter()
                .find(|(s, n, _)| *s == singleton && *n == name.as_str())
            {
                errors.push(error(*at, format!("{singleton}.{name} {why}")));
                continue;
            }
            let Some(spec) = specs
                .iter()
                .find(|r| r.singleton == singleton && r.name == *name)
            else {
                errors.push(error(*at, format!("{singleton} has no role \"{name}\"")));
                continue;
            };
            let value = tokens
                .role(spec, node, group_type)
                .and_then(|v| theme::setting(spec, v));
            match value {
                Ok(value) => entries.push(Entry {
                    singleton,
                    name: name.clone(),
                    value,
                    at: *at,
                }),
                Err((at, message)) => errors.push(error(at, message)),
            }
        }
    }
    for (section, at) in others {
        if !tokens.referred.iter().any(|r| r == section) {
            errors.push(error(
                at,
                format!(
                    "Ljos.Design has no singleton \"{section}\"; Design Tokens set Colors, \
                     Corners, Motion, Spacing or Typography, and another group is read only \
                     where a role refers to it"
                ),
            ));
        }
    }
    if errors.is_empty() {
        Ok(Theme {
            file: file.to_owned(),
            entries,
            warnings,
        })
    } else {
        errors.sort_by_key(|e| (e.line, e.column));
        Err(errors)
    }
}

/// How many references one value may go through.
const REFERENCES: usize = 32;

/// The file as read, for following references.
struct Tokens<'a> {
    root: &'a Spanned,
    /// The top-level groups a reference went into.
    referred: Vec<String>,
}

fn member<'a>(node: &'a Spanned, key: &str) -> Option<&'a Spanned> {
    match &node.value {
        Json::Object(members) => members.iter().find(|(k, ..)| k == key).map(|(.., v)| v),
        _ => None,
    }
}

fn own_type(node: &Spanned) -> Option<&str> {
    match member(node, "$type").map(|t| &t.value) {
        Some(Json::String(t)) => Some(t),
        _ => None,
    }
}

/// `{group.token}`: the path of the token it refers to.
fn reference(s: &str) -> Option<&str> {
    let path = s.strip_prefix('{')?.strip_suffix('}')?;
    (!path.is_empty() && !path.contains(['{', '}'])).then_some(path)
}

impl<'a> Tokens<'a> {
    /// What the token `node` gives the role `spec`, as a theme file would
    /// write it, placed where the token's value is.
    fn role(
        &mut self,
        spec: &RoleSpec,
        node: &'a Spanned,
        group_type: Option<&'a str>,
    ) -> Read<Spanned> {
        let role = format!("{}.{}", spec.singleton, spec.name);
        if spec.kind == Kind::Color && member(node, "$value").is_none() {
            // A group of variants: each a token, the group's type theirs.
            let Json::Object(members) = &node.value else {
                return Err((
                    node.at,
                    format!("{role} is a token: an object with \"$value\""),
                ));
            };
            let ty = own_type(node).or(group_type);
            let mut variants = Vec::new();
            for (name, at, variant) in members {
                if name.starts_with('$') {
                    continue;
                }
                let value = self.token(&role, "color", variant, ty)?;
                variants.push((name.clone(), *at, value));
            }
            return Ok(Spanned {
                at: node.at,
                value: Json::Object(variants),
            });
        }
        self.token(&role, token_type(spec), node, group_type)
    }

    /// The value of one token, its references followed and its units taken
    /// off, as a theme file gives a role of the type `want`.
    fn token(
        &mut self,
        role: &str,
        want: &str,
        node: &'a Spanned,
        group_type: Option<&'a str>,
    ) -> Read<Spanned> {
        let Some(mut value) = member(node, "$value") else {
            return Err((
                node.at,
                format!("{role} is a token: an object with \"$value\""),
            ));
        };
        let at = value.at;
        let mut ty = own_type(node);
        let mut target = node;
        let mut seen: Vec<&str> = Vec::new();
        // The type the chain's last token has from its groups, for when no
        // token on the way says its own. The groups of the aliases between
        // say nothing of what they refer to.
        let mut ended: Option<&str> = None;
        while let Json::String(s) = &value.value {
            let Some(path) = reference(s) else {
                break;
            };
            if seen.contains(&path) || seen.len() >= REFERENCES {
                return Err((
                    at,
                    format!("{role}: the reference {{{path}}} comes back to itself"),
                ));
            }
            seen.push(path);
            let (found, found_type) = self
                .find(path)
                .ok_or_else(|| (at, format!("{role}: {{{path}}} names no token")))?;
            let Some(v) = member(found, "$value") else {
                return Err((at, format!("{role}: {{{path}}} names no token")));
            };
            // A token's own type wins; one that refers takes the type of
            // what it refers to, which is where the chain ends.
            ty = ty.or(own_type(found));
            ended = found_type;
            target = found;
            value = v;
        }
        let ty = ty.or(ended).or(group_type);
        if let Some(t) = ty {
            let numeric = !matches!(want, "color" | "cubicBezier");
            if t != want && !(numeric && t == "number") {
                return Err((at, format!("{role} is a {want} token, not {t}")));
            }
        }
        let converted = match want {
            "color" => color(role, value)?,
            "dimension" => measured(role, value, &[("px", 1.0)])?,
            "duration" => measured(role, value, &[("ms", 1.0), ("s", 1000.0)])?,
            "fontWeight" => weight(value),
            "cubicBezier" => curve([node, target], value),
            _ => value.value.clone(),
        };
        Ok(Spanned {
            at,
            value: converted,
        })
    }

    /// The token at `path` from the top of the file, and the type it has
    /// there (its own or its groups').
    fn find(&mut self, path: &str) -> Option<(&'a Spanned, Option<&'a str>)> {
        let mut node = self.root;
        let mut ty = own_type(node);
        for (i, part) in path.split('.').enumerate() {
            // A group's own token is `$root` (DTCG 2025.10); every other
            // `$` name is about the group, not in it.
            if part.starts_with('$') && part != "$root" {
                return None;
            }
            node = member(node, part)?;
            ty = own_type(node).or(ty);
            if i == 0 && !self.referred.iter().any(|r| r == part) {
                self.referred.push(part.to_owned());
            }
        }
        Some((node, ty))
    }
}

/// A DTCG colour as a theme file writes one. A colour in another space
/// than sRGB is read by its hex fallback.
fn color(role: &str, value: &Spanned) -> Read<Json> {
    let Json::Object(_) = &value.value else {
        // A string is a hex or a name, which the theme's own check reads.
        return Ok(value.value.clone());
    };
    // Opaque only when the alpha is left out; one that is there is a number.
    let alpha = match member(value, "alpha").map(|v| &v.value) {
        None => 1.0,
        Some(Json::Number(n)) => *n,
        Some(_) => {
            return Err((
                value.at,
                format!("{role}: the alpha is a number from 0 to 1"),
            ));
        }
    };
    let space = match member(value, "colorSpace").map(|v| &v.value) {
        Some(Json::String(s)) => s.as_str(),
        _ => "",
    };
    let channels: Option<Vec<f64>> = match member(value, "components").map(|v| &v.value) {
        Some(Json::Array(items)) if items.len() == 3 => items
            .iter()
            .map(|i| match &i.value {
                Json::Number(n) => Some(*n),
                // A channel that is missing is none of it.
                Json::String(s) if s == "none" => Some(0.0),
                _ => None,
            })
            .collect(),
        _ => None,
    };
    let rgb = match (space, channels) {
        ("srgb", Some(c)) => Some([c[0], c[1], c[2]]),
        _ => match member(value, "hex").map(|v| &v.value) {
            Some(Json::String(h)) => {
                let c = Srgba::parse(h)
                    .map_err(|_| (value.at, format!("{role}: \"{h}\" is no colour")))?
                    .rgb();
                Some([f64::from(c.r), f64::from(c.g), f64::from(c.b)])
            }
            _ => None,
        },
    };
    let Some([r, g, b]) = rgb else {
        return Err((
            value.at,
            format!(
                "{role}: the colour space \"{space}\" is not one a theme takes; give srgb \
                 components or a hex fallback"
            ),
        ));
    };
    #[allow(clippy::cast_possible_truncation)]
    let c = Srgba {
        r: r as f32,
        g: g as f32,
        b: b as f32,
        a: alpha as f32,
    };
    if [r, g, b, alpha].iter().any(|x| !(0.0..=1.0).contains(x)) {
        return Err((
            value.at,
            format!("{role}: a channel or the alpha is outside 0 to 1"),
        ));
    }
    Ok(Json::String(c.to_hex()))
}

/// A dimension or a duration as the number of the first of `units`.
fn measured(role: &str, value: &Spanned, units: &[(&str, f64)]) -> Read<Json> {
    let (n, unit) = match &value.value {
        Json::Object(_) => {
            let n = match member(value, "value").map(|v| &v.value) {
                Some(Json::Number(n)) => *n,
                _ => return Ok(value.value.clone()),
            };
            match member(value, "unit").map(|v| &v.value) {
                Some(Json::String(u)) => (n, u.clone()),
                _ => return Ok(value.value.clone()),
            }
        }
        // `"20px"`, as tools wrote dimensions before 2025.10.
        Json::String(s) => {
            let split = s.find(|c: char| c.is_ascii_alphabetic()).unwrap_or(s.len());
            match s[..split].trim().parse::<f64>() {
                Ok(n) if n.is_finite() => (n, s[split..].to_owned()),
                _ => return Ok(value.value.clone()),
            }
        }
        _ => return Ok(value.value.clone()),
    };
    let Some((_, scale)) = units.iter().find(|(u, _)| *u == unit) else {
        let give = units
            .iter()
            .map(|(u, _)| *u)
            .collect::<Vec<_>>()
            .join(" or ");
        return Err((
            value.at,
            format!("{role}: \"{unit}\" is not a unit a theme takes; give {give}"),
        ));
    };
    // A unit the theme takes is passed on as written, for the theme's own
    // check to refuse a fraction. Seconds to milliseconds loses only what
    // the multiplication adds: 0.07 s is 70.00000000000001 ms, a few ulps
    // off 70, while 0.0020000000001 s stays a fraction of a millisecond.
    if *scale == 1.0 {
        return Ok(Json::Number(n));
    }
    let n = n * scale;
    let whole = n.round();
    Ok(Json::Number(
        if (n - whole).abs() <= 4.0 * f64::EPSILON * whole.abs().max(1.0) {
            whole
        } else {
            n
        },
    ))
}

/// A `fontWeight`: a number, or one of the names DTCG gives the common
/// weights.
fn weight(value: &Spanned) -> Json {
    let Json::String(name) = &value.value else {
        return value.value.clone();
    };
    let n = match name.as_str() {
        "thin" | "hairline" => 100.0,
        "extra-light" | "ultra-light" => 200.0,
        "light" => 300.0,
        "normal" | "regular" | "book" => 400.0,
        "medium" => 500.0,
        "semi-bold" | "demi-bold" => 600.0,
        "bold" => 700.0,
        "extra-bold" | "ultra-bold" => 800.0,
        "black" | "heavy" => 900.0,
        "extra-black" | "ultra-black" => 950.0,
        _ => return value.value.clone(),
    };
    Json::Number(n)
}

/// A `cubicBezier` as an `easing.bezierCurve` list: the whole curve kept
/// under Ljós's extension when the token or what it refers to has one,
/// else its one segment, which ends at 1, 1.
fn curve(nodes: [&Spanned; 2], value: &Spanned) -> Json {
    for node in nodes {
        let kept = member(node, "$extensions")
            .and_then(|e| member(e, EXTENSION))
            .and_then(|e| member(e, "bezierCurve"));
        if let Some(kept) = kept {
            return kept.value.clone();
        }
    }
    match &value.value {
        Json::Array(items) if items.len() == 4 => {
            let mut items = items.clone();
            for _ in 0..2 {
                items.push(Spanned {
                    at: value.at,
                    value: Json::Number(1.0),
                });
            }
            Json::Array(items)
        }
        other => other.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::module::SINGLETONS;

    fn same(a: &Theme, b: &Theme) {
        let strip = |t: &Theme| -> Vec<(&str, String, Setting)> {
            t.entries
                .iter()
                .map(|e| (e.singleton, e.name.clone(), e.value.clone()))
                .collect()
        };
        assert_eq!(strip(a), strip(b));
    }

    fn import_one_error(text: &str) -> ThemeError {
        let mut e = import("brand.tokens.json", text).unwrap_err();
        assert_eq!(e.len(), 1, "{e:?}");
        e.remove(0)
    }

    const THEME: &str = r##"{
  "Colors": {
    "accent": { "light": "#6a1b9a", "dark": "#ce93d8", "darkHigh": "#f3e5f5" },
    "scrim": "#80000000",
    "canvas": { "light": "#fafafa" },
    "seedHue": 30.5
  },
  "Spacing": { "unit": 5, "md": 22 },
  "Corners": { "small": 2, "medium": 6, "full": 9999 },
  "Typography": { "bodySize": 15, "bodyLineHeight": 24, "bodyWeight": 500 },
  "Motion": {
    "enterPanel": 220,
    "press": 90,
    "pressScale": 0.97,
    "easeOut": [0.2, 0, 0, 1, 1, 1],
    "drawer": [0.3, 0, 0.2, 0.5, 0.5, 0.6, 0.4, 0.7, 0.2, 1, 1, 1],
    "gesturePanelSpring": 4.5
  }
}"##;

    #[test]
    fn a_theme_through_design_tokens_and_back_is_the_theme_it_was() {
        let theme = theme::parse("theme.json", THEME).unwrap();
        let tokens = export(&theme);
        let back =
            import("theme.tokens.json", &tokens).unwrap_or_else(|e| panic!("{e:?}\n{tokens}"));
        same(&theme, &back);
        // And once more, through the theme file's own text.
        let again = theme::parse("theme.json", &theme::write(&back)).unwrap();
        same(&theme, &again);
        assert_eq!(export(&again), tokens);
    }

    #[test]
    fn every_role_of_the_module_survives_the_trip() {
        // A value for every role there is, of its kind.
        let mut text = String::from("{\n");
        let specs = theme::roles();
        for (i, singleton) in SINGLETONS.iter().enumerate() {
            let roles: Vec<String> = specs
                .iter()
                .filter(|r| r.singleton == *singleton)
                .map(|r| {
                    let v = match r.kind {
                        Kind::Color => {
                            "{ \"light\": \"#123456\", \"dark\": \"#80abcdef\" }".to_owned()
                        }
                        Kind::Int { min, .. } => (min + 7).to_string(),
                        Kind::Real { .. } => "1.25".to_owned(),
                        Kind::Curve => "[0.1, 0.2, 0.3, 0.4, 1, 1]".to_owned(),
                    };
                    format!("    {}: {v}", json_string(&r.name))
                })
                .collect();
            let comma = if i + 1 < SINGLETONS.len() { "," } else { "" };
            text.push_str(&format!(
                "  \"{singleton}\": {{\n{}\n  }}{comma}\n",
                roles.join(",\n")
            ));
        }
        text.push('}');
        let theme = theme::parse("theme.json", &text).unwrap_or_else(|e| panic!("{e:?}"));
        assert_eq!(theme.entries.len(), specs.len());
        let back = import("theme.tokens.json", &export(&theme)).unwrap();
        same(&theme, &back);
    }

    #[test]
    fn tokens_have_the_types_design_tools_read() {
        let theme = theme::parse("theme.json", THEME).unwrap();
        let tokens = export(&theme);
        for want in [
            "\"$type\": \"color\"",
            "\"hex\": \"#6a1b9a\"",
            "\"components\": [0.4157, 0.1059, 0.6039]",
            "\"alpha\": 0.502",
            "\"$value\": { \"value\": 6, \"unit\": \"px\" }",
            "\"$value\": { \"value\": 220, \"unit\": \"ms\" }",
            "\"$type\": \"fontWeight\"",
            "\"$value\": [0.2, 0, 0, 1]",
            "\"dev.ljos\": { \"bezierCurve\": [0.3, 0, 0.2, 0.5, 0.5, 0.6, 0.4, 0.7, 0.2, 1, 1, 1] }",
        ] {
            assert!(tokens.contains(want), "{want} is not in\n{tokens}");
        }
        // A colour the same in light and dark is one token.
        assert!(tokens.contains("\"scrim\": {\n      \"$type\": \"color\",\n      \"$value\": {"));
        assert_eq!(token_type(&theme::roles()[0]), "number");
    }

    #[test]
    fn the_old_name_of_the_corners_is_read_with_a_warning_that_names_the_new_one() {
        let t = import(
            "brand.tokens.json",
            "{\n  \"Shape\": { \"medium\": { \"$type\": \"dimension\", \"$value\": \"10px\" } }\n}",
        )
        .unwrap_or_else(|e| panic!("{e:?}"));
        assert_eq!(t.entries.len(), 1);
        assert_eq!(
            (t.entries[0].singleton, t.entries[0].name.as_str()),
            ("Corners", "medium")
        );
        assert_eq!(t.entries[0].value, Setting::Int(10));
        let [w] = t.warnings.as_slice() else {
            panic!("{:?}", t.warnings)
        };
        assert_eq!(
            w.to_string(),
            "brand.tokens.json:2:3: \"Shape\" is now \"Corners\": rename the group to \
             \"Corners\" (\"Shape\" is read until the next release)"
        );
        // Exported again, it is under the new name.
        assert!(export(&t).contains("\"Corners\": {"), "{}", export(&t));
    }

    #[test]
    fn the_corners_under_both_names_are_refused_at_the_second() {
        let e = import_one_error(
            "{\n  \"Corners\": { \"small\": { \"$type\": \"dimension\", \"$value\": \"3px\" } },\n  \
             \"Shape\": { \"medium\": { \"$type\": \"dimension\", \"$value\": \"10px\" } }\n}",
        );
        assert_eq!(
            e.to_string(),
            "brand.tokens.json:3:3: \"Shape\" and \"Corners\" both set Corners: keep \"Corners\" \
             alone"
        );
    }

    #[test]
    fn a_role_the_module_does_not_have_is_refused_with_its_name() {
        let e = import_one_error(
            "{\n  \"Colors\": {\n    \"acent\": { \"$type\": \"color\", \"$value\": \"#6a1b9a\" }\n  }\n}",
        );
        assert_eq!(
            e.to_string(),
            "brand.tokens.json:3:5: Colors has no role \"acent\""
        );
        let e = import_one_error("{ \"Colours\": { \"accent\": { \"$value\": \"#000\" } } }");
        assert!(
            e.message
                .starts_with("Ljos.Design has no singleton \"Colours\""),
            "{e}"
        );
        let e = import_one_error("{ \"Motion\": { \"reduced\": { \"$value\": true } } }");
        assert!(e.message.starts_with("Motion.reduced is the user's"), "{e}");
    }

    #[test]
    fn what_a_design_tool_writes_is_read() {
        let t = import(
            "brand.tokens.json",
            r##"{
  "$description": "Brand",
  "palette": {
    "$type": "color",
    "purple": { "$value": { "colorSpace": "srgb", "components": [0.4157, 0.1059, 0.6039] } },
    "wide": { "$value": { "colorSpace": "display-p3", "components": [0.4, 0.1, 0.6], "hex": "#6a1b9a" } },
    "alias": { "$value": "{palette.purple}" }
  },
  "Colors": {
    "accent": { "$value": "{palette.alias}" },
    "link": { "$type": "color", "$value": "{palette.wide}" },
    "scrim": { "$type": "color", "$value": "#80000000" }
  },
  "Spacing": { "$type": "dimension", "md": { "$value": "20px" }, "lg": { "$value": { "value": 24, "unit": "px" } } },
  "Typography": { "bodyWeight": { "$type": "fontWeight", "$value": "semi-bold" } },
  "Motion": {
    "enterPanel": { "$type": "duration", "$value": { "value": 0.2, "unit": "s" } },
    "easeOut": { "$type": "cubicBezier", "$value": [0.2, 0, 0, 1] },
    "enterScale": { "$value": 0.9 }
  }
}"##,
        )
        .unwrap_or_else(|e| panic!("{e:?}"));
        let get = |name: &str| {
            t.entries
                .iter()
                .find(|e| e.name == name)
                .map(|e| e.value.clone())
                .unwrap()
        };
        let light = |name: &str| match get(name) {
            Setting::Color(v) => v.light.unwrap(),
            other => panic!("{other:?}"),
        };
        assert_eq!(light("accent"), "#6a1b9a");
        assert_eq!(light("link"), "#6a1b9a");
        assert_eq!(light("scrim"), "#80000000");
        assert_eq!(get("md"), Setting::Int(20));
        assert_eq!(get("lg"), Setting::Int(24));
        assert_eq!(get("bodyWeight"), Setting::Int(600));
        assert_eq!(get("enterPanel"), Setting::Int(200));
        assert_eq!(
            get("easeOut"),
            Setting::Curve(vec![0.2, 0.0, 0.0, 1.0, 1.0, 1.0])
        );
        assert_eq!(get("enterScale"), Setting::Real(0.9));
    }

    #[test]
    fn a_reference_takes_its_type_from_where_it_ends() {
        // The alias sits in a `number` group; the chain ends at a colour,
        // so the colour role that refers through it is a colour.
        let t = import(
            "brand.tokens.json",
            r##"{
  "Colors": {
    "$type": "color",
    "accent": { "$value": "{numbers.alias}" },
    "link": { "$value": "{brand.$root}" }
  },
  "numbers": { "$type": "number", "alias": { "$value": "{blue.500}" } },
  "blue": { "500": { "$type": "color", "$value": "#1d4ed8" } },
  "brand": { "$type": "color", "$root": { "$value": "#6a1b9a" } }
}"##,
        )
        .unwrap_or_else(|e| panic!("{e:?}"));
        let light = |name: &str| match t.entries.iter().find(|e| e.name == name).map(|e| &e.value) {
            Some(Setting::Color(v)) => v.light.clone().unwrap(),
            other => panic!("{other:?}"),
        };
        assert_eq!(light("accent"), "#1d4ed8");
        assert_eq!(light("link"), "#6a1b9a");
        // A chain that ends at a token with no type of its own or from its
        // groups has none: the alias's `number` group does not lend one, so
        // the colour group of the token that refers decides.
        let t = import(
            "brand.tokens.json",
            r##"{
  "Colors": { "$type": "color", "accent": { "$value": "{numbers.alias}" } },
  "numbers": { "$type": "number", "alias": { "$value": "{blue.500}" } },
  "blue": { "500": { "$value": "#1d4ed8" } }
}"##,
        )
        .unwrap_or_else(|e| panic!("{e:?}"));
        match &t.entries[0].value {
            Setting::Color(v) => assert_eq!(v.light.as_deref(), Some("#1d4ed8")),
            other => panic!("{other:?}"),
        }
        // An alias's own `$type` still says what it is.
        let e = import_one_error(
            r##"{ "Colors": { "$type": "color", "accent": { "$value": "{n.alias}" } },
  "n": { "alias": { "$type": "number", "$value": "{b.blue}" } },
  "b": { "blue": { "$type": "color", "$value": "#1d4ed8" } } }"##,
        );
        assert_eq!(e.message, "Colors.accent is a color token, not number");
        // `$root` is the only `$` name a reference may go through.
        let e = import_one_error(
            r##"{ "Colors": { "accent": { "$value": "{brand.$type}" } },
  "brand": { "$type": "color", "$root": { "$value": "#6a1b9a" } } }"##,
        );
        assert_eq!(e.message, "Colors.accent: {brand.$type} names no token");
    }

    #[test]
    fn an_alpha_that_is_not_a_number_is_refused() {
        let colour = |alpha: &str| {
            import(
                "t.json",
                &format!(
                    r#"{{ "Colors": {{ "scrim": {{ "$type": "color", "$value": {{
  "colorSpace": "srgb", "components": [0, 0, 0]{alpha} }} }} }} }}"#
                ),
            )
        };
        let light = |t: Theme| match &t.entries[0].value {
            Setting::Color(v) => v.light.clone().unwrap(),
            other => panic!("{other:?}"),
        };
        assert_eq!(light(colour("").unwrap()), "#000000");
        assert_eq!(light(colour(r#", "alpha": 0.5"#).unwrap()), "#80000000");
        let e = colour(r#", "alpha": "0.5""#).unwrap_err();
        assert_eq!(
            e[0].message,
            "Colors.scrim: the alpha is a number from 0 to 1"
        );
    }

    #[test]
    fn a_whole_number_is_not_rounded_into_one() {
        let spacing = |value: &str| {
            import(
                "t.json",
                &format!(
                    r#"{{ "Spacing": {{ "md": {{ "$type": "dimension", "$value": {value} }} }} }}"#
                ),
            )
        };
        let e = spacing(r#"{ "value": 2.0000001, "unit": "px" }"#).unwrap_err();
        assert_eq!(
            e[0].message,
            "Spacing.md is a whole number at least 0, not 2.0000001"
        );
        let e = spacing(r#"{ "value": -0.0000001, "unit": "px" }"#).unwrap_err();
        assert!(e[0].message.contains("at least 0"), "{e:?}");
        // Nearer a whole number than any tolerance a float's dust needs.
        let e = spacing(r#"{ "value": 2.0000000001, "unit": "px" }"#).unwrap_err();
        assert!(e[0].message.ends_with("not 2.0000000001"), "{e:?}");
        let e = spacing(r#"{ "value": -0.0000000001, "unit": "px" }"#).unwrap_err();
        assert!(e[0].message.contains("at least 0"), "{e:?}");
        // Seconds still come to whole milliseconds, without the float's dust.
        let motion = |value: f64| {
            import(
                "t.json",
                &format!(
                    r#"{{ "Motion": {{ "enterPanel": {{ "$type": "duration", "$value": {{ "value": {value}, "unit": "s" }} }} }} }}"#
                ),
            )
        };
        for (s, ms) in [(0.2, 200), (0.15, 150), (0.07, 70), (1.1, 1100)] {
            let t = motion(s).unwrap_or_else(|e| panic!("{s}: {e:?}"));
            assert_eq!(t.entries[0].value, Setting::Int(ms), "{s} s");
        }
        assert!(motion(0.0125).is_err());
        assert!(motion(0.0020000000001).is_err());
        // Milliseconds are passed on as written.
        let ms = import(
            "t.json",
            r#"{ "Motion": { "enterPanel": { "$type": "duration", "$value": { "value": 200.0000000001, "unit": "ms" } } } }"#,
        );
        assert!(ms.is_err(), "{ms:?}");
    }

    #[test]
    fn a_token_ljos_cannot_read_is_refused_where_it_is() {
        let spacing = |token: &str| {
            import_one_error(&format!("{{\n  \"Spacing\": {{\n    {token}\n  }}\n}}"))
        };
        let e =
            spacing(r#""md": { "$type": "dimension", "$value": { "value": 1, "unit": "rem" } }"#);
        assert_eq!(
            e.message,
            "Spacing.md: \"rem\" is not a unit a theme takes; give px"
        );
        assert_eq!(e.line, 3);
        let e = spacing(r##""md": { "$type": "color", "$value": "#6a1b9a" }"##);
        assert_eq!(e.message, "Spacing.md is a dimension token, not color");
        let e = spacing(r#""md": { "$value": "{Spacing.huge}" }"#);
        assert_eq!(e.message, "Spacing.md: {Spacing.huge} names no token");
        let e = spacing(r#""md": { "$value": "{Spacing.md}" }"#);
        assert_eq!(
            e.message,
            "Spacing.md: the reference {Spacing.md} comes back to itself"
        );
        // The theme file's own words for a value it would refuse.
        let e =
            spacing(r#""md": { "$type": "dimension", "$value": { "value": 2.5, "unit": "px" } }"#);
        assert_eq!(
            e.message,
            "Spacing.md is a whole number at least 0, not 2.5"
        );
        let e = spacing(r#""md": 16"#);
        assert!(e.message.contains("is a token"), "{e}");
        let e = import_one_error(
            "{ \"Colors\": { \"accent\": { \"$value\": { \"colorSpace\": \"oklch\", \"components\": [0.5, 0.1, 200] } } } }",
        );
        assert!(e.message.contains("colour space \"oklch\""), "{e}");
        // Every mistake is told, the first in the file first.
        let all = import(
            "t.json",
            "{ \"Spacing\": { \"a\": { \"$value\": 1 }, \"b\": { \"$value\": 2 } } }",
        )
        .unwrap_err();
        assert_eq!(all.len(), 2);
        assert!(all[0].column < all[1].column);
    }
}
