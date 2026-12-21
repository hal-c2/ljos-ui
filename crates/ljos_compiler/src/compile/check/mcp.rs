//! `McpTool` (Ljos.Mcp, docs/ARCHITECTURE.md §19.8): its schemas written
//! from the types of its `call`. What the call is given is its
//! `inputSchema`, what it gives (a promise's value) its `outputSchema`, as
//! JSON Schema: an agent is told them when it lists the tools, and a call
//! whose arguments do not fit is refused before the application is asked.
//!
//! DECISION: an answer that is not an object is told as `{ value }`, as
//! MCP's structured content is an object; the inspector wraps it so.

use ljos_front::TypeOracle;
use ljos_ir::Literal;
use ljos_syntax::{
    GetSpan, Span,
    ast::{LjosBindingValue, LjosMember, LjosObject},
};

use super::Checker;
use super::ty::{Kind, Ty};

const MODULE: &str = "Ljos.Mcp";
const TOOL: &str = "McpTool";

/// A schema the checker wrote for a tool: the object, the property and
/// where its `call` is written.
pub(in crate::compile) struct Written {
    pub(in crate::compile) object: usize,
    pub(in crate::compile) name: &'static str,
    pub(in crate::compile) value: Literal,
    pub(in crate::compile) span: Span,
}

