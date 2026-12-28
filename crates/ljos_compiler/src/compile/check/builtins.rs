//! What a script of a file in Ljós's API may use that is not QML's: the
//! members TypeScript's es2024 library gives the built-ins, with the types
//! it gives them. A member whose type the checker cannot say yet is let by
//! (`Ty::ERROR`, or one of the `UNTYPED` lists): "has no member of that
//! name" is said only of what the library has not.
//!
//! A readonly array has the methods that leave it as it is, and a mutable
//! one (`T[]`) the mutators too. What a method makes from an array (`map`,
//! `filter`, `slice`, `concat`, `splice`, `toSorted`) is a new `T[]`,
//! whatever the array it is made from. `String.prototype.arg` is Qt's, and
//! takes a string, a number or a boolean.

use super::expr::TO_STRING_TAG;
use super::ty::{Arena, Field, Global, Indexed, Kind, Method, Param, Sig, Ty, Web};

/// The globals a script may name, by name.
pub(super) fn global(name: &str) -> Option<Global> {
    Some(match name {
        "Math" => Global::Math,
        "Number" => Global::Number,
        "String" => Global::String,
        "console" => Global::Console,
        "Qt" => Global::Qt,
        "qsTr" => Global::QsTr,
        "qsTrId" => Global::QsTrId,
        "Map" => Global::Map,
        "Array" => Global::Array,
        "JSON" => Global::Json,
        "Object" => Global::Object,
        "Promise" => Global::Promise,
        "encodeURIComponent" => Global::Uri("encodeURIComponent"),
        "decodeURIComponent" => Global::Uri("decodeURIComponent"),
        "encodeURI" => Global::Uri("encodeURI"),
        "decodeURI" => Global::Uri("decodeURI"),
        _ => return None,
    })
}

const MATH_CONSTANTS: &[&str] = &[
    "E", "LN10", "LN2", "LOG10E", "LOG2E", "PI", "SQRT1_2", "SQRT2",
];
/// `Math`'s functions of one number.
const MATH_UNARY: &[&str] = &[
    "abs", "acos", "acosh", "asin", "asinh", "atan", "atanh", "cbrt", "ceil", "clz32", "cos",
    "cosh", "exp", "expm1", "floor", "fround", "log", "log10", "log1p", "log2", "round", "sign",
    "sin", "sinh", "sqrt", "tan", "tanh", "trunc",
];
const NUMBER_CONSTANTS: &[&str] = &[
    "EPSILON",
    "MAX_SAFE_INTEGER",
    "MAX_VALUE",
    "MIN_SAFE_INTEGER",
    "MIN_VALUE",
    "NaN",
    "NEGATIVE_INFINITY",
    "POSITIVE_INFINITY",
];
const CONSOLE: &[&str] = &["log", "warn", "error"];
/// `Object`'s functions the checker types.
const OBJECT_STATICS: &[&str] = &[
    "assign",
    "entries",
    "freeze",
    "getOwnPropertyNames",
    "groupBy",
    "hasOwn",
    "is",
    "isExtensible",
    "isFrozen",
    "isSealed",
    "keys",
    "values",
];
/// The rest of them. DECISION: those that reach an object's prototype or
/// describe its properties take and give `any` in TypeScript's library,
/// and what `fromEntries` makes is not typed here yet: they are let by.
const OBJECT_STATICS_UNTYPED: &[&str] = &[
    "create",
    "defineProperties",
    "defineProperty",
    "fromEntries",
    "getOwnPropertyDescriptor",
    "getOwnPropertyDescriptors",
    "getOwnPropertySymbols",
    "getPrototypeOf",
    "preventExtensions",
    "seal",
    "setPrototypeOf",
];
/// `Promise`'s functions, ES2024's: what each takes and gives hangs on its
/// argument or type argument, so the checker types them at the call
/// (`Checker::promise_static`).
const PROMISE_STATICS: &[&str] = &[
    "resolve",
    "reject",
    "all",
    "allSettled",
    "race",
    "any",
    "withResolvers",
];

/// What `global.name` is.
pub(super) fn global_member(arena: &mut Arena, global: Global, name: &str) -> Option<Ty> {
    let method = |arena: &mut Arena, name: &'static str| {
        arena.intern(Kind::Method(Ty::VOID, Method::Static(global, name)))
    };
    match global {
        // Its type is not modelled: let by.
        Global::Number
        | Global::String
        | Global::Map
        | Global::Array
        | Global::Object
        | Global::Promise
        | Global::Class(_)
            if name == "prototype" =>
        {
            Some(Ty::ERROR)
        }
        Global::Map if name == "groupBy" => Some(method(arena, "groupBy")),
        Global::Object if OBJECT_STATICS_UNTYPED.contains(&name) => Some(Ty::ERROR),
        Global::Math if MATH_CONSTANTS.contains(&name) => Some(Ty::NUMBER),
        Global::Math => {
            let found = MATH_UNARY
                .iter()
                .chain(["atan2", "pow", "max", "min", "hypot", "random", "imul"].iter())
                .find(|known| **known == name)?;
            Some(method(arena, found))
        }
        Global::Number if NUMBER_CONSTANTS.contains(&name) => Some(Ty::NUMBER),
        Global::Number => {
            let found = [
                "isFinite",
                "isInteger",
                "isNaN",
                "isSafeInteger",
                "parseFloat",
                "parseInt",
            ]
            .into_iter()
            .find(|known| *known == name)?;
            Some(method(arena, found))
        }
        Global::String => {
            let found = ["fromCharCode", "fromCodePoint", "raw"]
                .into_iter()
                .find(|known| *known == name)?;
            Some(method(arena, found))
        }
        Global::Console => {
            let found = CONSOLE.iter().find(|known| **known == name)?;
            Some(method(arena, found))
        }
        Global::Array => {
            let found = ["from", "isArray", "of"]
                .into_iter()
                .find(|known| *known == name)?;
            Some(method(arena, found))
        }
        Global::Json => {
            let found = ["parse", "stringify"]
                .into_iter()
                .find(|known| *known == name)?;
            Some(method(arena, found))
        }
        Global::Object => {
            let found = OBJECT_STATICS.iter().find(|known| **known == name)?;
            Some(method(arena, found))
        }
        Global::Promise => {
            let found = PROMISE_STATICS.iter().find(|known| **known == name)?;
            Some(method(arena, found))
        }
        Global::Class(class) => super::web::static_member(arena, class, name),
        Global::Qt
        | Global::QsTr
        | Global::QsTrId
        | Global::Map
        | Global::Fetch
        | Global::Uri(_) => None,
    }
}

/// Whether `global.name` is a constant (`Math.PI`), which is only read.
pub(super) fn global_constant(global: Global, name: &str) -> bool {
    match global {
        Global::Math => MATH_CONSTANTS.contains(&name),
        Global::Number => NUMBER_CONSTANTS.contains(&name),
        Global::Class(Web::Uint8Array) => name == "BYTES_PER_ELEMENT",
        _ => false,
    }
}

fn param(name: &str, ty: Ty) -> Param {
    Param {
        name: name.into(),
        ty,
        optional: false,
        written: None,
    }
}

