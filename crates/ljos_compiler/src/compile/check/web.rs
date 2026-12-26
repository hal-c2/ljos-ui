//! What a script has of the web's: `fetch` and the classes around it, with
//! the types lib.dom gives them, in the subset docs/DIALECT.md §4.19 lists;
//! and ECMAScript's `DisposableStack` and `AsyncDisposableStack` (§4.22),
//! with lib.esnext.disposable's; and the records `Promise`'s statics give
//! (§4.3), with lib.es2020.promise's and lib.es2024.promise's.
//!
//! DECISION: a stack's `use` and `adopt` are generic, giving what they are
//! given; the checker types them at the call (`Checker::stack_hold`), and
//! the signatures here are only what the rest of a call is held to.
//!
//! DECISION: `Headers.entries()` is a readonly array of `[name, value]`
//! pairs, each a readonly array of two strings: the subset has no tuples
//! or iterators, and `for (const [name, value] of headers.entries())`
//! reads the same. `tsc` sees lib.dom's iterator.
//! DECISION: `Headers.get` gives `string | null`, as lib.dom says: a
//! script compares it with `null`, as it does `typeof v === "object"`.
//! DECISION: an init's `headers` is a `Headers`, an array of pairs or an
//! object; the object's values are not checked to be strings, as the
//! subset has no index signature, and a value that is not one becomes its
//! text, as WHATWG has it.

use super::ty::{Arena, Field, Global, Kind, Method, Param, Sig, Ty, Web};

