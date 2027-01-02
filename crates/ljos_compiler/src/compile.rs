//! One file, from its QML tree to [`CompiledFile`].
//!
//! The walk follows the front end's [`Tree`]: every object of the tree is an
//! [`ObjectDef`] of the component (context) the tree puts it in, in the same
//! order. A value that is the same every time it is read becomes a
//! [`Literal`]; anything else becomes a function of the file's module, whose
//! parameters are what its free names resolve to (tier 0, then tier 2 of
//! ARCHITECTURE.md §5.4).

use std::collections::{HashMap, HashSet, VecDeque};

use ljos_front::{
    AnyOracle, AnyType, Special, TypeOracle,
    names::{self, Names, Resolution, Target},
    paths::{End, Lack},
    project::{SingletonLine, Source, join},
    scope::{Tree, alias_target, handled, is_group},
    types::{Found, Kind, Lookup, Member, Origin, Types, component_name},
};
use ljos_ir::*;
use ljos_syntax::{
    Allocator, GetSpan, JsText as _, Span,
    ast::{
        LjosBindingValue, LjosDocument, LjosImportSource, LjosMember, LjosObject,
        LjosPropertyDeclaration, LjosQualifiedName,
    },
    js::{Expression, Function, ObjectPropertyKind, UnaryOperator},
    key_name,
};
use oxc_allocator::ArenaVec;

use crate::{
    Code, Compiled, Diagnostic, Project, Severity,
    attached::YIELDS_IN_CHAIN,
    js::{self, ArgValue, Form},
    oracle::{Held, Written, is_color},
};

mod check;
pub(crate) use check::{JavaScript, read_javascript, scripts_are_javascript};
mod doc_comments;
mod expressions;
pub(crate) mod parents;
pub(crate) mod routes;
mod statics;

/// Compiles the file `key` of the project.
///
/// A file with errors still compiles, as far as it can: what did not parse is
/// left out and what is unknown is marked so, and the errors come with the
/// result. Only a file the parser gave up on is an `Err`.
pub fn compile_file(project: &Project, key: &str) -> Result<Compiled, Vec<Diagnostic>> {
    let mut compiled = compile_alone(project, key);
    let diagnostics = match &mut compiled {
        Ok(compiled) => &mut compiled.diagnostics,
        Err(diagnostics) => diagnostics,
    };
    // A file of Ljós's API imports no Qt module, so a Qt type Ljós calls
    // otherwise is fixed by writing Ljós's name, which the file is told.
    if project.dialect(key) == Dialect::Ljos {
        for d in diagnostics.iter_mut() {
            if d.code == Code::UnknownType
                && let Some(name) = ljos_name_of(&d.message)
            {
                d.message = format!("{}; Ljós calls this `{name}`", d.message);
            }
        }
    }
    if let Some(note) = project.native_note() {
        for d in diagnostics {
            if matches!(d.code, Code::UnknownType | Code::UnresolvedName) {
                d.message = format!("{}; {note}", d.message);
            }
        }
    }
    compiled
}

/// What is said of `{written}.{old}`, where `written` names Material's
/// attached type `ty` (Material itself, or the object it attaches) and
/// `old` is one of its members that is `Appearance`'s now, which every
/// look has. Material's keeps it for a release, so that an app moves file
/// by file. A binding and a script's write are both told. `receiver` is
/// what `Material` is read from, if anything: `M` of `M.Material`, `p` of
/// `p.Material` and of `(p.Material)`, as written; `Appearance` is read
/// from it too.
fn renamed_member(
    oracle: &AnyOracle,
    ty: AnyType,
    written: &str,
    receiver: Option<&str>,
    old: &str,
) -> Option<String> {
    const MATERIAL: (&str, &str) = ("Ljos.Controls.Material", "Material");
    const RENAMED: [(&str, &str); 4] = [
        ("dark", "dark"),
        ("seed", "accent"),
        ("surface", "surface"),
        ("onSurface", "onSurface"),
    ];
    let (_, new) = RENAMED.iter().find(|(o, _)| *o == old)?;
    // A binding names the type, `Material.dark: …`; a script reads the
    // object it attaches, `p.Material`, whose type is the attached one.
    let material = oracle.module_type(MATERIAL.0, MATERIAL.1)?;
    if ty != material && oracle.attached(material) != Some(ty) {
        return None;
    }
    // `M.Material` under `import … as M` is `M.Appearance`, and
    // `p.Material` is `p.Appearance`.
    let new_at = match receiver {
        Some(before) => format!("{before}.Appearance"),
        None => "Appearance".to_owned(),
    };
    Some(format!(
        "`{written}.{old}` is `{new_at}.{new}` now, which every look of Ljos.Controls has: \
         write that; `{written}.{old}` goes in a later release"
    ))
}

/// Ljós's name for the Qt type an `unknown-type` message starts with
/// (`` `HoverHandler` is not… ``, `` `Ui.MouseArea` is not… ``), as
/// `ljos migrate` renames it. A name that is Ljós's for another type
/// (`Drag`, Qt's attached drag and Ljós's DragHandler) is left alone: the
/// file may well mean Ljós's.
fn ljos_name_of(message: &str) -> Option<&'static str> {
    let written = message.strip_prefix('`')?.split('`').next()?;
    let name = written.rsplit('.').next()?;
    let renames = qml_compat::type_renames;
    if renames().any(|(_, new)| *new == name) {
        return None;
    }
    renames().find(|(old, _)| *old == name).map(|(_, new)| *new)
}

/// What the file's extension says of what it is written in
/// (docs/DIALECT.md §4.23): a `.ljos` file imports no Qt module Ljós's API
/// takes the place of, and a `.qml` file is one Qt's tools can read.
/// `lowered` places a span of the lowered text, `written` one of the file.
fn extension_findings(
    dialect: Dialect,
    key: &str,
    document: &LjosDocument<'_>,
    uses: &[Span],
    lowered: impl Fn(Span) -> SourceSpan,
    written: impl Fn(Span) -> SourceSpan,
) -> Vec<Diagnostic> {
    let name = key.rsplit('/').next().unwrap_or(key);
    let mut found = Vec::new();
    match dialect {
        Dialect::Ljos => {
            // A script imported for its effect alone: shaking a build
            // (note 14) leaves out a module no file reads a name of, so an
            // import that names nothing would be an import of nothing.
            for import in &document.imports {
                let LjosImportSource::Path(path) = &import.source else {
                    continue;
                };
                if !import.lowered && import.alias.is_none() && ljos_front::project::is_script(path)
                {
                    found.push(Diagnostic::error(
                        Code::LjosImportNames,
                        "an import of a `.ljos` file names what it brings",
                        lowered(import.span),
                    ));
                }
            }
            for import in &document.module_imports {
                if import.namespace.is_none() && import.names.is_empty() {
                    found.push(Diagnostic::error(
                        Code::LjosImportNames,
                        "an import of a `.ljos` file names what it brings",
                        lowered(import.span),
                    ));
                }
            }
            for import in &document.imports {
                let LjosImportSource::Module(uri) = &import.source else {
                    continue;
                };
                let uri = uri.to_string();
                if let Some(ours) = qml_compat::ljos_module_for(&uri) {
                    found.push(Diagnostic::error(
                        Code::LjosQtImport,
                        format!(
                            "a `.ljos` file is written in Ljós's API, which takes the place of \
                             `{uri}`; import `{ours}`, or name the file `{name}.qml`"
                        ),
                        lowered(import.span),
                    ));
                }
            }
        }
        Dialect::Qml => {
            let rename = format!("rename `{name}.qml` to `{name}.ljos`");
            // TC39's imports, `export component` and a file of components
            // are Ljós's; Qt's tools read none of them.
            let exported = document
                .root
                .members
                .iter()
                .find_map(|member| match member {
                    LjosMember::InlineComponent(component) => component.export,
                    _ => None,
                });
            let tc39 = document
                .module_imports
                .first()
                .map(|import| ("TC39's `import … from`", import.span))
                .or(exported.map(|at| ("`export component`", at)))
                .or(document
                    .rootless
                    .then_some(("a file of components with no root", document.root.span)));
            if let Some((what, at)) = tc39 {
                found.push(Diagnostic::error(
                    Code::QmlLjosSyntax,
                    format!(
                        "{what} is Ljós's, which Qt's tools cannot read in a `.qml` file; \
                         {rename}"
                    ),
                    lowered(at),
                ));
            }
            if let Some(import) = document.imports.iter().find(|import| {
                matches!(&import.source, LjosImportSource::Module(uri)
                    if uri.to_string() == check::MODULE)
            }) {
                found.push(Diagnostic::error(
                    Code::QmlLjosSyntax,
                    format!(
                        "`import Ljos.Ui` is Ljós's API, which Qt's tools cannot read in a \
                         `.qml` file; {rename}"
                    ),
                    lowered(import.span),
                ));
            } else if let Some(&keyword) = uses.first() {
                let at = written(keyword);
                found.push(Diagnostic::error(
                    Code::QmlLjosSyntax,
                    format!(
                        "this is Ljós syntax, which Qt's tools cannot read in a `.qml` file; \
                         {rename}"
                    ),
                    at,
                ));
            }
        }
    }
    found
}

fn compile_alone(project: &Project, key: &str) -> Result<Compiled, Vec<Diagnostic>> {
    let Some(source) = project.source(key) else {
        return Err(vec![Diagnostic::error(
            Code::NotInProject,
            format!("`{key}` is not a file of the project"),
            SourceSpan::default(),
        )]);
    };
    let allocator = Allocator::default();
    // `match` and `is` are compiled as the scripts they stand for, and
    // every finding is put back where the file has it.
    let ljos_syntax::Lowered {
        text,
        mut parsed,
        map,
        uses,
    } = ljos_syntax::parse_lowered_as(&allocator, source, project.scripts_read_as(key));
    let lines = Lines::lowered(source, map);
    // The parser's own findings are at the file's offsets already.
    let mut diagnostics: Vec<Diagnostic> = parsed
        .diagnostics
        .iter()
        .map(|d| Diagnostic::error(Code::Syntax, d.message.clone(), lines.at(source, d.span)))
        .collect();
    if parsed.panicked {
        if diagnostics.is_empty() {
            diagnostics.push(Diagnostic::error(
                Code::Syntax,
                "the file could not be parsed",
                SourceSpan::default(),
            ));
        }
        return Err(diagnostics);
    }
    // Said before what follows from it, that its type is not known.
    diagnostics.extend(unread_shaders(project, key, &parsed.document, |span| {
        lines.span(source, span)
    }));
    let types = Types::new(&project.front, &project.oracle, key);
    // The extension says the mode (docs/DIALECT.md §4.23), or the compat
    // pass, whose lowered text is Ljós's API; what the file imports never
    // does.
    let ljos_ui = project.in_ljos_api(key);
    if !project.lowered(key) {
        diagnostics.extend(extension_findings(
            project.dialect(key),
            key,
            &parsed.document,
            &uses,
            |span| lines.span(source, span),
            |span| lines.at(source, span),
        ));
    }
    diagnostics.extend(unlisted_singleton(project, key, &parsed.document, |span| {
        lines.span(source, span)
    }));
    // DECISION: descriptions are read from a `.ljos` file as written; the
    // compat pass's text and a `.qml` file keep their comments as comments.
    let docs = if project.dialect(key) == Dialect::Ljos && !project.lowered(key) {
        let (docs, found) = doc_comments::read(text, &parsed.document, &parsed.comments, |span| {
            lines.span(source, span)
        });
        diagnostics.extend(found);
        docs
    } else {
        Docs::default()
    };
    let mut errors = Vec::new();
    let mut tree = Tree::analyze(&parsed.document, types, &mut errors);
    if ljos_ui && !tree.named_templates.is_empty() {
        // `component: Page` is a template of a `Page` with nothing in it, so
        // it is written as one and the file is read again.
        let named = std::mem::take(&mut tree.named_templates);
        drop(tree);
        name_templates_in(&allocator, &mut parsed.document, &named);
        errors.clear();
        tree = Tree::analyze(&parsed.document, types, &mut errors);
    }
    diagnostics.extend(errors.into_iter().map(|e| {
        let code = Code::from(e.code);
        let span = lines.span(source, e.span);
        // The file beside wins, as Qt's directory does: the file
        // runs, and is told what it hides.
        if code == Code::PreludeShadow {
            Diagnostic::warning(code, e.message, span)
        } else {
            Diagnostic::error(code, e.message, span)
        }
    }));
    let mut compiler = Compiler::new(project, key, source, text, lines, types, &tree);
    compiler.diagnostics = diagnostics;
    // A file the compat pass lowered says its scripts are JavaScript, and
    // so does one `ljos migrate` wrote: the same text compiles the same.
    compiler.ljos_ui = ljos_ui;
    compiler.dialect = compiler.ljos_ui && !check::scripts_are_javascript(&parsed.document);
    if !compiler.dialect {
        let says =
            |on, off| ljos_syntax::pragma_sets(&parsed.document, "ValueTypeBehavior", on, off);
        compiler.casts = js::As::Cast;
        compiler.addressable = says("Addressable", "Inaddressable");
        compiler.assertable = says("Assertable", "Inassertable");
    }
    if let Some(context) = ljos_syntax::translator(&parsed.document) {
        compiler.context = context.to_string();
    }
    compiler.collect_enums(&parsed.document.root, None);
    compiler.object(&parsed.document.root, None);
    routes::check(&mut compiler, &parsed.document);
    // A module is Ljós code whichever file imports it, so it is checked
    // for a file in Qt's QML too, whose own scripts are not.
    let modules = check::modules(&allocator, project, key, &parsed.document, compiler.dialect);
    if compiler.dialect {
        check::document(&mut compiler, &parsed.document, &modules);
    } else if !modules.is_empty() || check::writes_worker(&parsed.document) {
        check::modules_only(&mut compiler, Some(&parsed.document), &modules);
    }
    check::javascript(&mut compiler, &parsed.document);
    let mut compiled = compiler.finish(&parsed.document);
    compiled.file.docs = docs;
    Ok(compiled)
}

/// The warning of a `.qml` file that says `pragma Singleton` where no
/// `qmldir` lists it as one.
///
/// DECISION: it is an object all the same. In Qt it is one only by that
/// line, and without it each name read off it is undefined, which no
/// program is written for.
fn unlisted_singleton(
    project: &Project,
    key: &str,
    document: &LjosDocument<'_>,
    at: impl Fn(Span) -> SourceSpan,
) -> Option<Diagnostic> {
    let line = project.front.singleton_line(key);
    if project.dialect(key) != Dialect::Qml || line == SingletonLine::There {
        return None;
    }
    let pragma = (document.pragmas.iter()).find(|pragma| pragma.name == "Singleton")?;
    let file = key.rsplit('/').next().unwrap_or(key);
    let (name, add) = match line {
        // Another line would name another type, and leave this one as it is.
        SingletonLine::Plain { dir, name } => (
            name,
            format!(
                "start the line of {name} in {} with the word `singleton`",
                join(dir, "qmldir")
            ),
        ),
        SingletonLine::There | SingletonLine::None => {
            let name = component_name(key);
            (
                name,
                format!(
                    "add the line `singleton {name} 1.0 {file}.qml` to the qmldir beside it, \
                     unless the program registers it"
                ),
            )
        }
    };
    let message = format!(
        "no qmldir says {file}.qml is a singleton, so in Qt {name} has no object and what is \
         read off it is undefined: {add}"
    );
    Some(Diagnostic::warning(
        Code::UnlistedSingleton,
        message,
        at(pragma.span),
    ))
}

/// The modules of `project` at `keys`, each checked as the file that
/// imports it checks it, whether or not one does.
pub fn check_modules(project: &Project, keys: &[String]) -> Vec<crate::CheckedModule> {
    // The checker reads a module through a file that reaches it: here, one
    // at the project's root with nothing in it but their imports.
    let key = "";
    let source: String = keys
        .iter()
        .enumerate()
        .map(|(i, module)| format!("import \"{module}\" as M{i}\n"))
        .chain(std::iter::once("QtObject {}\n".to_string()))
        .collect();
    let allocator = Allocator::default();
    let source = allocator.alloc_str(&source);
    let ljos_syntax::Lowered {
        text, parsed, map, ..
    } = ljos_syntax::parse_lowered(&allocator, source);
    if parsed.panicked {
        return Vec::new();
    }
    let types = Types::new(&project.front, &project.oracle, key);
    let tree = Tree::analyze(&parsed.document, types, &mut Vec::new());
    let lines = Lines::lowered(source, map);
    let mut compiler = Compiler::new(project, key, source, text, lines, types, &tree);
    let modules = check::modules(&allocator, project, key, &parsed.document, false);
    check::modules_only(&mut compiler, None, &modules);
    compiler
        .modules
        .into_iter()
        .filter(|module| keys.contains(&module.key))
        .collect()
}

/// Writes each binding of `named` (`component: Page`), the spans a
/// `Tree` of a Ljos.Ui file gives as its `named_templates`, as the object
/// it stands for (`component: Page {}`). Whatever reads such a file as
/// the compiler does analyses it again after this, so TypeScript and the
/// checker see a template, not a name with no value.
pub fn name_templates_in<'a>(
    allocator: &'a Allocator,
    document: &mut LjosDocument<'a>,
    named: &[Span],
) {
    name_templates(allocator, &mut document.root, named);
}

