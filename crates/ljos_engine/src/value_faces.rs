//! How the value types look from JS: `point`, `size`, `rect`, the vectors,
//! `quaternion` and `font`.
//!
//! A QML value type is a value. Two rects that hold the same are `===`,
//! `indexOf` finds one in a list, and each still has members. JS compares
//! objects by identity only, so each kind keeps one frozen object per
//! distinct value that something still holds, the way the JS host does for
//! colours. The table has weak references and is swept when it has doubled
//! since the last sweep; nothing runs for it between uses.
//!
//! One object standing for every use of a value has nowhere to keep a
//! write, so `area.x = 5` is compiled as a write through
//! `__ljos_vt(object, "area")`: that asks the value for itself with one
//! member changed (`__ljos_with`) and assigns the result where the value
//! was read from. For a property that is the write-back Qt does. A variable
//! whose members are written and whose value was read from a place keeps
//! that place beside it (`__ljos_place`), and a write to a member goes back
//! there too (`__ljos_vp`), as it does in Qt. So does one that is read where
//! the place may have been written since: `__ljos_placeNow` gives what is
//! there now.
//!
//! Text is made here the way [`crate::value_types`] makes it in Rust; the
//! two must give the same.

#[cfg(not(feature = "std"))]
crate::float::float_methods!();
use alloc::format;
use alloc::string::ToString;
use alloc::vec;
use ljos_js::rquickjs::Object;
use ljos_js::{JsFault, JsHost, JsValue, ValueKind};

use crate::atom::Atom;
use crate::family_list::FamilyList;
use crate::value::{Font, Value};
use crate::value_types::{Quaternion, Vector2d, Vector3d, Vector4d};

/// The kinds, in the order [`define`] defines them. A host numbers its
/// kinds from zero, and these are the only ones the engine's host has.
const POINT: ValueKind = ValueKind::nth(0);
const SIZE: ValueKind = ValueKind::nth(1);
const RECT: ValueKind = ValueKind::nth(2);
const VECTOR2D: ValueKind = ValueKind::nth(3);
const VECTOR3D: ValueKind = ValueKind::nth(4);
const VECTOR4D: ValueKind = ValueKind::nth(5);
const QUATERNION: ValueKind = ValueKind::nth(6);
const FONT: ValueKind = ValueKind::nth(7);
/// The wheel's whole-number point and an image's whole-number size: last,
/// so the kinds before them keep their numbers.
const INT_POINT: ValueKind = ValueKind::nth(8);
const INT_SIZE: ValueKind = ValueKind::nth(9);

const ORDER: [(&str, ValueKind); 10] = [
    ("point", POINT),
    ("size", SIZE),
    ("rect", RECT),
    ("vector2d", VECTOR2D),
    ("vector3d", VECTOR3D),
    ("vector4d", VECTOR4D),
    ("quaternion", QUATERNION),
    ("font", FONT),
    ("intPoint", INT_POINT),
    ("intSize", INT_SIZE),
];

/// Evaluates [`FACES`] and tells the host about each kind. Runs before the
/// prelude, which puts the constructors on `Qt`.
pub(crate) fn define(host: &JsHost) -> Result<(), JsFault> {
    host.set_compared_as_first("__ljos_comparesAsFirst")?;
    host.eval_script("value-types", FACES)?;
    for (name, kind) in ORDER {
        let got = host.define_value_kind(&format!("__ljos_faces.{name}"))?;
        // Nothing else defines kinds on this host; were that to change,
        // every value would cross as the wrong type.
        assert_eq!(got, kind, "value kinds are defined in a fixed order");
    }
    font_base_changed(host)
}

/// Makes the font `Qt.font({...})` starts from the engine's default one
/// ([`Font::default`]) as it is now.
pub(crate) fn font_base_changed(host: &JsHost) -> Result<(), JsFault> {
    let base = to_js(&Value::Font(alloc::sync::Arc::default())).unwrap_or_default();
    host.enter("value-types", host.config().slice, |scope| {
        let faces: Object = scope.globals().get("__ljos_faces")?;
        let font: Object = faces.get("font")?;
        font.set("dpi", ljos_runtime::Platform::CURRENT.logical_dpi())?;
        font.set("base", scope.to_value(&base)?)
    })
}

fn numbers(kind: ValueKind, of: &[f64]) -> JsValue {
    JsValue::Typed(kind, of.iter().map(|n| JsValue::double(*n)).collect())
}

/// [`numbers`], for a type whose parts are ints.
fn ints(kind: ValueKind, of: &[i32]) -> JsValue {
    JsValue::Typed(
        kind,
        of.iter().map(|n| JsValue::Number(f64::from(*n))).collect(),
    )
}

/// A map a font keeps (`features`) as JS takes it.
fn handle(v: &Value) -> JsValue {
    match v {
        Value::Js(h) => JsValue::Handle(h.0.clone()),
        _ => JsValue::Undefined,
    }
}

/// A value type as JS sees it; `None` for every other value.
pub(crate) fn to_js(v: &Value) -> Option<JsValue> {
    let f = f64::from;
    Some(match v {
        Value::Point(p) => numbers(POINT, &[p.x, p.y]),
        Value::IntPoint(p) => ints(INT_POINT, &[p.x, p.y]),
        Value::Size(s) => numbers(SIZE, &[s.width, s.height]),
        Value::IntSize(s) => ints(INT_SIZE, &[s.width, s.height]),
        Value::Rect(r) => numbers(RECT, &[r.x, r.y, r.width, r.height]),
        Value::Vector2d(p) => numbers(VECTOR2D, &[f(p.x), f(p.y)]),
        Value::Vector3d(p) => numbers(VECTOR3D, &[f(p.x), f(p.y), f(p.z)]),
        Value::Vector4d(p) => numbers(VECTOR4D, &[f(p.x), f(p.y), f(p.z), f(p.w)]),
        Value::Quaternion(q) => numbers(QUATERNION, &[f(q.scalar), f(q.x), f(q.y), f(q.z)]),
        Value::Font(font) => JsValue::Typed(
            FONT,
            vec![
                JsValue::String(font.family.to_string()),
                JsValue::double(font.point_size),
                JsValue::Number(f64::from(font.pixel_size)),
                JsValue::Number(f64::from(font.weight)),
                JsValue::Bool(font.italic),
                JsValue::Bool(font.underline),
                JsValue::Bool(font.strikeout),
                JsValue::double(font.letter_spacing),
                JsValue::double(font.word_spacing),
                JsValue::Bool(font.scale_with_system),
                JsValue::Number(f64::from(font.capitalization)),
                JsValue::Number(f64::from(font.hinting_preference)),
                JsValue::String(font.style_name.to_string()),
                JsValue::Bool(font.overline),
                JsValue::Bool(font.kerning),
                JsValue::Bool(font.prefer_shaping),
                JsValue::Bool(font.context_font_merging),
                JsValue::Bool(font.prefer_typo_line_metrics),
                handle(font.features()),
                handle(font.variable_axes()),
                // `family` above is the first of these.
                JsValue::String(font.family_list().rest_text()),
            ],
        ),
        _ => return None,
    })
}

