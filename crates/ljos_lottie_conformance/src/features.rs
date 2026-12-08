//! Which parts of the Lottie format a file uses, read from its JSON.
//!
//! A file counts towards every feature it uses, so the table says, per
//! feature, how many of the files that need it are drawn right. The same
//! reading over a large corpus says which features most files need, which is
//! the order failures are worth fixing in.

use std::collections::BTreeSet;

use serde_json::{Map, Value};

/// One part of the format. The names are the ones `--feature` takes and the
/// table prints.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Feature {
    ShapeLayer,
    SolidLayer,
    NullLayer,
    Precomp,
    ImageLayer,
    TextLayer,
    Rectangle,
    Ellipse,
    Polystar,
    Path,
    Group,
    Fill,
    Stroke,
    Dashes,
    GradientFill,
    GradientStroke,
    EvenOdd,
    TrimPaths,
    RoundCorners,
    MergePaths,
    OffsetPath,
    PuckerBloat,
    ZigZag,
    Twist,
    Repeater,
    Masks,
    Mattes,
    Parenting,
    TimeRemap,
    TimeStretch,
    BlendModes,
    Skew,
    AutoOrient,
    ThreeD,
    Effects,
    LayerStyles,
    Expressions,
    Animated,
    HoldKeyframes,
    MotionPaths,
    Markers,
    Slots,
}

impl Feature {
    pub const ALL: [Feature; 42] = [
        Feature::ShapeLayer,
        Feature::SolidLayer,
        Feature::NullLayer,
        Feature::Precomp,
        Feature::ImageLayer,
        Feature::TextLayer,
        Feature::Rectangle,
        Feature::Ellipse,
        Feature::Polystar,
        Feature::Path,
        Feature::Group,
        Feature::Fill,
        Feature::Stroke,
        Feature::Dashes,
        Feature::GradientFill,
        Feature::GradientStroke,
        Feature::EvenOdd,
        Feature::TrimPaths,
        Feature::RoundCorners,
        Feature::MergePaths,
        Feature::OffsetPath,
        Feature::PuckerBloat,
        Feature::ZigZag,
        Feature::Twist,
        Feature::Repeater,
        Feature::Masks,
        Feature::Mattes,
        Feature::Parenting,
        Feature::TimeRemap,
        Feature::TimeStretch,
        Feature::BlendModes,
        Feature::Skew,
        Feature::AutoOrient,
        Feature::ThreeD,
        Feature::Effects,
        Feature::LayerStyles,
        Feature::Expressions,
        Feature::Animated,
        Feature::HoldKeyframes,
        Feature::MotionPaths,
        Feature::Markers,
        Feature::Slots,
    ];

    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Feature::ShapeLayer => "shape-layer",
            Feature::SolidLayer => "solid-layer",
            Feature::NullLayer => "null-layer",
            Feature::Precomp => "precomp",
            Feature::ImageLayer => "image-layer",
            Feature::TextLayer => "text-layer",
            Feature::Rectangle => "rectangle",
            Feature::Ellipse => "ellipse",
            Feature::Polystar => "polystar",
            Feature::Path => "path",
            Feature::Group => "group",
            Feature::Fill => "fill",
            Feature::Stroke => "stroke",
            Feature::Dashes => "dashes",
            Feature::GradientFill => "gradient-fill",
            Feature::GradientStroke => "gradient-stroke",
            Feature::EvenOdd => "even-odd",
            Feature::TrimPaths => "trim-paths",
            Feature::RoundCorners => "round-corners",
            Feature::MergePaths => "merge-paths",
            Feature::OffsetPath => "offset-path",
            Feature::PuckerBloat => "pucker-bloat",
            Feature::ZigZag => "zig-zag",
            Feature::Twist => "twist",
            Feature::Repeater => "repeater",
            Feature::Masks => "masks",
            Feature::Mattes => "mattes",
            Feature::Parenting => "parenting",
            Feature::TimeRemap => "time-remap",
            Feature::TimeStretch => "time-stretch",
            Feature::BlendModes => "blend-modes",
            Feature::Skew => "skew",
            Feature::AutoOrient => "auto-orient",
            Feature::ThreeD => "3d",
            Feature::Effects => "effects",
            Feature::LayerStyles => "layer-styles",
            Feature::Expressions => "expressions",
            Feature::Animated => "animated",
            Feature::HoldKeyframes => "hold-keyframes",
            Feature::MotionPaths => "motion-paths",
            Feature::Markers => "markers",
            Feature::Slots => "slots",
        }
    }

    #[must_use]
    pub fn named(name: &str) -> Option<Feature> {
        Feature::ALL.into_iter().find(|f| f.name() == name)
    }
}