/// Writes each binding of `named` (`component: Page`) as the object it
/// stands for (`component: Page {}`), in `object` and what is in it.
fn name_templates<'a>(allocator: &'a Allocator, object: &mut LjosObject<'a>, named: &[Span]) {
    for member in object.members.iter_mut() {
        let (span, value) = match member {
            LjosMember::Object(child) => {
                name_templates(allocator, child, named);
                continue;
            }
            LjosMember::InlineComponent(inline) => {
                name_templates(allocator, &mut inline.object, named);
                continue;
            }
            LjosMember::Binding(binding) => (binding.span, &mut binding.value),
            LjosMember::Property(LjosPropertyDeclaration {
                span,
                value: Some(value),
                ..
            }) => (*span, value),
            _ => continue,
        };
        match value {
            LjosBindingValue::Object(child) => name_templates(allocator, child, named),
            LjosBindingValue::Objects(children) => {
                for child in children.iter_mut() {
                    name_templates(allocator, child, named);
                }
            }
            LjosBindingValue::Expression(expression) if named.contains(&span) => {
                let expression_span = expression.span();
                let Some(path) = dotted(expression) else {
                    continue;
                };
                let mut parts = ArenaVec::new_in(&allocator);
                parts.extend(path);
                *value = LjosBindingValue::Object(LjosObject {
                    span: expression_span,
                    type_name: LjosQualifiedName {
                        span: expression_span,
                        parts,
                    },
                    on: None,
                    members: ArenaVec::new_in(&allocator),
                });
            }
            _ => {}
        }
    }
}

/// The names of `a.B.C`, as the source has them.
fn dotted<'a>(expression: &Expression<'a>) -> Option<Vec<&'a str>> {
    match expression {
        Expression::Identifier(id) => Some(vec![id.name.as_str()]),
        Expression::StaticMemberExpression(member) => {
            let mut path = dotted(&member.object)?;
            path.push(member.property.name.as_str());
            Some(path)
        }
        _ => None,
    }
}

/// Byte offsets to lines and columns.
struct Lines {
    starts: Vec<u32>,
    /// The lowered text's offsets to the source's.
    map: ljos_syntax::SpanMap,
}

impl Lines {
    fn new(source: &str) -> Self {
        Self::lowered(source, ljos_syntax::SpanMap::identity(source.len() as u32))
    }

    /// The lines of `source`, read through the text `map` lowered it to.
    fn lowered(source: &str, map: ljos_syntax::SpanMap) -> Self {
        let starts = std::iter::once(0)
            .chain(
                source
                    .bytes()
                    .enumerate()
                    .filter(|(_, b)| *b == b'\n')
                    .map(|(i, _)| i as u32 + 1),
            )
            .collect();
        Self { starts, map }
    }

    /// Where `span` of the lowered text is in `source`.
    fn span(&self, source: &str, span: Span) -> SourceSpan {
        self.at(source, self.map.span(span))
    }

    /// Where `span` of `source` itself is.
    fn at(&self, source: &str, span: Span) -> SourceSpan {
        let start = (span.start as usize).min(source.len()) as u32;
        let line = self.starts.partition_point(|s| *s <= start);
        let line_start = self.starts[line - 1] as usize;
        let mut end = start as usize;
        while !source.is_char_boundary(end) {
            end -= 1;
        }
        let column = source[line_start..end].chars().count() + 1;
        SourceSpan {
            start: span.start,
            end: span.end,
            line: line as u32,
            column: column as u32,
        }
    }
}

/// An enum a component of the file declares: its inline component (None
/// for the file's own), its name and its keys.
type FileEnum = (Option<String>, String, Vec<(String, i64)>);

/// The enum a member holds a key of.
struct HeldEnum<T> {
    /// The type that has the enum.
    ty: T,
    name: String,
    /// The member is an alias of the property that holds it.
    is_aliased: bool,
}

/// Where a member's name puts it.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Slot {
    Own,
    /// `anchors.left`: the group's path.
    Group(Vec<String>),
    /// `Keys.onPressed`: the type's parts, `["Keys"]` or `["C", "Layout"]`.
    Attached(Vec<String>),
}

/// What a free name becomes in a function.
#[derive(Debug, Clone)]
struct Plan {
    resolved: Resolved,
    param: Option<Param>,
    /// The name is read through this parameter: `width` is `$scope.width`.
    rewrite: Option<String>,
    /// The name, and this many of the members read off it, are this
    /// parameter: `Layout` of `Layout.row` and `L.Layout` of `L.Layout.row`
    /// are what the type attached to the scope object.
    replace: Option<(String, usize)>,
}

struct Compiler<'t, 'a, 'p> {
    project: &'p Project,
    key: &'p str,
    /// The file as written, for where a finding is.
    original: &'a str,
    /// The file with `match` and `is` lowered, which is what is compiled
    /// and what every span of the tree is an offset of.
    source: &'a str,
    /// How many `$`s a name the compiler adds to the file's scripts starts
    /// with (`$import0`): one more than any name of the file has.
    dollars: usize,
    lines: Lines,
    types: Types<'p, AnyOracle>,
    tree: &'t Tree<'a, AnyType>,
    names: Names<'t, 'a, 'p, AnyOracle>,
    /// Each object of the tree, as an object of a component.
    place: Vec<ObjRef>,
    components: Vec<ComponentDef>,
    /// For a template, the object it is written in and the property.
    templates: Vec<Option<(ObjRef, String)>>,
    /// How many objects of a type a parent has with neither id nor name.
    typed: HashMap<(CompIdx, Option<ObjIdx>, String), u32>,
    exprs: Vec<Binding>,
    functions: Vec<(JsFunction, String)>,
    /// [`CompiledFile::through`], and which of them are there.
    through: Vec<ThroughPlace>,
    noted: HashSet<(ObjRef, String)>,
    translations: Vec<Translatable>,
    diagnostics: Vec<Diagnostic>,
    /// `qsTr`'s context: the file's stem, or `pragma Translator`.
    context: String,
    /// Whether a script of the file calls `qsTr`, which then needs the
    /// context at run time.
    translates: bool,
    /// What of `Ljos.Core`'s the file's scripts name (`later`, `point`),
    /// which the module takes from the runtime.
    cores: std::collections::BTreeSet<String>,
    /// The members of `Ljos.Core` the file reads through the module's name.
    qualified_cores: std::collections::BTreeSet<String>,
    /// A script reads the name of an import that has `Qt` behind it by a
    /// key it works out.
    qt_behind: bool,
    /// What the file's scripts may read off an object as names of types.
    spelled: js::Spelled,
    /// The type a property is declared with, by object and name.
    declared: HashMap<(usize, String), String>,
    /// The enums of the file's components: inline name, enum, keys.
    enums: Vec<FileEnum>,
    /// The `Qt` global, for its enums.
    qt: Option<AnyType>,
    warned: HashSet<String>,
    /// The file is written in Ljós's API, and its scripts are checked
    /// ([`check`]).
    dialect: bool,
    /// What `as` is in the file's scripts.
    casts: js::As,
    /// `pragma ValueTypeBehavior: Addressable`: the file's scripts name the
    /// value types its imports bring (`v as int`).
    addressable: bool,
    /// `pragma ValueTypeBehavior: Assertable`: a cast to a value type makes
    /// no value of another.
    assertable: bool,
    /// The file imports `Ljos.Ui`, whatever its scripts are.
    ljos_ui: bool,
    /// The TypeScript modules the file reaches, checked.
    modules: Vec<crate::CheckedModule>,
    /// The names of a module the runtime builds part of that stand in,
    /// with the module and where each is written, beside the objects
    /// the tree has of them: a property's type, a type that attaches.
    stood_in: Vec<(String, StoodIn)>,
    /// The scripts the file's own expressions read by the names a `qmldir`
    /// lists them under, by the way to each from the file, and where the
    /// first read is.
    listed: Vec<(String, Span)>,
    /// [`Compiled::reads`].
    reads: Vec<crate::NameRead>,
}

impl<'t, 'a, 'p> Compiler<'t, 'a, 'p> {
    fn new(
        project: &'p Project,
        key: &'p str,
        original: &'a str,
        source: &'a str,
        lines: Lines,
        types: Types<'p, AnyOracle>,
        tree: &'t Tree<'a, AnyType>,
    ) -> Self {
        let mut counts = vec![0u32; tree.contexts.len()];
        let place = tree
            .objects
            .iter()
            .map(|object| {
                let context = object.context;
                let at = ObjRef {
                    component: CompIdx(context as u32),
                    object: ObjIdx(counts[context]),
                };
                counts[context] += 1;
                at
            })
            .collect();
        let components = counts
            .iter()
            .map(|count| ComponentDef {
                name: String::new(),
                id: String::new(),
                kind: ComponentKind::File,
                objects: vec![ObjectDef::default(); *count as usize],
                signature: ComponentSignature([0; 32]),
                ids: Vec::new(),
            })
            .collect();
        let oracle = &project.oracle;
        let qt = oracle
            .module_type("QtQml", "Qt")
            .or_else(|| oracle.module_type("QML", "Qt"));
        Self {
            project,
            key,
            original,
            source,
            dollars: oxc_parser::qml::sugar::dollars(source),
            lines,
            types,
            tree,
            names: Names { tree, types },
            place,
            templates: vec![None; tree.contexts.len()],
            components,
            typed: HashMap::new(),
            exprs: Vec::new(),
            functions: Vec::new(),
            through: Vec::new(),
            noted: HashSet::new(),
            translations: Vec::new(),
            diagnostics: Vec::new(),
            context: stem(key).to_string(),
            translates: false,
            cores: std::collections::BTreeSet::new(),
            qualified_cores: std::collections::BTreeSet::new(),
            qt_behind: false,
            spelled: js::Spelled::default(),
            declared: HashMap::new(),
            enums: Vec::new(),
            qt,
            warned: HashSet::new(),
            dialect: false,
            casts: js::As::Assertion,
            addressable: false,
            assertable: false,
            ljos_ui: false,
            modules: Vec::new(),
            stood_in: Vec::new(),
            listed: Vec::new(),
            reads: Vec::new(),
        }
    }

    fn span(&self, span: Span) -> SourceSpan {
        self.lines.span(self.original, span)
    }

    fn def_mut(&mut self, at: ObjRef) -> &mut ObjectDef {
        &mut self.components[at.component.index()].objects[at.object.index()]
    }

    /// Gives the object `index` of the tree the value `value` of `name`,
    /// as if written there, at `span`: what the checker writes from a
    /// script's types (an `McpTool`'s schemas).
    fn give(&mut self, index: usize, name: &str, value: Literal, span: Span) {
        let span = self.span(span);
        let at = self.place[index];
        self.def_mut(at).members.assignments.push(Assignment {
            name: name.to_string(),
            value,
            span,
        });
    }

    /// The enums the file declares, with their numbers: the front end's
    /// summary has their keys only.
    fn collect_enums(&mut self, object: &LjosObject<'a>, inline: Option<&str>) {
        for member in &object.members {
            match member {
                LjosMember::Enum(declaration) => self.enums.push((
                    inline.map(str::to_string),
                    declaration.name.name.to_string(),
                    declaration
                        .members
                        .iter()
                        .map(|m| (m.name.name.to_string(), m.value))
                        .collect(),
                )),
                LjosMember::InlineComponent(component) => {
                    self.collect_enums(&component.object, Some(component.name.name.as_str()));
                }
                LjosMember::Object(child) => self.collect_enums(child, inline),
                _ => {}
            }
        }
    }

    // ---- objects ----------------------------------------------------------

    /// Lowers an object and everything in it; its index in the tree.
    fn object(&mut self, object: &LjosObject<'a>, parent: Option<usize>) -> Option<usize> {
        let index = self.tree.index_of(object)?;
        let at = self.place[index];
        let ty = self.object_type(index);
        if let Some(arrangement) = parent.and_then(|p| self.arrangement(p)) {
            self.anchored(object, &arrangement, &[]);
        }
        if let Some(p) = parent.filter(|p| self.place[*p].component == at.component)
            && let Some(holder) = self.hostless(index, p)
        {
            // `Object` is what a file of Ljós's API calls the plainest holder.
            let article = if holder.starts_with(['A', 'E', 'I', 'O', 'U']) {
                "an"
            } else {
                "a"
            };
            self.diagnostics.push(Diagnostic::error(
                Code::ControllerHost,
                format!(
                    "a `Controller` acts on the item it is declared in, and {article} `{holder}` \
                     is not an item: declare it in one"
                ),
                self.span(object.type_name.span),
            ));
        }
        let parent = parent
            .map(|p| self.place[p])
            .filter(|p| p.component == at.component)
            .map(|p| p.object);
        let span = self.span(object.span);
        // The one object a singleton file is cannot be made again, the
        // project's or a module's (Ljos.Design's `Colors`). A type the
        // runtime implements is left to it: the type table says what Qt
        // calls a singleton, not what this runtime can make.
        let singleton_file = match &self.tree.objects[index].kind {
            Some(kind @ Kind::Component(_)) => self.types.is_singleton(kind),
            Some(Kind::Builtin(ty)) => {
                self.types.oracle.is_singleton(*ty) && self.types.oracle.is_file(*ty)
            }
            None => false,
        };
        if singleton_file {
            self.diagnostics.push(Diagnostic::error(
                Code::NotCreatable,
                format!(
                    "Composite Singleton Type {} is not creatable.",
                    type_name(&ty)
                ),
                span,
            ));
        }
        if let Some(Kind::Builtin(builtin)) = &self.tree.objects[index].kind
            && self.types.oracle.is_unlisted(*builtin)
            && let TypeRef::Native { module, name } = &ty
        {
            self.diagnostics.push(Diagnostic::warning(
                Code::UnlistedType,
                format!(
                    "`{name}` of {module} is a QML file of Qt's that Ljós's own table of types \
                     does not list: what it has is not known, so a name written bare in it is \
                     looked up around it, and Ljós cannot make it"
                ),
                span,
            ));
        }
        let id = self.tree.objects[index].id.map(str::to_string);
        let def = self.def_mut(at);
        def.ty = ty;
        def.id = id;
        def.on = object
            .on
            .as_ref()
            .map(|on| on.parts.iter().map(|p| p.to_string()).collect());
        def.span = span;
        def.parent = parent;
        for member in &object.members {
            if let LjosMember::Property(declaration) = member
                && let Some(type_name) = &declaration.type_name
            {
                self.declared.insert(
                    (index, declaration.name.name.to_string()),
                    declared_name(&type_name.name.to_string(), type_name.is_list),
                );
            }
        }
        self.members(index, object, &[]);
        self.key_of(index, at, parent);
        Some(index)
    }

    /// The object's step of its key, now that its `objectName` is known.
    fn key_of(&mut self, index: usize, at: ObjRef, parent: Option<ObjIdx>) {
        let def = &self.components[at.component.index()].objects[at.object.index()];
        let named = def.members.assignments.iter().find_map(|a| match &a.value {
            Literal::String(name) if a.name == "objectName" => Some(name.clone()),
            _ => None,
        });
        let key = match (&def.id, named) {
            (Some(id), _) => KeySeg::Id(id.clone()),
            (None, Some(name)) => KeySeg::Named(name),
            (None, None) => {
                let ty = self.tree.objects[index].name.clone();
                let nth = self
                    .typed
                    .entry((at.component, parent, ty.clone()))
                    .or_insert(0);
                let key = KeySeg::Typed { ty, nth: *nth };
                *nth += 1;
                key
            }
        };
        self.def_mut(at).key = key;
    }