/// A map of a font that came back from JS.
fn kept(v: Option<&JsValue>) -> Value {
    match v {
        Some(JsValue::Handle(r)) => Value::Js(crate::value::JsHandle(r.clone())),
        _ => Value::Undefined,
    }
}

/// What a [`JsValue::Typed`] that came back from JS holds.
pub(crate) fn from_js(kind: ValueKind, fields: &[JsValue]) -> Value {
    let n = |i: usize| fields.get(i).and_then(JsValue::as_number).unwrap_or(0.0);
    let s = |i: usize| n(i) as f32;
    let b = |i: usize| matches!(fields.get(i), Some(JsValue::Bool(true)));
    match kind {
        POINT => Value::point(n(0), n(1)),
        INT_POINT => Value::int_point(n(0) as i32, n(1) as i32),
        SIZE => Value::size(n(0), n(1)),
        INT_SIZE => Value::int_size(n(0) as i32, n(1) as i32),
        RECT => Value::rect(n(0), n(1), n(2), n(3)),
        VECTOR2D => Value::Vector2d(Vector2d { x: s(0), y: s(1) }),
        VECTOR3D => Value::Vector3d(Vector3d {
            x: s(0),
            y: s(1),
            z: s(2),
        }),
        VECTOR4D => Value::Vector4d(alloc::sync::Arc::new(Vector4d {
            x: s(0),
            y: s(1),
            z: s(2),
            w: s(3),
        })),
        QUATERNION => Value::Quaternion(alloc::sync::Arc::new(Quaternion {
            scalar: s(0),
            x: s(1),
            y: s(2),
            z: s(3),
        })),
        FONT => {
            let mut font = Font {
                family: match fields.first() {
                    Some(JsValue::String(family)) => family.as_str().into(),
                    _ => Font::default().family,
                },
                point_size: n(1),
                pixel_size: n(2) as i32,
                weight: n(3) as i32,
                italic: b(4),
                underline: b(5),
                strikeout: b(6),
                letter_spacing: n(7),
                word_spacing: n(8),
                scale_with_system: b(9),
                capitalization: n(10) as i32,
                hinting_preference: n(11) as i32,
                style_name: match fields.get(12) {
                    Some(JsValue::String(name)) => name.as_str().into(),
                    _ => Atom::EMPTY,
                },
                overline: b(13),
                kerning: !matches!(fields.get(14), Some(JsValue::Bool(false))),
                prefer_shaping: !matches!(fields.get(15), Some(JsValue::Bool(false))),
                context_font_merging: b(16),
                prefer_typo_line_metrics: b(17),
                rare: Default::default(),
                unwritten: Default::default(),
            };
            let rest = match fields.get(20) {
                Some(JsValue::String(text)) => text.as_str(),
                _ => "",
            };
            font.set_family_list(FamilyList::from_js(font.family.clone(), rest));
            font.set_features(kept(fields.get(18)));
            font.set_variable_axes(kept(fields.get(19)));
            Value::Font(alloc::sync::Arc::new(font))
        }
        _ => Value::Undefined,
    }
}

