//! Checks a value against the part of JSON Schema that tool schemas use.
//!
//! An application's tool says what it takes as a schema (`Ljos.Mcp`'s
//! `inputSchema`), and the server checks the arguments against it before
//! the application is asked, so a call with the wrong arguments is refused
//! with where and why and runs nothing (§19.7). The schemas Ljós writes
//! from a call's TypeScript types use only `type`, `properties`,
//! `patternProperties`, `required`, `additionalProperties`, `items`,
//! `enum`, `const`, `anyOf`, `allOf` and `pattern`, and for a type that
//! refers to itself `$ref` to one of the schema's `$defs`; those are what is
//! checked here.
//! Any other keyword is left unchecked, which lets a value through rather
//! than refusing it: the application still sees it, typed as its code
//! reads it. A regular expression is read as ECMA-262 reads it with the `u`
//! flag, which is what JSON Schema 2020-12 (§6.4) says a pattern is. One
//! that flag refuses (`\x{41}`, `\a`), one this crate cannot read (a
//! lookaround or a back reference), and any without the `server` or
//! `inspect` feature, which bring the `regex` crate, matches nothing it is
//! sure of, so it never lets a value through that it might refuse: a string
//! held to it is refused, and a key is taken only if it fits both ways,
//! held to the pattern's schema as a key the pattern matches and to
//! `properties` and `additionalProperties` as a key no pattern matches.

use serde_json::{Map, Value};

/// Where a value does not fit, and why.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[error("at `{}`: {message}", if .at.is_empty() { "/" } else { .at.as_str() })]
pub struct SchemaError {
    /// A JSON pointer to the value (`/title`, `/rows/2`); empty for the
    /// whole value.
    pub at: String,
    pub message: String,
}

/// Checks `value` against `schema`. The first place it does not fit is the
/// error.
pub fn validate(schema: &Map<String, Value>, value: &Value) -> Result<(), SchemaError> {
    check(schema, value, &mut At::new(schema, false))
}

/// `validate` for what an application's tool gave, which only the
/// application has seen: the error says where and what was wanted, and
/// none of the value, so a refusal tells the agent nothing the tool would
/// not have.
pub fn validate_answer(schema: &Map<String, Value>, value: &Value) -> Result<(), SchemaError> {
    check(schema, value, &mut At::new(schema, true))
}

/// Where in the value the check is, as a JSON pointer, and whether its
/// messages leave the value out.
#[derive(Clone)]
struct At<'s> {
    path: String,
    quiet: bool,
    /// The schema's `$defs`.
    defs: Option<&'s Map<String, Value>>,
    /// The `$ref`s the value is being held to, each with the length of the
    /// path it was met at: one met again at the same value holds nothing
    /// more, and would without end.
    refs: Vec<(usize, &'s str)>,
}

impl std::ops::Deref for At<'_> {
    type Target = String;

    fn deref(&self) -> &String {
        &self.path
    }
}

impl std::ops::DerefMut for At<'_> {
    fn deref_mut(&mut self) -> &mut String {
        &mut self.path
    }
}

impl<'s> At<'s> {
    fn new(schema: &'s Map<String, Value>, quiet: bool) -> Self {
        Self {
            path: String::new(),
            quiet,
            defs: defs(schema),
            refs: Vec::new(),
        }
    }

    /// A short form of `value` for a message: its kind, and the value
    /// itself when that is short and the check is not quiet.
    fn shown(&self, value: &Value) -> String {
        let text = value.to_string();
        if !self.quiet && text.chars().count() <= 40 {
            format!("{} `{text}`", kind(value))
        } else {
            kind(value).to_owned()
        }
    }
}

/// What the values a schema allows are: all objects, none, or some of
/// each (or the schema does not say).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Shape {
    Object,
    NotObject,
    Either,
}

fn shape(schema: &Map<String, Value>, defs: &Map<String, Value>) -> Shape {
    shape_through(schema, defs, &mut Vec::new())
}

/// `shape`, reached through the `$ref`s `through`.
fn shape_through<'s>(
    schema: &'s Map<String, Value>,
    defs: &'s Map<String, Value>,
    through: &mut Vec<&'s str>,
) -> Shape {
    if let Some(name) = referred(schema) {
        let Some(Value::Object(named)) = defs.get(name) else {
            return Shape::Either;
        };
        if through.contains(&name) {
            return Shape::Either;
        }
        through.push(name);
        let shape = shape_through(named, defs, through);
        through.pop();
        return shape;
    }
    let of_all = |shapes: &mut dyn Iterator<Item = Shape>| {
        let mut seen = None;
        for shape in shapes {
            match seen {
                None => seen = Some(shape),
                Some(was) if was == shape => {}
                Some(_) => return Shape::Either,
            }
        }
        seen.unwrap_or(Shape::Either)
    };
    let of_type = |ty: &str| {
        if ty == "object" {
            Shape::Object
        } else {
            Shape::NotObject
        }
    };
    match schema.get("type") {
        Some(Value::String(ty)) => return of_type(ty),
        Some(Value::Array(types)) => {
            return of_all(&mut types.iter().filter_map(Value::as_str).map(of_type));
        }
        _ => {}
    }
    let of_value = |value: &Value| {
        if value.is_object() {
            Shape::Object
        } else {
            Shape::NotObject
        }
    };
    if let Some(value) = schema.get("const") {
        return of_value(value);
    }
    if let Some(Value::Array(choices)) = schema.get("enum") {
        return of_all(&mut choices.iter().map(of_value));
    }
    if let Some(Value::Array(options)) = schema.get("anyOf") {
        return of_all(&mut options.iter().map(|option| match option {
            Value::Object(option) => shape_through(option, defs, through),
            _ => Shape::Either,
        }));
    }
    // A value is held to all of them, so the first that says which it is
    // says it of the value.
    if let Some(Value::Array(all)) = schema.get("allOf") {
        for part in all.iter().filter_map(Value::as_object) {
            match shape_through(part, defs, through) {
                Shape::Either => {}
                known => return known,
            }
        }
    }
    Shape::Either
}

/// The schemas `schema` names for its `$ref`s.
fn defs(schema: &Map<String, Value>) -> Option<&Map<String, Value>> {
    schema.get("$defs").and_then(Value::as_object)
}

/// The one of the `$defs` that `schema` is, where it is only its `$ref`.
fn referred(schema: &Map<String, Value>) -> Option<&str> {
    schema.get("$ref")?.as_str()?.strip_prefix("#/$defs/")
}

/// What `shaped` makes of `schema`, with its `$defs` at the top, where the
/// `$ref`s find them.
fn with_defs(
    mut schema: Map<String, Value>,
    shaped: impl FnOnce(Map<String, Value>, &Map<String, Value>) -> Map<String, Value>,
) -> Map<String, Value> {
    let Some(Value::Object(defs)) = schema.remove("$defs") else {
        return shaped(schema, &Map::new());
    };
    let mut schema = shaped(schema, &defs);
    schema.insert("$defs".into(), Value::Object(defs));
    schema
}

fn with_object_type(mut schema: Map<String, Value>) -> Map<String, Value> {
    schema.insert("type".into(), Value::String("object".into()));
    schema
}

/// `{ value }` of `schema`: how a value that is not an object is given.
fn as_value(schema: Map<String, Value>) -> Map<String, Value> {
    let mut properties = Map::new();
    properties.insert("value".into(), Value::Object(schema));
    let mut wrapped = Map::new();
    wrapped.insert("type".into(), Value::String("object".into()));
    wrapped.insert("properties".into(), Value::Object(properties));
    wrapped.insert(
        "required".into(),
        Value::Array(vec![Value::String("value".into())]),
    );
    wrapped
}

