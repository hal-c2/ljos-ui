//! Expressions run on QuickJS, sampled once a frame into keyframes.
//!
//! The composition goes to JavaScript as its JSON with every property
//! replaced by a number; `prelude.js` builds the objects expressions
//! reach (`thisComp`, layers, effects, masks, shape contents, paths)
//! over it, and asks back for a property's own value at a frame
//! (`__raw`) and its key times (`__keys`), which the keyframe code here
//! answers exactly as drawing reads them. Each property with an
//! expression is then sampled over the frames its layer can show, and
//! the samples are written back as linear keyframes, a run of equal or
//! evenly changing values as one.
//!
//! An expression that throws, gives something that is not a value of
//! its property, or does not end in time keeps its property's own
//! value; the file still plays.

use std::cell::Cell;
use std::collections::HashMap;
use std::rc::Rc;
use std::time::{Duration, Instant};

use rquickjs::{Context, Ctx, Function, Object, Runtime};
use serde_json::{Map, Value, json};

use super::{Site, is_property, push_pointer};
use crate::anim::Anim;
use crate::expr::loops::is_path;
use crate::model::{Bez, Prop, bez_prop, prop};

const PRELUDE: &str = include_str!("prelude.js");

/// How long one property's samples may take together, and all of a
/// file's: an expression that loops forever costs a file this much once.
const PER_PROPERTY: Duration = Duration::from_millis(750);
const PER_FILE: Duration = Duration::from_secs(10);
/// The most samples one property takes; a longer layer is sampled less
/// often than once a frame.
const MAX_SAMPLES: f64 = 2000.0;

/// A property's own value, as drawing reads it.
enum Raw {
    Num {
        prop: Prop,
        spatial: bool,
    },
    Path(Anim<Bez>),
    /// A value expressions cannot reach (a text document).
    Other,
}

impl Raw {
    fn read(o: &Value) -> Raw {
        let Some(map) = o.as_object() else {
            return Raw::Other;
        };
        if is_path(map) {
            return Raw::Path(bez_prop(o));
        }
        let p = prop(o);
        let empty = match &p {
            Anim::Static(v) => v.is_empty(),
            Anim::Keyed(keys) => keys.iter().all(|k| k.start.is_empty()),
        };
        if empty {
            return Raw::Other;
        }
        let spatial = matches!(&p, Anim::Keyed(keys) if keys.iter().any(|k| k.spatial.is_some()));
        Raw::Num { prop: p, spatial }
    }

    fn dims(&self) -> usize {
        match self {
            Raw::Num { prop, .. } => prop.at(0.0).len(),
            _ => 0,
        }
    }

    /// The value at `frame` of its layer's time, flat: a path as
    /// `[closed, n, vertices…, in tangents…, out tangents…]`.
    fn at(&self, frame: f64) -> Vec<f64> {
        match self {
            Raw::Num { prop, spatial } => {
                let mut v = prop.at(frame).into_owned();
                if *spatial && v.len() >= 2 {
                    let p = prop.point(frame);
                    v[0] = p.x;
                    v[1] = p.y;
                }
                v
            }
            Raw::Path(p) => flat_path(&p.at(frame)),
            Raw::Other => Vec::new(),
        }
    }

    fn key_times(&self) -> Vec<f64> {
        match self {
            Raw::Num {
                prop: Anim::Keyed(keys),
                ..
            } => keys.iter().map(|k| k.t).collect(),
            Raw::Path(Anim::Keyed(keys)) => keys.iter().map(|k| k.t).collect(),
            _ => Vec::new(),
        }
    }
}

fn flat_path(b: &Bez) -> Vec<f64> {
    let n = b.vertices.len();
    let mut out = Vec::with_capacity(2 + 6 * n);
    out.push(if b.closed { 1.0 } else { 0.0 });
    out.push(n as f64);
    for list in [&b.vertices, &b.in_tangents, &b.out_tangents] {
        for i in 0..n {
            let p = list.get(i).copied().unwrap_or([0.0, 0.0]);
            out.extend(p);
        }
    }
    out
}

