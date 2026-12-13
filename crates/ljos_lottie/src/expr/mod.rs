//! Expressions: the After Effects JavaScript a property can carry in `x`.
//!
//! An expression replaces its property's value at every frame. They are
//! settled once, as the file is read, by writing each one's values back
//! into the JSON as keyframes before the model is built: drawing, and
//! every other part of the crate, then sees plain keyframed properties,
//! and an expression costs nothing per frame.
//!
//! The loops After Effects writes most (`loopOut` and `loopIn`, as
//! `cycle`, `pingpong`, `offset` and `continue`) repeat the property's
//! own keyframes, and are written back as those keyframes repeated:
//! exact, and with no JavaScript engine. Any other expression runs on
//! QuickJS with the `expressions` feature, sampled once a frame over the
//! frames its layer can show. Without the feature, or when one fails or
//! does not end in time, the property keeps its own value.

use std::collections::HashMap;

use serde_json::{Map, Value};

#[cfg(feature = "expressions")]
mod js;
mod loops;

/// A property that carries an expression, and the frames of its own
/// layer's time its value is needed for.
#[derive(Clone, Debug)]
pub(crate) struct Site {
    /// Where the property is: a JSON pointer from the root.
    pub pointer: String,
    /// What to call it in a warning: its layer's name and the path to it.
    #[cfg_attr(
        not(feature = "expressions"),
        expect(dead_code, reason = "only QuickJS's warnings name one property")
    )]
    pub label: String,
    pub source: String,
    /// The first and last frame of its layer's own time that can be shown.
    pub range: (f64, f64),
}

/// Settles every expression of `root` into keyframes, noting in
/// `warnings` what could not be.
pub(crate) fn settle(root: &mut Value, warnings: &mut Vec<String>) {
    let frame_rate = root
        .get("fr")
        .and_then(Value::as_f64)
        .filter(|f| *f > 0.0)
        .unwrap_or(30.0);
    let sites = sites(root, frame_rate);
    if sites.is_empty() {
        return;
    }
    let mut scripts = Vec::new();
    for site in sites {
        let Some(prop) = root.pointer_mut(&site.pointer) else {
            continue;
        };
        match loops::parse(&site.source) {
            Some(l) => {
                if let Some(baked) = loops::bake(prop, &l, site.range, frame_rate) {
                    *prop = baked;
                }
                drop_expression(prop);
            }
            None => scripts.push(site),
        }
    }
    if scripts.is_empty() {
        return;
    }
    #[cfg(feature = "expressions")]
    js::bake(root, &scripts, frame_rate, warnings);
    #[cfg(not(feature = "expressions"))]
    warnings.push(format!(
        "{} expression(s) are not evaluated (ljos_lottie is built without its `expressions` \
         feature): each property keeps its own value",
        scripts.len()
    ));
    for site in &scripts {
        if let Some(prop) = root.pointer_mut(&site.pointer) {
            drop_expression(prop);
        }
    }
}

pub(crate) fn drop_expression(prop: &mut Value) {
    if let Some(o) = prop.as_object_mut() {
        o.remove("x");
    }
}

/// Whether `o` is a property: a value or keyframes under `k`.
pub(crate) fn is_property(o: &Map<String, Value>) -> bool {
    match o.get("k") {
        Some(Value::Number(_)) => true,
        Some(Value::Array(a)) => match a.first() {
            Some(Value::Number(_)) => true,
            Some(Value::Object(k)) => k.contains_key("t") || k.contains_key("v"),
            _ => false,
        },
        Some(Value::Object(k)) => k.contains_key("v"),
        _ => false,
    }
}

/// The source of `o`'s expression, if it has one worth running.
fn expression(o: &Map<String, Value>) -> Option<&str> {
    let x = o.get("x")?.as_str()?;
    (!x.trim().is_empty()).then_some(x)
}

/// Appends `key` to a JSON pointer, escaped.
pub(crate) fn push_pointer(pointer: &str, key: &str) -> String {
    format!("{pointer}/{}", key.replace('~', "~0").replace('/', "~1"))
}

/// Every property of the file that carries an expression.
fn sites(root: &Value, frame_rate: f64) -> Vec<Site> {
    let mut out = Vec::new();
    if !mentions_expression(root) {
        return out;
    }
    let ranges = comp_ranges(root, frame_rate);
    let comps = comps(root);
    for comp in &comps {
        let range = match comp.id {
            None => root_range(root),
            Some(id) => ranges
                .get(id)
                .copied()
                .unwrap_or_else(|| own_range(comp.layers)),
        };
        for (i, layer) in comp.layers.iter().enumerate() {
            let Some(o) = layer.as_object() else {
                continue;
            };
            let pointer = format!("{}/{i}", comp.pointer);
            let name = o.get("nm").and_then(Value::as_str).unwrap_or("");
            let local = local_range(o, range);
            find(layer, &pointer, "", &mut |p, path, source| {
                out.push(Site {
                    pointer: p.to_owned(),
                    label: format!("layer {name:?} {}", path.trim_start_matches('.')),
                    source: source.to_owned(),
                    range: local,
                });
            });
        }
    }
    out
}

/// Whether the file has any `x` holding text, before the walk that
/// places each one: most files have none.
fn mentions_expression(v: &Value) -> bool {
    match v {
        Value::Object(o) => {
            o.get("x").is_some_and(Value::is_string) || o.values().any(mentions_expression)
        }
        Value::Array(a) => a.iter().any(mentions_expression),
        _ => false,
    }
}

