//! Ljós's API and its files as TypeScript: the declarations of the API
//! ([`dts`]), each file in it as a module ([`mod@extract`]), and TypeScript run
//! on them ([`tsc`]), which is the checker's oracle: a file TypeScript
//! accepts is one the checker accepts (docs/DIALECT.md M4).

use std::path::{Path, PathBuf};

use ljos_front::{
    QtTypeOracle,
    project::{ControlsStyle, Source},
};

use crate::Project;

mod components;
pub mod dts;
pub mod extract;
mod names;
pub mod tsc;

pub use dts::Api;
pub use extract::{Back, Extracted, extract};
pub use tsc::{Checker, Layout};

/// The name the declarations are written under, beside the modules.
pub const DECLARATIONS: &str = "ljos.d.ts";

/// The name the declarations of what the runtime gives every module are
/// written under, when no file's set has the same: those of `Ljos.Ui`
/// alone, without the names a `.ljos` file's prelude adds.
pub const MODULE_DECLARATIONS: &str = "module.d.ts";

/// The directory, beside the modules, the project's TypeScript modules are
/// written under as they are laid out in the project, so that what one
/// imports from another is found.
pub const MODULES: &str = "m";

/// The directory, beside [`MODULES`], an `.lts` module's desugared body is
/// written under, as `<path>.lts.body.ts`, so TypeScript checks it too. Its
/// module's declaration is under [`crate::lts::TYPES`], as `ljos check`
/// writes it to `.ljos/types/`, and what the body imports is found in
/// [`MODULES`] and there (docs/DIALECT.md §4.21).
pub const BODIES: &str = "check";

/// What an `.lts` module's body is named after its key.
pub const BODY_SUFFIX: &str = ".body.ts";

#[derive(Debug, thiserror::Error)]
pub enum TsError {
    #[error("the table of types has no module {0}")]
    NoApi(&'static str),
    #[error("cannot write {}: {source}", path.display())]
    Io {
        path: PathBuf,
        source: std::io::Error,
    },
    #[error(transparent)]
    Project(#[from] crate::Error),
    #[error("cannot start {}: {source}", program.display())]
    Start {
        program: PathBuf,
        source: std::io::Error,
    },
    #[error("{} failed and said nothing of the files:\n{output}", program.display())]
    Failed { program: PathBuf, output: String },
    /// TypeScript cannot read the declarations, or found an error in a file
    /// that is not one of the modules: nothing it said of the files can be
    /// trusted, so the check fails rather than passing.
    #[error("TypeScript found errors outside the files it was given:\n{said}")]
    Declarations { said: String },
}

/// What TypeScript says of a line of a QML file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finding {
    /// The file's key in the project.
    pub key: String,
    /// The extension of a QML file's name (`.qml`, `.ljos`); empty for a
    /// TypeScript module, whose key is its name.
    pub suffix: &'static str,
    pub line: u32,
    pub column: u32,
    /// `TS2322`.
    pub code: String,
    pub message: String,
}

impl std::fmt::Display for Finding {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let suffix = self.suffix;
        write!(
            f,
            "{}{suffix}:{}:{}: error: {} [{}]",
            self.key, self.line, self.column, self.message, self.code
        )
    }
}

/// What a check by TypeScript came to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    /// The machine has no TypeScript.
    Skipped,
    /// What it found in the files in Ljós's API, by file and line; the keys
    /// of the files it was given.
    Checked {
        files: Vec<String>,
        findings: Vec<Finding>,
    },
}

/// Gives each file of the project in `dir` that is in Ljós's API to
/// TypeScript, with `checker` or the one [`Checker::find`] finds.
pub fn check_dir(dir: &Path, checker: Option<Checker>) -> Result<Outcome, TsError> {
    let project = Project::load_roots(&[dir], QtTypeOracle)?;
    check_project(&project, checker)
}