    fn members(&mut self, owner: usize, object: &LjosObject<'a>, group: &[&'a str]) {
        let at = self.place[owner];
        for member in &object.members {
            match member {
                LjosMember::Object(child) if is_group(child) => {
                    let name = &child.type_name;
                    self.note_through(owner, group, name, name.parts.len());
                    let mut path = group.to_vec();
                    path.extend(name.parts.iter().copied());
                    self.members(owner, child, &path);
                }
                LjosMember::Object(child) => {
                    // `Behavior on implicitWidth`, `NumberAnimation on size`:
                    // what is set on a read-only property refuses the file
                    // there, as qml6 does. One written in a group (`font {
                    // Behavior on pixelSize { } }`) names a member of the
                    // group, not the object's own property of that name.
                    if let Some(on) = &child.on {
                        self.note_through(owner, group, on, on.parts.len() - 1);
                        let mut path = group.to_vec();
                        path.extend(on.parts.iter().copied());
                        self.check_set_on(owner, &path, child.span);
                    }
                    if let Some(value) = self.object_value(owner, child, "default") {
                        self.def_mut(at).children.push(value);
                    }
                }
                LjosMember::Binding(binding) => {
                    let mut path = group.to_vec();
                    path.extend(binding.name.parts.iter().copied());
                    if path == ["id"] {
                        continue;
                    }
                    if self.stand_in_lacks(owner, &path, binding.name.span) {
                        self.keep_objects(owner, &binding.value);
                        continue;
                    }
                    let at = binding.name.span;
                    let is_refused = self.told_once(
                        |this| this.check_member(owner, &path, at),
                        |this| this.assigns_read_only(owner, &path, &binding.value, at),
                    );
                    if is_refused {
                        continue;
                    }
                    let through = binding.name.parts.len() - 1;
                    self.note_through(owner, group, &binding.name, through);
                    let (slot, name) = self.slot(&path, binding.name.span);
                    self.value(owner, slot, name, binding.name.span, &binding.value, true);
                }
                LjosMember::Property(declaration) => self.property(owner, declaration),
                LjosMember::Signal(signal) => {
                    self.check_name(
                        Declared::Signal,
                        signal.name.name.as_ref(),
                        signal.name.span,
                    );
                    let mut params = Vec::with_capacity(signal.params.len());
                    for param in &signal.params {
                        // A parameter of a type that stands in is told where
                        // its type is written, and holds the Item it stands
                        // in as, as a property of that type does.
                        let typed = param.type_name.as_ref().map(|t| {
                            if self.module_typed(&t.name.parts, t.span.start) {
                                ("var".to_string(), false)
                            } else {
                                self.property_type_name(&t.name.parts, t.name.span)
                            }
                        });
                        let names_component = typed.as_ref().is_some_and(|(_, c)| *c);
                        if let Some(t) = &param.type_name
                            && !names_component
                        {
                            self.names_type(owner, &t.name.parts, t.name.span);
                        }
                        params.push(SignalParam {
                            name: param.name.name.to_string(),
                            ty: typed.map(|(ty, _)| ty),
                            names_component,
                        });
                    }
                    let declaration = SignalDecl {
                        name: signal.name.name.to_string(),
                        params,
                    };
                    self.def_mut(at).signals.push(declaration);
                }
                LjosMember::Function(function) => {
                    self.method(owner, function);
                }
                LjosMember::InlineComponent(inline) => {
                    if let Some(index) = self.object(&inline.object, None) {
                        let component = &mut self.components[self.place[index].component.index()];
                        component.name = inline.name.name.to_string();
                        component.id = format!("{}#{}", self.key, component.name);
                    }
                }
                LjosMember::Enum(declaration) => {
                    let declaration = EnumDecl {
                        name: declaration.name.name.to_string(),
                        keys: declaration
                            .members
                            .iter()
                            .map(|m| (m.name.name.to_string(), m.value))
                            .collect(),
                    };
                    self.def_mut(at).enums.push(declaration);
                }
            }
        }
    }

    /// Keeps where the first `through` parts of `name` are written, which
    /// give members to what the properties so named hold: the object at
    /// `owner` has them, in its group `group`.
    fn note_through(
        &mut self,
        owner: usize,
        group: &[&'a str],
        name: &LjosQualifiedName<'a>,
        through: usize,
    ) {
        // What an id names there is an object the file makes.
        if through == 0 || self.gives_through_ids(owner) {
            return;
        }
        let at = self.place[owner];
        let mut path = group.to_vec();
        let mut from = name.span.start as usize;
        for part in name.parts.iter().copied().take(through) {
            let rest = self.source.get(from..).unwrap_or_default();
            let Some(start) = rest.find(part).map(|before| from + before) else {
                return;
            };
            from = start + part.len();
            path.push(part);
            let is_type = matches!(self.types.attached_path(&path), Some((_, [])));
            if is_type || !self.tree.may_hold_none(self.types, owner, &path) {
                continue;
            }
            let named = path.join(".");
            if !self.noted.insert((at, named.clone())) {
                continue;
            }
            let place = self.span(Span::new(start as u32, from as u32));
            self.through.push(ThroughPlace {
                at,
                path: named,
                line: place.line,
                column: place.column,
            });
        }
    }

    /// Whether `path` is written on a type that stands in for one of a
    /// module the runtime does not have ([`Origin::StandIn`]), and is what
    /// only the missing type has: left out, as the missing type is.
    fn stand_in_lacks(&mut self, owner: usize, path: &[&str], span: Span) -> bool {
        // What such a type attaches (`Type.member`, `Module.Type.member`): a
        // qualifier is never itself taken for a type that stands in.
        if let Some((of, [_, ..])) = self.types.attached_path(path) {
            let Some(Found {
                origin: Origin::StandIn(uri),
                ..
            }) = self.types.find(of)
            else {
                return false;
            };
            self.stood_in_at(of, &uri, span);
            return true;
        }
        let Some(first) = path.first() else {
            return false;
        };
        let object = &self.tree.objects[owner];
        let stand_in = match (&object.origin, &object.kind) {
            (Some(Origin::StandIn(_)), _) => object.name.rsplit('.').next(),
            (_, Some(kind)) => self.types.stands_in(kind),
            _ => None,
        };
        let Some(stand_in) = stand_in else {
            return false;
        };
        // A 3D node is not placed as an Item: its `rotation` is a
        // quaternion, not the Item's angle.
        if !self.types.oracle.stands_in_as_item(stand_in) {
            let name = handled(first)
                .filter(|_| path.len() == 1)
                .map(|signal| {
                    signal
                        .strip_suffix("Changed")
                        .unwrap_or(&signal)
                        .to_string()
                })
                .unwrap_or_else(|| first.to_string());
            let item = self.types.oracle.module_type("QtQuick", "Item");
            if name != "objectName"
                && item.is_some_and(|item| {
                    self.types
                        .lookup(&Kind::Builtin(item), &name)
                        .found()
                        .is_some()
                })
            {
                return true;
            }
        }
        if let [first, name, ..] = path {
            // `scale.x` of a 3D node, whose `scale` the Item has as a number.
            return match self.tree.lookup(self.types, owner, first) {
                Lookup::Found(Member::Property(property)) => property.value.is_some_and(|ty| {
                    self.types
                        .lookup(&Kind::Builtin(ty), name)
                        .found()
                        .is_none()
                }),
                Lookup::Found(_) => false,
                Lookup::Missing | Lookup::Undecided => true,
            };
        }
        if let [name] = path
            && let Some(signal) = handled(name)
            && !matches!(
                self.tree.lookup(self.types, owner, name),
                Lookup::Found(Member::Property(_))
            )
        {
            let changed = signal.strip_suffix("Changed").is_some_and(|property| {
                matches!(
                    self.tree.lookup(self.types, owner, property),
                    Lookup::Found(Member::Property(_))
                )
            });
            return !changed
                && self
                    .tree
                    .lookup_signal(self.types, owner, &signal)
                    .found()
                    .is_none();
        }
        self.tree.lookup(self.types, owner, first).found().is_none()
    }

    /// The objects written for a member that is left out, as children of
    /// the object: their ids still name them.
    fn keep_objects(&mut self, owner: usize, value: &LjosBindingValue<'a>) {
        let objects = match value {
            LjosBindingValue::Object(object) => std::slice::from_ref(object),
            LjosBindingValue::Objects(objects) => objects.as_slice(),
            _ => return,
        };
        let at = self.place[owner];
        for object in objects {
            // A template (a delegate) is for the missing type to make.
            if let Some(value @ ObjectValue::Object(_)) =
                self.object_value(owner, object, "default")
            {
                self.def_mut(at).children.push(value);
            }
        }
    }

    /// A binding of a member the object's type does not have, where the
    /// type says that is an error ([`TypeOracle::members_checked`]) and
    /// not a name for the running program to look for.
    fn check_member(&mut self, owner: usize, path: &[&str], span: Span) {
        let [name] = path else {
            self.check_path_member(owner, path, span);
            return;
        };
        let changes = self.special(owner) == Some(Special::PropertyChanges);
        let owner = if changes {
            // What a PropertyChanges changes is its target's; one whose
            // target is no id says nothing of what that target has.
            if matches!(self.tree.lookup(self.types, owner, name), Lookup::Found(_)) {
                return;
            }
            let Some(target) = self.tree.target(owner) else {
                return;
            };
            target
        } else {
            owner
        };
        let object = &self.tree.objects[owner];
        let Some(kind) = &object.kind else { return };
        let Some(ty) = self.types.base(kind) else {
            return;
        };
        let Some(severity) = self.missing_member(ty) else {
            return;
        };
        if !matches!(self.tree.lookup(self.types, owner, name), Lookup::Missing)
            || self.types.oracle.adds_member(ty, name)
        {
            return;
        }
        let message = match handled(name) {
            Some(signal) => {
                // `onContainsMouseChanged` is the change of `containsMouse`,
                // whatever its notifying signal is called.
                let changed = signal.strip_suffix("Changed").is_some_and(|property| {
                    matches!(
                        self.tree.lookup(self.types, owner, property),
                        Lookup::Found(Member::Property(_))
                    )
                });
                if changed
                    || self.types.oracle.adds_member(ty, &signal)
                    || !matches!(
                        self.tree.lookup_signal(self.types, owner, &signal),
                        Lookup::Missing
                    )
                {
                    return;
                }
                let message = format!(
                    "`{name}` handles the signal `{signal}`, which `{}` does not have",
                    object.name
                );
                (Code::UnknownSignal, message)
            }
            None => (
                Code::UnknownProperty,
                format!("`{name}` is not a property of `{}`", object.name),
            ),
        };
        if changes && severity == Severity::Error {
            // Qt loads such a state and warns only as it is entered.
            let (code, message) = message;
            let span = self.span(span);
            self.diagnostics
                .push(Diagnostic::warning(code, message, span));
            return;
        }
        self.report_missing(severity, message, span);
    }

    /// Whether `path` gives a value to what no file may write
    /// ([`Tree::read_only`]): a read-only property a component in the
    /// object's type declares, a read-only value a builtin type has, or a
    /// member of either. It is reported at the value, as qml6 refuses the
    /// file there.
    /// Only the declaration gives such a property its value; the file that
    /// writes it may not name the type that declares it, so the message does.
    /// A list is left out: its declaration fixes the list, not what is in it.
    fn assigns_read_only(
        &mut self,
        owner: usize,
        path: &[&str],
        value: &LjosBindingValue<'_>,
        name_span: Span,
    ) -> bool {
        // A state changes its target's properties, which says nothing of
        // the PropertyChanges' own; one it names by `target:` is refused as
        // the state is entered, as qml6 refuses it.
        if path.len() == 1 && self.special(owner) == Some(Special::PropertyChanges) {
            return false;
        }
        let Some((target, path)) = self.reached(owner, path) else {
            return false;
        };
        let at = match value {
            LjosBindingValue::Expression(e) => e.span(),
            LjosBindingValue::Statement(s) => s.span(),
            LjosBindingValue::Object(o) => o.span,
            LjosBindingValue::Objects(_) => name_span,
        };
        // An object's own declaration already gives what another object
        // names by its id its value.
        self.refuses_read_only(target, path, at, target != owner)
    }

    /// The object a member written `path` on `owner` is given to, and the
    /// path there: `label.implicitWidth` in a PropertyChanges or a Binding,
    /// where `label` is no member of its own but an id, is the
    /// `implicitWidth` of the id's object, and qml6 refuses the file as it
    /// would a binding written in that object. Neither lists its members in
    /// full (the lookup is undecided), so an id in sight wins unless a
    /// member of the name is found. On any other object the group is its
    /// own, whatever ids are in sight. None where there is no such object.
    fn reached<'n, 's>(&self, owner: usize, path: &'n [&'s str]) -> Option<(usize, &'n [&'s str])> {
        match path {
            [id, rest @ ..]
                if !rest.is_empty()
                    && self.gives_through_ids(owner)
                    && !matches!(self.tree.lookup(self.types, owner, id), Lookup::Found(_)) =>
            {
                Some((self.object_in_sight(owner, id)?, rest))
            }
            _ => Some((owner, path)),
        }
    }

    /// `Behavior on font.pixelSize`: qml6 refuses the file where there is
    /// no such property, and where no file may write it.
    fn check_set_on(&mut self, owner: usize, path: &[&str], span: Span) {
        if self.stand_in_lacks(owner, path, span) {
            return;
        }
        self.told_once(
            |this| match path {
                [_] => this.check_member(owner, path, span),
                _ => this.check_missing(owner, path, "", span),
            },
            |this| this.refuses_read_only(owner, path, span, true),
        );
    }

    /// Runs the two checks of a path a file writes, and keeps what one of
    /// them says: a member that is not there (`childrenRect.sparkle`), else
    /// a step no file may write, which `refuses` tells it found. Qt looks
    /// the whole path up before it gives it anything, so the member comes
    /// first, but for one only Ljós's own table lacks: that is a warning,
    /// and the path is refused whether it is there or not.
    fn told_once(
        &mut self,
        lacks: impl FnOnce(&mut Self),
        refuses: impl FnOnce(&mut Self) -> bool,
    ) -> bool {
        let start = self.diagnostics.len();
        lacks(self);
        let lacking = start..self.diagnostics.len();
        if self.diagnostics[lacking.clone()]
            .iter()
            .any(|said| said.severity == Severity::Error)
        {
            return false;
        }
        let is_refused = refuses(self);
        if is_refused {
            self.diagnostics.drain(lacking);
        }
        is_refused
    }

    /// Whether `path`, given a value on the object at `owner`, writes what no
    /// file may, which is then reported at `at`.
    /// `own`: one the object declares `readonly` itself counts too, as it
    /// does for what is set on the property (`Behavior on size`) or given
    /// from elsewhere, which its declaration does not give it.
    fn refuses_read_only(&mut self, owner: usize, path: &[&str], at: Span, own: bool) -> bool {
        let Some(step) = self.tree.read_only(self.types, owner, path, own) else {
            return false;
        };
        let name = step.name;
        let message = match step.declarer {
            Some(declarer) => format!(
                "Invalid property assignment: \"{name}\" is a read-only property of `{declarer}`"
            ),
            None => format!("Invalid property assignment: \"{name}\" is a read-only property"),
        };
        let span = self.span(at);
        self.diagnostics
            .push(Diagnostic::error(Code::InvalidAssignment, message, span));
        true
    }

    /// How a name `ty` lacks is reported where it is written, if it is
    /// ([`TypeOracle::members_checked`], [`TypeOracle::members_warned`]).
    /// One the runtime is sure to have no more members of refuses a file
    /// that is to run ([`TypeOracle::members_complete`]).
    fn missing_member(&self, ty: AnyType) -> Option<Severity> {
        let oracle = self.types.oracle;
        if oracle.members_checked(ty)
            || !self.project.is_only_checked() && oracle.members_complete(ty)
        {
            Some(Severity::Error)
        } else if oracle.members_warned(ty) {
            Some(Severity::Warning)
        } else {
            None
        }
    }

    fn report_missing(&mut self, severity: Severity, (code, message): (Code, String), span: Span) {
        let span = self.span(span);
        self.diagnostics.push(match severity {
            Severity::Error => Diagnostic::error(code, message, span),
            // Only Ljós's own description says so, and Qt may have it. A
            // missing member is never a hint; one would still be a warning.
            Severity::Warning | Severity::Hint => {
                Diagnostic::warning(code, format!("{message} in Ljós's table of types"), span)
            }
        });
    }

    /// Whether a group written in the object that starts with an id
    /// (`label.implicitWidth`) gives that id's object its value, as a
    /// PropertyChanges and a Binding do.
    fn gives_through_ids(&self, owner: usize) -> bool {
        if self.special(owner) == Some(Special::PropertyChanges) {
            return true;
        }
        let oracle = self.types.oracle;
        let base = self.tree.objects[owner]
            .kind
            .as_ref()
            .and_then(|kind| self.types.base(kind));
        std::iter::successors(base, |ty| oracle.prototype(*ty))
            .any(|ty| oracle.name(ty) == "Binding")
    }

    /// The object `id` names where `owner` is written: in its context, or
    /// one it is in.
    fn object_in_sight(&self, owner: usize, id: &str) -> Option<usize> {
        let mut context = Some(self.tree.objects[owner].context);
        while let Some(at) = context {
            if let Some(object) = self.tree.id_in(at, id) {
                return Some(object);
            }
            context = self.tree.contexts[at].outer;
        }
        None
    }

    /// [`check_member`](Self::check_member) for a member of a group
    /// (`info.label`), of an object an id names where the file may say so
    /// (`label.font.bold` in a PropertyChanges), or of what a type attaches
    /// (`Native.flag`, or `Module.Native.flag`): each step is looked up on
    /// what the step before it gives.
    fn check_path_member(&mut self, owner: usize, path: &[&str], span: Span) {
        let Some((target, rest)) = self.reached(owner, path) else {
            return;
        };
        let id = path[..path.len() - rest.len()].join(".");
        self.check_missing(target, rest, &id, span);
    }

    /// Reports the first name of `path` that is not there, on the object at
    /// `owner`, which the file names by `id` where it is another.
    fn check_missing(&mut self, owner: usize, path: &[&str], id: &str, span: Span) {
        let Some(missing) = self.tree.missing(self.types, owner, path) else {
            return;
        };
        let name = path[missing.at];
        let under = |parts: &[&str]| {
            let id = (!id.is_empty()).then_some(id);
            let names: Vec<&str> = id.into_iter().chain(parts.iter().copied()).collect();
            names.join(".")
        };
        let written = under(path);
        let of = match under(&path[..missing.at]) {
            of if of.is_empty() => self.tree.objects[owner].name.clone(),
            of => of,
        };
        // What a property holds that only Ljós's own table describes is as
        // unsure in a check as a name that table lacks.
        let of_any = |of: Option<AnyType>| {
            let is_warned = self.project.is_only_checked()
                && of.is_some_and(|ty| self.types.oracle.members_warned(ty));
            if is_warned {
                Severity::Warning
            } else {
                Severity::Error
            }
        };
        let (severity, code, message) = match missing.lack {
            Lack::Any { of: ty, type_name } if matches!(type_name.as_str(), "var" | "variant") => (
                of_any(ty),
                Code::UnknownProperty,
                format!(
                    "Cannot assign to non-existent property \"{name}\" of `{of}`: a file gives a `{type_name}` whole"
                ),
            ),
            Lack::Any { of: ty, type_name } => (
                of_any(ty),
                Code::UnknownProperty,
                format!(
                    "Invalid grouped property access: `{of}` of `{written}` is a `{type_name}`, which has no members to give"
                ),
            ),
            Lack::Member { of: ty, signal } => {
                let Some(severity) = self.missing_member(ty) else {
                    return;
                };
                let (code, message) = match signal {
                    Some(signal) => (
                        Code::UnknownSignal,
                        format!("`{written}`: `{of}` has no signal `{signal}`"),
                    ),
                    None if self.types.oracle.is_value(ty) => (
                        Code::UnknownProperty,
                        format!("Cannot assign to non-existent property \"{name}\" of `{of}`"),
                    ),
                    None => (
                        Code::UnknownProperty,
                        format!("`{written}`: `{of}` has no property `{name}`"),
                    ),
                };
                (severity, code, message)
            }
            Lack::Attached {
                of: ty,
                signal,
                instead,
            } => {
                let Some(severity) = self.missing_member(ty) else {
                    return;
                };
                let (code, is) = match signal {
                    Some(_) => (Code::UnknownSignal, "handles no signal"),
                    None => (Code::UnknownProperty, "is not a property"),
                };
                let instead = instead.map_or(":".to_owned(), |instead| {
                    format!("; did you mean `{instead}`?")
                });
                let message = format!("`{written}` {is}{instead} `{of}` attaches nothing");
                (severity, code, message)
            }
        };
        self.report_missing(severity, (code, message), span);
    }

    /// `Type.Key` or `Singleton.member` naming what the type does not
    /// have, where the type says that is an error
    /// ([`TypeOracle::reads_checked`]).
    fn check_type_member(
        &mut self,
        name: &str,
        found: &Found<AnyType>,
        chain: &[String],
        offset: u32,
    ) {
        // A script that reads a type that stands in (`SceneGizmo.Mode`)
        // loses what it reads all the same: told where it is read.
        if let Origin::StandIn(uri) = &found.origin {
            let span = Span::new(offset, offset + name.len() as u32);
            self.stood_in_at(&[name], &uri.clone(), span);
        }
        let Kind::Builtin(ty) = found.kind else {
            return;
        };
        let Some(first) = chain.first() else { return };
        if !self.types.oracle.reads_checked(ty) {
            return;
        }
        let missing = if first.starts_with(|c: char| c.is_ascii_uppercase()) {
            match self.types.declared_enum(&found.kind, first) {
                None => Some(first.clone()),
                Some(true) => chain
                    .get(1)
                    .filter(|key| !self.types.is_key(&found.kind, Some(first), key))
                    .map(|key| format!("{first}.{key}")),
                Some(false) => None,
            }
        } else if self.types.is_singleton(&found.kind)
            && matches!(self.types.lookup(&found.kind, first), Lookup::Missing)
        {
            Some(first.clone())
        } else {
            None
        };
        let Some(member) = missing else { return };
        if !self.warned.insert(format!("{offset}:{name}.{member}")) {
            return;
        }
        let span = Span::new(offset, offset + name.len() as u32);
        self.diagnostics.push(Diagnostic::error(
            Code::UnknownMember,
            format!("`{name}.{member}`: `{name}` has no member `{member}`"),
            self.span(span),
        ));
    }

    /// `id.member` naming what the object the id names does not have, where
    /// its type says what it has ([`TypeOracle::members_checked`]). Qt reads
    /// such a member as `undefined` and says nothing, so a misspelt member
    /// turns a binding into `NaN` or `undefined` with no word of where: a
    /// warning, as the program still runs as Qt runs it.
    fn check_id_member(&mut self, name: &str, object: usize, chain: &[String], offset: u32) {
        let Some(member) = chain.first() else { return };
        // A file in Ljós's own dialect has its scripts typed, and the
        // type checker names such a member already (`ts-no-any`).
        if self.dialect {
            return;
        }
        // A capitalised member is an enumeration's key or what a type
        // attaches; what every object has, of QML or of JavaScript, is not
        // in the table.
        if member.starts_with(|c: char| c.is_ascii_uppercase())
            || qt_types::on_every_object(member)
            || matches!(member.as_str(), "constructor" | "__proto__")
        {
            return;
        }
        let Some(kind) = &self.tree.objects[object].kind else {
            return;
        };
        let Some(ty) = self.types.base(kind) else {
            return;
        };
        let Some(severity) = self.missing_member(ty) else {
            return;
        };
        if self.types.oracle.adds_member(ty, member)
            || !matches!(
                self.tree.lookup(self.types, object, member),
                Lookup::Missing
            )
            || !self.warned.insert(format!("{offset}:{name}.{member}"))
        {
            return;
        }
        let mut message = format!(
            "`{name}.{member}`: `{name}` has no member `{member}`, so it reads as undefined"
        );
        if severity == Severity::Warning {
            message.push_str(" (in Ljós's table of types)");
        }
        let span = self.span(Span::new(offset, offset + name.len() as u32));
        self.diagnostics
            .push(Diagnostic::warning(Code::UnknownMember, message, span));
    }

    /// An object written where a value goes: one of the component, or the
    /// root of a template.
    fn object_value(
        &mut self,
        owner: usize,
        child: &LjosObject<'a>,
        property: &str,
    ) -> Option<ObjectValue> {
        let index = self.object(child, Some(owner))?;
        let at = self.place[index];
        if at.component == self.place[owner].component {
            return Some(ObjectValue::Object(at.object));
        }
        self.templates[at.component.index()] = Some((self.place[owner], property.to_string()));
        Some(ObjectValue::Component(at.component))
    }

    fn property(&mut self, owner: usize, declaration: &LjosPropertyDeclaration<'a>) {
        let at = self.place[owner];
        let name = declaration.name.name.to_string();
        let Some(type_name) = &declaration.type_name else {
            self.def_mut(at).required.push(name);
            return;
        };
        self.check_name(Declared::Property, &name, declaration.name.span);
        // Nothing can give a read-only property its value later, so Qt
        // refuses the file. A list is only warned of there, and loads empty
        // (Qt 6.12.0); that warning is not given here.
        if declaration.is_readonly && declaration.value.is_none() && !type_name.is_list {
            self.diagnostics.push(Diagnostic::error(
                Code::Semantic,
                "Read-only properties require an initializer.",
                self.span(declaration.span),
            ));
        }
        let is_alias = type_name.name.as_simple() == Some("alias");
        let alias = is_alias
            .then(|| alias_target(declaration))
            .flatten()
            .map(|(id, path)| AliasTarget {
                id: id.to_string(),
                object: self.id_in_sight(owner, id),
                path: path
                    .split('.')
                    .filter(|p| !p.is_empty())
                    .map(str::to_string)
                    .collect(),
            });
        let span = self.span(declaration.span);
        let module_typed = self.module_typed(&type_name.name.parts, type_name.span.start);
        let (ty, names_component) = if module_typed {
            ("var".to_string(), false)
        } else {
            self.property_type_name(&type_name.name.parts, type_name.name.span)
        };
        self.def_mut(at).properties.push(PropertyDecl {
            name: name.clone(),
            ty,
            names_component,
            // `list<Logic.Row>` is a `list<var>`, so that given nothing it is
            // an empty list, as `list<string>` is, and not `undefined`.
            is_list: type_name.is_list,
            is_default: declaration.is_default,
            is_readonly: declaration.is_readonly,
            is_required: declaration.is_required,
            alias,
            span,
        });
        if !is_alias && let Some(value) = &declaration.value {
            // Qt places such a binding at the declaration.
            self.value(owner, Slot::Own, name, declaration.span, value, false);
        }
    }

    /// Whether a type written `parts` at `at` is one a TypeScript module the
    /// file imports exports (`Logic.Row`). Such a type is the checker's
    /// only: the run time holds the value as a `var` (a list of such as a
    /// `list<var>`), so the type costs nothing once the file is checked.
    fn module_typed(&self, parts: &[&str], at: u32) -> bool {
        let [namespace, _] = parts else {
            // `Filter` of `import { type Filter } from "./logic.lts"`, unless
            // the script files a type of the name, which is an object's.
            return match parts {
                [local] => {
                    self.types.find(parts).is_none()
                        && self.project.front.summary(self.key).is_some_and(|summary| {
                            summary.named(local).is_some_and(|(import, _)| {
                                matches!(
                                    ljos_front::imports::resolve(
                                        &self.project.front,
                                        self.key,
                                        &import.specifier
                                    ),
                                    ljos_front::imports::Resolved::Script(_)
                                )
                            })
                        })
                }
                _ => false,
            };
        };
        matches!(
            self.lookup(namespace, at).and_then(|found| found.target),
            Some(Target::Namespace(Source::Path(path))) if crate::script::module::is_module(&path)
        )
    }

    /// The type a property is declared with, as written, unless it is one
    /// that stands in for a type of a module the runtime does not have:
    /// then the `Item` it stands in as, so that the property holds such an
    /// object (`property View3D view: parent`).
    /// The type a property or a parameter written `parts` at `span` is held
    /// as, and whether it is a component of the project's
    /// ([`PropertyDecl::names_component`]).
    fn property_type_name(&mut self, parts: &[&str], span: Span) -> (String, bool) {
        // A value type (`int`, `vector3d`) is no object type, though a
        // name nothing else has is taken for one of the missing module.
        let object_type = parts
            .last()
            .is_some_and(|name| name.starts_with(|c: char| c.is_ascii_uppercase()));
        if !object_type {
            return (parts.join("."), false);
        }
        match self.types.find(parts) {
            Some(Found {
                origin: Origin::StandIn(uri),
                ..
            }) => {
                self.stood_in_at(parts, &uri, span);
                ("Item".to_string(), false)
            }
            Some(Found {
                kind: Kind::Component(_),
                ..
            }) => (parts.join("."), true),
            _ => (parts.join("."), false),
        }
    }

    /// Notes for [`Compiled::reads`] that `owner` names a type, `parts`,
    /// at `span`. A value type is none, and one that stands in has its own
    /// finding.
    fn names_type(&mut self, owner: usize, parts: &[&str], span: Span) {
        let Some((name, qualifier)) = parts.split_last() else {
            return;
        };
        if !name.starts_with(|c: char| c.is_ascii_uppercase()) {
            return;
        }
        let Some(found) = self.types.find(parts) else {
            return;
        };
        if matches!(found.origin, Origin::StandIn(_)) {
            return;
        }
        let ty = self.type_ref(&found, qualifier.last().copied());
        self.reads.push(crate::NameRead {
            name: (*name).to_owned(),
            chain: Vec::new(),
            resolved: Resolved::Type(ty),
            scope: self.place[owner],
            span: self.span(span),
        });
    }

    /// Notes that the dotted name `parts`, written at `span`, stands in
    /// for a type of `origin` ([`Origin::StandIn`]), when it is of a
    /// module the runtime builds part of.
    fn stood_in_at(&mut self, parts: &[&str], origin: &str, span: Span) {
        if let Some(found) = self.stand_in_found(parts, origin, self.span(span)) {
            self.stood_in.push(found);
        }
    }

    fn stand_in_found(
        &self,
        parts: &[&str],
        origin: &str,
        span: SourceSpan,
    ) -> Option<(String, StoodIn)> {
        let (uri, known) = self.types.stand_in_of(parts, origin)?;
        let name = parts.last().copied().unwrap_or_default().to_string();
        Some((uri, StoodIn { name, span, known }))
    }

    /// Of each module the runtime builds part of, the types of it the
    /// file names that stand in, each once, where it is first written.
    fn stood_in(&self) -> HashMap<String, Vec<StoodIn>> {
        let objects = self
            .tree
            .objects
            .iter()
            .filter_map(|object| match &object.origin {
                Some(Origin::StandIn(uri)) => {
                    let parts: Vec<&str> = object.name.split('.').collect();
                    self.stand_in_found(&parts, uri, self.span(object.span))
                }
                _ => None,
            });
        let mut named: Vec<_> = objects.chain(self.stood_in.iter().cloned()).collect();
        named.sort_by_key(|(_, ty)| (ty.span.line, ty.span.column));
        let mut out: HashMap<String, Vec<StoodIn>> = HashMap::new();
        for (uri, ty) in named {
            let types = out.entry(uri).or_default();
            if !types.iter().any(|t| t.name == ty.name) {
                types.push(ty);
            }
        }
        out
    }

    /// The object `id` names from the object `owner`, nearest context first.
    fn id_in_sight(&self, owner: usize, id: &str) -> Option<ObjRef> {
        self.object_in_sight(owner, id)
            .map(|object| self.place[object])
    }

    /// Where a member written `path` goes, and its name there.
    fn slot(&mut self, path: &[&str], span: Span) -> (Slot, String) {
        let owned = |parts: &[&str]| parts.iter().map(|p| p.to_string()).collect::<Vec<_>>();
        if let [name] = path {
            return (Slot::Own, name.to_string());
        }
        match self.types.attached_path(path) {
            Some((of, member)) => {
                match self.types.find(of) {
                    None => self.diagnostics.push(Diagnostic::error(
                        Code::UnknownType,
                        self.types.unknown_type(of),
                        self.span(span),
                    )),
                    Some(Found {
                        kind: Kind::Builtin(ty),
                        ..
                    }) if member.len() == 1 => self.renamed_member(ty, path, of.len(), span),
                    Some(_) => {}
                }
                (Slot::Attached(owned(of)), member.join("."))
            }
            None => (
                Slot::Group(owned(&path[..path.len() - 1])),
                path[path.len() - 1].to_string(),
            ),
        }
    }

    /// Warns of a binding to a member of Material's attached type that is
    /// `Appearance`'s now ([`renamed_member`]).
    fn renamed_member(&mut self, ty: AnyType, path: &[&str], n: usize, span: Span) {
        let written = path[..n].join(".");
        let receiver = (n > 1).then(|| path[..n - 1].join("."));
        if let Some(message) = renamed_member(
            self.types.oracle,
            ty,
            &written,
            receiver.as_deref(),
            path[n],
        ) {
            self.diagnostics.push(Diagnostic::warning(
                Code::RenamedMember,
                message,
                self.span(span),
            ));
        }
    }

    fn members_mut(&mut self, at: ObjRef, slot: &Slot) -> &mut Members {
        let ty = match slot {
            Slot::Attached(parts) => Some(self.type_of_parts(parts)),
            _ => None,
        };
        let def = self.def_mut(at);
        match slot {
            Slot::Own => &mut def.members,
            Slot::Group(path) => {
                let index = match def.grouped.iter().position(|g| &g.path == path) {
                    Some(index) => index,
                    None => {
                        def.grouped.push(Group {
                            path: path.clone(),
                            members: Members::default(),
                        });
                        def.grouped.len() - 1
                    }
                };
                &mut def.grouped[index].members
            }
            Slot::Attached(parts) => {
                let written = parts.join(".");
                let index = match def.attached.iter().position(|a| a.written == written) {
                    Some(index) => index,
                    None => {
                        def.attached.push(Attached {
                            ty: ty.unwrap_or_default(),
                            written,
                            members: Members::default(),
                        });
                        def.attached.len() - 1
                    }
                };
                &mut def.attached[index].members
            }
        }
    }

    /// What a member is given: a literal, an expression, a handler or
    /// objects.
    fn value(
        &mut self,
        owner: usize,
        slot: Slot,
        name: String,
        name_span: Span,
        value: &LjosBindingValue<'a>,
        may_handle: bool,
    ) {
        let at = self.place[owner];
        let name_span = self.span(name_span);
        // `onIcon:` sets a property named `onIcon` where the object has
        // one, as in Qt; it handles a signal only where it does not.
        // What is attached is named with its whole path there, so its handler
        // is the last of that: `vertical.onPositionChanged`.
        let (through, last) = name.rsplit_once('.').unwrap_or(("", name.as_str()));
        let signal = handled(last)
            .filter(|_| may_handle && self.member_type(owner, &slot, &name).is_none())
            .map(|signal| match through {
                "" => signal,
                _ => format!("{through}.{signal}"),
            });
        let target = self.describe(owner, &slot, &name);
        match value {
            LjosBindingValue::Expression(_) | LjosBindingValue::Statement(_)
                if signal.is_some() =>
            {
                let signal = signal.unwrap_or_default();
                let (form, span) = match value {
                    LjosBindingValue::Expression(e) => (Form::Expression, e.span()),
                    LjosBindingValue::Statement(s) => (Form::Statement, s.span()),
                    _ => unreachable!("matched above"),
                };
                let args = self.signal_args(owner, &slot, &signal).map(unnamed_placed);
                let objects = self.signal_objects(owner, &slot, &signal);
                let expr = self.expr(BindingKind::Handler, form, span, args, &objects, &target);
                self.members_mut(at, &slot).handlers.push(Handler {
                    signal,
                    expr,
                    name_span,
                });
            }
            LjosBindingValue::Expression(expression) => {
                let color = self.is_color(owner, &slot, &name);
                let key = match self.held_enum(owner, &slot, &name) {
                    Some(held) => match self.plain_key(expression, &held) {
                        Ok(key) => key,
                        Err(()) => {
                            let span = self.span(expression.span());
                            self.diagnostics.push(Diagnostic::error(
                                Code::InvalidAssignment,
                                "Invalid property assignment: unknown enumeration",
                                span,
                            ));
                            return;
                        }
                    },
                    None => None,
                };
                let held = self.held_kind(owner, &slot, &name);
                if key.is_none()
                    && let Some(written) = Written::of(expression)
                    && let Some(said) = held.as_ref().and_then(|held| held.refuses(&written))
                {
                    // qml6 does not load the file; a binding that gives
                    // the same is left to the run.
                    let span = self.span(expression.span());
                    self.diagnostics
                        .push(Diagnostic::error(Code::InvalidAssignment, said, span));
                    return;
                }
                let literal = match key {
                    Some(key) => Some(key),
                    None => self.literal(expression, color),
                };
                // Qt 6.11: a string written for a `QStringList` is the list
                // of it; one written for a `list<string>` a file declares is
                // refused (`held_kind`).
                let literal = match literal {
                    Some(Literal::String(text)) if held == Some(Held::Strings) => {
                        Some(Literal::List(vec![Literal::String(text)]))
                    }
                    literal => literal,
                };
                if let Some(Literal::Color(text)) = &literal
                    && ljos_ir::color::parse(text).is_none()
                {
                    // qml6 refuses the file; text that only a binding gives
                    // makes an invalid colour instead.
                    let span = self.span(expression.span());
                    self.diagnostics.push(Diagnostic::error(
                        Code::InvalidAssignment,
                        "Invalid property assignment: color expected",
                        span,
                    ));
                    return;
                }
                if let Some(literal) = literal {
                    let span = self.span(expression.span());
                    self.members_mut(at, &slot).assignments.push(Assignment {
                        name,
                        value: literal,
                        span,
                    });
                } else {
                    let expr = self.expr(
                        BindingKind::Property,
                        Form::Expression,
                        expression.span(),
                        Some(Vec::new()),
                        &[],
                        &target,
                    );
                    self.members_mut(at, &slot).bindings.push(PropertyBinding {
                        name,
                        expr,
                        name_span,
                    });
                }
            }
            LjosBindingValue::Statement(statement) => {
                let expr = self.expr(
                    BindingKind::Property,
                    Form::Statement,
                    statement.span(),
                    Some(Vec::new()),
                    &[],
                    &target,
                );
                self.members_mut(at, &slot).bindings.push(PropertyBinding {
                    name,
                    expr,
                    name_span,
                });
            }
            LjosBindingValue::Object(object) => {
                let values = self
                    .object_value(owner, object, &name)
                    .into_iter()
                    .collect();
                self.members_mut(at, &slot).objects.push(ObjectAssignment {
                    name,
                    values,
                    is_list: false,
                });
            }
            LjosBindingValue::Objects(objects) => {
                let values = objects
                    .iter()
                    .filter_map(|object| self.object_value(owner, object, &name))
                    .collect();
                self.members_mut(at, &slot).objects.push(ObjectAssignment {
                    name,
                    values,
                    is_list: true,
                });
            }
        }
    }

    fn method(&mut self, owner: usize, function: &Function<'a>) {
        let Some(id) = &function.id else {
            return;
        };
        let name = id.name.to_string();
        // `function onPicked(index) {}` in a Connections handles its
        // target's signal, and is still a method a script may call itself
        // (qml6).
        let signal = handled(&name).filter(|_| self.special(owner) == Some(Special::Connections));
        if let Some(signal) = signal {
            let target = format!("{}.{name}", self.tree.objects[owner].name);
            let objects = self.signal_objects(owner, &Slot::Own, &signal);
            let expr = self.expr(
                BindingKind::Handler,
                Form::Function,
                function.span,
                Some(Vec::new()),
                &objects,
                &target,
            );
            let name_span = self.span(function.span);
            self.def_mut(self.place[owner])
                .members
                .handlers
                .push(Handler {
                    signal,
                    expr,
                    name_span,
                });
        }
        self.check_name(Declared::Method, &name, id.span);
        let target = format!("{}.{name}()", self.tree.objects[owner].name);
        let expr = self.expr(
            BindingKind::Function,
            Form::Function,
            function.span,
            Some(Vec::new()),
            &[],
            &target,
        );
        self.def_mut(self.place[owner])
            .functions
            .push(FunctionDecl { name, expr });
    }

    /// A property, signal or method declared with a name Qt's engine
    /// refuses: one with a capital first, or one of the script
    /// environment's own, which the member would hide from the file's
    /// scripts.
    fn check_name(&mut self, declared: Declared, name: &str, span: Span) {
        let capital = name.starts_with(|c: char| c.is_uppercase());
        let global = SCRIPT_GLOBALS.contains(&name);
        let (kind, said) = match declared {
            Declared::Property => ("property", "Property"),
            Declared::Signal => ("signal", "Signal"),
            Declared::Method => ("method", "Method"),
        };
        // A method or a signal is told of its capital first, a property of
        // its name (Qt 6.11.2).
        let message = match (capital, global, declared) {
            (true, _, Declared::Signal | Declared::Method) | (true, false, Declared::Property) => {
                format!("{said} names cannot begin with an upper case letter")
            }
            (_, true, _) => format!("Illegal {kind} name"),
            _ => return,
        };
        self.diagnostics
            .push(Diagnostic::error(Code::Semantic, message, self.span(span)));
    }

    /// `Rectangle.anchors.left`, for the comment above a function.
    fn describe(&self, owner: usize, slot: &Slot, name: &str) -> String {
        let ty = &self.tree.objects[owner].name;
        match slot {
            Slot::Own => format!("{ty}.{name}"),
            Slot::Group(path) => format!("{ty}.{}.{name}", path.join(".")),
            Slot::Attached(parts) => format!("{ty}.{}.{name}", parts.join(".")),
        }
    }

    // ---- types ------------------------------------------------------------

    fn type_ref(&self, found: &Found<AnyType>, qualifier: Option<&str>) -> TypeRef {
        match &found.kind {
            Kind::Builtin(ty) => {
                let oracle = self.types.oracle;
                let imported = match (&found.origin, qualifier) {
                    (Origin::Module(uri), _) => Some(uri.clone()),
                    (_, Some(alias)) => match self.types.namespace(alias) {
                        Some(Source::Module(uri)) => Some(uri.clone()),
                        _ => None,
                    },
                    _ => None,
                };
                let module = match (oracle.module(*ty), imported) {
                    // A style lists Basic's files for the controls it has
                    // none of its own of; the object is still the style's,
                    // and has its colours.
                    (Some(own), Some(style))
                        if own == "QtQuick.Controls.Basic"
                            && style.starts_with("QtQuick.Controls.")
                            && !style.ends_with(".impl") =>
                    {
                        style
                    }
                    (own, imported) => own.or(imported).unwrap_or_default(),
                };
                TypeRef::Native {
                    module,
                    name: oracle.name(*ty).to_string(),
                }
            }
            Kind::Component(key) => TypeRef::Component {
                file: key.file.clone(),
                inline: key.inline.clone(),
            },
        }
    }

    fn type_of_parts(&self, parts: &[String]) -> TypeRef {
        let refs: Vec<&str> = parts.iter().map(String::as_str).collect();
        match self.types.find(&refs) {
            Some(found) => {
                let qualifier = (refs.len() == 2).then(|| refs[0]);
                self.type_ref(&found, qualifier)
            }
            None => TypeRef::Unresolved(parts.join(".")),
        }
    }

    /// The name of `Ljos.Layout`'s `Row`, `Column`, `Box`, `Grid` or
    /// `Flow` the object is, in a file of Ljós's API.
    fn arrangement(&self, index: usize) -> Option<String> {
        if !self.ljos_ui {
            return None;
        }
        match self.object_type(index) {
            TypeRef::Native { module, name }
                if module == check::LAYOUT
                    && matches!(name.as_str(), "Row" | "Column" | "Box" | "Grid") =>
            {
                Some(name)
            }
            // Ljós's `Flow` is Qt's, and a file of Ljós's API has it from
            // `Ljos.Layout` only.
            TypeRef::Native { module, name } if module == "QtQuick" && name == "Flow" => Some(name),
            _ => None,
        }
    }

    /// The name of the type of `parent`, where the object `index` is a
    /// Controller it holds and it is neither an item, nor a Controller, nor
    /// a popup that keeps what is declared in it in an item: the
    /// Controller has no host (docs/DIALECT.md §4.20). In a file of Ljós's
    /// API, as Qt's handlers, which are Controllers, are told only when
    /// they run.
    fn hostless(&self, index: usize, parent: usize) -> Option<String> {
        if !self.ljos_ui {
            return None;
        }
        let oracle = self.types.oracle;
        let controller = oracle.module_type("Ljos.Core", "Controller")?;
        let item = oracle.module_type("QtQuick", "Item")?;
        let derives = |ty, from| {
            let mut at = Some(ty);
            for _ in 0..64 {
                match at {
                    Some(here) if here == from => return true,
                    Some(here) => at = oracle.prototype(here),
                    None => return false,
                }
            }
            false
        };
        let base = |i: usize| self.types.base(self.tree.objects[i].kind.as_ref()?);
        if !derives(base(index)?, controller) {
            return None;
        }
        let holder = base(parent)?;
        if derives(holder, controller) {
            return None;
        }
        // A popup is not an item, but what is declared in it goes into its
        // content item, which the Controller acts on.
        if oracle.default_property(holder) == Some("contentData")
            && oracle.property(holder, "contentItem").is_some()
        {
            return None;
        }
        // A window hosts what is declared in it: Ljós's `Window` is a
        // `Rectangle`, and Qt's, which its table describes as no item, puts
        // it into its content item. The checker answers the same with
        // either table.
        if derives(holder, item)
            || oracle
                .module_type("QtQuick", "Window")
                .is_some_and(|window| derives(holder, window))
        {
            return None;
        }
        Some(oracle.name(holder).to_string())
    }

    /// Reports each anchor a child of an arrangement sets: the arrangement
    /// places the child, and the anchor would never hold.
    fn anchored(&mut self, object: &LjosObject<'a>, arrangement: &str, group: &[&'a str]) {
        const SIDES: &[&str] = &[
            "left",
            "right",
            "top",
            "bottom",
            "horizontalCenter",
            "verticalCenter",
            "baseline",
            "fill",
            "centerIn",
        ];
        for member in &object.members {
            let (path, span) = match member {
                LjosMember::Object(child) if is_group(child) => {
                    let mut path = group.to_vec();
                    path.extend(child.type_name.parts.iter().copied());
                    if path.first() == Some(&"anchors") {
                        self.anchored(child, arrangement, &path);
                    }
                    continue;
                }
                LjosMember::Binding(binding) => {
                    let mut path = group.to_vec();
                    path.extend(binding.name.parts.iter().copied());
                    (path, binding.name.span)
                }
                _ => continue,
            };
            if let ["anchors", side] = path.as_slice()
                && SIDES.contains(side)
            {
                let span = self.span(span);
                // Ljós's `Flow` is Qt's positioner, which reads no `Layout`.
                let fix = if arrangement == "Flow" {
                    "wrap it in an `Item`"
                } else {
                    "use `Layout.alignment`"
                };
                self.diagnostics.push(Diagnostic::error(
                    Code::LayoutAnchored,
                    format!(
                        "`anchors.{side}` on a child of a `{arrangement}` is overridden by it; \
                         {fix} or move it out of the {arrangement}"
                    ),
                    span,
                ));
            }
        }
    }

    fn object_type(&self, index: usize) -> TypeRef {
        let object = &self.tree.objects[index];
        match (&object.kind, &object.origin) {
            (Some(kind), Some(origin)) => {
                let found = Found {
                    kind: kind.clone(),
                    origin: origin.clone(),
                };
                let qualifier = object.name.split_once('.').map(|(q, _)| q);
                self.type_ref(&found, qualifier)
            }
            _ => TypeRef::Unresolved(object.name.clone()),
        }
    }

    fn special(&self, index: usize) -> Option<Special> {
        let kind = self.tree.objects[index].kind.as_ref()?;
        self.types.oracle.special(self.types.base(kind)?)
    }

    /// The parameters of the signal a handler handles; None when the signal
    /// is not known.
    fn signal_args(&self, owner: usize, slot: &Slot, signal: &str) -> Option<Vec<String>> {
        let oracle = self.types.oracle;
        match slot {
            Slot::Own => {
                let object = if self.special(owner) == Some(Special::Connections) {
                    self.tree.target(owner)?
                } else {
                    owner
                };
                self.tree.signal(self.types, object, signal)
            }
            Slot::Attached(parts) => {
                if parts.as_slice() == ["Component"]
                    && matches!(signal, "completed" | "destruction" | "reloaded")
                {
                    return Some(Vec::new());
                }
                let refs: Vec<&str> = parts.iter().map(String::as_str).collect();
                // Of what a property there holds: `vertical.positionChanged`.
                if let Some((through, signal)) = signal.rsplit_once('.') {
                    let through = through.split('.').chain([signal]);
                    let path: Vec<&str> = refs.into_iter().chain(through).collect();
                    return self.tree.signal_along(self.types, owner, &path, signal);
                }
                let found = self.types.find(&refs)?;
                let attached = oracle.attached(self.types.base(&found.kind)?)?;
                oracle.signal(attached, signal)
            }
            Slot::Group(path) => {
                let refs: Vec<&str> = path.iter().map(String::as_str).collect();
                if let Some(args) = self
                    .group_kind(owner, &refs)
                    .and_then(|kind| self.types.signal(&kind, signal))
                {
                    return Some(args);
                }
                let property = self.tree.property(self.types, owner, &refs)?;
                oracle.signal(property.value?, signal)
            }
        }
    }

    /// The type of the object a group written on `owner` leads to through
    /// properties that hold objects: `form.button` of `form.button.onClicked`,
    /// where `form`'s component has `button` as an alias.
    fn group_kind(&self, owner: usize, path: &[&str]) -> Option<Kind<AnyType>> {
        let (first, rest) = path.split_first()?;
        let object = &self.tree.objects[owner];
        if object.declared.contains_key(first) {
            return None;
        }
        let mut kind = self.types.property_kind(object.kind.as_ref()?, first)?;
        for name in rest {
            kind = self.types.property_kind(&kind, name)?;
        }
        Some(kind)
    }

    /// Whether the property a member names holds a colour.
    fn is_color(&self, owner: usize, slot: &Slot, name: &str) -> bool {
        self.member_type(owner, slot, name)
            .is_some_and(|end| is_color(&end.type_name))
    }

    /// The property a member names, past any alias of it.
    fn member_type(&self, owner: usize, slot: &Slot, name: &str) -> Option<End<AnyType>> {
        // What a PropertyChanges changes is its target's.
        let owner = match slot {
            Slot::Own => self.tree.target(owner).unwrap_or(owner),
            Slot::Group(_) | Slot::Attached(_) => owner,
        };
        let mut path: Vec<&str> = match slot {
            Slot::Own => Vec::new(),
            Slot::Group(parts) | Slot::Attached(parts) => {
                parts.iter().map(String::as_str).collect()
            }
        };
        match slot {
            // What is attached is named with its whole path there
            // (`vertical.size`): `slot` leaves it in one piece.
            Slot::Attached(_) => path.extend(name.split('.')),
            Slot::Own | Slot::Group(_) => path.push(name),
        }
        let (object, path) = self.reached(owner, &path)?;
        if let [name] = path
            && let Some(ty) = self.declared.get(&(object, name.to_string()))
            && ty != "alias"
        {
            return Some(End {
                of: None,
                name: name.to_string(),
                type_name: ty.clone(),
                is_aliased: false,
            });
        }
        self.tree.end(self.types, object, path)
    }

    /// What the property a member names holds, where a value written for
    /// it is checked when the file is read.
    fn held_kind(&self, owner: usize, slot: &Slot, name: &str) -> Option<Held> {
        // What a PropertyChanges is given is checked when its state is
        // entered.
        if matches!(slot, Slot::Own) && self.tree.target(owner).is_some() {
            return None;
        }
        let oracle = self.types.oracle;
        let End {
            of,
            name,
            type_name,
            ..
        } = self.member_type(owner, slot, name)?;
        let Some(ty) = of else {
            // Declared in a file: `list<T>`, a value type, or an object
            // type, which starts with a capital.
            if type_name.starts_with("list<") {
                return Some(Held::List);
            }
            if let Some(held) = Held::of_value(&type_name) {
                return Some(held);
            }
            let parts: Vec<&str> = type_name.split('.').collect();
            if !parts.last()?.starts_with(char::is_uppercase) {
                return None;
            }
            // A type of a file Qt names by a counter it makes up: it is
            // named as it is written.
            let class = match self.types.find(&parts)?.kind {
                Kind::Builtin(ty) => oracle.class_name(ty).unwrap_or(oracle.name(ty)),
                Kind::Component(_) => &type_name,
            };
            return Some(Held::Object(class.to_string()));
        };
        let property = oracle.property(ty, &name)?;
        if property.is_list {
            // Qt's table names a `QStringList`'s items (`QString`), Ljós's
            // the list (`list<string>`).
            let item = type_name
                .strip_prefix("list<")
                .and_then(|rest| rest.strip_suffix('>'))
                .unwrap_or(&type_name);
            return Some(match Held::of_value(item) {
                Some(Held::String) => Held::Strings,
                _ => Held::List,
            });
        }
        if oracle.holds_object(ty, &name) {
            let value = property.value?;
            let class = oracle.class_name(value).unwrap_or(oracle.name(value));
            return Some(Held::Object(class.to_string()));
        }
        Held::of_value(&type_name)
    }

    /// The enum a member holds a key of, where the type table says it holds
    /// one: the type that has the enum, and the enum's name.
    fn held_enum(&self, owner: usize, slot: &Slot, name: &str) -> Option<HeldEnum<AnyType>> {
        // What a PropertyChanges is given for its target is for the state
        // to check when it is entered: Qt loads such a file.
        if matches!(slot, Slot::Own) && self.tree.target(owner).is_some() {
            return None;
        }
        let End {
            of,
            type_name,
            is_aliased,
            ..
        } = self.member_type(owner, slot, name)?;
        let ty = of?;
        if self.types.oracle.has_enum(ty, &type_name) {
            return Some(HeldEnum {
                ty,
                name: type_name,
                is_aliased,
            });
        }
        // `Qt::Alignment`: the `Qt` namespace has nothing but enums, and
        // the oracle finds its keys though not, by name, the enum itself.
        let (scope, enumeration) = type_name.split_once("::")?;
        let ty = match scope {
            "Qt" => self.qt?,
            _ => self.enums_of_value(ty, enumeration)?,
        };
        Some(HeldEnum {
            ty,
            name: enumeration.to_string(),
            is_aliased,
        })
    }

    /// The type with the enum `name` that a member of the value type `ty`
    /// holds: the enums of `font` are those of `Font`, whatever class a type
    /// table says has them.
    fn enums_of_value(&self, ty: AnyType, name: &str) -> Option<AnyType> {
        let oracle = self.types.oracle;
        if !oracle.is_value(ty) {
            return None;
        }
        let mut letters = oracle.name(ty).chars();
        let of: String = letters.next()?.to_uppercase().chain(letters).collect();
        let ty = oracle.module_type(&oracle.module(ty)?, &of)?;
        oracle.has_enum(ty, name).then_some(ty)
    }

    /// A plain value written for a member that holds a key of `held`: the
    /// key a string names, with its number where the type table has one.
    /// `Err` for a string that names no key, and for a number, a bool or
    /// `null`: Qt takes none of them written in the source ("unknown
    /// enumeration"), though a script may give the same number.
    /// Qt 6.12.1: through an alias of such a property it is the other way
    /// round. No string is a key, the right one neither, and a number is
    /// taken.
    fn plain_key(
        &self,
        expression: &Expression<'a>,
        held: &HeldEnum<AnyType>,
    ) -> Result<Option<Literal>, ()> {
        let oracle = self.types.oracle;
        let HeldEnum { ty, name, .. } = held;
        match expression {
            Expression::StringLiteral(_) if held.is_aliased => Err(()),
            _ if held.is_aliased => Ok(None),
            Expression::StringLiteral(string) => {
                let written: &str = &string.value.text();
                // Flags take several keys, "LeftButton | RightButton"; an
                // enum that holds one key takes one.
                let keys: Vec<&str> = if written.contains('|') {
                    if !oracle.enum_is_flags(*ty, name) {
                        return Err(());
                    }
                    written.split('|').map(str::trim).collect()
                } else {
                    vec![written]
                };
                if keys
                    .iter()
                    .any(|key| !oracle.has_enum_key(*ty, Some(name), key))
                {
                    return Err(());
                }
                // Without a number the runtime, which has its own table,
                // finds the key in the type by its name, as it does for
                // `Text.AlignRight`.
                let value = keys
                    .iter()
                    .map(|key| oracle.enum_value(*ty, Some(name), key))
                    .try_fold(0, |all, one| Some(all | one?));
                Ok(Some(Literal::Enum(EnumRef {
                    ty: TypeRef::Native {
                        module: oracle.module(*ty).unwrap_or_default(),
                        name: oracle.name(*ty).to_string(),
                    },
                    scope: Some(name.clone()),
                    key: keys.join("|"),
                    value,
                })))
            }
            Expression::NumericLiteral(_)
            | Expression::BooleanLiteral(_)
            | Expression::NullLiteral(_) => Err(()),
            Expression::UnaryExpression(unary)
                if unary.operator == UnaryOperator::UnaryNegation
                    && matches!(unary.argument, Expression::NumericLiteral(_)) =>
            {
                Err(())
            }
            _ => Ok(None),
        }
    }

    fn enum_value(&self, kind: &Kind<AnyType>, scope: Option<&str>, key: &str) -> Option<i64> {
        match kind {
            Kind::Builtin(ty) => self.types.oracle.enum_value(*ty, scope, key),
            // The enums of the file being compiled are read off its own tree;
            // those of the components it is built on, in other files or in
            // this one, come from what the front end summarised of them.
            Kind::Component(component) => (component.file == self.key)
                .then(|| {
                    self.enums
                        .iter()
                        .filter(|(inline, name, _)| {
                            *inline == component.inline && scope.is_none_or(|scope| scope == name)
                        })
                        .find_map(|(_, _, keys)| {
                            keys.iter().find(|(k, _)| k == key).map(|(_, v)| *v)
                        })
                })
                .flatten()
                .or_else(|| self.types.enum_value(kind, scope, key)),
        }
    }

    /// The key `Qt.key`, or `Qt.scope.key`.
    fn qt_enum(&self, scope: Option<&str>, key: &str) -> Option<EnumRef> {
        let oracle = self.types.oracle;
        let ty = match self.qt {
            Some(qt) => {
                // With a table, only what it lists; without one, any
                // capitalised member of `Qt` is an enum key.
                if !oracle.has_enum_key(qt, scope, key) {
                    return None;
                }
                TypeRef::Native {
                    module: oracle.module(qt).unwrap_or_else(|| "QtQml".into()),
                    name: oracle.name(qt).to_string(),
                }
            }
            None => TypeRef::Native {
                module: "QtQml".into(),
                name: "Qt".into(),
            },
        };
        Some(EnumRef {
            ty,
            scope: scope.map(str::to_string),
            key: key.to_string(),
            value: self.qt.and_then(|qt| oracle.enum_value(qt, scope, key)),
        })
    }

    // ---- literals ---------------------------------------------------------

    /// The value, when it is the same every time it is read.
    fn literal(&mut self, expression: &Expression<'a>, color: bool) -> Option<Literal> {
        Some(match expression {
            Expression::NumericLiteral(number) => Literal::Number(number.value),
            Expression::StringLiteral(string) if color => {
                Literal::Color(string.value.text().into_owned())
            }
            Expression::StringLiteral(string) => {
                let text = string.value.text().into_owned();
                self.spelled.writes(&text);
                Literal::String(text)
            }
            Expression::TemplateLiteral(template) if template.expressions.is_empty() => {
                let text = template.quasis.first()?.value.cooked?.text().into_owned();
                if color {
                    Literal::Color(text)
                } else {
                    self.spelled.writes(&text);
                    Literal::String(text)
                }
            }
            Expression::BooleanLiteral(boolean) => Literal::Bool(boolean.value),
            Expression::NullLiteral(_) => Literal::Null,
            Expression::Identifier(id)
                if id.name == "undefined" && self.is_global(id.name.as_str(), id.span.start) =>
            {
                Literal::Undefined
            }
            Expression::UnaryExpression(unary) => {
                let Expression::NumericLiteral(number) = &unary.argument else {
                    return None;
                };
                match unary.operator {
                    UnaryOperator::UnaryNegation => Literal::Number(-number.value),
                    UnaryOperator::UnaryPlus => Literal::Number(number.value),
                    _ => return None,
                }
            }
            // `(-1)` and `("name")` are expressions to qml6, not values
            // written in the file: a name that is no colour is not refused,
            // and a state's change binds the property. `({ … })` is how an
            // object is written at all.
            Expression::ParenthesizedExpression(inner)
                if matches!(
                    inner.expression,
                    Expression::ObjectExpression(_) | Expression::ArrayExpression(_)
                ) =>
            {
                return self.literal(&inner.expression, false);
            }
            Expression::ParenthesizedExpression(_) => return None,
            Expression::ArrayExpression(array) => {
                let mut items = Vec::new();
                for element in &array.elements {
                    let item = element.as_expression()?;
                    items.push(self.literal(item, false)?);
                }
                Literal::List(items)
            }
            Expression::ObjectExpression(object) => {
                let mut fields = Vec::new();
                for property in &object.properties {
                    let ObjectPropertyKind::ObjectProperty(property) = property else {
                        return None;
                    };
                    if property.key.is_computed() || property.shorthand {
                        return None;
                    }
                    let key = key_name(&property.key)?.into_owned();
                    fields.push((key, self.literal(&property.value, false)?));
                }
                Literal::Object(fields)
            }
            Expression::StaticMemberExpression(_) | Expression::ComputedMemberExpression(_) => {
                Literal::Enum(self.enum_literal(expression)?)
            }
            Expression::TaggedTemplateExpression(_) => return self.message_literal(expression),
            Expression::CallExpression(call)
                if crate::i18n::message::call_message(call).is_some() =>
            {
                return self.message_literal(expression);
            }
            Expression::CallExpression(call) => {
                let (callee, args) = js::call_args(call)?;
                let Expression::Identifier(id) = &call.callee else {
                    return None;
                };
                if !self.is_global(&callee, id.span.start) {
                    return None;
                }
                let (translatable, is_static) = self.translatable(&callee, &args)?;
                self.translations.push(translatable.clone());
                if !is_static {
                    return None;
                }
                match translatable.kind {
                    TranslationKind::NoOp => Literal::String(translatable.source),
                    _ => Literal::Translatable(translatable),
                }
            }
            _ => return None,
        })
    }

    /// A message of `Ljos.Core`'s macros that has no values: the same text
    /// every time, in one language. One with values, or one that is not
    /// right, is the function's to run or to refuse.
    fn message_literal(&mut self, expression: &Expression<'a>) -> Option<Literal> {
        let core = |name: &str, at: u32| {
            self.lookup(name, at).is_some_and(|r| {
                r.roles.is_empty() && matches!(r.target, Some(Target::Global(names::Global::Core)))
            })
        };
        let (name, span) = crate::i18n::message::callee(expression)?;
        if !core(name, span.start) {
            return None;
        }
        let is_macro = |id: &oxc_ast::ast::IdentifierReference<'_>| core(&id.name, id.span.start);
        let call = crate::i18n::message::message_of_in(expression, &is_macro)?.ok()?;
        if call.kind != crate::i18n::message::MacroKind::T
            || !call.placeholders.is_empty()
            || call.given.is_some()
        {
            return None;
        }
        let translatable = message_translatable(&call)?;
        self.translations.push(translatable.clone());
        Some(Literal::Translatable(translatable))
    }

    fn is_global(&self, name: &str, offset: u32) -> bool {
        self.lookup(name, offset)
            .is_some_and(|r| r.roles.is_empty() && matches!(r.target, Some(Target::Global(_))))
    }

    /// What a free name is. In a delegate any name nothing declares may be a
    /// role of the model, except the functions that translate: a text marked
    /// for translation has to be the same text to the tool that lists them
    /// and to the running program, and `qsTr` has to be the file's own (it
    /// carries the context), not the global one a look-up at run time finds.
    /// So is a message of `Ljos.Core`'s macros written out (t`…`,
    /// `t({ … })`, a choice), which is lowered as the file is compiled. Any
    /// other read of a macro's name there (`text: t`, `t(m)`) is the model's
    /// role when the model has one, and `Ljos.Core`'s macro otherwise. Any
    /// other name `Ljos.Core` gives is the same: the model's role, else
    /// `Ljos.Core`'s.
    fn lookup(&self, name: &str, offset: u32) -> Option<Resolution<AnyType>> {
        let mut resolution = self.names.lookup(name, offset)?;
        if resolution.aimed.is_some() {
            return Some(resolution);
        }
        let Some(Target::Context { context, .. }) = resolution.target else {
            return Some(resolution);
        };
        if crate::js::TRANSLATIONS.contains(&name) {
            if let Some(global) = names::global(name) {
                resolution.roles.clear();
                resolution.target = Some(Target::Global(global));
            }
        } else if crate::i18n::message::MACROS.contains(&name) && self.types.imports(names::CORE) {
            if self.is_written(name, offset) {
                resolution.roles.clear();
            } else {
                // The outermost model is still asked first: the macro is
                // what is there when no model has the role.
                resolution.roles.push(context);
            }
            resolution.target = Some(Target::Global(names::Global::Core));
        } else if names::CORE_GLOBALS.contains(&name) && self.types.imports(names::CORE) {
            // `rgba(…)` or `url(…)` in a delegate: a model may have a role
            // of the name, and is asked first, but what no model has is
            // `Ljos.Core`'s, which is no global a look-up at run time finds.
            resolution.roles.push(context);
            resolution.target = Some(Target::Global(names::Global::Core));
        }
        Some(resolution)
    }

    /// Whether the macro's name written at `offset` writes a message out
    /// there: it tags a template, is called with the message's object
    /// (`t({ … })`), or is a choice called. `t(m)` is given a message
    /// someone else wrote.
    fn is_written(&self, name: &str, offset: u32) -> bool {
        let Some(rest) = self
            .source
            .get(offset as usize..)
            .and_then(|rest| rest.strip_prefix(name))
            .map(past_comments)
        else {
            return false;
        };
        if rest.starts_with('`') {
            return true;
        }
        let Some(mut argument) = rest.strip_prefix('(') else {
            return false;
        };
        if !matches!(name, "t" | "msg") {
            return true;
        }
        loop {
            argument = past_comments(argument);
            match argument.strip_prefix('(') {
                Some(inner) => argument = inner,
                None => return argument.starts_with('{'),
            }
        }
    }

    /// `Text.AlignLeft`, `Image.Fill.Stretch`, `C.Text.AlignLeft`,
    /// `Qt.AlignLeft`, and each with its keys in brackets
    /// (`Text["AlignLeft"]`).
    fn enum_literal(&mut self, expression: &Expression<'a>) -> Option<EnumRef> {
        let mut members = Vec::new();
        // The span of the innermost member (`H.SceneGizmo`), which is where
        // a qualified stand-in is written, spaces around the dot and all.
        let mut qualified = None;
        let mut first_is_key = false;
        let mut object = expression;
        loop {
            object = match object {
                Expression::StaticMemberExpression(member) => {
                    members.push(member.property.name.as_str());
                    qualified = Some(member.span);
                    first_is_key = false;
                    &member.object
                }
                Expression::ComputedMemberExpression(member) if !member.optional => {
                    members.push(js::constant_key(&member.expression)?);
                    qualified = Some(member.span);
                    first_is_key = true;
                    &member.object
                }
                _ => break,
            };
        }
        let Expression::Identifier(base) = object else {
            return None;
        };
        members.reverse();
        let name = base.name.as_str();
        if !name.starts_with(|c: char| c.is_ascii_uppercase()) || members.len() > 3 {
            return None;
        }
        let resolution = self.names.lookup(name, base.span.start)?;
        let (found, qualifier, rest) = match resolution.target? {
            Target::Type(found) => (found, None, &members[..]),
            Target::Namespace(source) if first_is_key && is_script_source(&source) => return None,
            Target::Namespace(_) => {
                let (ty, rest) = members.split_first()?;
                if self.types.listed_script(Some(name), ty).is_some() {
                    return None;
                }
                (self.types.find(&[name, ty])?, Some(name), rest)
            }
            // A file of Ljós's API has no `Qt`: the script is compiled, and
            // reports it (docs/DIALECT.md §4.3.1).
            Target::Global(_) if name == "Qt" && self.ljos_ui => return None,
            Target::Global(_) if name == "Qt" => {
                return match members.as_slice() {
                    [key] if is_key_name(key) => self.qt_enum(None, key),
                    _ => None,
                };
            }
            _ => return None,
        };
        let (scope, key) = match rest {
            [key] => (None, *key),
            [scope, key] => (Some(*scope), *key),
            _ => return None,
        };
        if !is_key_name(key) || !self.types.is_key(&found.kind, scope, key) {
            return None;
        }
        // A key read of a type that stands in is told where the type is
        // read, as any other read of it is: an Item has the key too, so
        // the value is right, but what only the missing type has is not.
        if let Origin::StandIn(uri) = &found.origin {
            let uri = uri.clone();
            match qualifier {
                Some(qualifier) => {
                    if let Some(span) = qualified {
                        self.stood_in_at(&[qualifier, members[0]], &uri, span);
                    }
                }
                None => self.stood_in_at(&[name], &uri, base.span),
            }
        }
        Some(EnumRef {
            ty: self.type_ref(&found, qualifier),
            scope: scope.map(str::to_string),
            key: key.to_string(),
            value: self.enum_value(&found.kind, scope, key),
        })
    }

    /// What a call of a translation function marks, and whether every
    /// argument is a literal.
    fn translatable(&self, callee: &str, args: &[ArgValue]) -> Option<(Translatable, bool)> {
        let mut is_static = args.iter().all(|a| !matches!(a, ArgValue::Other));
        let text = |index: usize| match args.get(index) {
            Some(ArgValue::Str(text)) => Some(text.clone()),
            _ => None,
        };
        let (kind, context, source, comment, n) = match callee {
            "qsTr" => (
                TranslationKind::Text,
                Some(self.context.clone()),
                0,
                Some(1),
                Some(2),
            ),
            "qsTranslate" => (TranslationKind::Text, None, 1, Some(2), Some(3)),
            "qsTrId" => (TranslationKind::Id, Some(String::new()), 0, None, Some(1)),
            "qsTrNoOp" | "QT_TR_NOOP" => (
                TranslationKind::NoOp,
                Some(self.context.clone()),
                0,
                Some(1),
                None,
            ),
            "qsTranslateNoOp" | "QT_TRANSLATE_NOOP" => {
                (TranslationKind::NoOp, None, 1, Some(2), None)
            }
            "qsTrIdNoOp" | "QT_TRID_NOOP" => {
                (TranslationKind::NoOp, Some(String::new()), 0, None, None)
            }
            _ => return None,
        };
        let context = match context {
            Some(context) => context,
            None => text(0)?,
        };
        let source = text(source)?;
        let comment = comment.and_then(text);
        let (plural, is_plural) = match n.and_then(|n| args.get(n)) {
            Some(ArgValue::Num(n)) => (Some(*n as i64), true),
            Some(_) => {
                is_static = false;
                (None, true)
            }
            None => (None, false),
        };
        Some((
            Translatable {
                kind,
                context,
                source,
                comment,
                plural,
                is_plural,
                id: None,
                placeholders: Vec::new(),
            },
            is_static,
        ))
    }

    // ---- the file ---------------------------------------------------------

    /// What a `.ljos` file sees without importing it (docs/DIALECT.md
    /// §4.24), as the imports the runtime reads, in the prelude's order.
    /// They go after the file's own: the engine takes the first import
    /// that has a name, and the checker looks in the prelude last, so a
    /// name the file imports (a module's `Pages`) is that one at run time
    /// too, not the prelude's. One the file writes itself, or one the type
    /// table does not have, is left out.
    fn prelude_imports(&self, document: &LjosDocument<'a>) -> Vec<Import> {
        let has_prelude = self
            .project
            .front
            .summary(self.key)
            .is_some_and(|summary| summary.prelude());
        if !has_prelude {
            return Vec::new();
        }
        ljos_front::imports::PRELUDE
            .iter()
            .filter(|uri| self.types.oracle.has_module(uri))
            .filter(|uri| {
                !document.imports.iter().any(|import| {
                    import.alias.is_none()
                        && matches!(&import.source,
                            LjosImportSource::Module(name) if name.to_string() == **uri)
                })
            })
            .map(|uri| Import {
                source: ImportSource::Module((*uri).to_string()),
                version: None,
                alias: None,
                in_project: self.project.front.has_module(uri),
                stands_in: false,
                stood_in: None,
                implicit: true,
            })
            .collect()
    }

    /// The scripts the file imports by path and those a `qmldir` lists that
    /// it reads, then those they import, each once. A script that leads to
    /// one that is not there, or back to itself, does not load, nor does the
    /// file: Qt says the script is unavailable.
    fn scripts(&mut self, document: &LjosDocument<'a>) -> Vec<Script> {
        let mut scripts: Vec<Script> = Vec::new();
        let imports = document
            .imports
            .iter()
            .filter_map(|import| match &import.source {
                LjosImportSource::Path(path) if ljos_front::project::is_script(path) => {
                    Some((path.to_string(), import.span, false))
                }
                _ => None,
            });
        let mut wanted: VecDeque<(String, Span, bool)> = imports.collect();
        // DECISION: a script a `qmldir` lists goes with the file only where
        // the file, or a script it imports, reads it: Qt runs every script
        // of a module it imports as it loads the file, read or not.
        let listed = std::mem::take(&mut self.listed);
        wanted.extend(listed.into_iter().map(|(path, span)| (path, span, true)));
        let mut tried: HashSet<String> = HashSet::new();
        while let Some((path, span, listed)) = wanted.pop_front() {
            if !tried.insert(path.clone()) {
                continue;
            }
            let own = scripts.len();
            self.add_script(&mut scripts, &path, span, listed);
            for script in &scripts[own..] {
                let read = script
                    .names
                    .iter()
                    .flat_map(|name| scripts_given(&name.arg));
                wanted.extend(read.map(|path| (path.to_owned(), span, true)));
            }
        }
        // The modules its `Worker`s run, by the path each writes, which is
        // how the runtime finds one: they run on a thread with no parser,
        // so they go erased, with the file, or not at all. Shipping one
        // makes nothing on this thread; only an import is made here.
        for (path, span) in check::written_modules(document) {
            if scripts.iter().any(|s| s.path == path) {
                continue;
            }
            let key = self.project.front().import_dir(self.key, path);
            let Some(text) = self.project.script(&key) else {
                continue;
            };
            let script = crate::script::lower(path, &key, text, self.project.front());
            if let Some(trouble) = self.unavailable(&script, &mut vec![key.clone()]) {
                self.diagnostics.push(Diagnostic::error(
                    Code::ScriptUnavailable,
                    format!("the worker module \"{path}\" is unavailable: {trouble}"),
                    self.span(span),
                ));
            }
            scripts.push(script);
        }
        // Those only scripts import, after the file's own, so a lookup by
        // the path the file writes finds its own first.
        let mut next = 0;
        while next < scripts.len() {
            let wanted: Vec<String> = scripts[next]
                .imports
                .iter()
                .map(|i| i.key.clone())
                .collect();
            next += 1;
            for key in wanted {
                if scripts.iter().any(|s| s.key == key) {
                    continue;
                }
                if let Some(text) = self.project.script(&key) {
                    let front = self.project.front();
                    scripts.push(crate::script::lower("", &key, text, front));
                }
            }
        }
        scripts
    }

    /// Adds the script at `path`, as the file reaches it, to `scripts`:
    /// one it imports there, or one a `qmldir` lists that `span` reads.
    fn add_script(&mut self, scripts: &mut Vec<Script>, path: &str, span: Span, listed: bool) {
        let key = self.project.front().import_dir(self.key, path);
        // `import * as L` and `import { a }` of one script lower to two of
        // QML's imports of it; it is still one script. Written two ways
        // (`./logic.ts`, `./sub/../logic.ts`), it is one script the engine
        // finds by either: by key it is made once.
        if let Some(same) = scripts.iter().find(|script| script.key == key) {
            if !scripts.iter().any(|script| script.path == path) {
                let spelled = Script {
                    path: path.to_owned(),
                    ..same.clone()
                };
                scripts.push(spelled);
            }
            return;
        }
        let Some(text) = self.project.script(&key) else {
            // The project's directory is the boundary of what is read: a
            // script past it is never loaded, so every use of it would go
            // unchecked and fail only when it runs. So would one that is
            // there and cannot be read.
            //
            // DECISION: one a `qmldir` lists that is not there is an error
            // where it is read. Qt says so of every file that imports the
            // module, whether it reads the script or not.
            let missing = || listed.then(|| "the qmldir lists it, and it is not there".to_owned());
            if let Some(why) = why_not_read(self.project, &key).or_else(missing) {
                self.diagnostics.push(Diagnostic::error(
                    Code::ScriptUnavailable,
                    format!("the script \"{path}\" is unavailable: {why}"),
                    self.span(span),
                ));
            }
            return;
        };
        let crate::script::Lowered {
            mut script,
            reads,
            yields,
            spelled,
        } = crate::script::lower_for(path, &key, text, self.project.front(), Some(&*self));
        self.spelled.extend(spelled);
        script.names = self.script_names(&reads);
        for at in yields {
            let line = 1 + text[..at as usize].matches('\n').count();
            self.diagnostics.push(Diagnostic::error(
                Code::Semantic,
                format!("the script \"{path}\", line {line}: {YIELDS_IN_CHAIN}"),
                self.span(span),
            ));
        }
        if let Some(trouble) = self.unavailable(&script, &mut vec![key.clone()]) {
            self.diagnostics.push(Diagnostic::error(
                Code::ScriptUnavailable,
                format!("the script \"{path}\" is unavailable: {trouble}"),
                self.span(span),
            ));
        }
        scripts.push(script);
    }

    /// What `reads`, the names a script reads by this file's imports, are.
    /// Each is what the file itself reads by the name.
    fn script_names(&self, reads: &[crate::script::Read]) -> Vec<Param> {
        use crate::script::Used;
        let mut names: Vec<Param> = Vec::new();
        let mut give = |name: String, arg: Arg| {
            if !names.iter().any(|known| known.name == name) {
                names.push(Param { name, arg });
            }
        };
        let of_type = |found: &Found<AnyType>, alias: Option<&str>| {
            let ty = self.type_ref(found, alias);
            if self.types.is_singleton(&found.kind) {
                Arg::Singleton(ty)
            } else {
                Arg::Type(ty)
            }
        };
        // Which types a script comes to read of an import it keeps, or reads
        // by a name it works out, is known only as it runs: it is given
        // each, whatever else it reads of the import.
        let whole: HashSet<&str> = reads
            .iter()
            .filter(|read| matches!(read.used, Used::Whole))
            .map(|read| read.name.as_str())
            .collect();
        for read in reads {
            let name = &read.name;
            let Some(source) = self.types.import_named(name) else {
                if let Some(found) = self.types.find(&[name]) {
                    give(name.clone(), of_type(&found, None));
                }
                continue;
            };
            let is_script = is_script_source(&source);
            if whole.contains(name.as_str()) && !is_script {
                give(
                    name.clone(),
                    Arg::Types {
                        alias: name.clone(),
                        object: ObjRef {
                            component: CompIdx(0),
                            object: ObjIdx(0),
                        },
                        types: self.named_types(name),
                        scripts: self.named_scripts(name),
                    },
                );
                continue;
            }
            give(
                name.clone(),
                Arg::Namespace {
                    alias: name.clone(),
                    source: import_source(&source),
                },
            );
            let Used::Member(ty) = &read.used else {
                continue;
            };
            if is_script {
                continue;
            }
            let member = format!("{name}.{ty}");
            if let Some(script) = self.listed_script(name, ty) {
                give(
                    member.clone(),
                    Arg::Namespace {
                        alias: member,
                        source: ImportSource::Path(script),
                    },
                );
            } else if is_key_name(ty)
                && let Some(found) = self.types.find(&[name, ty])
            {
                give(member, of_type(&found, Some(name)));
            }
        }
        names
    }

    /// Why `script` cannot be made, if it cannot: a script it leads to is
    /// not in the project, or leads back to one of `chain`.
    fn unavailable(&self, script: &Script, chain: &mut Vec<String>) -> Option<String> {
        for import in &script.imports {
            if let Some(at) = chain.iter().position(|key| *key == import.key) {
                let mut cycle = chain[at..].to_vec();
                cycle.push(import.key.clone());
                return Some(format!("its imports go round: {}", cycle.join(" -> ")));
            }
            let Some(text) = self.project.script(&import.key) else {
                if let Some(why) = why_not_read(self.project, &import.key) {
                    return Some(format!(
                        "\"{}\" imports \"{}\", which {}",
                        script.key,
                        import.path,
                        why.trim_start_matches("it ")
                    ));
                }
                return Some(format!(
                    "\"{}\" imports \"{}\", which is not there",
                    script.key, import.path
                ));
            };
            let inner = crate::script::lower("", &import.key, text, self.project.front());
            chain.push(import.key.clone());
            let trouble = self.unavailable(&inner, chain);
            chain.pop();
            if trouble.is_some() {
                return trouble;
            }
        }
        None
    }

    /// The types a script of the file may read off an object. The `Qt` it
    /// may read so is the file's own.
    fn names_off_objects(&mut self, document: &LjosDocument<'a>) -> Vec<NamedType> {
        if self.ljos_ui {
            return Vec::new();
        }
        let spelled = std::mem::take(&mut self.spelled);
        self.qt_behind |= spelled.has("Qt")
            && document.imports.iter().any(|import| {
                import.alias.is_none()
                    && matches!(&import.source, LjosImportSource::Module(name)
                        if ImportSource::Module(name.to_string()).has_qt_object())
            });
        let aliases: Vec<&str> = document
            .imports
            .iter()
            .filter(|import| match &import.source {
                LjosImportSource::Module(_) => true,
                LjosImportSource::Path(path) => {
                    !ljos_front::project::is_script(path) && !ljos_ir::is_shader_path(path)
                }
            })
            .filter_map(|import| Some(import.alias.as_ref()?.name.as_str()))
            .collect();
        self.named_in_scope(&spelled, &aliases)
    }

    fn finish(mut self, document: &LjosDocument<'a>) -> Compiled {
        let mut stood_in = self.stood_in();
        let scripts = self.scripts(document);
        let named = self.names_off_objects(document);
        let tree = self.tree;
        let mut inline = Vec::new();
        for (index, context) in tree.contexts.iter().enumerate() {
            let component = &mut self.components[index];
            component.kind = match context.outer {
                None if index == 0 => {
                    component.name = stem(self.key).to_string();
                    component.id = self.key.to_string();
                    ComponentKind::File
                }
                None => {
                    inline.push(component.name.clone());
                    ComponentKind::Inline
                }
                Some(outer) => {
                    component.name = tree.objects[context.root].name.clone();
                    ComponentKind::Template {
                        outer: CompIdx(outer as u32),
                        is_delegate: context.is_delegate,
                    }
                }
            };
        }
        for (index, component) in self.components.iter_mut().enumerate() {
            let names: &[String] = if index == 0 { &inline } else { &[] };
            component.signature = ComponentSignature::of(component.root(), names);
        }
        let mut translations = Vec::new();
        for translatable in std::mem::take(&mut self.translations) {
            if !translations.contains(&translatable) {
                translations.push(translatable);
            }
        }
        let mut source = format!(
            "// {}.qml, compiled by ljos_compiler: a function per binding, handler and method.\n",
            self.key
        );
        if self.translates {
            // `qsTr` looks a text up in the file's context, which a script
            // cannot know: the module binds its own `qsTr` to it, over the
            // global one. `qsTranslate` and `qsTrId` carry theirs.
            source.push_str(&format!(
                "const qsTr = {TR_IN}({});\n",
                js_string(&self.context)
            ));
        }
        // Read before `self.functions` is taken apart below.
        let prelude = self.prelude_imports(document);
        let mut functions = Vec::new();
        for (function, code) in self.functions {
            source.push('\n');
            source.push_str(&code);
            functions.push(function);
        }
        if !self.cores.is_empty() {
            // What `Ljos.Core` gives is not a global: the module takes what
            // it names from the runtime, so a file that does not import it
            // has none of it. `url` is the file's own, as `Qt.resolvedUrl`
            // is. At the end, so no line moves.
            let given: Vec<&str> = self
                .cores
                .iter()
                .map(String::as_str)
                .filter(|name| *name != "url")
                .collect();
            if !given.is_empty() {
                source.push_str(&format!(
                    "\nconst {{ {} }} = globalThis.{CORE};\n",
                    given.join(", ")
                ));
            }
            if self.cores.contains("url") {
                let qt = if self.ljos_ui { FILE_QT } else { "Qt" };
                source.push_str(&format!("\nconst url = (u) => {qt}.resolvedUrl(u);\n"));
            }
        }
        if !self.qualified_cores.is_empty() {
            let given: Vec<String> = self
                .qualified_cores
                .iter()
                .filter(|name| *name != "url")
                .map(|name| format!("{name}: {}{name}", expressions::QUALIFIED_CORE))
                .collect();
            if !given.is_empty() {
                source.push_str(&format!(
                    "\nconst {{ {} }} = globalThis.{CORE};\n",
                    given.join(", ")
                ));
            }
            if self.qualified_cores.contains("url") {
                let qt = if self.ljos_ui { FILE_QT } else { "Qt" };
                source.push_str(&format!(
                    "\nconst {}url = (u) => {qt}.resolvedUrl(u);\n",
                    expressions::QUALIFIED_CORE
                ));
            }
        }
        if self.ljos_ui {
            // A file of Ljós's API has no `Qt` (docs/DIALECT.md §4.3.1): the
            // module's own name hides the global, so a script that reaches
            // for it as it runs finds nothing. `url` resolves against the
            // file through a `Qt` only the module's helper can name.
            if self.cores.contains("url") || self.qualified_cores.contains("url") {
                source.push_str(&format!(
                    "\nlet {FILE_QT} = globalThis.Qt;\nexport function {AT}(url) {{\n  {FILE_QT} = globalThis.{QT_AT}(url);\n}}\n"
                ));
            }
            source.push_str("\nconst Qt = undefined;\n");
        } else if self.qt_behind || MAKERS.iter().any(|maker| source.contains(maker)) {
            // What a script makes by address is addressed from its own
            // file, which only the running program can place: the module
            // has a `Qt` of its own, and the runtime says where the file
            // is before it runs anything. At the end, so no line moves. The
            // `Qt` a key finds behind an import (`Q[key]`) is that one, so a
            // file that may read it has it too.
            source.push_str(&format!(
                "\nlet Qt = globalThis.Qt;\nexport function {AT}(url) {{\n  Qt = globalThis.{QT_AT}(url);\n}}\n"
            ));
        }
        // What the singletons the file names can be asked without a script.
        let mut invocable = Vec::new();
        let mut asked: HashSet<&str> = HashSet::new();
        let params = self.exprs.iter().flat_map(|binding| &binding.params);
        for ty in params.flat_map(|param| singletons(&param.arg)) {
            if let TypeRef::Component { file, inline: None } = ty
                && file != self.key
                && asked.insert(file)
            {
                let functions = self.project.pure_functions(file);
                if !functions.is_empty() {
                    invocable.push(Invocable {
                        ty: ty.clone(),
                        functions: functions.to_vec(),
                    });
                }
            }
        }
        let mut file = CompiledFile {
            version: IR_VERSION,
            file: self.key.to_string(),
            dialect: self.project.dialect(self.key),
            source_hash: *blake3::hash(self.original.as_bytes()).as_bytes(),
            imports: document
                .imports
                .iter()
                .map(|import| Import {
                    source: match &import.source {
                        LjosImportSource::Module(name) => ImportSource::Module(name.to_string()),
                        LjosImportSource::Path(path) => ImportSource::Path(path.to_string()),
                    },
                    version: import.version.map(str::to_string),
                    alias: import.alias.as_ref().map(|alias| alias.name.to_string()),
                    in_project: matches!(
                        &import.source,
                        LjosImportSource::Module(name) if self.project.front.has_module(&name.to_string())
                    ),
                    stands_in: matches!(
                        &import.source,
                        LjosImportSource::Module(name) if self.types.oracle.stands_in(&name.to_string())
                            && !self.project.front.has_module(&name.to_string())
                    ),
                    stood_in: match &import.source {
                        LjosImportSource::Module(name)
                            if self.types.oracle.stands_in(&name.to_string())
                                && !self.project.front.has_module(&name.to_string())
                                && self.types.oracle.builds_part_of(&name.to_string()) =>
                        {
                            Some(stood_in.remove(&name.to_string()).unwrap_or_default())
                        }
                        _ => None,
                    },
                    implicit: false,
                })
                .chain(prelude)
                .collect(),
            pragmas: document
                .pragmas
                .iter()
                .map(|pragma| Pragma {
                    name: pragma.name.to_string(),
                    value: pragma.value.map(str::to_string),
                })
                .collect(),
            components: self.components,
            exprs: self.exprs,
            translations,
            js: JsModule { source, functions },
            invocable,
            scripts,
            through: self.through,
            stripped: None,
            named,
            // `compile_alone` fills it: what the comments say is read from
            // the text before anything is compiled.
            docs: Docs::default(),
        };
        // A template is known by where it is written, which is only known
        // once every key is: templates come after what they are written in.
        let mut nth: HashMap<String, u32> = HashMap::new();
        for (index, template) in self.templates.iter().enumerate() {
            let Some((owner, property)) = template else {
                continue;
            };
            let key = file.object_key(*owner);
            let mut id = key.component.clone();
            for segment in &key.segments {
                id.push('/');
                id.push_str(&segment_text(segment));
            }
            id.push('.');
            id.push_str(property);
            let count = nth.entry(id.clone()).or_insert(0);
            if *count > 0 {
                id.push_str(&format!("[{count}]"));
            }
            *count += 1;
            file.components[index].id = id;
        }
        file.note_facts();
        crate::tier1::compile(&mut file);
        Compiled {
            file,
            diagnostics: self.diagnostics,
            modules: self.modules,
            reads: self.reads,
        }
    }
}

