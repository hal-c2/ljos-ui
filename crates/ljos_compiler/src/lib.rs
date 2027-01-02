//! QML to Ljós IR: the compiler a build runs, so a shipped program never
//! parses QML (ARCHITECTURE.md §5.4).
//!
//! A file becomes a [`ljos_ir::CompiledFile`]: its objects, the values that
//! never change as literals, and every other script as a function of one
//! JavaScript module per file, whose parameters are what the script's free
//! names were resolved to.

use std::{
    fmt,
    path::{Path, PathBuf},
};

use ljos_front::{AnyOracle, QtTypeOracle};
use ljos_ir::{CompiledFile, SourceSpan};

pub mod alias;
pub mod aot;
mod attached;
pub mod baseline;
mod compile;
pub mod confine;
mod controller;
mod dump;
pub mod i18n;
mod js;
pub mod lts;
mod members;
mod natives;
mod oracle;
mod project;
pub mod prune;
pub mod reach;
pub mod reload;
pub mod reload_lint;
pub mod rename;
pub mod roots;
mod script;
mod shader;
pub mod sources;
pub mod staged;
mod style;
pub mod tier;
pub mod tier1;
pub mod ts;

pub use alias::{Alias, AliasError, Aliases, Mount};
pub use compile::{check_modules, compile_file, name_templates_in};
pub use controller::is_generated;
pub use dump::dump;
pub use natives::OracleNatives;
pub use project::{
    CONTEXT_DECLARATIONS, Project, RootFiles, declared_beside, described_in, files_below,
    files_below_naming, read_source, resource_dirs, resources, root_files, skipped_dir, why_unread,
};
pub use reload::{CompileFault, FileSet, ReloadSession, diff, diff_file};
pub use roots::Roots;
pub use script::module::is_declarations;
pub use script::{ModuleFault, StandaloneModule, standalone_module};
pub use style::{
    CONF_FILE, add_linked_styles, app_conf, built_controls_style, built_controls_style_on,
    conf_file, controls_style, controls_style_on, platform_style, platform_style_among,
    qt_platform_style,
};

/// A file's compiled form, with what was wrong with it. A file with errors
/// still compiles as far as it can.
#[derive(Debug, Clone)]
pub struct Compiled {
    pub file: CompiledFile,
    pub diagnostics: Vec<Diagnostic>,
    /// The TypeScript modules the file reaches, each checked as Ljós code
    /// with its findings at its own lines.
    pub modules: Vec<CheckedModule>,
    /// The names the file's expressions read from outside themselves, the
    /// types they read off a value (`other.Layout.row`) and those its
    /// signals' parameters name, for a check of what the file uses
    /// ([`tier`]).
    pub reads: Vec<NameRead>,
}

/// A name an expression reads, at its place, with the members read off it.
/// [`ljos_ir::Ref`] has each name once an expression, and no place.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NameRead {
    pub name: String,
    /// The members read off the name, up to two: `["bold"]` of `font.bold`.
    /// Of a type named through an import they are the type's: `["row"]` of
    /// `L.Layout.row`.
    pub chain: Vec<String>,
    pub resolved: ljos_ir::Resolved,
    /// The object the expression is written in.
    pub scope: ljos_ir::ObjRef,
    /// Where the name is.
    pub span: SourceSpan,
}

impl Compiled {
    /// Whether the file, or a module it reaches, has an error: either way
    /// it is not a file to run.
    pub fn has_errors(&self) -> bool {
        self.all_diagnostics()
            .any(|(_, d)| d.severity == Severity::Error)
    }

    /// What was found in the file, then in each module it reaches, with
    /// the module's key (`content/filter.ts`); `None` is the file's own.
    /// A program that says a file's errors, or refuses it, reads these:
    /// the file's own alone miss a module's.
    pub fn all_diagnostics(&self) -> impl Iterator<Item = (Option<&str>, &Diagnostic)> {
        self.diagnostics.iter().map(|d| (None, d)).chain(
            self.modules
                .iter()
                .flat_map(|m| m.diagnostics.iter().map(move |d| (Some(m.key.as_str()), d))),
        )
    }

    /// Why the file is not one to run, as [`failure_reason`] says it: its
    /// first error, or else a module's, after the module's path, as a
    /// loader says it after the file's URL.
    #[must_use]
    pub fn failure_reason(&self) -> String {
        match self
            .all_diagnostics()
            .find(|(_, d)| d.severity == Severity::Error)
        {
            Some((None, d)) => failure_reason(std::slice::from_ref(d)),
            Some((Some(module), d)) => text_error(Some(module), d).2,
            None => failure_reason(&[]),
        }
    }
}

