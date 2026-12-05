//! What the compiler makes of a `.ljos` file's prelude and TC39 imports
//! (docs/DIALECT.md §4.24, §4.25): QML's forms, which the IR and the engine
//! already know, and what it says when they are written where they do not
//! belong.

mod oracle;

use ljos_compiler::{Code, Compiled, Diagnostic, Project, Severity, compile_file};
use ljos_ir::{Arg, ImportSource};
use oracle::Runtime;

fn compiled(project: &Project<Runtime>, key: &str) -> Compiled {
    compile_file(project, key).unwrap_or_else(|diagnostics| panic!("{diagnostics:#?}"))
}

fn diagnostics(project: &Project<Runtime>, key: &str) -> Vec<Diagnostic> {
    match compile_file(project, key) {
        Ok(compiled) => compiled.diagnostics,
        Err(diagnostics) => diagnostics,
    }
}

fn errors(diagnostics: &[Diagnostic]) -> Vec<&Diagnostic> {
    diagnostics
        .iter()
        .filter(|d| d.severity == Severity::Error)
        .collect()
}

#[test]
fn the_prelude_is_an_import_of_the_file() {
    let mut project = Project::new(Runtime::new());
    project.add_ljos("Main", "Item {\n    Text { }\n}\n");
    let compiled = compiled(&project, "Main");
    assert!(
        errors(&compiled.diagnostics).is_empty(),
        "{:#?}",
        compiled.diagnostics
    );
    // The runtime is asked for no module it does not have: the table here
    // has `Ljos.Ui` alone.
    let modules: Vec<&ImportSource> = compiled.file.imports.iter().map(|i| &i.source).collect();
    assert_eq!(modules, [&ImportSource::Module("Ljos.Ui".into())]);
}

#[test]
fn the_prelude_comes_after_what_the_file_imports() {
    // The engine takes the first import that has a name, and the checker
    // looks in the prelude last (DIALECT.md §4.24).
    let mut project = Project::new(Runtime::new());
    project.add_ljos("Main", "import Styles\nItem { }\n");
    let compiled = compiled(&project, "Main");
    let modules: Vec<&ImportSource> = compiled.file.imports.iter().map(|i| &i.source).collect();
    assert_eq!(
        modules,
        [
            &ImportSource::Module("Styles".into()),
            &ImportSource::Module("Ljos.Ui".into())
        ]
    );
}

#[test]
fn the_engine_knows_the_prelude_the_compiler_writes() {
    // The engine lets a prelude import of a module it lacks go by, and
    // finds which imports are the prelude's in the IR's copy of the list.
    assert_eq!(ljos_front::imports::PRELUDE, ljos_ir::PRELUDE);
}

#[test]
fn a_module_the_file_imports_is_not_imported_twice() {
    let mut project = Project::new(Runtime::new());
    project.add_ljos("Main", "import Ljos.Ui\nItem { }\n");
    let compiled = compiled(&project, "Main");
    let ui = compiled
        .file
        .imports
        .iter()
        .filter(|i| i.source == ImportSource::Module("Ljos.Ui".into()))
        .count();
    assert_eq!(ui, 1);
}

#[test]
fn a_file_that_says_prelude_none_has_none() {
    let mut project = Project::new(Runtime::new());
    project.add_ljos("Main", "pragma Prelude: none\nItem { }\n");
    let said = diagnostics(&project, "Main");
    assert!(
        errors(&said).iter().any(|d| d.code == Code::UnknownType),
        "{said:#?}"
    );
}

#[test]
fn a_file_beside_one_hides_the_prelude_with_a_warning() {
    let mut project = Project::new(Runtime::new());
    project.add_ljos("Main", "Item {\n    Text { }\n}\n");
    project.add_ljos("Text", "Item { }\n");
    let said = diagnostics(&project, "Main");
    let shadow: Vec<_> = said
        .iter()
        .filter(|d| d.code == Code::PreludeShadow)
        .collect();
    assert_eq!(shadow.len(), 1, "{said:#?}");
    assert_eq!(shadow[0].severity, Severity::Warning);
    assert_eq!(Code::PreludeShadow.as_str(), "prelude-shadow");
}