/// A statement as a function body.
fn block(body: &str) -> String {
    if body.trim_start().starts_with('{') {
        body.to_string()
    } else {
        format!("{{\n  {body}\n}}")
    }
}

/// The plan for a type's name alone right of `instanceof`. A type that
/// attaches is, as a value, what it attached to the scope object; to
/// `instanceof` it is still the type (`tip instanceof ToolTip`), as in Qt.
fn the_type(plan: Plan) -> Plan {
    let Resolved::Attached { ty, member } = &plan.resolved else {
        return plan;
    };
    if !member.is_empty() {
        return plan;
    }
    // The attached object's parameter, `$a_ToolTip` or `$a_C_ToolTip`
    // through a namespace, names the type's the same way.
    let through = match &plan.param {
        Some(Param { name, .. }) if name.starts_with("$a_") => format!("$t_{}", &name[3..]),
        _ => format!("$t_{}", type_name(ty)),
    };
    Plan {
        resolved: Resolved::Type(ty.clone()),
        param: Some(Param {
            name: through.clone(),
            arg: Arg::Type(ty.clone()),
        }),
        rewrite: None,
        replace: Some((through, plan.replace.map_or(0, |(_, members)| members))),
    }
}

/// The plan for a name the script assigns to. A name the running program
/// supplies reaches a script by value, and assigning to a value changes
/// nothing but the script's copy: such a name is read and written through
/// the object that has it instead.
fn held(plan: Plan) -> Plan {
    let Some(Param { name, arg }) = &plan.param else {
        return plan;
    };
    let (component, fallback, core) = match arg {
        Arg::Context {
            component,
            fallback,
            ..
        } => match fallback.as_deref() {
            Some(Arg::Property { object, .. }) => (*component, Some(*object), false),
            // An outer context is on the way out from the inner one.
            None | Some(Arg::Context { .. }) => (*component, None, false),
            // A macro's name a model's role may have: the role is written,
            // and without one the script has the macro to change.
            Some(Arg::Core(_)) => (*component, None, true),
            // An id or a type: nothing an assignment can change.
            Some(_) => return plan,
        },
        Arg::Dynamic(_) => (None, None, false),
        _ => return plan,
    };
    let through = format!("$w_{name}");
    Plan {
        resolved: plan.resolved,
        param: Some(Param {
            name: through.clone(),
            arg: Arg::Holder {
                component,
                name: name.clone(),
                fallback,
                core,
            },
        }),
        rewrite: Some(through),
        replace: None,
    }
}

