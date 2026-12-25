//! Whether a `break` leaves a statement early: what comes after it there may
//! not have run.

use ljos_syntax::js::{ArrowFunctionExpression, BreakStatement, Class, Function, Statement};
use oxc_ast_visit::Visit;
use oxc_syntax::scope::ScopeFlags;

/// Whether `statement` is a loop, which a `break` with no label leaves.
pub(super) fn is_loop(statement: &Statement<'_>) -> bool {
    matches!(
        statement,
        Statement::DoWhileStatement(_)
            | Statement::ForInStatement(_)
            | Statement::ForOfStatement(_)
            | Statement::ForStatement(_)
            | Statement::WhileStatement(_)
    )
}

/// Whether a `break` in `body` leaves the statement `labels` name, whose
/// body it is: one of those labels, or none at all where the statement is a
/// `bare` loop and no loop or `switch` within it is the one left. One that
/// leaves a statement further out does not come out here.
pub(super) fn leaves(body: &Statement<'_>, labels: &[&str], bare: bool) -> bool {
    let mut breaks = Breaks {
        labels,
        bare,
        found: false,
    };
    breaks.visit_statement(body);
    breaks.found
}

struct Breaks<'l> {
    labels: &'l [&'l str],
    bare: bool,
    found: bool,
}

impl<'a> Visit<'a> for Breaks<'_> {
    fn visit_statement(&mut self, it: &Statement<'a>) {
        let bare = self.bare;
        self.bare &= !is_loop(it) && !matches!(it, Statement::SwitchStatement(_));
        oxc_ast_visit::walk::walk_statement(self, it);
        self.bare = bare;
    }

    fn visit_break_statement(&mut self, it: &BreakStatement<'a>) {
        self.found |= match &it.label {
            Some(label) => self.labels.contains(&label.name.as_str()),
            None => self.bare,
        };
    }

    // A `break` in a function is the function's own.
    fn visit_function(&mut self, _: &Function<'a>, _: ScopeFlags) {}

    fn visit_arrow_function_expression(&mut self, _: &ArrowFunctionExpression<'a>) {}

    fn visit_class(&mut self, _: &Class<'a>) {}
}