fn optional(name: &str, ty: Ty) -> Param {
    Param {
        optional: true,
        ..param(name, ty)
    }
}

fn sig(params: Vec<Param>, rest: Option<Ty>, ret: Ty) -> Sig {
    Sig {
        generics: Box::new([]),
        params: params.into_boxed_slice(),
        rest,
        ret,
        guard: None,
    }
}

/// How a class among the globals is made, where it is one `new` makes:
/// `Promise<T>(executor)`. Called without `new`, it throws.
pub(super) fn made_with_new(arena: &mut Arena, global: Global) -> Option<String> {
    match global {
        Global::Promise => Some("Promise<T>(executor)".into()),
        Global::Map => Some("Map<K, V>()".into()),
        Global::Class(class) => {
            super::web::construct(arena, class).map(|_| format!("{}(…)", class.name()))
        }
        _ => None,
    }
}

/// What calling a global itself takes and gives: `Number(x)`, `qsTr(…)`.
pub(super) fn global_call(arena: &mut Arena, global: Global) -> Option<Sig> {
    let primitive = arena.union([Ty::STRING, Ty::NUMBER, Ty::BOOLEAN]);
    Some(match global {
        Global::Number => sig(vec![param("value", primitive)], None, Ty::NUMBER),
        // `String(x)` writes any value as text, as `${x}` does.
        Global::String => sig(vec![param("value", Ty::UNKNOWN)], None, Ty::STRING),
        Global::QsTr => sig(
            vec![
                param("text", Ty::STRING),
                optional("disambiguation", Ty::STRING),
                optional("n", Ty::NUMBER),
            ],
            None,
            Ty::STRING,
        ),
        Global::QsTrId => sig(
            vec![param("id", Ty::STRING), optional("n", Ty::NUMBER)],
            None,
            Ty::STRING,
        ),
        Global::Fetch => super::web::fetch(arena),
        Global::Uri(_) => sig(vec![param("text", Ty::STRING)], None, Ty::STRING),
        Global::Math
        | Global::Console
        | Global::Qt
        | Global::Map
        | Global::Array
        | Global::Json
        | Global::Object
        | Global::Promise
        | Global::Class(_) => return None,
    })
}

/// A primitive's kind, for its members.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Primitive {
    String,
    Number,
    Boolean,
}

const STRING_METHODS: &[&str] = &[
    "anchor",
    "arg",
    "at",
    "big",
    "blink",
    "bold",
    "charAt",
    "charCodeAt",
    "codePointAt",
    "concat",
    "endsWith",
    "fixed",
    "fontcolor",
    "fontsize",
    "includes",
    "indexOf",
    "isWellFormed",
    "italics",
    "lastIndexOf",
    "link",
    "localeCompare",
    "normalize",
    "padEnd",
    "padStart",
    "repeat",
    "replace",
    "replaceAll",
    "search",
    "slice",
    "small",
    "split",
    "startsWith",
    "strike",
    "sub",
    "substr",
    "substring",
    "sup",
    "toLocaleLowerCase",
    "toLocaleUpperCase",
    "toLowerCase",
    "toString",
    "toUpperCase",
    "toWellFormed",
    "trim",
    "trimEnd",
    "trimLeft",
    "trimRight",
    "trimStart",
];
const NUMBER_METHODS: &[&str] = &[
    "toExponential",
    "toFixed",
    "toLocaleString",
    "toPrecision",
    "toString",
];

/// What `value.name` is on a string, a number or a boolean.
pub(super) fn primitive_member(
    arena: &mut Arena,
    receiver: Ty,
    primitive: Primitive,
    name: &str,
) -> Option<Ty> {
    let methods = match primitive {
        Primitive::String if name == "length" => return Some(Ty::NUMBER),
        Primitive::String => STRING_METHODS,
        Primitive::Number => NUMBER_METHODS,
        Primitive::Boolean => &["toString"][..],
    };
    let found = methods.iter().find(|known| **known == name)?;
    Some(arena.intern(Kind::Method(receiver, Method::Primitive(found))))
}

/// Whether a string, a number or a boolean has the method `name`, as
/// `primitive_member` gives it, without making its type.
pub(super) fn primitive_method(primitive: Primitive, name: &str) -> bool {
    match primitive {
        Primitive::String => STRING_METHODS.contains(&name),
        Primitive::Number => NUMBER_METHODS.contains(&name),
        Primitive::Boolean => name == "toString",
    }
}

/// The name of a method that a string, a number or a boolean has, as
/// `primitive_member` gives them.
pub(super) fn primitive_method_name(name: &str) -> Option<&'static str> {
    STRING_METHODS
        .iter()
        .chain(NUMBER_METHODS)
        .find(|known| **known == name)
        .copied()
}

/// The method `name` of each primitive (`Ty::STRING`, `Ty::NUMBER`,
/// `Ty::BOOLEAN`) that has it, as the function it is as a value
/// (`method_sig`): what `Checker::primitive_shape_takes` holds a field
/// `name` to, as tsc holds `{ toFixed: () => number }` to `toFixed`'s
/// signature where a number is given.
pub(super) fn primitive_member_values(arena: &mut Arena, name: &'static str) -> Vec<(Ty, Ty)> {
    let mut made = Vec::new();
    for (receiver, primitive) in [
        (Ty::STRING, Primitive::String),
        (Ty::NUMBER, Primitive::Number),
        (Ty::BOOLEAN, Primitive::Boolean),
    ] {
        if !primitive_method(primitive, name) {
            continue;
        }
        if let Some(sig) = method_sig(arena, receiver, Method::Primitive(name)) {
            made.push((receiver, arena.function(sig)));
        }
    }
    made
}

pub(super) const ARRAY_READ: &[&str] = &[
    "at",
    "concat",
    "entries",
    "every",
    "filter",
    "find",
    "findIndex",
    "findLast",
    "findLastIndex",
    "flat",
    "flatMap",
    "forEach",
    "includes",
    "indexOf",
    "join",
    "keys",
    "lastIndexOf",
    "map",
    "reduce",
    "reduceRight",
    "slice",
    "some",
    "toReversed",
    "toSorted",
    "toSpliced",
    "values",
    "with",
];
/// The string keys lib.es2024 gives every array, a readonly one too, as
/// tsc 7.0.2's `keyof readonly unknown[]` lists them: `keyof` of an array
/// or a tuple is these, `ARRAY_WRITE` for a mutable one, and `number`.
/// DECISION: its symbol keys (`[Symbol.iterator]`, `[Symbol.unscopables]`)
/// are left out, as a script writes no symbol value they would take.
pub(super) const ARRAY_KEYS: &[&str] = &[
    "at",
    "concat",
    "entries",
    "every",
    "filter",
    "find",
    "findIndex",
    "findLast",
    "findLastIndex",
    "flat",
    "flatMap",
    "forEach",
    "includes",
    "indexOf",
    "join",
    "keys",
    "lastIndexOf",
    "length",
    "map",
    "reduce",
    "reduceRight",
    "slice",
    "some",
    "toLocaleString",
    "toReversed",
    "toSorted",
    "toSpliced",
    "toString",
    "values",
    "with",
];
/// What changes an array in place: only a mutable one has them.
pub(super) const ARRAY_WRITE: &[&str] = &[
    "copyWithin",
    "fill",
    "pop",
    "push",
    "reverse",
    "shift",
    "sort",
    "splice",
    "unshift",
];