impl<'a, O: TypeOracle> Checker<'_, '_, 'a, '_, O> {
    /// Whether the object `index` of the file is an `McpTool`.
    pub(super) fn is_mcp_tool(&self, index: usize) -> bool {
        let types = self.c.types;
        let Some(tool) = types.oracle.module_type(MODULE, TOOL) else {
            return false;
        };
        self.c.tree.objects[index]
            .kind
            .as_ref()
            .and_then(|kind| types.base(kind))
            == Some(tool)
    }

    /// Writes the schemas of the tool `index` from its `call`, but those
    /// written by hand.
    ///
    /// DECISION: a `call` given elsewhere (a component built on McpTool)
    /// has no schema of its types: the tool takes any object, and says
    /// nothing of its answer.
    pub(super) fn declare_mcp_tool(&mut self, object: &LjosObject<'a>, index: usize) {
        let written = |name: &str| {
            object.members.iter().any(|member| match member {
                LjosMember::Binding(binding) => binding.name.as_simple() == Some(name),
                _ => false,
            })
        };
        let Some(call) = object.members.iter().find_map(|member| match member {
            LjosMember::Binding(binding) if binding.name.as_simple() == Some("call") => {
                match &binding.value {
                    LjosBindingValue::Expression(expression) => Some(expression),
                    _ => None,
                }
            }
            _ => None,
        }) else {
            return;
        };
        // Learnt quietly: the call is checked where it is written.
        self.quiet += 1;
        let outer = self.this.replace(index);
        let ty = self.expr(call, None);
        self.this = outer;
        self.quiet -= 1;
        let Kind::Function(sig) = self.arena.kind(ty).clone() else {
            return;
        };
        let span = call.span();
        if !written("inputSchema") {
            let input = match sig.params.first() {
                Some(param) => {
                    let ty = self.arena.without_undefined(param.ty);
                    self.schema(ty, 0)
                }
                None => None,
            };
            // The schema of the types as they are: the server makes it the
            // object MCP's arguments are (`ljos_mcp_core::schema::arguments`),
            // so a union of records stays one. Types that say nothing take
            // any object.
            let input =
                input.unwrap_or_else(|| Literal::Object(vec![("type".into(), text("object"))]));
            self.mcp_schemas.push(Written {
                object: index,
                name: "inputSchema",
                value: input,
                span,
            });
        }
        if !written("outputSchema") {
            let ret = match self.arena.kind(sig.ret) {
                Kind::Promise(value) => *value,
                _ => sig.ret,
            };
            if let Some(output) = self.answer(ret) {
                self.mcp_schemas.push(Written {
                    object: index,
                    name: "outputSchema",
                    value: output,
                    span,
                });
            }
        }
    }

    /// The schema of what a call gives: none for `void`, else the schema
    /// of its type as it is. The server shapes it as MCP's structured
    /// content (`ljos_mcp_core::schema::structured`), the one place that
    /// knows an object is given as it is and anything else as `{ value }`.
    fn answer(&mut self, ty: Ty) -> Option<Literal> {
        if matches!(
            self.arena.kind(ty),
            Kind::Void | Kind::Undefined | Kind::Unknown | Kind::Error | Kind::Never
        ) {
            return None;
        }
        self.schema(ty, 0)
    }

    /// The JSON Schema of `ty`; `None` where the types say nothing (any
    /// value fits). `depth` stops a type that holds itself.
    fn schema(&mut self, ty: Ty, depth: u32) -> Option<Literal> {
        if depth > 16 {
            return None;
        }
        let of = |name: &str| Some(Literal::Object(vec![("type".into(), text(name))]));
        match self.arena.kind(ty).clone() {
            Kind::String | Kind::Color => of("string"),
            Kind::Template(pattern) => Some(Literal::Object(vec![
                ("type".into(), text("string")),
                ("pattern".into(), text(&pattern.regex())),
            ])),
            Kind::Number => of("number"),
            Kind::Boolean => of("boolean"),
            Kind::Null => of("null"),
            Kind::NonPrimitive | Kind::NonNullish => of("object"),
            Kind::Str(s) => Some(Literal::Object(vec![
                ("type".into(), text("string")),
                ("const".into(), text(&s)),
            ])),
            Kind::Num(bits) => Some(Literal::Object(vec![
                ("type".into(), text("number")),
                ("const".into(), Literal::Number(f64::from_bits(bits))),
            ])),
            Kind::Bool(b) => Some(Literal::Object(vec![
                ("type".into(), text("boolean")),
                ("const".into(), Literal::Bool(b)),
            ])),
            kind @ (Kind::Record(_) | Kind::Indexed(_)) => {
                let (fields, string, number) = kind.shape()?;
                let mut properties = Vec::new();
                let mut required = Vec::new();
                // A symbol's member has no key JSON can write.
                for field in fields.iter().filter(|field| !field.symbol) {
                    let ty = self.arena.without_undefined(field.ty);
                    let schema = self
                        .schema(ty, depth + 1)
                        .unwrap_or_else(|| Literal::Object(Vec::new()));
                    properties.push((field.name.to_string(), schema));
                    if !field.optional {
                        required.push(text(&field.name));
                    }
                }
                let mut schema = vec![
                    ("type".into(), text("object")),
                    ("properties".into(), Literal::Object(properties)),
                ];
                if !required.is_empty() {
                    schema.push(("required".into(), Literal::List(required)));
                }
                // TypeScript's object types are open, but an argument the
                // tool never reads is a mistake the agent should hear of.
                // A key a number or template index signature reads is held
                // to what it takes, each one's at once, as tsc reads the key
                // by each that covers it; every other key to what the string
                // index takes, and with none it is no argument. A symbol
                // index stands for no key JSON has.
                let anything = || Literal::Object(Vec::new());
                let string_value = string.map(|index| self.schema(index.value, depth + 1));
                let mut patterns: Vec<(String, Literal)> = Vec::new();
                if let Some(number) = number {
                    let value = self
                        .schema(number.value, depth + 1)
                        .unwrap_or_else(anything);
                    patterns.push((NUMBER_KEY.into(), value));
                }
                if let Kind::Indexed(indexed) = &kind {
                    let values: Vec<Literal> = indexed
                        .patterns
                        .iter()
                        .map(|(_, index)| {
                            self.schema(index.value, depth + 1).unwrap_or_else(anything)
                        })
                        .collect();
                    for (at, (pattern, _)) in indexed.patterns.iter().enumerate() {
                        let value = values[at].clone();
                        let full = pattern.regex();
                        let Some(sure) = pattern.sure_regex() else {
                            patterns.push((full, value));
                            continue;
                        };
                        // A key the full expression finds and the sure one
                        // does not may be no key of the template, and is
                        // then held to what else it is: the string index,
                        // another index, or a member of its name, which its
                        // property holds.
                        let member = fields.iter().any(|field| {
                            !field.symbol
                                && !pattern.matches(&field.name)
                                && pattern.has_texts(&field.name)
                        });
                        let mut otherwise: Vec<Literal> = Vec::new();
                        match &string_value {
                            Some(Some(value)) => otherwise.push(value.clone()),
                            Some(None) => otherwise.push(anything()),
                            None => {}
                        }
                        if let Some((_, value)) =
                            patterns.first().filter(|(key, _)| key == NUMBER_KEY)
                        {
                            otherwise.push(value.clone());
                        }
                        otherwise.extend(
                            values
                                .iter()
                                .enumerate()
                                .filter(|&(other, _)| other != at)
                                .map(|(_, value)| value.clone()),
                        );
                        if member {
                            otherwise.push(anything());
                        }
                        if otherwise.is_empty() {
                            patterns.push((full, value));
                            continue;
                        }
                        patterns.push((sure, value.clone()));
                        let mut options = vec![value];
                        options.extend(otherwise);
                        patterns.push((
                            full,
                            Literal::Object(vec![("anyOf".into(), Literal::List(options))]),
                        ));
                    }
                }
                if !patterns.is_empty() {
                    schema.push(("patternProperties".into(), Literal::Object(patterns)));
                }
                let rest = match string_value {
                    Some(value) => value.unwrap_or(Literal::Bool(true)),
                    None => Literal::Bool(false),
                };
                schema.push(("additionalProperties".into(), rest));
                Some(Literal::Object(schema))
            }
            Kind::Array { elem, .. } => {
                let mut schema = vec![("type".into(), text("array"))];
                if let Some(items) = self.schema(elem, depth + 1) {
                    schema.push(("items".into(), items));
                }
                Some(Literal::Object(schema))
            }
            // DECISION: a JavaScript `Map` is no JSON: it is written as
            // `{}` and read back as a plain object, so its types say
            // nothing of what crosses, and any value fits.
            Kind::Map { .. } => None,
            Kind::Union(parts) => {
                let parts: Vec<Ty> = parts
                    .iter()
                    .copied()
                    .filter(|&p| !matches!(self.arena.kind(p), Kind::Undefined | Kind::Void))
                    .collect();
                if parts.len() == 1 {
                    return self.schema(parts[0], depth);
                }
                let strings: Option<Vec<Literal>> = parts
                    .iter()
                    .map(|&p| match self.arena.kind(p) {
                        Kind::Str(s) => Some(text(s)),
                        _ => None,
                    })
                    .collect();
                if let Some(strings) = strings {
                    return Some(Literal::Object(vec![
                        ("type".into(), text("string")),
                        ("enum".into(), Literal::List(strings)),
                    ]));
                }
                if parts
                    .iter()
                    .all(|&p| matches!(self.arena.kind(p), Kind::Bool(_) | Kind::Boolean))
                {
                    return of("boolean");
                }
                let mut options = Vec::new();
                for part in parts {
                    // A part that says nothing lets anything by.
                    options.push(self.schema(part, depth + 1)?);
                }
                Some(Literal::Object(vec![(
                    "anyOf".into(),
                    Literal::List(options),
                )]))
            }
            _ => None,
        }
    }
}

