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
                    self.schema(ty, Side::Argument)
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
        self.schema(ty, Side::Answer)
    }

    /// The JSON Schema of `ty`; `None` where the types say nothing (any
    /// value fits). An argument's lets by only what the checker takes, an
    /// answer's all of it (`Side`). One of a type that refers to itself
    /// names it in `$defs`, at its top.
    fn schema(&mut self, ty: Ty, side: Side) -> Option<Literal> {
        let mut told = Told {
            side,
            under: Vec::new(),
            named: Vec::new(),
            defs: Vec::new(),
        };
        let schema = self.schema_in(ty, &mut told)?;
        // The type itself is written out, so that the schema says at its
        // top what a value is.
        let own = told.named.iter().find(|(named, _)| *named == ty);
        let mut schema = match own {
            Some((_, name)) => told
                .defs
                .iter()
                .find(|(def, _)| def == name)
                .map_or(schema, |(_, body)| body.clone()),
            None => schema,
        };
        if let Literal::Object(members) = &mut schema
            && !told.defs.is_empty()
        {
            members.push(("$defs".into(), Literal::Object(told.defs)));
        }
        Some(schema)
    }

    /// The schema of `ty` where it stands in one: a `$ref` for a type that
    /// refers to itself.
    fn schema_in(&mut self, ty: Ty, told: &mut Told) -> Option<Literal> {
        if told.under.contains(&ty) && !told.named.iter().any(|(named, _)| *named == ty) {
            let name = told.name(&self.arena.display(ty, &|o| self.obj_name(o)));
            told.named.push((ty, name));
        }
        if let Some((_, name)) = told.named.iter().find(|(named, _)| *named == ty) {
            return Some(reference(name));
        }
        if told.under.len() > MOST_NESTED {
            return None;
        }
        told.under.push(ty);
        let schema = self.schema_of(ty, told);
        told.under.pop();
        let Some((_, name)) = told.named.iter().find(|(named, _)| *named == ty) else {
            return schema;
        };
        let refers = reference(name);
        let anything = Literal::Object(Vec::new());
        told.defs.push((name.clone(), schema.unwrap_or(anything)));
        Some(refers)
    }

    /// The schema of `ty`, written out.
    fn schema_of(&mut self, ty: Ty, told: &mut Told) -> Option<Literal> {
        let of = |name: &str| Some(Literal::Object(vec![("type".into(), text(name))]));
        match self.arena.kind(ty).clone() {
            Kind::String | Kind::Color => of("string"),
            Kind::Template(pattern) if pattern.open_holes().next().is_some() => {
                let written = self.arena.written_template(&pattern);
                self.schema_in(written, told)
            }
            Kind::Template(pattern) => Some(Literal::Object(vec![
                ("type".into(), text("string")),
                (
                    "pattern".into(),
                    text(&match told.side {
                        Side::Argument => pattern.sure_regex(),
                        Side::Answer => pattern.regex(),
                    }),
                ),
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
                        .schema_in(ty, told)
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
                // tool never reads is a mistake the agent should hear of. An
                // answer is as open as its type: a record the call gives may
                // have members its type does not name, as `const r = { a: 1,
                // b: 2 }; return r` gives `{ a: number }` its `b`.
                // A key a number or template index signature reads is held
                // to what it takes, each one's at once, as tsc reads the key
                // by each that covers it; every other key to what the string
                // index takes, and with none it is no argument. A symbol
                // index stands for no key JSON has.
                //
                // DECISION: each pattern finds only keys its index reads,
                // never one near them: a regular expression cannot say
                // exactly which texts are a finite `${number}` or a number's
                // own name. A key near one is then held to the string index,
                // or with none refused, as tsc holds one that is no key of
                // the index. So are the few keys of the index its pattern
                // leaves out:
                // - of a number index, a name of more than 15 significant
                //   digits, or one whose size is under 1e-307, or 1e308 and
                //   over (`NUMBER_KEY`);
                // - of a template's `${number}`, cased or not, one that may
                //   be past what a double holds: an exponent of more than two
                //   digits, or more digits than such a number surely has
                //   (`number_regex`);
                // - of a template's other cased hole, a text with a letter
                //   outside ASCII (`cased_regex`).
                let anything = || Literal::Object(Vec::new());
                let string_value = string.map(|index| self.schema_in(index.value, told));
                let mut patterns: Vec<(String, Literal)> = Vec::new();
                if let Some(number) = number {
                    let value = self.schema_in(number.value, told).unwrap_or_else(anything);
                    patterns.push((NUMBER_KEY.into(), value));
                }
                if let Kind::Indexed(indexed) = &kind {
                    for (pattern, index) in indexed.patterns.iter() {
                        // No key JSON writes is surely one of
                        // `` `row-${string & { at: number }}` ``: each is held
                        // to the string index, and to this one only where
                        // there is none.
                        let open = pattern.open_holes().next().is_some();
                        if open && string_value.is_some() {
                            continue;
                        }
                        let value = self.schema_in(index.value, told).unwrap_or_else(anything);
                        let keys = if open {
                            self.arena.written_keys(pattern)
                        } else {
                            vec![pattern.sure_regex()]
                        };
                        patterns.extend(keys.into_iter().map(|key| (key, value.clone())));
                    }
                }
                if !patterns.is_empty() {
                    schema.push(("patternProperties".into(), Literal::Object(patterns)));
                }
                // Every member of an answer fits its string index, as tsc
                // holds each member, each index and each member of a
                // record it is given to; with none, any member is let by.
                let rest = match (string_value, told.side) {
                    (Some(value), _) => Some(value.unwrap_or(Literal::Bool(true))),
                    (None, Side::Argument) => Some(Literal::Bool(false)),
                    (None, Side::Answer) => None,
                };
                if let Some(rest) = rest {
                    schema.push(("additionalProperties".into(), rest));
                }
                Some(Literal::Object(schema))
            }
            Kind::Array { elem, .. } => {
                let mut schema = vec![("type".into(), text("array"))];
                if let Some(items) = self.schema_in(elem, told) {
                    schema.push(("items".into(), items));
                }
                Some(Literal::Object(schema))
            }
            // An intersection of object types is the object type of their
            // members. Of any other, what JSON can write is the parts that
            // are not only members, all of them at once: a string of
            // `string & { unit: "px" }` crosses without its `unit`.
            Kind::Meet(parts) => {
                let mut all = Vec::new();
                for part in parts.iter().copied() {
                    if matches!(
                        self.arena.kind(part),
                        Kind::Record(_) | Kind::Indexed(_) | Kind::NonPrimitive | Kind::NonNullish
                    ) {
                        continue;
                    }
                    all.extend(self.schema_in(part, told));
                }
                match all.len() {
                    0 => {
                        let object = self.arena.object_part(ty)?;
                        self.schema_in(object, told)
                    }
                    1 => all.pop(),
                    _ => Some(Literal::Object(vec![("allOf".into(), Literal::List(all))])),
                }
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
                    return self.schema_in(parts[0], told);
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
                    options.push(self.schema_in(part, told)?);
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

/// Keys a number index signature reads, as a regular expression: texts
/// JavaScript makes of a number (`is_number_name`), and only those, so a
/// key that only looks like one (`-0`, `1e+5`, `01`) is held to what else
/// it is. It finds every one of at most 15 significant digits from 1e-307
/// up to 1e308, each in the layout JavaScript writes it in: a double holds
/// 15 decimal digits, so every such text is one JavaScript writes of the
/// number it reads as. A longer one it leaves to what else the key is:
/// which longer texts JavaScript writes, a regular expression cannot say.
const NUMBER_KEY: &str = concat!(
    r"^(?:0|NaN|-?Infinity|-?(?:",
    r"[1-9][0-9]{0,14}(?:0{1,6})?",
    r"|[1-9](?:\.[0-9]{0,13}",
    r"|[0-9]\.[0-9]{0,12}",
    r"|[0-9]{2}\.[0-9]{0,11}",
    r"|[0-9]{3}\.[0-9]{0,10}",
    r"|[0-9]{4}\.[0-9]{0,9}",
    r"|[0-9]{5}\.[0-9]{0,8}",
    r"|[0-9]{6}\.[0-9]{0,7}",
    r"|[0-9]{7}\.[0-9]{0,6}",
    r"|[0-9]{8}\.[0-9]{0,5}",
    r"|[0-9]{9}\.[0-9]{0,4}",
    r"|[0-9]{10}\.[0-9]{0,3}",
    r"|[0-9]{11}\.[0-9]{0,2}",
    r"|[0-9]{12}\.[0-9]{0,1}",
    r"|[0-9]{13}\.",
    r")[1-9]",
    r"|0\.0{0,5}[1-9](?:[0-9]{0,13}[1-9])?",
    r"|[1-9](?:\.[0-9]{0,13}[1-9])?e(?:",
    r"\+(?:2[1-9]|[3-9][0-9]|[12][0-9]{2}|30[0-7])",
    r"|-(?:[7-9]|[1-9][0-9]|[12][0-9]{2}|30[0-7])",
    r")))$",
);

/// Which way a schema holds values. A tool's arguments are refused before
/// it runs, so their schema lets by only what the checker takes, and leaves
/// out what it cannot say exactly. Its answer is refused after the call has
/// run, so its schema lets by all the checker lets the call give, and some
/// that is none of it.
#[derive(Clone, Copy)]
enum Side {
    Argument,
    Answer,
}

/// How many types may stand in one another before what is deeper lets by
/// anything.
const MOST_NESTED: usize = 16;

/// What is told of the types in a schema while it is written.
struct Told {
    side: Side,
    /// The types being written, each in the one before it.
    under: Vec<Ty>,
    /// Those met in themselves, and the names they have in `$defs`.
    named: Vec<(Ty, String)>,
    /// The schemas of those that are written.
    defs: Vec<(String, Literal)>,
}

impl Told {
    /// A name for the type written `text` that no other has: of letters,
    /// digits and `_`, as a `$ref` is a URI, which takes no `<`.
    fn name(&self, text: &str) -> String {
        let mut name = String::new();
        for part in text.split(|c: char| !c.is_ascii_alphanumeric() && c != '_') {
            if !part.is_empty() && !name.is_empty() {
                name.push('_');
            }
            name.push_str(part);
        }
        let free = |name: &str| !self.named.iter().any(|(_, taken)| taken == name);
        if !name.is_empty() && free(&name) {
            return name;
        }
        (2..)
            .map(|count| format!("{name}_{count}"))
            .find(|name| free(name))
            .expect("one of all numbers")
    }
}

/// The schema that is `name` of `$defs`.
fn reference(name: &str) -> Literal {
    Literal::Object(vec![("$ref".into(), text(&format!("#/$defs/{name}")))])
}

fn text(s: &str) -> Literal {
    Literal::String(s.to_string())
}

#[cfg(test)]
mod tests {
    use super::super::ty::{is_number_name, number_key};
    use super::NUMBER_KEY;

    /// How many significant digits a number's name has.
    fn significant(name: &str) -> usize {
        let digits: String = name
            .trim_start_matches('-')
            .split('e')
            .next()
            .unwrap_or("")
            .chars()
            .filter(char::is_ascii_digit)
            .collect();
        digits.trim_start_matches('0').trim_end_matches('0').len()
    }

    /// A number index's pattern finds only keys JavaScript writes of a
    /// number (`is_number_name`, tsc's numeric name), so a key that only
    /// looks like one is left to the string index; and it finds every one
    /// of at most 15 significant digits from 1e-307 up to 1e308.
    #[test]
    fn a_number_index_pattern_finds_only_number_names() {
        let pattern = regex::Regex::new(NUMBER_KEY).expect("a regular expression");
        let mut seed: u64 = 0x9E37_79B9_7F4A_7C15;
        let mut next = move || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed
        };
        for _ in 0..50_000 {
            let digits = 1 + (next() % 17) as usize;
            let mut mantissa = String::new();
            for at in 0..digits {
                let low = if at == 0 { 1 } else { 0 };
                mantissa.push(char::from(
                    b'0' + low + (next() % u64::from(10 - low)) as u8,
                ));
            }
            let exponent = (next() % 640) as i32 - 330;
            let written = format!("{mantissa}e{exponent}");
            let value: f64 = written.parse().expect("a number");
            for value in [value, -value] {
                let name = number_key(value);
                let normal = value.abs() >= 1e-307 && value.abs() < 1e308;
                if normal && significant(&name) <= 15 {
                    assert!(pattern.is_match(&name), "{name:?} is a number's name");
                }
                let near = [
                    name.clone(),
                    written.clone(),
                    format!("{name}0"),
                    format!("0{name}"),
                    format!("-{name}"),
                    name.replace("e+", "e"),
                    name.replace('e', "e+"),
                    format!("{name}.0"),
                    format!("{mantissa}{}", "0".repeat((next() % 12) as usize)),
                    format!("0.{}{mantissa}", "0".repeat((next() % 8) as usize)),
                    format!("{}.{}", &mantissa[..1], &mantissa[1..]),
                    {
                        let at = 1 + (next() as usize) % mantissa.len();
                        let (whole, part) = mantissa.split_at(at);
                        format!("{whole}.{}", part.trim_end_matches('0'))
                    },
                    {
                        let at = 1 + (next() as usize) % mantissa.len();
                        let (whole, part) = mantissa.split_at(at);
                        format!("0.{}{whole}{part}", "0".repeat(at % 7))
                    },
                ];
                for key in near {
                    if pattern.is_match(&key) {
                        assert!(
                            is_number_name(&key),
                            "{key:?} is found and is no number's name"
                        );
                    }
                }
            }
        }
        for name in [
            "0",
            "NaN",
            "Infinity",
            "-Infinity",
            "1",
            "-12",
            "1.5",
            "0.001",
            "1e-7",
        ] {
            assert!(pattern.is_match(name), "{name:?} is found");
        }
        for name in [
            "1e+21",
            "-2.5e-30",
            "100000000000000000000",
            "0.000001",
            "1.23456789",
            "12345678.1234567",
            "1234567890123.45",
            "-99999999999999.9",
            "0.000123456789012345",
            "1.23456789012345e-7",
        ] {
            assert!(pattern.is_match(name), "{name:?} is found");
        }
        for not in [
            "-0",
            "1e+5",
            "1e5",
            "1E+5",
            "01",
            "1.50",
            "+1",
            " 1",
            ".5",
            "1.",
            "x",
            "12345678901234567890",
            "1000000000000000000000",
            "0.0000001",
            "1e+400",
            "5e-324",
        ] {
            assert!(!pattern.is_match(not), "{not:?} is not found");
        }
    }
}