/// The member TypeScript's library gives every object that the checker
/// has no type for, as its `Function` gives `any`: an object type naming it
/// may be one a value meets, which only the member's type would settle. The
/// rest are typed ([`OBJECT_MEMBERS`]).
pub(super) const OBJECT_UNTYPED: &[&str] = &["constructor"];

/// [`OBJECT_UNTYPED`], of a string's: what they give is a regular
/// expression's.
pub(super) const STRING_UNTYPED: &[&str] = &["match", "matchAll"];

/// [`OBJECT_UNTYPED`], of a function's: the rest are [`function_member`]'s.
pub(super) const FUNCTION_UNTYPED: &[&str] =
    &["apply", "arguments", "bind", "call", "caller", "prototype"];

/// What `f.name` is of a function.
pub(super) fn function_member(arena: &mut Arena, name: &str) -> Option<Ty> {
    match name {
        "length" => Some(Ty::NUMBER),
        "name" => Some(Ty::STRING),
        "toString" | "toLocaleString" => Some(to_string(arena)),
        _ => None,
    }
}

/// What `toString` and `toLocaleString` are on any object that has no
/// other: `() => string`.
pub(super) fn to_string(arena: &mut Arena) -> Ty {
    arena.function(sig(vec![], None, Ty::STRING))
}

/// `() => T`: the `valueOf` of a string, a number, a boolean or a symbol,
/// each with the type `T` it is of, as lib's `String` and the rest have it.
pub(super) fn values_of(arena: &mut Arena) -> Vec<(Ty, Ty)> {
    [Ty::STRING, Ty::NUMBER, Ty::BOOLEAN, Ty::SYMBOL]
        .into_iter()
        .map(|of| (of, arena.function(sig(vec![], None, of))))
        .collect()
}

/// An array's `toLocaleString`, called: lib's overloads of none and of the
/// locales and options, in one.
pub(super) fn array_to_locale(arena: &mut Arena) -> Ty {
    let made = to_locale(arena);
    arena.function(made)
}

/// `(locales?: string | readonly string[], options?) => string`.
///
/// DECISION: the options are lib's `Intl`, which has no types here.
pub(super) fn to_locale(arena: &mut Arena) -> Sig {
    let several = arena.array(Ty::STRING, true);
    let locales = arena.or(Ty::STRING, several);
    sig(
        vec![optional("locales", locales), optional("options", Ty::ERROR)],
        None,
        Ty::STRING,
    )
}

/// The members TypeScript's library gives every object, as its `Object`
/// types them, but for the one the checker does not ([`OBJECT_UNTYPED`]).
pub(super) const OBJECT_MEMBERS: &[&str] = &[
    "hasOwnProperty",
    "isPrototypeOf",
    "propertyIsEnumerable",
    "toLocaleString",
    "toString",
    "valueOf",
];

/// What `name` is on any object that has no other, one of
/// [`OBJECT_MEMBERS`]: made once, with the arena (`Arena::object_given`).
pub(super) fn object_member(arena: &mut Arena, name: &str) -> Option<Ty> {
    let (params, ret) = match name {
        "toString" | "toLocaleString" => return Some(to_string(arena)),
        "hasOwnProperty" | "propertyIsEnumerable" => {
            let key = arena.union([Ty::STRING, Ty::NUMBER, Ty::SYMBOL]);
            (vec![param("v", key)], Ty::BOOLEAN)
        }
        "isPrototypeOf" => (vec![param("v", Ty::NON_NULLISH)], Ty::BOOLEAN),
        "valueOf" => (vec![], Ty::OBJECT),
        _ => return None,
    };
    Some(arena.function(sig(params, None, ret)))
}

/// What `array.name` is.
pub(super) fn array_member(arena: &mut Arena, receiver: Ty, name: &str) -> Option<Ty> {
    if name == "length" {
        return Some(Ty::NUMBER);
    }
    let Kind::Array { readonly, .. } = *arena.kind(receiver) else {
        return None;
    };
    let found = ARRAY_READ
        .iter()
        .chain(if readonly { &[][..] } else { ARRAY_WRITE }.iter())
        .find(|known| **known == name)?;
    Some(arena.intern(Kind::Method(receiver, Method::Array(found))))
}

/// `name` as the member of an array it names: a method of a mutable
/// array's ([`ARRAY_READ`], [`ARRAY_WRITE`]), or its `toString` or
/// `toLocaleString`. What `Arena` makes an array's members for, where an
/// object type names one.
pub(super) fn array_member_name(name: &str) -> Option<&'static str> {
    ARRAY_READ
        .iter()
        .chain(ARRAY_WRITE)
        .chain(&["toString", "toLocaleString"])
        .find(|known| **known == name)
        .copied()
}

/// The member `name` of the array `receiver` (not a readonly one's
/// writes) as the function it is as a value (`value_sig`), or its
/// `toString`: what `Checker::meets` holds it to where an object type is
/// wanted.
pub(super) fn array_member_value(
    arena: &mut Arena,
    receiver: Ty,
    name: &'static str,
) -> Option<Ty> {
    let Kind::Array { readonly, .. } = *arena.kind(receiver) else {
        return None;
    };
    if matches!(name, "toString" | "toLocaleString") {
        return Some(to_string(arena));
    }
    if !ARRAY_READ.contains(&name) && (readonly || !ARRAY_WRITE.contains(&name)) {
        return None;
    }
    let sig = value_sig(arena, receiver, Method::Array(name))?;
    Some(arena.function(sig))
}

/// The member `name` of `receiver`, a `Map`, a `Promise`, an object of the
/// web's or a global, a method as the function it is as a value: what
/// `Checker::takes` holds it to where an object type is wanted.
pub(super) fn library_member_value(arena: &mut Arena, receiver: Ty, name: &str) -> Option<Ty> {
    let found = match *arena.kind(receiver) {
        Kind::Map { .. } => map_member(arena, receiver, name),
        Kind::Promise(_) => super::web::promise_member(arena, receiver, name),
        Kind::Web(class) => super::web::member(arena, receiver, class, name),
        Kind::Global(global) => global_member(arena, global, name),
        _ => None,
    }?;
    let Kind::Method(receiver, method) = *arena.kind(found) else {
        return Some(found);
    };
    // One with no signature is let by, as a call of it is.
    let sig = value_sig(arena, receiver, method);
    Some(sig.map_or(Ty::ERROR, |sig| arena.function(sig)))
}

/// A generator's members, none of which the checker gives a type.
pub(super) const GENERATOR_UNTYPED: &[&str] = &["next", "return", "throw"];

/// What TypeScript's library gives an `IteratorObject` beside those three.
pub(super) const ITERATOR_HELPERS: &[&str] = &[
    "drop", "every", "filter", "find", "flatMap", "forEach", "map", "reduce", "some", "take",
    "toArray",
];

