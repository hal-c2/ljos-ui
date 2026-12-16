//! What a native method gives in a file of Ljós's API: the type Ljós's
//! table says, from the nearest type that declares the method, else
//! `unknown`, which a typed property does not take as it is.

use crate::oracle;

use ljos_compiler::{Code, Project, Severity, compile_file};
use oracle::Runtime;

/// What the checker says, as errors, of a Ljós file whose root is a
/// `root` with the id `g` and holds `binding`.
fn errors(root: &str, binding: &str) -> Vec<(Code, String)> {
    let mut project = Project::new(Runtime::new());
    let source = format!("import Ljos.Ui\n{root} {{\n    id: g\n    {binding}\n}}\n");
    project.add_ljos("Main", &source);
    let diagnostics = match compile_file(&project, "Main") {
        Ok(compiled) => compiled.diagnostics,
        Err(diagnostics) => diagnostics,
    };
    diagnostics
        .into_iter()
        .filter(|d| d.severity == Severity::Error)
        .map(|d| (d.code, d.message))
        .collect()
}

fn gives(property: &str, it: &str) -> Vec<(Code, String)> {
    vec![(
        Code::TsAssignType,
        format!("`{property}` is {}; this gives it {it}", article(property)),
    )]
}

fn article(property: &str) -> &'static str {
    if property == "s" {
        "a string"
    } else {
        "a real"
    }
}

#[test]
fn a_method_that_gives_a_number_is_not_a_string() {
    assert_eq!(
        errors("Gauge", "readonly property string s: g.level()"),
        gives("s", "a number")
    );
    assert_eq!(errors("Gauge", "readonly property real r: g.level()"), []);
}

#[test]
fn a_method_the_table_says_nothing_of_gives_unknown() {
    assert_eq!(
        errors("Gauge", "readonly property string s: g.spin()"),
        gives("s", "an unknown value")
    );
}

/// `Dial` redeclares `label` and says nothing of what it gives, so its
/// `label` is `unknown`, not the `string` of `Gauge`'s; the `level` it
/// does not redeclare is `Gauge`'s number.
#[test]
fn the_nearest_declaration_says_what_a_method_gives() {
    assert_eq!(
        errors("Gauge", "readonly property real r: g.label()"),
        gives("r", "a string")
    );
    assert_eq!(
        errors("Dial", "readonly property real r: g.label()"),
        gives("r", "an unknown value")
    );
    assert_eq!(
        errors("Dial", "readonly property string s: g.level()"),
        gives("s", "a number")
    );
}

/// What the runtime adds to a type its description lacks (beside Qt's
/// table, `font.size` and `Screen.points`) holds and gives what the
/// description of the addition says, as a member the type has does.
#[test]
fn what_the_runtime_adds_is_typed_by_its_description() {
    assert_eq!(
        errors("Meter", "readonly property string s: g.ticks()"),
        gives("s", "a number")
    );
    assert_eq!(
        errors("Meter", "readonly property string s: g.notches"),
        gives("s", "a number")
    );
    assert_eq!(
        errors("Meter", "readonly property real r: g.ticks() + g.notches"),
        []
    );
}

/// A method that answers later gives a promise of what the table says it
/// answers, which a script chains `then` on as it is; a method the table
/// says nothing of is `unknown`, which has no `then` until it is narrowed.
#[test]
fn a_method_that_answers_later_gives_a_promise() {
    assert_eq!(
        errors(
            "Gauge",
            "Component.onCompleted: g.measure().then((n: number) => g.spin(n))"
        ),
        []
    );
    assert_eq!(
        errors(
            "Gauge",
            "Component.onCompleted: g.answer().then((a: unknown) => g.spin(a), (e: unknown) => g.spin(e))"
        ),
        []
    );
    let unknown = errors(
        "Gauge",
        "Component.onCompleted: g.spin().then(() => g.spin())",
    );
    assert!(
        unknown
            .iter()
            .any(|(_, said)| said.contains("`then` has no type")),
        "{unknown:?}"
    );
}

/// A promise is not what it promises: a typed property does not take one.
#[test]
fn a_promise_is_not_its_answer() {
    let said = errors("Gauge", "readonly property real r: g.measure()");
    assert!(
        said.iter().any(|(code, _)| *code == Code::TsAssignType),
        "{said:?}"
    );
}