/// Defines `__ljos_faces` (one `{ make, proto, fields }` per kind, and `qt`:
/// the constructors that go on `Qt`), `__ljos_vt`, `__ljos_vl`, `__ljos_place`,
/// `__ljos_placeOf`, `__ljos_placeNow` and `__ljos_vp`.
pub(crate) const FACES: &str = r##"
(function () {
  "use strict";
  const g = globalThis;
  const f32 = Math.fround;
  const hide = (o, name, value) =>
    Object.defineProperty(o, name, { value, writable: true, configurable: true });

  // A number as C's `%g` writes it, which is how Qt writes the numbers of a
  // value type: six digits that count, an exponent past them.
  const g6 = (v) => {
    v = Number(v);
    if (v !== v) return "nan";
    if (v === Infinity) return "inf";
    if (v === -Infinity) return "-inf";
    if (v === 0) return "0";
    const sci = v.toExponential(5);
    const at = sci.indexOf("e");
    const exp = Number(sci.slice(at + 1));
    const trim = (s) => (s.indexOf(".") < 0 ? s : s.replace(/\.?0+$/, ""));
    if (exp < -4 || exp >= 6) {
      const e = Math.abs(exp);
      return trim(sci.slice(0, at)) + "e" + (exp < 0 ? "-" : "+") + (e < 10 ? "0" : "") + e;
    }
    return trim(v.toFixed(5 - exp));
  };

  // One object per distinct value that something still holds, found by
  // its fields one after another in maps of maps. A number is its own key:
  // writing it out to look it up cost more than the rest of making a
  // point. A map a font holds is keyed by what it holds: two fonts with
  // the same features are one value, and two with different ones are two.
  const keyOf = (v) => (typeof v === "object" && v !== null ? JSON.stringify(v) : v);
  const interned = (build) => {
    const live = new Map();
    let size = 0;
    let sweepAt = 256;
    // Drops what nothing holds any more; how many are left.
    const sweep = (level, depth) => {
      let left = 0;
      for (const [k, v] of level) {
        const n = depth === 0 ? (v.deref() === undefined ? 0 : 1) : sweep(v, depth - 1);
        if (n === 0) level.delete(k);
        left += n;
      }
      return left;
    };
    return (vals) => {
      const last = vals.length - 1;
      let level = live;
      for (let i = 0; i < last; ++i) {
        const v = vals[i];
        const key = typeof v === "object" ? keyOf(v) : v;
        let next = level.get(key);
        if (next === undefined) {
          next = new Map();
          level.set(key, next);
        }
        level = next;
      }
      const v = vals[last];
      const key = typeof v === "object" ? keyOf(v) : v;
      const ref = level.get(key);
      if (ref !== undefined) {
        const known = ref.deref();
        if (known !== undefined) return known;
      } else {
        size += 1;
      }
      const made = Object.freeze(build(vals));
      level.set(key, new WeakRef(made));
      if (size >= sweepAt) {
        size = sweep(live, last);
        sweepAt = Math.max(256, size * 2);
      }
      return made;
    };
  };

  // `read[i]` turns what a script gave for `fields[i]` into what the type
  // holds. `fill(o, vals)` writes the members a script sees, in the order
  // Qt lists them.
  const kind = (fields, read, fill, text) => {
    const proto = {};
    // Made by `new`, every value of a kind shares one shape, which
    // `Object.create` and a fill do not give.
    function Made(vals) { fill(this, vals); }
    Made.prototype = proto;
    const intern = interned((vals) => new Made(vals));
    // From a list or `arguments`: spreading them costs as much as the
    // rest of making a point.
    const of = (vals) => {
      const got = [];
      for (let i = 0; i < fields.length; ++i) got.push(read[i](vals[i]));
      return intern(got);
    };
    const make = (...vals) => of(vals);
    hide(proto, "toString", function toString() { return text(this); });
    // This value with one member changed; `undefined` when it has no such
    // member to write, which a script cannot tell from a write that worked.
    // The last value each one gave, by the member and what it was given:
    // a script that sets a member back and forth, as a theme switch does,
    // finds both values here and not by their fields. A value is frozen
    // and its fields decide what it is, so the answer cannot change.
    const lastWith = new WeakMap();
    hide(proto, "__ljos_with", function (member, value) {
      const last = lastWith.get(this);
      if (last !== undefined && last.member === member && Object.is(last.value, value)) {
        return last.next;
      }
      const i = fields.indexOf(member);
      if (i < 0) return undefined;
      const vals = new Array(fields.length);
      for (let j = 0; j < fields.length; ++j) vals[j] = j === i ? value : this[fields[j]];
      const next = of(vals);
      lastWith.set(this, { member, value, next });
      return next;
    });
    return { make, of, proto, fields };
  };

  // Adding zero makes the one zero there is of the two JS has: they print
  // alike and would otherwise be two values that look the same.
  const double = (v) => Number(v) + 0;
  const single = (v) => f32(Number(v)) + 0;
  const plain = (fields) => (o, vals) => {
    for (let i = 0; i < fields.length; ++i) o[fields[i]] = vals[i];
  };
  const named = (name, fields) => (o) => name + "(" + fields.map((f) => g6(o[f])).join(", ") + ")";
  const numeric = (name, fields, read) =>
    kind(fields, fields.map(() => read), plain(fields), named(name, fields));

  // A script's write of a whole member reads it as Qt reads a value for an
  // int, which rounds and refuses what is no number; `Qt.font` cuts what it
  // is given instead.
  const scriptInt = (v) => {
    if (v === undefined) return 0;
    if (v === null) throw new Error("Cannot assign std::nullptr_t to int");
    if (typeof v === "string") {
      const n = /^\s*[+-]?\d+\s*$/.test(v) ? Number(v) : NaN;
      if (!(n >= -2147483648 && n <= 2147483647)) throw new Error("Cannot assign QString to int");
      return n;
    }
    if (typeof v === "object" || typeof v === "function") throw new Error("Cannot assign QJSValue to int");
    v = Number(v);
    if (v !== v) throw new Error("Cannot assign double to int");
    return (v < 0 ? -Math.round(-v) : Math.round(v)) | 0;
  };

  const point = numeric("QPointF", ["x", "y"], double);
  const size = numeric("QSizeF", ["width", "height"], double);
  // A wheel delta and an image's `sourceSize`: whole numbers, written in
  // full, not `%g`. Each prints as itself and is an object of its own for
  // that, but Qt takes it and the `point` or `size` of the same numbers for
  // equal, so it keeps that one, first, and compares as it.
  const int32 = (v) => { v = Math.trunc(Number(v)); return v !== v ? 0 : v + 0; };
  const wholeNumbers = (name, as) => {
    const members = plain(as.fields);
    const face = kind(as.fields, as.fields.map(() => int32), (o, vals) => {
      hide(o, "__ljos_as", as.of(vals));
      g.__ljos_comparesAsFirst(o);
      members(o, vals);
    }, (o) => name + "(" + as.fields.map((f) => o[f]).join(", ") + ")");
    const change = face.proto.__ljos_with;
    hide(face.proto, "__ljos_with", function (member, value, script) {
      const known = as.fields.includes(member);
      return change.call(this, member, script && known ? scriptInt(value) : value);
    });
    return face;
  };
  const intPoint = wholeNumbers("QPoint", point);
  const intSize = wholeNumbers("QSize", size);

  const rectFields = ["x", "y", "width", "height"];
  const rect = kind(rectFields, rectFields.map(() => double), (o, [x, y, width, height]) => {
    o.x = x; o.y = y; o.width = width; o.height = height;
    o.left = x; o.right = x + width; o.top = y; o.bottom = y + height;
  }, named("QRectF", rectFields));
  {
    const change = rect.proto.__ljos_with;
    hide(rect.proto, "__ljos_with", function (member, value) {
      // The edges are worked out from the four numbers; Qt refuses a write
      // to one in these words.
      if (member === "left" || member === "right" || member === "top" || member === "bottom") {
        throw new Error("Cannot assign double to double");
      }
      return change.call(this, member, value);
    });
  }

  const vector2d = numeric("QVector2D", ["x", "y"], single);
  const vector3d = numeric("QVector3D", ["x", "y", "z"], single);
  const vector4d = numeric("QVector4D", ["x", "y", "z", "w"], single);
  const quaternion = numeric("QQuaternion", ["scalar", "x", "y", "z"], single);

  // Vector arithmetic is done in single precision, as the vectors are kept.
  const vectors = [vector2d, vector3d, vector4d];
  const refuse = () => {
    throw new TypeError("Passing incompatible arguments to C++ functions from JavaScript is not allowed.");
  };
  const count = (n, least) => {
    if (n < least) throw new Error("Insufficient arguments");
  };
  for (const face of vectors) {
    const fields = face.fields;
    const of = (v) => fields.map((f) => v[f]);
    // Another vector is taken as one of this size: cut short, or with
    // zeros where it has no number.
    const same = (v) => {
      if (v === null || typeof v !== "object") refuse();
      const p = Object.getPrototypeOf(v);
      if (p === face.proto) return of(v);
      if (!vectors.some((other) => other.proto === p)) refuse();
      return fields.map((f) => (v[f] === undefined ? 0 : v[f]));
    };
    const each = (a, b, op) => face.make(...a.map((x, i) => op(x, b[i])));
    const dot = (a, b) => a.reduce((sum, x, i) => f32(sum + f32(x * b[i])), 0);
    const methods = {
      plus(v) { count(arguments.length, 1); return each(of(this), same(v), (x, y) => x + y); },
      minus(v) { count(arguments.length, 1); return each(of(this), same(v), (x, y) => x - y); },
      times(v) {
        if (arguments.length < 1) {
          throw new Error("Unable to determine callable overload.");
        }
        if (v !== null && typeof v === "object") return each(of(this), same(v), (x, y) => x * y);
        const by = f32(Number(v));
        return face.make(...of(this).map((x) => x * by));
      },
      dotProduct(v) { count(arguments.length, 1); return dot(of(this), same(v)); },
      length() {
        const a = of(this);
        if (a.length !== 3) return f32(Math.sqrt(a.reduce((sum, x) => sum + x * x, 0)));
        // Three numbers are measured in single precision and scaled by the
        // largest, which is where qml6's last digit comes from: (1, 2, 3) is
        // 3.741657257080078 there, one step below the nearest to sqrt(14).
        const most = Math.max(...a.map(Math.abs));
        if (most === 0) return 0;
        const sum = a.map((x) => f32(Math.abs(x) / most))
          .reduce((sum, x) => f32(sum + f32(x * x)), 0);
        return f32(most * f32(Math.sqrt(sum)));
      },
      normalized() {
        const a = of(this);
        const length = Math.sqrt(a.reduce((sum, x) => sum + x * x, 0));
        return length === 0 ? this : face.make(...a.map((x) => x / length));
      },
      // Without a margin Qt also calls two numbers equal when they differ
      // by a hundred-thousandth of the smaller one.
      fuzzyEquals(v, epsilon) {
        count(arguments.length, 1);
        const a = of(this);
        const b = same(v);
        const loose = epsilon === undefined;
        const margin = loose ? f32(0.00001) : Math.abs(f32(Number(epsilon)));
        return a.every((x, i) => {
          const d = Math.abs(f32(x - b[i]));
          return d <= margin
            || (loose && f32(d * 100000) <= Math.min(Math.abs(x), Math.abs(b[i])));
        });
      },
    };
    for (const name of Object.keys(methods)) hide(face.proto, name, methods[name]);
    for (const [name, other] of [["toVector2d", vector2d], ["toVector3d", vector3d], ["toVector4d", vector4d]]) {
      if (other === face) continue;
      hide(face.proto, name, function () {
        return other.make(...other.fields.map((f) => (this[f] === undefined ? 0 : this[f])));
      });
    }
  }
  hide(vector3d.proto, "crossProduct", function crossProduct(v) {
    count(arguments.length, 1);
    if (v === null || typeof v !== "object" || Object.getPrototypeOf(v) !== vector3d.proto) refuse();
    return vector3d.make(
      this.y * v.z - this.z * v.y,
      this.z * v.x - this.x * v.z,
      this.x * v.y - this.y * v.x);
  });

  // A quaternion's sums are Hamilton's, in single precision as it is kept.
  const quaternionOf = (v) => {
    if (v === null || typeof v !== "object" || Object.getPrototypeOf(v) !== quaternion.proto) refuse();
    return [v.scalar, v.x, v.y, v.z];
  };
  const hamilton = ([w, x, y, z], [r, a, b, c]) => [
    w * r - x * a - y * b - z * c,
    w * a + x * r + y * c - z * b,
    w * b - x * c + y * r + z * a,
    w * c + x * b - y * a + z * r,
  ];
  const fourLength = ([w, x, y, z]) => Math.sqrt(w * w + x * x + y * y + z * z);
  const quaternionMethods = {
    dotProduct(q) {
      count(arguments.length, 1);
      const b = quaternionOf(q);
      return f32(this.scalar * b[0] + this.x * b[1] + this.y * b[2] + this.z * b[3]);
    },
    times(v) {
      if (arguments.length < 1) throw new Error("Unable to determine callable overload.");
      const a = [this.scalar, this.x, this.y, this.z];
      if (v !== null && typeof v === "object") {
        const p = Object.getPrototypeOf(v);
        if (p === vector3d.proto) {
          // The vector turned: a v a*, which scales it by a's length twice
          // when a is not of length one.
          const [, x, y, z] = hamilton(hamilton(a, [0, v.x, v.y, v.z]), [a[0], -a[1], -a[2], -a[3]]);
          return vector3d.make(x, y, z);
        }
        return quaternion.make(...hamilton(a, quaternionOf(v)));
      }
      const by = f32(Number(v));
      return quaternion.make(...a.map((x) => x * by));
    },
    plus(q) {
      count(arguments.length, 1);
      const b = quaternionOf(q);
      return quaternion.make(this.scalar + b[0], this.x + b[1], this.y + b[2], this.z + b[3]);
    },
    minus(q) {
      count(arguments.length, 1);
      const b = quaternionOf(q);
      return quaternion.make(this.scalar - b[0], this.x - b[1], this.y - b[2], this.z - b[3]);
    },
    normalized() {
      const a = [this.scalar, this.x, this.y, this.z];
      const length = fourLength(a);
      return length === 0 ? quaternion.make(0, 0, 0, 0) : quaternion.make(...a.map((x) => x / length));
    },
    inverted() {
      const a = [this.scalar, this.x, this.y, this.z];
      const squared = a.reduce((sum, x) => sum + x * x, 0);
      if (squared === 0) return quaternion.make(0, 0, 0, 0);
      return quaternion.make(a[0] / squared, -a[1] / squared, -a[2] / squared, -a[3] / squared);
    },
    conjugated() { return quaternion.make(this.scalar, -this.x, -this.y, -this.z); },
    length() { return f32(fourLength([this.scalar, this.x, this.y, this.z])); },
    // In degrees, about x, then y, then z, as the turns are made in reverse:
    // what `Quaternion.fromEulerAngles` takes makes this quaternion again.
    toEulerAngles() {
      const a = [this.scalar, this.x, this.y, this.z];
      const length = f32(fourLength(a));
      if (length === 0) return vector3d.make(0, 0, 0);
      // Each step in single precision: the last digits qml6 shows come of it.
      const [w, x, y, z] = a.map((v) => f32(v / length));
      const m = (p, q) => f32(p * q);
      const degrees = 180 / Math.PI;
      const sine = f32(-2 * f32(m(y, z) - m(w, x)));
      // Straight up or down, y and z turn about one line and z is taken as none.
      if (Math.abs(sine) >= 0.99999) {
        return vector3d.make(Math.sign(sine) * 90,
          degrees * Math.atan2(f32(-2 * f32(m(x, z) - m(w, y))), f32(1 - f32(2 * f32(m(y, y) + m(z, z))))), 0);
      }
      return vector3d.make(
        degrees * Math.asin(sine),
        degrees * Math.atan2(f32(2 * f32(m(x, z) + m(w, y))), f32(1 - f32(2 * f32(m(x, x) + m(y, y))))),
        degrees * Math.atan2(f32(2 * f32(m(x, y) + m(w, z))), f32(1 - f32(2 * f32(m(x, x) + m(z, z))))));
    },
    toVector4d() { return vector4d.make(this.x, this.y, this.z, this.scalar); },
    fuzzyEquals(q, epsilon) {
      count(arguments.length, 1);
      const a = [this.scalar, this.x, this.y, this.z];
      const b = quaternionOf(q);
      const loose = epsilon === undefined;
      const margin = loose ? f32(0.00001) : Math.abs(f32(Number(epsilon)));
      return a.every((x, i) => {
        const d = Math.abs(f32(x - b[i]));
        return d <= margin || (loose && f32(d * 100000) <= Math.min(Math.abs(x), Math.abs(b[i])));
      });
    },
  };
  for (const name of Object.keys(quaternionMethods)) hide(quaternion.proto, name, quaternionMethods[name]);

  // A font crosses as these, in this order (see `to_js` beside this text).
  // The two sizes cross as they were asked for and are kept out of sight;
  // a script reads each size in both units, as Qt gives them.
  const fontFields = ["family", "__ljos_pointSize", "__ljos_pixelSize", "weight", "italic", "underline",
    "strikeout", "letterSpacing", "wordSpacing", "scaleWithSystem", "capitalization",
    "hintingPreference", "styleName", "overline", "kerning", "preferShaping", "contextFontMerging",
    "preferTypoLineMetrics", "features", "variableAxes", "__ljos_fallbacks"];
  // Qt's answer for a map never given: an empty one.
  const noMap = Object.freeze({});
  const map = (v) => (v === undefined || v === null || v === noMap ? undefined : v);
  const whole = (v) => { v = Math.trunc(Number(v)); return v !== v ? 0 : v + 0; };
  const flag = (v) => !!v;
  const font = kind(fontFields,
    [String, double, whole, whole, flag, flag, flag, double, double, flag, whole, whole,
      String, flag, flag, flag, flag, flag, map, map, String],
    (o, [family, pointSize, pixelSize, weight, italic, underline, strikeout, letterSpacing, wordSpacing,
      scaleWithSystem, capitalization, hintingPreference, styleName, overline, kerning, preferShaping,
      contextFontMerging, preferTypoLineMetrics, features, variableAxes, fallbacks]) => {
      // In Qt's order, which is what JSON.stringify and a for-in list.
      o.family = family;
      o.styleName = styleName;
      o.bold = weight > 500;
      o.weight = weight;
      o.italic = italic;
      o.underline = underline;
      o.overline = overline;
      o.strikeout = strikeout;
      o.pointSize = pixelSize > 0 ? pixelSize * 72 / font.dpi : pointSize;
      o.pixelSize = pixelSize > 0 ? pixelSize : pointSize > 0 ? Math.trunc(pointSize * font.dpi / 72) : -1;
      hide(o, "__ljos_pointSize", pointSize);
      hide(o, "__ljos_pixelSize", pixelSize);
      // Ljós's name for the pixel size; out of sight, as `scaleWithSystem` is.
      hide(o, "size", o.pixelSize);
      o.capitalization = capitalization;
      o.letterSpacing = letterSpacing;
      o.wordSpacing = wordSpacing;
      o.hintingPreference = hintingPreference;
      o.kerning = kerning;
      o.preferShaping = preferShaping;
      o.features = features === undefined ? noMap : features;
      o.variableAxes = variableAxes === undefined ? noMap : variableAxes;
      o.contextFontMerging = contextFontMerging;
      o.preferTypoLineMetrics = preferTypoLineMetrics;
      // Ours, so not one of the keys a script finds when it lists a font's:
      // those stay Qt's.
      hide(o, "scaleWithSystem", scaleWithSystem);
      // QFont's, which Qt's QML font does not have: hidden for the same
      // reason. The family first, then the ones after it.
      hide(o, "__ljos_fallbacks", fallbacks);
      const rest = fallbacks === "" ? [] : JSON.parse(fallbacks);
      // A list keeps an empty first family, one empty name among them.
      const families = family === "" && fallbacks === "" ? [] : [family, ...rest];
      hide(o, "families", Object.freeze(families));
    },
    // Every setting a font has in Qt; the ones a QML font here cannot
    // change are written as Qt has them by default.
    (o) => "QFont(" + [o.family, o.__ljos_pointSize, o.__ljos_pixelSize, 5, o.weight, +o.italic, +o.underline,
      +o.strikeout, 0, 0, o.capitalization, o.letterSpacing !== 0 ? 1 : 0, o.letterSpacing, o.wordSpacing,
      0, 1, "", 0, 0].join(",") + ")");
  {
    const change = font.proto.__ljos_with;
    // `FamilyList` (family_list.rs) as a font's two fields: the first
    // family, and the names after it as a JSON array when the font lists
    // more than its first or one empty name, or "" when the first is the
    // one family. Made only by these two, which give what is the same font
    // one form, as `FamilyList::family` and `FamilyList::list` do: a name
    // alone is that family whatever it holds, as in Qt.
    const listed = (first, rest) => rest.length === 0 && first !== ""
      ? [first, ""] : [first, JSON.stringify(rest)];
    const ofFamily = (text) => (text === "" ? listed("", []) : [text, ""]);
    const ofList = (names) => (names.length === 0 ? ["", ""] : listed(names[0], names.slice(1)));
    const named = (o, [first, rest]) => change.call(change.call(o, "family", first), "__ljos_fallbacks", rest);
    hide(font.proto, "__ljos_with", function (member, value, script) {
      if (member === "size") member = "pixelSize";
      if (member === "bold") return change.call(this, "weight", value ? 700 : 400);
      // One family is the whole list, as QFont::setFamily makes it.
      if (member === "family") return named(this, ofFamily(String(value)));
      if (member === "families") {
        const names = value === undefined || value === null ? []
          : typeof value === "string" ? [value] : Array.from(value, String);
        return named(this, ofList(names));
      }
      // One size, as `Value::with_member` keeps it.
      // Qt keeps the size it had for one of none, and holds a weight
      // between 1 and 1000.
      if (member === "pointSize") {
        if (!(Number(value) > 0)) return this;
        return this.__ljos_pixelSize > 0 ? this : change.call(this, "__ljos_pointSize", value);
      }
      if (member === "pixelSize") {
        const size = script ? scriptInt(value) : whole(value);
        if (!(size > 0)) return this;
        const next = change.call(this, "__ljos_pixelSize", size);
        return change.call(next, "__ljos_pointSize", -1);
      }
      if (member === "weight") {
        const weight = script ? scriptInt(value) : whole(value);
        return change.call(this, "weight", Math.min(1000, Math.max(1, weight)));
      }
      if (typeof member === "string" && member.startsWith("__ljos_")) return undefined;
      return change.call(this, member, value);
    });
  }
  // What `Qt.font` knows by name. A font here keeps the first thirteen.
  const fontKeys = ["family", "families", "bold", "weight", "italic", "underline", "strikeout", "pointSize",
    "pixelSize", "letterSpacing", "wordSpacing", "scaleWithSystem", "capitalization",
    "hintingPreference", "styleName", "overline", "kerning", "preferShaping", "features", "variableAxes",
    "contextFontMerging", "preferTypoLineMetrics"];
  font.keys = fontKeys;
  // The screen's logical DPI a point is taken at: 72 on macOS, 96
  // elsewhere. The engine sets it before any font is made.
  font.dpi = 96;
  // `font.base`, the font a `Qt.font` call starts from, is set by the engine.
  const makeFont = function (settings) {
    if (arguments.length < 1) throw new Error("Insufficient arguments");
    if (arguments.length > 1) throw new Error("Too many arguments");
    if (settings === null || typeof settings !== "object") {
      throw new Error("Qt.font(): Invalid arguments");
    }
    let out = font.base;
    let known = false;
    for (const key of fontKeys) {
      if (settings[key] === undefined) continue;
      known = true;
      const next = out.__ljos_with(key, settings[key]);
      if (next !== undefined) out = next;
    }
    if (!known) {
      throw new Error("Qt.font(): Invalid argument: no valid font subproperties specified");
    }
    return out;
  };

  const exactly = (face) => {
    const n = face.fields.length;
    return function () {
      if (arguments.length < n) throw new Error("Insufficient arguments");
      if (arguments.length > n) throw new Error("Too many arguments");
      return face.of(arguments);
    };
  };

  // The face of a value type a module brings (value_custom.rs): every
  // member as Rust gave it; its text, a write to a member and its methods
  // are Rust's.
  const custom = (members, shown, methods) => {
    const face = kind(members, members.map(() => (v) => v), (o, vals) => {
      for (let i = 0; i < members.length; ++i) {
        if (shown[i]) o[members[i]] = vals[i];
        else hide(o, members[i], vals[i]);
      }
    }, (o) => g.__ljos_custom_text(o));
    hide(face.proto, "__ljos_with", function (member, value) {
      return g.__ljos_custom_with(this, member, value);
    });
    for (const name of methods) {
      hide(face.proto, name, function (...args) { return g.__ljos_custom_call(this, name, args); });
    }
    return face;
  };

  g.__ljos_faces = {
    point, size, rect, vector2d, vector3d, vector4d, quaternion, font, intPoint, intSize, custom,
    qt: {
      point: exactly(point), size: exactly(size), rect: exactly(rect),
      vector2d: exactly(vector2d), vector3d: exactly(vector3d), vector4d: exactly(vector4d),
      quaternion: exactly(quaternion), font: makeFont,
    },
  };

  // The object of the engine's that `object.name` is a property of, and
  // which of its properties that is, by number or by name: what a script
  // file's own names (incubator/scripts.rs) and a grouped property
  // (`icon.color.r`) stand for are the object they are of. Nothing where
  // `object` is none of the engine's.
  const placeOf = (object, name) => {
    if (object === null || typeof object !== "object" || typeof name !== "string") return undefined;
    if (Object.hasOwn(object, "__ljosHolder")) {
      const holder = object.__ljosHolder(name);
      return holder && placeOf(holder, name);
    }
    if (g.__ljos_isGroup(object) || g.__ljos_isValueGroup(object)) {
      return [object.__ljosGroupOf, object.__ljosGroupPrefix + name];
    }
    const property = g.__ljos_propertyOf(object, name);
    return property === undefined ? undefined : [object, property];
  };
  const refusesFunction = (object, name) => {
    const place = placeOf(object, name);
    return place !== undefined && g.__ljos_refusesFunction(place[0], place[1]);
  };

  // `object.name.member = v`, compiled: what `object.name` is, or, for a
  // value, a stand-in whose writes go back to `object.name`. The stand-in
  // is not the value itself, which is frozen and shared. `at` is the
  // property the value was read from, if one was: that takes no function,
  // where a value of a script's own makes what it can of one (Qt 6.12.1).
  // `put` is given the whole value with the member changed, and which one
  // that is; `giveMember` gives the place it came from that member alone,
  // and answers whether it could.
  const standIn = (first, put, at, giveMember) => {
    let now = first;
    return new Proxy({}, {
      get(_, member) { return now[member]; },
      // What a cast (value_casts.rs) and `instanceof` know a value by.
      getPrototypeOf() { return Object.getPrototypeOf(now); },
      set(_, member, v) {
        if (typeof v === "function" && at
          // What is no member is passed over, whatever it is given.
          && !["undefined", "function"].includes(typeof now[member])
          && refusesFunction(at.object, at.name)) {
          // Qt throws the text alone, which has no place in a file. The
          // member's binding goes on (Qt 6.12.1).
          throw new Error("Cannot assign JavaScript function to value-type property");
        }
        if (giveMember !== undefined && v !== null && typeof v === "object"
          && v.__ljosBinding !== undefined && giveMember(member, v)) return true;
        let next;
        try {
          next = now.__ljos_with(member, v, true);
        } catch (e) {
          // Qt 6.11: a write that is refused has ended the member's binding.
          if (giveMember !== undefined) giveMember(member, now[member]);
          throw e;
        }
        if (next === undefined) return true;
        // A point size is told as it was given: beside a pixel size it
        // reads as that in points.
        const given = member === "pointSize" && Number(v) > 0 ? Number(v) : next[member];
        if (put(next, member, given) !== false) now = next;
        return true;
      },
    });
  };
  const isValue = (v) => v !== null && typeof v === "object" && v.__ljos_with !== undefined;
  // A member written ends the binding of that member alone. Only the
  // engine knows the others, and it takes the member when `object` is one
  // of its own and `name` has members bound; anything else is given the
  // whole value.
  const giverOf = (object, name) => (member, v) => {
    if (typeof member !== "string") return false;
    const place = placeOf(object, name);
    if (place === undefined) return false;
    // Qt 6.11: a value in a value (`button.icon.color.r`) takes no binding.
    const nested = g.__ljos_isValueGroup(object);
    if (nested && v !== null && typeof v === "object" && v.__ljosBinding !== undefined) {
      throw new Error("Cannot create binding on nested value type property");
    }
    return g.__ljos_giveMember(place[0], place[1], member, v, nested);
  };
  g.__ljos_vt = function (object, name) {
    const now = object[name];
    if (!isValue(now)) return now;
    const giveMember = giverOf(object, name);
    // A member of a read-only property is not written, and nothing is thrown.
    return standIn(now, (next, member, v) => {
      if (giveMember(member, v)) return;
      try {
        object[name] = next;
      } catch (e) {
        if (e instanceof TypeError && e.message.startsWith("Cannot assign to read-only property")) return false;
        throw e;
      }
    }, { object, name }, giveMember);
  };
  // The same for a variable, which only its own script can assign to.
  g.__ljos_vl = function (now, put) {
    return isValue(now) ? standIn(now, (next) => put(next)) : now;
  };
  // `const p = object.name`, where the script writes a member of `p`: in Qt
  // `p` names the place, so a write starts from what is there now and goes
  // back there as well as to the variable. `v` is what the variable was
  // last given; were it given something else, the place is not its own.
  g.__ljos_place = function (object, name) {
    const v = object[name];
    // Qt 6.11: a value in a value (`button.icon.color`) and an element of a
    // list with a type (`points[0]`) are given as copies, so a write to a
    // member of one reaches the variable alone.
    const copied = g.__ljos_isValueGroup(object) || g.__ljos_isTypedList(object);
    return copied ? { object: { v }, name: "v", v } : { object, name, v };
  };
  // Whether a variable goes on having what its place has: it does where the
  // place is a property of a value type. What a `var` or a list gave is a
  // copy.
  const isLive = (at) => at.live ??= refusesFunction(at.object, at.name);
  // `const q = p`, of a `p` that names a place: `q` names it too, and has
  // what is there now. What is no value has no other place than `q`.
  g.__ljos_placeOf = function (now, at) {
    if (isValue(now) && at !== undefined && at.v === now) {
      const place = g.__ljos_place(at.object, at.name);
      if (isValue(place.v)) {
        if (!isLive(place)) place.v = now;
        return place;
      }
    }
    return g.__ljos_place({ v: now }, "v");
  };
  // The variable read where its place may have been written since.
  g.__ljos_placeNow = function (now, at) {
    if (!isValue(now) || at === undefined || at.v !== now || !isLive(at)) return now;
    const there = at.object[at.name];
    return isValue(there) ? there : now;
  };
  g.__ljos_vp = function (now, at, put) {
    if (!isValue(now)) return now;
    const alone = () => standIn(now, (next) => put(next));
    if (at === null || at === undefined || at.v !== now) return alone();
    const there = at.object[at.name];
    // What a `var` was given since is not the variable's.
    if (there !== now && !isLive(at)) return alone();
    const giveMember = giverOf(at.object, at.name);
    return standIn(isValue(there) ? there : now, (next, member, v) => {
      if (!giveMember(member, v)) at.object[at.name] = next;
      // What the place made of it, as a property may change what it is given.
      const back = at.object[at.name];
      at.v = isValue(back) ? back : next;
      put(at.v);
    }, at, giveMember);
  };
})();
"##;