/// The member `name` of a generator or an iterator. The helpers are
/// `IteratorObject`'s, which what an array's, a string's or a `Map`'s own
/// method gives is, and a generator: not the interfaces `Iterator` and
/// `IterableIterator`, nor one that is asynchronous.
///
/// DECISION: what `next`, `return` and `throw` give is lib's
/// `IteratorResult`, which is not typed here yet: let by.
pub(super) fn iterator_member(arena: &mut Arena, receiver: Ty, name: &str) -> Option<Ty> {
    if GENERATOR_UNTYPED.contains(&name) {
        return Some(Ty::ERROR);
    }
    let found = ITERATOR_HELPERS.iter().find(|known| **known == name)?;
    is_iterator_object(arena, receiver)
        .then(|| arena.intern(Kind::Method(receiver, Method::Iterator(found))))
}

/// Whether `ty` is lib's `IteratorObject`, or one that extends it.
fn is_iterator_object(arena: &Arena, ty: Ty) -> bool {
    match arena.kind(ty) {
        Kind::Generator { asynchronous, .. } => !asynchronous,
        Kind::Iterator {
            asynchronous,
            class,
            ..
        } => !asynchronous && class.is_some_and(|class| class != "IterableIterator"),
        _ => false,
    }
}

/// What TypeScript's library writes the `[Symbol.toStringTag]` of a value
/// of its type `ty` as: a text where the type is told by it, `string` where
/// it is not.
pub(super) fn string_tag(arena: &mut Arena, ty: Ty) -> Option<Ty> {
    match arena.kind(ty) {
        Kind::Web(Web::Uint8Array) => Some(arena.str("Uint8Array")),
        Kind::Web(Web::ArrayBuffer) => Some(arena.str("ArrayBuffer")),
        Kind::Web(Web::DisposableStack | Web::AsyncDisposableStack)
        | Kind::Map { .. }
        | Kind::Promise(_)
        | Kind::Symbol => Some(Ty::STRING),
        _ => is_iterator_object(arena, ty).then_some(Ty::STRING),
    }
}

/// What TypeScript's library writes `name` as of a `Response` or a
/// `Request`, where a script may not read it here: what an intersection
/// with one is `never` by (`Response & { type: "a" }`).
pub(super) fn web_beside(arena: &mut Arena, ty: Ty, name: &str) -> Option<Ty> {
    let Kind::Web(class) = *arena.kind(ty) else {
        return None;
    };
    let texts: &[&str] = match (class, name) {
        (Web::Response, "type") => &[
            "basic",
            "cors",
            "default",
            "error",
            "opaque",
            "opaqueredirect",
        ],
        (Web::Request, "cache") => &[
            "default",
            "force-cache",
            "no-cache",
            "no-store",
            "only-if-cached",
            "reload",
        ],
        (Web::Request, "credentials") => &["include", "omit", "same-origin"],
        (Web::Request, "destination") => &[
            "",
            "audio",
            "audioworklet",
            "document",
            "embed",
            "font",
            "frame",
            "iframe",
            "image",
            "manifest",
            "object",
            "paintworklet",
            "report",
            "script",
            "sharedworker",
            "style",
            "track",
            "video",
            "worker",
            "xslt",
        ],
        (Web::Request, "mode") => &["cors", "navigate", "no-cors", "same-origin"],
        (Web::Request, "redirect") => &["error", "follow", "manual"],
        (Web::Request, "referrerPolicy") => &[
            "",
            "no-referrer",
            "no-referrer-when-downgrade",
            "origin",
            "origin-when-cross-origin",
            "same-origin",
            "strict-origin",
            "strict-origin-when-cross-origin",
            "unsafe-url",
        ],
        (Web::Request, "integrity" | "referrer") => return Some(Ty::STRING),
        (Web::Request, "bodyUsed" | "keepalive") => return Some(Ty::BOOLEAN),
        _ => return None,
    };
    let texts: Vec<Ty> = texts.iter().map(|text| arena.str(text)).collect();
    Some(arena.union(texts))
}

/// The types of TypeScript's library the checker has none for, and lets by,
/// that an intersection may still be `never` by.
const LET_BY: &[&str] = &[
    "AggregateError",
    "BigInt64Array",
    "BigUint64Array",
    "DataView",
    "Date",
    "Error",
    "EvalError",
    "FinalizationRegistry",
    "Float32Array",
    "Float64Array",
    "Int16Array",
    "Int32Array",
    "Int8Array",
    "RangeError",
    "ReadonlyMap",
    "ReadonlySet",
    "ReferenceError",
    "RegExp",
    "Set",
    "SharedArrayBuffer",
    "SuppressedError",
    "SyntaxError",
    "TypeError",
    "URIError",
    "Uint16Array",
    "Uint32Array",
    "Uint8ClampedArray",
    "WeakMap",
    "WeakRef",
    "WeakSet",
];

/// `name` where it is one of [`LET_BY`].
pub(super) fn let_by(name: &str) -> Option<&'static str> {
    LET_BY.iter().find(|known| **known == name).copied()
}

/// The object type of the members of the library's type `name`, one of
/// [`LET_BY`], that a literal type may tell it by: those that are no
/// methods, and neither objects nor `any`.
pub(super) fn let_by_told(arena: &mut Arena, name: &'static str) -> Ty {
    let texts: &[&str] = match name {
        "RegExp" => &["flags", "source"],
        "DataView"
        | "Date"
        | "FinalizationRegistry"
        | "ReadonlyMap"
        | "ReadonlySet"
        | "Set"
        | "SharedArrayBuffer"
        | "WeakMap"
        | "WeakRef"
        | "WeakSet" => &[],
        _ if name.ends_with("Array") => &[],
        _ => &["message", "name"],
    };
    let numbers: &[&str] = match name {
        "ReadonlyMap" | "ReadonlySet" | "Set" => &["size"],
        "RegExp" => &["lastIndex"],
        "SharedArrayBuffer" => &["byteLength"],
        "DataView" => &["byteLength", "byteOffset"],
        _ if name.ends_with("Array") => {
            &["BYTES_PER_ELEMENT", "byteLength", "byteOffset", "length"]
        }
        _ => &[],
    };
    let flags: &[&str] = match name {
        "RegExp" => &[
            "dotAll",
            "global",
            "hasIndices",
            "ignoreCase",
            "multiline",
            "sticky",
            "unicode",
            "unicodeSets",
        ],
        _ => &[],
    };
    let tag = match name {
        "DataView" | "Set" | "WeakMap" | "WeakSet" => Some(Ty::STRING),
        "FinalizationRegistry" | "SharedArrayBuffer" | "WeakRef" => Some(arena.str(name)),
        _ if name.ends_with("Array") => Some(arena.str(name)),
        _ => None,
    };
    let field = |name: &str, ty: Ty| Field {
        name: name.into(),
        ty,
        optional: name == "stack",
        readonly: false,
        symbol: name == TO_STRING_TAG,
        numeric: false,
    };
    let mut fields: Vec<Field> = Vec::new();
    fields.extend(texts.iter().map(|name| field(name, Ty::STRING)));
    if texts.contains(&"message") {
        fields.push(field("stack", Ty::STRING));
    }
    fields.extend(numbers.iter().map(|name| field(name, Ty::NUMBER)));
    fields.extend(flags.iter().map(|name| field(name, Ty::BOOLEAN)));
    fields.extend(tag.map(|tag| field(TO_STRING_TAG, tag)));
    if fields.is_empty() {
        return Ty::NON_NULLISH;
    }
    arena.object(Indexed {
        fields: fields.into_boxed_slice(),
        ..Indexed::default()
    })
}