/// The files of the type the shader at `key` (its path from the root, with
/// its suffix) is, in Ljós's API, and their text: none when `key` is no
/// shader. A tool that loads a project file by file, rather than through a
/// [`Project`], adds them to know what an import of the shader names.
#[must_use]
pub fn shader_type_files(key: &str, source: &str) -> Vec<(String, String)> {
    shader::files(key, source)
}

/// A finding as an error of a QML text (`Qt.createQmlObject`'s): line,
/// column and message. One in a module the text reaches (`module` is its
/// key) is at no place of the text, so it is at line 0 and its message
/// says the module's place: `filter.ts:2:14: …`.
#[must_use]
pub fn text_error(module: Option<&str>, d: &Diagnostic) -> (u32, u32, String) {
    match module {
        None => (d.span.line, d.span.column, d.message.clone()),
        Some(module) => (
            0,
            0,
            format!("{module}:{}:{}: {}", d.span.line, d.span.column, d.message),
        ),
    }
}

/// A TypeScript module a file imports, directly or through another, and
/// what checking it found.
#[derive(Debug, Clone)]
pub struct CheckedModule {
    /// Its path from the project's root: `content/filter.ts`.
    pub key: String,
    pub diagnostics: Vec<Diagnostic>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Severity {
    Error,
    /// Compiled, but to something only the running program can settle: a
    /// name that is not in sight, say.
    Warning,
    /// Nothing is wrong, but the author may want to know: a file nothing
    /// reaches, say ([`reach`]). It counts as neither an error nor a
    /// warning, so a project that is clean stays clean.
    Hint,
}

/// The kind of a [`Diagnostic`], by which a program tells kinds apart
/// without reading the message, which may change. The front end's kinds
/// keep the front end's names ([`ljos_front::Code`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Code {
    /// The parser rejected part of the file.
    Syntax,
    /// An import names a module nothing knows.
    UnknownModule,
    /// A type is not provided by anything the file imports.
    UnknownType,
    /// A binding names a property the type does not have.
    UnknownProperty,
    /// A handler is of a signal the type does not have.
    UnknownSignal,
    /// Two objects of one component share an `id`.
    DuplicateId,
    /// One object declares two members of one name, as Qt refuses.
    DuplicateName,
    /// A `property alias` points at an id the component does not have.
    UnknownAliasTarget,
    /// A free name in a script that nothing in reach has.
    UnresolvedName,
    /// Anything else the front end found.
    Semantic,
    /// The file asked for is not one of the project's.
    NotInProject,
    /// An object of a type nothing may make (a singleton's).
    NotCreatable,
    /// `id.member`, where what the id names has no such member.
    UnknownMember,
    /// A value written for a property it cannot hold: a number for a
    /// string, a name that is no colour, a key of no enumeration.
    InvalidAssignment,
    /// A script in the file does not parse as JavaScript.
    ScriptSyntax,
    /// A script or a shader the file imports cannot be used.
    ScriptUnavailable,
    /// Objects a reload can tell apart only by their order.
    ReloadIdentity,
    /// An object of a type Qt's table names in a module the runtime
    /// implements, which the runtime's own description does not list.
    UnlistedType,
    /// A warning: a `.qml` file says `pragma Singleton`, and no `singleton`
    /// line of a `qmldir` lists it, without which Qt does not make it one.
    UnlistedSingleton,
    /// The checker of Ljós's API (docs/DIALECT.md): a value written to a
    /// property of another type.
    TsAssignType,
    /// The checker: `null`, which the API has no place for.
    TsNoNull,
    /// The checker: `==` or `!=`, which convert what they compare.
    TsLooseEquality,
    /// The checker: a condition that is not a boolean.
    TsConditionBoolean,
    /// The checker: `var`, which is the function's wherever it is written.
    TsNoVar,
    /// The checker: a value it cannot type, which TypeScript would call
    /// `any`.
    TsNoAny,
    /// The checker: `as` or `!`, which tell it a type it cannot see.
    TsNoCast,
    /// The checker: a `switch` on a union that leaves a case out.
    TsSwitchExhaustive,
    /// The checker: a write to a readonly member or array.
    TsReadonly,
    /// The checker: an element read by index, which may be past the end,
    /// or through an index signature, whose key the object may not have.
    TsIndexUndefined,
    /// The checker: an optional member set to `undefined`.
    TsOptionalExact,
    /// The checker: a mutable array, or a function, given where what it
    /// would be given or written does not fit it.
    TsVariance,
    /// The checker: a member written before a spread that always gives
    /// it again, a value nothing reads (TypeScript's TS2783). Said apart
    /// from what is said at the same place, as TypeScript says both.
    TsOverwritten,
    /// The checker: a member an object literal writes twice (TypeScript's
    /// TS1117, TS1118, TS1119 and TS2300, in its words). Said apart too.
    TsDuplicateMember,
    /// The checker: what the subset leaves out of JavaScript.
    TsForbidden,
    /// The checker: a JavaScript file reached with no declarations beside
    /// it.
    TsBoundary,
    /// A classic JavaScript file a file of Ljós's API imports, which the
    /// checker does not hold to the subset.
    JsScript,
    /// An anchor on a child of `Ljos.Layout`'s `Row`, `Column`, `Box`,
    /// `Grid` or `Flow`, which places the child itself.
    LayoutAnchored,
    /// A `Controller` declared in an object that is not an item, which
    /// it would act on.
    ControllerHost,
    /// `Qt` in a file of Ljós's API, which has none: the fix names where
    /// the member is (docs/DIALECT.md §4.3.1).
    QtGlobal,
    // `match` and `is`, and the `.lts` modules they may be written in
    // (docs/DIALECT.md §4.18, §4.4).
    /// The checker: a `match` with no `default` that leaves a case out.
    TsMatchExhaustive,
    /// The checker: a name an `is` binds, read where the `is` may have
    /// been false.
    TsIsBinding,
    /// `match`, `is` or `|>` in a `.ts` module, which stays TypeScript.
    TsLtsSyntax,
    /// A `name.ts` beside a `name.lts`: one module name, two files.
    ModuleClash,
    // What a component file's extension says (docs/DIALECT.md §4.23).
    /// Ljós's API (`import Ljos.Ui`, `match`, `is`, `|>`) in a `.qml`
    /// file, which Qt's tools read: an error, since the extension alone
    /// says a file is Ljós's.
    QmlLjosSyntax,
    /// A `.ljos` file importing a Qt module Ljós's API takes the place of.
    LjosQtImport,
    /// A `Name.qml` beside a `Name.ljos`: one type name, two files.
    FileClash,
    // What stock TypeScript reads of an `.lts` module: its declaration,
    // and the `tsconfig.json` that finds it (docs/DIALECT.md §4.21, S7).
    /// An export of an `.lts` module whose type its declaration needs
    /// written.
    LtsExportType,
    /// A project with an `.lts` module whose `tsconfig.json` does not
    /// extend the generated base, or replaces its `rootDirs`.
    TsconfigLts,
    /// The generated directory, `.ljos/`, cannot be written.
    LtsGenerated,
    /// A part of a translated message that is not written out, which a
    /// translator would never see: a form of `plural` held in a variable.
    I18nLiteral,
    /// The forms of `plural`, `select` or `selectOrdinal` with no `other`.
    I18nOther,
    /// The checker: Qt's `qsTr` family in a file of Ljós's API.
    QtTr,
    /// The checker: a translated text joined to another value with `+`.
    I18nConcat,
    /// A file of the project the compile did not read, a script or a
    /// shader too: not UTF-8, unreadable, or a link
    /// ([`Project::left_out`]).
    LeftOut,
    /// A `Link`'s `to` or a `navigate` call's location, written out, that
    /// no `Route` of the project matches.
    UnknownRoute,
    /// A path with parameters given other parameters than it names.
    RouteParams,
    // What a `.ljos` file sees and imports (docs/DIALECT.md §4.24, §4.25).
    /// A warning: a file beside a `.ljos` file has the name of a type of
    /// its prelude, and the file names it without importing it by name.
    PreludeShadow,
    /// A warning: a `.ljos` file reads a global of JavaScript's or QML's
    /// (`Date`, `Map`) whose name something of the project has too.
    GlobalShadow,
    /// Two imports of a `.ljos` file give one name.
    ImportClash,
    /// A name a `.ljos` file imports is also one it declares.
    ImportShadow,
    /// An import of a `.ljos` file that names nothing it brings.
    LjosImportNames,
    // What a build that leaves out what nothing reaches cannot see
    // (docs/research/14-tree-shaking.md §6.1).
    /// A warning: a file, a type or a picture named by a value computed
    /// when the program runs, which a shaken build cannot follow.
    DynamicReach,
    /// A hint: a component file nothing reaches from the program's root.
    UnreachedFile,
    /// A warning: a font size written out that does not draw at what is
    /// written: under one pixel or not above zero points, which the
    /// runtime takes as unset, or larger than a glyph bake draws.
    FontSize,
    // Doc comments (docs/DIALECT.md §4.26).
    /// A warning: a `///` comment a blank line keeps from the declaration
    /// after it, so it describes nothing.
    DocDetached,
    /// A warning: a JSDoc tag in a doc comment other than `@param`,
    /// `@deprecated` and `@example`.
    DocTag,
    /// A warning: a `/** … */` comment before a declaration of a `.ljos`
    /// file, which describes with `///` lines.
    DocStyle,
    /// A warning: a member a look had of its own before every look had
    /// it, written where the member every look has is meant
    /// (`Material.dark` for `Appearance.dark`, docs/DIALECT.md §4.16).
    RenamedMember,
    // `Worker` and the module it runs (docs/DIALECT.md §4.28).
    /// A message a worker sends or answers with that cannot be copied
    /// to another thread: a function, a Promise, a QML object, a `Map`
    /// or bytes, which come out empty.
    WorkerMessage,
    /// A `Worker`'s `module` the checker cannot read: not a relative
    /// path written in place on an object written `Worker`, no module
    /// there, or one with no `onMessage`.
    WorkerModule,
    /// What only the file's thread has, in a worker module: `Qt`,
    /// `fetch` and the page's classes, `@ljos/core`'s values, and a
    /// JavaScript file imported.
    WorkerScope,
    // What a program for a size tier has ([`tier`]).
    /// A type, a member or a script the size tier the program is for does
    /// not have (docs/research/17-size-tiers.md §4).
    OutsideTier,
}

