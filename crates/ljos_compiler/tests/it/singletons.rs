//! Singletons of the project: how a file that reads one is compiled, and
//! which of the singleton's functions a tier-1 program may call in place.

use crate::oracle;

use ljos_compiler::{Code, Project, Severity, compile_file, tier1::Outcome, tier1::analyze};
use ljos_ir::{Arg, BindingKind, CompiledFile, NamedTypeKind, Op, Tier1};
use oracle::Runtime;

const THEME: &str = r#"pragma Singleton
import QtQuick
QtObject {
    property int base: 4
    function scaled(n) { return n * base }
    function grow() { base = base + 1 }
    function spelled(n) { return [n].join("") }
}
"#;

fn project(main: &str) -> Project {
    let mut project = Project::new(Runtime::new());
    project.add("Theme", THEME);
    project.add("Main", main);
    project
}

fn compile(main: &str) -> CompiledFile {
    compile_file(&project(main), "Main").expect("compiles").file
}

fn program(file: &CompiledFile, nth: usize) -> Option<Tier1> {
    let outcomes = analyze(file);
    let (_, outcome) = file
        .exprs
        .iter()
        .zip(outcomes)
        .filter(|(binding, _)| binding.kind == BindingKind::Property)
        .nth(nth)
        .expect("the binding");
    match outcome {
        Outcome::Tier1(program) => Some(program),
        Outcome::Tier2(_) => None,
    }
}

fn invokes(program: &Tier1) -> usize {
    program
        .code
        .iter()
        .filter(|op| matches!(op, Op::Invoke { .. }))
        .count()
}

/// What compiling `key` says of a singleton no qmldir lists, each with the
/// line and the column it is told at.
fn unlisted(project: &Project, key: &str) -> Vec<(u32, u32, String)> {
    let compiled = compile_file(project, key).expect("compiles");
    let found = compiled.diagnostics.into_iter();
    found
        .filter(|d| d.code == Code::UnlistedSingleton)
        .inspect(|d| assert_eq!(d.severity, Severity::Warning))
        .map(|d| (d.span.line, d.span.column, d.message))
        .collect()
}

/// Qt 6.11.2 and 6.12.1: without the line, `Theme.base` is undefined.
#[test]
fn a_singleton_no_qmldir_lists_is_told_what_line_it_needs() {
    let reads = "import QtQuick\nItem { property int a: Theme.base }\n";
    let mut project = project(reads);
    let told = unlisted(&project, "Theme");
    assert_eq!(told.len(), 1, "{told:?}");
    assert_eq!((told[0].0, told[0].1), (1, 1));
    assert!(
        told[0].2.contains("`singleton Theme 1.0 Theme.qml`"),
        "{}",
        told[0].2
    );
    // Once, of the file it is about.
    assert!(unlisted(&project, "Main").is_empty());

    // A line without the word is not enough in Qt either, and another
    // line would leave its type as it is.
    project.add_qmldir("", "Theme 1.0 Theme.qml\n");
    let told = unlisted(&project, "Theme");
    let add = "start the line of Theme in qmldir with the word `singleton`";
    assert!(told[0].2.ends_with(add), "{told:?}");
    project.add_qmldir("", "");
    project.add_qmldir("looks", "Look 1.0 ../Theme.qml\n");
    let told = unlisted(&project, "Theme");
    let add = "start the line of Look in looks/qmldir with the word `singleton`";
    assert!(told[0].2.ends_with(add), "{told:?}");
    assert!(told[0].2.contains("in Qt Look has no object"), "{told:?}");
    project.add_qmldir("looks", "");
    project.add_qmldir("", "module Kit\nTheme 1.0 Theme.qml\n");
    assert_eq!(unlisted(&project, "Theme").len(), 1);
    project.add_qmldir("", "singleton Look 1.0 Theme.qml\n");
    assert!(unlisted(&project, "Theme").is_empty());
}