/// The `outputSchema` of a tool whose call gives what `schema` allows.
///
/// MCP's structured content is an object, so an answer that is not one is
/// given as `{ "value": … }` and an object is given as it is. The schema
/// says the same of each option: an object option stays, the others are
/// one `{ value }` option, so a union of records is not told as a value
/// while the answer is the record.
pub fn structured(schema: Map<String, Value>) -> Map<String, Value> {
    with_defs(schema, |schema, defs| match shape(&schema, defs) {
        Shape::Object => with_object_type(schema),
        Shape::NotObject => as_value(schema),
        Shape::Either => {
            let mut objects = Vec::new();
            let mut others = Vec::new();
            match schema.get("anyOf") {
                Some(Value::Array(options)) if schema.len() == 1 => {
                    for option in options {
                        let Value::Object(option) = option else {
                            continue;
                        };
                        match shape(option, defs) {
                            Shape::Object => objects.push(Value::Object(option.clone())),
                            Shape::NotObject => others.push(Value::Object(option.clone())),
                            Shape::Either => {
                                objects.push(Value::Object(option.clone()));
                                others.push(Value::Object(option.clone()));
                            }
                        }
                    }
                }
                _ => {
                    objects.push(Value::Object(schema.clone()));
                    others.push(Value::Object(schema));
                }
            }
            let other = match others.len() {
                1 => match others.pop() {
                    Some(Value::Object(only)) => only,
                    _ => Map::new(),
                },
                _ => {
                    let mut any = Map::new();
                    any.insert("anyOf".into(), Value::Array(others));
                    any
                }
            };
            objects.push(Value::Object(as_value(other)));
            let mut either = Map::new();
            either.insert("type".into(), Value::String("object".into()));
            either.insert("anyOf".into(), Value::Array(objects));
            either
        }
    })
}

/// The `inputSchema` of a tool whose call takes what `schema` allows.
///
/// MCP's arguments are an object: a schema of objects only (a record, a
/// union of records) is kept and says so at its top, and one the types
/// say nothing of, or that allows other values, takes any object.
pub fn arguments(schema: Map<String, Value>) -> Map<String, Value> {
    let none = Map::new();
    match shape(&schema, defs(&schema).unwrap_or(&none)) {
        Shape::Object => with_object_type(schema),
        Shape::NotObject | Shape::Either => with_object_type(Map::new()),
    }
}

fn fail(at: &str, message: String) -> Result<(), SchemaError> {
    Err(SchemaError {
        at: at.to_owned(),
        message,
    })
}

/// What a value is, in the words of JSON Schema's `type`.
fn kind(value: &Value) -> &'static str {
    match value {
        Value::Null => "null",
        Value::Bool(_) => "boolean",
        Value::Number(_) => "number",
        Value::String(_) => "string",
        Value::Array(_) => "array",
        Value::Object(_) => "object",
    }
}

fn is(value: &Value, ty: &str) -> bool {
    match ty {
        // A whole number is an integer however it was written (`1.0`).
        "integer" => value.as_f64().is_some_and(|n| n.fract() == 0.0),
        ty => kind(value) == ty,
    }
}

/// Whether two values are the same JSON value. A number is the same
/// however it was written: `1` and `1.0` are one number, as `is` reads an
/// integer, while serde_json's own equality tells them apart.
fn same(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(a), Value::Number(b)) => a == b || a.as_f64() == b.as_f64(),
        (Value::Array(a), Value::Array(b)) => {
            a.len() == b.len() && a.iter().zip(b).all(|(a, b)| same(a, b))
        }
        (Value::Object(a), Value::Object(b)) => {
            a.len() == b.len() && a.iter().all(|(k, v)| b.get(k).is_some_and(|w| same(v, w)))
        }
        (a, b) => a == b,
    }
}

fn check<'s>(
    schema: &'s Map<String, Value>,
    value: &Value,
    at: &mut At<'s>,
) -> Result<(), SchemaError> {
    if let Some(name) = referred(schema)
        && let Some(named) = at.defs.and_then(|defs| defs.get(name))
        && !at.refs.contains(&(at.path.len(), name))
    {
        at.refs.push((at.path.len(), name));
        let fits = held(named, value, at);
        at.refs.pop();
        fits?;
    }
    if let Some(ty) = schema.get("type") {
        let types: Vec<&str> = match ty {
            Value::String(ty) => vec![ty.as_str()],
            Value::Array(types) => types.iter().filter_map(Value::as_str).collect(),
            _ => Vec::new(),
        };
        if !types.is_empty() && !types.iter().any(|ty| is(value, ty)) {
            return fail(
                at,
                format!("expected {}, got {}", types.join(" or "), at.shown(value)),
            );
        }
    }
    if let Some(want) = schema.get("const")
        && !same(want, value)
    {
        return fail(at, format!("expected `{want}`, got {}", at.shown(value)));
    }
    if let Some(Value::Array(choices)) = schema.get("enum")
        && !choices.iter().any(|choice| same(choice, value))
    {
        let choices: Vec<String> = choices.iter().map(Value::to_string).collect();
        return fail(
            at,
            format!(
                "expected one of {}, got {}",
                choices.join(", "),
                at.shown(value)
            ),
        );
    }
    if let (Some(Value::String(pattern)), Value::String(text)) = (schema.get("pattern"), value) {
        match matches(pattern, text) {
            Some(true) => {}
            Some(false) => {
                return fail(
                    at,
                    format!(
                        "expected a string that matches `{pattern}`, got {}",
                        at.shown(value)
                    ),
                );
            }
            None => {
                return fail(
                    at,
                    format!(
                        "expected a string that matches `{pattern}`, which this server cannot read, got {}",
                        at.shown(value)
                    ),
                );
            }
        }
    }
    if let Some(Value::Array(options)) = schema.get("anyOf") {
        let mut first = None;
        let mut shut = None;
        for option in options {
            match held(option, value, &mut at.clone()) {
                Ok(()) => {
                    first = None;
                    shut = None;
                    break;
                }
                // The first option's reason reads best when the options are
                // alternatives for one shape (`string | null`); a `false`
                // one has none to give.
                Err(e) if option.is_object() => {
                    first.get_or_insert(e);
                }
                Err(e) => {
                    shut.get_or_insert(e);
                }
            }
        }
        if let Some(e) = first.or(shut) {
            return Err(e);
        }
    }
    if let Some(Value::Array(all)) = schema.get("allOf") {
        for part in all {
            held(part, value, at)?;
        }
    }
    match value {
        Value::Object(fields) => object(schema, fields, at),
        Value::Array(items) => {
            let Some(item) = schema.get("items") else {
                return Ok(());
            };
            for (i, value) in items.iter().enumerate() {
                let len = at.len();
                at.push('/');
                at.push_str(&i.to_string());
                held(item, value, at)?;
                at.truncate(len);
            }
            Ok(())
        }
        _ => Ok(()),
    }
}

/// Checks `value` against a subschema, which JSON Schema lets be `true`,
/// holding any value, or `false`, holding none.
fn held<'s>(schema: &'s Value, value: &Value, at: &mut At<'s>) -> Result<(), SchemaError> {
    match schema {
        Value::Object(schema) => check(schema, value, at),
        Value::Bool(false) => fail(
            at,
            format!("no value is taken here, got {}", at.shown(value)),
        ),
        _ => Ok(()),
    }
}

fn object<'s>(
    schema: &'s Map<String, Value>,
    fields: &Map<String, Value>,
    at: &mut At<'s>,
) -> Result<(), SchemaError> {
    if let Some(Value::Array(required)) = schema.get("required") {
        for name in required.iter().filter_map(Value::as_str) {
            if !fields.contains_key(name) {
                return fail(at, format!("`{name}` is required and missing"));
            }
        }
    }
    let properties = schema.get("properties").and_then(Value::as_object);
    let patterns = schema.get("patternProperties").and_then(Value::as_object);
    for (name, value) in fields {
        let len = at.len();
        at.push('/');
        // A JSON pointer escapes `~` and `/` in a name (RFC 6901).
        at.push_str(&name.replace('~', "~0").replace('/', "~1"));
        // Every pattern a key matches holds its value, a property or not;
        // `additionalProperties` is for a key neither names. A pattern this
        // crate cannot read may match or not, so the key is taken only if
        // it fits either way: held to that pattern's schema, and, when no
        // pattern it can read matches, to `additionalProperties` too. That
        // refuses every value some reading of the pattern would refuse.
        let mut patterned = false;
        let mut unread = Vec::new();
        for (pattern, by) in patterns.into_iter().flatten() {
            match matches(pattern, name) {
                Some(true) => {
                    patterned = true;
                    held(by, value, at)?;
                }
                Some(false) => {}
                None => {
                    held(by, value, at).map_err(|error| SchemaError {
                        message: format!(
                            "{}; this server cannot read `{pattern}`, so it holds the key to it as if it matched",
                            error.message
                        ),
                        ..error
                    })?;
                    unread.push(format!("`{pattern}`"));
                }
            }
        }
        match (
            properties.and_then(|p| p.get(name)),
            schema.get("additionalProperties"),
        ) {
            (Some(property), _) => held(property, value, at)?,
            (None, _) if patterned => {}
            (None, Some(Value::Bool(false))) => {
                at.truncate(len);
                let mut known: Vec<String> = properties
                    .map(|p| p.keys().cloned().collect())
                    .unwrap_or_default();
                known.sort_unstable();
                known.extend(
                    patterns
                        .into_iter()
                        .flat_map(|p| p.keys())
                        .map(|pattern| format!("a key that matches `{pattern}`")),
                );
                let mut takes = if known.is_empty() {
                    "it takes none".to_owned()
                } else {
                    format!("it takes {}", known.join(", "))
                };
                if !unread.is_empty() {
                    takes.push_str(&format!(
                        "; this server cannot read {}, so it takes no key by {}",
                        unread.join(", "),
                        if unread.len() == 1 { "it" } else { "them" }
                    ));
                }
                return fail(at, format!("`{name}` is not an argument: {takes}"));
            }
            (None, Some(rest)) => held(rest, value, at).map_err(|error| {
                if unread.is_empty() {
                    return error;
                }
                SchemaError {
                    message: format!(
                        "{}; this server cannot read {}, so it holds the key to `additionalProperties` as if none matched",
                        error.message,
                        unread.join(", ")
                    ),
                    ..error
                }
            })?,
            (None, None) => {}
        }
        at.truncate(len);
    }
    Ok(())
}

