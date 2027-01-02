//! A JavaScript file imported by path, as the engine runs it.
//!
//! The engine has no parser, so what it needs of the file is worked out
//! here: the names the file declares at its top level, which are the
//! members of the name it is imported as.

use std::collections::{HashMap, HashSet};

use ljos_front::listed::Asked;
use ljos_front::project::{self, Project};
use ljos_ir::{Script, ScriptImport};
use oxc_allocator::Allocator;
use oxc_ast::ast::{BindingPattern, Statement};
use oxc_parser::{Parser, ParserReturn};
use oxc_span::SourceType;

use crate::attached::{Attached, attached_edits};
use crate::compile::{HELD, MAKERS, VALUE_AT, VALUE_HELD, VALUE_IN};
use crate::js::{Edit, Spelled, ValueSource};

pub(crate) mod directives;
pub(crate) mod module;

use directives::{Directive, Kind, directives};

pub(crate) use module::is_module;

/// What the file that imports a script can name, which a script that is no
/// library and has no `.import` line of its own names as the file does.
pub(crate) trait Importer {
    /// `name` is a type, a script a `qmldir` lists or what an import is
    /// named.
    fn has(&self, name: &str) -> bool;
    /// `name` is something of the project's own to the importer, whose
    /// expressions read it before the global of that name.
    fn shadows_global(&self, name: &str) -> bool;
    /// The module and name of the type `path` names (`Layout`, or
    /// `L.Layout`), when it attaches an object to others.
    fn attaching(&self, path: &[&str]) -> Option<(String, String)>;
}

/// A name a script reads that is its importer's.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Read {
    pub name: String,
    pub used: Used,
}

/// What a script does with an importer's name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Used {
    /// Reads this member of it: `Button` of `C.Button`.
    Member(String),
    /// Asks what it is (`typeof C`, `x instanceof C`), none of its members.
    Asked,
    /// Anything else (`C[name]`, `const { Button } = C`, `f(C)`), which may
    /// come to read any member.
    Whole,
}

/// A script as the file that imports it runs it.
pub(crate) struct Lowered {
    pub script: Script,
    pub reads: Vec<Read>,
    /// Where in its text it yields in a `?.` chain that reads an attached
    /// object, which has no form it could run in.
    pub yields: Vec<u32>,
    /// The names it may read off an object as those of the importer's types.
    pub spelled: Spelled,
}

/// `path` is the import's own, `key` where the file is from the root. A
/// script no file imports, or that only other scripts do. `front` says what
/// scripts the modules it imports list.
pub(crate) fn lower(path: &str, key: &str, source: &str, front: &Project) -> Script {
    lower_for(path, key, source, front, None).script
}

/// The script at `key`, which the file `importer` answers for imports as
/// `path`.
pub(crate) fn lower_for(
    path: &str,
    key: &str,
    source: &str,
    front: &Project,
    importer: Option<&dyn Importer>,
) -> Lowered {
    // An ECMAScript module, by its name or by its syntax:
    // what it exports, not what it declares, is what its name reaches.
    if is_module(key) || module::is_javascript_module(key, source) {
        return Lowered {
            script: lower_module(path, key, source),
            reads: Vec::new(),
            yields: Vec::new(),
            spelled: Spelled::default(),
        };
    }
    let directives = directives(source);
    let library = directives
        .iter()
        .any(|directive| directive.kind == Kind::Library);
    let names = declared(&directives::blanked(source, &directives));
    // Declared after the names are taken: what a script imports is its
    // own, not a member of the name it is imported as.
    let mut imports = Vec::new();
    let text = with_imports(source, &directives, key, front, &mut imports);
    // Qt 6.11: a script with an `.import` of its own is given none of its
    // importer's types and imports, though it keeps the importer's ids and
    // members. A library has neither, which `!library` leaves out below.
    let importer = importer.filter(|_| directives.is_empty());
    let InContext {
        text,
        reads,
        yields,
        spelled,
    } = in_context(&text, !library, importer);
    // Read and written through, so that a `var` the script changes is what
    // the importer reads next.
    let members: Vec<String> = names
        .iter()
        .map(|n| format!("get {n}() {{ return {n}; }}, set {n}(v) {{ {n} = v; }}"))
        .collect();
    // A relative address the script writes is the script's own file's, as
    // Qt resolves it, library or not, whoever calls it: the runtime calls
    // this function with that file's address, and the script's `Qt` is
    // the one that knows it (`__ljos_qt`, incubator/dynamic.rs). Written on
    // the first line, so the text's own lines do not move.
    let qt = own_qt(&text, &reads, spelled.has("Qt"));
    let source = format!(
        "(function (__ljos_url, __ljos_imports, {SCOPE}) {{{qt}{text}\n;return {{ {} }};\n}})",
        members.join(", ")
    );
    Lowered {
        script: Script {
            path: path.to_string(),
            key: key.to_string(),
            library,
            source,
            imports,
            names: Vec::new(),
        },
        reads,
        yields,
        spelled,
    }
}

/// What a script that is not a library is given for the names of the
/// document that imports it: its ids and the members of its root, looked up
/// as the document's own bindings look up a name they cannot place, and
/// what the document's file imports (incubator/scripts.rs). A library is
/// given `undefined`.
const SCOPE: &str = "__ljos_scope";

/// What [`in_context`] makes of a script's text.
struct InContext {
    text: String,
    reads: Vec<Read>,
    yields: Vec<u32>,
    /// None for a script that has none of its importer's types.
    spelled: Spelled,
}

