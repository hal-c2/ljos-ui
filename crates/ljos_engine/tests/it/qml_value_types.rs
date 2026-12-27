//! `point`, `size`, `rect`, the vectors, `quaternion` and `font` in JS:
//! values that compare by what they hold, print as Qt prints them, and
//! whose members can be written where the value sits in a property. The
//! expected values are what qml6 6.11.2 gives for the same QML.

use crate::support;

use std::sync::Arc;

use ljos_engine::{Atom, Font, OverrideContent, RestoreMode, TypeTag, Value, Vector3d};
use support::engine;

#[test]
fn equal_values_are_the_same_value() {
    let h = engine();
    let root = h.load(
        r##"import QtQuick
Item {
  property rect area: Qt.rect(1, 2, 3, 4)
  property var kept: Qt.size(5, 6)
  property bool strict: area === Qt.rect(1, 2, 3, 4)
  property bool untyped: kept === Qt.size(5, 6)
  property bool other: area == Qt.rect(1, 2, 3, 5)
  property bool kinds: Qt.point(1, 2) == Qt.vector2d(1, 2)
  property int found: [Qt.point(0, 0), Qt.vector3d(1, 2, 3)].indexOf(Qt.vector3d(1, 2, 3))
  property bool asText: area == "QRectF(1, 2, 3, 4)"
  property bool fonts: Qt.font({ family: "Arial" }) === Qt.font({ family: "Arial" })
}
"##,
    );
    for (prop, want) in [
        ("strict", true),
        ("untyped", true),
        ("other", false),
        ("kinds", false),
        ("asText", true),
        ("fonts", true),
    ] {
        assert_eq!(h.get(root, prop), Value::Bool(want), "{prop}");
    }
    assert_eq!(h.num(root, "found"), 1.0);
    // A `var` keeps the value itself, not a JS object that happens to
    // look like one.
    assert_eq!(h.get(root, "kept"), Value::size(5.0, 6.0));
    assert!(h.warnings().is_empty(), "{:?}", h.warnings());
}

#[test]
fn values_print_the_same_from_js_and_from_the_engine() {
    let h = engine();
    let root = h.load(
        r##"import QtQuick
Item {
  property point spot: Qt.point(1234567.891, 0.000001234)
  property rect area: Qt.rect(0.3, 1e-7, 100000.5, 1e6)
  property vector3d vector: Qt.vector3d(0.1, 1 / 3, 12345678)
  property quaternion turn: Qt.quaternion(1, 2, 3, 4)
  property font face: Qt.font({ family: "Arial", pointSize: 10, bold: true, letterSpacing: 2 })
  property var texts: ["" + spot, "" + area, "" + vector, "" + turn, "" + face]
  property string members: Object.keys(area).join()
}
"##,
    );
    let want = [
        ("spot", "QPointF(1.23457e+06, 1.234e-06)"),
        ("area", "QRectF(0.3, 1e-07, 100001, 1e+06)"),
        ("vector", "QVector3D(0.1, 0.333333, 1.23457e+07)"),
        ("turn", "QQuaternion(1, 2, 3, 4)"),
        (
            "face",
            "QFont(Arial,10,-1,5,700,0,0,0,0,0,0,1,2,0,0,1,,0,0)",
        ),
    ];
    let Value::List(texts) = h.get(root, "texts") else {
        panic!("texts is a list");
    };
    for (i, (prop, text)) in want.iter().enumerate() {
        assert_eq!(h.get(root, prop).to_js_string().as_str(), *text, "{prop}");
        assert_eq!(texts[i].to_js_string().as_str(), *text, "{prop} in JS");
    }
    assert_eq!(
        h.get(root, "members").to_js_string().as_str(),
        "x,y,width,height,left,right,top,bottom"
    );
}