/// What a generator or an iterator gives one by one.
pub(super) fn yielded(arena: &Arena, receiver: Ty) -> Option<Ty> {
    match *arena.kind(receiver) {
        Kind::Generator { yields, .. } | Kind::Iterator { yields, .. } => Some(yields),
        _ => None,
    }
}

/// lib's `IteratorObject<T>` of what `yields` is.
pub(super) fn iterator_object(arena: &mut Arena, yields: Ty) -> Ty {
    arena.iterator("IteratorObject", yields)
}

/// `JSON.stringify`'s signature, where the values its replacer is given are
/// `value`.
pub(super) fn stringify(arena: &mut Arena, value: Ty) -> Sig {
    let replace = arena.function(sig(
        vec![param("key", Ty::STRING), param("value", value)],
        None,
        Ty::ERROR,
    ));
    let key = arena.or(Ty::STRING, Ty::NUMBER);
    let keys = arena.array(key, false);
    let replacer = arena.union([replace, keys, Ty::NULL]);
    sig(
        vec![
            param("value", Ty::UNKNOWN),
            optional("replacer", replacer),
            optional("space", key),
        ],
        None,
        Ty::STRING,
    )
}

/// A string's `replace` and `replaceAll`, where what their replacer is
/// given after the text found, any value of any number, is `args` as far as
/// that goes.
pub(super) fn text_replace(arena: &mut Arena, args: &[Ty]) -> Sig {
    let mut params = vec![param("substring", Ty::STRING)];
    params.extend(args.iter().map(|arg| param("args", *arg)));
    let replacer = arena.function(sig(params, Some(Ty::ERROR), Ty::STRING));
    let replacement = arena.or(Ty::STRING, replacer);
    sig(
        vec![
            param("search", Ty::STRING),
            param("replacement", replacement),
        ],
        None,
        Ty::STRING,
    )
}

const MAP_METHODS: &[&str] = &[
    "clear", "delete", "entries", "forEach", "get", "has", "keys", "set", "values",
];

/// The names of a `Map`'s members.
pub(super) fn map_names() -> impl Iterator<Item = &'static str> {
    ["size"].iter().chain(MAP_METHODS).copied()
}

pub(super) fn map_member(arena: &mut Arena, receiver: Ty, name: &str) -> Option<Ty> {
    if name == "size" {
        return Some(Ty::NUMBER);
    }
    let found = MAP_METHODS.iter().find(|known| **known == name)?;
    Some(arena.intern(Kind::Method(receiver, Method::Map(found))))
}

/// Whether `Checker::call` types a call of the built-in method itself, as
/// what it gives hangs on a callback's or an argument's type: read as a
/// value it is lib's generic function (`value_sig`), which says less.
pub(super) fn typed_at_call(method: Method) -> bool {
    matches!(
        method,
        Method::Array("map" | "flatMap" | "reduce" | "reduceRight" | "filter" | "flat")
            | Method::Promise(_)
            | Method::Static(Global::Array, "from" | "of")
            | Method::Static(
                Global::Object,
                "values" | "entries" | "freeze" | "assign" | "groupBy"
            )
            | Method::Static(Global::Map, "groupBy")
            | Method::Static(Global::Json, "stringify")
            | Method::Primitive("replace" | "replaceAll")
            | Method::Iterator("map" | "flatMap" | "reduce" | "filter" | "find")
            | Method::Static(Global::Promise, _)
            | Method::Web(
                Web::DisposableStack | Web::AsyncDisposableStack,
                "use" | "adopt"
            )
            | Method::Web(Web::Uint8Array, "reduce" | "reduceRight")
    )
}