/// The script's text as it runs: a value type it reads off an object, or
/// holds in a variable, is written back there when the script writes one of
/// its members, as in a QML file (`var f = item.font; f.pixelSize = 31`).
/// With `scoped`, a name the script does not declare and no global has is
/// read and written through [`SCOPE`], and so is a name of `importer`'s;
/// what a type of `importer`'s attached to an object is read off the object
/// (`item.Layout.row`). A script that does not parse is left as it is:
/// running it tells what is wrong with it. No edit makes a line, so what
/// the script throws is told at its own line.
fn in_context(text: &str, scoped: bool, importer: Option<&dyn Importer>) -> InContext {
    use ljos_front::names::{CORE_GLOBALS, FETCH_GLOBALS, global};
    let Ok(analysis) = crate::js::analyze_file(text) else {
        return InContext {
            text: text.to_string(),
            reads: Vec::new(),
            yields: Vec::new(),
            spelled: Spelled::default(),
        };
    };
    let mut edits = analysis.edits.clone();
    // Qt 6.11: a cast to a type the script does not see is a ReferenceError,
    // as any other read of the name is.
    edits.extend(analysis.casts.iter().flat_map(|cast| cast.edits(text)));
    // A type may have the name of a global (`Request`, or a `Map.qml` of the
    // project's), which the script reads as the file that imports it does.
    let imported = |name: &str| {
        importer.is_some_and(|importer| {
            importer.has(name)
                && (global(name).is_none()
                    || FETCH_GLOBALS.contains(&name)
                    || importer.shadows_global(name))
        })
    };
    let through = |name: &str| {
        scoped
            && !name.starts_with("__ljos")
            && (imported(name) || (global(name).is_none() && !CORE_GLOBALS.contains(&name)))
    };
    let mut reads: Vec<Read> = analysis
        .free
        .iter()
        .filter(|free| imported(&free.name))
        .map(|free| Read {
            name: free.name.clone(),
            used: used(free),
        })
        .collect();
    let value_bases: HashSet<u32> = analysis
        .member_writes
        .iter()
        .filter_map(|write| match write {
            ValueSource::Free(start) => Some(*start),
            _ => None,
        })
        .collect();
    for free in analysis.free.iter().filter(|free| through(&free.name)) {
        let name = &free.name;
        let text = if free.shorthand {
            format!("{name}: {SCOPE}.{name}")
        } else if free.asked {
            format!("({name:?} in {SCOPE} ? {SCOPE}.{name} : undefined)")
        } else if value_bases.contains(&free.span.start) {
            format!("{VALUE_AT}({SCOPE}, {name:?})")
        } else {
            format!("{SCOPE}.{name}")
        };
        edits.push(Edit {
            span: free.span,
            text,
        });
    }
    // `var f = o.font` of an `f` whose members are written: the variable
    // keeps where its value was read from beside it.
    let mut placed: HashSet<u32> = HashSet::new();
    for place in &analysis.places {
        // A global has no place to go back to.
        let base = |start: u32| {
            let mut found = analysis.free.iter();
            let free = found.find(|free| free.span.start == start && through(&free.name))?;
            Some((free.span, SCOPE.to_owned(), free.name.clone()))
        };
        if place.keep(text, &mut edits, &placed, base) {
            placed.insert(place.symbol);
        }
    }
    for write in &analysis.member_writes {
        match write {
            ValueSource::Member { .. } | ValueSource::Element { .. } => {
                // A script's names say nothing of what they are.
                edits.extend(write.edits(text, None));
            }
            ValueSource::Local { span, name, symbol } => edits.push(Edit {
                span: *span,
                text: if placed.contains(symbol) {
                    format!("{VALUE_HELD}({name}, {name}{HELD}, ($v) => {name} = $v)")
                } else {
                    format!("{VALUE_IN}({name}, ($v) => {name} = $v)")
                },
            }),
            ValueSource::Free(_) => {}
        }
    }
    let attached = importer.map_or_else(Vec::new, |importer| {
        attached_reads(&analysis, importer, &mut reads)
    });
    // After the edits for value types: where both start at the same place,
    // those are the outer call.
    let (made, yields) = attached_edits(&analysis, &attached);
    edits.extend(made);
    InContext {
        text: crate::js::apply(text, &edits),
        reads,
        yields,
        spelled: match importer {
            // `this` is no object of the document's in a script file.
            Some(_) if scoped => Spelled {
                objects: false,
                ..analysis.spelled
            },
            _ => Spelled::default(),
        },
    }
}

/// The members of `analysis` that are what a type of `importer`'s attached
/// to an object, the types added to `reads`: the program needs them.
fn attached_reads<'m>(
    analysis: &'m crate::js::Analysis,
    importer: &dyn Importer,
    reads: &mut Vec<Read>,
) -> Vec<Attached<'m>> {
    analysis
        .type_members
        .iter()
        .filter_map(|member| {
            // `Text.AlignLeft`, `C.Button`: a name that is a type or an
            // import has no object a type could have attached to.
            let named = member.base.is_some_and(|start| {
                analysis
                    .free
                    .iter()
                    .filter(|free| free.span.start == start)
                    .any(|free| {
                        ljos_front::names::global(&free.name).is_some() || importer.has(&free.name)
                    })
            });
            if named {
                return None;
            }
            // `item.L.Layout`: the type is named through an import, and what
            // it attached to is `item`.
            if let Some((alias, object)) = &member.through
                && let Some(ty) = importer.attaching(&[alias, &member.name])
            {
                reads.push(Read {
                    name: alias.clone(),
                    used: Used::Member(member.name.clone()),
                });
                return Some((member, ty, *object));
            }
            let ty = importer.attaching(&[&member.name])?;
            reads.push(Read {
                name: member.name.clone(),
                used: Used::Asked,
            });
            Some((member, ty, member.object))
        })
        .collect()
}

