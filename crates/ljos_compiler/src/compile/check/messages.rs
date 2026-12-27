//! The checker's rules of translated texts (docs/DIALECT.md §4.13):
//! Qt's `qsTr` family is not in a file of Ljós's API (`qt-tr`), and a
//! translated text joined to another value with `+` is two messages
//! (`i18n-concat`).

use ljos_front::{TypeOracle, names::Target};
use ljos_syntax::{
    GetSpan, JsText as _, Span,
    js::{BinaryExpression, BinaryOperator, Expression},
};

use super::Checker;
use crate::Code;

/// What Ljós writes for each of Qt's translation functions.
fn instead(name: &str) -> Option<&'static str> {
    Some(match name {
        "qsTr" => "t`…`",
        "qsTranslate" => "t({ message, context })",
        "qsTrId" => "t({ id })",
        "qsTrNoOp" | "QT_TR_NOOP" => "msg`…`",
        "qsTranslateNoOp" | "QT_TRANSLATE_NOOP" => "msg({ message, context })",
        "qsTrIdNoOp" | "QT_TRID_NOOP" => "msg({ id })",
        _ => return None,
    })
}

/// The `Ljos.Core` functions whose value is a translated text.
const TRANSLATED: &[&str] = &["t", "plural", "select", "selectOrdinal"];

impl<'a, O: TypeOracle> Checker<'_, '_, 'a, '_, O> {
    /// `name`, read where no local has it, is one of Qt's translation
    /// functions: reported, and whether it is.
    pub(super) fn qt_tr(&mut self, name: &str, span: Span) -> bool {
        let Some(instead) = instead(name) else {
            return false;
        };
        if self.listed > 0 {
            return false;
        }
        // A marked text has no rewrite: Qt's value is the string and
        // `msg`'s a descriptor, so where it is shown changes too.
        let message = if instead.starts_with("msg") {
            format!(
                "`{name}` is Qt's: write {instead} (Ljos.Core) and translate it with t(…) where it is shown"
            )
        } else {
            format!("`{name}` is Qt's: use {instead} (Ljos.Core)")
        };
        self.report(Code::QtTr, message, span);
        true
    }

    /// Whether `name`, read at `at`, is `Ljos.Core`'s: a module's import
    /// of it from `@ljos/core`, or, in a file, no local, property or id
    /// has it.
    fn core_name(&self, name: &str, at: u32) -> bool {
        if let Some(local) = self.local(name) {
            return self.core_macros.contains(&local.id);
        }
        // A module has no QML scope, and without the import its name is
        // not the macro.
        self.module.is_none()
            && match self.c.lookup(name, at) {
                None => true,
                Some(resolution) => matches!(resolution.target, Some(Target::Global(_)) | None),
            }
    }

    /// Whether `e` is a translated text: `` t`…` ``, or a call of `t`,
    /// `plural`, `select` or `selectOrdinal`.
    fn translated(&self, e: &Expression<'a>) -> bool {
        let tag = match e.without_parentheses() {
            Expression::TaggedTemplateExpression(tagged) => &tagged.tag,
            Expression::CallExpression(call) => &call.callee,
            _ => return false,
        };
        matches!(
            tag.without_parentheses(),
            Expression::Identifier(id)
                if TRANSLATED.contains(&id.name.as_str()) && self.core_name(&id.name, id.span.start)
        )
    }

    /// `binary`, a `+`: where its sum holds a translated text beside
    /// another value, says so once, at the whole sum, with the one message
    /// that says it.
    pub(super) fn concat(&mut self, binary: &BinaryExpression<'a>) {
        if binary.operator != BinaryOperator::Addition || self.summed.contains(&binary.span) {
            return;
        }
        let mut parts = Vec::new();
        let mut inner = Vec::new();
        sum(&binary.left, &mut parts, &mut inner);
        parts.push(&binary.right);
        // A group that holds a text is a sum of its own and is said alone
        // first: one message cannot hold another, and until the group is
        // one text this sum has no single message to suggest. Its own left
        // sums are then checked on their own too.
        if parts.iter().any(|p| self.group_holds_text(p)) {
            return;
        }
        self.summed.extend(inner);
        if !parts.iter().any(|p| self.translated(p)) {
            return;
        }
        // `+` adds left to right, so what comes before the first text is a
        // sum of its own (`n + 1 + t`x`` is "3x"), and stays one value.
        let first = parts.iter().position(|p| self.text_like(p)).unwrap_or(0);
        let mut one = String::new();
        if first > 1 {
            one.push_str("${");
            one.push_str(self.text(prefix(binary, parts[first - 1].span().end)));
            one.push('}');
        }
        let rest = if first > 1 {
            &parts[first..]
        } else {
            &parts[..]
        };
        for part in rest {
            match part.without_parentheses() {
                Expression::StringLiteral(s) => one.push_str(&in_template(&s.value.text())),
                Expression::TemplateLiteral(t) => one.push_str(inside(self.text(t.span))),
                Expression::TaggedTemplateExpression(t) if matches!(&t.tag, Expression::Identifier(id) if id.name == "t") =>
                {
                    one.push_str(inside(self.text(t.quasi.span)));
                }
                other => {
                    one.push_str("${");
                    one.push_str(self.text(other.span()));
                    one.push('}');
                }
            }
        }
        self.report(
            Code::I18nConcat,
            format!(
                "a translated text joined to another value is two messages: write one, t`{one}`"
            ),
            binary.span,
        );
    }

    /// Whether `e` is a text, which turns the rest of a sum into joining.
    fn text_like(&self, e: &Expression<'a>) -> bool {
        matches!(
            e.without_parentheses(),
            Expression::StringLiteral(_) | Expression::TemplateLiteral(_)
        ) || self.translated(e)
    }

    /// Whether `e` is a sum, a group on the right of `+`, with a
    /// translated text among the values it adds.
    fn group_holds_text(&self, e: &Expression<'a>) -> bool {
        match e.without_parentheses() {
            Expression::BinaryExpression(inner) if inner.operator == BinaryOperator::Addition => {
                self.holds_text(&inner.left) || self.holds_text(&inner.right)
            }
            _ => false,
        }
    }

    fn holds_text(&self, e: &Expression<'a>) -> bool {
        self.group_holds_text(e) || self.translated(e)
    }
}