/// What a built-in method read as a value is: the function its call
/// takes and gives (`method_sig`), or for those `Checker::call` types
/// itself (`typed_at_call`), TypeScript's lib signature, generic as lib's
/// is, so that it is compared where a function is wanted as any function
/// is (`Checker::member_one`).
///
/// DECISION: one signature stands for lib's overloads, the one that takes
/// what any of them does; what the subset does not write (`any`,
/// `Iterable`, tuples, `Readonly<T>`, `Awaited<T>`, `T & U`, a type
/// parameter's default) is the error, which lets by, so that a value is
/// never refused where tsc takes it. Where one signature cannot say what
/// tells the overloads apart (`reduce` given no initial value, `filter`
/// given a predicate that says no guard), it takes what tsc refuses.
/// `thisArg` is left out, as `this` is not the subset's.
pub(super) fn value_sig(arena: &mut Arena, receiver: Ty, method: Method) -> Option<Sig> {
    if !typed_at_call(method) {
        return method_sig(arena, receiver, method);
    }
    let any = Ty::ERROR;
    let promise = |arena: &mut Arena, value: Ty| arena.intern(Kind::Promise(value));
    Some(match method {
        Method::Array(name) => {
            let Kind::Array { elem, .. } = *arena.kind(receiver) else {
                return None;
            };
            let each = |arena: &mut Arena, first: Param, ret: Ty| {
                let index = param("index", Ty::NUMBER);
                let array = param("array", receiver);
                arena.function(sig(vec![first, index, array], None, ret))
            };
            match name {
                // `map<U>(callbackfn: (value: T, index: number, array: T[]) => U): U[]`
                "map" => {
                    let u = arena.param("U", 0, any);
                    let callback = each(arena, param("value", elem), u);
                    let made = arena.array(u, false);
                    generic(vec![u], vec![param("callbackfn", callback)], None, made)
                }
                // `filter<S extends T>(predicate: (…) => value is S): S[]`
                // and `filter(predicate: (…) => unknown): T[]`.
                "filter" => {
                    let s = arena.param("S", 0, elem);
                    let predicate = each(arena, param("value", elem), Ty::UNKNOWN);
                    let made = arena.array(s, false);
                    generic(vec![s], vec![param("predicate", predicate)], None, made)
                }
                // `flatMap<U>(callback: (…) => U | readonly U[]): U[]`
                "flatMap" => {
                    let u = arena.param("U", 0, any);
                    let several = arena.array(u, true);
                    let either = arena.or(u, several);
                    let callback = each(arena, param("value", elem), either);
                    let made = arena.array(u, false);
                    generic(vec![u], vec![param("callback", callback)], None, made)
                }
                // DECISION: what is flat of an array hangs on the depth
                // (lib's `FlatArray<A, D>`), which a function read as a
                // value cannot say (`Checker::flat` does at the call).
                "flat" => {
                    let made = arena.array(any, false);
                    sig(vec![optional("depth", Ty::NUMBER)], None, made)
                }
                // `reduce<U>(callbackfn: (previousValue: U, currentValue: T,
                // currentIndex: number, array: T[]) => U, initialValue: U): U`,
                // and its overloads of `T` with no initial value.
                "reduce" | "reduceRight" => {
                    let u = arena.param("U", 0, any);
                    let callback = arena.function(sig(
                        vec![
                            param("previousValue", u),
                            param("currentValue", elem),
                            param("currentIndex", Ty::NUMBER),
                            param("array", receiver),
                        ],
                        None,
                        u,
                    ));
                    generic(
                        vec![u],
                        vec![param("callbackfn", callback), optional("initialValue", u)],
                        None,
                        u,
                    )
                }
                _ => return None,
            }
        }
        Method::Iterator(name) => {
            let elem = yielded(arena, receiver)?;
            let u = arena.param("U", 0, any);
            let index = param("index", Ty::NUMBER);
            let each = |arena: &mut Arena, ret: Ty| {
                let params = vec![param("value", elem), index.clone()];
                param("callback", arena.function(sig(params, None, ret)))
            };
            match name {
                // `map<U>(callbackfn: (value: T, index: number) => U): IteratorObject<U>`
                "map" => {
                    let callback = each(arena, u);
                    let made = iterator_object(arena, u);
                    generic(vec![u], vec![callback], None, made)
                }
                // `flatMap<U>(callback: (…) => Iterator<U> | Iterable<U>): …`
                "flatMap" => {
                    let callback = each(arena, any);
                    let made = iterator_object(arena, any);
                    sig(vec![callback], None, made)
                }
                // `reduce<U>(callbackfn: (previousValue: U, currentValue: T,
                // currentIndex: number) => U, initialValue: U): U`
                "reduce" => {
                    let callback = arena.function(sig(
                        vec![
                            param("previousValue", u),
                            param("currentValue", elem),
                            param("currentIndex", Ty::NUMBER),
                        ],
                        None,
                        u,
                    ));
                    generic(
                        vec![u],
                        vec![param("callbackfn", callback), optional("initialValue", u)],
                        None,
                        u,
                    )
                }
                _ => return method_sig(arena, receiver, method),
            }
        }
        // `groupBy<K, T>(items: Iterable<T>, keySelector: (item: T, index:
        // number) => K)`, of `Object` and of `Map`.
        Method::Static(Global::Object | Global::Map, "groupBy") => {
            let items = super::web::iterable(arena, any);
            let by = vec![param("item", any), param("index", Ty::NUMBER)];
            let by = arena.function(sig(by, None, any));
            sig(
                vec![param("items", items), param("keySelector", by)],
                None,
                any,
            )
        }
        Method::Static(Global::Json, "stringify") => stringify(arena, any),
        Method::Primitive("replace" | "replaceAll") => text_replace(arena, &[]),
        // What `Checker::array_from` takes is whatever is gone over.
        Method::Static(Global::Array, "from") => {
            let iterable = super::web::iterable(arena, any);
            let mapfn = arena.function(sig(
                vec![param("v", any), param("k", Ty::NUMBER)],
                None,
                any,
            ));
            let made = arena.array(any, false);
            sig(
                vec![param("iterable", iterable), optional("mapfn", mapfn)],
                None,
                made,
            )
        }
        Method::Static(Global::Array, "of") => {
            let t = arena.param("T", 0, any);
            let made = arena.array(t, false);
            generic(vec![t], vec![], Some(t), made)
        }
        Method::Static(Global::Object, "values") => {
            let made = arena.array(any, false);
            sig(vec![param("o", Ty::NON_NULLISH)], None, made)
        }
        // `[string, T][]`, with no tuples to say it.
        Method::Static(Global::Object, "entries") => {
            let entry = arena.array(any, false);
            let made = arena.array(entry, false);
            sig(vec![param("o", Ty::NON_NULLISH)], None, made)
        }
        // tsc takes lib's `freeze` wherever a function of one parameter or
        // more is wanted: what `Readonly<T>` makes of `T` is not checked
        // against what is wanted of it.
        Method::Static(Global::Object, "freeze") => sig(vec![param("o", any)], None, any),
        Method::Static(Global::Object, "assign") => {
            sig(vec![param("target", Ty::NON_NULLISH)], Some(any), any)
        }
        Method::Promise(name) => {
            let Kind::Promise(value) = *arena.kind(receiver) else {
                return None;
            };
            match name {
                // `then<TResult1 = T, TResult2 = never>(onfulfilled?, onrejected?)`:
                // one result for both callbacks, as the subset has no
                // default to give the second.
                "then" => {
                    let r = arena.param("TResult", 0, any);
                    let given = promise(arena, r);
                    let result = arena.or(r, given);
                    let onfulfilled =
                        arena.function(sig(vec![param("value", value)], None, result));
                    let onrejected = arena.function(sig(vec![param("reason", any)], None, result));
                    generic(
                        vec![r],
                        vec![
                            optional("onfulfilled", onfulfilled),
                            optional("onrejected", onrejected),
                        ],
                        None,
                        given,
                    )
                }
                "catch" => {
                    let r = arena.param("TResult", 0, any);
                    let given = promise(arena, r);
                    let result = arena.or(r, given);
                    let onrejected = arena.function(sig(vec![param("reason", any)], None, result));
                    let either = arena.or(value, r);
                    let made = promise(arena, either);
                    generic(
                        vec![r],
                        vec![optional("onrejected", onrejected)],
                        None,
                        made,
                    )
                }
                _ => {
                    let onfinally = arena.function(sig(vec![], None, Ty::VOID));
                    sig(vec![optional("onfinally", onfinally)], None, receiver)
                }
            }
        }
        // What each gives is `Awaited<T>` of what it is given, which tsc
        // does not hold to what is wanted of it: only that it is a promise.
        Method::Static(Global::Promise, name) => match name {
            "resolve" | "reject" => {
                let made = promise(arena, any);
                let name = if name == "resolve" { "value" } else { "reason" };
                sig(vec![optional(name, any)], None, made)
            }
            "all" => {
                let values = arena.array(any, false);
                let made = promise(arena, values);
                sig(vec![param("values", any)], None, made)
            }
            "allSettled" => {
                let each = super::web::settled(arena, any);
                let values = arena.array(each, false);
                let made = promise(arena, values);
                sig(vec![param("values", any)], None, made)
            }
            "withResolvers" => {
                let made = super::web::with_resolvers(arena, any);
                sig(vec![], None, made)
            }
            _ => {
                let made = promise(arena, any);
                sig(vec![param("values", any)], None, made)
            }
        },
        Method::Web(class, name) => return super::web::method_sig(arena, class, name),
        _ => return None,
    })
}

fn generic(generics: Vec<Ty>, params: Vec<Param>, rest: Option<Ty>, ret: Ty) -> Sig {
    Sig {
        generics: generics.into_boxed_slice(),
        ..sig(params, rest, ret)
    }
}