#[test]
fn writing_a_member_writes_the_property() {
    let h = engine();
    let root = h.load(
        r##"import QtQuick
Item {
  id: root
  property int wide: 10
  property rect area: Qt.rect(1, 2, wide, 4)
  property font face: Qt.font({ family: "Arial", pixelSize: 12 })
  property int changes: 0
  onAreaChanged: changes++
  property var seen: []
  function move() { changes = 0; area.x = 5; root.area.y += 10 }
  function stay() { area.x = 5; area.nothing = 1 }
  function count() { seen = [area.height++, ++area.height, (area.width = "7")] }
  function embolden() { face.bold = true; face.pixelSize = 30 }
  function local() {
    var kept = area
    kept.x = 100
    var list = [Qt.point(1, 2)]
    list[0].y = 9
    return kept + " " + list[0] + " " + area
  }
}
"##,
    );
    h.engine.invoke_by_name(root, "move", &[]).unwrap();
    assert_eq!(h.get(root, "area"), Value::rect(5.0, 12.0, 10.0, 4.0));
    assert_eq!(h.num(root, "changes"), 2.0);
    // The write took the binding off, as any write from JS does.
    h.set(root, "wide", Value::Int(20));
    assert_eq!(h.get(root, "area"), Value::rect(5.0, 12.0, 10.0, 4.0));
    h.engine.invoke_by_name(root, "stay", &[]).unwrap();
    assert_eq!(h.num(root, "changes"), 2.0);
    h.engine.invoke_by_name(root, "count", &[]).unwrap();
    assert_eq!(h.get(root, "area"), Value::rect(5.0, 12.0, 7.0, 6.0));
    // A list is equal only to itself, so its items are compared.
    let Value::List(seen) = h.get(root, "seen") else {
        panic!("seen is a list");
    };
    assert_eq!(
        seen.iter().map(Value::to_js_string).collect::<Vec<_>>(),
        ["4", "6", "7"]
    );
    h.engine.invoke_by_name(root, "embolden", &[]).unwrap();
    let Value::Font(face) = h.get(root, "face") else {
        panic!("face is a font");
    };
    assert_eq!((face.weight, face.pixel_size), (700, 30));
    // A variable read from a property keeps where it was read from, as in
    // Qt 6 (features/language/value-types-in-variables.feature): changing
    // it writes the property too.
    let out = h.engine.invoke_by_name(root, "local", &[]).unwrap();
    assert_eq!(
        out.to_js_string().as_str(),
        "QRectF(100, 12, 7, 6) QPointF(1, 9) QRectF(100, 12, 7, 6)"
    );
    assert!(h.warnings().is_empty(), "{:?}", h.warnings());
}

#[test]
fn vectors_are_single_precision_and_do_arithmetic() {
    let h = engine();
    let root = h.load(
        r##"import QtQuick
Item {
  property vector3d v: Qt.vector3d(0.1, 2, 3)
  property real tenth: v.x
  property vector3d sum: Qt.vector3d(1, 2, 3).plus(Qt.vector3d(1, 1, 1)).times(2)
  property real length: Qt.vector3d(1, 2, 3).length()
  property vector3d cross: Qt.vector3d(1, 0, 0).crossProduct(Qt.vector3d(0, 1, 0))
  property vector2d cut: Qt.vector3d(1, 2, 3).toVector2d()
  property bool near: Qt.vector3d(1, 2, 3).fuzzyEquals(Qt.vector3d(1, 2, 3.00001))
  property bool far: Qt.vector3d(1, 2, 3).fuzzyEquals(Qt.vector3d(1, 2, 3.0001))
}
"##,
    );
    assert_eq!(h.num(root, "tenth"), f64::from(0.1_f32));
    assert_eq!(
        h.get(root, "sum"),
        Value::Vector3d(Vector3d {
            x: 4.0,
            y: 6.0,
            z: 8.0
        })
    );
    // One step below the nearest single to the square root of 14: what
    // qml6 gives.
    assert_eq!(h.num(root, "length"), 3.741_657_257_080_078);
    assert_eq!(h.get(root, "cross"), Value::vector3d(0.0, 0.0, 1.0));
    assert_eq!(h.get(root, "cut"), Value::vector2d(1.0, 2.0));
    assert_eq!(h.get(root, "near"), Value::Bool(true));
    assert_eq!(h.get(root, "far"), Value::Bool(false));
    assert!(h.warnings().is_empty(), "{:?}", h.warnings());
}

