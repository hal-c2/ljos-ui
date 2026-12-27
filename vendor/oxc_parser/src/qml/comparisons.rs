//! `a < b > (c)` in QML's JavaScript, which has no type arguments: two
//! comparisons, where TypeScript has a call of `a<b>`.
//!
//! A document is parsed as TypeScript, for the types QML writes, so the
//! parser asks here before it reads type arguments of an expression. Where
//! TypeScript would find some, the comparison is written in parentheses as an
//! edit of its own, `(a < b) > (c)`: what reads the lowered text, or a script
//! cut out of it, as TypeScript then reads what QML does.

use oxc_ast::ast::Expression;
use oxc_span::Span;

use super::sugar::{Edit, Piece, text};
use crate::{ParserConfig, ParserImpl, diagnostics};

impl<'a, C: ParserConfig> ParserImpl<'a, C> {
    /// Whether the script being read is QML's JavaScript: a plain script of
    /// a document's, or one in a document that is not typed. Text cut out of a
    /// lowered document is read as TypeScript, with the edits of this file in it.
    pub(crate) fn reads_qml_javascript(&self) -> bool {
        self.lexer.qml && (!self.is_ts || (self.sugar.on && !self.typed))
    }

    /// At `<` or `<<` after an operand: whether it compares, being QML's
    /// JavaScript. One TypeScript would open type arguments with is kept, for
    /// the binary expression it is part of to be written in parentheses.
    pub(crate) fn at_qml_comparison(&mut self) -> bool {
        if !self.reads_qml_javascript() {
            return false;
        }
        let start = self.cur_start();
        let checkpoint = self.checkpoint();
        let arguments = self.parse_type_arguments_in_expression().is_some();
        self.rewind(checkpoint);
        if arguments {
            self.sugar.less = Some(start);
        }
        true
    }

    /// Writes the comparison at `span` in parentheses.
    pub(crate) fn qml_comparison(&mut self, span: Span) {
        let start = Span::empty(span.start);
        // A statement that starts with `(` would call the line before it. A
        // longer comparison may start at the same place.
        if self.sugar.item == Some(span.start)
            && !self.sugar.edits.iter().any(|e| e.comparison && e.span == start)
        {
            let pieces = vec![text(";", start)];
            self.sugar.edits.push(Edit { span: start, pieces, keyword: None, comparison: true });
        }
        let pieces = vec![text("(", start), Piece::Copy(span), text(")", Span::empty(span.end))];
        self.sugar.edits.push(Edit { span, pieces, keyword: None, comparison: true });
    }

    /// The error of a `<` where a value starts.
    pub(crate) fn qml_type_before_value(&mut self) -> Expression<'a> {
        let error = diagnostics::qml(
            "A value does not start with `<` in QML's JavaScript, which has neither TypeScript's `<T>value` nor its `<T>(x) => …`: cast with `value as T`",
            self.cur_token().span(),
        );
        self.fatal_error(error)
    }
}