/// The `Qt` of a script that asks it something its answer to which depends
/// on the file that asks; nothing for any other. The whole name is looked
/// for where a common word is part of it (`list.includes(…)`). One that
/// reads `Qt` through the name of its importer's import, or may (`Q[key]`),
/// has it too, and so has one that reads it off an object (`item.Qt`), as
/// `spelled` says: they are one object.
fn own_qt(text: &str, reads: &[Read], spelled: bool) -> &'static str {
    let behind = |read: &Read| match &read.used {
        Used::Member(member) => member == "Qt",
        Used::Whole => true,
        Used::Asked => false,
    };
    let asks = MAKERS.iter().any(|maker| text.contains(maker))
        || text.contains("Qt.include")
        || spelled
        || reads.iter().any(behind);
    if asks {
        "const Qt = globalThis.__ljos_qt(__ljos_url);"
    } else {
        ""
    }
}

/// A TypeScript module, its types erased. It is made once, whoever
/// imports it, as an ECMAScript module is, and its importers read what it
/// exports and write none of it.
fn lower_module(path: &str, key: &str, source: &str) -> Script {
    let erased = module::erase(key, source);
    let qt = own_qt(&erased.text, &[], false);
    // Every module has `controller` (docs/DIALECT.md §4.20): its spec is
    // the Controller's, which the file made of it reads.
    let maker = if crate::controller::uses_maker(key, source) {
        "const controller = (spec) => spec;"
    } else {
        ""
    };
    let source = module_function(
        "__ljos_url, __ljos_imports",
        &format!("{qt}{maker}"),
        &erased,
    );
    Script {
        path: path.to_string(),
        key: key.to_string(),
        library: true,
        source,
        imports: erased.imports,
        names: Vec::new(),
    }
}

/// A TypeScript module run by itself rather than imported by a QML file
/// (a test file, a helper beside it): its types erased and made into a
/// function of what it imports that gives back what it exports.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StandaloneModule {
    /// `(function (__ljos_imports, __ljos_url) { … })`, with the module's
    /// lines where they were, so a line an error names is the module's
    /// own. `__ljos_url` is its address, which `import.meta.url` reads. A
    /// module that awaits at its top level is an `async function`, which
    /// gives a promise of what it exports.
    pub source: String,
    /// What it imports, in the order `__ljos_imports` hands it over: a
    /// file beside it by its key, or a name from `bare` as it is.
    pub imports: Vec<ScriptImport>,
}

/// Where a module cannot run as written, 1-based, and why.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModuleFault {
    pub line: u32,
    pub column: u32,
    pub message: String,
}

/// The module at `key` with the text `source`, erased to run by itself. It
/// may import files beside it, and the modules `bare` names by name.
///
/// # Errors
///
/// What in it does not parse or does not erase (an `enum`, a default
/// export, an import of a module that is neither beside it nor in `bare`).
pub fn standalone_module(
    key: &str,
    source: &str,
    bare: &[&str],
) -> Result<StandaloneModule, Vec<ModuleFault>> {
    let erased = module::erase_with(key, source, bare);
    if !erased.faults.is_empty() {
        return Err(erased
            .faults
            .iter()
            .map(|fault| {
                let before = &source[..(fault.span.start as usize).min(source.len())];
                let line = before.matches('\n').count() + 1;
                let column = before[before.rfind('\n').map_or(0, |at| at + 1)..]
                    .chars()
                    .count()
                    + 1;
                ModuleFault {
                    line: u32::try_from(line).unwrap_or(u32::MAX),
                    column: u32::try_from(column).unwrap_or(u32::MAX),
                    message: fault.message.clone(),
                }
            })
            .collect());
    }
    Ok(StandaloneModule {
        source: module_function("__ljos_imports, __ljos_url", "", &erased),
        imports: erased.imports,
    })
}

/// An erased module as the function that runs its top level: given
/// `params`, it gives back what the module exports. A module's code is
/// strict, as an ECMAScript module's is. What it is given before its own
/// text (`prelude`, and its `import.meta` when it reads it) is on the first
/// line with it, so the module's lines do not move.
///
/// A module that awaits at its top level is an `async` function: it gives
/// a promise of what it exports, which settles when its top level has
/// finished, and whoever imports it waits for that (an ECMAScript module's
/// importers wait for one that awaits). Every other module gives what it
/// exports at once.
fn module_function(params: &str, prelude: &str, erased: &module::Erased) -> String {
    let members: Vec<String> = erased
        .exports
        .iter()
        .map(|(name, read)| format!("get {}() {{ return {read}; }}", module_key(name)))
        .collect();
    let kind = if erased.awaits {
        "async function"
    } else {
        "function"
    };
    // `import.meta` is the module's own object: one, with no prototype,
    // that the host gives the module's address (HTML's `url`).
    let meta = if erased.meta {
        format!(
            "const {} = Object.assign(Object.create(null), {{ url: __ljos_url }});",
            module::META
        )
    } else {
        String::new()
    };
    format!(
        "({kind} ({params}) {{\"use strict\";{prelude}{meta}{}\n;return {{ {} }};\n}})",
        erased.text,
        members.join(", ")
    )
}