#[test]
fn the_makers_count_their_arguments() {
    let h = engine();
    let root = h.load(
        r##"import QtQuick
Item {
  property var few: Qt.rect(1, 2, 3)
  property var many: Qt.point(1, 2, 3)
  property var face: Qt.font({ colour: 1 })
}
"##,
    );
    for prop in ["few", "many", "face"] {
        assert_eq!(h.get(root, prop), Value::Undefined, "{prop}");
    }
    let warnings = h.warnings().join("\n");
    assert!(warnings.contains("Insufficient arguments"), "{warnings}");
    assert!(warnings.contains("Too many arguments"), "{warnings}");
    assert!(
        warnings.contains("no valid font subproperties specified"),
        "{warnings}"
    );
}

/// What Qt 6.11.2 draws is in `features/text/font-capitalization.feature`.
#[test]
fn a_font_draws_the_letters_its_capitalization_asks_for() {
    let drawn = |capitalization: i32, text: &str| {
        let font = Font {
            capitalization,
            ..Font::default()
        };
        font.drawn(text).into_owned()
    };
    assert_eq!(drawn(Font::MIXED_CASE, "hello wORLD"), "hello wORLD");
    assert_eq!(drawn(Font::ALL_UPPERCASE, "hello wORLD"), "HELLO WORLD");
    assert_eq!(drawn(Font::ALL_LOWERCASE, "hello wORLD"), "hello world");
    assert_eq!(drawn(Font::CAPITALIZE, "hello wORLD"), "Hello WORLD");
    // A letter whose capital is two letters stays, so that a position in
    // the text is the same position in what is drawn.
    assert_eq!(drawn(Font::ALL_UPPERCASE, "straße"), "STRAßE");
    // Small capitals are stored and not drawn.
    assert_eq!(drawn(Font::SMALL_CAPS, "hello"), "hello");
    // Text that needs no change is not copied.
    assert!(matches!(
        Font::default().drawn("hello"),
        std::borrow::Cow::Borrowed(_)
    ));
}

/// A theme switch writes a member back and forth, and a value keeps the
/// answer it last gave. What each write leaves is still the value the
/// members say, whatever was written before it.
#[test]
fn a_member_written_back_and_forth_leaves_the_value_it_says() {
    let h = engine();
    let root = h.load(
        r##"import QtQuick
Item {
  property font face: Qt.font({ family: "Arial", pixelSize: 12 })
  property point spot: Qt.point(1, 2)
  property var seen: []
  Component.onCompleted: {
    var out = []
    for (var i = 0; i < 4; ++i) {
      face.bold = (i & 1) == 0
      out.push(face.bold + "/" + face.pixelSize)
      face.pixelSize = 12 + (i & 1)
      out.push(face.bold + "/" + face.pixelSize)
    }
    var first = spot
    spot.x = 5
    spot.x = 1
    out.push(spot === first, spot.x)
    seen = out
  }
}
"##,
    );
    let seen = h.get(root, "seen").to_js_string();
    assert_eq!(
        seen.as_str(),
        "true/12,true/12,false/12,false/13,true/13,true/12,false/12,false/13,true,1"
    );
    assert!(h.warnings().is_empty(), "{:?}", h.warnings());
}

