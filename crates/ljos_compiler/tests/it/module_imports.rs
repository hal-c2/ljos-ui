//! What the compiler makes of a `.ljos` file's prelude and TC39 imports
//! (docs/DIALECT.md §4.24, §4.25): QML's forms, which the IR and the engine
//! already know, and what it says when they are written where they do not
//! belong.

use crate::oracle;

use ljos_compiler::{Code, Compiled, Diagnostic, Project, Severity, compile_file};
use ljos_ir::{Arg, ImportSource};
use oracle::Runtime;

fn compiled(project: &Project, key: &str) -> Compiled {
    compile_file(project, key).unwrap_or_else(|diagnostics| panic!("{diagnostics:#?}"))
}

fn diagnostics(project: &Project, key: &str) -> Vec<Diagnostic> {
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
    // has `Ljos.Ui` and `Ljos.Core`, and no `Ljos.Layout`.
    let modules: Vec<&ImportSource> = compiled.file.imports.iter().map(|i| &i.source).collect();
    assert_eq!(
        modules,
        [
            &ImportSource::Module("Ljos.Ui".into()),
            &ImportSource::Module("Ljos.Core".into())
        ]
    );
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
            &ImportSource::Module("Ljos.Ui".into()),
            &ImportSource::Module("Ljos.Core".into())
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
fn a_prelude_module_the_file_imports_keeps_its_place() {
    // The engine looks for a name in the imports the file writes, last to
    // first, and in the prelude after them, as the checker does: an
    // `import Ljos.Ui` written after `Styles` is one the file writes, and
    // only what the compiler adds is the implicit prelude.
    let mut project = Project::new(Runtime::new());
    project.add_ljos("Main", "import Styles\nimport Ljos.Ui\nItem { }\n");
    let compiled = compiled(&project, "Main");
    let imports: Vec<(&ImportSource, bool)> = compiled
        .file
        .imports
        .iter()
        .map(|i| (&i.source, i.implicit))
        .collect();
    assert_eq!(
        imports,
        [
            (&ImportSource::Module("Styles".into()), false),
            (&ImportSource::Module("Ljos.Ui".into()), false),
            (&ImportSource::Module("Ljos.Core".into()), true)
        ]
    );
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
fn a_name_the_project_has_too_is_the_global_in_a_ljos_file_with_a_warning() {
    let source = "Item {\n    property int a: new Map<string, number>().size\n    \
                  property int b: new Map<string, number>().size\n    Map { }\n}\n";
    let mut project = Project::new(Runtime::new());
    project.add_ljos("Main", source);
    project.add_ljos("Map", "Item { }\n");
    let said = diagnostics(&project, "Main");
    assert!(errors(&said).is_empty(), "{said:#?}");
    let clash: Vec<_> = said
        .iter()
        .filter(|d| d.code == Code::GlobalShadow)
        .collect();
    // Once for the name, at its first read.
    assert_eq!(clash.len(), 1, "{said:#?}");
    assert_eq!(clash[0].severity, Severity::Warning);
    assert_eq!(clash[0].span.line, 2);
    assert_eq!(Code::GlobalShadow.as_str(), "global-shadow");
}

#[test]
fn a_listed_script_that_is_not_there_is_an_error_where_it_is_read() {
    let mut project = Project::new(Runtime::new());
    project.add_qmldir("", "Prices 1.0 prices.js\n");
    project.add("Reads", "import QtQuick\nItem { width: Prices.vat(1) }\n");
    project.add("Quiet", "import QtQuick\nItem { }\n");
    let said = diagnostics(&project, "Reads");
    let said = errors(&said);
    assert_eq!(said.len(), 1, "{said:#?}");
    assert_eq!(said[0].code, Code::ScriptUnavailable);
    assert_eq!(said[0].span.line, 2);
    assert!(errors(&diagnostics(&project, "Quiet")).is_empty());
}

#[test]
fn a_listed_script_is_imported_by_its_name_or_through_its_directory_s() {
    let mut project = Project::new(Runtime::new());
    project.add_script(
        "kit/prices.lts",
        "export function vat(n: number): number { return n / 4 }\n",
    );
    project.add_script(
        "kit/ages.lts",
        "export function oldest(): number { return 9 }\n",
    );
    project.add_qmldir("kit", "Prices 1.0 prices.lts\nMap 1.0 ages.lts\n");
    for (import, read) in [
        ("import { Prices } from \"./kit/\"", "Prices.vat(8)"),
        ("import { Prices as Costs } from \"./kit/\"", "Costs.vat(8)"),
        ("import * as Kit from \"./kit/\"", "Kit.Prices.vat(8)"),
        // The name of a global is what the file imports by it, to the
        // checker as to the program.
        ("import { Map } from \"./kit/\"", "Map.oldest()"),
    ] {
        project.add_ljos("Main", format!("{import}\nItem {{ width: {read} }}\n"));
        let compiled = compiled(&project, "Main");
        assert!(
            compiled.diagnostics.is_empty(),
            "{import}: {:#?}",
            compiled.diagnostics
        );
        let mut params = compiled.file.exprs.iter().flat_map(|expr| &expr.params);
        let path = |arg: &Arg| match arg {
            Arg::Namespace {
                source: ImportSource::Path(path),
                ..
            } => Some(path.clone()),
            _ => None,
        };
        let script = params.find_map(|param| path(&param.arg));
        let file = if read.starts_with("Map") {
            "./kit/ages.lts"
        } else {
            "./kit/prices.lts"
        };
        assert_eq!(script.as_deref(), Some(file), "{import}");
    }
}

#[test]
fn a_global_s_name_imported_by_name_is_what_the_file_imports() {
    let mut project = Project::new(Runtime::new());
    project.add_script(
        "shop.lts",
        "export function parseInt(text: string): string { return text }\n",
    );
    project.add_ljos("Kind", "Item { enum Of { Flat, Round } }\n");
    project.add_ljos(
        "Main",
        "import { Kind as Map } from \"./Kind.ljos\"\n\
         import { parseInt } from \"./shop.lts\"\n\
         Item {\n    property int kind: Map.Round\n    property string text: parseInt(\"7\")\n}\n",
    );
    let said = diagnostics(&project, "Main");
    assert!(said.is_empty(), "{said:#?}");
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

#[test]
fn a_name_imported_from_javascript_with_no_declarations_is_a_boundary() {
    // As `Util.add` of `import * as Util` is (DIALECT.md §4.25).
    let mut project = Project::new(Runtime::new());
    project.add_script("util.js", "function add(a, b) { return a + b }\n");
    project.add_ljos(
        "Main",
        "import { add } from \"./util.js\"\nItem {\n    width: add(1, 2)\n}\n",
    );
    let said = diagnostics(&project, "Main");
    assert!(
        said.iter().any(|d| d.code == Code::TsBoundary
            && d.severity == Severity::Error
            && d.message.starts_with("`add` of util.js has no type")),
        "{said:#?}"
    );
}

#[test]
fn a_guard_narrows_a_name_imported() {
    let mut project = Project::new(Runtime::new());
    project.add_script(
        "shop.ts",
        "export const maybe: string | undefined = undefined\n",
    );
    project.add_ljos(
        "Main",
        "import { maybe } from \"./shop.ts\"\nItem {\n    function size(): number {\n        \
         if (maybe !== undefined) {\n            return maybe.length\n        }\n        \
         return 0\n    }\n}\n",
    );
    let said = diagnostics(&project, "Main");
    assert!(errors(&said).is_empty(), "{said:#?}");
}

#[test]
fn a_name_the_script_does_not_export_is_said_where_it_is_read() {
    let mut project = Project::new(Runtime::new());
    project.add_script("shop.ts", "export const total: number = 3\n");
    project.add_ljos(
        "Main",
        "import { missing } from \"./shop.ts\"\nItem {\n    width: missing\n}\n",
    );
    let said = diagnostics(&project, "Main");
    let found: Vec<_> = said
        .iter()
        .filter(|d| d.code == Code::UnknownMember)
        .collect();
    assert_eq!(found.len(), 1, "{said:#?}");
    assert!(
        found[0]
            .message
            .starts_with("`missing` is not exported by shop.ts: it exports `total`"),
        "{said:#?}"
    );
}

#[test]
fn a_type_only_namespace_is_no_value() {
    let mut project = Project::new(Runtime::new());
    project.add_script(
        "shop.ts",
        "export const total: number = 3\nexport interface Row { name: string }\n",
    );
    project.add_ljos(
        "Main",
        "import type * as Shop from \"./shop.ts\"\nItem {\n    property Shop.Row picked\n    \
         width: Shop.total\n}\n",
    );
    let said = diagnostics(&project, "Main");
    let found: Vec<_> = errors(&said)
        .into_iter()
        .filter(|d| d.code == Code::TsNoAny)
        .collect();
    assert_eq!(found.len(), 1, "{said:#?}");
    assert_eq!(
        found[0].message,
        "`Shop` has no type: `import type` gives only its types; write `import * as Shop` to \
         read its values"
    );
    // Its types are what it is for.
    assert_eq!(errors(&said).len(), 1, "{said:#?}");
}

#[test]
fn the_name_a_script_is_read_through_is_none_the_file_has() {
    let mut project = Project::new(Runtime::new());
    project.add_script("shop.ts", "export const count: number = 3\n");
    project.add_ljos(
        "Main",
        "import { count } from \"./shop.ts\"\nItem {\n    \
         function read($import0: number): number { return count + $import0 }\n    \
         width: read(2)\n}\n",
    );
    let compiled = compiled(&project, "Main");
    assert!(
        errors(&compiled.diagnostics).is_empty(),
        "{:#?}",
        compiled.diagnostics
    );
    let js = &compiled.file.js.source;
    assert!(js.contains("$$import0.count"), "{js}");
    assert!(!js.contains("return $import0.count"), "{js}");
}

#[test]
fn a_script_written_two_ways_is_found_by_either() {
    let mut project = Project::new(Runtime::new());
    project.add_script("logic.ts", "export const total: number = 3\n");
    project.add_ljos(
        "Main",
        "import * as Logic from \"./logic.ts\"\nimport * as Same from \"./sub/../logic.ts\"\n\
         Item {\n    width: Logic.total + Same.total\n}\n",
    );
    let compiled = compiled(&project, "Main");
    assert!(
        errors(&compiled.diagnostics).is_empty(),
        "{:#?}",
        compiled.diagnostics
    );
    let paths: Vec<&str> = compiled
        .file
        .scripts
        .iter()
        .map(|s| s.path.as_str())
        .collect();
    assert_eq!(paths, ["./logic.ts", "./sub/../logic.ts"]);
    // One script: one key, one object at run time.
    assert!(compiled.file.scripts.iter().all(|s| s.key == "logic.ts"));
}

#[test]
fn a_script_written_two_ways_is_compiled_ahead_of_time_once() {
    let mut project = Project::new(Runtime::new());
    project.add_script(
        "logic.ts",
        "export const total: number = 3\nexport function twice(x: number): number { return x * 2 }\n",
    );
    project.add_ljos(
        "Main",
        "import * as Logic from \"./logic.ts\"\nimport * as Same from \"./sub/../logic.ts\"\n\
         Item {\n    width: Logic.total + Same.twice(Same.total)\n}\n",
    );
    let compiled = compiled(&project, "Main");
    let generated =
        ljos_compiler::aot::generate(&compiled.file, ljos_front::QtTypeOracle, "::ljos::aot");
    // Listed once a spelling, it is one script: its code is made once,
    // both spellings call that, and the file names it whole once.
    assert_eq!(generated.scripts, ["logic.ts"], "{}", generated.rust);
    assert!(generated.rust.contains("fn s0_c0("), "{}", generated.rust);
    assert!(!generated.rust.contains("fn s1_"), "{}", generated.rust);
    assert!(!generated.rust.contains("s1_"), "{}", generated.rust);
}

#[test]
fn code_made_for_an_engine_without_js_is_matched_to_the_file_without_its_scripts_text() {
    let mut project = Project::new(Runtime::new());
    project.add_script(
        "logic.ts",
        "export function twice(x: number): number { return x * 2 }\n",
    );
    project.add_ljos(
        "Main",
        "import * as Logic from \"./logic.ts\"\nItem {\n    width: Logic.twice(3)\n    \
         property string label: t`Hands`\n}\n",
    );
    let compiled = compiled(&project, "Main");
    assert!(!compiled.file.translations.is_empty());
    let whole =
        ljos_compiler::aot::generate(&compiled.file, ljos_front::QtTypeOracle, "::ljos::aot");
    let (generated, stripped) = ljos_compiler::aot::generate_stripped(
        &compiled.file,
        ljos_front::QtTypeOracle,
        "::ljos::aot",
    );
    assert!(stripped.scripts.iter().all(|s| s.source.is_empty()));
    assert!(stripped.translations.is_empty());
    // The module's text stays: the engine reads it when the file loads.
    assert_eq!(stripped.js, compiled.file.js);
    // The same code, only matched to the file that is shipped.
    assert_eq!(generated.scripts, whole.scripts);
    assert_eq!(generated.compiled(), whole.compiled());
    let key =
        |file: &ljos_ir::CompiledFile| format!("content: {:?},", ljos_ir::aot::content_key(file));
    assert!(
        generated.rust.contains(&key(&stripped)),
        "{}",
        generated.rust
    );
    assert!(whole.rust.contains(&key(&compiled.file)));
    assert_eq!(
        generated.rust.replace(&key(&stripped), ""),
        whole.rust.replace(&key(&compiled.file), "")
    );
}

/// Two builds that differ only in an imported script's body: stripped, the
/// files hold the same text, none, and still have two content keys, each
/// the one its own code names. Code from one build is not matched to the
/// other's file.
#[test]
fn stripped_files_of_two_script_bodies_have_two_content_keys() {
    let build = |body: &str| {
        let mut project = Project::new(Runtime::new());
        project.add_script("logic.ts", body);
        project.add_ljos(
            "Main",
            "import * as Logic from \"./logic.ts\"\nItem {\n    width: Logic.twice(3)\n}\n",
        );
        let compiled = compiled(&project, "Main");
        ljos_compiler::aot::generate_stripped(
            &compiled.file,
            ljos_front::QtTypeOracle,
            "::ljos::aot",
        )
    };
    let (twice_code, twice) = build("export function twice(x: number): number { return x * 2 }\n");
    let (thrice_code, thrice) =
        build("export function twice(x: number): number { return x * 3 }\n");
    assert_eq!(twice.scripts, thrice.scripts);
    assert_ne!(twice_code.rust, thrice_code.rust);
    let key =
        |file: &ljos_ir::CompiledFile| format!("content: {:?},", ljos_ir::aot::content_key(file));
    assert_ne!(key(&twice), key(&thrice));
    assert!(twice_code.rust.contains(&key(&twice)));
    assert!(!twice_code.rust.contains(&key(&thrice)));
    assert!(thrice_code.rust.contains(&key(&thrice)));
}

#[test]
fn a_method_compiled_code_does_not_run_is_refused_ahead_of_time() {
    // Compiled, `.replace()` would stop on every string it meets: counted
    // as compiled code, run dynamically each time. A string's `slice`
    // runs, and an object's own `replace` is its own.
    let mut project = Project::new(Runtime::new());
    project.add_ljos(
        "Main",
        "Item {\n    id: box\n    property var parts: \"a,b\".replace(\",\", \";\")\n    \
         property var picked: [1, 2, 3].slice(1).join(\"-\")\n    \
         property string tail: \"abc\".slice(1)\n    \
         property var mine: box.replace(\"a,b\")\n    \
         function replace(s) { return [s] }\n}\n",
    );
    let compiled = compiled(&project, "Main");
    let generated =
        ljos_compiler::aot::generate(&compiled.file, ljos_front::QtTypeOracle, "::ljos::aot");
    let refused: Vec<String> = generated
        .outcomes
        .iter()
        .filter_map(|o| match o {
            ljos_aot::Outcome::Refused(why) => Some(why.to_string()),
            ljos_aot::Outcome::Compiled => None,
        })
        .collect();
    assert_eq!(refused.len(), 1, "{refused:?}");
    assert!(refused[0].contains(".replace()"), "{refused:?}");
    assert_eq!(
        generated.compiled(),
        generated.outcomes.len() - 1,
        "{refused:?}"
    );
}

#[test]
fn every_loop_compiled_code_runs_takes_a_turn() {
    // A loop is where compiled code may run for as long as a script may:
    // each pass of each kind goes through `f.tick()`, `continue` or not.
    let mut project = Project::new(Runtime::new());
    project.add_ljos(
        "Main",
        "Item {\n    property var xs: [1, 2, 3]\n    \
         function total() {\n        let n = 0\n        \
         for (const x of xs) {\n            if (x > 1) continue\n            n = n + x\n        }\n        \
         let i = 0\n        while (i < 2) { i = i + 1 }\n        \
         return n + xs.map(x => x * 2).length\n    }\n}\n",
    );
    let compiled = compiled(&project, "Main");
    let generated =
        ljos_compiler::aot::generate(&compiled.file, ljos_front::QtTypeOracle, "::ljos::aot");
    assert_eq!(
        generated.compiled(),
        generated.outcomes.len(),
        "{:?}",
        generated.outcomes
    );
    let rust = &generated.rust;
    assert_eq!(rust.matches("f.tick()?").count(), 3, "{rust}");
}

#[test]
fn a_member_handed_to_a_script_function_is_checked_when_the_call_is_done() {
    // A member handed on may be a list a QML property declares, which goes
    // in as a copy: the frame notes it, and the call is the script's when
    // anything was written while it ran or the copy came back.
    let mut project = Project::new(Runtime::new());
    project.add_script(
        "logic.ts",
        "export function last(xs: readonly number[]): number { return xs[xs.length - 1] ?? 0 }\n",
    );
    project.add_ljos(
        "Main",
        "import * as Logic from \"./logic.ts\"\n\
         Item {\n    id: root\n    property list<real> xs: [1, 2]\n    \
         function top() { return Logic.last(root.xs) + Logic.last([3]) }\n}\n",
    );
    let compiled = compiled(&project, "Main");
    let generated =
        ljos_compiler::aot::generate(&compiled.file, ljos_front::QtTypeOracle, "::ljos::aot");
    let rust = &generated.rust;
    assert_eq!(
        generated.compiled(),
        generated.outcomes.len(),
        "{:?}",
        generated.outcomes
    );
    // The call with a member, and only that one, is marked and checked.
    assert_eq!(rust.matches("f.mark()").count(), 1, "{rust}");
    assert_eq!(rust.matches("f.handed_back(").count(), 1, "{rust}");
    assert!(rust.contains("f.hand(&"), "{rust}");
}

#[test]
fn a_declared_list_looked_into_while_code_runs_is_checked_where_the_script_reads_it_again() {
    // A loop's body, an index's key and a method's arguments or callback
    // run while the code holds the copy of a declared list: before each
    // pass and once they are done, the frame looks whether anything was
    // made since. A `.length` read at once is no such look.
    let mut project = Project::new(Runtime::new());
    project.add_ljos(
        "Main",
        "Item {\n    id: root\n    property list<real> xs: [1, 2]\n    property int count: 0\n    \
         function walk() { for (const x of root.xs) { root.count = x } }\n    \
         function at() { return root.xs[root.count] + root.xs.length }\n    \
         function twice() { return root.xs.map(x => x * 2) }\n}\n",
    );
    let compiled = compiled(&project, "Main");
    let generated =
        ljos_compiler::aot::generate(&compiled.file, ljos_front::QtTypeOracle, "::ljos::aot");
    assert_eq!(
        generated.compiled(),
        generated.outcomes.len(),
        "{:?}",
        generated.outcomes
    );
    let rust = &generated.rust;
    assert_eq!(rust.matches("f.look(&").count(), 3, "{rust}");
    // A pass's and the end's for the loop and the callback, the index's.
    assert_eq!(rust.matches("f.still(").count(), 5, "{rust}");
}

#[test]
fn an_array_its_own_key_pushes_to_is_left_to_the_script() {
    // `a[a.push(2) - 1]` reads the element from the array as the key left
    // it: the code's copy, taken before the key ran, would miss it.
    let mut project = Project::new(Runtime::new());
    project.add_ljos(
        "Main",
        "Item {\n    function grown() { const a = [1]; return a[a.push(2) - 1] }\n    \
         function kept() { const a = [1]; a.push(2); return a[a.length - 1] }\n}\n",
    );
    let compiled = compiled(&project, "Main");
    let generated =
        ljos_compiler::aot::generate(&compiled.file, ljos_front::QtTypeOracle, "::ljos::aot");
    let refused: Vec<String> = generated
        .outcomes
        .iter()
        .filter_map(|o| match o {
            ljos_aot::Outcome::Refused(why) => Some(why.to_string()),
            ljos_aot::Outcome::Compiled => None,
        })
        .collect();
    // `grown`'s array is no longer the code's own to grow, so its literal
    // is refused; `kept` pushes before it reads, and compiles.
    assert_eq!(refused, ["array"], "{refused:?}");
}

#[test]
fn a_script_writes_the_root_context_as_context_d_ts_declares_it() {
    // As a module's declarations are (DIALECT.md): a `const` or a
    // `function` is not rebound, and a `let` or a `var` takes only its
    // type. Reading any of them, or calling the function, is as before.
    let mut project = Project::new(Runtime::new());
    project.add_declarations(
        "context.d.ts",
        "declare const externalScale: number;\ndeclare let zoom: number;\n\
         declare var pan: number;\ndeclare function recenter(): void;\n",
    );
    project.add_ljos(
        "Main",
        "Item {\n    property real level: externalScale * zoom + pan\n    function apply() {\n        \
         externalScale = 2\n        zoom = \"bad\"\n        zoom = 3\n        pan = \"far\"\n        \
         pan = 4\n        recenter = 5\n        recenter()\n    }\n}\n",
    );
    let said = diagnostics(&project, "Main");
    let found: Vec<(Code, u32)> = errors(&said)
        .iter()
        .map(|d| (d.code, d.span.line))
        .collect();
    assert_eq!(
        found,
        [
            (Code::TsReadonly, 4),
            (Code::TsAssignType, 5),
            (Code::TsAssignType, 7),
            (Code::TsReadonly, 9),
        ],
        "{said:#?}"
    );
}

#[test]
fn a_type_of_the_root_context_s_name_leaves_its_value_a_constant() {
    // A type and a value of one name are of two namespaces, as in any
    // `.d.ts`: the type declared first does not make the `const` one a
    // script may assign.
    let mut project = Project::new(Runtime::new());
    project.add_declarations(
        "context.d.ts",
        "type externalScale = number;\ndeclare const externalScale: externalScale;\n",
    );
    project.add_ljos(
        "Main",
        "Item {\n    function apply() {\n        externalScale = 2\n    }\n}\n",
    );
    let said = diagnostics(&project, "Main");
    let found: Vec<(Code, u32)> = said.iter().map(|d| (d.code, d.span.line)).collect();
    assert_eq!(found, [(Code::TsReadonly, 3)], "{said:#?}");
}

#[test]
fn a_destructuring_write_of_the_root_context_is_held_to_its_declaration() {
    // The names a destructuring assignment writes are in sight as the ones
    // an assignment writes: a constant of the context is refused, and a
    // `let` is no name out of scope.
    let mut project = Project::new(Runtime::new());
    project.add_declarations(
        "context.d.ts",
        "declare const externalScale: number;\ndeclare let zoom: number;\n",
    );
    project.add_ljos(
        "Main",
        "Item {\n    function apply() {\n        ({ externalScale } = { externalScale: 2 });\n        \
         [zoom] = [3];\n    }\n}\n",
    );
    let said = diagnostics(&project, "Main");
    let found: Vec<(Code, u32)> = said.iter().map(|d| (d.code, d.span.line)).collect();
    assert_eq!(found, [(Code::TsReadonly, 3)], "{said:#?}");
}

fn refusals(generated: &ljos_aot::Generated) -> Vec<String> {
    generated
        .outcomes
        .iter()
        .filter_map(|o| match o {
            ljos_aot::Outcome::Refused(why) => Some(why.to_string()),
            ljos_aot::Outcome::Compiled => None,
        })
        .collect()
}

#[test]
fn a_name_exported_as_another_is_refused_ahead_of_time() {
    // `export { a as b }` is a getter `b` returning `a`: compiled as `b`,
    // it would read the other constant.
    let mut project = Project::new(Runtime::new());
    project.add_script(
        "logic.ts",
        "const a: number = 1\nconst b: number = 2\nexport { a as b }\nexport const c: number = b\n",
    );
    project.add_ljos(
        "Main",
        "import * as Logic from \"./logic.ts\"\nItem {\n    width: Logic.b\n}\n",
    );
    let compiled = compiled(&project, "Main");
    let generated =
        ljos_compiler::aot::generate(&compiled.file, ljos_front::QtTypeOracle, "::ljos::aot");
    assert!(generated.scripts.is_empty(), "{}", generated.rust);
    assert_eq!(generated.compiled(), 0, "{:?}", refusals(&generated));
}

#[test]
fn a_name_that_hides_undefined_nan_or_infinity_is_refused_ahead_of_time() {
    // Read where it is declared, each of the three is the value it names
    // to the code: a parameter of that name would never be read.
    let mut project = Project::new(Runtime::new());
    project.add_ljos(
        "Main",
        "Item {\n    function pick(NaN) { return NaN }\n    \
         function off() { let Infinity = 1; return Infinity }\n    \
         function plain(x) { return x }\n}\n",
    );
    let compiled = compiled(&project, "Main");
    let generated =
        ljos_compiler::aot::generate(&compiled.file, ljos_front::QtTypeOracle, "::ljos::aot");
    let refused = refusals(&generated);
    assert_eq!(refused.len(), 2, "{refused:?}");
    assert!(
        refused.iter().any(|r| r.contains("`NaN` declared")),
        "{refused:?}"
    );
    assert!(
        refused.iter().any(|r| r.contains("`Infinity` declared")),
        "{refused:?}"
    );
    assert_eq!(generated.compiled(), 1, "{refused:?}");
}

#[test]
fn an_array_a_script_holds_is_read_by_the_script_where_javascript_runs() {
    // Made again where compiled code reads it, an array is the script's
    // own only where no JavaScript can have changed that one.
    let mut project = Project::new(Runtime::new());
    project.add_script(
        "logic.ts",
        "export const names: string[] = [\"a\", \"b\"]\nexport const two: number = 2\n",
    );
    project.add_ljos(
        "Main",
        "import * as Logic from \"./logic.ts\"\nItem {\n    width: Logic.names.length * Logic.two\n}\n",
    );
    let compiled = compiled(&project, "Main");
    let generated =
        ljos_compiler::aot::generate(&compiled.file, ljos_front::QtTypeOracle, "::ljos::aot");
    assert_eq!(generated.scripts, ["logic.ts"], "{}", generated.rust);
    let body = |name: &str| {
        let rust = &generated.rust;
        let at = rust
            .find(name)
            .unwrap_or_else(|| panic!("{name} compiled: {rust}"));
        let end = rust[at..].find("\n}\n").map_or(rust.len(), |n| at + n);
        &rust[at..end]
    };
    assert!(
        body("fn s0_c0(").contains("f.shared()?"),
        "{}",
        generated.rust
    );
    assert!(
        !body("fn s0_c1(").contains("f.shared()?"),
        "{}",
        generated.rust
    );
}

/// The scripts of `Main`, which imports `script` as `Logic`, that have Rust
/// in a program with the JavaScript engine and in one without, and what the
/// second refused of the file's own code. `body` is what `Main`'s root
/// holds, and the import is Qt's, which a script with no `export` needs.
fn written_for(script: (&str, &str), body: &str) -> (Vec<String>, Vec<String>, Vec<String>) {
    let mut project = Project::new(Runtime::new());
    project.add_script(script.0, script.1);
    let imported = format!(
        "import QtQuick\nimport \"{}\" as Logic\nItem {{\n{body}\n}}\n",
        script.0
    );
    project.add("Main", &imported);
    let compiled = compiled(&project, "Main");
    let oracle = &ljos_front::QtTypeOracle;
    let beside = ljos_compiler::aot::generate(&compiled.file, oracle, "::ljos::aot");
    let alone = ljos_compiler::aot::generate_alone(&compiled.file, oracle, "::ljos::aot", &[]);
    let refused = refusals(&alone);
    (beside.scripts, alone.scripts, refused)
}

#[test]
fn a_script_with_no_export_is_rust_where_no_javascript_runs() {
    // Whoever imports it may write `base`: beside the engine such a write
    // reaches the engine's copy, which the Rust would not read.
    let script = "var base = 3\nlet more = 1\nfunction twice(x) { return x * 2 + base + more }\n";
    let (beside, alone, refused) = written_for(
        ("logic.js", script),
        "    width: Logic.twice(5) + Logic.base",
    );
    assert!(beside.is_empty(), "{beside:?}");
    assert_eq!(alone, ["logic.js"]);
    assert!(refused.is_empty(), "{refused:?}");
}

#[test]
fn a_variable_a_module_never_writes_is_a_constant_where_no_javascript_runs() {
    let script = "let base = 3\nexport function more(x) { return x + base }\n";
    let (beside, alone, refused) = written_for(("logic.js", script), "    width: Logic.more(5)");
    assert!(beside.is_empty(), "{beside:?}");
    assert_eq!(alone, ["logic.js"]);
    assert!(refused.is_empty(), "{refused:?}");
}

#[test]
fn a_script_whose_names_change_has_no_rust() {
    // As constants, these would lose a write or read a value that
    // JavaScript does not.
    for script in [
        // A variable its own code writes, by each way to write one.
        "var n = 0\nfunction next() { n += 1; return n }\n",
        "var n = 0\nfunction next() { return n++ }\n",
        "export let n = 0\nexport function next() { n = 1; return n }\n",
        // No value to have, or not yet the one it is given.
        "var n\nfunction next() { return n }\n",
        "var a = n\nvar n = 1\nfunction next() { return a }\n",
        // The last of a name is the one that is there.
        "var n = 1\nvar n = 2\nfunction next() { return n }\n",
        "function next() { return 1 }\nfunction next() { return 2 }\n",
        // A member of a record, itself or by another name.
        "var state = { n: 0 }\nfunction next() { state.n++; return state.n }\n",
        "export const state = { n: 0 }\nexport function next() { state.n = 1; return state.n }\n",
        "var state = { n: 0 }\nfunction next() { const s = state; s.n = 1; return state.n }\n",
        "var all = [{ n: 0 }]\nfunction next() { for (const s of all) s.n = 1; return 1 }\n",
        "var all = [{ n: 0 }]\nfunction next() { all.forEach(s => { s.n = 1 }); return 1 }\n",
        // A function of the script's, and not the compiler's of that name.
        "var state = { n: 0 }\nfunction __ljos_single() { return state }\n\
         function next() { __ljos_single().n = 1; return state.n }\n",
        "var state = { n: 0 }\nfunction __ljos_vt(a, b, c) { return state }\n\
         function next() { __ljos_vt(1, 2, 3).n = 1; return state.n }\n",
    ] {
        let (_, alone, _) = written_for(("logic.js", script), "    width: Logic.next()");
        assert!(alone.is_empty(), "{script}");
    }
}

#[test]
fn a_write_to_what_a_script_holds_is_refused_where_no_javascript_runs() {
    let script = "var n = 1\nvar state = { n: 1 }\n";
    for write in ["Logic.n = 2", "Logic.n++", "Logic.state.n = 2"] {
        let (_, alone, refused) = written_for(
            ("logic.js", script),
            &format!("    function change() {{ {write} }}"),
        );
        // The script has Rust, and what writes to it is what keeps the
        // engine.
        assert_eq!(alone, ["logic.js"], "{write}");
        assert_eq!(refused.len(), 1, "{write}: {refused:?}");
    }
}

#[test]
fn a_write_to_a_member_is_compiled_for_an_object_and_not_for_a_record_made_here() {
    let refused = |body: &str| {
        let mut project = Project::new(Runtime::new());
        project.add("Main", format!("import QtQuick\nItem {{\n{body}\n}}\n"));
        let compiled = compiled(&project, "Main");
        let oracle = &ljos_front::QtTypeOracle;
        refusals(&ljos_compiler::aot::generate(
            &compiled.file,
            oracle,
            "::ljos::aot",
        ))
    };
    // The code has a copy of what it made, which the write would not reach.
    let record = refused("    function f() { const t = { a: 0 }; t.a = 1; return t.a }");
    // Why is not asserted: where the typed form refuses the function too, its
    // reason (the object literal) is the one given.
    assert_eq!(record.len(), 1, "{record:?}");
    let object = refused("    function f(it) { it.width = 1 }");
    assert!(object.is_empty(), "{object:?}");
    // From where it is given something else, the name is that.
    let changed = refused("    function f(it) { let t = { a: 0 }; t = it; t.width = 1 }");
    assert!(changed.is_empty(), "{changed:?}");
    // What it holds where the member is written, on every way there.
    for body in [
        "let t = it; t = { width: 0 }; t.width = 1",
        "let t = it; t = []; t.width = 1",
        "let t = it; if (c) t = { width: 0 }; t.width = 1",
        "let t = { width: 0 }; if (c) t = it; t.width = 1",
        "let t = it; c && (t = { width: 0 }); t.width = 1",
        "const t = c ? it : { width: 0 }; t.width = 1",
        "let t = it; while (c) { t.width = 1; t = { width: 0 } }",
        "let t = it; for (const n of [1, 2]) { t.width = n; t = { width: 0 } }",
        // The record comes to the name by way of others.
        "let t = it; while (c) { t.width = 1; let u = { width: 0 }; t = u }",
        "let t = it; while (c) { t.width = 1; let u; u = { width: 0 }; const v = u; t = v }",
        "let t = it; let u = it; while (c) { t.width = 1; t = u; u = { width: 0 } }",
        "let t = it; [1, 2].forEach(n => { t.width = n; const u = { width: 0 }; t = u })",
        "let t = it; while (c) { t.width = 1; ((u) => { t = u })({ width: 0 }) }",
        "const t = (c, { width: 0 }); t.width = 1",
        // Its value gives a name what it then reads from it.
        "let t = it; const s = (t = { width: 0 }).none ?? t; s.width = 1",
        "((a, b) => { b.width = 1 })(it, { width: 0 })",
    ] {
        let made = refused(&format!("    function f(it, c) {{ {body} }}"));
        assert_eq!(made.len(), 1, "{body}: {made:?}");
    }
    for body in [
        "let t = { width: 0 }; t = c ? it : c; t.width = 1",
        "let t = it; if (c) t = c; t.width = 1",
        "let t = it; while (c) { t.width = 1; t = c }",
        "let t = it; while (c) { t.width = 1; const u = c; t = u }",
        // Another one each time.
        "for (let t of [it, c]) { t.width = 1; t = { width: 0 } }",
        "[it, c].forEach(t => { t.width = 1; t = { width: 0 } })",
        "while (c) { let t = { width: 0 }; t = it; t.width = 1 }",
        // The name has the record only after the write, or the call's
        // argument was read before it.
        "let t = it; t = { old: (t.width = 1) }",
        "let t = it; ((a, b) => { a.width = 1 })(t, t = { width: 0 })",
    ] {
        let objects = refused(&format!("    function f(it, c) {{ {body} }}"));
        assert!(objects.is_empty(), "{body}: {objects:?}");
    }
    // An array made here holds objects.
    let listed = refused("    function f(a, b) { for (const it of [a, b]) it.width = 1 }");
    assert!(listed.is_empty(), "{listed:?}");
}

#[test]
fn where_no_javascript_runs_only_what_is_known_to_be_an_object_has_its_members_written() {
    let refused = |body: &str| {
        let mut project = Project::new(Runtime::new());
        project.add(
            "Main",
            format!(
                "import QtQuick\nItem {{\n    id: root\n    property var rec: ({{ a: 1 }})\n    \
                 property rect spot\n    property Item held\n    \
                 signal picked(Item it, var other)\n    Rectangle {{ id: area }}\n    \
                 {body}\n}}\n"
            ),
        );
        let compiled = compiled(&project, "Main");
        let oracle = &ljos_front::QtTypeOracle;
        let alone = ljos_compiler::aot::generate_alone(&compiled.file, oracle, "::ljos::aot", &[]);
        let writes = ljos_compiler::aot::value_writes(&compiled.file);
        let kept = writes.iter().flatten().count();
        let refusals = refusals(&alone);
        let of_writes = refusals
            .iter()
            .filter(|why| why.contains("write to a member of a value"))
            .count();
        assert_eq!(kept, of_writes, "{body}: {refusals:?}");
        kept
    };
    // A record and a `rect` are copies, and the write goes back to where
    // they were read from. What a `var` or a parameter holds may be either.
    for body in [
        "function f() { rec.a = 2 }",
        "function f() { rec.a++ }",
        "function f() { spot.x = 1 }",
        "function f() { [rec.a] = [1] }",
        "function f() { ({ a: rec.a } = { a: 1 }) }",
        "function f() { rec[0] = 1 }",
        "function f(it) { it.width = 1 }",
        "function f(it: rect) { it.width = 1 }",
        "function f() { const it = rec; it.a = 1 }",
        "function f() { const it = area.border; it.width = 1 }",
        "onPicked: (it, other) => { other.width = 1 }",
        "ListView { delegate: Item { onWidthChanged: rec.a = 1 } }",
        "ListView { delegate: Item { onWidthChanged: { const it = root; it.width = 1 } } }",
        // It is one of the two, and which only the running program knows.
        "function f(it: Item | rect) { it.width = 1 }",
        // The function's own type, whatever the file has by that name.
        "function f<Item extends { width: number }>(it: Item) { it.width = 1 }",
        "function f<Item>(it: Item | null) { it.width = 1 }",
        "function f<Item>(it: Item) { const g = (own: Item) => { own.width = 1 }; g(it) }",
        // One such write is enough.
        "function f() { area.width = 1; rec.a = 2 }",
    ] {
        assert_eq!(refused(body), 1, "{body}");
    }
    for body in [
        "function f() { width = 1 }",
        "function f() { area.width = 1; area.border.width = 2 }",
        "function f() { held.width = 1; held.anchors.fill = area }",
        "function f(it: Item) { it.width = 1 }",
        "function f(it: Item | null) { it.width = 1 }",
        "function f<T>(it: Item, other: T) { it.width = 1 }",
        "function f() { const it: Item = rec; it.width = 1 }",
        "function f() { const it = held; it.width = 1 }",
        // A role of the model's could have the name of the id.
        "ListView { delegate: Item { onWidthChanged: root.width = 1 } }",
        "ListView { delegate: Item { onWidthChanged: area.border.width = 1 } }",
        "onPicked: (it, other) => { it.width = 1 }",
        // It reads a record, and writes none.
        "function f() { width = rec.a }",
    ] {
        assert_eq!(refused(body), 0, "{body}");
    }
}

#[test]
fn a_script_that_writes_a_member_of_its_parameter_has_rust_only_beside_the_engine() {
    let body = "function bump(s) { s.n++; return s.n }\n";
    let module = format!("export {body}");
    for script in [body, module.as_str()] {
        let (_, alone, _) = written_for(("logic.js", script), "    width: Logic.bump(area)");
        assert!(alone.is_empty(), "{script}: {alone:?}");
    }
    let (beside, _, _) = written_for(("logic.js", &module), "    width: Logic.bump(area)");
    assert_eq!(beside, ["logic.js"]);
    // Not even there where what it writes to is the script's own constant.
    let own = "export const state = { n: 0 }\n\
               export function bump(s) { let t = s; t = state; t.n = 1; return 1 }\n";
    let (beside, alone, _) = written_for(("logic.js", own), "    width: Logic.bump(area)");
    assert!(
        beside.is_empty() && alone.is_empty(),
        "{beside:?} {alone:?}"
    );
}

#[test]
fn a_function_in_a_scripts_value_may_read_a_name_that_has_its_value_later() {
    let script = |source: &str| {
        let mut project = Project::new(Runtime::new());
        project.add_script("logic.js", source);
        project.add(
            "Main",
            "import QtQuick\nimport \"logic.js\" as Logic\nItem { width: Logic.twice(5) }\n",
        );
        let compiled = compiled(&project, "Main");
        let engine = ljos_compiler::aot::Engine::Without;
        ljos_compiler::aot::script(&compiled.file.scripts[0], engine).map(|_| ())
    };
    let twice = "function twice(x) { return x * 2 }\n";
    for value in [
        "var f = function g(n) { return n ? f(n - 1) : 0 }",
        "var f = (n) => n ? f(n - 1) : 0",
        "var f = () => later\nvar later = 1",
    ] {
        let lowered = script(&format!("{value}\n{twice}"));
        assert!(lowered.is_ok(), "{value}: {lowered:?}");
    }
    let early = script(&format!("var f = [later]\nvar later = 1\n{twice}"));
    let why = early.expect_err("read before its value").to_string();
    assert!(why.contains("`later` read before its value"), "{why}");
}