/// Whether `text` matches the ECMA-262 regular expression `pattern`, or
/// `None` when it is one this crate cannot read.
#[cfg(any(feature = "server", feature = "inspect"))]
fn matches(pattern: &str, text: &str) -> Option<bool> {
    // DECISION: a schema's patterns are compiled each time it is checked.
    // A tool's are few and short and its calls come from an agent, not a
    // loop; a cache would be state the checker otherwise has none of.
    regex::Regex::new(&ecma(pattern)?)
        .ok()
        .map(|re| re.is_match(text))
}

/// ECMAScript's white space and line ends, which its `\s` is (ECMA-262
/// WhiteSpace and LineTerminator), as the inside of a class.
#[cfg(any(feature = "server", feature = "inspect"))]
const SPACE: &str = r"\t\n\x0B\f\r \u00A0\u1680\u2000-\u200A\u2028\u2029\u202F\u205F\u3000\uFEFF";

/// `pattern`, an ECMA-262 regular expression read with the `u` flag, as
/// JSON Schema 2020-12 (§6.4) has a pattern read, written as the `regex`
/// crate reads the same strings; `None` for one the flag refuses (`\x{41}`,
/// `\a`, a lone `}`, `[\d-a]`, `[z-a]`), which is no pattern. The crate's
/// `\d`, `\w`, `\s` and `\b` are Unicode's and its `.` stops only at `\n`,
/// where ECMAScript's are ASCII and its line ends. A class is read item by
/// item as the flag reads it, so its `[`, `&&`, `--` and `~~` are no
/// operators, and every character a class or an escape names is written by
/// its code point. What the crate cannot read, a lookaround or a back
/// reference, is left for it to refuse.
#[cfg(any(feature = "server", feature = "inspect"))]
fn ecma(pattern: &str) -> Option<String> {
    let mut out = String::with_capacity(pattern.len() + 16);
    let mut chars = pattern.chars().peekable();
    // Whether what is before is something a count repeats, which the flag
    // wants (`^*` and `a**` it refuses), and whether it is a count, which a
    // `?` makes lazy.
    let mut repeats = false;
    let mut counted = false;
    while let Some(c) = chars.next() {
        if matches!(c, '*' | '+' | '?' | '{') {
            if c == '?' && counted {
                counted = false;
                out.push('?');
                continue;
            }
            if !repeats {
                return None;
            }
            repeats = false;
            counted = true;
        } else {
            counted = false;
            repeats = !matches!(c, '^' | '$' | '|' | '(')
                && !(c == '\\' && matches!(chars.peek(), Some('b' | 'B')));
        }
        match c {
            '\\' => match chars.next()? {
                'b' => out.push_str(r"(?-u:\b)"),
                'B' => out.push_str(r"(?-u:\B)"),
                escaped => match atom(escaped, &mut chars, false)? {
                    Atom::Char(found) => push_char(&mut out, found),
                    Atom::Set(set) => {
                        out.push('[');
                        out.push_str(&set);
                        out.push(']');
                    }
                },
            },
            '.' => out.push_str(r"[^\n\r\x{2028}\x{2029}]"),
            '[' => class(&mut chars, &mut out)?,
            // A bracket or brace that closes nothing, or a brace that is
            // no count, the flag refuses.
            ']' | '}' => return None,
            '{' => {
                let low: String =
                    std::iter::from_fn(|| chars.next_if(char::is_ascii_digit)).collect();
                if low.is_empty() {
                    return None;
                }
                out.push('{');
                out.push_str(&low);
                if chars.next_if_eq(&',').is_some() {
                    out.push(',');
                    out.extend(std::iter::from_fn(|| chars.next_if(char::is_ascii_digit)));
                }
                chars.next_if_eq(&'}')?;
                out.push('}');
            }
            // A group is one the flag reads: `(?:`, a name, or a look.
            '(' if chars.peek() == Some(&'?') => {
                chars.next();
                let next = chars.peek().copied()?;
                if !matches!(next, ':' | '<' | '=' | '!') {
                    return None;
                }
                out.push_str("(?");
            }
            _ => out.push(c),
        }
    }
    Some(out)
}

#[cfg(any(feature = "server", feature = "inspect"))]
type Chars<'a> = std::iter::Peekable<std::str::Chars<'a>>;

/// What an escape stands for: one character, or a set of them written as
/// the inside of a class.
#[cfg(any(feature = "server", feature = "inspect"))]
enum Atom {
    Char(char),
    Set(String),
}

/// What `\` and `escaped` stand for, in a class or out of one, taking what
/// else the escape reads from `chars`; `None` for an escape the `u` flag
/// refuses.
#[cfg(any(feature = "server", feature = "inspect"))]
fn atom(escaped: char, chars: &mut Chars<'_>, class: bool) -> Option<Atom> {
    const WORD: &str = "0-9A-Za-z_";
    let found = match escaped {
        'd' => return Some(Atom::Set("0-9".to_owned())),
        'w' => return Some(Atom::Set(WORD.to_owned())),
        's' => return Some(Atom::Set(SPACE.to_owned())),
        'D' => return Some(Atom::Set("[^0-9]".to_owned())),
        'W' => return Some(Atom::Set(format!("[^{WORD}]"))),
        'S' => return Some(Atom::Set(format!("[^{SPACE}]"))),
        'p' | 'P' => {
            chars.next_if_eq(&'{')?;
            let name: String = std::iter::from_fn(|| {
                chars.next_if(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '=')
            })
            .collect();
            chars.next_if_eq(&'}')?;
            // The `regex` crate reads a name loosely (`\p{greek}`, a bare
            // script), so only a name the flag takes is handed to it.
            if !is_property(&name) {
                return None;
            }
            return Some(Atom::Set(format!("\\{escaped}{{{name}}}")));
        }
        '0' if !chars.peek().is_some_and(char::is_ascii_digit) => '\0',
        // The flag lets a character be escaped for itself only where it is
        // one of the syntax's, or `/`, or `-` in a class.
        '^' | '$' | '\\' | '.' | '*' | '+' | '?' | '(' | ')' | '[' | ']' | '{' | '}' | '|'
        | '/' => escaped,
        '-' if class => '-',
        'b' if class => '\x08',
        'f' => '\x0C',
        'n' => '\n',
        'r' => '\r',
        't' => '\t',
        'v' => '\x0B',
        'c' => char::from_u32(u32::from(chars.next_if(char::is_ascii_alphabetic)?) % 32)?,
        'x' => char::from_u32(hex(chars, 2)?)?,
        'u' if chars.next_if_eq(&'{').is_some() => {
            let digits: String =
                std::iter::from_fn(|| chars.next_if(char::is_ascii_hexdigit)).collect();
            chars.next_if_eq(&'}')?;
            char::from_u32(u32::from_str_radix(&digits, 16).ok()?)?
        }
        'u' => {
            let unit = hex(chars, 4)?;
            // A high surrogate's escape with a low one's straight after is
            // one code point, as the flag reads the pair.
            let mut ahead = chars.clone();
            if (0xD800..0xDC00).contains(&unit)
                && ahead.next() == Some('\\')
                && ahead.next() == Some('u')
                && let Some(low) = hex(&mut ahead, 4).filter(|low| (0xDC00..0xE000).contains(low))
            {
                *chars = ahead;
                return char::from_u32(0x10000 + ((unit - 0xD800) << 10) + (low - 0xDC00))
                    .map(Atom::Char);
            }
            // DECISION: a lone surrogate, which the flag reads as itself,
            // is refused. No text a tool is given holds one (it is UTF-8),
            // and the crate has no way to say it.
            char::from_u32(unit)?
        }
        // An identity escape of a letter, `\k` and a back reference, which
        // the crate cannot read either.
        _ => return None,
    };
    Some(Atom::Char(found))
}