/// The globals of §4.19, by name.
pub(super) fn global(name: &str) -> Option<Global> {
    if name == "fetch" {
        return Some(Global::Fetch);
    }
    Web::named(name).map(Global::Class)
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

fn sig(params: Vec<Param>, ret: Ty) -> Sig {
    Sig {
        generics: Box::new([]),
        params: params.into_boxed_slice(),
        rest: None,
        ret,
        guard: None,
    }
}

fn web(arena: &mut Arena, web: Web) -> Ty {
    arena.intern(Kind::Web(web))
}

fn promise(arena: &mut Arena, value: Ty) -> Ty {
    arena.intern(Kind::Promise(value))
}

fn field(name: &str, ty: Ty) -> Field {
    Field {
        name: name.into(),
        ty,
        optional: true,
        readonly: false,
        symbol: false,
        numeric: false,
    }
}

/// What a request's headers may be given as.
fn headers_init(arena: &mut Arena) -> Ty {
    let headers = web(arena, Web::Headers);
    let pair = arena.array(Ty::STRING, true);
    let pairs = arena.array(pair, true);
    arena.union([headers, pairs, Ty::OBJECT])
}

/// What a body may be.
fn body(arena: &mut Arena) -> Ty {
    let buffer = web(arena, Web::ArrayBuffer);
    let bytes = web(arena, Web::Uint8Array);
    arena.union([Ty::STRING, buffer, bytes])
}

/// lib.dom's `RequestInit`, in the subset: no `mode`, `credentials`,
/// `cache` or the rest, which `tsc` rejects too.
fn request_init(arena: &mut Arena) -> Ty {
    let headers = headers_init(arena);
    let body = body(arena);
    let signal = web(arena, Web::AbortSignal);
    arena.intern(Kind::Record(Box::new([
        field("method", Ty::STRING),
        field("headers", headers),
        field("body", body),
        field("signal", signal),
    ])))
}

/// What calling `fetch` takes and gives.
pub(super) fn fetch(arena: &mut Arena) -> Sig {
    let request = web(arena, Web::Request);
    let input = arena.or(Ty::STRING, request);
    let init = request_init(arena);
    let reply = web(arena, Web::Response);
    let ret = promise(arena, reply);
    sig(vec![param("input", input), optional("init", init)], ret)
}

/// What `new Class(…)` takes, for the classes a script makes; None for
/// those only `fetch` and the platform make.
pub(super) fn construct(arena: &mut Arena, class: Web) -> Option<Sig> {
    let made = web(arena, class);
    Some(match class {
        Web::Request => {
            let init = request_init(arena);
            sig(
                vec![param("input", Ty::STRING), optional("init", init)],
                made,
            )
        }
        Web::Headers => {
            let init = headers_init(arena);
            sig(vec![optional("init", init)], made)
        }
        Web::AbortController | Web::DisposableStack | Web::AsyncDisposableStack => {
            sig(vec![], made)
        }
        Web::Uint8Array => {
            let numbers = arena.array(Ty::NUMBER, true);
            let buffer = web(arena, Web::ArrayBuffer);
            let from = arena.union([Ty::NUMBER, numbers, buffer]);
            sig(vec![param("from", from)], made)
        }
        Web::Response | Web::AbortSignal | Web::DOMException | Web::ArrayBuffer => return None,
    })
}

/// The methods of a `Uint8Array`, as lib.es2024 gives them.
const BYTES_METHODS: &[&str] = &[
    "at",
    "copyWithin",
    "entries",
    "every",
    "fill",
    "filter",
    "find",
    "findIndex",
    "findLast",
    "findLastIndex",
    "forEach",
    "includes",
    "indexOf",
    "join",
    "keys",
    "lastIndexOf",
    "map",
    "reduce",
    "reduceRight",
    "reverse",
    "set",
    "slice",
    "some",
    "sort",
    "subarray",
    "toLocaleString",
    "toReversed",
    "toSorted",
    "toString",
    "valueOf",
    "values",
    "with",
];
/// An `ArrayBuffer`'s.
const BUFFER_METHODS: &[&str] = &["resize", "slice", "transfer", "transferToFixedLength"];

/// What a class has of its own: `AbortSignal.timeout`, `Response.error`.
pub(super) fn static_member(arena: &mut Arena, class: Web, name: &str) -> Option<Ty> {
    let found = match (class, name) {
        (Web::AbortSignal, "timeout") => "timeout",
        (Web::AbortSignal, "any") => "any",
        (Web::AbortSignal, "abort") => "abort",
        (Web::Response, "error") => "error",
        (Web::ArrayBuffer, "isView") => "isView",
        (Web::Uint8Array, "BYTES_PER_ELEMENT") => return Some(Ty::NUMBER),
        (Web::Uint8Array, "from") => "from",
        (Web::Uint8Array, "of") => "of",
        _ => return None,
    };
    Some(arena.intern(Kind::Method(
        Ty::VOID,
        Method::Static(Global::Class(class), found),
    )))
}

/// What a class's own function takes and gives.
pub(super) fn static_sig(arena: &mut Arena, class: Web, name: &str) -> Option<Sig> {
    let signal = web(arena, Web::AbortSignal);
    Some(match (class, name) {
        (Web::AbortSignal, "timeout") => sig(vec![param("milliseconds", Ty::NUMBER)], signal),
        (Web::AbortSignal, "any") => {
            let signals = arena.array(signal, true);
            sig(vec![param("signals", signals)], signal)
        }
        (Web::AbortSignal, "abort") => sig(vec![optional("reason", Ty::UNKNOWN)], signal),
        (Web::Response, "error") => {
            let reply = web(arena, Web::Response);
            sig(vec![], reply)
        }
        // DECISION: what it tells of its argument (`arg is ArrayBufferView`)
        // is not said.
        (Web::ArrayBuffer, "isView") => sig(vec![param("value", Ty::UNKNOWN)], Ty::BOOLEAN),
        // DECISION: what it is made from, an array-like or what is gone
        // over, is let by, and so is what the callback is given of it.
        (Web::Uint8Array, "from") => {
            let map = arena.function(sig(
                vec![param("value", Ty::ERROR), param("index", Ty::NUMBER)],
                Ty::NUMBER,
            ));
            let made = web(arena, class);
            sig(vec![param("from", Ty::ERROR), optional("map", map)], made)
        }
        (Web::Uint8Array, "of") => Sig {
            rest: Some(Ty::NUMBER),
            ..sig(vec![], web(arena, class))
        },
        _ => return None,
    })
}

/// What `value.name` is on an object of a class of the web's.
pub(super) fn member(arena: &mut Arena, receiver: Ty, class: Web, name: &str) -> Option<Ty> {
    let property = match (class, name) {
        (Web::Response, "ok" | "redirected" | "bodyUsed") => Some(Ty::BOOLEAN),
        (Web::Response, "status") => Some(Ty::NUMBER),
        (Web::Response, "statusText" | "url") => Some(Ty::STRING),
        (Web::Response | Web::Request, "headers") => Some(web(arena, Web::Headers)),
        (Web::Request, "url" | "method") => Some(Ty::STRING),
        (Web::Request, "signal") | (Web::AbortController, "signal") => {
            Some(web(arena, Web::AbortSignal))
        }
        (Web::AbortSignal, "aborted") => Some(Ty::BOOLEAN),
        (Web::AbortSignal, "reason") => Some(Ty::UNKNOWN),
        (Web::AbortSignal, "onabort") => {
            let handler = arena.function(sig(vec![], Ty::VOID));
            Some(arena.or(handler, Ty::UNDEFINED))
        }
        (Web::DOMException, "name" | "message") => Some(Ty::STRING),
        (Web::DOMException, "code") => Some(Ty::NUMBER),
        (Web::ArrayBuffer | Web::Uint8Array, "byteLength") => Some(Ty::NUMBER),
        (Web::ArrayBuffer, "maxByteLength") => Some(Ty::NUMBER),
        (Web::ArrayBuffer, "detached" | "resizable") => Some(Ty::BOOLEAN),
        (Web::Uint8Array, "length" | "byteOffset" | "BYTES_PER_ELEMENT") => Some(Ty::NUMBER),
        // DECISION: let by, as lib's is an `ArrayBuffer` or a
        // `SharedArrayBuffer`, by what the array was made from.
        (Web::Uint8Array, "buffer") => Some(Ty::ERROR),
        (Web::DisposableStack | Web::AsyncDisposableStack, "disposed") => Some(Ty::BOOLEAN),
        _ => None,
    };
    if property.is_some() {
        return property;
    }
    let found: &'static str = match (class, name) {
        (Web::Response, "json") => "json",
        (Web::Response, "text") => "text",
        (Web::Response, "arrayBuffer") => "arrayBuffer",
        (Web::Headers, "get") => "get",
        (Web::Headers, "has") => "has",
        (Web::Headers, "set") => "set",
        (Web::Headers, "append") => "append",
        (Web::Headers, "delete") => "delete",
        (Web::Headers, "forEach") => "forEach",
        (Web::Headers, "entries") => "entries",
        (Web::AbortController, "abort") => "abort",
        (Web::AbortSignal, "throwIfAborted") => "throwIfAborted",
        (Web::DisposableStack | Web::AsyncDisposableStack, "use") => "use",
        (Web::DisposableStack | Web::AsyncDisposableStack, "adopt") => "adopt",
        (Web::DisposableStack | Web::AsyncDisposableStack, "defer") => "defer",
        (Web::DisposableStack | Web::AsyncDisposableStack, "move") => "move",
        (Web::DisposableStack, "dispose") => "dispose",
        (Web::AsyncDisposableStack, "disposeAsync") => "disposeAsync",
        (Web::Uint8Array, _) => BYTES_METHODS.iter().find(|known| **known == name)?,
        (Web::ArrayBuffer, _) => BUFFER_METHODS.iter().find(|known| **known == name)?,
        _ => return None,
    };
    Some(arena.intern(Kind::Method(receiver, Method::Web(class, found))))
}

