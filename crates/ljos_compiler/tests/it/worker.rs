//! `Worker` (Ljos.Core, docs/DIALECT.md §4.28): the checker reads the
//! module a Worker names, types what the file sends and hears from it,
//! keeps the module to what runs on a thread of its own, and the compiler
//! ships the module erased with the file.

use crate::oracle;

use ljos_compiler::{Code, Project, Severity, compile_file};
use oracle::Runtime;

const SORT: &str = "\
export type Request = { readonly items: readonly number[] }
export type Reply = { readonly sorted: readonly number[]; readonly handled: number }
let handled = 0
export function onMessage(message: Request): Reply {
  handled += 1
  return { sorted: [...message.items].sort((a, b) => a - b), handled }
}
";

/// The project of `main` and the modules beside it.
fn project(main: &str, modules: &[(&str, &str)]) -> Project<Runtime> {
    let mut project = Project::new(Runtime::new());
    project.add_ljos("Main", main);
    for (path, text) in modules {
        project.add_script(path, *text);
    }
    project
}

/// Every error found in `main` and the modules it reaches: the module's
/// key (none for the file's own), the code and the message.
fn errors(main: &str, modules: &[(&str, &str)]) -> Vec<(Option<String>, Code, String)> {
    let project = project(main, modules);
    match compile_file(&project, "Main") {
        Ok(compiled) => compiled
            .all_diagnostics()
            .filter(|(_, d)| d.severity == Severity::Error)
            .map(|(module, d)| (module.map(str::to_owned), d.code, d.message.clone()))
            .collect(),
        Err(diagnostics) => diagnostics
            .into_iter()
            .filter(|d| d.severity == Severity::Error)
            .map(|d| (None, d.code, d.message))
            .collect(),
    }
}

fn codes(found: &[(Option<String>, Code, String)]) -> Vec<Code> {
    found.iter().map(|(_, code, _)| *code).collect()
}

#[test]
fn a_worker_whose_messages_fit_its_module_is_clean() {
    let main = "import Ljos.Core\nimport Ljos.Ui\nItem {\n    property string shown: \"\"\n    Worker {\n        id: sorter\n        module: \"./sort.lts\"\n        onMessage: (reply) => shown = `${reply.sorted.join(\",\")} #${reply.handled}`\n    }\n    function sort(items: number[]) { sorter.postMessage({ items }) }\n}\n";
    assert_eq!(errors(main, &[("sort.lts", SORT)]), []);
}

#[test]
fn the_module_is_shipped_erased_with_the_file() {
    let main = "import Ljos.Core\nWorker { module: \"./sort.lts\" }\n";
    let project = project(main, &[("sort.lts", SORT)]);
    let compiled = compile_file(&project, "Main").expect("compiles");
    let shipped = compiled
        .file
        .scripts
        .iter()
        .find(|s| s.path == "./sort.lts")
        .unwrap_or_else(|| panic!("the module is shipped: {:?}", compiled.file.scripts));
    assert_eq!(shipped.key, "sort.lts");
    // Erased: the runtime has no TypeScript parser.
    assert!(!shipped.source.contains("readonly"), "{}", shipped.source);
    assert!(!shipped.source.contains(": Request"), "{}", shipped.source);
}

#[test]
fn a_module_a_worker_module_imports_is_shipped_with_it() {
    let main = "import Ljos.Core\nWorker { module: \"./squares.lts\" }\n";
    let maths = "export function square(n: number): number { return n * n }\n";
    let squares = "import { square } from \"./maths.lts\"\nexport function onMessage(n: number): number { return square(n) }\n";
    let project = project(main, &[("maths.lts", maths), ("squares.lts", squares)]);
    let compiled = compile_file(&project, "Main").expect("compiles");
    let keys: Vec<&str> = compiled
        .file
        .scripts
        .iter()
        .map(|s| s.key.as_str())
        .collect();
    assert!(keys.contains(&"squares.lts"), "{keys:?}");
    assert!(keys.contains(&"maths.lts"), "{keys:?}");
}

#[test]
fn what_the_file_sends_is_checked_against_on_message_s_parameter() {
    let main = "import Ljos.Core\nimport Ljos.Ui\nItem {\n    Worker { id: sorter; module: \"./sort.lts\" }\n    function sort() { sorter.postMessage({ items: [\"b\", \"a\"] }) }\n}\n";
    let found = errors(main, &[("sort.lts", SORT)]);
    // Each element that does not fit is said, as tsc says each.
    assert_eq!(
        codes(&found),
        [Code::TsAssignType, Code::TsAssignType],
        "{found:?}"
    );
    assert!(found[0].2.contains("message.items[0]"), "{found:?}");
    assert!(found[1].2.contains("message.items[1]"), "{found:?}");
}