/// The keys a number index signature reads, as a regular expression: the
/// text JavaScript makes of a number (`is_number_name`). It lets by a few
/// that are none (`-0`, `1e+5`, which JavaScript writes `0` and `100000`),
/// whose values it then holds to the number index's where tsc would say
/// they are no member; it leaves out no key that is one. An exponent is
/// signed, as JavaScript writes one, so `1e5` is not let by.
const NUMBER_KEY: &str =
    "^(?:-?(?:0|[1-9][0-9]*)(?:\\.[0-9]*[1-9])?(?:e[+-][1-9][0-9]*)?|-?Infinity|NaN)$";

fn text(s: &str) -> Literal {
    Literal::String(s.to_string())
}

#[cfg(test)]
mod tests {
    use super::super::ty::number_key;
    use super::NUMBER_KEY;

    /// A number index's pattern lets by every key JavaScript writes of a
    /// number, and of the texts that are none only those its doc names.
    #[test]
    fn a_number_index_pattern_holds_every_key_javascript_writes() {
        let pattern = regex::Regex::new(NUMBER_KEY).expect("a regular expression");
        for value in [
            0.0,
            1.0,
            -12.0,
            1.5,
            0.001,
            1e-7,
            1e21,
            -2.5e-30,
            f64::MAX,
            f64::MIN_POSITIVE,
            f64::INFINITY,
            f64::NEG_INFINITY,
            f64::NAN,
        ] {
            let key = number_key(value);
            assert!(pattern.is_match(&key), "{key:?} is a number key");
        }
        for loose in ["-0", "1e+5"] {
            assert!(pattern.is_match(loose), "{loose:?} is let by");
        }
        for not in ["1e5", "1E+5", "01", "1.50", "+1", " 1", ".5", "1.", "x"] {
            assert!(!pattern.is_match(not), "{not:?} is not let by");
        }
    }
}