/// The global that gives what `object[name]` is for a write to one of its
/// members: the member itself, or a stand-in for a value type that writes
/// the changed value back. The engine defines it, and [`VALUE_IN`].
pub(crate) const VALUE_AT: &str = "__ljos_vt";

/// The same for a variable: `(value, put)`, where `put` assigns to it.
pub(crate) const VALUE_IN: &str = "__ljos_vl";

/// The same for a variable that keeps where its value was read from:
/// `(value, place, put)`. The changed value is written to the place too.
pub(crate) const VALUE_HELD: &str = "__ljos_vp";

/// `(object, name)`: the place a variable's value is read from, with the
/// value it read (`.v`).
pub(crate) const PLACE: &str = "__ljos_place";

/// `(value, place)`: the place of a variable given the value of another
/// one, which keeps `place` beside it.
pub(crate) const PLACE_OF: &str = "__ljos_placeOf";

/// What the variable that keeps a variable's place is named after it.
pub(crate) const HELD: &str = "$ljos";

/// A variable, for a write to one of its members. It has to start with a
/// name: QML is mostly written without semicolons, and a line that starts
/// with a parenthesis would be read as a call of the line before. `on` is
/// what it is known to hold.
fn value_in(name: &str, on: Option<js::On>) -> String {
    format!(
        "{VALUE_IN}({name}, ($v) => {name} = $v{})",
        js::On::mark(on)
    )
}