/// A member bound over an override's value lets go of the override as it
/// runs. The font's own members are what is there again, though the run still
/// holds those it was one of: a member written next leaves the others bound.
#[test]
fn a_member_that_lets_go_of_its_override_leaves_the_fonts_own_bound() {
    let h = engine();
    let root = h.load(
        r##"import QtQuick
Item {
  id: root
  property int size: 12
  Item {
    id: label
    objectName: "label"
    property font font
    font.pixelSize: root.size
    property alias bold: label.font.bold
  }
  function writeIt() { label.bold = true }
  readonly property string is: [label.font.pixelSize, label.font.bold].join()
}
"##,
    );
    let e = &h.engine;
    let is = || h.get(root, "is").to_js_string();
    let label = h.find(root, "label");
    let font = e.property_index(label, "font").unwrap();
    let bold = e.property_index(label, "bold").unwrap();
    let id = e
        .push_override_to_let_go(
            label,
            font,
            OverrideContent::Value(Value::Font(Font::default().into())),
        )
        .unwrap();
    e.bind(label, bold, move |e| {
        e.let_go_override(label, font, id, RestoreMode::BindingOrValue)
            .unwrap();
        Value::Bool(true)
    })
    .unwrap();
    h.get(label, "font");
    assert_eq!(is(), "12,false");
    e.invoke_by_name(root, "writeIt", &[]).unwrap();
    assert_eq!(is(), "12,true");
    h.set(root, "size", Value::Int(24));
    assert_eq!(is(), "24,true");
    assert!(h.warnings().is_empty(), "{:?}", h.warnings());
}

/// A cover shows a font over one whose members are bound. What a script
/// gives another member meanwhile goes on the covered font and is seen once
/// the cover is off, and the members there go on following.
#[test]
fn a_member_given_under_a_cover_leaves_the_others_bound() {
    let h = engine();
    for give in ["bindIt", "writeIt"] {
        let root = h.load(
            r##"import QtQuick
Item {
  id: root
  property int size: 12
  property bool on: true
  Item {
    id: label
    objectName: "label"
    property font font
    font.pixelSize: root.size
    font.italic: root.on
    property alias bold: label.font.bold
  }
  function bindIt() { label.bold = Qt.binding(() => root.on) }
  function writeIt() { label.bold = true }
  readonly property string is: [label.font.pixelSize, label.font.italic, label.font.bold].join()
}
"##,
        );
        let e = &h.engine;
        let is = || h.get(root, "is").to_js_string();
        let label = h.find(root, "label");
        let font = e.property_index(label, "font").unwrap();
        let cover = e
            .push_cover(
                label,
                font,
                OverrideContent::Value(Value::Font(Font::default().into())),
            )
            .unwrap();
        e.invoke_by_name(root, give, &[]).unwrap();
        let shown = is();
        assert!(shown.ends_with("false,false"), "{give}: {shown:?}");
        e.remove_override(label, font, cover, RestoreMode::BindingOrValue)
            .unwrap();
        assert_eq!(is(), "12,true,true", "{give}");
        h.set(root, "size", Value::Int(24));
        assert_eq!(is(), "24,true,true", "{give}");
        h.set(root, "on", Value::Bool(false));
        let bold = if give == "writeIt" { "true" } else { "false" };
        assert_eq!(is().as_str(), format!("24,false,{bold}"), "{give}");
    }
    assert!(h.warnings().is_empty(), "{:?}", h.warnings());
}

