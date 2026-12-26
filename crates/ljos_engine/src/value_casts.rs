//! The value types a script names (`v as int`, `v instanceof Q.point`), and
//! what a cast to one gives. Which names are value types is the compiler's
//! to say (`ljos_compiler`, `VALUE_TYPES`); a script file asks its module
//! (`__ljos_module`).

/// Defines `__ljos_valueTypes` and `__ljos_valueTypesAsserted`, the value
/// types by name for a file as it is and for one of `pragma
/// ValueTypeBehavior: Assertable`, and `__ljos_valueTypeIn(module, name)`.
/// They are made at the first read: few programs name one. Runs after the
/// colours.
pub(crate) const TYPES: &str = r##"
(function () {
  "use strict";
  const g = globalThis;
  const ofQml = new Set(["bool", "date", "double", "int", "point", "real", "rect", "regexp", "size", "string",
    "url", "var", "variant"]);
  const ofQuick = new Set(["color", "font", "matrix4x4", "quaternion", "vector2d", "vector3d", "vector4d"]);
  let sets;
  const made = () => (sets ??= define());
  Object.defineProperty(g, "__ljos_valueTypes", { get: () => made().coerced, configurable: true });
  Object.defineProperty(g, "__ljos_valueTypesAsserted", { get: () => made().asserted, configurable: true });
  Object.defineProperty(g, "__ljos_valueTypeIn", {
    value: (module, name) => {
      const quick = module === "QtQuick" || module === "QtQuick.Window";
      return (quick || module === "QtQml") && ofQml.has(name) || quick && ofQuick.has(name)
        ? made().coerced[name] : undefined;
    },
  });

  function define() {
    const faces = g.__ljos_faces;
    const { point, size, rect, vector2d, vector3d, vector4d, quaternion, font } = faces;
    const color = g.__ljos_color;
    const kinds = new Map(Object.entries({ point, size, rect, vector2d, vector3d, vector4d, quaternion, font })
      .map(([name, face]) => [face.proto, name]));
    kinds.set(faces.intPoint.proto, "point");
    kinds.set(faces.intSize.proto, "size");
    kinds.set(Object.getPrototypeOf(color(0, 0, 0, 0)), "color");
    // Quick brings matrices, and may do so after this.
    let matrices;
    const identity = () => (typeof Qt.matrix4x4 === "function" ? Qt.matrix4x4() : undefined);
    const isMatrix = (proto) => {
      if (matrices === undefined) {
        const one = identity();
        if (one !== undefined) matrices = Object.getPrototypeOf(one);
      }
      return matrices !== undefined && proto === matrices;
    };
    // The value type `v` is of, where it is one with members.
    const kindOf = (v) => {
      if (v === null || typeof v !== "object") return undefined;
      const proto = Object.getPrototypeOf(v);
      if (kinds.has(proto)) return kinds.get(proto);
      if (isMatrix(proto)) return "matrix4x4";
      // A group that is a value to Qt, as a button's `icon` is.
      return __ljos_isValueGroup(v) || v.__ljos_with !== undefined ? "other" : undefined;
    };
    const isObject = (v) => v !== null && typeof v === "object"
      && (__ljos_isGroup(v) || Qt.isQtObject(v));
    const tagged = (tag) => (v) => Object.prototype.toString.call(v) === tag;

    const warn = (text) => {
      const place = g.__ljos_errorPlace(String(new Error().stack));
      g.__ljos_log(2, (place === null ? "" : place[0] + ":" + place[1] + ": ") + text);
    };
    const prevent = " Add 'pragma ValueTypeBehavior: Assertable' to prevent ";
    const coerced = (type) => warn("Coercing a value to " + type.text
      + " using a type assertion. This behavior is deprecated." + prevent + "it.");
    const unmade = (type, v) => warn("Could not find any constructor for value type " + type.name
      + " to call with value " + String(v));
    const nullFor = (what) => warn("Coercing " + what + " mistakenly yields null rather than undefined."
      + prevent + "this.");

    // A value of `face` with the members `v` has, and `rest` for others.
    const members = (face, rest) => (v) => face.make(...face.fields.map((name, i) => {
      const member = v[name];
      return member === undefined ? rest[i] : member;
    }));
    // Qt 6.11: an object of any kind gives its members; what is none gives
    // no value.
    const structure = (face, rest) => {
      const from = members(face, rest);
      return (type, v, say) => {
        if (v === null || (typeof v !== "object" && typeof v !== "function")) {
          unmade(type, v);
          return undefined;
        }
        say(type);
        return from(v);
      };
    };
    // Qt 6.11: text is a vector or a quaternion too, with a warning that it
    // could not be made of it.
    const numbers = (face, rest) => {
      const from = structure(face, rest);
      return (type, v, say) => {
        if (typeof v !== "string") return from(type, v, say);
        say(type);
        unmade(type, v);
        const parts = v.split(",").map(Number);
        return face.make(...(parts.length === rest.length && !parts.some(Number.isNaN) ? parts : rest));
      };
    };
    const fontOf = (type, v, say) => {
      const text = typeof v === "string" && v !== "";
      if (!text && (v === null || (typeof v !== "object" && typeof v !== "function"))) {
        unmade(type, v);
        return undefined;
      }
      say(type);
      if (text) return font.base.__ljos_with("family", v);
      return font.keys.reduce((made, key) => {
        const member = v[key];
        return member === undefined ? made : made.__ljos_with(key, member) ?? made;
      }, font.base);
    };
    const matrixOf = (type, v, say) => {
      const plain = typeof v === "number" || typeof v === "boolean";
      if (!plain) say(type);
      if (v === null || (typeof v !== "object" && typeof v !== "function")) unmade(type, v);
      return plain ? undefined : identity();
    };
    const colorOf = (type, v, say) => {
      if (v === undefined) return undefined;
      say(type);
      if (kindOf(v) === "color") return v;
      return (typeof v === "string" ? g.__ljos_colorOf(v) : null) ?? color(0, 0, 0, 65535, false);
    };
    const converted = (convert) => (type, v, say) => {
      say(type);
      return convert(v);
    };

    // Qt 6.11: `new Q.point(from)` makes a value as a cast does, and says
    // nothing of it. Nothing given is the type as it is at first, more than
    // one thing given is the first, and what a cast makes nothing of throws.
    // Only a matrix is made whatever is given.
    const anew = (type, v) => {
      const made = type.make(type, v === undefined ? {} : v, () => {});
      if (made !== undefined) return made;
      if (type.name === "matrix4x4") return identity();
      throw new TypeError("Passing incompatible arguments to C++ functions from JavaScript is not allowed.");
    };

    // What `is` says is a value of the type; `make` makes one of what is
    // not, and has `say` tell of it. A whole number is an int and a real: a
    // script's numbers do not say which, and a url is a string here as its
    // text is.
    const types = {
      int: { text: "QML/int", is: (v) => typeof v === "number" && (v | 0) === v, make: converted((v) => Number(v) | 0) },
      double: { text: "QML/double", is: (v) => typeof v === "number", make: converted(Number) },
      bool: { text: "QML/bool", is: (v) => typeof v === "boolean", make: converted(Boolean) },
      string: { text: "QML/string", is: (v) => typeof v === "string", make: converted(String) },
      url: { text: "QML/url", is: (v) => typeof v === "string", make: converted(() => "") },
      date: { text: "QML/date", is: tagged("[object Date]"), make: converted(() => new Date(NaN)) },
      // Qt 6.11: an expression is said to be coerced to what it is.
      regexp: {
        text: "QML/regexp",
        is: tagged("[object RegExp]"),
        make: converted(() => new RegExp("")),
        warns: true,
      },
      variant: { text: "QML/variant", is: (v, kind) => kind === undefined && !isObject(v), make: (_, v) => v },
      color: { text: "QtQuick/color", make: colorOf },
      font: { text: "QtQuick/font", make: fontOf },
      point: { text: "QML/point", make: structure(point, [0, 0]) },
      size: { text: "QML/size", make: structure(size, [-1, -1]) },
      rect: { text: "QML/rect", make: structure(rect, [0, 0, 0, 0]) },
      vector2d: { text: "QtQuick/vector2d", make: numbers(vector2d, [0, 0]) },
      vector3d: { text: "QtQuick/vector3d", make: numbers(vector3d, [0, 0, 0]) },
      vector4d: { text: "QtQuick/vector4d", make: numbers(vector4d, [0, 0, 0, 0]) },
      quaternion: { text: "QtQuick/quaternion", make: numbers(quaternion, [1, 0, 0, 0]) },
      matrix4x4: { text: "QtQuick/matrix4x4", make: matrixOf },
    };

    // Qt 6.11: a cast that has no value to give gives null for some and
    // undefined for others, and says so in a warning.
    const casts = {
      coerced: (type) => (v) => {
        const kind = kindOf(v);
        if (type.is(v, kind)) {
          if (type.warns) coerced(type);
          return v;
        }
        if (kind !== undefined) {
          nullFor("between incompatible value types");
          return null;
        }
        if (isObject(v)) {
          if (type.structured) nullFor("from instances of object types to value types");
          return null;
        }
        return type.make(type, v, coerced);
      },
      asserted: (type) => (v) => (type.is(v, kindOf(v)) ? v
        : isObject(v) && !type.structured && type.name !== "variant" ? null : undefined),
    };

    // Qt 6.11: a write to a member of the type itself does nothing.
    const kept = { set: () => true, defineProperty: () => true };
    const face = (type, cast) => {
      const own = type.structured
        ? function (from) {
          if (new.target === undefined) {
            throw new TypeError("Function can only be called with |new|.");
          }
          return anew(type, from);
        }
        : {};
      if (type.structured) Object.defineProperty(own, "name", { value: "" });
      Object.defineProperty(own, Symbol.hasInstance, { value: (v) => type.is(v, kindOf(v)) });
      Object.defineProperty(own, "toString", { value: () => type.text });
      const shown = new Proxy(own, kept);
      g.__ljos_casting(shown, cast(type));
      return shown;
    };
    const set = (cast) => {
      const all = {};
      for (const type of Object.values(types)) all[type.name] = face(type, cast);
      all.real = all.double;
      all.var = all.variant;
      return Object.freeze(all);
    };
    for (const [name, type] of Object.entries(types)) {
      type.name = name;
      type.structured = type.is === undefined;
      type.is ??= (_, kind) => kind === name;
    }
    return { coerced: set(casts.coerced), asserted: set(casts.asserted) };
  }
})();
"##;