impl Code {
    /// The stable, hyphenated name: `invalid-assignment`.
    pub fn as_str(self) -> &'static str {
        match self {
            Code::Syntax => "syntax",
            Code::UnknownModule => "unknown-module",
            Code::UnknownType => "unknown-type",
            Code::UnknownProperty => "unknown-property",
            Code::UnknownSignal => "unknown-signal",
            Code::DuplicateId => "duplicate-id",
            Code::DuplicateName => "duplicate-name",
            Code::UnknownAliasTarget => "unknown-alias-target",
            Code::UnresolvedName => "unresolved-name",
            Code::Semantic => "semantic",
            Code::NotInProject => "not-in-project",
            Code::NotCreatable => "not-creatable",
            Code::UnknownMember => "unknown-member",
            Code::InvalidAssignment => "invalid-assignment",
            Code::ScriptSyntax => "script-syntax",
            Code::ScriptUnavailable => "script-unavailable",
            Code::ReloadIdentity => "reload-identity",
            Code::UnlistedType => "unlisted-type",
            Code::UnlistedSingleton => "unlisted-singleton",
            Code::TsAssignType => "ts-assign-type",
            Code::TsNoNull => "ts-no-null",
            Code::TsLooseEquality => "ts-loose-equality",
            Code::TsConditionBoolean => "ts-condition-boolean",
            Code::TsNoVar => "ts-no-var",
            Code::TsNoAny => "ts-no-any",
            Code::TsNoCast => "ts-no-cast",
            Code::TsSwitchExhaustive => "ts-switch-exhaustive",
            Code::TsReadonly => "ts-readonly",
            Code::TsIndexUndefined => "ts-index-undefined",
            Code::TsOptionalExact => "ts-optional-exact",
            Code::TsVariance => "ts-variance",
            Code::TsOverwritten => "ts-overwritten",
            Code::TsDuplicateMember => "ts-duplicate-member",
            Code::TsForbidden => "ts-forbidden",
            Code::TsBoundary => "ts-boundary",
            Code::JsScript => "js-script",
            Code::LayoutAnchored => "layout-anchored",
            Code::ControllerHost => "controller-host",
            Code::QtGlobal => "qt-global",
            Code::TsMatchExhaustive => "ts-match-exhaustive",
            Code::TsIsBinding => "ts-is-binding",
            Code::TsLtsSyntax => "ts-lts-syntax",
            Code::ModuleClash => "module-clash",
            Code::QmlLjosSyntax => "qml-ljos-syntax",
            Code::LjosQtImport => "ljos-qt-import",
            Code::FileClash => "file-clash",
            Code::LtsExportType => "lts-export-type",
            Code::TsconfigLts => "tsconfig-lts",
            Code::LtsGenerated => "lts-generated",
            Code::I18nLiteral => "i18n-literal",
            Code::I18nOther => "i18n-other",
            Code::QtTr => "qt-tr",
            Code::I18nConcat => "i18n-concat",
            Code::LeftOut => "left-out",
            Code::UnknownRoute => "unknown-route",
            Code::RouteParams => "route-params",
            Code::PreludeShadow => "prelude-shadow",
            Code::GlobalShadow => "global-shadow",
            Code::ImportClash => "import-clash",
            Code::ImportShadow => "import-shadow",
            Code::LjosImportNames => "ljos-import-names",
            Code::DynamicReach => "dynamic-reach",
            Code::UnreachedFile => "unreached-file",
            Code::FontSize => "font-size",
            Code::DocDetached => "doc-detached",
            Code::DocTag => "doc-tag",
            Code::DocStyle => "doc-style",
            Code::RenamedMember => "renamed-member",
            Code::WorkerMessage => "worker-message",
            Code::WorkerModule => "worker-module",
            Code::WorkerScope => "worker-scope",
            Code::OutsideTier => "outside-tier",
        }
    }
}