/// An exported name as a getter's name: quoted unless it is an identifier.
fn module_key(name: &str) -> String {
    if name
        .chars()
        .all(|c| c.is_alphanumeric() || c == '_' || c == '$')
        && !name.starts_with(|c: char| c.is_ascii_digit())
    {
        name.to_string()
    } else {
        format!("{name:?}")
    }
}

/// `source` with each `.import` declaring its name where it is written, so
/// lines stay put, and its other directives blank. `.import Module as Name`
/// is the module's types, each read as a script reads a type, by its enums,
/// and the scripts its `qmldir` lists that the text reads; `.import
/// "file.js" as Name` the object of that script. The runtime hands the
/// script the scripts in the order of `imports`. Of a name declared twice
/// the last is the one, as in Qt.
fn with_imports(
    source: &str,
    directives: &[Directive<'_>],
    key: &str,
    front: &Project,
    imports: &mut Vec<ScriptImport>,
) -> String {
    let directory = project::directory(key);
    let mut listed = listed_scripts(source, directives, key, front);
    let mut text = String::with_capacity(source.len());
    let mut at = 0;
    for (index, directive) in directives.iter().enumerate() {
        text.push_str(&source[at..directive.span.start as usize]);
        at = directive.span.end as usize;
        let last = !directives[index + 1..]
            .iter()
            .any(|later| later.kind.alias() == directive.kind.alias());
        match directive.kind {
            Kind::Module { module, alias } if last => {
                let of = Script::MODULE_OF;
                text.push_str(&format!("const {alias}{of}{module}\""));
                // Got as they are read: one that awaits is handed over once
                // it is done.
                let scripts = listed.remove(alias).unwrap_or_default();
                if !scripts.is_empty() {
                    let mut faces = Vec::new();
                    for (name, script) in scripts {
                        let index = imports.len();
                        let name = module_key(&name);
                        faces.push(format!(
                            "get {name}() {{ return __ljos_imports[{index}]; }}"
                        ));
                        imports.push(ScriptImport {
                            path: project::relative(key, &script),
                            key: script,
                        });
                    }
                    text.push_str(&format!(", {{ {} }}", faces.join(", ")));
                }
                text.push_str(");");
            }
            Kind::Path { path, alias, .. } if directive.kind.script().is_some() => {
                if last {
                    let index = imports.len();
                    text.push_str(&format!("const {alias} = __ljos_imports[{index}];"));
                }
                imports.push(ScriptImport {
                    path: path.to_string(),
                    key: project::join(directory, path),
                });
            }
            Kind::Library | Kind::Module { .. } | Kind::Path { .. } => {}
        }
    }
    text.push_str(&source[at..]);
    text
}

/// The scripts the script at `key` reads through the modules it imports
/// (`S.Prices` of `.import Shop as S`): by the name of each import, their
/// names and keys.
///
/// DECISION: those it reads alone, as for a QML file, and each of the
/// module's where it keeps the import's name or works out what it reads of
/// it. Qt runs every script of the module, read or not.
fn listed_scripts<'s>(
    source: &str,
    directives: &[Directive<'s>],
    key: &str,
    front: &Project,
) -> HashMap<&'s str, Vec<(String, String)>> {
    let mut modules: HashMap<&str, &str> = HashMap::new();
    for directive in directives {
        // The last of a name declared twice.
        match directive.kind {
            Kind::Module { module, alias } => modules.insert(alias, module),
            Kind::Path { alias, .. } => modules.remove(alias),
            Kind::Library => None,
        };
    }
    modules.retain(|_, module| front.module_script_names(module).next().is_some());
    if modules.is_empty() {
        return HashMap::new();
    }
    let text = directives::blanked(source, directives);
    // One that does not parse says so when it runs, and reads nothing.
    let Ok(analysis) = crate::js::analyze_file(&text) else {
        return HashMap::new();
    };
    let mut read: HashMap<&str, Vec<(String, String)>> = HashMap::new();
    for free in &analysis.free {
        let Some((&alias, &module)) = modules.get_key_value(free.name.as_str()) else {
            continue;
        };
        let names = match used(free) {
            Used::Member(name) => vec![name],
            Used::Asked => Vec::new(),
            Used::Whole => front
                .module_script_names(module)
                .map(str::to_owned)
                .collect(),
        };
        let read = read.entry(alias).or_default();
        for name in names {
            // Qt 6.11: a script does not find itself in its own module.
            if let Some(script) = front.module_script(module, &name, Asked::Directive)
                && script != key
                && !read.iter().any(|(known, _)| *known == name)
            {
                read.push((name, script.to_owned()));
            }
        }
    }
    read
}

/// What a script does with the name `free` stands for.
fn used(free: &crate::js::Free) -> Used {
    match free.chain.first() {
        Some(member) => Used::Member(member.clone()),
        None if free.asked || free.instance_type => Used::Asked,
        None => Used::Whole,
    }
}

/// The modules a compiled script imports (`.import Module as Name`), by the
/// name each has in it: the IR keeps only the imports of other scripts.
pub(crate) fn module_names(compiled: &str) -> HashMap<&str, &str> {
    Script::modules_in(compiled).collect()
}