/// The global that gives back what a name is, or throws a ReferenceError
/// for it when the engine found nothing of that name
/// ([`ljos_ir::Arg::Dynamic`]). The engine defines it, and [`KNOWN`].
const NAMED: &str = "__ljos_named";

/// The same for `typeof name`, which is `"undefined"` and no error where
/// nothing has the name.
const KNOWN: &str = "__ljos_known";

/// A name nothing in sight declares, where its value is read: what the
/// engine found for it, or a ReferenceError. Like [`value_in`] it starts
/// with a name.
fn read_or_throw(name: &str) -> String {
    format!("{NAMED}({name}, {name:?})")
}

/// [`read_or_throw`] as the name is written.
fn or_throw(free: &js::Free) -> String {
    let name = &free.name;
    let read = if free.asked {
        format!("{KNOWN}({name})")
    } else {
        read_or_throw(name)
    };
    match (free.shorthand, free.constructed) {
        (true, _) => format!("{name}: {read}"),
        (false, true) => format!("({read})"),
        (false, false) => read,
    }
}

/// `value as Type`, compiled: the value where it is one of the type, else
/// null. The engine defines it.
pub(crate) const CAST: &str = "__ljos_as";

/// The value types by name, as a script reads them (`v as int`). A cast to
/// one of these makes a value of the type of what is none. The engine
/// defines it.
pub(crate) const VALUE_TYPES: &str = "__ljos_valueTypes";