/// Whether ECMA-262's `u` flag takes `name` in `\p{…}`: a general category
/// or a binary property alone, or a general category or a script after the
/// name of its property, each written exactly as Unicode names it. Any other
/// is a syntax error there, so a pattern that has one is none.
#[cfg(any(feature = "server", feature = "inspect"))]
fn is_property(name: &str) -> bool {
    let among = |names: &[&str], name: &str| names.binary_search(&name).is_ok();
    match name.split_once('=') {
        None => among(GENERAL_CATEGORIES, name) || among(BINARY_PROPERTIES, name),
        Some(("General_Category" | "gc", value)) => among(GENERAL_CATEGORIES, value),
        Some(("Script" | "sc" | "Script_Extensions" | "scx", value)) => among(SCRIPTS, value),
        Some(_) => false,
    }
}

// The names as QuickJS, the engine Ljós runs scripts in, takes them.
/// The values of `General_Category` and their aliases, which ECMA-262 takes
/// alone or after `General_Category=` or `gc=`.
#[cfg(any(feature = "server", feature = "inspect"))]
const GENERAL_CATEGORIES: &[&str] = &[
    "C",
    "Cased_Letter",
    "Cc",
    "Cf",
    "Close_Punctuation",
    "Cn",
    "Co",
    "Combining_Mark",
    "Connector_Punctuation",
    "Control",
    "Cs",
    "Currency_Symbol",
    "Dash_Punctuation",
    "Decimal_Number",
    "Enclosing_Mark",
    "Final_Punctuation",
    "Format",
    "Initial_Punctuation",
    "L",
    "LC",
    "Letter",
    "Letter_Number",
    "Line_Separator",
    "Ll",
    "Lm",
    "Lo",
    "Lowercase_Letter",
    "Lt",
    "Lu",
    "M",
    "Mark",
    "Math_Symbol",
    "Mc",
    "Me",
    "Mn",
    "Modifier_Letter",
    "Modifier_Symbol",
    "N",
    "Nd",
    "Nl",
    "No",
    "Nonspacing_Mark",
    "Number",
    "Open_Punctuation",
    "Other",
    "Other_Letter",
    "Other_Number",
    "Other_Punctuation",
    "Other_Symbol",
    "P",
    "Paragraph_Separator",
    "Pc",
    "Pd",
    "Pe",
    "Pf",
    "Pi",
    "Po",
    "Private_Use",
    "Ps",
    "Punctuation",
    "S",
    "Sc",
    "Separator",
    "Sk",
    "Sm",
    "So",
    "Space_Separator",
    "Spacing_Mark",
    "Surrogate",
    "Symbol",
    "Titlecase_Letter",
    "Unassigned",
    "Uppercase_Letter",
    "Z",
    "Zl",
    "Zp",
    "Zs",
    "cntrl",
    "digit",
    "punct",
];

/// The binary properties ECMA-262 takes alone, and their aliases.
#[cfg(any(feature = "server", feature = "inspect"))]
const BINARY_PROPERTIES: &[&str] = &[
    "AHex",
    "ASCII",
    "ASCII_Hex_Digit",
    "Alpha",
    "Alphabetic",
    "Any",
    "Assigned",
    "Bidi_C",
    "Bidi_Control",
    "Bidi_M",
    "Bidi_Mirrored",
    "CI",
    "CWCF",
    "CWCM",
    "CWKCF",
    "CWL",
    "CWT",
    "CWU",
    "Case_Ignorable",
    "Cased",
    "Changes_When_Casefolded",
    "Changes_When_Casemapped",
    "Changes_When_Lowercased",
    "Changes_When_NFKC_Casefolded",
    "Changes_When_Titlecased",
    "Changes_When_Uppercased",
    "DI",
    "Dash",
    "Default_Ignorable_Code_Point",
    "Dep",
    "Deprecated",
    "Dia",
    "Diacritic",
    "EBase",
    "EComp",
    "EMod",
    "EPres",
    "Emoji",
    "Emoji_Component",
    "Emoji_Modifier",
    "Emoji_Modifier_Base",
    "Emoji_Presentation",
    "Ext",
    "ExtPict",
    "Extended_Pictographic",
    "Extender",
    "Gr_Base",
    "Gr_Ext",
    "Grapheme_Base",
    "Grapheme_Extend",
    "Hex",
    "Hex_Digit",
    "IDC",
    "IDS",
    "IDSB",
    "IDST",
    "IDSU",
    "IDS_Binary_Operator",
    "IDS_Trinary_Operator",
    "IDS_Unary_Operator",
    "ID_Compat_Math_Continue",
    "ID_Compat_Math_Start",
    "ID_Continue",
    "ID_Start",
    "Ideo",
    "Ideographic",
    "Join_C",
    "Join_Control",
    "LOE",
    "Logical_Order_Exception",
    "Lower",
    "Lowercase",
    "MCM",
    "Math",
    "Modifier_Combining_Mark",
    "NChar",
    "Noncharacter_Code_Point",
    "Pat_Syn",
    "Pat_WS",
    "Pattern_Syntax",
    "Pattern_White_Space",
    "QMark",
    "Quotation_Mark",
    "RI",
    "Radical",
    "Regional_Indicator",
    "SD",
    "STerm",
    "Sentence_Terminal",
    "Soft_Dotted",
    "Term",
    "Terminal_Punctuation",
    "UIdeo",
    "Unified_Ideograph",
    "Upper",
    "Uppercase",
    "VS",
    "Variation_Selector",
    "White_Space",
    "XIDC",
    "XIDS",
    "XID_Continue",
    "XID_Start",
    "space",
];