#[test]
fn what_the_file_hears_is_typed_from_what_the_module_returns() {
    let main = "import Ljos.Core\nimport Ljos.Ui\nItem {\n    property string shown: \"\"\n    Worker { module: \"./sort.lts\"; onMessage: (reply) => shown = reply.total }\n}\n";
    let found = errors(main, &[("sort.lts", SORT)]);
    assert_eq!(codes(&found), [Code::TsNoAny], "{found:?}");
    assert!(found[0].2.contains("`total`"), "{found:?}");
}

#[test]
fn what_the_module_posts_is_heard_beside_what_it_returns() {
    // `of` is only posted, never returned: the handler reads it.
    let count = "export type Progress = { readonly done: number; readonly of: number }\nexport function onMessage(of: number): void {\n  for (let done = 1; done <= of; done += 1) {\n    const progress: Progress = { done, of }\n    postMessage(progress)\n  }\n}\n";
    let main = "import Ljos.Core\nimport Ljos.Ui\nItem {\n    property string seen: \"\"\n    Worker { module: \"./count.lts\"; onMessage: (p) => seen += `${p.done}/${p.of} ` }\n}\n";
    assert_eq!(errors(main, &[("count.lts", count)]), []);
}

#[test]
fn a_message_holding_a_function_is_a_worker_message_error_in_the_module() {
    let callback = "export type Request = { readonly then: () => void }\nexport function onMessage(message: Request): void { message.then() }\n";
    let main = "import Ljos.Core\nWorker { module: \"./callback.lts\" }\n";
    let found = errors(main, &[("callback.lts", callback)]);
    assert_eq!(codes(&found), [Code::WorkerMessage], "{found:?}");
    assert_eq!(found[0].0.as_deref(), Some("callback.lts"), "{found:?}");
    assert!(
        found[0].2.contains("`Request.then` is a function"),
        "{found:?}"
    );
}

#[test]
fn a_returned_promise_is_settled_and_not_a_worker_message_error() {
    let slow = "export async function onMessage(n: number): Promise<number> { return n * 2 }\n";
    let main = "import Ljos.Core\nWorker { module: \"./slow.lts\" }\n";
    assert_eq!(errors(main, &[("slow.lts", slow)]), []);
}

#[test]
fn a_module_that_is_not_written_in_place_is_a_worker_module_error() {
    let main = "import Ljos.Core\nimport Ljos.Ui\nItem {\n    id: root\n    property string which: \"./sort.lts\"\n    Worker { module: root.which }\n}\n";
    let found = errors(main, &[("sort.lts", SORT)]);
    assert_eq!(codes(&found), [Code::WorkerModule], "{found:?}");
    assert!(found[0].2.contains("written in place"), "{found:?}");
}

#[test]
fn a_module_that_is_not_a_relative_typescript_path_is_a_worker_module_error() {
    for module in ["sort.lts", "./sort.js", "/abs/sort.lts"] {
        let main = format!("import Ljos.Core\nWorker {{ module: \"{module}\" }}\n");
        let found = errors(&main, &[("sort.lts", SORT)]);
        assert_eq!(codes(&found), [Code::WorkerModule], "{module}: {found:?}");
    }
}

#[test]
fn a_missing_module_is_a_worker_module_error() {
    let main = "import Ljos.Core\nWorker { module: \"./gone.lts\" }\n";
    let found = errors(main, &[]);
    assert_eq!(codes(&found), [Code::WorkerModule], "{found:?}");
    assert!(
        found[0].2.contains("no module at \"./gone.lts\""),
        "{found:?}"
    );
}

#[test]
fn a_module_without_on_message_is_a_worker_module_error() {
    let main = "import Ljos.Core\nWorker { module: \"./empty.lts\" }\n";
    let found = errors(main, &[("empty.lts", "export const nothing: number = 0\n")]);
    assert_eq!(codes(&found), [Code::WorkerModule], "{found:?}");
    assert!(found[0].2.contains("exports no `onMessage"), "{found:?}");
}