#[test]
fn a_singleton_a_build_lists_or_of_ljos_is_not_told_of_a_qmldir() {
    let mut project = Project::new(Runtime::new());
    // The build writes the line for a type of the module it makes.
    project.add("Kit/Theme", THEME);
    project.add_type("Kit", "Theme", "Kit/Theme");
    assert!(unlisted(&project, "Kit/Theme").is_empty());
    // In a `.ljos` file the pragma is all there is to say.
    project
        .add_file(
            "Look.ljos",
            "pragma Singleton\nimport Ljos.Ui\nGauge { property int base: 4 }\n",
        )
        .expect("a component's file");
    assert!(unlisted(&project, "Look").is_empty());
    // A form is named without the `.ui`.
    project.add("Form.ui", THEME);
    let told = unlisted(&project, "Form.ui");
    assert!(
        told[0].2.contains("`singleton Form 1.0 Form.ui.qml`"),
        "{told:?}"
    );
}

#[test]
fn a_singleton_of_the_project_is_named_by_its_type() {
    let file = compile("import QtQuick\nItem { property int a: Theme.base }\n");
    let binding = file
        .exprs
        .iter()
        .find(|b| b.kind == BindingKind::Property)
        .expect("the binding");
    assert!(
        binding
            .params
            .iter()
            .any(|param| matches!(param.arg, Arg::Singleton(_))),
        "{:?}",
        binding.params
    );
    assert!(program(&file, 0).is_some(), "a member read is tier 1");
}

#[test]
fn a_function_that_writes_nothing_is_called_in_place() {
    let file = compile("import QtQuick\nItem { property int a: Theme.scaled(3) }\n");
    let program = program(&file, 0).expect("tier 1");
    assert_eq!(invokes(&program), 1);
    assert_eq!(file.invocable.len(), 1);
    assert_eq!(file.invocable[0].functions, ["scaled"]);
}

#[test]
fn a_function_that_writes_or_is_tier_2_is_not() {
    let writes = compile("import QtQuick\nItem { property var a: Theme.grow() }\n");
    assert!(program(&writes, 0).is_none(), "it writes a property");
    let tier2 = compile("import QtQuick\nItem { property var a: Theme.spelled(3) }\n");
    assert!(program(&tier2, 0).is_none(), "it has no program of its own");
}

#[test]
fn a_file_that_reads_no_singleton_takes_nothing_of_one() {
    let file = compile("import QtQuick\nItem { property int a: 1 + 2 }\n");
    assert!(file.invocable.is_empty(), "{:?}", file.invocable);
}

#[test]
fn a_singleton_behind_an_import_name_a_script_works_out_may_be_asked() {
    let file = compile(
        "import QtQuick\nimport \".\" as Here\n\
         Item { property string which: \"Theme\"; property var a: Here[which] }\n",
    );
    let types = file
        .exprs
        .iter()
        .flat_map(|binding| &binding.params)
        .find_map(|param| match &param.arg {
            Arg::Types { alias, types, .. } if alias.as_str() == "Here" => Some(types),
            _ => None,
        })
        .expect("the types behind the name");
    let named: Vec<_> = types.iter().map(|ty| (ty.name.as_str(), ty.kind)).collect();
    assert_eq!(
        named,
        [
            ("Main", NamedTypeKind::Type),
            ("Theme", NamedTypeKind::Singleton)
        ]
    );
    let asked: Vec<_> = file
        .invocable
        .iter()
        .map(|asked| &asked.functions)
        .collect();
    assert_eq!(asked, [&["scaled"]]);
}

#[test]
fn a_key_written_in_brackets_is_compiled_as_its_dotted_member() {
    let source =
        |member: &str| format!("import QtQuick\nItem {{ property int a: 1 + {member} }}\n");
    let dotted = program(&compile(&source("Text.AlignRight")), 0);
    assert!(dotted.is_some(), "a key is a number tier 1 reads");
    let named = program(&compile(&source("Text[\"AlignRight\"]")), 0);
    assert_eq!(
        named.map(|program| program.code),
        dotted.map(|program| program.code)
    );
    let theme = |member: &str| format!("import QtQuick\nItem {{ property int a: {member} }}\n");
    assert!(program(&compile(&theme("Theme[\"base\"]")), 0).is_some());
}
