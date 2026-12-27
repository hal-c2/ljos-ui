//! What a file names: the words of its code, and none that only a comment
//! or a string spells. What is code is what the parser reads as code, so a
//! `/` is a regular expression or a division as it is to the parser.

use oxc_allocator::Allocator;
use oxc_parser::{Kind, Parser, Token, config::TokensParserConfig};
use oxc_span::SourceType;

/// The code of a file, apart from its text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Code<'s> {
    /// The source with one space for each comment, string, regular
    /// expression and piece of a template's text, so its offsets are not
    /// the source's. What a template has between `${` and `}` is code.
    pub text: String,
    pub strings: Vec<Literal<'s>>,
}

/// A string literal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Literal<'s> {
    /// What stands between its quotes, as written.
    pub text: &'s str,
    /// It is what an `import`, an `export … from` or a `require` names.
    pub imported: bool,
}

/// The code of the QML or `.ljos` document `source`; `None` where it does
/// not parse whole, as QML or as a document whose scripts are typed.
pub fn document(source: &str) -> Option<Code<'_>> {
    let allocator = Allocator::default();
    let parser =
        || Parser::new(&allocator, source, SourceType::ts()).with_config(TokensParserConfig);
    let qml = parser().parse_qml();
    if !qml.panicked && qml.diagnostics.is_empty() {
        return Some(code(source, &qml.tokens));
    }
    let typed = parser().parse_typed_qml();
    (!typed.panicked && typed.diagnostics.is_empty()).then(|| code(source, &typed.tokens))
}

/// The code of the script or module `source`, read as
/// [`desugar`](crate::desugar) reads one; `None` where it does not parse
/// whole, as one with QML's `.pragma` or `.import` does not.
pub fn script(source: &str) -> Option<Code<'_>> {
    let allocator = Allocator::default();
    let source_type = SourceType::ts().with_module(true);
    let (parsed, _) = Parser::new(&allocator, source, source_type)
        .with_config(TokensParserConfig)
        .parse_with_sugar();
    (!parsed.fatal_error && parsed.diagnostics.is_empty()).then(|| code(source, &parsed.tokens))
}

fn code<'s>(source: &'s str, tokens: &[Token]) -> Code<'s> {
    let mut text = String::with_capacity(source.len());
    let mut strings = Vec::new();
    let mut end = 0;
    for (i, token) in tokens.iter().enumerate() {
        let (start, stop) = (token.start() as usize, token.end() as usize);
        // What stands between two tokens is space or a comment.
        if start > end {
            text.push(' ');
        }
        end = stop;
        match token.kind() {
            Kind::Str => {
                let before = |n: usize| i.checked_sub(n).map(|at| tokens[at].kind());
                strings.push(Literal {
                    text: source.get(start + 1..stop - 1).unwrap_or_default(),
                    imported: match before(1) {
                        Some(Kind::Import | Kind::From) => true,
                        Some(Kind::LParen) => {
                            matches!(before(2), Some(Kind::Import | Kind::Require))
                        }
                        _ => false,
                    },
                });
                text.push(' ');
            }
            Kind::RegExp
            | Kind::NoSubstitutionTemplate
            | Kind::TemplateHead
            | Kind::TemplateMiddle
            | Kind::TemplateTail => text.push(' '),
            _ => text.push_str(&source[start..stop]),
        }
    }
    Code { text, strings }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(code: &Code<'_>) -> Vec<String> {
        code.text
            .split(|c: char| !(c.is_alphanumeric() || c == '.'))
            .filter(|word| word.starts_with(char::is_uppercase))
            .map(str::to_owned)
            .collect()
    }

    #[test]
    fn a_document_names_what_its_code_does() {
        let code = document(
            "import QtQuick\nimport \"Parts\" as P\n// Aside\nItem { /* Block */\n\
             P.Gauge { text: \"Label\" + Gauge.Full; mark: `Text ${Inner.x} More` }\n\
             property var r: /Pattern/\n}\n",
        )
        .unwrap();
        assert_eq!(
            words(&code),
            ["QtQuick", "P", "Item", "P.Gauge", "Gauge.Full", "Inner.x"]
        );
        let imported = |literal: &Literal<'_>| (literal.text.to_owned(), literal.imported);
        assert_eq!(
            code.strings.iter().map(imported).collect::<Vec<_>>(),
            [("Parts".to_owned(), true), ("Label".to_owned(), false)]
        );
    }

    #[test]
    fn a_script_says_which_of_its_strings_it_imports() {
        let code = script(
            "import { a } from \"./a.lts\"\nimport \"./b.lts\"\nexport * from './c.lts'\n\
             const d = import(\"./d.lts\")\nconst e = f(\"./e.lts\")\n",
        )
        .unwrap();
        let imported: Vec<(&str, bool)> = code
            .strings
            .iter()
            .map(|literal| (literal.text, literal.imported))
            .collect();
        assert_eq!(
            imported,
            [
                ("./a.lts", true),
                ("./b.lts", true),
                ("./c.lts", true),
                ("./d.lts", true),
                ("./e.lts", false)
            ]
        );
    }

    /// `match`, `is` and the pipe are read as any code is, each token once.
    #[test]
    fn ljos_s_own_syntax_is_code() {
        let code = script(
            "const n = match (k) { when \"A\": One; default: Two; } // Three\n\
             const y = k is \"B\"\nconst z = k |> Four(%)\n",
        )
        .unwrap();
        assert_eq!(words(&code), ["One", "Two", "Four"]);
        assert_eq!(code.strings.len(), 2, "{:?}", code.strings);
        let code = document(
            "Item { property int n: match (k) { when \"A\": One; default: Two; } /* Three */ }\n",
        )
        .unwrap();
        assert_eq!(words(&code), ["Item", "One", "Two"]);
    }

    /// Type arguments are a typed document's alone.
    #[test]
    fn a_typed_document_is_code() {
        let source = "Item { function f() { return new Map<Key, Value>() } }\n";
        assert_eq!(
            words(&document(source).unwrap()),
            ["Item", "Map", "Key", "Value"]
        );
    }

    #[test]
    fn what_does_not_parse_has_no_code() {
        assert_eq!(document("Item { x: \n"), None);
        assert_eq!(script("const = 1\n"), None);
        assert_eq!(script(".pragma library\nvar a = 1\n"), None);
    }
}