impl From<ljos_front::Code> for Code {
    fn from(code: ljos_front::Code) -> Self {
        match code {
            ljos_front::Code::Syntax => Code::Syntax,
            ljos_front::Code::UnknownModule => Code::UnknownModule,
            ljos_front::Code::UnknownType => Code::UnknownType,
            ljos_front::Code::UnknownProperty => Code::UnknownProperty,
            ljos_front::Code::UnknownSignal => Code::UnknownSignal,
            ljos_front::Code::DuplicateId => Code::DuplicateId,
            ljos_front::Code::DuplicateName => Code::DuplicateName,
            ljos_front::Code::UnknownAliasTarget => Code::UnknownAliasTarget,
            ljos_front::Code::UnresolvedName => Code::UnresolvedName,
            ljos_front::Code::PreludeShadow => Code::PreludeShadow,
            ljos_front::Code::ImportClash => Code::ImportClash,
            ljos_front::Code::ImportShadow => Code::ImportShadow,
            ljos_front::Code::LjosImportNames => Code::LjosImportNames,
            // A kind the front end has that this does not name yet.
            _ => Code::Semantic,
        }
    }
}

impl fmt::Display for Code {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diagnostic {
    pub severity: Severity,
    pub code: Code,
    pub message: String,
    pub span: SourceSpan,
}

impl Diagnostic {
    pub fn error(code: Code, message: impl Into<String>, span: SourceSpan) -> Self {
        Self {
            severity: Severity::Error,
            code,
            message: message.into(),
            span,
        }
    }