/// [`VALUE_TYPES`] in a file of `pragma ValueTypeBehavior: Assertable`: a
/// cast to one of these gives a value of the type or nothing.
pub(crate) const VALUE_TYPES_ASSERTED: &str = "__ljos_valueTypesAsserted";

/// The global that gives what a type attached to an object. The engine
/// defines it.
pub(crate) const ATTACHED: &str = "__ljos_att";

/// `a?.b.Window`, compiled: `a` and the rest of the chain after the `?.`
/// as a function of it, which is not called when `a` is nothing. The
/// engine defines it.
pub(crate) const OPTIONAL: &str = "__ljos_opt";

/// `a.f?.().Window`, compiled: `a`, a function that reads `f` off it, and
/// the rest of the chain as a function of `f` called on `a`. The engine
/// defines it.
pub(crate) const OPTIONAL_CALL: &str = "__ljos_optc";

/// [`OPTIONAL_CALL`] where the chain waits (`a[await k]?.().Window`).
pub(crate) const OPTIONAL_CALL_WAITS: &str = "__ljos_optca";

/// The parameter of the rest of a chain after its `n`th `?.`, followed by
/// `n`.
pub(crate) const CHAIN_LINK: &str = "__ljos_o";

/// The parameter of what reads a callee off its object, followed by the
/// number of its `?.`.
pub(crate) const CHAIN_THIS: &str = "__ljos_t";