/// What calling a built-in method takes and gives, for those whose types
/// do not hang on a callback's: `map` and `reduce` are the checker's
/// (`typed_at_call`).
pub(super) fn method_sig(arena: &mut Arena, receiver: Ty, method: Method) -> Option<Sig> {
    let primitive = arena.union([Ty::STRING, Ty::NUMBER, Ty::BOOLEAN]);
    let maybe_string = arena.or(Ty::STRING, Ty::UNDEFINED);
    let maybe_number = arena.or(Ty::NUMBER, Ty::UNDEFINED);
    Some(match method {
        Method::Static(Global::Math, "random") => sig(vec![], None, Ty::NUMBER),
        Method::Static(Global::Math, "atan2" | "pow" | "imul") => sig(
            vec![param("a", Ty::NUMBER), param("b", Ty::NUMBER)],
            None,
            Ty::NUMBER,
        ),
        Method::Static(Global::Math, "max" | "min" | "hypot") => {
            sig(vec![], Some(Ty::NUMBER), Ty::NUMBER)
        }
        Method::Static(Global::Math, _) => sig(vec![param("x", Ty::NUMBER)], None, Ty::NUMBER),
        Method::Static(Global::Number, "parseFloat") => {
            sig(vec![param("text", Ty::STRING)], None, Ty::NUMBER)
        }
        Method::Static(Global::Number, "parseInt") => sig(
            vec![param("text", Ty::STRING), optional("radix", Ty::NUMBER)],
            None,
            Ty::NUMBER,
        ),
        // `isFinite`, `isInteger`, `isNaN` and `isSafeInteger` take any
        // value, as TypeScript's lib types them: what is no number is
        // none of those.
        Method::Static(Global::Number, _) => {
            sig(vec![param("value", Ty::UNKNOWN)], None, Ty::BOOLEAN)
        }
        // DECISION: the template it is the tag of is let by.
        Method::Static(Global::String, "raw") => sig(
            vec![param("template", Ty::ERROR)],
            Some(Ty::ERROR),
            Ty::STRING,
        ),
        Method::Static(Global::String, _) => sig(vec![], Some(Ty::NUMBER), Ty::STRING),
        Method::Static(Global::Console, _) => sig(vec![], Some(Ty::UNKNOWN), Ty::VOID),
        // What it narrows its argument to is the checker's (`facts`).
        Method::Static(Global::Array, "isArray") => {
            sig(vec![param("value", Ty::UNKNOWN)], None, Ty::BOOLEAN)
        }
        // DECISION: the text alone, with no reviver: what it gives is
        // unknown either way, and a decoder is where it gets a shape.
        Method::Static(Global::Json, "parse") => {
            sig(vec![param("text", Ty::STRING)], None, Ty::UNKNOWN)
        }
        Method::Static(Global::Json, _) => stringify(arena, Ty::ERROR),
        // `keys(o: {}): string[]` and `is(a: any, b: any): boolean`, as
        // TypeScript's lib types them. What `values`, `entries`, `freeze`
        // and `assign` give hangs on their argument: the checker's.
        Method::Static(Global::Object, "keys") => sig(
            vec![param("o", Ty::NON_NULLISH)],
            None,
            arena.array(Ty::STRING, false),
        ),
        Method::Static(Global::Object, "getOwnPropertyNames") => sig(
            vec![param("o", Ty::ERROR)],
            None,
            arena.array(Ty::STRING, false),
        ),
        Method::Static(Global::Object, "hasOwn") => {
            let key = arena.union([Ty::STRING, Ty::NUMBER, Ty::SYMBOL]);
            sig(
                vec![param("o", Ty::OBJECT), param("v", key)],
                None,
                Ty::BOOLEAN,
            )
        }
        Method::Static(Global::Object, "isFrozen" | "isSealed" | "isExtensible") => {
            sig(vec![param("o", Ty::ERROR)], None, Ty::BOOLEAN)
        }
        Method::Static(Global::Object, "is") => sig(
            vec![param("a", Ty::UNKNOWN), param("b", Ty::UNKNOWN)],
            None,
            Ty::BOOLEAN,
        ),
        Method::Static(Global::Class(class), name) => {
            return super::web::static_sig(arena, class, name);
        }
        Method::Static(..) => return None,
        Method::Web(class, name) => return super::web::method_sig(arena, class, name),
        // Their types hang on their callbacks': the checker's
        // (`value_sig` has lib's).
        Method::Promise(_) => return None,
        Method::Primitive(name) => {
            let string = |name: &str| param(name, Ty::STRING);
            let number = |name: &str| param(name, Ty::NUMBER);
            let maybe = |name: &str| optional(name, Ty::NUMBER);
            if arena.is_number(receiver) {
                return Some(match name {
                    "toString" => sig(vec![optional("radix", Ty::NUMBER)], None, Ty::STRING),
                    "toLocaleString" => to_locale(arena),
                    _ => sig(vec![optional("digits", Ty::NUMBER)], None, Ty::STRING),
                });
            }
            if arena.is_boolean(receiver) {
                return Some(sig(vec![], None, Ty::STRING));
            }
            match name {
                "arg" => sig(vec![param("value", primitive)], Some(primitive), Ty::STRING),
                "at" => sig(vec![number("index")], None, maybe_string),
                "charAt" => sig(vec![number("index")], None, Ty::STRING),
                "charCodeAt" => sig(vec![number("index")], None, Ty::NUMBER),
                "codePointAt" => sig(vec![number("index")], None, maybe_number),
                "concat" => sig(vec![], Some(Ty::STRING), Ty::STRING),
                "endsWith" | "includes" | "startsWith" => {
                    sig(vec![string("search"), maybe("position")], None, Ty::BOOLEAN)
                }
                "indexOf" | "lastIndexOf" => {
                    sig(vec![string("search"), maybe("position")], None, Ty::NUMBER)
                }
                "localeCompare" => {
                    let locale = to_locale(arena);
                    let params = [string("other")].into_iter().chain(locale.params);
                    sig(params.collect(), None, Ty::NUMBER)
                }
                // Lib's `locales` alone: neither takes options.
                "toLocaleLowerCase" | "toLocaleUpperCase" => {
                    let locales = to_locale(arena).params.into_iter().take(1);
                    sig(locales.collect(), None, Ty::STRING)
                }
                "search" => sig(vec![string("pattern")], None, Ty::NUMBER),
                "isWellFormed" => sig(vec![], None, Ty::BOOLEAN),
                "substr" => sig(vec![number("from"), maybe("length")], None, Ty::STRING),
                "anchor" => sig(vec![string("name")], None, Ty::STRING),
                "fontcolor" => sig(vec![string("color")], None, Ty::STRING),
                "fontsize" => {
                    let size = arena.or(Ty::NUMBER, Ty::STRING);
                    sig(vec![param("size", size)], None, Ty::STRING)
                }
                "link" => sig(vec![string("url")], None, Ty::STRING),
                // Unicode's four normalization forms, by the names
                // ECMA-262 takes; with none it is "NFC".
                "normalize" => {
                    let forms = ["NFC", "NFD", "NFKC", "NFKD"].map(|form| arena.str(form));
                    let form = arena.union(forms);
                    sig(vec![optional("form", form)], None, Ty::STRING)
                }
                "padEnd" | "padStart" => sig(
                    vec![number("length"), optional("fill", Ty::STRING)],
                    None,
                    Ty::STRING,
                ),
                "repeat" => sig(vec![number("count")], None, Ty::STRING),
                "replace" | "replaceAll" => text_replace(arena, &[]),
                "slice" | "substring" => sig(vec![maybe("start"), maybe("end")], None, Ty::STRING),
                // A new array, `string[]` as lib types it, as `slice`'s is.
                "split" => {
                    let parts = arena.array(Ty::STRING, false);
                    sig(vec![string("separator"), maybe("limit")], None, parts)
                }
                _ => sig(vec![], None, Ty::STRING),
            }
        }
        Method::Array(name) => {
            let Kind::Array { elem, .. } = *arena.kind(receiver) else {
                return None;
            };
            let index = param("index", Ty::NUMBER);
            // A callback is given the array too, as lib's are, and may give
            // anything: lib's `predicate: (…) => unknown` is tested for
            // truth (`xs.find(x => x)`).
            let predicate = arena.function(sig(
                vec![
                    param("value", elem),
                    param("index", Ty::NUMBER),
                    param("array", receiver),
                ],
                None,
                Ty::UNKNOWN,
            ));
            let made = arena.array(elem, false);
            let readonly = arena.array(elem, true);
            let maybe_elem = arena.or(elem, Ty::UNDEFINED);
            match name {
                "every" | "some" => sig(vec![param("predicate", predicate)], None, Ty::BOOLEAN),
                "filter" => sig(vec![param("predicate", predicate)], None, made),
                "find" | "findLast" => sig(vec![param("predicate", predicate)], None, maybe_elem),
                "findIndex" | "findLastIndex" => {
                    sig(vec![param("predicate", predicate)], None, Ty::NUMBER)
                }
                "at" => sig(vec![index], None, maybe_elem),
                "includes" | "indexOf" | "lastIndexOf" => {
                    let from = optional("fromIndex", Ty::NUMBER);
                    let ret = if name == "includes" {
                        Ty::BOOLEAN
                    } else {
                        Ty::NUMBER
                    };
                    sig(vec![param("value", elem), from], None, ret)
                }
                "entries" => {
                    let entry = arena.pair(Ty::NUMBER, elem);
                    sig(vec![], None, arena.iterator("ArrayIterator", entry))
                }
                "keys" => sig(vec![], None, arena.iterator("ArrayIterator", Ty::NUMBER)),
                "values" => sig(vec![], None, arena.iterator("ArrayIterator", elem)),
                "toReversed" => sig(vec![], None, made),
                "with" => sig(vec![index, param("value", elem)], None, made),
                "join" => sig(vec![optional("separator", Ty::STRING)], None, Ty::STRING),
                "slice" => sig(
                    vec![optional("start", Ty::NUMBER), optional("end", Ty::NUMBER)],
                    None,
                    made,
                ),
                // An item is an element or an array of them, readonly or not
                // (TypeScript's `ConcatArray<T>`).
                "concat" => {
                    let item = arena.or(elem, readonly);
                    sig(vec![], Some(item), made)
                }
                "forEach" => {
                    let each = arena.function(sig(
                        vec![
                            param("value", elem),
                            param("index", Ty::NUMBER),
                            param("array", receiver),
                        ],
                        None,
                        Ty::VOID,
                    ));
                    sig(vec![param("callback", each)], None, Ty::VOID)
                }
                "push" | "unshift" => sig(vec![], Some(elem), Ty::NUMBER),
                "pop" | "shift" => sig(vec![], None, maybe_elem),
                "reverse" => sig(vec![], None, receiver),
                "sort" | "toSorted" => {
                    let compare = arena.function(sig(
                        vec![param("a", elem), param("b", elem)],
                        None,
                        Ty::NUMBER,
                    ));
                    let ret = if name == "sort" { receiver } else { made };
                    sig(vec![optional("compare", compare)], None, ret)
                }
                "fill" => sig(
                    vec![
                        param("value", elem),
                        optional("start", Ty::NUMBER),
                        optional("end", Ty::NUMBER),
                    ],
                    None,
                    receiver,
                ),
                "splice" | "toSpliced" => sig(
                    vec![param("start", Ty::NUMBER), optional("count", Ty::NUMBER)],
                    Some(elem),
                    made,
                ),
                "copyWithin" => sig(
                    vec![
                        index,
                        param("start", Ty::NUMBER),
                        optional("end", Ty::NUMBER),
                    ],
                    None,
                    receiver,
                ),
                _ => return None,
            }
        }
        // What a guard given to `filter` or `find` says is the checker's
        // (`Checker::iterator_told`).
        Method::Iterator(name) => {
            let elem = yielded(arena, receiver)?;
            let same = iterator_object(arena, elem);
            let each = |arena: &mut Arena, name: &str, ret: Ty| {
                let params = vec![param("value", elem), param("index", Ty::NUMBER)];
                vec![param(name, arena.function(sig(params, None, ret)))]
            };
            match name {
                "take" => sig(vec![param("limit", Ty::NUMBER)], None, same),
                "drop" => sig(vec![param("count", Ty::NUMBER)], None, same),
                "toArray" => sig(vec![], None, arena.array(elem, false)),
                "forEach" => sig(each(arena, "callbackfn", Ty::VOID), None, Ty::VOID),
                "some" | "every" => sig(each(arena, "predicate", Ty::UNKNOWN), None, Ty::BOOLEAN),
                "find" => {
                    let found = arena.or(elem, Ty::UNDEFINED);
                    sig(each(arena, "predicate", Ty::UNKNOWN), None, found)
                }
                "filter" => sig(each(arena, "predicate", Ty::UNKNOWN), None, same),
                _ => return None,
            }
        }
        Method::Map(name) => {
            let Kind::Map { key, value } = *arena.kind(receiver) else {
                return None;
            };
            let maybe_value = arena.or(value, Ty::UNDEFINED);
            match name {
                "get" => sig(vec![param("key", key)], None, maybe_value),
                "set" => sig(
                    vec![param("key", key), param("value", value)],
                    None,
                    receiver,
                ),
                "has" | "delete" => sig(vec![param("key", key)], None, Ty::BOOLEAN),
                "clear" => sig(vec![], None, Ty::VOID),
                "entries" => {
                    let entry = arena.pair(key, value);
                    sig(vec![], None, arena.iterator("MapIterator", entry))
                }
                "keys" => sig(vec![], None, arena.iterator("MapIterator", key)),
                "values" => sig(vec![], None, arena.iterator("MapIterator", value)),
                "forEach" => {
                    let each = arena.function(sig(
                        vec![
                            param("value", value),
                            param("key", key),
                            param("map", receiver),
                        ],
                        None,
                        Ty::VOID,
                    ));
                    sig(vec![param("callback", each)], None, Ty::VOID)
                }
                _ => return None,
            }
        }
    })
}