/// Whether `name` is a property of an object of a class of the web's that
/// is only read: lib writes each so but a signal's handler.
pub(super) fn readonly(class: Web, name: &str) -> bool {
    match class {
        Web::Response => matches!(
            name,
            "ok" | "redirected" | "bodyUsed" | "status" | "statusText" | "url" | "headers"
        ),
        Web::Request => matches!(name, "headers" | "url" | "method" | "signal"),
        Web::AbortController => name == "signal",
        Web::AbortSignal => matches!(name, "aborted" | "reason"),
        Web::DOMException => matches!(name, "name" | "message" | "code"),
        Web::ArrayBuffer => matches!(
            name,
            "byteLength" | "detached" | "maxByteLength" | "resizable"
        ),
        Web::Uint8Array => matches!(
            name,
            "BYTES_PER_ELEMENT" | "buffer" | "byteLength" | "byteOffset" | "length"
        ),
        Web::DisposableStack | Web::AsyncDisposableStack => name == "disposed",
        Web::Headers => false,
    }
}

/// What a method of an object of a class of the web's takes and gives.
pub(super) fn method_sig(arena: &mut Arena, class: Web, name: &str) -> Option<Sig> {
    let name_param = || param("name", Ty::STRING);
    Some(match (class, name) {
        (Web::Response, "json") => {
            let ret = promise(arena, Ty::UNKNOWN);
            sig(vec![], ret)
        }
        (Web::Response, "text") => {
            let ret = promise(arena, Ty::STRING);
            sig(vec![], ret)
        }
        (Web::Response, "arrayBuffer") => {
            let buffer = web(arena, Web::ArrayBuffer);
            let ret = promise(arena, buffer);
            sig(vec![], ret)
        }
        (Web::Headers, "get") => {
            let ret = arena.or(Ty::STRING, Ty::NULL);
            sig(vec![name_param()], ret)
        }
        (Web::Headers, "has") => sig(vec![name_param()], Ty::BOOLEAN),
        (Web::Headers, "set" | "append") => {
            sig(vec![name_param(), param("value", Ty::STRING)], Ty::VOID)
        }
        (Web::Headers, "delete") => sig(vec![name_param()], Ty::VOID),
        // Given the headers too, as lib's callback is.
        (Web::Headers, "forEach") => {
            let parent = web(arena, Web::Headers);
            let each = arena.function(sig(
                vec![
                    param("value", Ty::STRING),
                    param("name", Ty::STRING),
                    param("parent", parent),
                ],
                Ty::VOID,
            ));
            sig(vec![param("callback", each)], Ty::VOID)
        }
        (Web::Headers, "entries") => {
            let pair = arena.array(Ty::STRING, true);
            let pairs = arena.array(pair, true);
            sig(vec![], pairs)
        }
        (Web::AbortController, "abort") => sig(vec![optional("reason", Ty::UNKNOWN)], Ty::VOID),
        (Web::AbortSignal, "throwIfAborted") => sig(vec![], Ty::VOID),
        // `use<T extends Disposable | null | undefined>(value: T): T`, as a
        // value: what it is given is held to being disposable where it is
        // called (`Checker::stack_hold`), so `T` extends what lets by.
        (Web::DisposableStack | Web::AsyncDisposableStack, "use") => {
            let t = arena.param("T", 0, Ty::ERROR);
            Sig {
                generics: Box::new([t]),
                ..sig(vec![param("value", t)], t)
            }
        }
        // `adopt<T>(value: T, onDispose: (value: T) => void): T`.
        (Web::DisposableStack | Web::AsyncDisposableStack, "adopt") => {
            let t = arena.param("T", 0, Ty::ERROR);
            let on_dispose = on_dispose(arena, class, t);
            Sig {
                generics: Box::new([t]),
                ..sig(vec![param("value", t), param("onDispose", on_dispose)], t)
            }
        }
        (Web::DisposableStack | Web::AsyncDisposableStack, "defer") => {
            let on_dispose = on_dispose(arena, class, Ty::NEVER);
            sig(vec![param("onDispose", on_dispose)], Ty::VOID)
        }
        (Web::DisposableStack | Web::AsyncDisposableStack, "move") => {
            let made = web(arena, class);
            sig(vec![], made)
        }
        (Web::DisposableStack, "dispose") => sig(vec![], Ty::VOID),
        (Web::AsyncDisposableStack, "disposeAsync") => {
            let done = promise(arena, Ty::VOID);
            sig(vec![], done)
        }
        (Web::Uint8Array, _) => return bytes_sig(arena, name),
        (Web::ArrayBuffer, "slice") => {
            let made = web(arena, class);
            sig(
                vec![optional("start", Ty::NUMBER), optional("end", Ty::NUMBER)],
                made,
            )
        }
        (Web::ArrayBuffer, "resize") => sig(vec![optional("length", Ty::NUMBER)], Ty::VOID),
        (Web::ArrayBuffer, "transfer" | "transferToFixedLength") => {
            let made = web(arena, class);
            sig(vec![optional("length", Ty::NUMBER)], made)
        }
        _ => return None,
    })
}