/// `__ljos_single($s_Theme)`: the one object a singleton type is, made on
/// the first call. What the function is given for the type only stands for
/// it.
pub(crate) const SINGLETON: &str = "__ljos_single";

/// The members of `Qt` that read an address from the file that asks.
pub(crate) const MAKERS: [&str; 3] = ["createComponent", "createQmlObject", "resolvedUrl"];

/// The export the runtime calls with the address of the module's file.
const AT: &str = "__ljos_at";

/// The runtime's maker of a module's `Qt`: `(url) => Qt`.
const QT_AT: &str = "__ljos_qt";

/// The runtime's object of what `Ljos.Core` gives a file that imports it.
pub(crate) const CORE: &str = "__ljos_core";

/// The `Qt` a file of Ljós's API resolves its `url(…)` against, under a
/// name its scripts cannot write.
const FILE_QT: &str = "__ljos_fileQt";

/// The runtime's maker of a file's `qsTr`: `(context) => qsTr`.
const TR_IN: &str = "__ljos_qsTr";

/// The names the compiled code is given beside the file's own. They share
/// one scope: a module's export ([`AT`]) shadows a global of the same name
/// ([`PLACE`]) in that module alone, so two of them alike would break only
/// the files that use both.
const HELPERS: [&str; 17] = [
    VALUE_AT,
    VALUE_IN,
    VALUE_HELD,
    PLACE,
    PLACE_OF,
    NAMED,
    KNOWN,
    CAST,
    VALUE_TYPES,
    VALUE_TYPES_ASSERTED,
    ATTACHED,
    SINGLETON,
    AT,
    QT_AT,
    TR_IN,
    CORE,
    FILE_QT,
];

const _: () = assert!(
    all_differ(&HELPERS),
    "two of the compiler's helpers share a name"
);

const fn all_differ(names: &[&str]) -> bool {
    let mut i = 0;
    while i < names.len() {
        let mut j = i + 1;
        while j < names.len() {
            if same(names[i].as_bytes(), names[j].as_bytes()) {
                return false;
            }
            j += 1;
        }
        i += 1;
    }
    true
}

const fn same(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut k = 0;
    while k < a.len() {
        if a[k] != b[k] {
            return false;
        }
        k += 1;
    }
    true
}

/// A string as a JavaScript literal.
/// What a catalogue lists of a message: `None` for `t(m)` of a message
/// made elsewhere, which has its own.
pub(crate) fn message_translatable(
    call: &crate::i18n::message::MessageCall,
) -> Option<Translatable> {
    let source = call.message.clone().or_else(|| call.id.clone())?;
    Some(Translatable {
        kind: TranslationKind::Message,
        context: call.context.clone().unwrap_or_default(),
        source,
        comment: call.comment.clone(),
        plural: None,
        is_plural: false,
        id: call.id.clone(),
        placeholders: call.placeholders.iter().map(|p| p.name.clone()).collect(),
    })
}

pub(crate) fn js_string(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            // The two line ends JavaScript has besides those, and what
            // cannot be seen.
            c if c.is_control() || c == '\u{2028}' || c == '\u{2029}' => {
                out.push_str(&format!("\\u{:04x}", c as u32));
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// The name of a type, without its module.
fn type_name(ty: &TypeRef) -> &str {
    match ty {
        TypeRef::Native { name, .. } | TypeRef::Unresolved(name) => name,
        TypeRef::Component { file, inline } => inline.as_deref().unwrap_or(component_name(file)),
    }
}

/// The singletons a script is given as `arg`.
fn singletons(arg: &Arg) -> impl Iterator<Item = &TypeRef> {
    let (one, behind) = match arg {
        Arg::Singleton(ty) => (Some(ty), &[][..]),
        Arg::Types { types, .. } => (None, &types[..]),
        _ => (None, &[][..]),
    };
    let behind = behind.iter();
    let behind = behind.filter(|named| named.kind == NamedTypeKind::Singleton);
    one.into_iter().chain(behind.map(|named| &named.ty))
}

impl crate::script::Importer for Compiler<'_, '_, '_> {
    fn has(&self, name: &str) -> bool {
        is_key_name(name)
            && (self.types.import_named(name).is_some() || self.types.find(&[name]).is_some())
    }

    fn shadows_global(&self, name: &str) -> bool {
        self.types.shadows_global(name)
    }

    fn attaching(&self, path: &[&str]) -> Option<(String, String)> {
        self.attaches(path)
    }
}

/// The ways from the file to the scripts `arg` hands a script.
fn scripts_given(arg: &Arg) -> Vec<&str> {
    match arg {
        Arg::Namespace {
            source: ImportSource::Path(path),
            ..
        } if ljos_front::project::is_script(path) => vec![path],
        Arg::Types { scripts, .. } => scripts.iter().map(|script| script.path.as_str()).collect(),
        _ => Vec::new(),
    }
}

fn is_key_name(name: &str) -> bool {
    name.starts_with(|c: char| c.is_ascii_uppercase())
}

/// Why a file past the project's directory cannot be used, and what to
/// do ([`why_not_read`]).
const OUTSIDE_PROJECT: &str = "it is outside the project's directory, and only the files below \
                               that directory are read; move it in, or check and run the \
                               directory that holds both";

/// Whether the key a path of a file resolves to is past the project's
/// directory: one that climbs out of it, or one on the disk outside it.
fn outside_project(key: &str) -> bool {
    key == ".." || key.starts_with("../") || key.starts_with('/')
}

/// The modules the Workers written in a file whose text is `source` run, as
/// it writes them; its scripts are `scripts`.
pub(crate) fn worker_modules(source: &str, scripts: ljos_syntax::Scripts) -> Vec<String> {
    // Most files write no Worker, and are not parsed to learn so.
    if !source.contains("Worker") {
        return Vec::new();
    }
    let allocator = Allocator::default();
    let lowered = ljos_syntax::parse_lowered_as(&allocator, source, scripts);
    check::written_modules(&lowered.parsed.document)
        .into_iter()
        .map(|(path, _)| path.to_owned())
        .collect()
}

/// The shaders the file `key` imports that are there and cannot be read
/// ([`Project::unread_import`]).
fn unread_shaders(
    project: &Project,
    key: &str,
    document: &LjosDocument<'_>,
    span: impl Fn(Span) -> SourceSpan,
) -> Vec<Diagnostic> {
    let paths = document.imports.iter().filter_map(|import| {
        let LjosImportSource::Path(path) = &import.source else {
            return None;
        };
        ljos_front::project::is_shader(path).then_some((path, import.span))
    });
    paths
        .filter_map(|(path, at)| {
            let shader = project.front().import_dir(key, path);
            let why = why_unread(project, &shader)?;
            Some(Diagnostic::error(
                Code::ScriptUnavailable,
                format!("the shader \"{path}\" is unavailable: {why}"),
                span(at),
            ))
        })
        .collect()
}

/// Why the project does not have the script `key` though it may be there:
/// it cannot be read, or it is [`outside_project`] and nothing looked for
/// it there (`ljos test` does). Said of a script, a module a module imports
/// and a worker's module.
fn why_not_read(project: &Project, key: &str) -> Option<String> {
    why_unread(project, key).or_else(|| outside_project(key).then(|| OUTSIDE_PROJECT.to_owned()))
}

/// Why the script or the shader `key` was not read, where it is there and
/// was not: said after "is unavailable: ".
fn why_unread(project: &Project, key: &str) -> Option<String> {
    let why = project.unread_import(key)?;
    Some(if why.starts_with("cannot ") {
        format!("it {why}")
    } else {
        format!("it is {why}")
    })
}

/// `Main` of `app/Main`, and `Form.ui` of `app/Form.ui`: `qsTr`'s context
/// and the class name of the file's component. What files use it by is
/// [`component_name`].
fn stem(key: &str) -> &str {
    key.rsplit('/').next().unwrap_or(key)
}

fn segment_text(segment: &KeySeg) -> String {
    match segment {
        KeySeg::Id(id) => id.clone(),
        KeySeg::Named(name) => format!("'{name}'"),
        KeySeg::ModelRow(row) => format!("[{row}]"),
        KeySeg::Typed { ty, nth } => format!("{ty}[{nth}]"),
    }
}

/// Whether an import is of a script. Such a name is two things: the types
/// of the Controllers the module makes (`Size.Breakpoint { }`), and the
/// module's own object. `Size["Breakpoint"]` reads the object, whose export
/// is the value `controller({ … })` gave, as `Size[name]` and
/// `const { Breakpoint } = Size` do; the file a Controller is made into
/// reads its functions so (`controller.rs`).
fn is_script_source(source: &Source) -> bool {
    matches!(source, Source::Path(path) if ljos_front::project::is_script(path))
}

fn import_source(source: &Source) -> ImportSource {
    match source {
        Source::Module(uri) => ImportSource::Module(uri.clone()),
        Source::Path(path) => ImportSource::Path(path.clone()),
    }
}

#[derive(Clone, Copy)]
enum Declared {
    Property,
    Signal,
    Method,
}

/// The names of Qt's script environment that no member may have: its
/// globals (Qt 6.11.2, by declaring each with qml6).
const SCRIPT_GLOBALS: &[&str] = &[
    "Array",
    "ArrayBuffer",
    "Atomics",
    "Boolean",
    "DOMException",
    "DataView",
    "Date",
    "Error",
    "EvalError",
    "Float32Array",
    "Float64Array",
    "Function",
    "Infinity",
    "Int16Array",
    "Int32Array",
    "Int8Array",
    "JSON",
    "Map",
    "Math",
    "NaN",
    "Number",
    "Object",
    "Promise",
    "Proxy",
    "QT_TRANSLATE_NOOP",
    "QT_TRID_NOOP",
    "QT_TR_NOOP",
    "Qt",
    "RangeError",
    "ReferenceError",
    "Reflect",
    "RegExp",
    "Set",
    "SharedArrayBuffer",
    "String",
    "Symbol",
    "SyntaxError",
    "TypeError",
    "URIError",
    "URL",
    "URLSearchParams",
    "Uint16Array",
    "Uint32Array",
    "Uint8Array",
    "Uint8ClampedArray",
    "WeakMap",
    "WeakSet",
    "XMLHttpRequest",
    "console",
    "decodeURI",
    "decodeURIComponent",
    "encodeURI",
    "encodeURIComponent",
    "escape",
    "eval",
    "gc",
    "isFinite",
    "isNaN",
    "parseFloat",
    "parseInt",
    "print",
    "qsTr",
    "qsTrId",
    "qsTranslate",
    "undefined",
    "unescape",
];

/// A declared property's type as the compiler names it: `list<T>` for a
/// list, so that it is not taken for what it holds a list of.
fn declared_name(type_name: &str, is_list: bool) -> String {
    if is_list {
        format!("list<{type_name}>")
    } else {
        type_name.to_string()
    }
}

/// A handler's parameters as its function takes them: a parameter of the
/// signal without a name (`tapped(eventPoint, _)`) is taken in its place
/// under a name no document is written with, so it is passed but not given
/// by name, and the name stays the document's (an id `button`), as in Qt.
fn unnamed_placed(names: Vec<String>) -> Vec<String> {
    names
        .into_iter()
        .enumerate()
        .map(|(i, name)| {
            if name.is_empty() {
                format!("$unnamed{i}")
            } else {
                name
            }
        })
        .collect()
}

/// `text` from its first character that is neither space nor in a comment.
fn past_comments(mut text: &str) -> &str {
    loop {
        text = text.trim_start();
        if let Some(rest) = text.strip_prefix("/*") {
            text = rest.split_once("*/").map_or("", |(_, after)| after);
        } else if let Some(rest) = text.strip_prefix("//") {
            text = rest
                .split_once(crate::js::LINE_ENDS)
                .map_or("", |(_, after)| after);
        } else {
            return text;
        }
    }
}