fn path_json(flat: &[f64]) -> Option<Value> {
    let n = *flat.get(1)? as usize;
    if flat.len() != 2 + 6 * n {
        return None;
    }
    let points = |from: usize| -> Vec<[f64; 2]> {
        (0..n)
            .map(|i| [flat[from + 2 * i], flat[from + 2 * i + 1]])
            .collect()
    };
    Some(json!({
        "c": flat[0] != 0.0,
        "v": points(2),
        "i": points(2 + 2 * n),
        "o": points(2 + 4 * n),
    }))
}

/// The JSON with every property replaced by `{"$p": id, …}`, and the
/// table of the properties' own values by id.
fn skeleton(
    v: &Value,
    pointer: &str,
    table: &mut Vec<Raw>,
    ids: &mut HashMap<String, usize>,
) -> Value {
    match v {
        Value::Object(o) if is_property(o) => {
            let id = table.len();
            let raw = Raw::read(v);
            let mut meta = Map::new();
            meta.insert("$p".to_owned(), json!(id));
            meta.insert("d".to_owned(), json!(raw.dims()));
            if matches!(raw, Raw::Path(_)) {
                meta.insert("path".to_owned(), json!(true));
            }
            if let Some(x) = o.get("x").and_then(Value::as_str) {
                meta.insert("x".to_owned(), json!(x));
            }
            table.push(raw);
            ids.insert(pointer.to_owned(), id);
            Value::Object(meta)
        }
        Value::Object(o) => Value::Object(
            o.iter()
                .map(|(k, child)| {
                    (
                        k.clone(),
                        skeleton(child, &push_pointer(pointer, k), table, ids),
                    )
                })
                .collect(),
        ),
        Value::Array(a) => Value::Array(
            a.iter()
                .enumerate()
                .map(|(i, child)| skeleton(child, &format!("{pointer}/{i}"), table, ids))
                .collect(),
        ),
        other => other.clone(),
    }
}

/// What sampling one property came to.
enum Outcome {
    Samples(Vec<(f64, Vec<f64>)>),
    Failed(String),
    TimedOut,
}