/// The same over a font that follows nothing: what a script gives one member
/// is put on the covered font, not on the one that shows.
#[test]
fn a_member_given_under_a_cover_is_put_on_the_plain_value_there() {
    let h = engine();
    for give in ["bindIt", "writeIt"] {
        let root = h.load(
            r##"import QtQuick
Item {
  id: root
  property bool on: true
  Item {
    id: label
    objectName: "label"
    property font font
    font.pixelSize: 31
    font.italic: true
    property alias bold: label.font.bold
  }
  function bindIt() { label.bold = Qt.binding(() => root.on) }
  function writeIt() { label.bold = true }
  readonly property string is: [label.font.pixelSize, label.font.italic, label.font.bold].join()
}
"##,
        );
        let e = &h.engine;
        let is = || h.get(root, "is").to_js_string();
        assert_eq!(is(), "31,true,false", "{give}");
        let label = h.find(root, "label");
        let font = e.property_index(label, "font").unwrap();
        let cover = e
            .push_cover(
                label,
                font,
                OverrideContent::Value(Value::Font(Font::default().into())),
            )
            .unwrap();
        let shown = is();
        assert!(shown.ends_with("false,false"), "{give}: {shown:?}");
        e.invoke_by_name(root, give, &[]).unwrap();
        assert_eq!(is(), shown, "{give}");
        e.remove_override(label, font, cover, RestoreMode::BindingOrValue)
            .unwrap();
        assert_eq!(is(), "31,true,true", "{give}");
        h.set(root, "on", Value::Bool(false));
        let bold = if give == "writeIt" { "true" } else { "false" };
        assert_eq!(is().as_str(), format!("31,true,{bold}"), "{give}");
    }
    assert!(h.warnings().is_empty(), "{:?}", h.warnings());
}

/// A member's binding gives it another while it runs. What the first then
/// gives is not a value of the second, which keeps the member what it was
/// while it fails. The members beside it follow theirs all along, wherever
/// the one replaced was written.
#[test]
fn what_a_replaced_binding_of_a_member_gives_is_dropped() {
    let h = engine();
    for (ty, x, y) in [
        ("point", "x", "y"),
        ("size", "width", "height"),
        ("rect", "x", "height"),
        ("vector2d", "x", "y"),
        ("vector3d", "x", "z"),
        ("vector4d", "y", "w"),
        ("quaternion", "x", "y"),
        ("font", "pixelSize", "letterSpacing"),
    ] {
        for members in ["py: root.n; px: root.next()", "px: root.next(); py: root.n"] {
            let root = h.load(&format!(
                r##"import QtQuick
Item {{
  id: root
  property int n: 1
  property var nothing
  component Spot: Item {{
    id: spot
    property {ty} at
    property alias px: spot.at.{x}
    property alias py: spot.at.{y}
  }}
  function next() {{
    if (n !== 2) return 10
    label.px = Qt.binding(() => root.n < 9 ? root.nothing.x : 30)
    return 50
  }}
  Spot {{ id: label; {members} }}
  readonly property string is: [label.px, label.py].join()
}}
"##
            ));
            for (n, is) in [(1, "10,1"), (2, "10,2"), (3, "10,3"), (9, "30,9")] {
                h.set(root, "n", Value::Int(n));
                assert_eq!(h.get(root, "is").to_js_string(), is, "{ty}, {members}, {n}");
            }
        }
    }
}

