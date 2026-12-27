//! QML mode.
//!
//! QML is a small declarative shell (about twenty productions) around
//! JavaScript. This module parses the shell with the same lexer and cursor as
//! the JavaScript parser and calls straight into it for every binding
//! expression, script block and function, so embedded JavaScript ends exactly
//! where the JavaScript grammar says it ends and all spans are file offsets.

pub mod ast;
mod comparisons;
mod recovery;
pub mod sugar;

use std::borrow::Cow;

use oxc_allocator::{Allocator, ArenaVec};
use oxc_ast::ast::{ArrowFunctionBody, Comment, Expression, IdentifierName, ObjectExpression};
use oxc_data_structures::brands::{BrandOrigin, BrandScope, Unbranded};
use oxc_diagnostics::Diagnostics;
use oxc_span::{GetSpan, Span};
use oxc_str::Str;
use oxc_syntax::precedence::Precedence;

use crate::{
    ParseOptions, ParserImpl,
    config::ParserConfig,
    context::{Context, StatementContext},
    diagnostics::{self, ParserDiagnostic},
    js::{FunctionKind, operator::kind_to_precedence},
    lexer::{Kind, Token},
    source::ValidSource,
};

use ast::*;
use recovery::Sync;

/// What ends a line, as ECMAScript has it.
const LINE_BREAKS: [char; 4] = ['\n', '\r', '\u{2028}', '\u{2029}'];

/// Return value of [`Parser::parse_qml`](crate::Parser::parse_qml).
pub struct LjosParserReturn<'a> {
    /// Every import, pragma and member that parsed; units that did not are
    /// left out and have a diagnostic (see `recovery.rs`). Only when
    /// [`panicked`](Self::panicked) is set is the root object missing, and then
    /// it is empty with a type name of `""`.
    pub document: LjosDocument<'a>,
    pub comments: ArenaVec<'a, Comment>,
    pub diagnostics: Diagnostics,
    /// The parser hit a syntax error it could not recover from (the root
    /// object has no usable type name) and stopped early.
    pub panicked: bool,
    /// The edits that write `match` and `is` away (see [`sugar::lower`]);
    /// empty when the document has neither.
    pub sugar: Vec<sugar::Edit>,
    /// Ljós: the tokens in source order, as the parser read them (a `/` it
    /// read as a regular expression is one), when parsed with a
    /// [`TokensParserConfig`](crate::config::TokensParserConfig); otherwise empty.
    pub tokens: ArenaVec<'a, Token>,
}

impl<'a> LjosParserReturn<'a> {
    /// For a source that is not one: longer than the 4 GB a span can say.
    #[cold]
    pub(crate) fn invalid(error: ParserDiagnostic<'a>, allocator: &'a Allocator) -> Self {
        let span = Span::empty(0);
        let type_name =
            LjosQualifiedName { span, parts: ArenaVec::from_value_in("", &allocator) };
        let root =
            LjosObject { span, type_name, on: None, members: ArenaVec::new_in(&allocator) };
        Self {
            document: LjosDocument {
                span,
                pragmas: ArenaVec::new_in(&allocator),
                imports: ArenaVec::new_in(&allocator),
                module_imports: ArenaVec::new_in(&allocator),
                root,
                rootless: false,
            },
            comments: ArenaVec::new_in(&allocator),
            diagnostics: error.into_diagnostic().into(),
            panicked: true,
            sugar: Vec::new(),
            tokens: ArenaVec::new_in(&allocator),
        }
    }
}

// SAFETY: `LjosParserReturn` meets `Unbranded`'s contract, as `ParserReturn` does.
// - It doesn't name `BrandOrigin` or `Brand`, or any type which does (the lexer's
//   source and positions, checkpoints, `ParserState`, `ParserImpl`).
// - It doesn't contain a `dyn Trait + 'a`.
// - Its lifetime is the lifetime of the arena. Nothing uses it as a brand.
unsafe impl Unbranded for LjosParserReturn<'_> {
    type WithLifetime<'a> = LjosParserReturn<'a>;
}

// rename-qml: keep-start
/// Renamed to [`LjosParserReturn`].
#[deprecated(note = "renamed to LjosParserReturn")]
pub type QmlParserReturn<'a> = LjosParserReturn<'a>;
// rename-qml: keep-end