/// Samples every expression of `sites` and writes their values into
/// `root` as keyframes.
pub(super) fn bake(root: &mut Value, sites: &[Site], frame_rate: f64, warnings: &mut Vec<String>) {
    let mut table = Vec::new();
    let mut ids = HashMap::new();
    let skeleton = skeleton(root, "", &mut table, &mut ids);
    let table = Rc::new(table);
    let deadline = Rc::new(Cell::new(Instant::now() + PER_PROPERTY));
    let made = Runtime::new().and_then(|rt| Context::full(&rt).map(|ctx| (rt, ctx)));
    let Ok((rt, ctx)) = made else {
        warnings.push("expressions are not evaluated: QuickJS could not start".to_owned());
        return;
    };
    {
        let deadline = deadline.clone();
        rt.set_interrupt_handler(Some(Box::new(move || Instant::now() >= deadline.get())));
    }
    let results = ctx.with(|ctx| -> Result<Vec<(usize, Outcome)>, String> {
        let globals = ctx.globals();
        let raw = {
            let table = table.clone();
            Function::new(ctx.clone(), move |id: f64, frame: f64| -> Vec<f64> {
                lookup(&table, id).map(|r| r.at(frame)).unwrap_or_default()
            })
        };
        let keys = {
            let table = table.clone();
            Function::new(ctx.clone(), move |id: f64| -> Vec<f64> {
                lookup(&table, id).map(Raw::key_times).unwrap_or_default()
            })
        };
        raw.and_then(|f| globals.set("__raw", f))
            .map_err(|e| e.to_string())?;
        keys.and_then(|f| globals.set("__keys", f))
            .map_err(|e| e.to_string())?;
        deadline.set(Instant::now() + PER_FILE);
        ctx.eval::<(), _>(PRELUDE).map_err(|e| describe(&ctx, e))?;
        let init: Function = globals.get("__init").map_err(|e| e.to_string())?;
        init.call::<_, ()>((skeleton.to_string(), frame_rate))
            .map_err(|e| describe(&ctx, e))?;
        let eval: Function = globals.get("__eval").map_err(|e| e.to_string())?;
        let file_end = Instant::now() + PER_FILE;
        let mut out = Vec::new();
        for (i, site) in sites.iter().enumerate() {
            let Some(&id) = ids.get(&site.pointer) else {
                continue;
            };
            if matches!(table[id], Raw::Other) {
                out.push((
                    i,
                    Outcome::Failed("its property is not a number, a list or a path".to_owned()),
                ));
                continue;
            }
            if Instant::now() >= file_end {
                out.push((i, Outcome::TimedOut));
                continue;
            }
            deadline.set((Instant::now() + PER_PROPERTY).min(file_end));
            out.push((i, sample(&ctx, &eval, id, site.range, &deadline)));
        }
        Ok(out)
    });
    let results = match results {
        Ok(r) => r,
        Err(e) => {
            warnings.push(format!("expressions are not evaluated: {e}"));
            return;
        }
    };
    let mut late = 0;
    for (i, outcome) in results {
        let site = &sites[i];
        match outcome {
            Outcome::Samples(samples) => {
                let path = matches!(
                    ids.get(&site.pointer).map(|&id| &table[id]),
                    Some(Raw::Path(_))
                );
                let Some(prop) = root.pointer_mut(&site.pointer) else {
                    continue;
                };
                match keyframes(&samples, path) {
                    Some(k) => {
                        if let Some(o) = prop.as_object_mut() {
                            o.remove("x");
                            o.insert("a".to_owned(), json!(k.0));
                            o.insert("k".to_owned(), k.1);
                        }
                    }
                    None => warnings.push(format!(
                        "expression on {} gave a value its property cannot take; it keeps its own value",
                        site.label
                    )),
                }
            }
            Outcome::Failed(why) => warnings.push(format!(
                "expression on {} failed: {why}; it keeps its own value",
                site.label
            )),
            Outcome::TimedOut => late += 1,
        }
    }
    if late > 0 {
        warnings.push(format!(
            "{late} expression(s) did not end in time; each keeps its property's own value"
        ));
    }
}

fn lookup(table: &[Raw], id: f64) -> Option<&Raw> {
    if id < 0.0 || !id.is_finite() {
        return None;
    }
    table.get(id as usize)
}

/// The frames of `range` to sample: once a frame, or evenly spread when
/// that is too many, always with both ends.
fn frames(range: (f64, f64)) -> Vec<f64> {
    let (lo, hi) = range;
    if hi - lo <= 0.0 {
        return vec![lo];
    }
    let step = ((hi - lo) / MAX_SAMPLES).max(1.0);
    let count = ((hi - lo) / step).floor() as usize;
    let mut out: Vec<f64> = (0..=count).map(|i| lo + i as f64 * step).collect();
    if out.last().is_some_and(|l| hi - l > 1e-9) {
        out.push(hi);
    }
    out
}

fn sample<'js>(
    ctx: &Ctx<'js>,
    eval: &Function<'js>,
    id: usize,
    range: (f64, f64),
    deadline: &Cell<Instant>,
) -> Outcome {
    let mut samples = Vec::new();
    for frame in frames(range) {
        match eval.call::<_, Vec<f64>>((id as f64, frame)) {
            Ok(v) if v.iter().all(|n| n.is_finite()) => samples.push((frame, v)),
            Ok(_) => return Outcome::Failed("it gave a number that is not finite".to_owned()),
            Err(e) => {
                if Instant::now() >= deadline.get() {
                    // The interrupt's exception, which no `catch` stops.
                    let _ = ctx.catch();
                    return Outcome::TimedOut;
                }
                return Outcome::Failed(describe(ctx, e));
            }
        }
    }
    Outcome::Samples(samples)
}