/// The paths of the scripts `source`'s `.import` lines name, as written.
/// Those it reads through a module are in [`imported_scripts`].
pub(crate) fn script_imports(source: &str) -> impl Iterator<Item = &str> {
    directives(source)
        .into_iter()
        .filter_map(|directive| directive.kind.script())
}

/// The keys of the scripts the one at `key` names, whatever it takes from
/// them: the modules of its imports and its `export … from`s, those of
/// types alone too, or a classic script's `.import` lines.
pub(crate) fn written_imports(key: &str, source: &str) -> Vec<String> {
    if is_module(key) || module::is_javascript_module(key, source) {
        return module::written_imports(key, source);
    }
    let directory = project::directory(key);
    script_imports(source)
        .map(|path| project::join(directory, path))
        .collect()
}

/// The keys of the scripts the classic script at `key` imports: those its
/// `.import` lines name, and those it reads through a module's.
pub(crate) fn imported_scripts(key: &str, source: &str, front: &Project) -> Vec<String> {
    let mut imports = Vec::new();
    with_imports(source, &directives(source), key, front, &mut imports);
    imports.into_iter().map(|import| import.key).collect()
}

/// A script's text with its `.pragma` and `.import` directives blank, which
/// are not JavaScript: every position stays where it was.
pub(crate) fn without_directives(source: &str) -> String {
    directives::blanked(source, &directives(source))
}

/// Where and why a script does not parse: 1-based line and column (in
/// characters), and the parser's message. None when it parses. `key` says
/// how it is read: a TypeScript module (`.ts`), an ECMAScript one (`.mjs`,
/// or a `.js` file written as one), or a script.
pub(crate) fn syntax_error(source: &str, key: &str) -> Option<(u32, u32, String)> {
    if module::is_lts(key) {
        let desugared = ljos_syntax::desugar(source);
        let error = desugared.diagnostics.first()?;
        let (line, column) = error.position(source);
        return Some((line as u32, column as u32, error.message.clone()));
    }
    let allocator = Allocator::default();
    let (offset, message) = if is_module(key) {
        let text = without_directives(source);
        let parsed = Parser::new(&allocator, &text, module::source_type()).parse();
        first_error(&parsed)?
    } else {
        javascript_error(&parse_javascript(&allocator, key, source))?
    };
    let (line, column) = ljos_syntax::position(source, offset);
    Some((
        u32::try_from(line).unwrap_or(u32::MAX),
        u32::try_from(column).unwrap_or(u32::MAX),
        message,
    ))
}

/// The first error of `parsed`, and where in the text it is.
fn first_error(parsed: &ParserReturn<'_>) -> Option<(u32, String)> {
    let error = parsed.diagnostics.first()?;
    let offset = error.labels.first().map_or(0, |label| label.offset());
    Some((offset, error.message.to_string()))
}

/// Why a JavaScript file, `parsed` as [`parse_javascript`] does, does not
/// run, and where. The first load of a file that imports it, a save of it
/// and `ljos check` all say this.
pub(crate) fn javascript_error(parsed: &ParserReturn<'_>) -> Option<(u32, String)> {
    let (offset, message) = first_error(parsed)?;
    Some((
        offset,
        format!("the script does not parse as JavaScript: {message}"),
    ))
}

/// The JavaScript file at `key`, a module or a script, as what runs it
/// reads it. Every position is that of `source`.
pub(crate) fn parse_javascript<'a>(
    allocator: &'a Allocator,
    key: &str,
    source: &str,
) -> ParserReturn<'a> {
    if module::is_javascript_module(key, source) {
        // A module has no directives: one is the error it is.
        let text = allocator.alloc_str(source);
        return Parser::new(allocator, text, SourceType::mjs()).parse();
    }
    let text = allocator.alloc_str(&without_directives(source));
    parse_script(allocator, text)
}

/// `text`, a JavaScript file a document imports, its directives taken out,
/// in the grammar it is loaded with: QML's, where a value may be cast.
/// Everything that reads such a file reads it here, so that none refuses
/// what runs. A file with a module's syntax is not one.
pub(crate) fn parse_script<'a>(allocator: &'a Allocator, text: &'a str) -> ParserReturn<'a> {
    Parser::new(allocator, text, SourceType::script()).parse_qml_script()
}

/// The names a script declares at its top level, in order.
fn declared(text: &str) -> Vec<String> {
    let allocator = Allocator::default();
    let parsed = parse_script(&allocator, text);
    let mut names: Vec<String> = Vec::new();
    let mut add = |name: &str| {
        if !names.iter().any(|n| n == name) {
            names.push(name.to_string());
        }
    };
    for statement in &parsed.program.body {
        match statement {
            Statement::FunctionDeclaration(f) => {
                if let Some(id) = &f.id {
                    add(id.name.as_str());
                }
            }
            Statement::ClassDeclaration(c) => {
                if let Some(id) = &c.id {
                    add(id.name.as_str());
                }
            }
            Statement::VariableDeclaration(d) => {
                for declarator in &d.declarations {
                    if let BindingPattern::BindingIdentifier(id) = &declarator.id {
                        add(id.name.as_str());
                    }
                }
            }
            _ => {}
        }
    }
    names
}

#[cfg(test)]
mod tests {
    use ljos_front::listed::{Script as Listed, Version};
    use ljos_front::project::Project;
    use ljos_ir::Script;

    use super::{Importer, Lowered, Read, Used, imported_scripts, standalone_module, syntax_error};