#[test]
fn a_value_imported_by_name_is_read_off_its_script() {
    let mut project = Project::new(Runtime::new());
    project.add_script("shop.ts", "export const total: number = 3\n");
    project.add_ljos(
        "Main",
        "import { total } from \"./shop.ts\"\nItem {\n    width: total\n}\n",
    );
    let compiled = compiled(&project, "Main");
    assert!(
        errors(&compiled.diagnostics).is_empty(),
        "{:#?}",
        compiled.diagnostics
    );
    // The import is QML's import of the script, which the engine reads.
    assert!(
        compiled
            .file
            .imports
            .iter()
            .any(|i| i.source == ImportSource::Path("./shop.ts".into()) && i.alias.is_none()),
        "{:#?}",
        compiled.file.imports
    );
    let param = compiled
        .file
        .exprs
        .iter()
        .flat_map(|binding| &binding.params)
        .find(|param| param.name == "$import0")
        .expect("the script's namespace as a parameter");
    assert_eq!(
        param.arg,
        Arg::Namespace {
            alias: "$import0".into(),
            source: ImportSource::Path("./shop.ts".into()),
        }
    );
    assert!(
        compiled.file.js.source.contains("$import0.total"),
        "{}",
        compiled.file.js.source
    );
}

#[test]
fn an_import_that_names_nothing_is_an_error() {
    let mut project = Project::new(Runtime::new());
    project.add_script("setup.ts", "export const ready: boolean = true\n");
    project.add_ljos("Main", "import \"./setup.ts\"\nItem { }\n");
    let said = diagnostics(&project, "Main");
    let names: Vec<_> = said
        .iter()
        .filter(|d| d.code == Code::LjosImportNames)
        .collect();
    assert_eq!(names.len(), 1, "{said:#?}");
    assert_eq!(names[0].severity, Severity::Error);
    assert_eq!(
        names[0].message,
        "an import of a `.ljos` file names what it brings"
    );
    assert_eq!((names[0].span.line, names[0].span.column), (1, 1));
    assert_eq!(Code::LjosImportNames.as_str(), "ljos-import-names");
}

#[test]
fn a_component_imported_by_name_compiles() {
    let mut project = Project::new(Runtime::new());
    project.add_ljos(
        "Kit",
        "export component Badge: Rectangle {\n    property int count\n}\n\
         component Spacer: Item { }\n",
    );
    project.add_ljos(
        "Main",
        "import { Badge } from \"./Kit.ljos\"\nItem {\n    Badge { count: 2 }\n}\n",
    );
    let compiled = compiled(&project, "Main");
    assert!(
        errors(&compiled.diagnostics).is_empty(),
        "{:#?}",
        compiled.diagnostics
    );
}

#[test]
fn ljos_forms_in_a_qml_file_are_said() {
    let mut project = Project::new(Runtime::new());
    project.add_script("shop.ts", "export const total: number = 3\n");
    project.add(
        "Main",
        "import QtQuick\nimport { total } from \"./shop.ts\"\nItem { }\n",
    );
    let said = diagnostics(&project, "Main");
    assert!(
        said.iter().any(|d| d.code == Code::QmlLjosSyntax
            && d.message.starts_with("TC39's `import … from` is Ljós's")
            && d.message.ends_with("rename `Main.qml` to `Main.ljos`")),
        "{said:#?}"
    );

    let mut project = Project::new(Runtime::new());
    project.add(
        "Main",
        "import QtQuick\nItem {\n    export component Chip: Item { }\n}\n",
    );
    let said = diagnostics(&project, "Main");
    assert!(
        said.iter().any(|d| d.code == Code::QmlLjosSyntax
            && d.message.starts_with("`export component` is Ljós's")),
        "{said:#?}"
    );
}