/// The values of `Script` and `Script_Extensions` and their aliases, which
/// ECMA-262 takes after `Script=`, `sc=`, `Script_Extensions=` or `scx=`.
#[cfg(any(feature = "server", feature = "inspect"))]
const SCRIPTS: &[&str] = &[
    "Adlam",
    "Adlm",
    "Aghb",
    "Ahom",
    "Anatolian_Hieroglyphs",
    "Arab",
    "Arabic",
    "Armenian",
    "Armi",
    "Armn",
    "Avestan",
    "Avst",
    "Bali",
    "Balinese",
    "Bamu",
    "Bamum",
    "Bass",
    "Bassa_Vah",
    "Batak",
    "Batk",
    "Beng",
    "Bengali",
    "Berf",
    "Beria_Erfe",
    "Bhaiksuki",
    "Bhks",
    "Bopo",
    "Bopomofo",
    "Brah",
    "Brahmi",
    "Brai",
    "Braille",
    "Bugi",
    "Buginese",
    "Buhd",
    "Buhid",
    "Cakm",
    "Canadian_Aboriginal",
    "Cans",
    "Cari",
    "Carian",
    "Caucasian_Albanian",
    "Chakma",
    "Cham",
    "Cher",
    "Cherokee",
    "Chorasmian",
    "Chrs",
    "Common",
    "Copt",
    "Coptic",
    "Cpmn",
    "Cprt",
    "Cuneiform",
    "Cypriot",
    "Cypro_Minoan",
    "Cyrillic",
    "Cyrl",
    "Deseret",
    "Deva",
    "Devanagari",
    "Diak",
    "Dives_Akuru",
    "Dogr",
    "Dogra",
    "Dsrt",
    "Dupl",
    "Duployan",
    "Egyp",
    "Egyptian_Hieroglyphs",
    "Elba",
    "Elbasan",
    "Elym",
    "Elymaic",
    "Ethi",
    "Ethiopic",
    "Gara",
    "Garay",
    "Geor",
    "Georgian",
    "Glag",
    "Glagolitic",
    "Gong",
    "Gonm",
    "Goth",
    "Gothic",
    "Gran",
    "Grantha",
    "Greek",
    "Grek",
    "Gujarati",
    "Gujr",
    "Gukh",
    "Gunjala_Gondi",
    "Gurmukhi",
    "Guru",
    "Gurung_Khema",
    "Han",
    "Hang",
    "Hangul",
    "Hani",
    "Hanifi_Rohingya",
    "Hano",
    "Hanunoo",
    "Hatr",
    "Hatran",
    "Hebr",
    "Hebrew",
    "Hira",
    "Hiragana",
    "Hluw",
    "Hmng",
    "Hmnp",
    "Hrkt",
    "Hung",
    "Imperial_Aramaic",
    "Inherited",
    "Inscriptional_Pahlavi",
    "Inscriptional_Parthian",
    "Ital",
    "Java",
    "Javanese",
    "Kaithi",
    "Kali",
    "Kana",
    "Kannada",
    "Katakana",
    "Katakana_Or_Hiragana",
    "Kawi",
    "Kayah_Li",
    "Khar",
    "Kharoshthi",
    "Khitan_Small_Script",
    "Khmer",
    "Khmr",
    "Khoj",
    "Khojki",
    "Khudawadi",
    "Kirat_Rai",
    "Kits",
    "Knda",
    "Krai",
    "Kthi",
    "Lana",
    "Lao",
    "Laoo",
    "Latin",
    "Latn",
    "Lepc",
    "Lepcha",
    "Limb",
    "Limbu",
    "Lina",
    "Linb",
    "Linear_A",
    "Linear_B",
    "Lisu",
    "Lyci",
    "Lycian",
    "Lydi",
    "Lydian",
    "Mahajani",
    "Mahj",
    "Maka",
    "Makasar",
    "Malayalam",
    "Mand",
    "Mandaic",
    "Mani",
    "Manichaean",
    "Marc",
    "Marchen",
    "Masaram_Gondi",
    "Medefaidrin",
    "Medf",
    "Meetei_Mayek",
    "Mend",
    "Mende_Kikakui",
    "Merc",
    "Mero",
    "Meroitic_Cursive",
    "Meroitic_Hieroglyphs",
    "Miao",
    "Mlym",
    "Modi",
    "Mong",
    "Mongolian",
    "Mro",
    "Mroo",
    "Mtei",
    "Mult",
    "Multani",
    "Myanmar",
    "Mymr",
    "Nabataean",
    "Nag_Mundari",
    "Nagm",
    "Nand",
    "Nandinagari",
    "Narb",
    "Nbat",
    "New_Tai_Lue",
    "Newa",
    "Nko",
    "Nkoo",
    "Nshu",
    "Nushu",
    "Nyiakeng_Puachue_Hmong",
    "Ogam",
    "Ogham",
    "Ol_Chiki",
    "Ol_Onal",
    "Olck",
    "Old_Hungarian",
    "Old_Italic",
    "Old_North_Arabian",
    "Old_Permic",
    "Old_Persian",
    "Old_Sogdian",
    "Old_South_Arabian",
    "Old_Turkic",
    "Old_Uyghur",
    "Onao",
    "Oriya",
    "Orkh",
    "Orya",
    "Osage",
    "Osge",
    "Osma",
    "Osmanya",
    "Ougr",
    "Pahawh_Hmong",
    "Palm",
    "Palmyrene",
    "Pau_Cin_Hau",
    "Pauc",
    "Perm",
    "Phag",
    "Phags_Pa",
    "Phli",
    "Phlp",
    "Phnx",
    "Phoenician",
    "Plrd",
    "Prti",
    "Psalter_Pahlavi",
    "Qaac",
    "Qaai",
    "Rejang",
    "Rjng",
    "Rohg",
    "Runic",
    "Runr",
    "Samaritan",
    "Samr",
    "Sarb",
    "Saur",
    "Saurashtra",
    "Sgnw",
    "Sharada",
    "Shavian",
    "Shaw",
    "Shrd",
    "Sidd",
    "Siddham",
    "Sidetic",
    "Sidt",
    "SignWriting",
    "Sind",
    "Sinh",
    "Sinhala",
    "Sogd",
    "Sogdian",
    "Sogo",
    "Sora",
    "Sora_Sompeng",
    "Soyo",
    "Soyombo",
    "Sund",
    "Sundanese",
    "Sunu",
    "Sunuwar",
    "Sylo",
    "Syloti_Nagri",
    "Syrc",
    "Syriac",
    "Tagalog",
    "Tagb",
    "Tagbanwa",
    "Tai_Le",
    "Tai_Tham",
    "Tai_Viet",
    "Tai_Yo",
    "Takr",
    "Takri",
    "Tale",
    "Talu",
    "Tamil",
    "Taml",
    "Tang",
    "Tangsa",
    "Tangut",
    "Tavt",
    "Tayo",
    "Telu",
    "Telugu",
    "Tfng",
    "Tglg",
    "Thaa",
    "Thaana",
    "Thai",
    "Tibetan",
    "Tibt",
    "Tifinagh",
    "Tirh",
    "Tirhuta",
    "Tnsa",
    "Todhri",
    "Todr",
    "Tolong_Siki",
    "Tols",
    "Toto",
    "Tulu_Tigalari",
    "Tutg",
    "Ugar",
    "Ugaritic",
    "Vai",
    "Vaii",
    "Vith",
    "Vithkuqi",
    "Wancho",
    "Wara",
    "Warang_Citi",
    "Wcho",
    "Xpeo",
    "Xsux",
    "Yezi",
    "Yezidi",
    "Yi",
    "Yiii",
    "Zanabazar_Square",
    "Zanb",
    "Zinh",
    "Zyyy",
];

/// A class's inside after its `[`, through its `]`, written to `out`;
/// `None` for one the `u` flag refuses: one never closed, a range with a set
/// at an end (`[\d-a]`, `[a-\w]`), or one whose ends are out of order
/// (`[z-a]`).
#[cfg(any(feature = "server", feature = "inspect"))]
fn class(chars: &mut Chars<'_>, out: &mut String) -> Option<()> {
    let negated = chars.next_if_eq(&'^').is_some();
    if chars.next_if_eq(&']').is_some() {
        // `[]` holds nothing and `[^]` everything.
        out.push_str(if negated {
            r"[\x00-\x{10FFFF}]"
        } else {
            r"[a&&b]"
        });
        return Some(());
    }
    out.push_str(if negated { "[^" } else { "[" });
    // An item with a `-` after it that is not the class's last character
    // starts a range; after a range the class starts over, so `[a-z-0]`
    // holds `-` and `0` beside `a` to `z`.
    while let Some(first) = item(chars)? {
        let mut ahead = chars.clone();
        if ahead.next() == Some('-') && !matches!(ahead.peek(), None | Some(']')) {
            chars.next();
            let (Atom::Char(low), Some(Atom::Char(high))) = (first, item(chars)?) else {
                return None;
            };
            if low > high {
                return None;
            }
            push_char(out, low);
            out.push('-');
            push_char(out, high);
        } else {
            match first {
                Atom::Char(found) => push_char(out, found),
                Atom::Set(set) => out.push_str(&set),
            }
        }
    }
    out.push(']');
    Some(())
}

/// The next item of a class: `Some(None)` at its `]`, and `None` where the
/// pattern ends first or an escape is one the flag refuses.
#[cfg(any(feature = "server", feature = "inspect"))]
fn item(chars: &mut Chars<'_>) -> Option<Option<Atom>> {
    match chars.next()? {
        ']' => Some(None),
        '\\' => {
            let escaped = chars.next()?;
            atom(escaped, chars, true).map(Some)
        }
        found => Some(Some(Atom::Char(found))),
    }
}

/// `found` as the crate reads one character anywhere: by its code point,
/// so no character a class holds is one of the crate's operators.
#[cfg(any(feature = "server", feature = "inspect"))]
fn push_char(out: &mut String, found: char) {
    use std::fmt::Write as _;
    let _ = write!(out, r"\x{{{:X}}}", u32::from(found));
}

/// The next `count` characters of `chars` as a number, if each is a hex
/// digit.
#[cfg(any(feature = "server", feature = "inspect"))]
fn hex(chars: &mut Chars<'_>, count: usize) -> Option<u32> {
    let digits: String = (0..count)
        .map_while(|_| chars.next_if(char::is_ascii_hexdigit))
        .collect();
    if digits.len() == count {
        u32::from_str_radix(&digits, 16).ok()
    } else {
        None
    }
}

