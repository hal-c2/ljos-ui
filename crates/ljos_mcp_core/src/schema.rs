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
        && want != value
    {
        return fail(at, format!("expected `{want}`, got {}", shown(value)));
    }
    if let Some(Value::Array(choices)) = schema.get("enum")
        && !choices.contains(value)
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

    #[test]
    fn integers_and_unchecked_keywords() {
        let int = schema(json!({"type": "integer", "minimum": 10}));
        assert_eq!(validate(&int, &json!(3.0)), Ok(()));
        assert!(validate(&int, &json!(3.5)).is_err());
        let open = schema(json!({"type": "object"}));
        assert_eq!(validate(&open, &json!({"any": 1})), Ok(()));
    }
}
