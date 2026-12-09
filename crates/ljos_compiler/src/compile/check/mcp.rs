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
            // Arguments are an object: one the types say nothing of takes
            // any object.
            let input = match input {
                Some(Literal::Object(fields))
                    if fields
                        .iter()
                        .any(|(k, v)| k == "type" && *v == text("object")) =>
                {
                    Literal::Object(fields)
                }
                _ => Literal::Object(vec![("type".into(), text("object"))]),
            };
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

    /// The schema of what a call gives: none for `void`, the object's own,
    /// else `{ value }`.
    fn answer(&mut self, ty: Ty) -> Option<Literal> {
        if matches!(
            self.arena.kind(ty),
            Kind::Void | Kind::Undefined | Kind::Unknown | Kind::Error | Kind::Never
        ) {
            return None;
        }
        let schema = self.schema(ty, 0)?;
        let object = matches!(&schema, Literal::Object(fields)
            if fields.iter().any(|(k, v)| k == "type" && *v == text("object")));
        if object {
            return Some(schema);
        }
        Some(Literal::Object(vec![
            ("type".into(), text("object")),
            (
                "properties".into(),
                Literal::Object(vec![("value".into(), schema)]),
            ),
            ("required".into(), Literal::List(vec![text("value")])),
        ]))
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
            Kind::Record(fields) => {
                let mut properties = Vec::new();
                let mut required = Vec::new();
                for field in fields.iter() {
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
                schema.push(("additionalProperties".into(), Literal::Bool(false)));
                Some(Literal::Object(schema))
            }
            Kind::Array { elem, .. } => {
                let mut schema = vec![("type".into(), text("array"))];
                if let Some(items) = self.schema(elem, depth + 1) {
                    schema.push(("items".into(), items));
                }
                Some(Literal::Object(schema))
            }
            Kind::Map { value, .. } => {
                let mut schema = vec![("type".into(), text("object"))];
                if let Some(values) = self.schema(value, depth + 1) {
                    schema.push(("additionalProperties".into(), values));
                }
                Some(Literal::Object(schema))
            }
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

fn text(s: &str) -> Literal {
    Literal::String(s.to_string())
}