/// The modules of the type table the file `key` sees by their types' own
/// names, the one the checker looks for a name in first at the front: its
/// imports, the last one first, and then, in a `.ljos` file that does not
/// say `pragma Prelude: none`, its prelude's. Without the prelude's, a type
/// of `Ljos.Core` a file writes (`property Timer held`) is one the checker
/// finds and TypeScript would have no declaration of.
fn modules_seen(project: &Project<QtTypeOracle>, key: &str) -> Vec<&'static str> {
    let Some(summary) = project.front().summary(key) else {
        return Vec::new();
    };
    let mut seen = Vec::new();
    for import in summary.imports.iter().rev() {
        if import.alias.is_none()
            && let Source::Module(uri) = &import.source
        {
            table_modules(project, uri, &mut seen);
        }
    }
    if summary.prelude() {
        for uri in ljos_front::imports::PRELUDE {
            table_modules(project, uri, &mut seen);
        }
    }
    seen
}

/// Every module of the type table some file of the project imports, under a
/// name of its own or not: a file reaches the types of one it does not
/// import itself through a component of the project's that is built on them
/// (`Gauge.ljos`, a `Slider`) and through the name it imports one as.
fn modules_reached(project: &Project<QtTypeOracle>) -> Vec<&'static str> {
    let mut reached = Vec::new();
    for summary in project
        .files()
        .filter_map(|key| project.front().summary(key))
    {
        for import in &summary.imports {
            if let Source::Module(uri) = &import.source {
                table_modules(project, uri, &mut reached);
            }
        }
    }
    reached.sort_unstable();
    reached
}

/// Adds the modules of the type table that `import uri` names to `modules`:
/// none for a module of the project's own, whose types are files, and the
/// chosen style's before `QtQuick.Controls`.
fn table_modules(project: &Project<QtTypeOracle>, uri: &str, modules: &mut Vec<&'static str>) {
    let front = project.front();
    if front.has_module(uri) {
        return;
    }
    let style = front.controls_style().filter(|_| uri == "QtQuick.Controls");
    let style = style.map(|style| {
        ControlsStyle::builtin_module(if front.has_module(&style.name) {
            style.fallback.as_deref().unwrap_or("Basic")
        } else {
            &style.name
        })
    });
    for uri in style.as_deref().into_iter().chain([uri]) {
        if let Some(module) = qt_types::module(uri)
            && !modules.contains(&module.uri)
        {
            modules.push(module.uri);
        }
    }
}

/// Whether the file `key` has `Ljos.Ui`, under a name of its own or not.
fn has_api(project: &Project<QtTypeOracle>, key: &str) -> bool {
    project.front().summary(key).is_some_and(|summary| {
        summary.prelude()
            || summary
                .imports
                .iter()
                .any(|import| matches!(&import.source, Source::Module(uri) if uri == dts::API))
    })
}