/// What a member's binding gives the value while it runs stands, and its
/// members go on following theirs. The numbers are what `qml6` gives, with
/// how often `f` had run by then.
#[test]
fn a_member_binding_may_give_the_others_something_as_it_runs() {
    let h = engine();
    let bound = "l.b = Qt.binding(() => root.n * 5)";
    let all_bound = "l.at = Qt.binding(() => Qt.rect(root.n, 2, 3, 4))";
    let one = |does: &str| format!("if (n !== 2) return 10; {does}; return 50");
    let again = "l.a = Qt.binding(() => root.f(left - 1))";
    for (does, is) in [
        (one(bound), "10,1,1/1 50,10,2/2 10,15,3/3 10,45,9/4"),
        (one("l.b = 7"), "10,1,1/1 50,7,2/2 10,7,3/3 10,7,9/4"),
        (one("l.a = 7"), "10,1,1/1 7,2,2/2 7,3,3/2 7,9,9/2"),
        (
            one("l.at = Qt.rect(1, 2, 3, 4)"),
            "10,1,1/1 1,2,3/2 1,2,3/2 1,2,3/2",
        ),
        (one(all_bound), "10,1,1/1 2,2,3/2 3,2,3/2 9,2,3/2"),
        (
            format!("{bound}; return n * 10"),
            "10,5,1/1 20,10,2/2 30,15,3/3 90,45,9/4",
        ),
        (
            format!("if (n < 2) return 7; if (left) {again}; return n * 10 + left"),
            "7,1,1/1 20,2,2/6 30,3,3/7 90,9,9/8",
        ),
    ] {
        for members in ["b: root.n; a: root.f(4)", "a: root.f(4); b: root.n"] {
            let root = h.load(&format!(
                r##"import QtQuick
Item {{
  id: root
  property int n: 1
  property var c: ({{ runs: 0 }})
  component Spot: Item {{
    id: spot
    property rect at
    property alias a: spot.at.x
    property alias b: spot.at.y
    property alias w: spot.at.width
  }}
  function f(left) {{ c.runs++; {does} }}
  function told(): string {{ return [l.a, l.b, l.w].join() + "/" + c.runs }}
  Spot {{ id: l; {members}; w: root.n }}
}}
"##
            ));
            let mut all = Vec::new();
            for n in [1, 2, 3, 9] {
                h.set(root, "n", Value::Int(n));
                let told = h.engine.invoke_by_name(root, "told", &[]).unwrap();
                all.push(told.to_js_string());
            }
            assert_eq!(all.join(" "), is, "{does}; {members}");
            let warnings = h.warnings();
            assert!(warnings.is_empty(), "{does}; {members}: {warnings:?}");
        }
    }
}

/// A script that gives a member something reads it back at once. That is a
/// loop, as in Qt, where what it read then changes with what it gives.
#[test]
fn a_member_binding_reads_back_what_it_gave_another() {
    let h = engine();
    for (does, is, loops) in [
        (
            "b = 7; c.seen = b; return 50",
            "10,1,1,0 50,7,2,7 30,7,3,7 90,7,9,7",
            1,
        ),
        (
            "b = Qt.binding(() => n * 5); c.seen = b; return 50",
            "10,1,1,0 50,10,2,10 30,15,3,10 90,45,9,10",
            1,
        ),
        // Its own, which it then gives another binding: that one reads
        // nothing of it.
        (
            "const was = a; a = Qt.binding(() => n * 100); return 50",
            "10,1,1,0 200,2,2,0 300,3,3,0 900,9,9,0",
            0,
        ),
    ] {
        let root = h.load(&format!(
            r##"import QtQuick
Item {{
  id: root
  property int n: 1
  property rect r
  property alias a: root.r.x
  property alias b: root.r.y
  property alias w: root.r.width
  property var c: ({{ seen: 0 }})
  function f() {{ if (n !== 2) return n * 10; {does} }}
  function told(): string {{ return [a, b, w, c.seen].join() }}
  a: f()
  b: n
  w: n
}}
"##
        ));
        let mut all = Vec::new();
        for n in [1, 2, 3, 9] {
            h.set(root, "n", Value::Int(n));
            let told = h.engine.invoke_by_name(root, "told", &[]).unwrap();
            all.push(told.to_js_string());
        }
        assert_eq!(all.join(" "), is, "{does}");
        let warnings = h.warnings();
        let looped = warnings.iter().filter(|w| w.contains("Binding loop"));
        assert_eq!(looped.count(), loops, "{does}: {warnings:?}");
        assert_eq!(warnings.len(), loops, "{does}: {warnings:?}");
    }
}

/// A record as compiled code makes it of an object literal.
fn record(fields: &[(&str, Value)]) -> Value {
    let fields = fields.iter().map(|(k, v)| (Atom::intern(k), v.clone()));
    Value::Map(Arc::new(fields.collect()))
}