    /// As in a project whose modules list no scripts.
    fn lower(path: &str, key: &str, source: &str) -> Script {
        super::lower(path, key, source, &Project::default())
    }

    fn lower_for(path: &str, key: &str, source: &str, importer: Option<&dyn Importer>) -> Lowered {
        super::lower_for(path, key, source, &Project::default(), importer)
    }

    /// A module `Shop` whose `qmldir`, in `Shop`, lists `lines`: a name, a
    /// version of 1 and a file each.
    fn shop(lines: &[(&str, u16, &str)]) -> Project {
        let mut front = Project::default();
        let listed = lines.iter().map(|(name, minor, path)| Listed {
            name: (*name).to_string(),
            version: Some(Version {
                major: 1,
                minor: Some(*minor),
            }),
            path: format!("Shop/{path}"),
        });
        front.add_module_scripts("Shop", listed.collect());
        front
    }

    #[test]
    fn a_script_a_module_lists_is_read_through_the_name_of_its_import() {
        let front = shop(&[
            ("Prices", 0, "prices.js"),
            ("Rates", 0, "rates.js"),
            ("Prices", 1, "more.js"),
            ("Tax", 0, "tax.js"),
        ]);
        let read = |text: &str| {
            let text = format!(".import Shop as S\n{text}");
            imported_scripts("app/logic.js", &text, &front)
        };
        // The last line of a name, and the ones read alone.
        assert_eq!(
            read("function f() { return S.Prices.label(1) }"),
            ["Shop/more.js"]
        );
        assert_eq!(
            read("var a = S.Tax.of(1) + S.Prices.of(S.Tax.of(2))"),
            ["Shop/tax.js", "Shop/more.js"]
        );
        // A type of the module, one of the text's own, and none at all.
        assert!(read("var a = S.Badge.Low").is_empty());
        assert!(read("function f(S) { return S.Prices }").is_empty());
        assert!(read("var a = 1").is_empty());
        // Which one is known only as it runs.
        assert_eq!(read("function f(name) { return S[name] }").len(), 3);
        // Qt 6.11: not itself, in its own module's.
        let own = ".import Shop as S\nvar all = S.Rates || S.Tax";
        assert_eq!(
            imported_scripts("Shop/rates.js", own, &front),
            ["Shop/tax.js"]
        );
    }

    #[test]
    fn a_script_compares_where_typescript_has_type_arguments() {
        for text in [
            "a < b > (c)",
            "a < b > `0`",
            "new A < b > (c)",
            "[a < b, c > (a)]",
            "f(a < b, c > (a))",
        ] {
            let whole = format!("function f(a, b, c, A) {{ return {text} }}\n");
            let made = lower("logic.js", "logic.js", &whole).source;
            assert!(made.contains(text), "{text}: {made}");
        }
        // Both sides are read, the module's script among them.
        let front = shop(&[("Prices", 0, "prices.js")]);
        let read = ".import Shop as S\nfunction f(a, c) { return a < S.Prices.low > (c) }";
        assert_eq!(
            imported_scripts("app/logic.js", read, &front),
            ["Shop/prices.js"]
        );
    }

    #[test]
    fn the_scripts_read_through_a_module_are_handed_over_with_its_types() {
        let front = shop(&[("Prices", 0, "prices.js")]);
        let text = ".import \"units.js\" as Units\n.import Shop as S\n\
            function f() { return S.Prices.label(Units.one) }\n";
        let made = super::lower("logic.js", "app/logic.js", text, &front);
        let line = "const S = __ljos_module(\"Shop\", \
            { get Prices() { return __ljos_imports[1]; } });";
        assert!(made.source.contains(line), "{}", made.source);
        let imports: Vec<(&str, &str)> = (made.imports.iter())
            .map(|import| (import.path.as_str(), import.key.as_str()))
            .collect();
        assert_eq!(
            imports,
            [
                ("units.js", "app/units.js"),
                ("../Shop/prices.js", "Shop/prices.js")
            ]
        );
    }

    /// The text a script nothing but the runtime answers for runs as.
    fn in_context(text: &str, scoped: bool) -> String {
        super::in_context(text, scoped, None).text
    }

    #[test]
    fn an_mjs_file_is_lowered_as_a_module() {
        let made = lower(
            "clock.mjs",
            "clock.mjs",
            "export function now() { return 1 }\nconst hidden = 2\n",
        );
        assert!(made.library, "{}", made.source);
        assert!(!made.source.contains("export "), "{}", made.source);
        assert!(made.source.contains("get now()"), "{}", made.source);
        assert!(!made.source.contains("get hidden()"), "{}", made.source);
    }

    #[test]
    fn a_js_file_that_imports_or_exports_is_lowered_as_a_module() {
        let made = lower(
            "clock.js",
            "clock.js",
            "import { feet } from \"./units.js\"\nexport function now() { return feet }\nconst hidden = 2\n",
        );
        assert!(made.library, "{}", made.source);
        assert!(made.source.contains("get now()"), "{}", made.source);
        assert!(!made.source.contains("get hidden()"), "{}", made.source);
        // Only naming the words leaves it the classic script it is.
        let made = lower(
            "page.js",
            "page.js",
            "var export_ = \"import\"\nfunction f() { return export_ }\n",
        );
        assert!(!made.library, "{}", made.source);
    }