#[cfg(not(any(feature = "server", feature = "inspect")))]
fn matches(_pattern: &str, _text: &str) -> Option<bool> {
    None
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn schema(value: Value) -> Map<String, Value> {
        let Value::Object(map) = value else {
            panic!("a schema is an object")
        };
        map
    }

    fn rename() -> Map<String, Value> {
        schema(json!({
            "type": "object",
            "properties": {
                "title": {"type": "string"},
                "tags": {"type": "array", "items": {"type": "string"}},
                "mode": {"enum": ["draft", "final"]},
                "note": {"anyOf": [{"type": "string"}, {"type": "null"}]}
            },
            "required": ["title"],
            "additionalProperties": false
        }))
    }

    fn error(value: Value) -> String {
        validate(&rename(), &value).unwrap_err().to_string()
    }

    #[test]
    fn a_fitting_value_passes() {
        let ok = json!({"title": "Report", "tags": ["a"], "mode": "final", "note": null});
        assert_eq!(validate(&rename(), &ok), Ok(()));
    }

    #[test]
    fn a_wrong_type_names_where_and_what_was_wanted() {
        assert_eq!(
            error(json!({"title": 5})),
            "at `/title`: expected string, got number `5`"
        );
        assert_eq!(
            error(json!({"title": "a", "tags": ["b", 3]})),
            "at `/tags/1`: expected string, got number `3`"
        );
        assert_eq!(
            error(json!("title")),
            "at `/`: expected object, got string `\"title\"`"
        );
    }

    // What an application's tool gave is told where and why only: none of
    // it reaches the agent, by whichever keyword refuses it.
    #[test]
    fn an_answer_is_refused_without_what_it_holds() {
        let schema = schema(json!({
            "type": "object",
            "properties": {
                "n": {"type": "number"},
                "k": {"const": "a"},
                "e": {"enum": ["a", "b"]},
                "p": {"type": "string", "pattern": "^a$"},
                "q": {"type": "string", "pattern": "^(?=a)a$"},
                "f": false
            }
        }));
        for (key, at) in [
            ("n", "number"),
            ("k", "`\"a\"`"),
            ("e", "one of"),
            ("p", "`^a$`"),
            ("q", "cannot read"),
            ("f", "no value"),
        ] {
            let value = Value::Object(Map::from_iter([(key.to_owned(), json!("hunter2"))]));
            let loud = validate(&schema, &value).unwrap_err().to_string();
            assert!(loud.contains("hunter2"), "{loud}");
            let quiet = validate_answer(&schema, &value).unwrap_err().to_string();
            assert!(!quiet.contains("hunter2"), "{quiet}");
            assert!(quiet.contains(&format!("/{key}")), "{quiet}");
            assert!(quiet.contains(at), "{quiet}");
        }
    }

    #[test]
    fn a_missing_or_unknown_argument_is_named() {
        assert_eq!(
            error(json!({"note": "x"})),
            "at `/`: `title` is required and missing"
        );
        assert_eq!(
            error(json!({"title": "a", "colour": "red"})),
            "at `/`: `colour` is not an argument: it takes mode, note, tags, title"
        );
    }

    #[test]
    fn enums_constants_and_alternatives() {
        assert_eq!(
            error(json!({"title": "a", "mode": "wip"})),
            "at `/mode`: expected one of \"draft\", \"final\", got string `\"wip\"`"
        );
        assert_eq!(
            error(json!({"title": "a", "note": 1})),
            "at `/note`: expected string, got number `1`"
        );
        let one = schema(json!({"const": 1}));
        assert_eq!(validate(&one, &json!(1)), Ok(()));
        assert!(validate(&one, &json!(2)).is_err());
    }

    fn shaped(f: fn(Map<String, Value>) -> Map<String, Value>, given: Value) -> Value {
        Value::Object(f(schema(given)))
    }

    #[test]
    fn an_object_answer_is_given_as_it_is() {
        let record = json!({"type": "object", "properties": {"a": {"type": "string"}}});
        assert_eq!(shaped(structured, record.clone()), record);
    }

    #[test]
    fn an_answer_that_is_not_an_object_is_its_value() {
        assert_eq!(
            shaped(structured, json!({"type": "boolean"})),
            json!({
                "type": "object",
                "properties": {"value": {"type": "boolean"}},
                "required": ["value"],
            })
        );
        assert_eq!(
            shaped(structured, json!({"type": "string", "enum": ["a", "b"]}))["properties"]["value"],
            json!({"type": "string", "enum": ["a", "b"]})
        );
    }

    /// A type that refers to itself, as the compiler writes it.
    fn tree() -> Map<String, Value> {
        let body = json!({
            "type": "object",
            "properties": {
                "name": {"type": "string"},
                "kids": {"type": "array", "items": {"$ref": "#/$defs/Tree"}},
            },
            "required": ["name", "kids"],
            "additionalProperties": false,
        });
        let mut schema = schema(body.clone());
        schema.insert("$defs".into(), json!({ "Tree": body }));
        schema
    }

    #[test]
    fn a_reference_is_held_to_what_it_names_however_deep() {
        let tree = tree();
        let leaf = json!({"name": "c", "kids": []});
        let fits = json!({"name": "a", "kids": [{"name": "b", "kids": [leaf]}]});
        assert_eq!(validate(&tree, &fits), Ok(()));
        let wrong =
            json!({"name": "a", "kids": [{"name": "b", "kids": [{"name": 1, "kids": []}]}]});
        assert_eq!(
            validate(&tree, &wrong).unwrap_err().at,
            "/kids/0/kids/0/name"
        );
    }

    #[test]
    fn a_reference_to_itself_ends() {
        let endless = schema(json!({
            "$ref": "#/$defs/A",
            "$defs": {
                "A": {"anyOf": [{"$ref": "#/$defs/A"}, {"$ref": "#/$defs/B"}]},
                "B": {"$ref": "#/$defs/A"},
            },
        }));
        assert_eq!(validate(&endless, &json!(1)), Ok(()));
        structured(endless.clone());
        arguments(endless);
    }

    // The `$ref`s are from the top of the schema, so what they name stays
    // there when the answer is given as `{ value }`.
    #[test]
    fn what_references_name_stays_at_the_top() {
        let kept = shaped(arguments, Value::Object(tree()));
        assert_eq!(kept, Value::Object(tree()));
        assert_eq!(shaped(structured, kept.clone()), kept);
        let list = json!({
            "type": "array",
            "items": {"$ref": "#/$defs/List"},
            "$defs": {"List": {"type": "array", "items": {"$ref": "#/$defs/List"}}},
        });
        let given = structured(schema(list.clone()));
        assert_eq!(given["$defs"], list["$defs"]);
        assert_eq!(given["properties"]["value"]["$defs"], Value::Null);
        assert_eq!(validate(&given, &json!({"value": [[], [[]]]})), Ok(()));
        assert!(validate(&given, &json!({"value": [[], [1]]})).is_err());
    }

    #[test]
    fn a_union_with_a_reference_to_an_object_gives_it_as_it_is() {
        let mut either = tree();
        let defs = either.remove("$defs").unwrap();
        let union = json!({
            "anyOf": [{"$ref": "#/$defs/Tree"}, {"type": "null"}],
            "$defs": defs,
        });
        let given = structured(schema(union));
        assert_eq!(validate(&given, &json!({"name": "a", "kids": []})), Ok(()));
        assert_eq!(validate(&given, &json!({"value": null})), Ok(()));
        assert!(validate(&given, &json!({"value": {"name": "a", "kids": []}})).is_err());
    }

    #[test]
    fn a_union_of_objects_is_given_as_it_is() {
        // Closed, as the compiler writes a record.
        let a = json!({"type": "object", "properties": {"ok": {"const": true}},
            "required": ["ok"], "additionalProperties": false});
        let b = json!({"type": "object", "properties": {"ok": {"const": false}},
            "required": ["ok"], "additionalProperties": false});
        let given = shaped(structured, json!({"anyOf": [a, b]}));
        assert_eq!(given, json!({"anyOf": [a, b], "type": "object"}));
        let given = schema(given);
        assert_eq!(validate(&given, &json!({"ok": false})), Ok(()));
        assert!(validate(&given, &json!({"value": {"ok": false}})).is_err());
    }

    #[test]
    fn a_union_of_an_object_and_others_gives_the_others_as_their_value() {
        let record =
            json!({"type": "object", "properties": {"n": {"type": "number"}}, "required": ["n"]});
        let given = shaped(
            structured,
            json!({"anyOf": [record, {"type": "string"}, {"type": "null"}]}),
        );
        assert_eq!(
            given,
            json!({
                "type": "object",
                "anyOf": [
                    record,
                    {
                        "type": "object",
                        "properties": {"value": {"anyOf": [{"type": "string"}, {"type": "null"}]}},
                        "required": ["value"],
                    },
                ],
            })
        );
        let given = schema(given);
        assert_eq!(validate(&given, &json!({"n": 1})), Ok(()));
        assert_eq!(validate(&given, &json!({"value": "x"})), Ok(()));
        assert_eq!(validate(&given, &json!({"value": null})), Ok(()));
        assert!(validate(&given, &json!({"value": 1})).is_err());
    }

    #[test]
    fn an_answer_the_types_say_nothing_of_is_an_object_or_a_value() {
        let given = schema(shaped(structured, json!({})));
        assert_eq!(validate(&given, &json!({"any": 1})), Ok(()));
        assert_eq!(validate(&given, &json!({"value": 1})), Ok(()));
        assert!(validate(&given, &json!(1)).is_err());
    }

    #[test]
    fn arguments_are_an_object() {
        let record = json!({"type": "object", "required": ["a"]});
        assert_eq!(shaped(arguments, record.clone()), record);
        let a =
            json!({"type": "object", "properties": {"a": {"type": "string"}}, "required": ["a"]});
        let b =
            json!({"type": "object", "properties": {"b": {"type": "string"}}, "required": ["b"]});
        assert_eq!(
            shaped(arguments, json!({"anyOf": [a, b]})),
            json!({"anyOf": [a, b], "type": "object"})
        );
        assert_eq!(
            shaped(arguments, json!({"type": "string"})),
            json!({"type": "object"})
        );
        assert_eq!(shaped(arguments, json!({})), json!({"type": "object"}));
    }

    #[test]
    fn a_number_is_the_same_however_it_is_written() {
        let one = schema(json!({"type": "number", "const": 1}));
        assert_eq!(validate(&one, &json!(1.0)), Ok(()));
        let half = schema(json!({"const": 0.5}));
        assert_eq!(validate(&half, &json!(0.5)), Ok(()));
        let sizes = schema(json!({"enum": [1, 2.0]}));
        assert_eq!(validate(&sizes, &json!(1.0)), Ok(()));
        assert_eq!(validate(&sizes, &json!(2)), Ok(()));
        assert!(validate(&sizes, &json!(3)).is_err());
        let point = schema(json!({"const": {"x": 1, "at": [2]}}));
        assert_eq!(validate(&point, &json!({"x": 1.0, "at": [2.0]})), Ok(()));
        assert!(validate(&point, &json!({"x": 1, "at": [2], "y": 0})).is_err());
    }

    #[cfg(any(feature = "server", feature = "inspect"))]
    #[test]
    fn a_key_a_pattern_matches_is_held_to_it_and_no_other_is_let_by() {
        let flags = schema(json!({
            "type": "object",
            "properties": {"id": {"type": "string"}},
            "patternProperties": {
                "^data-": {"type": "string"},
                "^[0-9]+$": {"type": "number"},
                "^d": {"type": "string", "pattern": "^on$"}
            },
            "additionalProperties": false
        }));
        assert_eq!(
            validate(&flags, &json!({"id": "a", "data-x": "on", "3": 1})),
            Ok(())
        );
        let wrong = validate(&flags, &json!({"data-x": 1})).unwrap_err();
        assert_eq!(wrong.at, "/data-x");
        // Each pattern the key matches holds it, not only the first.
        let unmatched = validate(&flags, &json!({"data-x": "off"})).unwrap_err();
        assert_eq!(unmatched.at, "/data-x");
        assert!(unmatched.message.contains("^on$"), "{}", unmatched.message);
        let other = validate(&flags, &json!({"colour": "red"})).unwrap_err();
        assert_eq!(other.at, "");
        assert!(other.message.contains("`colour`"), "{}", other.message);
        assert!(other.message.contains("^data-"), "{}", other.message);
        // A pattern this crate cannot read may match or not, so a key is
        // held both to it and to what holds a key no pattern matches.
        let unread = schema(json!({
            "type": "object",
            "patternProperties": {"^(a)\\1$": {"type": "number"}},
            "additionalProperties": false
        }));
        let shut = validate(&unread, &json!({"aa": 1})).unwrap_err();
        assert!(shut.message.contains("`aa`"), "{}", shut.message);
        assert!(shut.message.contains("cannot read"), "{}", shut.message);
        let rest = schema(json!({
            "type": "object",
            "patternProperties": {"^(?=a)a+$": {"type": "number"}},
            "additionalProperties": {"type": "string"}
        }));
        // Read one way `"x"` fits, read the other it does not: refused.
        let either = validate(&rest, &json!({"aa": "x"})).unwrap_err();
        assert_eq!(either.at, "/aa");
        assert!(either.message.contains("cannot read"), "{}", either.message);
        let other = validate(&rest, &json!({"aa": 1})).unwrap_err();
        assert_eq!(other.at, "/aa");
        assert!(other.message.contains("cannot read"), "{}", other.message);
        // A key that fits both ways is taken.
        let both = schema(json!({
            "type": "object",
            "patternProperties": {"^(?=a)a+$": {"type": "number"}},
            "additionalProperties": {"type": "number"}
        }));
        assert_eq!(validate(&both, &json!({"aa": 1})), Ok(()));
        let any = schema(json!({
            "type": "object",
            "patternProperties": {"^(?=a)a+$": true},
            "additionalProperties": {"type": "string"}
        }));
        let unsure_rest = validate(&any, &json!({"aa": 1})).unwrap_err();
        assert!(
            unsure_rest.message.contains("cannot read"),
            "{}",
            unsure_rest.message
        );
        assert_eq!(validate(&any, &json!({"aa": "x"})), Ok(()));
        // So is a string held to one: it is not sure to match.
        let text = schema(json!({"type": "string", "pattern": "^(?=a)"}));
        let unsure = validate(&text, &json!("a")).unwrap_err();
        assert!(unsure.message.contains("cannot read"), "{}", unsure.message);
    }

    #[cfg(any(feature = "server", feature = "inspect"))]
    #[test]
    fn a_false_schema_holds_no_value_and_a_true_one_any() {
        let held = schema(json!({
            "type": "object",
            "properties": {"gone": false, "any": true},
            "patternProperties": {"^x-": false},
            "additionalProperties": true
        }));
        assert_eq!(validate(&held, &json!({"any": [1], "other": 2})), Ok(()));
        assert_eq!(
            validate(&held, &json!({"gone": 1})).unwrap_err().at,
            "/gone"
        );
        assert_eq!(validate(&held, &json!({"x-a": 1})).unwrap_err().at, "/x-a");
        let none = schema(json!({"type": "object", "additionalProperties": false}));
        assert!(validate(&none, &json!({"a": 1})).is_err());
        let rest = schema(
            json!({"type": "object", "properties": {"a": true}, "additionalProperties": {"type": "number"}}),
        );
        assert_eq!(validate(&rest, &json!({"b": 1})), Ok(()));
        assert_eq!(validate(&rest, &json!({"b": "x"})).unwrap_err().at, "/b");
        let empty = schema(json!({"type": "array", "items": false}));
        assert_eq!(validate(&empty, &json!([])), Ok(()));
        assert_eq!(validate(&empty, &json!([1])).unwrap_err().at, "/0");
        let all = schema(json!({"allOf": [
            {"type": "object", "required": ["a"]},
            {"type": "object", "required": ["b"]}
        ]}));
        assert_eq!(validate(&all, &json!({"a": 1, "b": 2})), Ok(()));
        assert!(validate(&all, &json!({"a": 1})).is_err());
        assert!(validate(&all, &json!({"b": 1})).is_err());
        assert_eq!(
            shaped(structured, json!({"allOf": [{}, {"type": "object"}]})),
            json!({"allOf": [{}, {"type": "object"}], "type": "object"})
        );

        let either = schema(json!({"anyOf": [false, {"type": "string"}]}));
        assert_eq!(validate(&either, &json!("a")), Ok(()));
        let wrong = validate(&either, &json!(1)).unwrap_err();
        assert!(wrong.message.contains("string"), "{}", wrong.message);
        let open = schema(json!({"anyOf": [false, true]}));
        assert_eq!(validate(&open, &json!(1)), Ok(()));
        let shut = schema(json!({"anyOf": [false]}));
        assert!(validate(&shut, &json!(1)).is_err());
    }

    #[cfg(any(feature = "server", feature = "inspect"))]
    #[test]
    fn a_pattern_reads_as_ecma_262_reads_it() {
        let fits = |pattern: &str, text: &str| {
            let string = schema(json!({"type": "string", "pattern": pattern}));
            validate(&string, &json!(text)).is_ok()
        };
        // `\d`, `\w` and `\b` are ASCII; `\s` is ECMAScript's white space and
        // line ends, and `.` no line end.
        assert!(fits(r"^\d+$", "42"));
        assert!(!fits(r"^\d+$", "\u{664}\u{662}"));
        assert!(fits(r"^\D$", "\u{664}"));
        assert!(fits(r"^\w+$", "a_1"));
        assert!(!fits(r"^\w+$", "\u{e9}"));
        assert!(fits(r"^\W$", "\u{e9}"));
        assert!(fits(r"^\s$", "\u{feff}"));
        assert!(!fits(r"^\s$", "\u{85}"));
        assert!(fits(r"^\S$", "\u{85}"));
        assert!(!fits(r"^.$", "\r"));
        assert!(!fits(r"^.$", "\u{2028}"));
        assert!(fits(r"^.$", "\u{e9}"));
        assert!(fits(r"a\b", "a\u{e9}"));
        assert!(!fits(r"a\B", "a\u{e9}"));
        // In a class too, where `[` is itself and `\b` a backspace.
        assert!(fits(r"^[\d\s-]+$", "1 2-3"));
        assert!(!fits(r"^[\d\s-]+$", "\u{661}"));
        assert!(fits(r"^[^\D]$", "7"));
        assert!(!fits(r"^[^\D]$", "\u{667}"));
        assert!(fits(r"^[\W]$", "\u{e9}"));
        assert!(fits(r"^[[]$", "["));
        assert!(fits(r"^[\b]$", "\u{8}"));
        assert!(fits(r"^[a&&b]$", "&"));
        assert!(fits(r"^[!--]$", ","));
        // `[]` holds nothing and `[^]` anything, a line end too.
        assert!(!fits(r"^a[]", "a"));
        assert!(fits(r"^[^]$", "\n"));
        assert!(fits(r"^\0$", "\u{0}"));
    }

    /// JSON Schema 2020-12 §6.4 has a pattern read with ECMA-262's `u`
    /// flag, as Ajv reads one, and `node -e 'new RegExp(p, "u")'` agrees
    /// with each line here. What the flag refuses to read is no pattern:
    /// read as none, it fails closed.
    #[cfg(any(feature = "server", feature = "inspect"))]
    #[test]
    fn a_pattern_reads_as_the_u_flag_reads_it() {
        let reads = |pattern: &str, text: &str| matches(pattern, text);
        // Escapes the flag reads.
        assert_eq!(reads(r"^\u{1F600}$", "\u{1F600}"), Some(true));
        assert_eq!(reads(r"^\u0041$", "A"), Some(true));
        assert_eq!(reads(r"^\x41$", "A"), Some(true));
        assert_eq!(reads(r"^\cA$", "\u{1}"), Some(true));
        assert_eq!(reads(r"^\ca$", "\u{1}"), Some(true));
        assert_eq!(reads(r"^a\/b$", "a/b"), Some(true));
        assert_eq!(reads(r"^[\-]$", "-"), Some(true));
        assert_eq!(reads(r"^[\/]$", "/"), Some(true));
        assert_eq!(reads(r"^\p{L}+$", "é"), Some(true));
        assert_eq!(reads(r"^\P{L}$", "1"), Some(true));
        // A property by a name the flag takes, as Unicode writes it; one the
        // `regex` crate would read loosely, the flag refuses.
        assert_eq!(reads(r"^\p{Lowercase_Letter}$", "a"), Some(true));
        assert_eq!(reads(r"^\p{gc=Lu}$", "a"), Some(false));
        assert_eq!(reads(r"^\p{Script=Greek}$", "α"), Some(true));
        assert_eq!(reads(r"^\p{sc=Grek}$", "a"), Some(false));
        assert_eq!(reads(r"^\p{scx=Latn}$", "a"), Some(true));
        assert_eq!(reads(r"^\p{White_Space}$", " "), Some(true));
        assert_eq!(reads(r"^[\p{Alpha}]$", "a"), Some(true));
        for unread in [
            r"\p{Greek}",
            r"\p{letter}",
            r"\p{Script=greek}",
            r"\p{sc=Lu}",
            r"\p{gc=Greek}",
            r"\p{Block=Basic_Latin}",
            r"\P{L u}",
            r"[\p{lowercase}]",
        ] {
            assert_eq!(reads(unread, "a"), None, "{unread}");
        }
        assert_eq!(reads(r"^\{\}\[\]\(\)\|$", "{}[]()|"), Some(true));
        assert_eq!(reads(r"^\t\n\v\f\r$", "\t\n\u{b}\u{c}\r"), Some(true));
        assert_eq!(reads(r"^a{2}b{1,}c{1,2}$", "aabcc"), Some(true));
        assert_eq!(reads("^.$", "\u{1F600}"), Some(true));
        assert_eq!(reads("^(?<word>a)$", "a"), Some(true));
        assert_eq!(reads("^a*?b+?c??d{1}?$", "bd"), Some(true));
        assert_eq!(reads("^(?:ab)+[a-c]*$", "abc"), Some(true));
        // What it refuses: `\x{41}` (without the flag, 41 `x`s), an identity
        // escape of a letter or `_`, `\-` outside a class, and a brace or
        // bracket that opens or closes nothing. A back reference it reads,
        // and this crate cannot.
        for unread in [
            r"^\x{41}$",
            r"^\x4$",
            r"^\a$",
            r"^\e$",
            r"^\_$",
            r"^\k$",
            r"^\-$",
            r"^(a)\1$",
            r"^\u{110000}$",
            r"^\c1$",
            r"^\p$",
            "^a}$",
            "^a]$",
            "^a{$",
            "^a{,2}$",
            "^{1}$",
            "^*a$",
            "a**",
            "(?:|*)",
            r"a\b+",
            "a*??",
            "(?i)a",
        ] {
            assert_eq!(reads(unread, "a"), None, "{unread:?} is no `u` pattern");
        }
    }

    /// A class reads as the `u` flag reads it: a `-` between two characters
    /// is a range, which a set (`\d`, `\p{L}`) cannot end and which runs
    /// up, and a `-` anywhere else is itself. Each line was checked with
    /// node's `new RegExp(p, "u")`.
    #[cfg(any(feature = "server", feature = "inspect"))]
    #[test]
    fn a_class_reads_as_the_u_flag_reads_it() {
        let reads = |pattern: &str, text: &str| matches(&format!("^(?:{pattern})$"), text);
        for (pattern, text, found) in [
            (r"[\d-]", "-", true),
            (r"[-\d]", "-", true),
            (r"[\d-]", "5", true),
            (r"[\w-]", "-", true),
            (r"[a-z-0]", "-", true),
            (r"[a-z-0]", "0", true),
            (r"[a-z-0]", "1", false),
            (r"[--0]", "/", true),
            (r"[a-]", "-", true),
            (r"[-a]", "-", true),
            (r"[a-a]", "a", true),
            (r"[\b]", "\u{8}", true),
            (r"[\x41-\x43]", "B", true),
            (r"[\u0041-\u{43}]", "C", true),
            (r"[\u{61}-\x62]", "b", true),
            (r"[\cA-\cC]", "\u{2}", true),
            (r"[\--\/]", ".", true),
            (r"[\--\/]", " ", false),
            (r"[\uD83D\uDE00]", "\u{1F600}", true),
            (r"[\uD83D\uDE00-\u{1F601}]", "\u{1F601}", true),
            (r"\uD83D\uDE00", "\u{1F600}", true),
            (r"[[]", "[", true),
            (r"[a&&b]", "&", true),
            (r"[^\d]", "a", true),
            (r"[^\d]", "5", false),
            (r"[\D]", "a", true),
            (r"[.]", "x", false),
            (r"[$^]", "^", true),
            (r"[\0]", "\u{0}", true),
        ] {
            assert_eq!(reads(pattern, text), Some(found), "{pattern:?} of {text:?}");
        }
        for unread in [
            r"[\d-a]",
            r"[a-\d]",
            r"[\w-z]",
            r"[\s-_]",
            r"[\D-a]",
            r"[\d-\w]",
            r"[\d-\d]",
            r"[\p{L}-z]",
            r"[a-\P{L}]",
            r"[z-a]",
            r"[\x7a-\x61]",
            r"[a",
            r"[\d",
        ] {
            assert_eq!(reads(unread, "-"), None, "{unread:?} is no `u` pattern");
        }
    }

    #[test]
    fn integers_and_unchecked_keywords() {
        let int = schema(json!({"type": "integer", "minimum": 10}));
        assert_eq!(validate(&int, &json!(3.0)), Ok(()));
        assert!(validate(&int, &json!(3.5)).is_err());
        let open = schema(json!({"type": "object"}));
        assert_eq!(validate(&open, &json!({"any": 1})), Ok(()));
    }
}
