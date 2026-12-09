//! Checks a value against the part of JSON Schema that tool schemas use.
//!
//! An application's tool says what it takes as a schema (`Ljos.Mcp`'s
//! `inputSchema`), and the server checks the arguments against it before
//! the application is asked, so a call with the wrong arguments is refused
//! with where and why and runs nothing (§19.7). The schemas Ljós writes
//! from a call's TypeScript types use only `type`, `properties`,
//! `required`, `additionalProperties`, `items`, `enum`, `const` and
//! `anyOf`; those are what is checked here. Any other keyword is left
//! unchecked, which lets a value through rather than refusing it: the
//! application still sees it, typed as its code reads it.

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
    check(schema, value, &mut String::new())
}

/// What the values a schema allows are: all objects, none, or some of
/// each (or the schema does not say).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Shape {
    Object,
    NotObject,
    Either,
}

fn shape(schema: &Map<String, Value>) -> Shape {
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
            Value::Object(option) => shape(option),
            _ => Shape::Either,
        }));
    }
    Shape::Either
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
    match shape(&schema) {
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
                        match shape(option) {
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
    }
}

/// The `inputSchema` of a tool whose call takes what `schema` allows.
///
/// MCP's arguments are an object: a schema of objects only (a record, a
/// union of records) is kept and says so at its top, and one the types
/// say nothing of, or that allows other values, takes any object.
pub fn arguments(schema: Map<String, Value>) -> Map<String, Value> {
    match shape(&schema) {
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

/// A short form of `value` for a message: its kind, and the value itself
/// when that is short.
fn shown(value: &Value) -> String {
    let text = value.to_string();
    if text.chars().count() <= 40 {
        format!("{} `{text}`", kind(value))
    } else {
        kind(value).to_owned()
    }
}

fn check(schema: &Map<String, Value>, value: &Value, at: &mut String) -> Result<(), SchemaError> {
    if let Some(ty) = schema.get("type") {
        let types: Vec<&str> = match ty {
            Value::String(ty) => vec![ty.as_str()],
            Value::Array(types) => types.iter().filter_map(Value::as_str).collect(),
            _ => Vec::new(),
        };
        if !types.is_empty() && !types.iter().any(|ty| is(value, ty)) {
            return fail(
                at,
                format!("expected {}, got {}", types.join(" or "), shown(value)),
            );
        }
    }
    if let Some(want) = schema.get("const")
        && !same(want, value)
    {
        return fail(at, format!("expected `{want}`, got {}", shown(value)));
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
                shown(value)
            ),
        );
    }
    if let Some(Value::Array(options)) = schema.get("anyOf") {
        let mut first = None;
        for option in options.iter().filter_map(Value::as_object) {
            match check(option, value, &mut at.clone()) {
                Ok(()) => {
                    first = None;
                    break;
                }
                Err(e) => {
                    first.get_or_insert(e);
                }
            }
        }
        if let Some(e) = first {
            // The first option's reason reads best when the options are
            // alternatives for one shape (`string | null`).
            return Err(e);
        }
    }
    match value {
        Value::Object(fields) => object(schema, fields, at),
        Value::Array(items) => {
            let Some(Value::Object(item)) = schema.get("items") else {
                return Ok(());
            };
            for (i, value) in items.iter().enumerate() {
                let len = at.len();
                at.push('/');
                at.push_str(&i.to_string());
                check(item, value, at)?;
                at.truncate(len);
            }
            Ok(())
        }
        _ => Ok(()),
    }
}

fn object(
    schema: &Map<String, Value>,
    fields: &Map<String, Value>,
    at: &mut String,
) -> Result<(), SchemaError> {
    if let Some(Value::Array(required)) = schema.get("required") {
        for name in required.iter().filter_map(Value::as_str) {
            if !fields.contains_key(name) {
                return fail(at, format!("`{name}` is required and missing"));
            }
        }
    }
    let properties = schema.get("properties").and_then(Value::as_object);
    for (name, value) in fields {
        let len = at.len();
        at.push('/');
        // A JSON pointer escapes `~` and `/` in a name (RFC 6901).
        at.push_str(&name.replace('~', "~0").replace('/', "~1"));
        match (
            properties.and_then(|p| p.get(name)),
            schema.get("additionalProperties"),
        ) {
            (Some(Value::Object(property)), _) => check(property, value, at)?,
            (Some(_), _) => {}
            (None, Some(Value::Bool(false))) => {
                at.truncate(len);
                let mut known: Vec<&str> = properties
                    .map(|p| p.keys().map(String::as_str).collect())
                    .unwrap_or_default();
                known.sort_unstable();
                let takes = if known.is_empty() {
                    "it takes none".to_owned()
                } else {
                    format!("it takes {}", known.join(", "))
                };
                return fail(at, format!("`{name}` is not an argument: {takes}"));
            }
            (None, Some(Value::Object(rest))) => check(rest, value, at)?,
            (None, _) => {}
        }
        at.truncate(len);
    }
    Ok(())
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

    #[test]
    fn integers_and_unchecked_keywords() {
        let int = schema(json!({"type": "integer", "minimum": 10}));
        assert_eq!(validate(&int, &json!(3.0)), Ok(()));
        assert!(validate(&int, &json!(3.5)).is_err());
        let open = schema(json!({"type": "object"}));
        assert_eq!(validate(&open, &json!({"any": 1})), Ok(()));
    }
}