#[test]
fn qt_in_a_worker_module_is_a_worker_scope_error() {
    let reach = "export function onMessage(n: number): number {\n  return Qt.point(n, n).x\n}\n";
    let main = "import Ljos.Core\nWorker { module: \"./reach.lts\" }\n";
    let found = errors(main, &[("reach.lts", reach)]);
    assert!(
        found
            .iter()
            .any(|(module, code, _)| *code == Code::WorkerScope
                && module.as_deref() == Some("reach.lts")),
        "{found:?}"
    );
}

#[test]
fn qt_in_a_module_a_worker_module_imports_is_a_worker_scope_error() {
    let helper = "export function x(n: number): number { return Qt.point(n, n).x }\n";
    let entry = "import { x } from \"./helper.lts\"\nexport function onMessage(n: number): number { return x(n) }\n";
    let main = "import Ljos.Core\nWorker { module: \"./entry.lts\" }\n";
    let found = errors(main, &[("helper.lts", helper), ("entry.lts", entry)]);
    assert!(
        found
            .iter()
            .any(|(module, code, _)| *code == Code::WorkerScope
                && module.as_deref() == Some("helper.lts")),
        "{found:?}"
    );
}

#[test]
fn post_message_in_a_worker_module_takes_what_copies() {
    let posts = "export function onMessage(n: number): void {\n  postMessage(() => n)\n}\n";
    let main = "import Ljos.Core\nWorker { module: \"./posts.lts\" }\n";
    let found = errors(main, &[("posts.lts", posts)]);
    assert!(
        found
            .iter()
            .any(|(module, code, _)| *code == Code::WorkerMessage
                && module.as_deref() == Some("posts.lts")),
        "{found:?}"
    );
}

#[test]
fn a_map_or_bytes_in_a_message_are_worker_message_errors() {
    // A message is copied as Qt copies one: a Map comes out `{}`, an
    // ArrayBuffer `{}` and a Uint8Array an object of its indexes.
    for (written, what) in [
        ("Map<string, number>", "a Map"),
        ("ArrayBuffer", "an ArrayBuffer"),
        ("Uint8Array", "a Uint8Array"),
    ] {
        let module = format!(
            "export type Request = {{ readonly data: {written} }}\nexport function onMessage(message: Request): void {{}}\n"
        );
        let main = "import Ljos.Core\nWorker { module: \"./data.lts\" }\n";
        let found = errors(main, &[("data.lts", &module)]);
        assert_eq!(codes(&found), [Code::WorkerMessage], "{written}: {found:?}");
        assert!(
            found[0].2.contains(&format!("`Request.data` is {what}")),
            "{written}: {found:?}"
        );
    }
}

#[test]
fn on_message_exported_as_a_const_arrow_is_checked() {
    let callback = "export type Request = { readonly then: () => void }\nexport const onMessage = (message: Request): void => { message.then() }\n";
    let main = "import Ljos.Core\nWorker { module: \"./callback.lts\" }\n";
    let found = errors(main, &[("callback.lts", callback)]);
    assert_eq!(codes(&found), [Code::WorkerMessage], "{found:?}");
    assert!(
        found[0].2.contains("`Request.then` is a function"),
        "{found:?}"
    );
}

#[test]
fn on_message_exported_by_name_is_checked() {
    let callback = "export type Reply = { readonly then: () => void }\nfunction onMessage(n: number): Reply { return { then: () => {} } }\nexport { onMessage }\n";
    let main = "import Ljos.Core\nWorker { module: \"./callback.lts\" }\n";
    let found = errors(main, &[("callback.lts", callback)]);
    assert_eq!(codes(&found), [Code::WorkerMessage], "{found:?}");
    assert!(
        found[0].2.contains("`Reply.then` is a function"),
        "{found:?}"
    );
}

#[test]
fn on_message_exported_from_another_module_is_checked() {
    let handler = "export type Reply = { readonly then: () => void }\nexport function onMessage(n: number): Reply { return { then: () => {} } }\n";
    let entry = "export { onMessage } from \"./handler.lts\"\n";
    let main = "import Ljos.Core\nWorker { module: \"./entry.lts\" }\n";
    let found = errors(main, &[("handler.lts", handler), ("entry.lts", entry)]);
    assert!(
        found
            .iter()
            .any(|(module, code, message)| *code == Code::WorkerMessage
                && module.as_deref() == Some("entry.lts")
                && message.contains(".then` is a function")),
        "{found:?}"
    );
}