impl<'a, C: ParserConfig> ParserImpl<'a, C> {
    /// Whether the `as` that starts a line of QML's script casts the operand
    /// before it, as it does in Qt. TypeScript ends the statement there, and
    /// so does a typed document, where an edit writes the `;`: its scripts are
    /// parsed again out of the document, with nothing to say they are typed.
    ///
    /// DECISION: only where a type's name follows, alone or in parentheses,
    /// and what comes after the parentheses, on that line or the next, does
    /// not go on as a call does. Any other line is the statement JavaScript
    /// makes of it (`as = 2`, `as(4)`, `as(a).b`), though Qt refuses the
    /// first and casts in the others, to what `(a).b` gives. A line break
    /// before the `.b` changes nothing, there or here.
    pub(crate) fn at_qml_cast(&mut self) -> bool {
        let casts = self.lexer.qml
            && self.at(Kind::As)
            && self.lookahead(|p| {
                p.bump_any(); // `as`
                let parenthesized = p.eat(Kind::LParen);
                if !p.cur_kind().is_identifier() || matches!(p.cur_kind(), Kind::As | Kind::Satisfies) {
                    return false;
                }
                if !parenthesized {
                    return true;
                }
                p.bump_any();
                while p.eat(Kind::Dot) {
                    p.bump_any();
                }
                p.eat(Kind::RParen)
                    && !(matches!(
                        p.cur_kind(),
                        Kind::Dot
                            | Kind::QuestionDot
                            | Kind::LParen
                            | Kind::LBrack
                            | Kind::NoSubstitutionTemplate
                            | Kind::TemplateHead
                    ) || kind_to_precedence(p.cur_kind())
                        .is_some_and(|next| next > Precedence::Compare))
            });
        if casts && self.typed {
            self.sugar_end_statement();
            return false;
        }
        casts
    }