#[test]
fn a_record_gives_a_value_type_what_a_scripts_object_does() {
    let h = engine();
    let root = h.load(
        r##"import QtQuick
Item {
  property var four: { let a = []; a.push(4); return a }
  property var object: { let o = {}; o.a = 1; return o }
  property var call: () => 1
  property var point: { let o = {}; o.x = four; o.y = "3px"; return o }
}
"##,
    );
    let four = h.get(root, "four");
    let cases = [
        (record(&[("x", 3.into()), ("y", "4".into())]), "3, 4"),
        (
            record(&[("x", Value::Bool(true)), ("y", Value::Null)]),
            "1, 0",
        ),
        (
            record(&[("x", "3px".into()), ("y", Value::Undefined)]),
            "nan, 0",
        ),
        // The last of two of one name is the one an object keeps.
        (record(&[("x", 1.into()), ("x", 2.into())]), "2, 0"),
        // What a script made and compiled code put in a record.
        (
            record(&[("x", four), ("y", h.get(root, "object"))]),
            "4, nan",
        ),
        (record(&[("x", h.get(root, "call"))]), "nan, 0"),
        (record(&[]), "0, 0"),
        (h.get(root, "point"), "4, nan"),
    ];
    for (given, want) in cases {
        let made = h.engine.typed(given.clone(), &TypeTag::Point);
        let text = made.to_js_string();
        assert_eq!(text.as_str(), format!("QPointF({want})"), "{given:?}");
    }
    // Nothing else is read for members.
    for other in [
        Value::Null,
        3.into(),
        h.get(root, "four"),
        h.get(root, "call"),
    ] {
        assert_eq!(h.engine.typed(other.clone(), &TypeTag::Point), other);
    }
    let given = record(&[("x", 1.into())]);
    assert_eq!(h.engine.typed(given.clone(), &TypeTag::Var), given);
    assert!(h.warnings().is_empty(), "{:?}", h.warnings());
}

#[test]
fn an_animation_gives_a_value_type_nothing_of_an_object() {
    let h = engine();
    let root = h.load(
        r##"import QtQuick
Item {
  property int reads: 0
  property var object: { let o = {}; o.width = 5; return o }
  property var counted: ({ get width() { reads++; return 5 } })
  property var date: new Date(0)
  property var call: () => 1
  property var four: { let a = []; a.push(4); return a }
  width: 5
}
"##,
    );
    for given in [
        record(&[("width", 5.into())]),
        Value::Object(root),
        h.get(root, "object"),
        h.get(root, "counted"),
        h.get(root, "four"),
        h.get(root, "date"),
    ] {
        let made = h.engine.typed_for_animation(&given, &TypeTag::Size);
        assert_eq!(made, Some(Value::size(-1.0, -1.0)), "{given:?}");
    }
    assert_eq!(h.get(root, "reads"), 0.into());
    let own = Value::size(1.0, 2.0);
    let made = h.engine.typed_for_animation(&own, &TypeTag::Size);
    assert_eq!(made, Some(own));
    for refused in [3.into(), h.get(root, "call")] {
        let made = h.engine.typed_for_animation(&refused, &TypeTag::Size);
        assert_eq!(made, None, "{refused:?}");
    }
}

#[test]
fn a_font_keeps_the_maps_of_an_object() {
    let h = engine();
    let root = h.load(
        r##"import QtQuick
Item {
  property var own: { let o = {}; o.features = { liga: 0 }; o.variableAxes = () => 1; return o }
  property font given
  property string seen: JSON.stringify([given.features, given.variableAxes])
}
"##,
    );
    let maps = record(&[("features", record(&[("liga", 0.into())]))]);
    // A function is no map.
    for given in [maps, h.get(root, "own")] {
        let made = h.engine.typed(given.clone(), &TypeTag::Font);
        let Value::Font(font) = &made else {
            panic!("{given:?}: {made:?}");
        };
        assert_eq!(font.features().get("liga"), Some(&0.into()));
        assert_eq!(font.variable_axes(), &Value::Undefined, "{given:?}");
        h.set(root, "given", made);
        assert_eq!(h.get(root, "seen"), r#"[{"liga":0},{}]"#.into());
    }
}