#[test]
fn fetch_in_a_worker_module_is_a_worker_scope_error() {
    // The worker's thread has no `fetch` nor the classes beside it.
    for (body, name) in [
        ("await fetch(url)", "fetch"),
        ("new Headers()", "Headers"),
        ("new AbortController()", "AbortController"),
    ] {
        let module = format!(
            "export async function onMessage(url: string): Promise<void> {{\n  {body}\n}}\n"
        );
        let main = "import Ljos.Core\nWorker { module: \"./web.lts\" }\n";
        let found = errors(main, &[("web.lts", &module)]);
        assert!(
            found
                .iter()
                .any(|(module, code, message)| *code == Code::WorkerScope
                    && module.as_deref() == Some("web.lts")
                    && message.contains(&format!("`{name}`"))),
            "{name}: {found:?}"
        );
    }
}

#[test]
fn a_core_import_in_a_worker_module_is_a_worker_scope_error() {
    // `@ljos/core` is the file's thread's: the worker's has none of it.
    let module = "import { t } from \"@ljos/core\"\nexport function onMessage(n: number): string { return t`got ${n}` }\n";
    let main = "import Ljos.Core\nWorker { module: \"./says.lts\" }\n";
    let found = errors(main, &[("says.lts", module)]);
    assert!(
        found
            .iter()
            .any(|(module, code, message)| *code == Code::WorkerScope
                && module.as_deref() == Some("says.lts")
                && message.contains("@ljos/core")),
        "{found:?}"
    );
}

#[test]
fn a_type_import_from_core_in_a_worker_module_is_clean() {
    let module = "import type { Point } from \"@ljos/core\"\nexport function onMessage(n: number): number { return n }\n";
    let main = "import Ljos.Core\nWorker { module: \"./types.lts\" }\n";
    let found = errors(main, &[("types.lts", module)]);
    assert!(
        !found.iter().any(|(_, code, _)| *code == Code::WorkerScope),
        "{found:?}"
    );
}

#[test]
fn a_module_bound_on_a_component_built_on_worker_says_where_it_goes() {
    // The module is read and shipped where it is bound on an object
    // written `Worker`; on a component built on one it is neither.
    let mut project = project(
        "import Ljos.Core\nSorter { module: \"./sort.lts\" }\n",
        &[("sort.lts", SORT)],
    );
    project.add_ljos("Sorter", "import Ljos.Core\nWorker {}\n");
    let found = match compile_file(&project, "Main") {
        Ok(compiled) => compiled
            .all_diagnostics()
            .filter(|(_, d)| d.severity == Severity::Error)
            .map(|(_, d)| (d.code, d.message.clone()))
            .collect::<Vec<_>>(),
        Err(diagnostics) => diagnostics
            .into_iter()
            .filter(|d| d.severity == Severity::Error)
            .map(|d| (d.code, d.message))
            .collect(),
    };
    assert_eq!(
        found.iter().map(|(code, _)| *code).collect::<Vec<_>>(),
        [Code::WorkerModule],
        "{found:?}"
    );
    assert!(found[0].1.contains("`Sorter`"), "{found:?}");
    assert!(!found[0].1.contains("no module at"), "{found:?}");
}

/// Every error found in `main` where it uses `Sorter`, a component in
/// `parts/` whose root is a Worker running `parts/sort.lts`.
fn sorter_errors(main: &str) -> Vec<(Option<String>, Code, String)> {
    let mut project = project(main, &[("parts/sort.lts", SORT)]);
    project.add_ljos(
        "parts/Sorter",
        "import Ljos.Core\nWorker { module: \"./sort.lts\" }\n",
    );
    match compile_file(&project, "Main") {
        Ok(compiled) => compiled
            .all_diagnostics()
            .filter(|(_, d)| d.severity == Severity::Error)
            .map(|(module, d)| (module.map(str::to_owned), d.code, d.message.clone()))
            .collect(),
        Err(diagnostics) => diagnostics
            .into_iter()
            .filter(|d| d.severity == Severity::Error)
            .map(|d| (None, d.code, d.message))
            .collect(),
    }
}

#[test]
fn a_component_built_on_a_worker_is_typed_from_its_module_where_it_is_used() {
    // #1043: what the component's own file binds on its Worker types what
    // a file that uses the component sends it and hears from it.
    let main = "import Ljos.Core\nimport Ljos.Ui\nimport \"parts\"\nItem {\n    property string shown: \"\"\n    property Sorter spare: Sorter { }\n    Sorter {\n        id: sorter\n        onMessage: (reply) => shown = `${reply.sorted.join(\",\")} #${reply.handled}`\n    }\n    function sort(items: number[]) { sorter.postMessage({ items }) }\n    function sortSpare(items: number[]) { spare.postMessage({ items }) }\n}\n";
    assert_eq!(sorter_errors(main), []);
}

