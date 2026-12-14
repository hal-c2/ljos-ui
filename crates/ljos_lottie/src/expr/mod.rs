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

use std::collections::{HashMap, HashSet, VecDeque};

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
        let closed = closed_at(root, &site.pointer);
        let Some(prop) = root.pointer_mut(&site.pointer) else {
            continue;
        };
        // A span in seconds that starts between keys repeats part of a
        // segment, which QuickJS samples exactly; without it, the loop
        // repeats from the key inside the span, the nearest the
        // keyframes come.
        let parsed = loops::parse(&site.source).filter(|l| {
            cfg!(not(feature = "expressions")) || loops::on_keys(&*prop, closed, l, frame_rate)
        });
        match parsed {
            Some(l) => {
                if let Some(baked) = loops::bake(prop, closed, &l, site.range, frame_rate) {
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

/// What the owner of the property at `pointer` says of whether an
/// outline there is closed.
fn closed_at(root: &Value, pointer: &str) -> Option<bool> {
    let (owner, key) = pointer.rsplit_once('/')?;
    crate::model::owner_closed(root.pointer(owner)?.as_object()?, key)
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
            // A layer out for the whole window is never drawn, but another
            // can still take it as its parent and move with it then.
            let local = local_range(o, range).unwrap_or_else(|| to_local(o, range));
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
/// `range` can show of it; none when the layer is out for all of them.
pub(crate) fn local_range(o: &Map<String, Value>, range: (f64, f64)) -> Option<(f64, f64)> {
    let a = range.0.max(num(o, "ip").unwrap_or(range.0));
    let b = range.1.min(num(o, "op").unwrap_or(range.1));
    // `op` is the first frame the layer is out; a window of one frame
    // shows a layer that is in at it.
    if a > b || (a == b && range.0 < range.1) {
        return None;
    }
    Some(to_local(o, (a, b)))
}

/// Frames `range` of the composition in the layer's own time.
fn to_local(o: &Map<String, Value>, range: (f64, f64)) -> (f64, f64) {
    let st = num(o, "st").unwrap_or(0.0);
    let sr = num(o, "sr").unwrap_or(1.0).max(1e-6);
    ((range.0 - st) / sr, (range.1 - st) / sr)
}

/// The frames of an asset no layer shows, from its own layers.
fn own_range(layers: &[Value]) -> (f64, f64) {
    let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY);
    for o in layers.iter().filter_map(Value::as_object) {
        lo = lo.min(num(o, "ip").unwrap_or(0.0));
        // A layer with no `op` ends where it starts, as the root's does.
        hi = hi.max(num(o, "op").or_else(|| num(o, "ip")).unwrap_or(0.0));
    }
    if lo > hi { (0.0, 0.0) } else { (lo, hi) }
}

/// How often an asset's layers are read. Only precomps that show each
/// other (an asset inside itself, started later each turn) would widen
/// its frames, and read it again, without end; the bound ends them.
const MAX_READS: usize = 16;

/// The frames of each asset's own time its precomposition layers show,
/// following them from the root down.
///
/// A worklist, not a descent per layer: an asset waits in the queue while
/// every layer that shows it widens its frames, and its own layers are
/// then read once over all of them. A file of many layers showing one
/// asset, each showing the next, reads each asset at most [`MAX_READS`] times,
/// never a walk of every path through it.
fn comp_ranges(root: &Value, frame_rate: f64) -> HashMap<String, (f64, f64)> {
    let assets: HashMap<&str, &[Value]> = comps(root)
        .into_iter()
        .filter_map(|c| Some((c.id?, c.layers)))
        .collect();
    let mut out: HashMap<String, (f64, f64)> = HashMap::new();
    let mut reads: HashMap<&str, usize> = HashMap::new();
    let mut queue: VecDeque<&str> = VecDeque::new();
    let mut queued: HashSet<&str> = HashSet::new();
    if let Some(layers) = root.get("layers").and_then(Value::as_array) {
        show(
            layers,
            root_range(root),
            frame_rate,
            &assets,
            &mut out,
            &mut queue,
            &mut queued,
        );
    }
    while let Some(id) = queue.pop_front() {
        queued.remove(id);
        let (Some(&layers), Some(&range)) = (assets.get(id), out.get(id)) else {
            continue;
        };
        let n = reads.entry(id).or_default();
        if *n >= MAX_READS {
            continue;
        }
        *n += 1;
        show(
            layers,
            range,
            frame_rate,
            &assets,
            &mut out,
            &mut queue,
            &mut queued,
        );
    }
    out
}

/// Widens the frames of each asset `layers` show over frames `range`,
/// queueing those that changed to be read in turn.
fn show<'a>(
    layers: &'a [Value],
    range: (f64, f64),
    frame_rate: f64,
    assets: &HashMap<&'a str, &'a [Value]>,
    out: &mut HashMap<String, (f64, f64)>,
    queue: &mut VecDeque<&'a str>,
    queued: &mut HashSet<&'a str>,
) {
    for o in layers.iter().filter_map(Value::as_object) {
        let Some(id) = o.get("refId").and_then(Value::as_str) else {
            continue;
        };
        if !assets.contains_key(id) {
            continue;
        }
        // A precomp layer out for the whole window shows none of its asset.
        let Some(local) = local_range(o, range) else {
            continue;
        };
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
        if queued.insert(id) {
            queue.push_back(id);
        }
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

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn a_loop_over_an_old_outline_keeps_it_closed_as_its_shape_says() {
        // An outline with no c is closed as its path shape's closed says.
        let shape = |x: f64| json!([{"v": [[x, 0], [x, 10], [x + 10.0, 10]], "i": [[0, 0], [0, 0], [0, 0]], "o": [[0, 0], [0, 0], [0, 0]]}]);
        let mut root = json!({"v": "4.4.0", "fr": 10, "ip": 0, "op": 40, "w": 100, "h": 100, "layers": [
            {"ty": 4, "nm": "Shape", "ip": 0, "op": 40, "st": 0, "ks": {}, "shapes": [
                {"ty": "sh", "nm": "Path", "closed": true, "ks": {"a": 1, "k": [
                    {"t": 0, "s": shape(0.0), "o": {"x": 0, "y": 0}, "i": {"x": 1, "y": 1}},
                    {"t": 10, "s": shape(20.0)}], "x": "loopOut('cycle')"}}]}]});
        let mut warnings = Vec::new();
        settle(&mut root, &mut warnings);
        assert!(warnings.is_empty(), "{warnings:?}");
        let ks = &root["layers"][0]["shapes"][0]["ks"];
        assert!(ks.get("x").is_none(), "{ks}");
        assert!(
            crate::model::bez_prop(ks, Some(true)).at(15.0).closed,
            "{ks}"
        );
    }

    /// `layer` with the fields of `more` added.
    fn with(mut layer: Value, more: Value) -> Value {
        if let (Some(o), Value::Object(more)) = (layer.as_object_mut(), more) {
            o.extend(more);
        }
        layer
    }

    /// A layer that shows asset `id`.
    fn precomp(id: &str, more: Value) -> Value {
        with(json!({"ty": 0, "refId": id, "ks": {}}), more)
    }

    /// A layer whose position carries an expression.
    fn moving(more: Value) -> Value {
        with(
            json!({"ty": 4, "nm": "Inner", "shapes": [],
                   "ks": {"p": {"a": 0, "k": [0, 0], "x": "[time, 0]"}}}),
            more,
        )
    }

    fn file(layers: Value, assets: Value) -> Value {
        json!({"v": "5.7.0", "fr": 10, "ip": 0, "op": 60, "w": 100, "h": 100,
               "layers": layers, "assets": assets})
    }

    fn only_site(root: &Value) -> Site {
        let mut all = sites(root, 10.0);
        assert_eq!(all.len(), 1, "{all:?}");
        all.remove(0)
    }

    #[test]
    fn an_expression_in_a_precomp_is_sampled_over_what_its_layer_shows() {
        // The precomp layer shows frames 10 to 30 of the root, starting
        // the asset at 5: the asset's frames 5 to 25.
        let root = file(
            json!([precomp("inner", json!({"ip": 10, "op": 30, "st": 5}))]),
            json!([{"id": "inner", "layers": [moving(json!({"ip": 0, "op": 100, "st": 0}))]}]),
        );
        let site = only_site(&root);
        assert_eq!(site.pointer, "/assets/0/layers/0/ks/p");
        assert_eq!(site.range, (5.0, 25.0));
    }

    #[test]
    fn a_layer_out_for_the_whole_window_is_sampled_over_the_window() {
        // Frames 80 to 100 lie past the root's 0 to 60: the layer is never
        // drawn, but a child that takes it as parent moves with it then.
        let root = file(
            json!([moving(json!({"ip": 80, "op": 100, "st": 10}))]),
            json!([]),
        );
        assert_eq!(only_site(&root).range, (-10.0, 50.0));
        // Out from frame 60 on is out for the whole of 0 to 60 as well.
        let root = file(json!([moving(json!({"ip": 60, "op": 100}))]), json!([]));
        assert_eq!(only_site(&root).range, (0.0, 60.0));
        // In for part of it, it is sampled over that part.
        let root = file(json!([moving(json!({"ip": 40, "op": 100}))]), json!([]));
        assert_eq!(only_site(&root).range, (40.0, 60.0));
    }

    #[test]
    fn a_precomp_layer_out_for_the_whole_window_shows_nothing_of_its_asset() {
        let inner = json!([{"id": "inner", "layers": [moving(json!({"ip": 0, "op": 100}))]}]);
        let shown = file(
            json!([
                precomp("inner", json!({"ip": 80, "op": 100})),
                precomp("inner", json!({"ip": 10, "op": 20}))
            ]),
            inner.clone(),
        );
        assert_eq!(only_site(&shown).range, (10.0, 20.0));
        // Shown by nobody, the asset falls back to its own layers' frames.
        let hidden = file(
            json!([precomp("inner", json!({"ip": 80, "op": 100}))]),
            inner,
        );
        assert_eq!(only_site(&hidden).range, (0.0, 100.0));
    }

    #[test]
    fn a_stretched_precomp_layer_shows_its_asset_slower() {
        let root = file(
            json!([precomp(
                "inner",
                json!({"ip": 0, "op": 40, "st": 0, "sr": 2})
            )]),
            json!([{"id": "inner", "layers": [moving(json!({"ip": 0, "op": 100}))]}]),
        );
        assert_eq!(only_site(&root).range, (0.0, 20.0));
    }

    #[test]
    fn a_time_remap_decides_the_frames_of_the_asset_shown() {
        // Seconds 0.5 to 2 of the asset, at ten frames a second.
        let tm = json!({"a": 1, "k": [{"t": 0, "s": [0.5]}, {"t": 60, "s": [2.0]}]});
        let root = file(
            json!([precomp("inner", json!({"ip": 0, "op": 60, "tm": tm}))]),
            json!([{"id": "inner", "layers": [moving(json!({"ip": 0, "op": 100}))]}]),
        );
        assert_eq!(only_site(&root).range, (5.0, 20.0));
        let held = json!({"a": 0, "k": 1.5});
        let root = file(
            json!([precomp("inner", json!({"ip": 0, "op": 60, "tm": held}))]),
            json!([{"id": "inner", "layers": [moving(json!({"ip": 0, "op": 100}))]}]),
        );
        assert_eq!(only_site(&root).range, (15.0, 15.0));
    }

    #[test]
    fn a_precomp_shown_twice_is_sampled_over_both() {
        let root = file(
            json!([
                precomp("inner", json!({"ip": 0, "op": 10, "st": 0})),
                precomp("inner", json!({"ip": 30, "op": 50, "st": 0})),
            ]),
            json!([{"id": "inner", "layers": [moving(json!({"ip": 0, "op": 100}))]}]),
        );
        assert_eq!(only_site(&root).range, (0.0, 50.0));
    }

    #[test]
    fn a_precomp_inside_a_precomp_is_followed_down() {
        let root = file(
            json!([precomp("outer", json!({"ip": 10, "op": 30, "st": 10}))]),
            json!([
                {"id": "outer", "layers": [precomp("inner", json!({"ip": 0, "op": 100, "st": -5}))]},
                {"id": "inner", "layers": [moving(json!({"ip": 0, "op": 100}))]},
            ]),
        );
        // outer shows 0 to 20; inner, started 5 before outer's 0, shows 5 to 25.
        assert_eq!(only_site(&root).range, (5.0, 25.0));
    }

    #[test]
    fn an_asset_no_layer_shows_is_sampled_over_its_own_layers() {
        let root = file(
            json!([{"ty": 3, "ks": {}}]),
            json!([{"id": "unused", "layers": [
                moving(json!({"ip": 4, "op": 12})),
                {"ty": 3, "ip": 2, "op": 8, "ks": {}},
            ]}]),
        );
        assert_eq!(only_site(&root).range, (4.0, 12.0));
        assert_eq!(own_range(&[]), (0.0, 0.0));
    }

    #[test]
    fn precomps_that_show_each_other_end() {
        // Each turn round the loop starts the asset 10 frames later, so
        // its range grows by 10 a turn until its layers have been read 16 times.
        let growing = file(
            json!([precomp("a", json!({"st": 0}))]),
            json!([{"id": "a", "layers": [precomp("a", json!({"st": -10})), moving(json!({}))]}]),
        );
        let ranges = comp_ranges(&growing, 10.0);
        assert_eq!(ranges.get("a"), Some(&(0.0, 220.0)));
        // A loop that adds nothing ends as soon as a turn changes nothing.
        let still = file(
            json!([precomp("a", json!({"st": 0}))]),
            json!([
                {"id": "a", "layers": [precomp("b", json!({"st": 0})), moving(json!({}))]},
                {"id": "b", "layers": [precomp("a", json!({"st": 0}))]},
            ]),
        );
        let ranges = comp_ranges(&still, 10.0);
        assert_eq!(ranges.get("a"), Some(&(0.0, 60.0)));
        assert_eq!(ranges.get("b"), Some(&(0.0, 60.0)));
        assert_eq!(only_site(&still).range, (0.0, 60.0));
    }

    #[test]
    fn many_layers_showing_a_chain_of_precomps_are_read_once_each() {
        // Twenty layers show each asset of a chain sixteen deep, each
        // starting it a frame later: every path through the chain is
        // 20^16 walks, but each asset waits for all of its layers and is
        // read once over them.
        let fan = |id: &str| -> Value {
            Value::Array((0..20).map(|i| precomp(id, json!({"st": -i}))).collect())
        };
        let mut assets: Vec<Value> = (0..15)
            .map(|k| json!({"id": format!("a{k}"), "layers": fan(&format!("a{}", k + 1))}))
            .collect();
        assets.push(json!({"id": "a15", "layers": [moving(json!({}))]}));
        let root = file(fan("a0"), Value::Array(assets));
        let ranges = comp_ranges(&root, 10.0);
        // Each level starts up to 19 frames earlier than the one above.
        assert_eq!(ranges.get("a0"), Some(&(0.0, 79.0)));
        assert_eq!(ranges.get("a15"), Some(&(0.0, 60.0 + 16.0 * 19.0)));
    }

    #[test]
    fn an_asset_s_layer_with_no_end_ends_where_it_starts() {
        let root = file(
            json!([{"ty": 3, "ks": {}}]),
            json!([{"id": "unused", "layers": [moving(json!({"ip": 5}))]}]),
        );
        assert_eq!(only_site(&root).range, (5.0, 5.0));
    }
}