/// `method_sig` of a `Uint8Array`: an array of numbers' own, but that what
/// it makes is a `Uint8Array` again.
fn bytes_sig(arena: &mut Arena, name: &str) -> Option<Sig> {
    let bytes = web(arena, Web::Uint8Array);
    let maybe = arena.or(Ty::NUMBER, Ty::UNDEFINED);
    let each = |arena: &mut Arena, ret: Ty| {
        let given = vec![
            param("value", Ty::NUMBER),
            param("index", Ty::NUMBER),
            param("array", bytes),
        ];
        let each = arena.function(sig(given, ret));
        vec![param("callback", each)]
    };
    let from = || optional("start", Ty::NUMBER);
    let to = || optional("end", Ty::NUMBER);
    Some(match name {
        "at" => sig(vec![param("index", Ty::NUMBER)], maybe),
        "copyWithin" => sig(
            vec![
                param("target", Ty::NUMBER),
                param("start", Ty::NUMBER),
                to(),
            ],
            bytes,
        ),
        "entries" => {
            let entry = arena.pair(Ty::NUMBER, Ty::NUMBER);
            sig(vec![], arena.iterator("ArrayIterator", entry))
        }
        "keys" | "values" => sig(vec![], arena.iterator("ArrayIterator", Ty::NUMBER)),
        "every" | "some" => sig(each(arena, Ty::UNKNOWN), Ty::BOOLEAN),
        "filter" => sig(each(arena, Ty::UNKNOWN), bytes),
        "find" | "findLast" => sig(each(arena, Ty::UNKNOWN), maybe),
        "findIndex" | "findLastIndex" => sig(each(arena, Ty::UNKNOWN), Ty::NUMBER),
        "forEach" => sig(each(arena, Ty::VOID), Ty::VOID),
        "map" => sig(each(arena, Ty::NUMBER), bytes),
        "fill" => sig(vec![param("value", Ty::NUMBER), from(), to()], bytes),
        "includes" | "indexOf" | "lastIndexOf" => sig(
            vec![
                param("value", Ty::NUMBER),
                optional("fromIndex", Ty::NUMBER),
            ],
            if name == "includes" {
                Ty::BOOLEAN
            } else {
                Ty::NUMBER
            },
        ),
        "join" => sig(vec![optional("separator", Ty::STRING)], Ty::STRING),
        "reverse" | "toReversed" | "valueOf" => sig(vec![], bytes),
        "set" => {
            let numbers = arena.array(Ty::NUMBER, true);
            let from = arena.or(numbers, bytes);
            sig(
                vec![param("from", from), optional("offset", Ty::NUMBER)],
                Ty::VOID,
            )
        }
        "slice" | "subarray" => sig(vec![from(), to()], bytes),
        "sort" | "toSorted" => {
            let given = vec![param("a", Ty::NUMBER), param("b", Ty::NUMBER)];
            let compare = arena.function(sig(given, Ty::NUMBER));
            sig(vec![optional("compare", compare)], bytes)
        }
        "toLocaleString" => return Some(super::builtins::to_locale(arena)),
        "toString" => sig(vec![], Ty::STRING),
        "with" => sig(
            vec![param("index", Ty::NUMBER), param("value", Ty::NUMBER)],
            bytes,
        ),
        // An array of numbers' `reduce`, as a value: a call of it is typed
        // by `Checker::reduce`.
        "reduce" | "reduceRight" => {
            let u = arena.param("U", 0, Ty::ERROR);
            let callback = arena.function(sig(
                vec![
                    param("previousValue", u),
                    param("currentValue", Ty::NUMBER),
                    param("currentIndex", Ty::NUMBER),
                    param("array", bytes),
                ],
                u,
            ));
            Sig {
                generics: Box::new([u]),
                ..sig(
                    vec![param("callback", callback), optional("initialValue", u)],
                    u,
                )
            }
        }
        _ => return None,
    })
}