    #[test]
    fn a_module_that_awaits_at_its_top_level_is_an_async_function() {
        let text =
            "export const here = import.meta.url\nexport const a = await Promise.resolve(1)\n";
        let made = lower("ready.mjs", "ready.mjs", text);
        assert!(made.library, "{}", made.source);
        assert!(
            made.source
                .starts_with("(async function (__ljos_url, __ljos_imports) {"),
            "{}",
            made.source
        );
        assert!(made.source.contains("__ljos_meta = "), "{}", made.source);
        // The object is made on the first line, so the file's lines stay.
        assert!(
            made.source
                .lines()
                .nth(1)
                .is_some_and(|l| l.contains("await Promise.resolve(1)")),
            "{}",
            made.source
        );
        let made = standalone_module("ready.ts", text, &[]).expect("erases");
        assert!(
            made.source
                .starts_with("(async function (__ljos_imports, __ljos_url) {"),
            "{}",
            made.source
        );
        // One that does not await stays a plain function.
        let made = lower(
            "plain.mjs",
            "plain.mjs",
            "export async function f() { await 0 }\n",
        );
        assert!(made.source.starts_with("(function "), "{}", made.source);
        assert!(!made.source.contains("__ljos_meta"), "{}", made.source);
    }

    #[test]
    fn a_value_type_read_into_a_variable_is_written_back() {
        let text = "function grow(o) {\n  var f = o.font; f.pixelSize = 31\n}\n";
        for scoped in [false, true] {
            let made = in_context(text, scoped);
            assert!(made.contains("__ljos_place(o, \"font\")"), "{made}");
            assert!(made.contains("__ljos_vp(f, f$ljos,"), "{made}");
            assert_eq!(made.lines().count(), text.lines().count(), "{made}");
            let text =
                "function grow(o) {\n  const f = o.font\n  const g = f; g.pixelSize = 31\n}\n";
            let made = in_context(text, scoped);
            assert!(
                made.contains("g$ljos = __ljos_placeOf(f, f$ljos), g = g$ljos.v"),
                "{made}"
            );
            assert!(made.contains("__ljos_vp(g, g$ljos,"), "{made}");
            assert_eq!(made.lines().count(), text.lines().count(), "{made}");
        }
        let made = in_context("function bold(o) { o.font.bold = true }", false);
        assert!(
            made.contains("__ljos_vt(o.font, \"bold\")") || made.contains("__ljos_vt(o, \"font\")"),
            "{made}"
        );
    }

    #[test]
    fn a_name_of_the_document_is_read_through_its_scope() {
        let text = "var n = 1\nfunction f(a) { label.text = a; count++; return typeof nope + Math.max(n, width) + ({ root }).root }\n";
        let made = in_context(text, true);
        assert!(
            made.contains("__ljos_vt(__ljos_scope, \"label\").text = a"),
            "{made}"
        );
        assert!(made.contains("__ljos_scope.count++"), "{made}");
        assert!(
            made.contains("(\"nope\" in __ljos_scope ? __ljos_scope.nope : undefined)"),
            "{made}"
        );
        assert!(made.contains("Math.max(n, __ljos_scope.width)"), "{made}");
        assert!(made.contains("{ root: __ljos_scope.root }"), "{made}");
        assert_eq!(made.lines().count(), text.lines().count(), "{made}");
        // A library sees no document.
        assert!(!in_context(text, false).contains("__ljos_scope"));
    }

    #[test]
    fn a_cast_reads_its_type_as_any_other_name() {
        let text = "function f(o) { return (o as Text) ?? (o as\n Q.Item) }\n";
        let made = in_context(text, true);
        assert!(made.contains("__ljos_as(o, __ljos_scope.Text)"), "{made}");
        assert!(made.contains("__ljos_scope.Q.Item)"), "{made}");
        assert_eq!(made.lines().count(), text.lines().count(), "{made}");
        // A library is given no types: the bare name throws.
        let made = in_context(text, false);
        assert!(made.contains("__ljos_as(o, Text)"), "{made}");
    }

    /// A file that imports `Button`, `Layout` and `Request`, and a module
    /// as `C`, with a `Map` of the project's own.
    struct Page;

    impl Importer for Page {
        fn has(&self, name: &str) -> bool {
            ["Button", "Layout", "Request", "C", "Map"].contains(&name)
        }

        fn shadows_global(&self, name: &str) -> bool {
            name == "Map"
        }

        fn attaching(&self, path: &[&str]) -> Option<(String, String)> {
            (path.last() == Some(&"Layout") && (path.len() == 1 || path[0] == "C"))
                .then(|| ("QtQuick.Layouts".into(), "Layout".into()))
        }
    }

    fn read(name: &str, used: Used) -> Read {
        Read {
            name: name.into(),
            used,
        }
    }

    #[test]
    fn a_name_of_the_importers_is_read_through_the_scope() {
        let reads = |text: &str| lower_for("a.js", "a.js", text, Some(&Page)).reads;
        let made = lower_for(
            "a.js",
            "a.js",
            "function f(o) { return o instanceof Button || new Request(o) }",
            Some(&Page),
        );
        let text = &made.script.source;
        assert!(text.contains("instanceof __ljos_scope.Button"), "{text}");
        assert!(text.contains("new __ljos_scope.Request(o)"), "{text}");
        assert_eq!(
            made.reads
                .iter()
                .map(|read| read.name.as_str())
                .collect::<Vec<_>>(),
            ["Button", "Request"]
        );
        for written in ["C.Button", "C[\"Button\"]"] {
            assert_eq!(
                reads(&format!(
                    "function f(o) {{ return o instanceof {written} }}"
                )),
                [read("C", Used::Member("Button".into()))],
                "{written}"
            );
        }
        assert_eq!(
            reads("function f() { return typeof C }"),
            [read("C", Used::Asked)]
        );
        for whole in ["C[name]", "g(C)", "({ C })"] {
            assert_eq!(
                reads(&format!("function f(g, name) {{ return {whole} }}")),
                [read("C", Used::Whole)],
                "{whole}"
            );
        }
        // The script's own name is its own.
        assert_eq!(reads("function f(Button) { return Button }"), []);
        assert_eq!(reads("function f(o) { return o.Button }"), []);
    }