pub fn check_project(
    project: &Project<QtTypeOracle>,
    checker: Option<Checker>,
) -> Result<Outcome, TsError> {
    let Some(checker) = checker.or_else(Checker::find) else {
        return Ok(Outcome::Skipped);
    };
    let scratch = Scratch::new()?;
    let core = scratch.path().join(tsc::CORE_FILE);
    std::fs::write(&core, dts::core_module())
        .map_err(|source| TsError::Io { path: core, source })?;
    let mut scripts: Vec<String> = Vec::new();
    // Each module is TypeScript's desugared (docs/DIALECT.md §4.21), and
    // what it says is moved back to the module as written. A module is
    // read twice: its body is checked on its own, and its importers read
    // it, an `.lts` module through its declaration, as stock TypeScript
    // reads `.ljos/types/`.
    let mut backs: Vec<(String, Back)> = Vec::new();
    let mut layout = Layout::default();
    let mut bodies: Vec<String> = Vec::new();
    for (key, text) in project.scripts() {
        if !crate::script::module::is_module(key) || !within(key) {
            continue;
        }
        let mut desugared = ljos_syntax::desugar(text);
        if let Some(back) = Back::new(text, &desugared.text, desugared.map) {
            backs.push((key.to_owned(), back));
            declare_sugar(&mut desugared.text);
        } else {
            declare_matcher(&mut desugared.text);
        }
        if crate::script::module::is_lts(key) {
            let declaration = crate::lts::declaration_key(key);
            if let Some(declared) = crate::lts::declare(key, text) {
                write_in(&scratch.path().join(&declaration), &declared)?;
            }
            let body = format!("{BODIES}/{key}{BODY_SUFFIX}");
            write_in(&scratch.path().join(&body), &desugared.text)?;
            layout.lts.push((key.to_owned(), declaration));
            bodies.push(body);
        } else {
            write_in(&scratch.path().join(MODULES).join(key), &desugared.text)?;
            layout.modules.push(key.to_owned());
            bodies.push(format!("{MODULES}/{key}"));
        }
        scripts.push(key.to_owned());
    }
    // A JavaScript file with declarations beside it is given with them,
    // and is told where they are (`@ts-self-types`, which `deno` reads; `tsc`
    // finds them beside it itself). One without is not given: what reaches
    // it is the checker's to say (`ts-boundary`).
    for (key, text) in project.declarations() {
        let Some(script) = project
            .scripts()
            .map(|(script, _)| script)
            .find(|script| crate::script::module::declarations_of(script).as_deref() == Some(key))
        else {
            continue;
        };
        if !within(key) {
            continue;
        }
        let name = key.rsplit('/').next().unwrap_or(key);
        let told = format!("// @ts-self-types=\"./{name}\"\n");
        for (key, text) in [(key, text.to_owned()), (script, told)] {
            write_in(&scratch.path().join(MODULES).join(key), &text)?;
            layout.modules.push(key.to_owned());
        }
        scripts.push(key.to_owned());
    }
    // A file names the types of the modules it imports and of its prelude's,
    // and no others, so the files whose names mean the same are given to
    // TypeScript together. What the rest of the project imports is declared
    // too, under names no file writes.
    let reached = modules_reached(project);
    let mut sets: Vec<Set> = Vec::new();
    let mut modules = Vec::new();
    let mut keys: Vec<&str> = project.files().collect();
    keys.sort_unstable();
    for key in keys {
        if !has_api(project, key) {
            continue;
        }
        let seen = modules_seen(project, key);
        let set = match sets.iter().position(|set| set.seen.contains(&seen)) {
            Some(set) => set,
            None => {
                let api = Api::of_modules(&seen, &reached).ok_or(TsError::NoApi(dts::API))?;
                let text = api.declarations();
                // The order of two imports says something only where both
                // have a type of one name.
                match sets.iter().position(|set| set.text == text) {
                    Some(set) => {
                        sets[set].seen.push(seen);
                        set
                    }
                    None => {
                        let declarations = match sets.len() {
                            0 => DECLARATIONS.to_owned(),
                            n => format!("ljos{n}.d.ts"),
                        };
                        let path = scratch.path().join(&declarations);
                        std::fs::write(&path, &text)
                            .map_err(|source| TsError::Io { path, source })?;
                        sets.push(Set {
                            seen: vec![seen],
                            api,
                            text,
                            declarations,
                        });
                        sets.len() - 1
                    }
                }
            }
        };
        let Some(extracted) = extract(
            project,
            &sets[set].api,
            key,
            &format!("./{}", sets[set].declarations),
            &format!("./{MODULES}"),
        ) else {
            continue;
        };
        let name = format!("f{}.ts", modules.len());
        let path = scratch.path().join(&name);
        std::fs::write(&path, &extracted.text).map_err(|source| TsError::Io { path, source })?;
        modules.push((name, key.to_owned(), extracted, set));
    }
    if modules.is_empty() && bodies.is_empty() {
        return Ok(Outcome::Checked {
            files: Vec::new(),
            findings: Vec::new(),
        });
    }
    // The modules' bodies go alone, with the declarations of `Ljos.Ui`:
    // those declare what the runtime gives every module (`console`,
    // `fetch`, `controller`). A body is not a file of a set: given with one,
    // it read the names that set's prelude declares (`plural`, Ljos.Core's),
    // which a module imports from `@ljos/core` and the runtime does not bind
    // in it; given with a set none of whose files TypeScript reads, it had
    // no declarations at all. `deno` declares `console` itself, so only a
    // stock `tsc` showed a body without them refusing `console.log`.
    if !bodies.is_empty() {
        let runtime = [dts::API];
        let alone = |set: &&Set| set.seen.iter().any(|seen| *seen == runtime);
        let declared = match sets.iter().find(alone) {
            Some(set) => set.declarations.clone(),
            None => {
                let api = Api::of_all(&runtime).ok_or(TsError::NoApi(dts::API))?;
                let path = scratch.path().join(MODULE_DECLARATIONS);
                std::fs::write(&path, api.declarations())
                    .map_err(|source| TsError::Io { path, source })?;
                MODULE_DECLARATIONS.to_owned()
            }
        };
        bodies.push(declared);
    }
    let mut findings: Vec<Finding> = Vec::new();
    // What TypeScript says of the lines a file's module has for another file.
    let mut others: Vec<Finding> = Vec::new();
    let mut elsewhere: Vec<String> = Vec::new();
    // The bodies first: what TypeScript says of an `.lts` module's
    // declaration, read in a set's run, is said at its body when the body
    // has findings of its own.
    let alone = bodies.clone();
    let runs = std::iter::once(bodies).chain((0..sets.len()).map(|set| {
        modules
            .iter()
            .filter(|(_, _, _, s)| *s == set)
            .map(|(name, _, _, _)| name.clone())
            .collect()
    }));
    for (run, names) in runs.enumerate() {
        if names.is_empty() {
            continue;
        }
        for said in checker.check(scratch.path(), &names, &layout)? {
            // What a `.ts` module's importers read is the module itself, so
            // TypeScript says of it again in their run what it said when
            // the module was checked alone, there without their prelude.
            if run > 0 && alone.contains(&said.file) {
                continue;
            }
            // A module is its own text desugared, line for line, so what
            // TypeScript says of it is at its own lines.
            let module = said
                .file
                .strip_prefix(MODULES)
                .and_then(|rest| rest.strip_prefix('/'))
                .or_else(|| {
                    said.file
                        .strip_prefix(BODIES)
                        .and_then(|rest| rest.strip_prefix('/'))
                        .and_then(|rest| rest.strip_suffix(BODY_SUFFIX))
                })
                .filter(|key| scripts.iter().any(|s| s == key));
            if let Some(key) = module {
                let (line, column) = backs
                    .iter()
                    .find(|(k, _)| k == key)
                    .map_or((said.line, said.column), |(_, back)| {
                        back.position(said.line, said.column)
                    });
                findings.push(Finding {
                    key: key.to_owned(),
                    suffix: "",
                    line,
                    column,
                    code: said.code,
                    message: said.message,
                });
                continue;
            }
            // A declaration is written from a body TypeScript checks too:
            // what is wrong with it is wrong with the body, and said there.
            if let Some((key, _)) = layout.lts.iter().find(|(_, d)| *d == said.file)
                && findings.iter().any(|f| f.key == *key)
            {
                continue;
            }
            let Some((_, key, extracted, _)) =
                modules.iter().find(|(name, _, _, _)| *name == said.file)
            else {
                elsewhere.push(format!(
                    "{}:{}:{}: {} [{}]",
                    said.file, said.line, said.column, said.message, said.code
                ));
                continue;
            };
            let (into, key, at) = match extracted.other(said.line) {
                Some(other) => (&mut others, other, None),
                None => {
                    let at = extracted.position(said.line, said.column);
                    (&mut findings, key.as_str(), at)
                }
            };
            let (line, column) = at.unwrap_or((1, 1));
            into.push(Finding {
                key: key.to_owned(),
                suffix: match project.dialect(key) {
                    ljos_ir::Dialect::Ljos => ".ljos",
                    ljos_ir::Dialect::Qml => ".qml",
                },
                line,
                column,
                code: said.code,
                message: extracted.said(&said.message),
            });
        }
    }
    // A component is written for each file that uses it from what its own
    // file declares, where TypeScript mostly says the same at its line. What
    // it does not say there is said at the start of that file: TypeScript may
    // not be given the file at all (`pragma Scripts: JavaScript`), and an
    // error nobody is told of may hide others.
    for other in others {
        let is_told = |f: &Finding| {
            (&f.key, &f.code, &f.message) == (&other.key, &other.code, &other.message)
        };
        if !findings.iter().any(is_told) {
            findings.push(other);
        }
    }
    if !elsewhere.is_empty() {
        return Err(TsError::Declarations {
            said: elsewhere.join("\n"),
        });
    }
    findings.sort_by(|a, b| (&a.key, a.line, a.column).cmp(&(&b.key, b.line, b.column)));
    findings.dedup();
    Ok(Outcome::Checked {
        files: modules.into_iter().map(|(_, key, _, _)| key).collect(),
        findings,
    })
}