    pub fn warning(code: Code, message: impl Into<String>, span: SourceSpan) -> Self {
        Self {
            severity: Severity::Warning,
            code,
            message: message.into(),
            span,
        }
    }

    pub fn hint(code: Code, message: impl Into<String>, span: SourceSpan) -> Self {
        Self {
            severity: Severity::Hint,
            code,
            message: message.into(),
            span,
        }
    }
}

impl fmt::Display for Diagnostic {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let severity = match self.severity {
            Severity::Error => "error",
            Severity::Warning => "warning",
            Severity::Hint => "hint",
        };
        write!(
            f,
            "{}:{}: {severity}: {}",
            self.span.line, self.span.column, self.message
        )
    }
}

/// Why a file with these diagnostics cannot be made, as a program says it
/// to whatever makes an object of the file: the first error's place and
/// message (`3:5: message`), which a loader puts after the file's URL.
#[must_use]
pub fn failure_reason(diagnostics: &[Diagnostic]) -> String {
    match diagnostics.iter().find(|d| d.severity == Severity::Error) {
        Some(d) => format!("{}:{}: {}", d.span.line, d.span.column, d.message),
        // A file the compile left out is at no place in it.
        None => diagnostics
            .iter()
            .find(|d| d.code == Code::LeftOut)
            .map_or_else(
                || "the file does not compile".to_owned(),
                |d| d.message.clone(),
            ),
    }
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("cannot read {}: {source}", path.display())]
    Io {
        path: PathBuf,
        source: std::io::Error,
    },
}

/// One file of a project compiled, or why it was not. A script, a shader
/// and the declarations of a script are compiled with what imports them,
/// and have a result of their own only where they cannot be read.
#[derive(Debug)]
pub struct FileResult {
    pub key: String,
    /// The extension the file has: its name is `key` with it. Not said of a
    /// file that is no component, whose key has its extension.
    pub dialect: ljos_ir::Dialect,
    /// The file it was read from.
    pub path: Option<PathBuf>,
    /// Whether the key is another file's: that of a `.qml` file beside the
    /// `.ljos` one of its name, and of a file that cannot be read where a
    /// later root has one; and whether the file is no component. There is
    /// nothing of this one to run, only its diagnostics to say.
    pub replaced: bool,
    pub result: Result<Compiled, Vec<Diagnostic>>,
}