/// `Qt.lighter` and its like, and writes to a channel of a colour. Runs
/// after the prelude, whose `Qt.rgba`, `Qt.hsva` and `Qt.hsla` round the
/// way Qt does.
///
/// Qt works on sixteen bits of hue, saturation and value here, cutting
/// where it divides, and these do the same so that the channels come out
/// as Qt's do.
pub(crate) const COLORS: &str = r##"
(function () {
  "use strict";
  const g = globalThis;
  const Qt = g.Qt;
  const { rgba, hsva, hsla } = Qt;
  const named = g.__ljos_colorOf;
  const U = 65535;
  const make = g.__ljos_color;
  const proto = Object.getPrototypeOf(make(0, 0, 0, 0));
  const isColor = (v) => v !== null && typeof v === "object" && Object.getPrototypeOf(v) === proto;
  // A colour, or the colour a string names; `null` for anything else.
  const colorOf = (v) => (isColor(v) ? v : typeof v === "string" ? named(v) : null);
  const percent = (factor, usual) => {
    const f = factor === undefined ? usual : Number(factor);
    // The nearest whole hundredths: 1.15 is 115 though it falls short.
    return Math.round(f * 100);
  };
  const hsv = (c) => [
    c.hsvHue < 0 ? 0 : Math.round(c.hsvHue * 36000),
    Math.round(c.hsvSaturation * U),
    Math.round(c.hsvValue * U),
  ];
  // Back to red, green and blue in single precision at every step, which
  // is what decides the last bit where a channel falls half way between
  // two (found by comparing every mix of precisions with qml6's results).
  const f32 = Math.fround;
  const fromHsv = (H, S, V, c) => {
    const h = f32(H / 6000);
    const i = Math.floor(h);
    const f = f32(h - i);
    const s = f32(S / U);
    const v = f32(V / U);
    const ch = (x) => Math.round(f32(f32(v * x) * U));
    const p = ch(f32(1 - s));
    const q = ch(f32(1 - f32(s * f)));
    const t = ch(f32(1 - f32(s * f32(1 - f))));
    const a = Math.round(c.a * U);
    switch (i) {
      case 0: return make(V, t, p, a);
      case 1: return make(q, V, p, a);
      case 2: return make(p, V, t, a);
      case 3: return make(p, q, V, a);
      case 4: return make(t, p, V, a);
      default: return make(V, p, q, a);
    }
  };
  // An invalid colour stays invalid through these, as in qml6.
  const lighter = (c, by) => {
    if (!(by > 0) || !c.valid) return c;
    if (by < 100) return darker(c, Math.trunc(10000 / by));
    let [h, s, v] = hsv(c);
    v = Math.trunc(v * by / 100);
    if (v > U) {
      // What does not fit in the value comes off the saturation.
      s = Math.max(0, s - (v - U));
      v = U;
    }
    return fromHsv(h, s, v, c);
  };
  const darker = (c, by) => {
    if (!(by > 0) || !c.valid) return c;
    if (by < 100) return lighter(c, Math.trunc(10000 / by));
    const [h, s, v] = hsv(c);
    return fromHsv(h, s, Math.trunc(v * 100 / by), c);
  };
  Qt.lighter = function (color, factor) {
    const c = colorOf(color);
    return c === null ? null : lighter(c, percent(factor, 1.5));
  };
  Qt.darker = function (color, factor) {
    const c = colorOf(color);
    return c === null ? null : darker(c, percent(factor, 2));
  };
  Qt.tint = function (base, tint) {
    const b = colorOf(base);
    const t = colorOf(tint);
    if (b === null || t === null) return null;
    const a = t.a;
    if (a === 1 || !t.valid) return t;
    if (a === 0) return b;
    const rest = 1 - a;
    return rgba(t.r * a + b.r * rest, t.g * a + b.g * rest, t.b * a + b.b * rest, a + b.a * rest);
  };
  Qt.alpha = function (color, alpha) {
    const c = colorOf(color);
    if (c === null) return null;
    if (c.valid) return rgba(c.r, c.g, c.b, Number(alpha));
    // Qt sets the alpha of an invalid colour and leaves it invalid.
    const n = Number(alpha);
    const a = Number.isNaN(n) ? 0 : Math.min(1, Math.max(0, n));
    const ch = (v) => Math.round(v * U);
    return make(ch(c.r), ch(c.g), ch(c.b), Math.round(Math.fround(a) * U), false);
  };
  // Qt reads the argument as a string, whatever it is: a colour reads as
  // its own name, `undefined` and `null` as "" (seen in qml6).
  Qt.color = function (name) {
    if (arguments.length < 1) throw new Error("Insufficient arguments");
    if (arguments.length > 1) throw new Error("Too many arguments");
    if (isColor(name)) return name;
    const text = name === undefined || name === null ? "" : String(name);
    const c = named(text);
    if (c === null) throw new Error('"' + text + '" is not a valid color name');
    return c;
  };
  Qt.colorEqual = function (a, b) {
    const one = (v) => {
      if (isColor(v)) return v;
      if (typeof v !== "string") throw new Error("Qt.colorEqual(): Invalid arguments");
      const c = named(v);
      if (c === null) throw new Error("Qt.colorEqual(): Invalid color name");
      return c;
    };
    if (arguments.length !== 2) throw new Error("Qt.colorEqual(): Invalid arguments");
    return one(a) === one(b);
  };

  // A colour has the same four of its own: `c.lighter(2)` is
  // `Qt.lighter(c, 2)`, seen in qml6.
  for (const [name, f] of [
    ["lighter", function (factor) { return Qt.lighter(this, factor); }],
    ["darker", function (factor) { return Qt.darker(this, factor); }],
    ["alpha", function (value) { return Qt.alpha(this, value); }],
    ["tint", function (tint) { return Qt.tint(this, tint); }],
    // Ljós's home for `Qt.colorEqual` (docs/DIALECT.md §4.3.1).
    ["equals", function (other) { return Qt.colorEqual(this, other); }],
  ]) {
    Object.defineProperty(proto, name, { value: f, writable: true, configurable: true });
  }

  // `rect.color.a = 0.5`, compiled, asks the colour for itself with one
  // channel changed (see `__ljos_vt`).
  Object.defineProperty(proto, "__ljos_with", {
    value: function (member, value) {
      const c = this;
      const pick = (name) => (name === member ? value : c[name]);
      // Qt 6.12.1: a hue or another of the three out of range leaves no
      // colour, unlike in `Qt.hsva`, which bounds it. A hue of -1 is the
      // one a grey has.
      const byHue = (of, hue, saturation, last) => {
        const n = f32(Number(value));
        if (!((n >= 0 && n <= 1) || (member === hue && n === -1))) return make(0, 0, 0, U, false);
        const part = (name) => (name === member ? n : c[name]);
        return of(part(hue), part(saturation), part(last), c.a);
      };
      switch (member) {
        case "r": case "g": case "b": case "a":
          return rgba(pick("r"), pick("g"), pick("b"), pick("a"));
        case "hsvHue": case "hsvSaturation": case "hsvValue":
          return byHue(hsva, "hsvHue", "hsvSaturation", "hsvValue");
        case "hslHue": case "hslSaturation": case "hslLightness":
          return byHue(hsla, "hslHue", "hslSaturation", "hslLightness");
        case "valid":
          throw new TypeError("Cannot assign to read-only property \"valid\"");
        default:
          return undefined;
      }
    },
    writable: true, configurable: true,
  });
})();
"##;
