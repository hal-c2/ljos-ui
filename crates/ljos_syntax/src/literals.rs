//! The string and template literals of a document that run over lines.

use oxc_ast_visit::Visit;
use oxc_syntax::scope::ScopeFlags;

use crate::{
    Parsed, Span,
    ast::{LjosBindingValue, LjosMember, LjosObject},
    js::{StringLiteral, TemplateLiteral},
};

/// The spans of the string and template literals in `parsed` that run over
/// more than one line of `source`, in source order and not overlapping. Their
/// lines after the first are the literal's text, not code: a tool that
/// indents or trims lines leaves those as they are. A template is one span
/// with what is nested in its `${…}` inside it.
pub fn multiline_literals(source: &str, parsed: &Parsed<'_>) -> Vec<Span> {
    let mut found = Literals {
        source,
        spans: Vec::new(),
    };
    for pragma in &parsed.document.pragmas {
        for value in &pragma.values {
            found.keep(value.span);
        }
    }
    found.object(&parsed.document.root);
    found.spans.sort_by_key(|s| s.start);
    found.spans
}

struct Literals<'s> {
    source: &'s str,
    spans: Vec<Span>,
}

impl Literals<'_> {
    fn keep(&mut self, span: Span) {
        let text = self.source.get(span.start as usize..span.end as usize);
        if text.is_some_and(|t| t.contains('\n')) {
            self.spans.push(span);
        }
    }

    fn object(&mut self, object: &LjosObject<'_>) {
        for member in &object.members {
            match member {
                LjosMember::Object(o) => self.object(o),
                LjosMember::Binding(b) => self.value(&b.value),
                LjosMember::Property(p) => {
                    if let Some(v) = &p.value {
                        self.value(v);
                    }
                }
                LjosMember::Function(f) => self.visit_function(f, ScopeFlags::Function),
                LjosMember::InlineComponent(c) => self.object(&c.object),
                LjosMember::Signal(_) | LjosMember::Enum(_) => {}
            }
        }
    }

    fn value(&mut self, value: &LjosBindingValue<'_>) {
        match value {
            LjosBindingValue::Expression(e) => self.visit_expression(e),
            LjosBindingValue::Statement(s) => self.visit_statement(s),
            LjosBindingValue::Object(o) => self.object(o),
            LjosBindingValue::Objects(list) => {
                for o in list {
                    self.object(o);
                }
            }
        }
    }
}

impl<'a> Visit<'a> for Literals<'_> {
    // Not walked into: what is nested in a template is inside its span.
    fn visit_template_literal(&mut self, it: &TemplateLiteral<'a>) {
        self.keep(it.span);
    }

    fn visit_string_literal(&mut self, it: &StringLiteral<'a>) {
        self.keep(it.span);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Allocator, parse};

    fn texts(source: &str) -> Vec<&str> {
        let allocator = Allocator::default();
        let parsed = parse(&allocator, source);
        multiline_literals(source, &parsed)
            .into_iter()
            .map(|s| crate::text(source, s))
            .collect()
    }

    #[test]
    fn only_literals_over_lines_are_found_and_a_template_takes_its_nested_ones() {
        let source = "Item {\n    a: \"one\"\n    b: `x ${`y\nz`} w`\n    function f() { return \"p\n  q\" }\n}\n";
        assert_eq!(texts(source), ["`x ${`y\nz`} w`", "\"p\n  q\""]);
    }
}