impl FileResult {
    /// The file's name from its root, with its extension:
    /// `parts/Gauge.ljos`, `parts/calc.js`.
    #[must_use]
    pub fn name(&self) -> String {
        match &self.path {
            Some(path) if !project::is_component_path(path) => self.key.clone(),
            _ => self.dialect.file_name(&self.key),
        }
    }

    /// The file as a program can run it, or why it cannot
    /// ([`failure_reason`]). A file with an error compiled only as far as
    /// it could, so it is not one to run.
    pub fn usable(&self) -> Result<&Compiled, String> {
        match &self.result {
            Ok(c) if !c.has_errors() => Ok(c),
            Ok(c) => Err(c.failure_reason()),
            Err(ds) => Err(failure_reason(ds)),
        }
    }
}

/// Compiles `text` as the file `key` of the project would be compiled: it
/// sees the types a file of that key sees. For QML a running program holds
/// as text (`Qt.createQmlObject`), which only a development host can make
/// an object of. The project is left as it was.
pub fn compile_text(
    project: &mut Project,
    key: &str,
    text: &str,
) -> Result<Compiled, Vec<Diagnostic>> {
    compile_text_beside(project, key, text, &[])
}

/// [`compile_text`], with the files `beside` (name and text: a QML file's
/// name with its extension, `plugins/Helper.ljos`, or its key alone, or a
/// script's path) in the project while it compiles, as files of a
/// directory the project does not hold are beside a file read from it.
/// A file the project has at one of those keys is the one seen, as the
/// engine loads the project's file of a key before it looks on the disk.
///
/// The extension says the dialect (docs/DIALECT.md §4.23), and a key alone
/// is Qt's QML. `key` may be a file's name too (`plugins/Plugin.ljos`): a
/// file the project does not hold is then compiled in the dialect its
/// extension says, where a text takes the dialect of the file it is
/// placed at. Of a `.qml` and a `.ljos` file of one name beside it, the
/// `.ljos` one is seen, as a directory read from the disk has it
/// (`file-clash`). The project is left as it was.
pub fn compile_text_beside(
    project: &mut Project,
    key: &str,
    text: &str,
    beside: &[(String, String)],
) -> Result<Compiled, Vec<Diagnostic>> {
    let (key, dialect) = match ljos_ir::files::split(key) {
        Some((key, dialect)) => (key, Some(dialect)),
        None => (key, None),
    };
    let unread = project.keep_unread_imports();
    let mut added = Vec::with_capacity(beside.len());
    let mut shaders = Vec::new();
    let is_ljos =
        |(at, _): &&(String, String)| ljos_ir::Dialect::of(at) == Some(ljos_ir::Dialect::Ljos);
    let ljos_first = beside
        .iter()
        .filter(is_ljos)
        .chain(beside.iter().filter(|file| !is_ljos(file)));
    for (at, source) in ljos_first {
        if ljos_front::project::is_script(at) {
            if at != key && project.script(at).is_none() {
                project.add_script(at, source.clone());
                added.push((at.as_str(), true));
            }
            continue;
        }
        if ljos_front::project::is_shader(at) {
            if project.shader(at).is_none() {
                project.add_shader(at, source.clone());
                shaders.push(at.as_str());
            }
            continue;
        }
        let (at, at_dialect) = ljos_ir::files::split(at).unwrap_or((at, ljos_ir::Dialect::Qml));
        if at != key && !project.holds(at) {
            project.add_as(at, at_dialect, source.clone());
            added.push((at, false));
        }
    }
    // A file the project holds keeps its own dialect, as a text placed at
    // it does: the text only takes its place while it compiles.
    let held = match dialect {
        Some(dialect) if !project.holds(key) => {
            project.add_as(key, dialect, text);
            None
        }
        _ => Some(project.hold(key, text)),
    };
    let compiled = compile_file(project, key);
    match held {
        Some(held) => project.release(held),
        None => project.remove(key),
    }
    for at in shaders {
        project.remove_shader(at);
    }
    for (at, script) in added.into_iter().rev() {
        if script {
            project.remove_script(at);
        } else {
            project.remove(at);
        }
    }
    project.put_unread_imports(unread);
    compiled
}