/// The values `e` adds, left to right, and the spans of the sums inside it,
/// which are this one's and say nothing of their own. Only the left side is
/// stepped into: `(a + b) + c` adds as `a + b + c` does, but in
/// `a + (b + c)` the group is added first, so it is one value
/// (`n + (1 + 2)` is never "n12"), and a text inside it is that group's own
/// sum.
fn sum<'e, 'a>(e: &'e Expression<'a>, parts: &mut Vec<&'e Expression<'a>>, sums: &mut Vec<Span>) {
    match e.without_parentheses() {
        Expression::BinaryExpression(inner) if inner.operator == BinaryOperator::Addition => {
            sums.push(inner.span);
            sum(&inner.left, parts, sums);
            parts.push(&inner.right);
        }
        _ => parts.push(e),
    }
}

/// The left operand of `binary`'s sum that ends at `end`, with its
/// parentheses, so that its text is a whole expression: the parts of a sum
/// come from its left side, and `((n + 1) + 2)` cut from `n` to `2` would
/// leave a parenthesis open.
fn prefix(binary: &BinaryExpression<'_>, end: u32) -> Span {
    let mut left = &binary.left;
    loop {
        if left.without_parentheses().span().end == end {
            return left.span();
        }
        match left.without_parentheses() {
            Expression::BinaryExpression(inner) if inner.operator == BinaryOperator::Addition => {
                left = &inner.left;
            }
            // `sum` takes its parts from this spine, so the prefix is on it.
            _ => return left.span(),
        }
    }
}

/// What a template literal's text holds between its backticks.
fn inside(template: &str) -> &str {
    template
        .strip_prefix('`')
        .and_then(|t| t.strip_suffix('`'))
        .unwrap_or(template)
}

/// `text` as a template literal's text.
fn in_template(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\\' => out.push_str("\\\\"),
            '`' => out.push_str("\\`"),
            '$' if chars.peek() == Some(&'{') => out.push_str("\\$"),
            '\n' => out.push_str("\\n"),
            c => out.push(c),
        }
    }
    out
}