fn find(v: &Value, pointer: &str, path: &str, found: &mut dyn FnMut(&str, &str, &str)) {
    match v {
        Value::Object(o) => {
            if is_property(o) {
                if let Some(x) = expression(o) {
                    found(pointer, path, x);
                }
                return;
            }
            for (k, child) in o {
                let label = match o.get("nm").and_then(Value::as_str) {
                    Some(nm) if k != "nm" => format!("{path}.{nm:?}.{k}"),
                    _ => format!("{path}.{k}"),
                };
                find(child, &push_pointer(pointer, k), &label, found);
            }
        }
        Value::Array(a) => {
            for (i, child) in a.iter().enumerate() {
                find(child, &format!("{pointer}/{i}"), path, found);
            }
        }
        _ => {}
    }
}

/// A composition: the root's layers, or an asset's.
pub(crate) struct Comp<'a> {
    pub id: Option<&'a str>,
    pub pointer: String,
    pub layers: &'a [Value],
}

pub(crate) fn comps(root: &Value) -> Vec<Comp<'_>> {
    let mut out = Vec::new();
    if let Some(layers) = root.get("layers").and_then(Value::as_array) {
        out.push(Comp {
            id: None,
            pointer: "/layers".to_owned(),
            layers,
        });
    }
    for (i, asset) in root
        .get("assets")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .enumerate()
    {
        if let (Some(id), Some(layers)) = (
            asset.get("id").and_then(Value::as_str),
            asset.get("layers").and_then(Value::as_array),
        ) {
            out.push(Comp {
                id: Some(id),
                pointer: format!("/assets/{i}/layers"),
                layers,
            });
        }
    }
    out
}

fn root_range(root: &Value) -> (f64, f64) {
    let ip = root.get("ip").and_then(Value::as_f64).unwrap_or(0.0);
    let op = root.get("op").and_then(Value::as_f64).unwrap_or(ip);
    (ip, op.max(ip))
}

fn num(o: &Map<String, Value>, k: &str) -> Option<f64> {
    o.get(k).and_then(Value::as_f64)
}

/// The frames of a layer's own time that a composition showing frames
/// `range` can show of it.
pub(crate) fn local_range(o: &Map<String, Value>, range: (f64, f64)) -> (f64, f64) {
    let st = num(o, "st").unwrap_or(0.0);
    let sr = num(o, "sr").unwrap_or(1.0).max(1e-6);
    let a = range.0.max(num(o, "ip").unwrap_or(range.0));
    let b = range.1.min(num(o, "op").unwrap_or(range.1)).max(a);
    ((a - st) / sr, (b - st) / sr)
}

/// The frames of an asset no layer shows, from its own layers.
fn own_range(layers: &[Value]) -> (f64, f64) {
    let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY);
    for o in layers.iter().filter_map(Value::as_object) {
        lo = lo.min(num(o, "ip").unwrap_or(0.0));
        hi = hi.max(num(o, "op").unwrap_or(0.0));
    }
    if lo > hi { (0.0, 0.0) } else { (lo, hi) }
}

/// The frames of each asset's own time its precomposition layers show,
/// following them from the root down.
fn comp_ranges(root: &Value, frame_rate: f64) -> HashMap<String, (f64, f64)> {
    let assets: HashMap<&str, &[Value]> = comps(root)
        .into_iter()
        .filter_map(|c| Some((c.id?, c.layers)))
        .collect();
    let mut out = HashMap::new();
    if let Some(layers) = root.get("layers").and_then(Value::as_array) {
        visit(layers, root_range(root), frame_rate, &assets, &mut out, 0);
    }
    out
}

fn visit(
    layers: &[Value],
    range: (f64, f64),
    frame_rate: f64,
    assets: &HashMap<&str, &[Value]>,
    out: &mut HashMap<String, (f64, f64)>,
    depth: usize,
) {
    if depth > 16 {
        return;
    }
    for o in layers.iter().filter_map(Value::as_object) {
        let Some(id) = o.get("refId").and_then(Value::as_str) else {
            continue;
        };
        let Some(inner) = assets.get(id) else {
            continue;
        };
        let local = local_range(o, range);
        let shown = match o.get("tm") {
            Some(tm) => remap_range(tm, frame_rate).unwrap_or(local),
            None => local,
        };
        let merged = match out.get(id) {
            Some(&(a, b)) => (a.min(shown.0), b.max(shown.1)),
            None => shown,
        };
        if out.get(id) == Some(&merged) {
            continue;
        }
        out.insert(id.to_owned(), merged);
        visit(inner, merged, frame_rate, assets, out, depth + 1);
    }
}

/// The frames of the asset a time remap shows: its values are seconds.
fn remap_range(tm: &Value, frame_rate: f64) -> Option<(f64, f64)> {
    let prop = crate::model::prop(tm);
    let values: Vec<f64> = match &prop {
        crate::anim::Anim::Static(v) => v.clone(),
        crate::anim::Anim::Keyed(keys) => keys
            .iter()
            .flat_map(|k| k.start.iter().chain(k.end.iter().flatten()).copied())
            .collect(),
    };
    let max = values.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let min = values.iter().copied().fold(f64::INFINITY, f64::min);
    (min <= max).then_some((min * frame_rate, max * frame_rate))
}