/// The modules under `dir` that a `.ts` and an `.lts` file both name
/// (`size.ts`, `size.lts`): an import of the one is not an import of the
/// other, so neither is the module. Each is checked whether or not a file
/// imports it, with `module-clash` at its start.
///
/// DECISION: both files are checked, imported or not, so each says why it
/// is not the module and what is wrong with it.
pub fn module_clashes(dir: &Path) -> Result<Vec<CheckedModule>, Error> {
    let project = Project::load(dir, QtTypeOracle)?;
    let mut keys = Vec::new();
    for (key, _) in project.scripts() {
        if let Some(stem) = key.strip_suffix(".lts")
            && project.script(&format!("{stem}.ts")).is_some()
        {
            keys.push(key.to_string());
            keys.push(format!("{stem}.ts"));
        }
    }
    let mut checked = check_modules(&project, &keys);
    for module in &mut checked {
        let stem = module.key.rsplit('/').next().unwrap_or(&module.key);
        let stem = stem
            .strip_suffix(".lts")
            .or_else(|| stem.strip_suffix(".ts"))
            .unwrap_or(stem);
        module.diagnostics.insert(
            0,
            Diagnostic::error(
                Code::ModuleClash,
                format!("`{stem}.ts` and `{stem}.lts` are one module name; keep one file"),
                SourceSpan {
                    start: 0,
                    end: 0,
                    line: 1,
                    column: 1,
                },
            ),
        );
    }
    checked.sort_by(|a, b| a.key.cmp(&b.key));
    Ok(checked)
}

/// `file-clash` of the key `key`: `Name.qml` and `Name.ljos` are one type
/// name.
fn file_clash(key: &str) -> Diagnostic {
    let name = key.rsplit('/').next().unwrap_or(key);
    Diagnostic::error(
        Code::FileClash,
        format!("`{name}.qml` and `{name}.ljos` are one type name; keep one file"),
        SourceSpan {
            start: 0,
            end: 0,
            line: 1,
            column: 1,
        },
    )
}

/// Every `.lts` module under `dir`, checked whether or not a file imports
/// it, and the modules they reach: each has a declaration to write
/// (docs/DIALECT.md §4.21), which needs what is wrong with it said.
pub fn lts_modules(dir: &Path) -> Result<Vec<CheckedModule>, Error> {
    let project = Project::load(dir, QtTypeOracle)?;
    let keys: Vec<String> = project
        .scripts()
        .map(|(key, _)| key)
        .filter(|key| script::module::is_lts(key))
        .map(str::to_owned)
        .collect();
    if keys.is_empty() {
        return Ok(Vec::new());
    }
    let mut checked = check_modules(&project, &keys);
    checked.sort_by(|a, b| a.key.cmp(&b.key));
    Ok(checked)
}

/// Compiles every QML file under `dir` against Qt's types.
pub fn compile_project(dir: &Path) -> Result<Vec<FileResult>, Error> {
    compile_project_with(dir, QtTypeOracle)
}

/// Compiles every QML file under `dir` against the types `oracle` knows.
pub fn compile_project_with(
    dir: &Path,
    oracle: impl Into<AnyOracle>,
) -> Result<Vec<FileResult>, Error> {
    compile_roots_with(&[dir], oracle)
}

/// Compiles every QML file under each of `roots` against the types
/// `oracle` knows, each keyed from its own root ([`Project::load_roots`]).
///
/// This and the two above are a check ([`Project::set_only_checked`]):
/// `Name.qml` beside `Name.ljos` is an error in both files. A run reads the
/// one and says it left the other out: [`compile_roots_to_run`].
pub fn compile_roots_with(
    roots: &[&Path],
    oracle: impl Into<AnyOracle>,
) -> Result<Vec<FileResult>, Error> {
    let mut project = Project::load_roots(roots, oracle)?;
    project.set_only_checked(true);
    compile_project_files(project, false, Clash::Error)
}

/// [`compile_roots_with`] for a program about to run the files: of
/// `Name.qml` and `Name.ljos` in one directory the `.ljos` file is
/// compiled as if it were alone, and the `.qml` one is a
/// [`replaced`](FileResult::replaced) result with a warning.
pub fn compile_roots_to_run(
    roots: &[&Path],
    oracle: impl Into<AnyOracle>,
) -> Result<Vec<FileResult>, Error> {
    compile_roots_compat(roots, oracle, false)
}