    pub(crate) fn parse_document(
        source: ValidSource<'a>,
        options: ParseOptions,
        config: C,
        typed: bool,
    ) -> LjosParserReturn<'a> {
        // The parser is made and used up inside the closure, as in
        // `ParserImpl::parse`.
        BrandOrigin::scope_within(|brand_origin, brand_scope: BrandScope<'_, 'a>| {
            let ret = ParserImpl::new(source, options, config, brand_origin).parse_qml(typed);
            brand_scope.extend_lifetime::<LjosParserReturn>(ret)
        })
    }

    fn parse_qml(mut self, typed: bool) -> LjosParserReturn<'a> {
        self.typed = typed;
        let document = self.parse_qml_document();

        let mut panicked = false;
        if let Some(fatal_error) = self.fatal_error.take() {
            panicked = true;
            self.errors.truncate(fatal_error.errors_len);
            self.errors.push(fatal_error.error);
        }
        let mut diagnostics = self
            .lexer
            .errors
            .drain(..)
            .chain(self.errors.drain(..))
            .map(ParserDiagnostic::into_diagnostic)
            .collect::<Vec<_>>();
        // Recovery re-lexes the text it skips, so a lexer error can appear
        // twice (once as the member's fatal error); and the two lists are in
        // no particular order. Report each once, in source order.
        let at = |d: &oxc_diagnostics::OxcDiagnostic| d.labels.first().map_or(0, |l| l.offset());
        diagnostics.sort_by_key(at);
        diagnostics.dedup_by(|a, b| at(a) == at(b) && a.message == b.message);
        let diagnostics = diagnostics.into_iter().collect::<Diagnostics>();
        let mut tokens = self.lexer.take_tokens();
        if tokens.last().is_some_and(|token| token.kind() == Kind::Eof) {
            tokens.pop();
        }
        let comments = self.lexer.trivia_builder.comments.take_vec(&self.ast);

        let sugar = std::mem::take(&mut self.sugar.edits);

        LjosParserReturn { document, comments, diagnostics, panicked, sugar, tokens }
    }

    fn parse_qml_document(&mut self) -> LjosDocument<'a> {
        self.lexer.qml = true;
        self.sugar.start(self.source_text);
        self.token = self.lexer.first_token();
        let start = self.cur_start();

        let mut pragmas = ArenaVec::new_in(&self.ast);
        let mut imports = ArenaVec::new_in(&self.ast);
        let mut module_imports = ArenaVec::new_in(&self.ast);
        while self.fatal_error.is_none() {
            if self.at(Kind::Import) && self.qml_at_module_import() {
                module_imports
                    .extend(self.qml_recover(Sync::Line, |p| p.parse_qml_module_import()));
            } else if self.at(Kind::Import) {
                imports.extend(self.qml_recover(Sync::Line, |p| p.parse_qml_import()));
            } else if self.qml_at_word("pragma")
                && self.lookahead(|p| {
                    p.bump_any();
                    p.cur_kind().is_identifier_name()
                })
            {
                pragmas.extend(self.qml_recover(Sync::Line, |p| p.parse_qml_pragma()));
            } else {
                break;
            }
        }

        let root_start = self.cur_start();
        if self.fatal_error.is_none() && self.qml_at_component() {
            let root = self.parse_qml_components(root_start);
            let span = Span::new(start, self.prev_token_end.max(start));
            return LjosDocument { span, pragmas, imports, module_imports, root, rootless: true };
        }
        let root_type = self.parse_qml_qualified_name();
        let mut root = self.parse_qml_object_rest(root_start, root_type, true);
        if self.fatal_error.is_some() {
            root.span = Span::empty(root_start);
        }
        if !self.at(Kind::Eof) {
            let span = self.cur_token().span();
            self.qml_error_here("A QML document has exactly one root object", span);
        }
        // With nothing parsed there is no token before `start`; keep the span
        // well-formed rather than ending before it begins.
        let span = Span::new(start, self.prev_token_end.max(start));
        LjosDocument { span, pragmas, imports, module_imports, root, rootless: false }
    }

    fn parse_qml_pragma(&mut self) -> LjosPragma<'a> {
        let start = self.cur_start();
        self.bump_any();
        let name = self.parse_identifier_name().name.as_str();
        let mut values = ArenaVec::new_in(&self.ast);
        if self.eat(Kind::Colon) {
            values.push(self.parse_qml_pragma_value());
            while self.eat(Kind::Comma) {
                values.push(self.parse_qml_pragma_value());
            }
        }
        let value = match values.as_slice() {
            [] => None,
            [value] => Some(value.text),
            list => {
                let texts: Vec<_> = list.iter().map(|value| value.text).collect();
                Some(Str::from_str_in(&texts.join(", "), self).as_str())
            }
        };
        self.qml_end_statement(start);
        // As `ljos_syntax::pragma_says` reads it: a name or a string, and the
        // last of a list.
        if name == "Scripts" && values.last().is_some_and(|last| last.text == "JavaScript") {
            self.typed = false;
        }
        LjosPragma { span: self.end_span(start), name, value, values }
    }

    /// `Bound` or `"My Context"`, one of a list or the only one.
    fn parse_qml_pragma_value(&mut self) -> LjosPragmaValue<'a> {
        let start = self.cur_start();
        let text = if self.at(Kind::Str) {
            self.parse_qml_path()
        } else if self.qml_at_header_end() {
            self.set_unexpected();
            ""
        } else {
            self.parse_identifier_name().name.as_str()
        };
        LjosPragmaValue { span: self.end_span(start), text }
    }

    /// Where a pragma's value is due: at the import, pragma or object that
    /// comes after the pragma, whose value was left out. A value may stand on
    /// a line of its own, so the line break alone does not tell, and what
    /// comes after would be lost with the pragma if its first word were taken.
    fn qml_at_header_end(&mut self) -> bool {
        if self.at(Kind::Import) {
            return true;
        }
        let on_new_line = self.cur_token().is_on_new_line();
        self.cur_kind().is_identifier_name()
            && self.lookahead(|p| {
                p.bump_any();
                match p.cur_kind() {
                    Kind::LCurly | Kind::Dot => true,
                    Kind::Comma | Kind::Semicolon | Kind::Eof => false,
                    _ => on_new_line && !p.cur_token().is_on_new_line(),
                }
            })
    }

    fn parse_qml_import(&mut self) -> LjosImport<'a> {
        let start = self.cur_start();
        self.bump_any();
        let source = if self.at(Kind::Str) {
            LjosImportSource::Path(self.parse_qml_path())
        } else {
            LjosImportSource::Module(self.parse_qml_qualified_name())
        };
        let version = self.parse_qml_import_version();
        let alias = if self.eat(Kind::As) { Some(self.parse_identifier_name()) } else { None };
        self.qml_end_statement(start);
        LjosImport { span: self.end_span(start), source, version, alias, lowered: false }
    }

    /// `2` or `2.15`, on the import's line or below it: nothing else at the
    /// top of a file starts with a number. QML reads the two numbers and the
    /// dot apart, so there may be space or a comment between them.
    fn parse_qml_import_version(&mut self) -> Option<&'a str> {
        if !self.cur_kind().is_number() {
            return None;
        }
        let start = self.cur_start();
        let mut text = Cow::Borrowed(self.cur_src());
        self.bump_any();
        loop {
            let number = self.cur_kind().is_number();
            let goes_on = if text.contains('.') {
                text.ends_with('.') && number
            } else {
                self.at(Kind::Dot) || (number && self.cur_src().starts_with('.'))
            };
            if !goes_on {
                break;
            }
            text.to_mut().push_str(self.cur_src());
            self.bump_any();
        }
        let part = |part: &str| {
            (part == "0" || !part.starts_with('0'))
                && part.bytes().all(|b| b.is_ascii_digit())
                && part.parse::<u8>().is_ok_and(|number| number < u8::MAX)
        };
        if !text.split('.').all(part) {
            let span = self.end_span(start);
            self.set_fatal_error(diagnostics::qml(
                "An import's version is one number or two, each below 255: `2` or `2.15`",
                span,
            ));
        }
        Some(match text {
            Cow::Borrowed(text) => text,
            Cow::Owned(text) => Str::from_str_in(&text, self).as_str(),
        })
    }

    /// Ends the import or pragma that began at `start`: with a `;`, or with
    /// the line, where what comes next is on one below. It may itself be on
    /// several lines, so where its last name was left out (`import QtQuick.`)
    /// it has taken the first of the line below: what follows that name tells,
    /// and the recovery reads the line again.
    fn qml_end_statement(&mut self, start: u32) {
        if self.fatal_error.is_some() || self.eat(Kind::Semicolon) {
            return;
        }
        let took_the_root = self.at(Kind::LCurly)
            && self.source_text[start as usize..self.prev_token_end as usize].contains(LINE_BREAKS);
        if !took_the_root && (self.at(Kind::Eof) || self.qml_after_line_break()) {
            return;
        }
        let error = diagnostics::qml(
            "Expected `;` or a new line after the import or the pragma",
            self.cur_token().span(),
        );
        // Where the next import, pragma or object follows, both are whole.
        if self.qml_at_header_or_root() {
            self.error(error);
        } else {
            self.set_fatal_error(error);
        }
    }

    /// At an import, a pragma, a component or the root object.
    fn qml_at_header_or_root(&mut self) -> bool {
        matches!(self.cur_kind(), Kind::Import | Kind::Export)
            || ((self.qml_at_word("pragma") || self.qml_at_word("component"))
                && self.qml_next_is_name())
            || (self.cur_kind().is_identifier_name()
                && self.lookahead(|p| {
                    p.parse_qml_qualified_name();
                    p.fatal_error.is_none() && p.at(Kind::LCurly)
                }))
    }

    /// Whether the current token is on a line below the one before it.
    // Qt 6.11: a line break inside a comment is not one.
    fn qml_after_line_break(&self) -> bool {
        if !self.cur_token().is_on_new_line() {
            return false;
        }
        let mut between =
            &self.source_text[self.prev_token_end as usize..self.cur_start() as usize];
        while let Some(at) = between.find("/*") {
            // A `//` before it ends with its line, whatever it holds.
            if between[..at].contains(LINE_BREAKS) || between[..at].contains("//") {
                return true;
            }
            between = between[at + 2..].split_once("*/").map_or("", |(_, after)| after);
        }
        between.contains(LINE_BREAKS)
    }

    /// At an `import` that is TC39's: `import {`, `import * as`,
    /// `import type {`, or a default import (`import X from`), which is
    /// read only to be refused. QML's `import X` has no `from` after the
    /// name on its line.
    fn qml_at_module_import(&mut self) -> bool {
        self.lookahead(|p| {
            p.bump_any();
            if matches!(p.cur_kind(), Kind::LCurly | Kind::Star) {
                return true;
            }
            if !p.cur_kind().is_identifier_name() {
                return false;
            }
            let name_on_new_line = p.cur_token().is_on_new_line();
            let after_type = p.at(Kind::Type);
            p.bump_any();
            // QML's import has only a version or `as` after its module, so
            // `type {` and `type *` are TC39's wherever the lines break.
            if after_type && matches!(p.cur_kind(), Kind::LCurly | Kind::Star) {
                return true;
            }
            !name_on_new_line && p.at(Kind::From) && !p.cur_token().is_on_new_line()
        })
    }

    /// TC39's import declaration, as `import` stands at the head of a
    /// module (docs/DIALECT.md §4.25). No default import: a `.ljos` file's
    /// root is a named export under the file's name.
    fn parse_qml_module_import(&mut self) -> LjosModuleImport<'a> {
        let start = self.cur_start();
        self.bump_any();
        let type_only = self.at(Kind::Type)
            && self.lookahead(|p| {
                p.bump_any();
                matches!(p.cur_kind(), Kind::LCurly | Kind::Star)
            });
        if type_only {
            self.bump_any();
        }
        let mut namespace = None;
        let mut names = ArenaVec::new_in(&self.ast);
        if self.eat(Kind::Star) {
            self.expect(Kind::As);
            namespace = Some(self.parse_identifier_name());
        } else if self.at(Kind::LCurly) {
            let opening_span = self.cur_token().span();
            self.bump_any();
            while !self.at(Kind::RCurly) && !self.has_fatal_error() {
                names.push(self.parse_qml_import_specifier());
                if !self.eat(Kind::Comma) {
                    break;
                }
            }
            self.expect_closing(Kind::RCurly, opening_span);
        } else {
            let span = self.cur_token().span();
            self.set_fatal_error(diagnostics::qml(
                "There is no default import: name what the file brings, `import { Name } from \"./file\"`",
                span,
            ));
        }
        self.expect(Kind::From);
        let specifier_span = self.cur_token().span();
        let specifier = if self.at(Kind::Str) {
            self.parse_qml_path()
        } else {
            self.set_fatal_error(diagnostics::qml(
                "`from` is followed by the path of a file or a directory, as a string",
                specifier_span,
            ));
            ""
        };
        // TC39's rule, for which a line break inside a comment is one.
        if self.cur_token().is_on_new_line() {
            self.bump(Kind::Semicolon);
        } else {
            self.qml_end_statement(start);
        }
        LjosModuleImport {
            span: self.end_span(start),
            type_only,
            namespace,
            names,
            specifier,
            specifier_span,
        }
    }

    /// `a`, `type T` or `b as c` inside `import { … }`. `type` is the name
    /// imported unless another name follows it (`{ type }`, `{ type as t }`).
    fn parse_qml_import_specifier(&mut self) -> LjosImportName<'a> {
        let start = self.cur_start();
        let type_only = self.at(Kind::Type)
            && self.lookahead(|p| {
                p.bump_any();
                p.cur_kind().is_identifier_name() && !p.at(Kind::As)
            });
        if type_only {
            self.bump_any();
        }
        let imported = self.parse_identifier_name();
        let local = if self.eat(Kind::As) { Some(self.parse_identifier_name()) } else { None };
        LjosImportName { span: self.end_span(start), type_only, imported, local }
    }

    /// At `component Name` or `export …`, where a file of components starts
    /// in place of a root object.
    fn qml_at_component(&mut self) -> bool {
        self.at(Kind::Export) || (self.qml_at_word("component") && self.qml_next_is_name())
    }

    /// A file of components with no root object (docs/DIALECT.md §4.25):
    /// the components are the members of a root typed `""`, which no file
    /// can name.
    fn parse_qml_components(&mut self, start: u32) -> LjosObject<'a> {
        let mut members = ArenaVec::new_in(&self.ast);
        while !self.at(Kind::Eof) && self.fatal_error.is_none() {
            if !self.qml_at_component() {
                let span = self.cur_token().span();
                self.qml_error_here(
                    "A file with no root object holds only components: `export component Name: Type { }`",
                    span,
                );
                break;
            }
            members.extend(
                self.qml_recover(Sync::Member, |p| p.parse_qml_exported_component())
                    .map(LjosMember::InlineComponent),
            );
        }
        let exports = members.iter().any(|member| {
            matches!(member, LjosMember::InlineComponent(component) if component.export.is_some())
        });
        if !exports && !members.is_empty() {
            self.qml_error_here(
                "A file with no root object exports at least one component: `export component Name: Type { }`",
                Span::empty(start),
            );
        }
        let mut parts = ArenaVec::new_in(&self.ast);
        parts.push("");
        let type_name = LjosQualifiedName { span: Span::empty(start), parts };
        LjosObject { span: self.end_span(start), type_name, on: None, members }
    }

    /// `export component Name: Type { }`, or the same without `export`.
    fn parse_qml_exported_component(&mut self) -> LjosInlineComponent<'a> {
        let start = self.cur_start();
        let export = if self.at(Kind::Export) {
            let span = self.cur_token().span();
            self.bump_any();
            if !(self.qml_at_word("component") && self.qml_next_is_name()) {
                let span = self.cur_token().span();
                self.set_fatal_error(diagnostics::qml(
                    "`export` stands only before a component: `export component Name: Type { }`",
                    span,
                ));
            }
            Some(span)
        } else {
            None
        };
        let mut component = self.parse_qml_inline_component();
        component.span = self.end_span(start);
        component.export = export;
        component
    }

    /// A string that names something: a file, a module or a context. One with
    /// half a surrogate pair in it names nothing, and is U+FFFD.
    fn parse_qml_path(&mut self) -> &'a str {
        self.parse_literal_string().value.as_str().unwrap_or("\u{FFFD}")
    }

    fn parse_qml_qualified_name(&mut self) -> LjosQualifiedName<'a> {
        let start = self.cur_start();
        let mut parts = ArenaVec::new_in(&self.ast);
        parts.push(self.parse_qml_name().name.as_str());
        while self.fatal_error.is_none() && self.eat(Kind::Dot) {
            parts.push(self.parse_qml_name().name.as_str());
        }
        LjosQualifiedName { span: self.end_span(start), parts }
    }

    /// QML's keywords are contextual: `property`, `signal`, `on`, `default` and
    /// the JavaScript keywords are all usable as names.
    fn parse_qml_name(&mut self) -> IdentifierName<'a> {
        self.parse_identifier_name()
    }

    fn parse_qml_object(&mut self) -> LjosObject<'a> {
        let start = self.cur_start();
        let type_name = self.parse_qml_qualified_name();
        self.parse_qml_object_rest(start, type_name, false)
    }

    fn parse_qml_object_rest(
        &mut self,
        start: u32,
        type_name: LjosQualifiedName<'a>,
        is_root: bool,
    ) -> LjosObject<'a> {
        let on = if self.qml_at_word("on") {
            self.bump_any();
            Some(self.parse_qml_qualified_name())
        } else {
            None
        };
        let opening_span = self.cur_token().span();
        if is_root && !self.at(Kind::LCurly) {
            // The members of a file whose root lost its `{` are still worth
            // having. A nested object cannot do this: its siblings would be
            // taken for its members.
            self.qml_error_here("Expected `{` after the root object's type", opening_span);
        } else {
            self.expect(Kind::LCurly);
        }
        let mut members = ArenaVec::new_in(&self.ast);
        // Not `has_fatal_error`: that is also true at an `Undetermined` token
        // (an unterminated string), which a member's recovery should skip.
        while !self.at(Kind::RCurly) && !self.at(Kind::Eof) && self.fatal_error.is_none() {
            members.extend(self.qml_recover(Sync::Member, |p| p.parse_qml_member()).flatten());
        }
        if self.at(Kind::RCurly) {
            self.bump_any();
        } else if self.fatal_error.is_none() {
            // Unclosed at the end of the file. The object keeps its members.
            let error = diagnostics::expect_closing(
                Kind::RCurly,
                self.cur_kind(),
                self.cur_token().span(),
                opening_span,
            );
            self.error(error);
        }
        LjosObject { span: self.end_span(start), type_name, on, members }
    }

    fn parse_qml_member(&mut self) -> Option<LjosMember<'a>> {
        let start = self.cur_start();
        match self.cur_kind() {
            Kind::Semicolon => {
                // Qt's grammar has no empty member: `Item {};`, `f() {};`
                // and `x: 1;;` do not load (checked on qml6).
                let span = self.cur_token().span();
                self.error(diagnostics::unexpected_token(span));
                self.bump_any();
                return None;
            }
            Kind::Function => {
                let function =
                    self.parse_function_impl(start, /* async */ false, FunctionKind::Declaration);
                return Some(LjosMember::Function(function));
            }
            Kind::Enum if self.qml_next_is_name() => {
                return Some(LjosMember::Enum(self.parse_qml_enum()));
            }
            Kind::Export if self.qml_next_is_name() => {
                return Some(LjosMember::InlineComponent(self.parse_qml_exported_component()));
            }
            Kind::At => {
                let span = self.cur_token().span();
                self.set_fatal_error(diagnostics::qml("QML annotations are not supported yet", span));
                return None;
            }
            _ => {}
        }

        // A declaration keyword only starts a declaration when a name follows:
        // `property: 1` and `signal.x: 1` are ordinary bindings.
        if self.qml_next_is_name() {
            if self.qml_at_word("signal") {
                return Some(LjosMember::Signal(self.parse_qml_signal()));
            }
            if self.qml_at_word("component") {
                return Some(LjosMember::InlineComponent(self.parse_qml_inline_component()));
            }
            if self.qml_at_word("property")
                || self.qml_at_word("required")
                || self.qml_at_word("final")
                || matches!(self.cur_kind(), Kind::Default | Kind::Readonly)
            {
                return Some(LjosMember::Property(self.parse_qml_property()));
            }
        }

        let name = self.parse_qml_qualified_name();
        if self.eat(Kind::Colon) {
            let value = self.parse_qml_binding_value(true);
            return Some(LjosMember::Binding(LjosBinding { span: self.end_span(start), name, value }));
        }
        Some(LjosMember::Object(self.parse_qml_object_rest(start, name, false)))
    }

    fn parse_qml_property(&mut self) -> LjosPropertyDeclaration<'a> {
        let start = self.cur_start();
        let (mut is_default, mut is_required, mut is_readonly, mut is_final) =
            (false, false, false, false);
        loop {
            if !self.qml_next_is_name() {
                break;
            }
            if self.at(Kind::Default) {
                is_default = true;
            } else if self.at(Kind::Readonly) {
                is_readonly = true;
            } else if self.qml_at_word("required") {
                is_required = true;
            } else if self.qml_at_word("final") {
                is_final = true;
            } else {
                break;
            }
            self.bump_any();
        }
        // Only `required` may name a property it does not declare.
        if is_final && !(self.qml_at_word("property") && self.qml_next_is_name()) {
            let span = self.cur_token().span();
            self.set_fatal_error(diagnostics::qml(
                "`final` makes a declared property final: `final property <type> <name>`",
                span,
            ));
        }

        let type_name = if self.qml_at_word("property") && self.qml_next_is_name() {
            self.bump_any();
            Some(self.parse_qml_type_name())
        } else {
            None
        };
        let name = self.parse_qml_name();
        // A declared property takes a list of objects only when its type is
        // a list: after `property var p:` the `[` starts an array, and
        // `[Item {}]` is an error at the `{`, as in Qt.
        let objects = type_name.as_ref().is_none_or(|type_name| type_name.is_list);
        let value =
            if self.eat(Kind::Colon) { Some(self.parse_qml_binding_value(objects)) } else { None };
        self.bump(Kind::Semicolon);
        LjosPropertyDeclaration {
            span: self.end_span(start),
            is_default,
            is_required,
            is_readonly,
            is_final,
            type_name,
            name,
            value,
        }
    }

    fn parse_qml_type_name(&mut self) -> LjosTypeName<'a> {
        let start = self.cur_start();
        let name = self.parse_qml_qualified_name();
        if name.as_simple() == Some("list") && self.eat(Kind::LAngle) {
            let element = self.parse_qml_qualified_name();
            self.expect(Kind::RAngle);
            return LjosTypeName { span: self.end_span(start), name: element, is_list: true };
        }
        LjosTypeName { span: self.end_span(start), name, is_list: false }
    }

    fn parse_qml_signal(&mut self) -> LjosSignalDeclaration<'a> {
        let start = self.cur_start();
        self.bump_any();
        let name = self.parse_qml_name();
        let mut params = ArenaVec::new_in(&self.ast);
        if self.eat(Kind::LParen) {
            while !self.at(Kind::RParen) && !self.has_fatal_error() {
                params.push(self.parse_qml_signal_parameter());
                if !self.eat(Kind::Comma) {
                    break;
                }
            }
            self.expect(Kind::RParen);
        }
        self.bump(Kind::Semicolon);
        LjosSignalDeclaration { span: self.end_span(start), name, params }
    }

    /// `name: type` (current style), `type name` (legacy style) or a bare name.
    fn parse_qml_signal_parameter(&mut self) -> LjosSignalParameter<'a> {
        let typed_after = self.lookahead(|p| {
            p.bump_any();
            p.at(Kind::Colon)
        });
        if typed_after {
            let name = self.parse_qml_name();
            self.bump_any();
            return LjosSignalParameter { name, type_name: Some(self.parse_qml_type_name()) };
        }
        let bare = self.lookahead(|p| {
            p.bump_any();
            matches!(p.cur_kind(), Kind::Comma | Kind::RParen)
        });
        if bare {
            return LjosSignalParameter { name: self.parse_qml_name(), type_name: None };
        }
        let type_name = self.parse_qml_type_name();
        LjosSignalParameter { name: self.parse_qml_name(), type_name: Some(type_name) }
    }

    fn parse_qml_enum(&mut self) -> LjosEnumDeclaration<'a> {
        let start = self.cur_start();
        self.bump_any();
        let name = self.parse_qml_name();
        let opening_span = self.cur_token().span();
        self.expect(Kind::LCurly);
        let mut members = ArenaVec::new_in(&self.ast);
        let mut next = 0;
        while !self.at(Kind::RCurly) && !self.has_fatal_error() {
            let name = self.parse_qml_name();
            let value = if self.eat(Kind::Eq) {
                let negative = self.eat(Kind::Minus);
                let span = self.cur_token().span();
                let text = self.cur_src();
                let written = match text.strip_prefix("0x").or_else(|| text.strip_prefix("0X")) {
                    Some(digits) => i64::from_str_radix(digits, 16).ok(),
                    None => text.parse().ok(),
                };
                let Some(written) = written.filter(|_| self.cur_kind().is_number()) else {
                    self.set_fatal_error(diagnostics::qml("An enum's value is a whole number", span));
                    break;
                };
                self.bump_any();
                if negative { -written } else { written }
            } else {
                next
            };
            next = value + 1;
            members.push(LjosEnumMember { name, value });
            if !self.eat(Kind::Comma) {
                break;
            }
        }
        self.expect_closing(Kind::RCurly, opening_span);
        LjosEnumDeclaration { span: self.end_span(start), name, members }
    }

    fn parse_qml_inline_component(&mut self) -> LjosInlineComponent<'a> {
        let start = self.cur_start();
        self.bump_any();
        let name = self.parse_qml_name();
        self.expect(Kind::Colon);
        let object = self.parse_qml_object();
        LjosInlineComponent { span: self.end_span(start), export: None, name, object }
    }

    /// `objects`: whether `[` may start a list of objects.
    fn parse_qml_binding_value(&mut self, objects: bool) -> LjosBindingValue<'a> {
        match self.cur_kind() {
            Kind::LCurly => self.parse_qml_braced_value(),
            Kind::If | Kind::Switch | Kind::Try | Kind::With => {
                let outer = self.sugar.binding.replace(self.cur_start());
                let statement = self.context_add(Context::Return, |p| {
                    p.parse_statement_list_item(StatementContext::StatementList)
                });
                self.sugar.binding = outer;
                LjosBindingValue::Statement(statement)
            }
            Kind::LBrack if objects && self.qml_at_object_list() => {
                self.bump_any();
                let mut objects = ArenaVec::new_in(&self.ast);
                while !self.at(Kind::RBrack) && !self.has_fatal_error() {
                    objects.push(self.parse_qml_object());
                    if !self.eat(Kind::Comma) {
                        break;
                    }
                }
                // No `;` after it: a property declaration takes one, a
                // binding does not (`delegate: Item {};` does not load).
                self.expect(Kind::RBrack);
                LjosBindingValue::Objects(objects)
            }
            _ if self.qml_at_object() => {
                let object = self.parse_qml_object();
                LjosBindingValue::Object(object)
            }
            _ => self.parse_qml_expression_value(),
        }
    }

    fn parse_qml_expression_value(&mut self) -> LjosBindingValue<'a> {
        let expression = self.parse_expr();
        // A function with a block body ends at its brace, as a block does, so
        // a member may follow it on the same line: `onX: (e) => { } width: 3`.
        // Qt 6.11.2 (qml6) takes `function` and a block arrow, but not an
        // async one, an expression arrow or a parenthesised function.
        let ends_at_brace = match &expression {
            Expression::ArrowFunctionExpression(arrow) => {
                matches!(arrow.body, ArrowFunctionBody::FunctionBody(_)) && !arrow.r#async
            }
            Expression::FunctionExpression(function) => !function.r#async,
            _ => false,
        };
        // A parenthesised function ends at its `)`, after the function's span.
        if ends_at_brace && expression.span().end == self.prev_token_end {
            self.bump(Kind::Semicolon);
        } else {
            self.asi();
        }
        LjosBindingValue::Expression(expression)
    }

    /// `name: { ... }` is a script block, valued as the last statement it
    /// runs, unless it starts as JSON does: `{ "key":` or `{ 1:`. Then it is
    /// an object, and every key of it a string or a number. Qt tells the two
    /// apart by those first tokens alone (Qt 6.11.2, by running qml6):
    /// `{}` is an empty block, `{ k: 1 }` a block with a label, and
    /// `{ k: 1, j: 2 }` no script at all.
    fn parse_qml_braced_value(&mut self) -> LjosBindingValue<'a> {
        let keyed = self.lookahead(|p| {
            p.bump_any();
            let literal = p.at(Kind::Str) || p.cur_kind().is_number();
            p.bump_any();
            literal && p.at(Kind::Colon)
        });
        if !keyed {
            return LjosBindingValue::Statement(
                self.context_add(Context::Return, |p| p.parse_block_statement()),
            );
        }
        let start = self.cur_start();
        self.expect(Kind::LCurly);
        let mut properties = ArenaVec::new_in(&self.ast);
        while !self.at(Kind::RCurly) && !self.has_fatal_error() {
            if !self.at(Kind::Str) && !self.cur_kind().is_number() {
                self.expect(Kind::Decimal);
                break;
            }
            properties
                .push(self.context_add(Context::In, |p| p.parse_object_literal_element()));
            if !self.eat(Kind::Comma) {
                break;
            }
        }
        self.expect(Kind::RCurly);
        self.asi();
        LjosBindingValue::Expression(Expression::ObjectExpression(ObjectExpression::boxed(
            self.end_span(start),
            properties,
            self,
        )))
    }

    /// At `Type {` or `Ns.Type {`, where the brace is on the same line.
    fn qml_at_object(&mut self) -> bool {
        if !self.cur_kind().is_identifier_name() {
            return false;
        }
        self.lookahead(|p| {
            p.bump_any();
            while p.eat(Kind::Dot) {
                if !p.cur_kind().is_identifier_name() {
                    return false;
                }
                p.bump_any();
            }
            p.at(Kind::LCurly) && !p.cur_token().is_on_new_line()
        })
    }

    /// At `[` followed by an object: a list of objects, not an array literal.
    fn qml_at_object_list(&mut self) -> bool {
        self.lookahead(|p| {
            p.bump_any();
            p.qml_at_object()
        })
    }

    fn qml_at_word(&self, word: &str) -> bool {
        self.at(Kind::Ident) && self.cur_src() == word
    }

    /// The token after the current one is a name on the same line.
    fn qml_next_is_name(&mut self) -> bool {
        self.lookahead(|p| {
            p.bump_any();
            p.cur_kind().is_identifier_name() && !p.cur_token().is_on_new_line()
        })
    }
}