/// `Symbol.customMatcher`, which TypeScript's libraries do not declare yet
/// (docs/DIALECT.md §4.18): a module that names it declares it, after its
/// last line. Declared again in another module, it merges.
pub const MATCHER: &str = "export {};\n\
declare global { interface SymbolConstructor { readonly customMatcher: unique symbol; } }\n";

/// What the desugar's calls are declared as to TypeScript (docs/DIALECT.md
/// §4.18): the runtime defines them, so a file that calls them declares
/// them, after its last line, which leaves its lines where they are. A
/// custom matcher's `$is` narrows nothing, and an extractor's list is what
/// its matcher gives but `true` and `false`, as the array `$extract` reads
/// it into: an array or tuple as it is, another iterable object as an
/// array of its items. A string is iterable but no object, and `$extract`
/// throws for it, so it gives no list.
pub const SUGAR: &str = "type $List<R> = R extends readonly unknown[] ? R : R extends object & Iterable<infer E> ? E[] : never;\n\
declare function $is(s: unknown, p: { [Symbol.customMatcher](...args: never[]): unknown }): boolean;\n\
declare function $is<T>(s: unknown, p: (v: unknown) => v is T): s is T;\n\
declare function $is<T>(s: unknown, p: T): s is T;\n\
declare function $extract(s: unknown, p: StringConstructor, n: number, reads: number): [string] | undefined;\n\
declare function $extract(s: unknown, p: NumberConstructor, n: number, reads: number): [number] | undefined;\n\
declare function $extract(s: unknown, p: BooleanConstructor, n: number, reads: number): [boolean] | undefined;\n\
declare function $extract<R>(s: unknown, p: { [Symbol.customMatcher](...args: never[]): R }, n: number, reads: number): $List<R> | undefined;\n\
declare function $extract<R>(s: unknown, p: (...args: never[]) => R, n: number, reads: number): $List<R> | undefined;\n\
declare function $nomatch(x: never): never;\n";