    #[test]
    fn a_type_of_the_projects_comes_before_the_global_of_its_name() {
        let text = "function f(o) { return o instanceof Map || new Set(o) }";
        let made = lower_for("a.js", "a.js", text, Some(&Page));
        let source = &made.script.source;
        assert!(source.contains("instanceof __ljos_scope.Map"), "{source}");
        assert!(source.contains("new Set(o)"), "{source}");
        assert_eq!(made.reads, [read("Map", Used::Asked)]);
        // A library has no importer to read it of.
        let library = format!(".pragma library\n{text}");
        let made = lower_for("a.js", "a.js", &library, Some(&Page));
        let source = &made.script.source;
        assert!(source.contains("instanceof Map"), "{source}");
        assert_eq!(made.reads, []);
    }

    #[test]
    fn what_a_type_attached_is_read_off_the_object() {
        let lowered = |text: &str| lower_for("a.js", "a.js", text, Some(&Page));
        let made = lowered("function f(o) { return o.box.Layout.row }");
        let text = &made.script.source;
        assert!(!text.contains("o.box.Layout"), "{text}");
        assert!(text.contains("o.box"), "{text}");
        assert_eq!(made.reads, [read("Layout", Used::Asked)]);

        let made = lowered("function f(o) { return o.box.C.Layout.row }");
        assert!(
            !made.script.source.contains(".C."),
            "{}",
            made.script.source
        );
        assert_eq!(made.reads, [read("C", Used::Member("Layout".into()))]);

        let simple = lowered("function* f(o) { yield o.box.Layout.row }");
        assert!(simple.yields.is_empty(), "{:?}", simple.yields);
        let text = "function* f(o) {\n  return o?.g(yield 1).Layout.row\n}";
        assert_eq!(lowered(text).yields.len(), 1);
    }

    #[test]
    fn a_script_with_imports_of_its_own_and_a_library_take_none_of_the_importers() {
        let body = "function f(o) { return o instanceof Button || o.Layout.row }";
        for head in [
            ".pragma library",
            ".import QtQuick as Q",
            ".import \"b.js\" as B",
        ] {
            let made = lower_for("a.js", "a.js", &format!("{head}\n{body}"), Some(&Page));
            assert_eq!(made.reads, [], "{head}");
            assert!(made.script.source.contains("o.Layout.row"), "{head}");
        }
        let made = lower_for("a.mjs", "a.mjs", &format!("export {body}"), Some(&Page));
        assert_eq!(made.reads, []);
        // One that is no script's importer is asked of nothing.
        let made = lower("a.js", "a.js", body);
        assert!(made.source.contains("o.Layout.row"), "{}", made.source);
    }

    #[test]
    fn the_last_import_under_a_name_is_the_one_it_names() {
        let made = lower(
            "a.js",
            "a.js",
            ".import \"b.js\" as B\n.import \"c.js\" as B\nfunction f() { return B.x }",
        );
        assert_eq!(made.source.matches(" B =").count(), 1, "{}", made.source);
        assert!(
            syntax_error(
                ".import \"b.js\" as B\n.import \"c.js\" as B\nfunction f() {}",
                "a.js"
            )
            .is_none()
        );
    }

    #[test]
    fn a_script_that_does_not_parse_says_where() {
        let (line, column, _) = syntax_error("let a = 1\nfunction f(n) { return n * }\n", "a.js")
            .expect("does not parse");
        assert_eq!((line, column), (2, 28));
        assert_eq!(
            syntax_error(".pragma library\nfunction f() {}\n", "a.js"),
            None
        );
        assert_eq!(syntax_error("export function f() {}\n", "a.mjs"), None);
        // A `.js` file that exports is a module, so `export` is no error in it.
        assert_eq!(syntax_error("export function f() {}\n", "a.js"), None);
        assert!(syntax_error("export function f() {\n", "a.js").is_some());
        assert_eq!(
            syntax_error(
                "export function f(n: number): number { return n }\n",
                "a.ts"
            ),
            None
        );
    }

    // What a load runs, a save takes; the rest of TypeScript is refused, as
    // Qt refuses it.
    #[test]
    fn a_script_may_cast_and_write_no_other_typescript() {
        for cast in [
            "function f(a) { return a as Text }\n",
            "function f(a) { return a\n  as Text }\n",
            ".pragma library\nfunction f(a) { return (a as Text).text }\n",
        ] {
            assert_eq!(syntax_error(cast, "a.js"), None, "{cast}");
        }
        for typed in [
            "function f(a: Text) {}\n",
            "interface Held { text: string }\n",
            "function f(a) { return a satisfies Text }\n",
        ] {
            assert!(syntax_error(typed, "a.js").is_some(), "{typed}");
        }
    }
}