/// The features `json` uses. Anything that is not a Lottie object uses none.
#[must_use]
pub fn of(json: &Value) -> BTreeSet<Feature> {
    let mut found = BTreeSet::new();
    let Some(root) = json.as_object() else {
        return found;
    };
    if root
        .get("markers")
        .and_then(Value::as_array)
        .is_some_and(|m| !m.is_empty())
    {
        found.insert(Feature::Markers);
    }
    layers(root.get("layers"), &mut found);
    for asset in root
        .get("assets")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        layers(asset.get("layers"), &mut found);
    }
    properties(json, &mut found);
    found
}

fn number(o: &Map<String, Value>, key: &str) -> Option<f64> {
    o.get(key).and_then(Value::as_f64)
}

fn non_empty(o: &Map<String, Value>, key: &str) -> bool {
    o.get(key)
        .and_then(Value::as_array)
        .is_some_and(|a| !a.is_empty())
}

fn layers(list: Option<&Value>, found: &mut BTreeSet<Feature>) {
    for layer in list
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_object)
    {
        let kind = match number(layer, "ty").map(|t| t as i64) {
            Some(0) => Some(Feature::Precomp),
            Some(1) => Some(Feature::SolidLayer),
            Some(2) => Some(Feature::ImageLayer),
            Some(3) => Some(Feature::NullLayer),
            Some(4) => Some(Feature::ShapeLayer),
            Some(5) => Some(Feature::TextLayer),
            _ => None,
        };
        found.extend(kind);
        if non_empty(layer, "masksProperties") {
            found.insert(Feature::Masks);
        }
        if layer.contains_key("tt") {
            found.insert(Feature::Mattes);
        }
        if layer.contains_key("parent") {
            found.insert(Feature::Parenting);
        }
        if layer.contains_key("tm") {
            found.insert(Feature::TimeRemap);
        }
        if number(layer, "sr").is_some_and(|s| s != 1.0) {
            found.insert(Feature::TimeStretch);
        }
        if number(layer, "bm").is_some_and(|b| b != 0.0) {
            found.insert(Feature::BlendModes);
        }
        if number(layer, "ddd").is_some_and(|d| d != 0.0) {
            found.insert(Feature::ThreeD);
        }
        if number(layer, "ao").is_some_and(|a| a != 0.0) {
            found.insert(Feature::AutoOrient);
        }
        if non_empty(layer, "ef") {
            found.insert(Feature::Effects);
        }
        if non_empty(layer, "sy") {
            found.insert(Feature::LayerStyles);
        }
        if let Some(ks) = layer.get("ks").and_then(Value::as_object) {
            transform(ks, found);
        }
        shapes(layer.get("shapes"), found);
    }
}

fn transform(ks: &Map<String, Value>, found: &mut BTreeSet<Feature>) {
    let skewed = ks.get("sk").is_some_and(|sk| {
        sk.get("a").and_then(Value::as_f64) == Some(1.0)
            || sk
                .get("k")
                .and_then(Value::as_f64)
                .is_some_and(|k| k != 0.0)
    });
    if skewed {
        found.insert(Feature::Skew);
    }
}