/// Declares [`MATCHER`] and [`SUGAR`] at the end of the desugared `text`.
pub fn declare_sugar(text: &mut String) {
    end_line(text);
    text.push_str(MATCHER);
    text.push_str(SUGAR);
}

/// Declares [`MATCHER`] at the end of `text`, a file the desugar left as it
/// was, where it names `Symbol.customMatcher`, however it is spaced: the
/// checker reads `Symbol . customMatcher` as the same member.
pub fn declare_matcher(text: &mut String) {
    let compact: String = text.chars().filter(|c| !c.is_whitespace()).collect();
    if compact.contains("Symbol.customMatcher") {
        end_line(text);
        text.push_str(MATCHER);
    }
}

fn end_line(text: &mut String) {
    if !text.is_empty() && !text.ends_with('\n') {
        text.push('\n');
    }
}

/// Writes `text` to `path`, with the directories it is in.
fn write_in(path: &Path, text: &str) -> Result<(), TsError> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|source| TsError::Io {
            path: parent.to_owned(),
            source,
        })?;
    }
    std::fs::write(path, text).map_err(|source| TsError::Io {
        path: path.to_owned(),
        source,
    })
}

/// The files in which a name means the same type, and the declarations they
/// are given.
struct Set {
    /// What the files see, each as [`modules_seen`] has it.
    seen: Vec<Vec<&'static str>>,
    api: Api,
    text: String,
    /// The name `text` is written under.
    declarations: String,
}

/// Whether a script's key stays inside the project, so that it can be
/// written under the scratch directory.
fn within(key: &str) -> bool {
    !key.starts_with('/') && !key.contains(':') && key.split('/').all(|part| part != "..")
}

/// A directory of its own under the system's temporary one, gone when the
/// check is over. Its name is random and it is made new, so a directory
/// someone made beforehand is never written through.
struct Scratch(tempfile::TempDir);

impl Scratch {
    fn new() -> Result<Self, TsError> {
        tempfile::Builder::new()
            .prefix("ljos-tsc-")
            .tempdir()
            .map(Self)
            .map_err(|source| TsError::Io {
                path: std::env::temp_dir(),
                source,
            })
    }

    fn path(&self) -> &Path {
        self.0.path()
    }
}