/// [`compile_roots_to_run`], with each file in Qt's QML lowered to Ljós's
/// API first when `lower` is true ([`Project::set_compat`]): what
/// `--compat=lower` compiles.
pub fn compile_roots_compat(
    roots: &[&Path],
    oracle: impl Into<AnyOracle>,
    lower: bool,
) -> Result<Vec<FileResult>, Error> {
    let project = Project::load_roots(roots, oracle)?;
    compile_project_files(project, lower, Clash::LeftOut)
}

/// [`compile_roots_to_run`], with `style` behind `import QtQuick.Controls`
/// ([`Project::load_roots_styled`]): what a build compiles, whose style
/// is its own ([`built_controls_style`]).
pub fn compile_roots_styled(
    roots: &[&Path],
    oracle: impl Into<AnyOracle>,
    style: Option<ljos_front::project::ControlsStyle>,
) -> Result<Vec<FileResult>, Error> {
    let project = Project::load_roots_styled(roots, style, oracle)?;
    compile_project_files(project, false, Clash::LeftOut)
}

/// What `Name.qml` beside `Name.ljos` is to whoever compiles them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Clash {
    /// An error in both, as a check says (docs/DIALECT.md §4.23).
    Error,
    /// A file a run leaves out, and says so.
    LeftOut,
}

fn compile_project_files(
    mut project: Project,
    lower: bool,
    clash: Clash,
) -> Result<Vec<FileResult>, Error> {
    project.set_compat(lower);
    let mut results: Vec<FileResult> = project
        .files()
        .map(|key| FileResult {
            key: key.to_string(),
            dialect: project.dialect(key),
            path: project.path(key).map(Path::to_owned),
            replaced: false,
            result: compile_file(&project, key),
        })
        .collect();
    // `Name.qml` beside `Name.ljos`: the `.ljos` file is compiled, and a
    // check tells both the clash (docs/DIALECT.md §4.23).
    let clashes: Vec<String> = project.clashes().map(str::to_owned).collect();
    for key in &clashes {
        let left_out = project.left_out().find(|(k, path, _)| {
            k == key && ljos_ir::Dialect::of(&path.to_string_lossy()) == Some(ljos_ir::Dialect::Qml)
        });
        let said = match clash {
            Clash::Error => {
                let said = file_clash(key);
                // Where the `.ljos` file cannot be read, a file of the key is
                // another root's, and told nothing.
                if project.unreadable(key).is_none()
                    && let Some(read) = results.iter_mut().find(|r| r.key == *key)
                {
                    match &mut read.result {
                        Ok(compiled) => compiled.diagnostics.insert(0, said.clone()),
                        Err(diagnostics) => diagnostics.insert(0, said.clone()),
                    }
                }
                said
            }
            Clash::LeftOut => {
                let read = ljos_ir::files::read_in_place(&project.file_name(key));
                left_out_of(left_out.map_or(read.as_str(), |(_, _, why)| why))
            }
        };
        results.push(FileResult {
            key: key.clone(),
            dialect: ljos_ir::Dialect::Qml,
            path: left_out.map(|(_, path, _)| path.to_owned()),
            replaced: true,
            result: Err(vec![said]),
        });
    }
    for (key, path, why) in project.left_out() {
        let Some(dialect) = ljos_ir::Dialect::of(&path.to_string_lossy()) else {
            // A script, a shader or declarations: what imports one says
            // what it is without, and this says why.
            results.push(FileResult {
                key: key.to_owned(),
                dialect: ljos_ir::Dialect::default(),
                path: Some(path.to_owned()),
                replaced: true,
                result: Err(vec![left_out_of(why)]),
            });
            continue;
        };
        let clashes = clashes.iter().any(|k| k == key);
        // Told above.
        if clashes && dialect == ljos_ir::Dialect::Qml {
            continue;
        }
        let read_elsewhere = project.path(key).is_some();
        let unread = project.unreadable(key).is_some_and(|(d, _)| d == dialect);
        // One a later root has gives way in silence. A file that cannot be
        // read is told, whatever is read for it.
        if read_elsewhere && !unread {
            continue;
        }
        let mut said = vec![left_out_of(why)];
        if clashes && clash == Clash::Error {
            said.insert(0, file_clash(key));
        }
        results.push(FileResult {
            key: key.to_owned(),
            dialect,
            path: Some(path.to_owned()),
            replaced: read_elsewhere,
            result: Err(said),
        });
    }
    Ok(results)
}

/// `left-out`, for the reason `why`: what is told of a file a run does not
/// read ([`Project::left_out`]).
pub fn left_out_of(why: &str) -> Diagnostic {
    Diagnostic::warning(Code::LeftOut, why, SourceSpan::default())
}