fn shapes(list: Option<&Value>, found: &mut BTreeSet<Feature>) {
    for shape in list
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_object)
    {
        let kind = match shape.get("ty").and_then(Value::as_str).unwrap_or_default() {
            "rc" => Some(Feature::Rectangle),
            "el" => Some(Feature::Ellipse),
            "sr" => Some(Feature::Polystar),
            "sh" => Some(Feature::Path),
            "gr" => Some(Feature::Group),
            "fl" => Some(Feature::Fill),
            "st" => Some(Feature::Stroke),
            "gf" => Some(Feature::GradientFill),
            "gs" => Some(Feature::GradientStroke),
            "tm" => Some(Feature::TrimPaths),
            "rd" => Some(Feature::RoundCorners),
            "mm" => Some(Feature::MergePaths),
            "op" => Some(Feature::OffsetPath),
            "pb" => Some(Feature::PuckerBloat),
            "zz" => Some(Feature::ZigZag),
            "tw" => Some(Feature::Twist),
            "rp" => Some(Feature::Repeater),
            _ => None,
        };
        found.extend(kind);
        if non_empty(shape, "d") {
            found.insert(Feature::Dashes);
        }
        if number(shape, "r") == Some(2.0) {
            found.insert(Feature::EvenOdd);
        }
        if number(shape, "bm").is_some_and(|b| b != 0.0) {
            found.insert(Feature::BlendModes);
        }
        if shape.get("ty").and_then(Value::as_str) == Some("tr") {
            transform(shape, found);
        }
        shapes(shape.get("it"), found);
    }
}

/// Animated properties, keyframe kinds, expressions and slots, wherever a
/// property sits.
fn properties(json: &Value, found: &mut BTreeSet<Feature>) {
    match json {
        Value::Object(o) => {
            if o.contains_key("k") {
                if o.get("x").is_some_and(Value::is_string) {
                    found.insert(Feature::Expressions);
                }
                if o.contains_key("sid") {
                    found.insert(Feature::Slots);
                }
                if number(o, "a") == Some(1.0) {
                    found.insert(Feature::Animated);
                    let keys = o.get("k").and_then(Value::as_array);
                    for key in keys.into_iter().flatten().filter_map(Value::as_object) {
                        if number(key, "h") == Some(1.0) {
                            found.insert(Feature::HoldKeyframes);
                        }
                        let curved = |name| {
                            key.get(name)
                                .and_then(Value::as_array)
                                .is_some_and(|v| v.iter().any(|c| c.as_f64() != Some(0.0)))
                        };
                        if curved("ti") || curved("to") {
                            found.insert(Feature::MotionPaths);
                        }
                    }
                }
            }
            for value in o.values() {
                properties(value, found);
            }
        }
        Value::Array(a) => {
            for value in a {
                properties(value, found);
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_name_reads_back() {
        for f in Feature::ALL {
            assert_eq!(Feature::named(f.name()), Some(f));
        }
    }

    #[test]
    fn a_masked_rectangle_in_a_precomp() {
        let json: Value = serde_json::from_str(
            r#"{"w":10,"h":10,"layers":[{"ty":0,"refId":"a","masksProperties":[{}]}],
                "assets":[{"id":"a","layers":[{"ty":4,"shapes":[{"ty":"gr","it":[
                  {"ty":"rc"},{"ty":"fl","r":2},{"ty":"tr","sk":{"a":0,"k":5}}]}]}]}]}"#,
        )
        .unwrap();
        let got: Vec<_> = of(&json).into_iter().map(Feature::name).collect();
        assert_eq!(
            got,
            [
                "shape-layer",
                "precomp",
                "rectangle",
                "group",
                "fill",
                "even-odd",
                "masks",
                "skew"
            ]
        );
    }

    #[test]
    fn keyframes_holds_paths_and_expressions() {
        let json: Value = serde_json::from_str(
            r#"{"layers":[{"ty":4,"ks":{"p":{"a":1,"x":"wiggle(1,2)","k":[
                {"t":0,"s":[0,0],"h":1,"to":[3,0],"ti":[0,0]}]}}}]}"#,
        )
        .unwrap();
        let got: Vec<_> = of(&json).into_iter().map(Feature::name).collect();
        assert_eq!(
            got,
            [
                "shape-layer",
                "expressions",
                "animated",
                "hold-keyframes",
                "motion-paths"
            ]
        );
    }
}