#[test]
fn a_component_built_on_a_worker_holds_its_users_to_its_module() {
    let main = "import Ljos.Core\nimport Ljos.Ui\nimport \"parts\"\nItem {\n    property string shown: \"\"\n    property Sorter spare: Sorter { }\n    Sorter {\n        id: sorter\n        onMessage: (reply) => shown = reply.total\n    }\n    function sort() { sorter.postMessage({ items: [\"b\", \"a\"] }) }\n    function sortSpare() { spare.postMessage({ items: [true] }) }\n}\n";
    let found = sorter_errors(main);
    assert_eq!(
        codes(&found),
        [
            Code::TsNoAny,
            Code::TsAssignType,
            Code::TsAssignType,
            Code::TsAssignType
        ],
        "{found:?}"
    );
    assert!(
        found.iter().all(|(module, _, _)| module.is_none()),
        "{found:?}"
    );
}

#[test]
fn a_javascript_import_in_a_worker_module_is_a_worker_scope_error() {
    // A `.js` file ships as a script of the file's thread, which the
    // worker's thread does not call that way, and the checker does not
    // read it for what that thread lacks.
    let main = "import Ljos.Core\nWorker { module: \"./work.lts\" }\n";
    let work = "import { twice } from \"./old.js\"\nexport function onMessage(n: number): number { return n }\n";
    let found = errors(
        main,
        &[
            ("work.lts", work),
            ("old.js", "function twice(n) { return n * 2 }\n"),
        ],
    );
    assert!(
        found.iter().any(|(module, code, message)| {
            module.as_deref() == Some("work.lts")
                && *code == Code::WorkerScope
                && message.contains("\"./old.js\" is JavaScript")
        }),
        "{found:?}"
    );
}

/// Every error `compile_file` finds in the project's `Main`.
fn project_errors(project: &Project<Runtime>) -> Vec<(Option<String>, Code, String)> {
    match compile_file(project, "Main") {
        Ok(compiled) => compiled
            .all_diagnostics()
            .filter(|(_, d)| d.severity == Severity::Error)
            .map(|(module, d)| (module.map(str::to_owned), d.code, d.message.clone()))
            .collect(),
        Err(diagnostics) => diagnostics
            .into_iter()
            .filter(|d| d.severity == Severity::Error)
            .map(|d| (None, d.code, d.message))
            .collect(),
    }
}

#[test]
fn a_worker_in_a_file_of_qt_s_javascript_names_its_module_as_in_the_dialect() {
    // The file's own scripts are Qt's JavaScript, not checked; what its
    // Workers name runs on a thread with no parser all the same.
    let main = |module: &str| {
        format!("pragma Scripts: JavaScript\nimport Ljos.Core\nWorker {{ module: \"{module}\" }}\n")
    };
    let empty = "export const nothing: number = 0\n";
    for (module, said) in [
        ("./missing.lts", "there is no module at \"./missing.lts\""),
        ("./empty.lts", "exports no `onMessage(message)`"),
        ("sort.lts", "is not one"),
    ] {
        let found = errors(&main(module), &[("sort.lts", SORT), ("empty.lts", empty)]);
        assert_eq!(codes(&found), [Code::WorkerModule], "{module}: {found:?}");
        assert!(found[0].2.contains(said), "{module}: {found:?}");
    }
}

#[test]
fn a_worker_in_a_qml_file_is_told_its_module_is_missing() {
    let mut project = Project::new(Runtime::new());
    project.add_file(
        "Main.qml",
        "import Ljos.Core\nWorker { module: \"./missing.lts\" }\n",
    );
    let found = project_errors(&project);
    assert_eq!(codes(&found), [Code::WorkerModule], "{found:?}");
}

#[test]
fn what_a_worker_in_a_file_of_qt_s_javascript_is_sent_is_checked() {
    let main =
        "pragma Scripts: JavaScript\nimport Ljos.Core\nWorker { module: \"./callback.lts\" }\n";
    let callback = "export type Request = { readonly then: () => void }\nexport function onMessage(message: Request): void { message.then() }\n";
    let found = errors(main, &[("callback.lts", callback)]);
    assert_eq!(codes(&found), [Code::WorkerMessage], "{found:?}");
}