/// What a failed call threw, as a sentence.
fn describe(ctx: &Ctx<'_>, error: rquickjs::Error) -> String {
    if !matches!(error, rquickjs::Error::Exception) {
        return error.to_string();
    }
    let thrown = ctx.catch();
    if let Some(e) = thrown.as_exception() {
        let message = e.message().unwrap_or_default();
        let name = e
            .as_object()
            .get::<_, String>("name")
            .unwrap_or_else(|_| "Error".to_owned());
        return format!("{name}: {message}");
    }
    match thrown.as_object().map(Object::clone) {
        Some(o) => o
            .get::<_, String>("message")
            .unwrap_or_else(|_| "it threw".to_owned()),
        None => thrown
            .as_string()
            .and_then(|s| s.to_string().ok())
            .unwrap_or_else(|| format!("it threw {:?}", thrown.type_of())),
    }
}

/// Samples as a property: `(animated, k)`, one value when they are all
/// the same, else linear keyframes with the samples that lie on the line
/// between their neighbours left out.
fn keyframes(samples: &[(f64, Vec<f64>)], path: bool) -> Option<(u8, Value)> {
    let first = samples.first()?;
    let len = first.1.len();
    if len == 0 || samples.iter().any(|s| s.1.len() != len) {
        return None;
    }
    let value = |v: &[f64]| -> Option<Value> { if path { path_json(v) } else { Some(json!(v)) } };
    if samples.iter().all(|s| s.1 == first.1) {
        return Some((0, value(&first.1)?));
    }
    let mut kept: Vec<usize> = vec![0];
    for i in 1..samples.len() - 1 {
        let (a, b, c) = (&samples[*kept.last()?], &samples[i], &samples[i + 1]);
        let u = (b.0 - a.0) / (c.0 - a.0);
        let on_line =
            b.1.iter()
                .zip(a.1.iter().zip(&c.1))
                .all(|(v, (x, y))| (x + (y - x) * u - v).abs() <= 1e-6 * (1.0 + v.abs()));
        if !on_line {
            kept.push(i);
        }
    }
    kept.push(samples.len() - 1);
    let keys = kept
        .into_iter()
        .map(|i| {
            let (t, v) = &samples[i];
            let s = if path { json!([value(v)?]) } else { json!(v) };
            Some(json!({"t": t, "s": s}))
        })
        .collect::<Option<Vec<_>>>()?;
    Some((1, Value::Array(keys)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::parse;

    fn layer_position(file: &str, frame: f64) -> (f64, f64, Vec<String>) {
        let c = parse(file.as_bytes()).expect("a composition");
        let l = &c.layers[0];
        let crate::model::Position::Joined(p) = &l.transform.position else {
            panic!("a joined position");
        };
        let at = p.point(frame);
        (at.x, at.y, c.warnings.clone())
    }

    fn file(position: &str, more: &str) -> String {
        format!(
            r#"{{"v":"5.7.0","fr":10,"ip":0,"op":40,"w":100,"h":100,"layers":[
            {{"ty":4,"nm":"Mover","ind":1,"ip":0,"op":40,"st":0,"ks":{{"p":{position}}},"shapes":[]}}{more}]}}"#
        )
    }

    #[test]
    fn an_expression_follows_time() {
        let f = file(
            r#"{"a":0,"k":[10,50],"x":"var $bm_rt;\n$bm_rt = [value[0] + time * 60, value[1]];"}"#,
            "",
        );
        let (x, y, _) = layer_position(&f, 5.0);
        assert!(
            (x - 40.0).abs() < 1e-6 && (y - 50.0).abs() < 1e-6,
            "{x} {y}"
        );
    }

    #[test]
    fn an_expression_without_bm_rt_gives_its_last_value() {
        let f = file(r#"{"a":0,"k":[10,50],"x":"[20 + 10, value[1]]"}"#, "");
        let (x, _, _) = layer_position(&f, 3.0);
        assert!((x - 30.0).abs() < 1e-6, "{x}");
    }

    #[test]
    fn another_layer_is_followed_through_its_transform() {
        let f = file(
            r#"{"a":0,"k":[0,0],"x":"var $bm_rt;\n$bm_rt = thisComp.layer('Leader').toComp([5, 0]);"}"#,
            r#",{"ty":3,"nm":"Leader","ind":2,"ip":0,"op":40,"st":0,"ks":{
                "p":{"a":1,"k":[{"t":0,"s":[10,20]},{"t":10,"s":[30,20]}]},
                "r":{"a":0,"k":90},"s":{"a":0,"k":[200,200]}}}"#,
        );
        // At frame 5 the leader is at (20, 20), turned a quarter and
        // doubled: its (5, 0) is 10 below it.
        let (x, y, _) = layer_position(&f, 5.0);
        assert!(
            (x - 20.0).abs() < 1e-6 && (y - 30.0).abs() < 1e-6,
            "{x} {y}"
        );
    }

    #[test]
    fn a_failing_expression_keeps_the_value_and_says_why() {
        let f = file(
            r#"{"a":0,"k":[30,50],"x":"var $bm_rt;\n$bm_rt = thisComp.layer('Nowhere').transform.position;"}"#,
            "",
        );
        let (x, _, warnings) = layer_position(&f, 5.0);
        assert_eq!(x, 30.0);
        assert!(
            warnings
                .iter()
                .any(|w| w.contains("expression") && w.contains("Nowhere")),
            "{warnings:?}"
        );
    }

    #[test]
    fn an_endless_expression_is_stopped() {
        let f = file(r#"{"a":0,"k":[30,50],"x":"while (true) {}"}"#, "");
        let started = Instant::now();
        let (x, _, warnings) = layer_position(&f, 5.0);
        assert_eq!(x, 30.0);
        assert!(started.elapsed() < PER_PROPERTY * 4);
        assert!(
            warnings.iter().any(|w| w.contains("in time")),
            "{warnings:?}"
        );
    }

    #[test]
    fn a_point_on_a_path_is_found_by_its_length() {
        let f = file(
            r#"{"a":0,"k":[0,0],"x":"var track = thisComp.layer('Track'); $bm_rt = track.toComp(track.content('Line').path.pointOnPath(0.25));"}"#,
            r#",{"ty":4,"nm":"Track","ind":2,"ip":0,"op":40,"st":0,"ks":{"p":{"a":0,"k":[0,20]}},"shapes":[
                {"ty":"sh","nm":"Line","ks":{"a":0,"k":{"c":false,"v":[[10,30],[90,30]],"i":[[0,0],[0,0]],"o":[[0,0],[0,0]]}}}]}"#,
        );
        let (x, y, _) = layer_position(&f, 0.0);
        assert!(
            (x - 30.0).abs() < 1e-3 && (y - 50.0).abs() < 1e-3,
            "{x} {y}"
        );
    }

    #[test]
    fn an_effect_and_a_conditional_loop_are_read() {
        let f = file(
            r#"{"a":1,"k":[{"t":0,"s":[10,50]},{"t":10,"s":[40,50]}],"x":"var $bm_rt;\nif (thisLayer.effect('Switch')('Checkbox') == true && thisProperty.numKeys > 1) { $bm_rt = thisProperty.loopOut('cycle'); } else { $bm_rt = value; }"}"#,
            "",
        )
        .replace(
            r#""shapes":[]"#,
            r#""shapes":[],"ef":[{"ty":5,"nm":"Switch","mn":"ADBE Checkbox Control","ef":[{"ty":4,"nm":"Checkbox","mn":"ADBE Checkbox Control-0001","v":{"a":0,"k":1}}]}]"#,
        );
        let (x, _, w) = layer_position(&f, 13.0);
        assert!((x - 19.0).abs() < 1e-6, "{x} {w:?}");
    }

    #[test]
    fn samples_on_a_line_are_one_key_each_end() {
        let samples: Vec<(f64, Vec<f64>)> = (0..=10)
            .map(|i| (f64::from(i), vec![f64::from(i) * 2.0]))
            .collect();
        let (a, k) = keyframes(&samples, false).unwrap();
        assert_eq!(a, 1);
        assert_eq!(k.as_array().unwrap().len(), 2);
        let same: Vec<(f64, Vec<f64>)> = (0..=10).map(|i| (f64::from(i), vec![3.0])).collect();
        assert_eq!(keyframes(&same, false), Some((0, json!([3.0]))));
    }
}