/// What a stack calls when it is disposed of: given `value` (none for
/// `NEVER`, as `defer`'s is), and for an asynchronous stack it may give a
/// promise it awaits.
pub(super) fn on_dispose(arena: &mut Arena, class: Web, value: Ty) -> Ty {
    let ret = if class == Web::AsyncDisposableStack {
        let done = promise(arena, Ty::VOID);
        arena.or(Ty::VOID, done)
    } else {
        Ty::VOID
    };
    let params = if value == Ty::NEVER {
        vec![]
    } else {
        vec![param("value", value)]
    };
    arena.function(sig(params, ret))
}

/// What a promise of `value` has: `then`, `catch` and `finally`, whose
/// types hang on their callbacks' (the checker's `promise_call`).
pub(super) fn promise_member(arena: &mut Arena, receiver: Ty, name: &str) -> Option<Ty> {
    let found = ["then", "catch", "finally"]
        .into_iter()
        .find(|known| *known == name)?;
    Some(arena.intern(Kind::Method(receiver, Method::Promise(found))))
}

/// What awaiting a value of `ty` gives: a promise's value, or the value.
///
/// One that refers to itself (`type Later = number | Promise<Later>`) gives
/// what else it is.
// DECISION: one that is only itself (`type Later = Promise<Later>`) has no
// value, which TypeScript refuses where it is awaited; it is let by.
pub(super) fn awaited(arena: &mut Arena, ty: Ty) -> Ty {
    let mut seen = Vec::new();
    let mut parts = Vec::new();
    settle(arena, ty, &mut seen, &mut parts);
    if parts.is_empty() && !seen.is_empty() {
        return Ty::ERROR;
    }
    arena.union(parts)
}

/// Puts in `parts` what awaiting a value of `ty` gives, but that of the
/// promises `seen`.
fn settle(arena: &Arena, ty: Ty, seen: &mut Vec<Ty>, parts: &mut Vec<Ty>) {
    for part in arena.members(ty) {
        match *arena.kind(part) {
            Kind::Promise(_) if seen.contains(&part) => {}
            Kind::Promise(value) => {
                seen.push(part);
                settle(arena, value, seen, parts);
            }
            _ => parts.push(part),
        }
    }
}

/// A field a record always has.
fn held(name: &str, ty: Ty) -> Field {
    Field {
        optional: false,
        ..field(name, ty)
    }
}

/// lib.es2015.iterable's `Iterable<T>`, `T` being `each`.
pub(super) fn iterable(arena: &mut Arena, each: Ty) -> Ty {
    let ret = arena.intern(Kind::Iterator {
        yields: each,
        asynchronous: false,
        class: None,
    });
    let goes = arena.function(sig(vec![], ret));
    let shape = arena.intern(Kind::Record(Box::new([Field {
        symbol: true,
        ..held(super::expr::ITERATOR, goes)
    }])));
    arena.interface(shape, "Iterable")
}

/// lib.es2020.promise's `PromiseFulfilledResult<T>`: a promise
/// `Promise.allSettled` saw give `value`.
pub(super) fn fulfilled(arena: &mut Arena, value: Ty) -> Ty {
    let status = arena.str("fulfilled");
    arena.intern(Kind::Record(Box::new([
        held("status", status),
        held("value", value),
    ])))
}

/// lib.es2020.promise's `PromiseRejectedResult`: a promise
/// `Promise.allSettled` saw rejected. DECISION: its `reason` is `unknown`
/// where lib says `any`, as a `catch` callback's is, for a script to
/// narrow.
pub(super) fn rejected(arena: &mut Arena) -> Ty {
    let status = arena.str("rejected");
    arena.intern(Kind::Record(Box::new([
        held("status", status),
        held("reason", Ty::UNKNOWN),
    ])))
}

/// lib.es2020.promise's `PromiseSettledResult<T>`: what
/// `Promise.allSettled` gives for each promise, told apart by `status`.
pub(super) fn settled(arena: &mut Arena, value: Ty) -> Ty {
    let fulfilled = fulfilled(arena, value);
    let rejected = rejected(arena);
    arena.or(fulfilled, rejected)
}

/// lib.es2024.promise's `PromiseWithResolvers<T>`: a promise of `value`
/// and the functions that settle it, as `new Promise<T>`'s executor is
/// given them. A `void` value may be left out, as there.
pub(super) fn with_resolvers(arena: &mut Arena, value: Ty) -> Ty {
    let made = promise(arena, value);
    let resolved = arena.or(value, made);
    let resolve = if matches!(value, Ty::VOID | Ty::UNDEFINED) {
        optional("value", resolved)
    } else {
        param("value", resolved)
    };
    let resolve = arena.function(sig(vec![resolve], Ty::VOID));
    let reject = arena.function(sig(vec![optional("reason", Ty::UNKNOWN)], Ty::VOID));
    arena.intern(Kind::Record(Box::new([
        held("promise", made),
        held("resolve", resolve),
        held("reject", reject),
    ])))
}
