//! What the QML files of a project say about each other.
//!
//! A file is read on its own, but the types it names are often other files:
//! the ones next to it, the ones of a module the project makes, or inline
//! components. Each file added is summarised once, by what it imports and by
//! what each of its components declares (its [`Shape`]), so that any file can
//! ask what another one's types have without parsing it again.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet, hash_map::Entry};

use ljos_syntax::{
    Allocator, JsText as _, Span,
    ast::*,
    js::{Expression, Function, IdentifierReference, TSType, TSTypeName},
    pragma_says,
};
use oxc_ast_visit::Visit;

use crate::{
    Code, Error,
    discover::Listed,
    imports::PRELUDE,
    listed::{Asked, Script, Version, choose},
    oracle::TypeOracle,
    scope::unqualified,
    types::component_name,
};

/// The files of a project, by the key each is added under: its path from the
/// project's root without `.qml` (`content/Clock`).
#[derive(Debug, Clone, Default)]
pub struct Project {
    files: HashMap<String, Summary>,
    /// The project's own modules: what `import Thermostat` brings, by the
    /// name of each type and the file it is.
    modules: HashMap<String, HashMap<String, String>>,
    /// The names of `modules` only a module's own files have, by the module:
    /// what its `qmldir` lists as `internal`.
    internal_types: HashMap<String, BTreeSet<String>>,
    /// The modules each file is a type of.
    memberships: HashMap<String, Vec<String>>,
    /// The scripts the project's own modules have, by the module: the lines
    /// that list them, in their order.
    module_scripts: HashMap<String, Vec<Script>>,
    /// The scripts the `qmldir` of a directory lists, by the directory: what
    /// an import of the directory by its path gives, and what the files
    /// beside the `qmldir` see, whether or not it names a module.
    directory_scripts: HashMap<String, Vec<Script>>,
    /// The types the `qmldir` of a directory lists, by the directory and
    /// the name, whether or not it names a module: what an import of the
    /// directory by its path gives beside the names of its files.
    directory_types: HashMap<String, BTreeMap<String, ListedType>>,
    /// The files that stand in for a type the program provides natively.
    standins: HashSet<String>,
    /// The files the program keeps inside itself, by what it names each by
    /// (`qrc:/qt/qml/Thermostat/images/icon.png`): where each is, from the
    /// project's root.
    resources: BTreeMap<String, String>,
    /// What was wrong with the files that were kept in part. A file that is
    /// not here parsed whole.
    diagnostics: HashMap<String, Vec<Error>>,
    /// The style `import QtQuick.Controls` brings, when one was chosen.
    controls_style: Option<ControlsStyle>,
    /// Directories on disk, with `/` between their parts and none at the
    /// end, and the key their files are added under: where a `file:` URL
    /// an import writes leads. In the order said, the first that holds a
    /// place wins.
    places: Vec<(String, String)>,
}

/// A type a line of a `qmldir` lists ([`Listed`]).
#[derive(Debug, Clone, PartialEq, Eq)]
struct ListedType {
    /// The key of its file.
    file: String,
    internal: bool,
    singleton: bool,
}

/// What the `qmldir` of a directory says of the type `name` to a file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Listing<'p> {
    /// The key of the file it is.
    File(&'p str),
    /// It is `internal`, and the file is not one of the directory's: the
    /// directory has no such type, not even in a file of the name.
    Hidden,
    /// No line lists it: it is the file of the name, if there is one.
    Unlisted,
}

/// What says a file is one object ([`Project::singleton_line`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SingletonLine<'p> {
    /// A `singleton` line of a `qmldir`, or a build that makes the file a
    /// type of a module, which is not read for it.
    There,
    /// The `qmldir` in the directory `dir` lists the file as the type
    /// `name`, on a line without the word.
    Plain { dir: &'p str, name: &'p str },
    /// No line that other files have it by.
    None,
}

/// The style behind `import QtQuick.Controls`, as Qt chooses one when the
/// program starts (`QT_QUICK_CONTROLS_STYLE`, `qtquickcontrols2.conf`):
/// a built-in style (`Material`) or a module of the project's own that is
/// a custom style, whose types come first and whose missing ones come from
/// the fallback style.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ControlsStyle {
    pub name: String,
    /// The built-in style a custom style's missing types come from; Basic
    /// when none is named, as in Qt 6.
    pub fallback: Option<String>,
}

impl ControlsStyle {
    /// The module of the built-in style `name`.
    pub fn builtin_module(name: &str) -> String {
        format!("QtQuick.Controls.{name}")
    }
}

/// A file's component or one of its inline components.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Key {
    pub file: String,
    pub inline: Option<String>,
}

/// The file [`Project::add_named_type`] keeps its types under. No component
/// is filed so: a key is a path without its extension.
const NAMED_TYPES: &str = "ljostypes.json";

/// What one file says, as far as the other files care.
#[derive(Debug, Clone, Default)]
pub struct Summary {
    /// What the file imports, in the order it does.
    pub imports: Vec<Import>,
    /// `pragma Singleton`: the file is one object, not a type to instantiate.
    pub is_singleton: bool,
    /// `pragma ComponentBehavior: Bound`: the components written in the file
    /// see the context they are made in and nothing else.
    pub is_bound: bool,
    /// The file's component, then its inline components.
    pub shapes: Vec<Shape>,
    /// The file is in Ljós's dialect (`.ljos`): it sees the prelude and
    /// may import by TC39's forms. Said by [`Project::add_ljos`], as a file's
    /// key does not keep its extension.
    pub ljos: bool,
    /// `pragma Prelude: none`: the file sees what it imports and nothing
    /// else (docs/DIALECT.md §4.24).
    pub prelude_none: bool,
    /// The file holds components and no root object: what it gives is its
    /// exported components, and it is not a type itself.
    pub rootless: bool,
    /// TC39's imports, as written (docs/DIALECT.md §4.25).
    pub module_imports: Vec<ModuleImport>,
}

impl Summary {
    /// Whether the file sees `Ljos.Ui`, `Ljos.Core` and `Ljos.Layout`
    /// without importing them.
    pub fn prelude(&self) -> bool {
        self.ljos && !self.prelude_none
    }

    /// Whether the file has the names of the module `uri` as they are: it
    /// imports the module, not `as` a name, or has it from the prelude.
    pub fn sees(&self, uri: &str) -> bool {
        (self.prelude() && PRELUDE.contains(&uri))
            || self.imports.iter().any(|import| {
                import.alias.is_none() && matches!(&import.source, Source::Module(m) if m == uri)
            })
    }

    /// The import that gives the file the name `local` by name, and the
    /// name the module exports it under.
    pub fn named(&self, local: &str) -> Option<(&ModuleImport, &ImportedName)> {
        self.module_imports.iter().find_map(|import| {
            import
                .names
                .iter()
                .find(|name| name.local == local)
                .map(|name| (import, name))
        })
    }
}

/// `import { a, type T, b as c } from "./m.lts"` or `import * as M from
/// "./parts/"`, as a `.ljos` file writes it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModuleImport {
    pub span: Span,
    pub type_only: bool,
    /// `* as M`.
    pub namespace: Option<String>,
    pub names: Vec<ImportedName>,
    /// As written, without its quotes.
    pub specifier: String,
    pub specifier_span: Span,
}

/// One name of `import { … }`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportedName {
    pub span: Span,
    /// The span of the name the file reads it by: `c` of `b as c`.
    pub local_span: Span,
    pub type_only: bool,
    /// The name the module exports.
    pub imported: String,
    /// The name the file reads it by.
    pub local: String,
}

/// One `import` of a file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Import {
    pub source: Source,
    /// `import Shop 1.4`: which of the scripts a `qmldir` lists by one name
    /// it gives. Nothing else asks for one.
    pub version: Option<Version>,
    /// `import QtQuick.Controls as C`: its types are `C.Button`.
    pub alias: Option<String>,
    /// Not written: what one of [`Summary::module_imports`] reads, in QML's
    /// form.
    pub lowered: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Source {
    /// A module, by its URI.
    Module(String),
    /// A directory or a JavaScript file, as written.
    Path(String),
}

/// What a component declares, by name, for the files that use it: an instance
/// is an object of the root's type with these members too.
#[derive(Debug, Clone, Default)]
pub struct Shape {
    /// None for the file's own component.
    pub inline: Option<String>,
    /// The type of the root object, as written.
    pub root: Vec<String>,
    /// `export component`: another `.ljos` file may name it. The file's own
    /// component is always exported, under the file's name.
    pub exported: bool,
    pub properties: HashMap<String, Declaration>,
    /// A signal's parameters, each with the type the file writes for it: a
    /// handler in another file is given what one in its own is.
    pub signals: HashMap<String, Vec<ParamShape>>,
    pub functions: HashMap<String, FunctionShape>,
    /// The properties whoever makes the object has to set, the inherited ones
    /// the component asks for (`required name`) among them.
    pub required: Vec<String>,
    /// Objects written inside an instance go somewhere the component says,
    /// not where its root type would put them.
    pub has_default: bool,
    /// The default property, when the component declares it a `Component`:
    /// a single object written inside an instance is a template for it.
    pub default_component: Option<String>,
    /// `enum Theme { Light, Dark }`: the keys of each, in the order written,
    /// with their numbers.
    pub enums: HashMap<String, Vec<EnumKey>>,
    /// The ids of its objects.
    pub ids: HashSet<String>,
    /// The objects with an id its aliases lead to, on the way or in the
    /// end, by the id. Two may have one: a template has ids of its own,
    /// and which types make one of what is written in them takes the
    /// file's types to tell (`Types::alias`).
    pub held: HashMap<String, Vec<Held>>,
    /// The names its scripts use that nothing in it declares: members of the
    /// runtime's types, mostly.
    pub mentions: HashSet<String>,
    /// The properties its root binds, as written (`wrapMode`,
    /// `anchors.left`): what an instance has without writing it.
    pub bound: HashSet<String>,
    /// What each of [`Shape::bound`] is bound to, as far as a file that uses
    /// the component can read it without running it: a check of an instance
    /// holds it to the duration, size or name its component gives it, not to
    /// the type's default.
    pub written: HashMap<String, BoundValue>,
    /// The types of the objects written directly in its root, by the last
    /// name each is written with (`ToolTip`, `Shortcut`): an instance holds
    /// them without writing them.
    pub children: HashSet<String>,
    /// The properties its root binds to a string written in place, as
    /// written (`module: "./work.lts"`): what a file that uses it can read
    /// of its value without running it.
    pub strings: HashMap<String, String>,
}

/// A value a component's root binds, as far as the source says.
#[derive(Debug, Clone, PartialEq)]
pub enum BoundValue {
    Boolean(bool),
    /// Negative ones too.
    Number(f64),
    String(String),
    /// `Easing.OutCubic`, `Popup.Top`: a name and a member of it.
    Member(String, String),
    /// Anything else, an object or a script among them: known only when it
    /// runs.
    Other,
}

impl BoundValue {
    fn of(value: &LjosBindingValue<'_>) -> Self {
        let LjosBindingValue::Expression(expression) = value else {
            return Self::Other;
        };
        match expression.without_parentheses() {
            Expression::BooleanLiteral(b) => Self::Boolean(b.value),
            Expression::StringLiteral(s) => Self::String(s.value.text().into_owned()),
            Expression::StaticMemberExpression(m) => match &m.object {
                Expression::Identifier(id) => {
                    Self::Member(id.name.to_string(), m.property.name.to_string())
                }
                _ => Self::Other,
            },
            e => written_number(e).map_or(Self::Other, Self::Number),
        }
    }

    pub fn boolean(&self) -> Option<bool> {
        match self {
            Self::Boolean(b) => Some(*b),
            _ => None,
        }
    }

    pub fn number(&self) -> Option<f64> {
        match self {
            Self::Number(n) => Some(*n),
            _ => None,
        }
    }

    pub fn string(&self) -> Option<&str> {
        match self {
            Self::String(s) => Some(s),
            _ => None,
        }
    }

    /// `Easing.OutCubic` → `("Easing", "OutCubic")`.
    pub fn member(&self) -> Option<(&str, &str)> {
        match self {
            Self::Member(name, member) => Some((name, member)),
            _ => None,
        }
    }
}

fn written_number(expression: &Expression<'_>) -> Option<f64> {
    match expression.without_parentheses() {
        Expression::NumericLiteral(n) => Some(n.value),
        Expression::UnaryExpression(u)
            if u.operator == ljos_syntax::js::UnaryOperator::UnaryNegation =>
        {
            written_number(&u.argument).map(|n| -n)
        }
        _ => None,
    }
}

/// One key of an enum a component declares.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EnumKey {
    pub name: String,
    /// The number written (`Dark = 5`), or one more than the key before it
    /// (0 for the first).
    pub value: i64,
}

/// A `function` declaration, as far as a caller cares: the types it is
/// written with, so a call from another file is checked as one from its
/// own.
#[derive(Debug, Clone, Default)]
pub struct FunctionShape {
    /// Its type parameters (`Row` of `first<Row>`), in the order written. A
    /// [`Written::Name`] of one of them, or of an array of one (`Row[]`),
    /// names the parameter, not the type the file has of that name.
    pub generics: Vec<GenericShape>,
    pub params: Vec<ParamShape>,
    /// What its `...rest` is written as, where it ends in one; `number[]`
    /// for one that takes numbers.
    pub rest: Option<Written>,
    pub returns: Written,
}

/// A type parameter of a function, and what it `extends`: [`Written::Missing`]
/// when nothing is written.
#[derive(Debug, Clone)]
pub struct GenericShape {
    pub name: String,
    pub constraint: Written,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParamShape {
    pub name: String,
    pub written: Written,
    /// `n?: int`, or `n = 0`: a call may leave it out.
    pub optional: bool,
}

impl ParamShape {
    /// The parameters of a signal the file declares.
    pub(crate) fn of(signal: &LjosSignalDeclaration<'_>) -> Vec<Self> {
        let params = signal.params.iter();
        params
            .map(|param| Self {
                name: param.name.name.to_string(),
                written: param.type_name.as_ref().map_or(Written::Missing, |ty| {
                    let name = ty.name.to_string();
                    // A script may not write to a list it is handed, as it
                    // may to a function's `T[]`.
                    Written::Name(if ty.is_list {
                        format!("list<{name}>")
                    } else {
                        name
                    })
                }),
                optional: false,
            })
            .collect()
    }
}

impl FunctionShape {
    /// Whether it says any type: one that says none is JavaScript's, and
    /// takes and gives what it is handed.
    pub fn is_typed(&self) -> bool {
        !matches!(self.returns, Written::Missing)
            || self
                .rest
                .as_ref()
                .is_some_and(|rest| !matches!(rest, Written::Missing))
            || self
                .params
                .iter()
                .any(|param| !matches!(param.written, Written::Missing))
    }
}

/// A type written on a function or for a signal's parameter, as a name the
/// file it is in resolves.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum Written {
    /// Nothing is written.
    #[default]
    Missing,
    /// `int`, `string`, `void`, `Item`, `Text.HAlignment`; `string[]` for
    /// an array of one, `list<string>` for one that is not written to.
    Name(String),
    /// A type a name does not say (a union, a record, a type with type
    /// arguments): the summary does not carry it.
    Other,
}

impl Written {
    fn of(ty: &TSType<'_>) -> Self {
        Self::name(ty).map_or(Self::Other, Self::Name)
    }

    fn name(ty: &TSType<'_>) -> Option<String> {
        Some(match ty {
            TSType::TSStringKeyword(_) => "string".into(),
            TSType::TSNumberKeyword(_) => "number".into(),
            TSType::TSBooleanKeyword(_) => "boolean".into(),
            TSType::TSVoidKeyword(_) => "void".into(),
            TSType::TSUndefinedKeyword(_) => "undefined".into(),
            TSType::TSUnknownKeyword(_) => "unknown".into(),
            TSType::TSNeverKeyword(_) => "never".into(),
            TSType::TSArrayType(array) => {
                format!("{}[]", Self::name(&array.element_type)?)
            }
            TSType::TSParenthesizedType(inner) => Self::name(&inner.type_annotation)?,
            TSType::TSTypeReference(reference) if reference.type_arguments.is_none() => {
                type_name(&reference.type_name)?
            }
            _ => return None,
        })
    }
}

fn type_name(name: &TSTypeName<'_>) -> Option<String> {
    match name {
        TSTypeName::IdentifierReference(id) => Some(id.name.to_string()),
        TSTypeName::QualifiedName(qualified) => Some(format!(
            "{}.{}",
            type_name(&qualified.left)?,
            qualified.right.name
        )),
        _ => None,
    }
}

fn function_shape(function: &Function<'_>) -> FunctionShape {
    let written = |annotation: Option<&ljos_syntax::js::TSTypeAnnotation<'_>>| {
        annotation.map_or(Written::Missing, |annotation| {
            Written::of(&annotation.type_annotation)
        })
    };
    FunctionShape {
        generics: function
            .type_parameters
            .iter()
            .flat_map(|declaration| &declaration.params)
            .map(|parameter| GenericShape {
                name: parameter.name.name.to_string(),
                constraint: parameter
                    .constraint
                    .as_ref()
                    .map_or(Written::Missing, Written::of),
            })
            .collect(),
        params: function
            .params
            .items
            .iter()
            .map(|param| ParamShape {
                name: param
                    .pattern
                    .get_identifier_name()
                    .map(|name| name.to_string())
                    .unwrap_or_default(),
                written: written(param.type_annotation.as_deref()),
                optional: param.optional || param.initializer.is_some(),
            })
            .collect(),
        rest: function
            .params
            .rest
            .as_ref()
            .map(|rest| written(rest.type_annotation.as_deref())),
        returns: written(function.return_type.as_deref()),
    }
}

/// A `property` declaration, as far as an instance cares.
#[derive(Debug, Clone)]
pub struct Declaration {
    /// `int`, `var`, `alias`, `Component`, `Item`.
    pub type_name: String,
    pub is_list: bool,
    pub is_readonly: bool,
    /// `final property`: no type deriving from the file's may declare a
    /// member of its name.
    pub is_final: bool,
    /// The path an alias is given: the id of an object, and where it names
    /// one, the property of that object (`inner.size`).
    pub alias: Option<Vec<String>>,
    /// It is declared with a value: `property Item target: picker`. An
    /// object property of a `.ljos` file declared without one may hold
    /// none, and reads `undefined` (docs/DIALECT.md §4.23).
    pub has_value: bool,
}

impl Declaration {
    /// The property `property` declares, by its name; `None` for a
    /// `required name`, which declares nothing.
    fn of(property: &LjosPropertyDeclaration<'_>) -> Option<(String, Self)> {
        let type_name = property.type_name.as_ref()?;
        let declaration = Self {
            type_name: type_name.name.to_string(),
            is_list: type_name.is_list,
            is_readonly: property.is_readonly,
            // Qt 6.11: `final property alias` is not final.
            is_final: property.is_final && type_name.name.as_simple() != Some("alias"),
            alias: alias_path(property),
            has_value: property.value.is_some(),
        };
        Some((property.name.name.to_string(), declaration))
    }

    /// `property alias`: another property, or an object, by another name.
    pub fn is_alias(&self) -> bool {
        self.type_name == "alias"
    }
}

/// An object of a component that has an id.
#[derive(Debug, Clone)]
pub struct Held {
    /// Its type, as written.
    pub typed: Vec<String>,
    /// The properties it declares itself, which hide its type's.
    pub properties: HashMap<String, Declaration>,
    /// The signals and functions it declares itself.
    pub others: HashSet<String>,
    /// The places it is in, the outermost first, where another object of
    /// the component has its id: what tells which of them is in a template.
    pub within: Vec<Within>,
}

/// One object written in another.
#[derive(Debug, Clone)]
pub struct Within {
    /// The type of the outer one, as written.
    pub outer: Vec<String>,
    /// The type of the inner one, as written.
    pub inner: Vec<String>,
    pub place: Place,
}

/// Where in an object another one is written.
#[derive(Debug, Clone)]
pub enum Place {
    /// Straight in it, as a child is.
    Child,
    /// As the value of the property it has by this path.
    Given(Vec<String>),
    /// As the value of a `Component` it declares.
    Template,
}

impl Project {
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds the file `name`, with everything of it that parsed.
    ///
    /// A file with syntax errors is kept for what it has (the parser leaves
    /// out the members it could not read), so the files that use it, hot
    /// reload and a checker see it. `Err` has what was wrong; it does not
    /// mean the file was left out. Only a file without a root object, which
    /// has nothing to say, is: see [`has`](Self::has). What was wrong with a
    /// kept file is also under [`diagnostics`](Self::diagnostics), and
    /// [`is_partial`](Self::is_partial) is true of it, so that whoever reads
    /// its members knows more may have been declared.
    pub fn add(&mut self, name: &str, source: &str) -> Result<(), Vec<Error>> {
        self.read(name, source, false)
    }

    /// Adds the `.ljos` file `name`, as [`add`](Self::add) does: its scripts
    /// are typed, it sees the prelude, and what it imports by TC39's forms is
    /// resolved as [`crate::imports`] says.
    pub fn add_ljos(&mut self, name: &str, source: &str) -> Result<(), Vec<Error>> {
        self.read(name, source, true)
    }

    fn read(&mut self, name: &str, source: &str, ljos: bool) -> Result<(), Vec<Error>> {
        let allocator = Allocator::default();
        let parsed = ljos_syntax::parse_as(&allocator, source, ljos_syntax::Scripts::of(ljos));
        let is_ok = parsed.is_ok();
        let mut errors: Vec<Error> = parsed
            .diagnostics
            .iter()
            .cloned()
            .map(Error::from)
            .collect();
        if !is_ok && errors.is_empty() {
            errors.push(Error::with_code(
                Code::Syntax,
                "the file could not be parsed",
                ljos_syntax::Span::default(),
            ));
        }
        if parsed.panicked {
            // A previous version of the file is not what is written now.
            self.files.remove(name);
            self.diagnostics.insert(name.to_string(), errors.clone());
            return Err(errors);
        }
        self.insert(name, summarize(&parsed.document, ljos));
        if is_ok {
            return Ok(());
        }
        self.diagnostics.insert(name.to_string(), errors.clone());
        Err(errors)
    }

    /// Adds a summary. The file is taken to have parsed whole.
    pub fn insert(&mut self, name: &str, summary: Summary) {
        self.diagnostics.remove(name);
        self.files.insert(name.to_string(), summary);
    }

    /// Forgets the file `name` and what was wrong with it.
    pub fn remove(&mut self, name: &str) {
        self.files.remove(name);
        self.diagnostics.remove(name);
    }

    /// What was wrong with the file when it was last added, also when it was
    /// left out. Empty for a file that parsed whole, and for one that was
    /// not added.
    pub fn diagnostics(&self, file: &str) -> &[Error] {
        self.diagnostics.get(file).map_or(&[], Vec::as_slice)
    }

    /// Whether the file was added with syntax errors, and so has only what
    /// parsed. A file that is not here at all is not partial.
    pub fn is_partial(&self, file: &str) -> bool {
        self.files.contains_key(file)
            && self
                .diagnostics
                .get(file)
                .is_some_and(|errors| !errors.is_empty())
    }

    /// Says the files of the directory `dir` on disk, and of those below
    /// it, are added under `prefix`: a project's root under `""`, a
    /// directory read beside a text under that text's directory. A
    /// directory an import names by its `file:` URL is found through it.
    /// The root of the disk (`""`) is the place of a URL under no other,
    /// whichever was said first.
    pub fn add_place(&mut self, dir: &str, prefix: &str) {
        let dir = dir.replace('\\', "/").trim_end_matches('/').to_string();
        if !self.places.iter().any(|(d, p)| *d == dir && p == prefix) {
            self.places.push((dir, prefix.to_string()));
        }
    }

    /// The key of the directory the import `path` of `file` names: from
    /// the file's own directory, or, for a `file:` URL, from where it is on
    /// disk, as [`add_place`](Self::add_place) says. A URL outside every
    /// place is its path, which no file is under.
    pub fn import_dir(&self, file: &str, path: &str) -> String {
        let Some(on_disk) = url_path(path) else {
            return join(directory(file), path);
        };
        // The root of the disk holds every place; one inside it is more
        // particular, so it is asked first.
        let (root, inside): (Vec<_>, Vec<_>) =
            self.places.iter().partition(|(dir, _)| dir.is_empty());
        for (dir, prefix) in inside.into_iter().chain(root) {
            let rest = if dir.is_empty() {
                on_disk.strip_prefix('/')
            } else {
                on_disk
                    .strip_prefix(dir.as_str())
                    .and_then(|rest| match rest {
                        "" => Some(""),
                        rest => rest.strip_prefix('/'),
                    })
            };
            if let Some(rest) = rest {
                return join(prefix, rest);
            }
        }
        on_disk
    }

    /// The directories the files import by path (`import "content"`), as the
    /// keys their files are to be added under: `content` for `content/Clock`.
    /// What is in them may import others, so this is asked again after they
    /// are added.
    pub fn directories(&self) -> Vec<String> {
        let mut directories = BTreeSet::new();
        for (file, summary) in &self.files {
            for import in &summary.imports {
                if let Source::Path(path) = &import.source
                    && !is_script(path)
                    && !is_shader(path)
                {
                    directories.insert(self.import_dir(file, path));
                }
            }
            // `import { Badge } from "../kit/Kit.ljos"` and `from "./parts/"`:
            // the file, or the directory, is to be read with the others
            // there.
            for import in &summary.module_imports {
                match crate::imports::resolve(self, file, &import.specifier) {
                    crate::imports::Resolved::File(key) if directory(&key) != directory(file) => {
                        directories.insert(directory(&key).to_string());
                    }
                    crate::imports::Resolved::Directory(key) if key != directory(file) => {
                        directories.insert(key);
                    }
                    crate::imports::Resolved::File(_) | crate::imports::Resolved::Directory(_) => {}
                    crate::imports::Resolved::Script(_) => {}
                }
            }
        }
        // A `qmldir` may list a file of another directory.
        let own = self.files.keys().map(|file| directory(file).to_string());
        let seen: BTreeSet<String> = own.chain(directories.iter().cloned()).collect();
        for dir in &seen {
            let listed = self.listed_directories(dir);
            directories.extend(listed.filter(|at| at != dir).map(str::to_string));
        }
        directories.into_iter().collect()
    }

    /// The scripts the files import by path (`import "lib/x.js" as X`) and
    /// the ones a `qmldir` lists, as the keys they are to be added under.
    pub fn imported_scripts(&self) -> Vec<String> {
        let mut scripts: BTreeSet<String> =
            self.listed().map(|script| script.path.clone()).collect();
        for (file, summary) in &self.files {
            for import in &summary.imports {
                if let Source::Path(path) = &import.source
                    && is_script(path)
                {
                    scripts.insert(self.import_dir(file, path));
                }
            }
        }
        scripts.into_iter().collect()
    }

    /// The shaders the files import by path (`import "ripple.wgsl" as
    /// Ripple`), as the keys they are to be added under.
    pub fn imported_shaders(&self) -> Vec<String> {
        let mut shaders = BTreeSet::new();
        for (file, summary) in &self.files {
            for import in &summary.imports {
                if let Source::Path(path) = &import.source
                    && is_shader(path)
                {
                    shaders.insert(self.import_dir(file, path));
                }
            }
        }
        shaders.into_iter().collect()
    }

    /// Says the module `uri` has the type `name`, which is the file `file`:
    /// what a `qmldir` says, or the build that makes the module.
    pub fn add_type(&mut self, uri: &str, name: &str, file: &str) {
        if let Some(internal) = self.internal_types.get_mut(uri) {
            internal.remove(name);
        }
        self.file_type(uri, name, file);
    }

    /// Says the module `uri` has the type `name`, which is the file `file`,
    /// for its own files alone: what an `internal` line of a `qmldir` says.
    pub fn add_internal_type(&mut self, uri: &str, name: &str, file: &str) {
        self.internal_types
            .entry(uri.to_string())
            .or_default()
            .insert(name.to_string());
        self.file_type(uri, name, file);
    }

    fn file_type(&mut self, uri: &str, name: &str, file: &str) {
        self.modules
            .entry(uri.to_string())
            .or_default()
            .insert(name.to_string(), file.to_string());
        let memberships = self.memberships.entry(file.to_string()).or_default();
        if !memberships.iter().any(|module| module == uri) {
            memberships.push(uri.to_string());
        }
    }

    /// Says the module `uri` has the `scripts`, the lines that list them in
    /// their order, each with the key of its file. A name listed before, by
    /// another directory's `qmldir` or by an earlier text of this one, is
    /// what these say it is.
    pub fn add_module_scripts(&mut self, uri: &str, scripts: Vec<Script>) {
        if scripts.is_empty() {
            return;
        }
        let listed = self.module_scripts.entry(uri.to_string()).or_default();
        listed.retain(|line| !scripts.iter().any(|script| script.name == line.name));
        listed.extend(scripts);
    }

    /// Says which scripts the `qmldir` in the directory `dir` lists, each
    /// with the key of its file, in place of what was said of the directory
    /// before.
    pub fn set_directory_scripts(&mut self, dir: &str, scripts: Vec<Script>) {
        if scripts.is_empty() {
            self.directory_scripts.remove(dir);
        } else {
            self.directory_scripts.insert(dir.to_string(), scripts);
        }
    }

    /// Says which types the `qmldir` in the directory `dir` lists
    /// ([`qmldir_types`](crate::discover::qmldir_types)), in place of what
    /// was said of the directory before; whether that differs. Of several
    /// lines of one name the last counts, and one that is not `internal`
    /// before one that is.
    pub fn set_directory_types(&mut self, dir: &str, lines: Vec<Listed>) -> bool {
        let mut listed: BTreeMap<String, ListedType> = BTreeMap::new();
        for line in lines {
            let before = listed.get(&line.ty.name);
            if line.internal && before.is_some_and(|before| !before.internal) {
                continue;
            }
            let mut file = join(dir, &line.ty.path);
            let key = file.strip_suffix(".qml").or(file.strip_suffix(".ljos"));
            let end = key.map_or(file.len(), str::len);
            file.truncate(end);
            let ty = ListedType {
                file,
                internal: line.internal,
                singleton: line.singleton,
            };
            listed.insert(line.ty.name, ty);
        }
        if listed.is_empty() {
            return self.directory_types.remove(dir).is_some();
        }
        let before = self.directory_types.get(dir);
        let differs = before != Some(&listed);
        self.directory_types.insert(dir.to_string(), listed);
        differs
    }

    /// What the `qmldir` in `dir` says the type `name` is to the file
    /// `from`.
    pub fn listing(&self, from: &str, dir: &str, name: &str) -> Listing<'_> {
        let dir = directory_key(dir);
        let listed = self.directory_types.get(dir);
        match listed.and_then(|listed| listed.get(name)) {
            Some(ty) if ty.internal && directory(from) != dir => Listing::Hidden,
            Some(ty) => Listing::File(&ty.file),
            None => Listing::Unlisted,
        }
    }

    /// The file the type `name` of the directory `dir` is to the file
    /// `from`: the one its `qmldir` lists by the name, else `Name.qml`, or
    /// the `Name.ui.qml` Qt Design Studio writes.
    pub fn directory_type(&self, from: &str, dir: &str, name: &str) -> Option<String> {
        match self.listing(from, dir, name) {
            Listing::File(file) if self.has(file) => return Some(file.to_string()),
            Listing::Hidden => return None,
            // One that is not there, or not read, is no more than a name.
            Listing::File(_) | Listing::Unlisted => {}
        }
        let file = join(dir, name);
        if self.has(&file) {
            return Some(file);
        }
        let file = format!("{file}.ui");
        self.has(&file).then_some(file)
    }

    /// The directories of the files the `qmldir` in `dir` lists.
    pub fn listed_directories(&self, dir: &str) -> impl Iterator<Item = &str> {
        let listed = self.directory_types.get(directory_key(dir)).into_iter();
        listed.flat_map(|types| types.values().map(|ty| directory(&ty.file)))
    }

    /// What says the file `file` is one object, or is to say it.
    pub fn singleton_line(&self, file: &str) -> SingletonLine<'_> {
        let mut listed = None;
        let mut is_internal = false;
        let mut dirs: Vec<_> = self.directory_types.iter().collect();
        dirs.sort_by_key(|(dir, _)| *dir);
        for (dir, types) in dirs {
            for (name, ty) in types.iter().filter(|(_, ty)| ty.file == file) {
                if ty.singleton {
                    return SingletonLine::There;
                }
                is_internal |= ty.internal;
                if !ty.internal && listed.is_none() {
                    listed = Some(SingletonLine::Plain { dir, name });
                }
            }
        }
        match listed {
            Some(line) => line,
            None if is_internal || self.modules_of(file).is_empty() => SingletonLine::None,
            None => SingletonLine::There,
        }
    }

    /// The file of the script the project's module `uri` gives what is
    /// `asked` by the name `name`.
    pub fn module_script(&self, uri: &str, name: &str, asked: Asked) -> Option<&str> {
        choose(self.module_scripts.get(uri)?, name, asked)
    }

    /// The file of the script the `qmldir` in `dir` gives what is `asked` by
    /// the name `name`.
    pub fn directory_script(&self, dir: &str, name: &str, asked: Asked) -> Option<&str> {
        choose(self.directory_scripts.get(directory_key(dir))?, name, asked)
    }

    /// Whether the project's module `uri` lists a script by the name `name`,
    /// in any version.
    pub fn module_lists(&self, uri: &str, name: &str) -> bool {
        self.module_script(uri, name, Asked::Directive).is_some()
    }

    /// Whether the `qmldir` in `dir` lists a script by the name `name`, in
    /// any version.
    pub fn directory_lists(&self, dir: &str, name: &str) -> bool {
        self.directory_script(dir, name, Asked::Directive).is_some()
    }

    /// Whether a `qmldir` lists the script `file`.
    pub fn lists_script(&self, file: &str) -> bool {
        self.listed().any(|script| script.path == file)
    }

    /// Every line that lists a script.
    fn listed(&self) -> impl Iterator<Item = &Script> {
        let modules = self.module_scripts.values();
        modules.chain(self.directory_scripts.values()).flatten()
    }

    /// The names of the scripts of the project's module `uri`, one for each
    /// line that lists it.
    pub fn module_script_names(&self, uri: &str) -> impl Iterator<Item = &str> {
        let lines = self.module_scripts.get(uri).into_iter().flatten();
        lines.map(|script| script.name.as_str())
    }

    /// The names of the scripts the `qmldir` in `dir` lists, one for each
    /// line that lists it.
    pub(crate) fn directory_script_names(&self, dir: &str) -> impl Iterator<Item = &str> {
        let lines = self.directory_scripts.get(directory_key(dir));
        lines
            .into_iter()
            .flatten()
            .map(|script| script.name.as_str())
    }

    /// Says the module `uri` has a type `name` of which only the name is
    /// known here: one the program registers itself, or a file outside what
    /// is read. A file that imports the module means that type by the name
    /// and no other of it, and what the type has is undecided
    /// ([`Lookup::Undecided`](crate::types::Lookup::Undecided)). A type the
    /// module is known to have stays what it is.
    pub fn add_named_type(&mut self, uri: &str, name: &str) {
        if self.module_type(uri, name).is_some() {
            return;
        }
        // A component whose root is written with no name ends in nothing.
        self.files
            .entry(NAMED_TYPES.to_string())
            .or_insert_with(|| Summary {
                shapes: vec![Shape::default()],
                ..Summary::default()
            });
        self.add_type(uri, name, NAMED_TYPES);
    }

    /// Says the program keeps the file at `path` inside itself, and names it
    /// by `address`.
    pub fn add_resource(&mut self, address: &str, path: &str) {
        self.resources.insert(address.to_string(), path.to_string());
    }

    /// The files kept in the program that `address` names: the one it is
    /// the name of, or else, as it may be the start of a name put together
    /// when the program runs, every one whose name starts so.
    pub fn resources(&self, address: &str) -> Vec<(&String, &String)> {
        match self.resources.get_key_value(address) {
            Some(one) => vec![one],
            None => self
                .resources
                .range(address.to_string()..)
                .take_while(|(name, _)| name.starts_with(address))
                .collect(),
        }
    }

    /// Says `file` stands in for a type the program provides natively: what
    /// it is given is taken as such a type takes it.
    pub fn stand_in(&mut self, file: &str) {
        self.standins.insert(file.to_string());
    }

    pub fn stands_in(&self, file: &str) -> bool {
        self.standins.contains(file)
    }

    /// The modules `file` is a type of: it sees their other types as it sees
    /// the files next to it.
    pub fn modules_of(&self, file: &str) -> &[String] {
        self.memberships.get(file).map_or(&[], Vec::as_slice)
    }

    /// Chooses the style behind `import QtQuick.Controls`; `None` keeps the
    /// runtime's own.
    pub fn set_controls_style(&mut self, style: Option<ControlsStyle>) {
        self.controls_style = style;
    }

    pub fn controls_style(&self) -> Option<&ControlsStyle> {
        self.controls_style.as_ref()
    }

    /// Whether `uri` is a module of the project's own.
    pub fn has_module(&self, uri: &str) -> bool {
        self.modules.contains_key(uri) || self.module_scripts.contains_key(uri)
    }

    /// The files that are the types of the project's module `uri`.
    pub fn module_files(&self, uri: &str) -> impl Iterator<Item = &str> {
        self.modules
            .get(uri)
            .into_iter()
            .flat_map(|types| types.values().map(String::as_str))
    }

    /// The names of the types of the project's module `uri`.
    pub(crate) fn module_type_names(&self, uri: &str) -> impl Iterator<Item = &str> {
        self.modules
            .get(uri)
            .into_iter()
            .flat_map(|types| types.keys().map(String::as_str))
    }

    /// The names `directory` has types by: the ones its `qmldir` lists, and
    /// those of its files, `Badge` for `Badge.qml` and for the `Badge.ui.qml`
    /// Qt Design Studio writes. Not every file has each
    /// ([`directory_type`](Self::directory_type)).
    pub(crate) fn directory_type_names<'a>(
        &'a self,
        directory: &'a str,
    ) -> impl Iterator<Item = &'a str> {
        let directory = directory_key(directory);
        let files = self.files.keys().filter_map(move |key| {
            let (dir, name) = key.rsplit_once('/').unwrap_or(("", key));
            (dir == directory).then(|| component_name(name))
        });
        let listed = self.directory_types.get(directory).into_iter();
        files.chain(listed.flat_map(|types| types.keys().map(String::as_str)))
    }

    /// The file the type `name` of the project's module `uri` is.
    pub fn module_type(&self, uri: &str, name: &str) -> Option<&str> {
        self.modules.get(uri)?.get(name).map(String::as_str)
    }

    /// The file the type `name` of the project's module `uri` is to the file
    /// `from`, which imports the module: none for an `internal` type, unless
    /// the file is one of the module's.
    pub fn imported_type(&self, from: &str, uri: &str, name: &str) -> Option<&str> {
        let internal = self.internal_types.get(uri);
        if internal.is_some_and(|names| names.contains(name))
            && !self.modules_of(from).iter().any(|module| module == uri)
        {
            return None;
        }
        self.module_type(uri, name)
    }

    /// Whether the file was added, and has a root object: also true of one
    /// kept in part.
    pub fn has(&self, file: &str) -> bool {
        self.files.contains_key(file)
    }

    pub fn summary(&self, file: &str) -> Option<&Summary> {
        self.files.get(file)
    }

    pub fn shape(&self, key: &Key) -> Option<&Shape> {
        self.files
            .get(&key.file)?
            .shapes
            .iter()
            .find(|shape| shape.inline == key.inline)
    }

    /// The names QML finds only when the program runs: an id of one
    /// component, or something its root declares, that another one's scripts
    /// use. An object is made in the context of whatever made it, and a name
    /// its own component does not have is looked for there.
    ///
    /// A name some type of the runtime's has is taken to be that, unless it
    /// is an id: nobody names an object for a property.
    pub fn dynamic_names(&self, oracle: &impl TypeOracle) -> HashSet<String> {
        let mut has: HashSet<&str> = HashSet::new();
        for shape in self.files.values().flat_map(|summary| &summary.shapes) {
            has.extend(shape.ids.iter().map(String::as_str));
            let declared = shape
                .properties
                .keys()
                .chain(shape.signals.keys())
                .chain(shape.functions.keys())
                .map(String::as_str);
            has.extend(declared.filter(|name| !oracle.is_member_name(name)));
        }
        self.files
            .values()
            .flat_map(|summary| &summary.shapes)
            .flat_map(|shape| {
                shape
                    .mentions
                    .iter()
                    .filter(|name| has.contains(name.as_str()))
            })
            .cloned()
            .collect()
    }

    /// The names the scripts of `file` use that nothing in it declares.
    pub fn mentions(&self, file: &str) -> impl Iterator<Item = &String> {
        self.files
            .get(file)
            .into_iter()
            .flat_map(|summary| &summary.shapes)
            .flat_map(|shape| &shape.mentions)
    }
}

/// What a parsed file says, as far as the other files care. `ljos` is
/// whether it is a `.ljos` file, which its text does not say.
pub fn summarize(document: &LjosDocument<'_>, ljos: bool) -> Summary {
    let mut summary = Summary {
        imports: document
            .imports
            .iter()
            .map(|import| Import {
                source: match &import.source {
                    LjosImportSource::Module(module) => Source::Module(module.to_string()),
                    LjosImportSource::Path(path) => Source::Path((*path).to_string()),
                },
                version: import.version.and_then(Version::parse),
                alias: import.alias.as_ref().map(|alias| alias.name.to_string()),
                lowered: import.lowered,
            })
            .collect(),
        is_singleton: document
            .pragmas
            .iter()
            .any(|pragma| pragma.name == "Singleton"),
        is_bound: pragma_says(document, "ComponentBehavior", "Bound"),
        shapes: Vec::new(),
        ljos,
        prelude_none: pragma_says(document, "Prelude", "none"),
        rootless: document.rootless,
        module_imports: document
            .module_imports
            .iter()
            .map(|import| ModuleImport {
                span: import.span,
                type_only: import.type_only,
                namespace: import
                    .namespace
                    .as_ref()
                    .map(|namespace| namespace.name.to_string()),
                names: import
                    .names
                    .iter()
                    .map(|name| ImportedName {
                        span: name.span,
                        local_span: name.local.as_ref().unwrap_or(&name.imported).span,
                        type_only: name.type_only || import.type_only,
                        imported: name.imported.name.to_string(),
                        local: name.local_name().to_string(),
                    })
                    .collect(),
                specifier: import.specifier.to_string(),
                specifier_span: import.specifier_span,
            })
            .collect(),
    };
    shape(&mut summary, None, &document.root);
    summary
}

fn shape(summary: &mut Summary, inline: Option<&str>, root: &LjosObject<'_>) {
    let mut names = Names::default();
    names.object(root);
    let mut shape = Shape {
        inline: inline.map(str::to_string),
        root: root
            .type_name
            .parts
            .iter()
            .map(|part| (*part).to_string())
            .collect(),
        properties: HashMap::new(),
        signals: HashMap::new(),
        functions: HashMap::new(),
        required: Vec::new(),
        has_default: false,
        default_component: None,
        enums: HashMap::new(),
        ids: HashSet::new(),
        held: HashMap::new(),
        mentions: HashSet::new(),
        bound: HashSet::new(),
        written: HashMap::new(),
        children: HashSet::new(),
        strings: HashMap::new(),
        exported: false,
    };
    bound_names(root, "", &mut shape.written);
    shape.bound = shape.written.keys().cloned().collect();
    shape.children = root
        .members
        .iter()
        .filter_map(|member| match member {
            LjosMember::Object(child) if child.on.is_none() && !crate::scope::is_group(child) => {
                child.type_name.parts.last().map(|part| (*part).to_string())
            }
            _ => None,
        })
        .collect();
    for member in &root.members {
        if let LjosMember::Binding(binding) = member
            && let Some(name) = binding.name.as_simple()
            && let LjosBindingValue::Expression(Expression::StringLiteral(text)) = &binding.value
        {
            shape
                .strings
                .insert(name.to_string(), text.value.text().into_owned());
        }
    }
    shape.mentions = std::mem::take(&mut names.mentions)
        .into_iter()
        .filter(|name| !names.ids.contains(name) && !names.declared.contains(name))
        .collect();
    shape.ids = std::mem::take(&mut names.ids);
    for member in &root.members {
        match member {
            LjosMember::Property(property) => {
                let name = property.name.name.to_string();
                if property.is_required {
                    shape.required.push(name.clone());
                }
                shape.has_default |= property.is_default;
                if property.is_default
                    && property.type_name.as_ref().is_some_and(|type_name| {
                        type_name.name.as_simple() == Some("Component") && !type_name.is_list
                    })
                {
                    shape.default_component = Some(name.clone());
                }
                shape.properties.extend(Declaration::of(property));
            }
            LjosMember::Signal(signal) => {
                shape
                    .signals
                    .insert(signal.name.name.to_string(), ParamShape::of(signal));
            }
            LjosMember::Function(function) => {
                if let Some(id) = &function.id {
                    shape
                        .functions
                        .insert(id.name.to_string(), function_shape(function));
                }
            }
            LjosMember::Enum(declaration) => {
                shape.enums.insert(
                    declaration.name.name.to_string(),
                    declaration
                        .members
                        .iter()
                        .map(|member| EnumKey {
                            name: member.name.name.to_string(),
                            value: member.value,
                        })
                        .collect(),
                );
            }
            _ => {}
        }
    }
    shape.held = names.held_by(&shape.properties);
    summary.shapes.push(shape);
    inline_shapes(summary, root);
}

/// The properties `object` binds, a group's (`anchors { left: ... }`)
/// under its name, with what each is bound to. What a type attaches is under
/// the type's own name, whatever its module is imported `as`: a file that
/// looks for `Accessible.name` cannot know that name.
fn bound_names(object: &LjosObject<'_>, group: &str, out: &mut HashMap<String, BoundValue>) {
    for member in &object.members {
        match member {
            LjosMember::Binding(binding) => {
                out.insert(
                    format!("{group}{}", unqualified(&binding.name.parts).join(".")),
                    BoundValue::of(&binding.value),
                );
            }
            LjosMember::Object(child) if crate::scope::is_group(child) => {
                let group = format!("{group}{}.", unqualified(&child.type_name.parts).join("."));
                bound_names(child, &group, out);
            }
            _ => {}
        }
    }
}

/// `image.source`: the names of a path that is written with nothing else.
pub(crate) fn dotted(expression: &Expression<'_>) -> Option<Vec<String>> {
    match expression {
        Expression::Identifier(id) => Some(vec![id.name.to_string()]),
        Expression::StaticMemberExpression(member) => {
            let mut path = dotted(&member.object)?;
            path.push(member.property.name.to_string());
            Some(path)
        }
        _ => None,
    }
}

/// The path a `property alias` is given: `inner.size`.
fn alias_path(property: &LjosPropertyDeclaration<'_>) -> Option<Vec<String>> {
    let type_name = property.type_name.as_ref()?;
    match &property.value {
        Some(LjosBindingValue::Expression(expression))
            if type_name.name.as_simple() == Some("alias") =>
        {
            dotted(expression)
        }
        _ => None,
    }
}

/// An object and where in another it is written, as [`Within`] says.
#[derive(Clone, Copy)]
struct Around<'d, 'a> {
    outer: &'d LjosObject<'a>,
    inner: &'d LjosObject<'a>,
    place: AroundPlace<'d, 'a>,
}

#[derive(Clone, Copy)]
enum AroundPlace<'d, 'a> {
    Child,
    /// What a binding gives, in the group (`header { }`) it is written in.
    Given(Option<&'d LjosObject<'a>>, &'d LjosBinding<'a>),
    Template,
}

impl Around<'_, '_> {
    fn within(&self) -> Within {
        Within {
            outer: owned(&self.outer.type_name.parts),
            inner: owned(&self.inner.type_name.parts),
            place: match self.place {
                AroundPlace::Child => Place::Child,
                AroundPlace::Template => Place::Template,
                AroundPlace::Given(group, binding) => {
                    let mut path = group.map_or_else(Vec::new, |g| owned(&g.type_name.parts));
                    path.extend(owned(&binding.name.parts));
                    Place::Given(path)
                }
            },
        }
    }
}

fn owned(parts: &[&str]) -> Vec<String> {
    parts.iter().map(|part| (*part).to_string()).collect()
}

/// The ids of a component's objects and the names its scripts use. An inline
/// component is one of its own.
#[derive(Default)]
struct Names<'d, 'a> {
    ids: HashSet<String>,
    /// The objects each id is the id of, and what each is written in.
    held: HashMap<&'a str, Vec<(&'d LjosObject<'a>, Vec<Around<'d, 'a>>)>>,
    /// What the object being read is written in.
    around: Vec<Around<'d, 'a>>,
    /// What any of its objects declares.
    declared: HashSet<String>,
    mentions: HashSet<String>,
}

impl<'d, 'a> Names<'d, 'a> {
    /// The objects the aliases among `properties` lead to, through those of
    /// the objects on the way.
    fn held_by(&self, properties: &HashMap<String, Declaration>) -> HashMap<String, Vec<Held>> {
        let ids = |properties: &HashMap<String, Declaration>| -> Vec<String> {
            let path = |declaration: &Declaration| declaration.alias.as_ref()?.first().cloned();
            properties.values().filter_map(path).collect()
        };
        let mut found = HashMap::new();
        let mut wanted = ids(properties);
        while let Some(id) = wanted.pop() {
            let Some(objects) = self.held.get(id.as_str()) else {
                continue;
            };
            let Entry::Vacant(entry) = found.entry(id) else {
                continue;
            };
            let is_shared = objects.len() > 1;
            let held: Vec<Held> = objects
                .iter()
                .map(|(object, around)| Held {
                    typed: owned(&object.type_name.parts),
                    properties: object
                        .members
                        .iter()
                        .filter_map(|member| match member {
                            LjosMember::Property(property) => Declaration::of(property),
                            _ => None,
                        })
                        .collect(),
                    others: object
                        .members
                        .iter()
                        .filter_map(|member| match member {
                            LjosMember::Signal(signal) => Some(signal.name.name.to_string()),
                            LjosMember::Function(function) => {
                                function.id.as_ref().map(|id| id.name.to_string())
                            }
                            _ => None,
                        })
                        .collect(),
                    within: around
                        .iter()
                        .filter(|_| is_shared)
                        .map(Around::within)
                        .collect(),
                })
                .collect();
            for held in &held {
                wanted.extend(ids(&held.properties));
            }
            entry.insert(held);
        }
        found
    }

    fn object(&mut self, object: &'d LjosObject<'a>) {
        self.members(object, object);
    }

    /// The members of `object`, which is `owner` or a group of it
    /// (`font { }`).
    fn members(&mut self, owner: &'d LjosObject<'a>, object: &'d LjosObject<'a>) {
        let group = (!std::ptr::eq(owner, object)).then_some(object);
        for member in &object.members {
            match member {
                LjosMember::Property(property) => {
                    self.declared.insert(property.name.name.to_string());
                }
                LjosMember::Signal(signal) => {
                    self.declared.insert(signal.name.name.to_string());
                }
                LjosMember::Function(function) => {
                    self.declared
                        .extend(function.id.as_ref().map(|id| id.name.to_string()));
                }
                _ => {}
            }
            match member {
                LjosMember::Object(child) if crate::scope::is_group(child) => {
                    self.members(owner, child);
                }
                // What is set on a property is no child of the object.
                LjosMember::Object(child) if child.on.is_some() => self.object(child),
                LjosMember::Object(child) => self.within(owner, child, AroundPlace::Child),
                LjosMember::Binding(LjosBinding {
                    name,
                    value: LjosBindingValue::Expression(Expression::Identifier(id)),
                    ..
                }) if name.as_simple() == Some("id") => {
                    self.ids.insert(id.name.to_string());
                    self.held
                        .entry(id.name.as_str())
                        .or_default()
                        .push((owner, self.around.clone()));
                }
                LjosMember::Binding(binding) => {
                    let place = AroundPlace::Given(group, binding);
                    self.value(owner, &binding.value, Some(place));
                }
                LjosMember::Property(LjosPropertyDeclaration {
                    value: Some(value),
                    type_name,
                    ..
                }) => {
                    let is_template = type_name.as_ref().is_some_and(|type_name| {
                        type_name.name.as_simple() == Some("Component") && !type_name.is_list
                    });
                    let place = is_template.then_some(AroundPlace::Template);
                    self.value(owner, value, place);
                }
                LjosMember::Function(function) => {
                    if let Some(body) = &function.body {
                        self.visit_function_body(body);
                    }
                }
                _ => {}
            }
        }
    }

    fn within(
        &mut self,
        outer: &'d LjosObject<'a>,
        inner: &'d LjosObject<'a>,
        place: AroundPlace<'d, 'a>,
    ) {
        self.around.push(Around {
            outer,
            inner,
            place,
        });
        self.object(inner);
        self.around.pop();
    }

    /// `place`: where in `owner` the value goes, unless that is a property
    /// it declares which holds an object.
    fn value(
        &mut self,
        owner: &'d LjosObject<'a>,
        value: &'d LjosBindingValue<'a>,
        place: Option<AroundPlace<'d, 'a>>,
    ) {
        let mut object = |child: &'d LjosObject<'a>| match place {
            Some(place) => self.within(owner, child, place),
            None => self.object(child),
        };
        match value {
            LjosBindingValue::Object(child) => object(child),
            LjosBindingValue::Objects(children) => children.iter().for_each(object),
            LjosBindingValue::Expression(expression) => self.visit_expression(expression),
            LjosBindingValue::Statement(statement) => self.visit_statement(statement),
        }
    }
}

impl<'a> Visit<'a> for Names<'_, 'a> {
    fn visit_identifier_reference(&mut self, identifier: &IdentifierReference<'a>) {
        if identifier
            .name
            .starts_with(|c: char| c.is_ascii_lowercase() || c == '_')
        {
            self.mentions.insert(identifier.name.to_string());
        }
    }
}

/// Inline components may be declared anywhere in the file.
fn inline_shapes(summary: &mut Summary, object: &LjosObject<'_>) {
    for member in &object.members {
        match member {
            LjosMember::Object(child) => inline_shapes(summary, child),
            LjosMember::Binding(LjosBinding { value, .. })
            | LjosMember::Property(LjosPropertyDeclaration {
                value: Some(value), ..
            }) => match value {
                LjosBindingValue::Object(child) => inline_shapes(summary, child),
                LjosBindingValue::Objects(children) => {
                    for child in children {
                        inline_shapes(summary, child);
                    }
                }
                _ => {}
            },
            LjosMember::InlineComponent(inline) => {
                // `shape` pushes the component's own shape before those of
                // the components inside it: that one, not the first of its
                // name, is the one this says is exported.
                let own = summary.shapes.len();
                shape(summary, Some(inline.name.name.as_str()), &inline.object);
                summary.shapes[own].exported = inline.export.is_some();
            }
            _ => {}
        }
    }
}

/// `import "lib.js"`, `import "filter.ts"`, `import "size.lts"`: a script,
/// not a directory of types. A `.d.ts` is types alone. (`ljos_ir::is_script_path`
/// says the same for the runtime, which does not link the front end.)
pub fn is_script(path: &str) -> bool {
    path.ends_with(".js")
        || path.ends_with(".mjs")
        || path.ends_with(".lts")
        || (path.ends_with(".ts") && !path.ends_with(".d.ts"))
}

/// `import "ripple.wgsl" as Ripple`, `import "glow.frag" as Glow`: a
/// shader, which is a type of the name the import gives it, not a
/// directory of types. (`ljos_ir::is_shader_path` says the same for the
/// runtime.)
pub fn is_shader(path: &str) -> bool {
    path.ends_with(".wgsl") || path.ends_with(".frag")
}

/// The path on disk of a `file:` URL, with `/` between its parts: the
/// URL percent-decoded, as Qt reads one, so that `%23`, `%3F` and `%25`
/// are `#`, `?` and `%` of a directory's name. `None` for anything else.
fn url_path(url: &str) -> Option<String> {
    let rest = url.strip_prefix("file:")?;
    let rest = match rest.strip_prefix("//") {
        Some(rest) => rest.strip_prefix("localhost").unwrap_or(rest),
        None => rest,
    };
    if !rest.starts_with('/') {
        return None;
    }
    // `file:///C:/x` names `C:/x`.
    let rest = match rest.as_bytes() {
        [b'/', drive, b':', ..] if drive.is_ascii_alphabetic() => &rest[1..],
        _ => rest,
    };
    let bytes = rest.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let hex = |at: usize| bytes.get(at).and_then(|b| char::from(*b).to_digit(16));
        match (bytes[i], hex(i + 1), hex(i + 2)) {
            (b'%', Some(high), Some(low)) => {
                out.push((high * 16 + low) as u8);
                i += 3;
            }
            (b, ..) => {
                out.push(b);
                i += 1;
            }
        }
    }
    Some(
        String::from_utf8_lossy(&out)
            .trim_end_matches('/')
            .to_string(),
    )
}

/// The directory of a file's key: `content` of `content/Clock`.
pub fn directory(file: &str) -> &str {
    file.rsplit_once('/').map_or("", |(directory, _)| directory)
}

/// `path` from `directory`, without `.` and with `..` taken up where it can be.
pub fn join(directory: &str, path: &str) -> String {
    let absolute = path.starts_with('/') || directory.starts_with('/');
    let mut parts: Vec<&str> = if path.starts_with('/') {
        Vec::new()
    } else {
        directory
            .split('/')
            .filter(|part| !part.is_empty())
            .collect()
    };
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." if parts.last().is_some_and(|last| *last != "..") => {
                parts.pop();
            }
            part => parts.push(part),
        }
    }
    let joined = parts.join("/");
    if absolute {
        format!("/{joined}")
    } else {
        joined
    }
}

/// The key of the directory `path` leads to: a lowered `import * as Kit from
/// "./kit/"` keeps its `/`.
pub(crate) fn directory_key(path: &str) -> &str {
    match path.strip_suffix('/') {
        Some(trimmed) if !trimmed.is_empty() => trimmed,
        _ => path,
    }
}

/// The path to reach `target` by from the directory of `file`, both keys.
pub fn relative(file: &str, target: &str) -> String {
    if target.starts_with('/') {
        return target.to_string();
    }
    let from: Vec<&str> = directory(file)
        .split('/')
        .filter(|part| !part.is_empty())
        .collect();
    let to: Vec<&str> = target.split('/').collect();
    let common = from.iter().zip(&to).take_while(|(a, b)| a == b).count();
    let mut parts: Vec<&str> = vec![".."; from.len() - common];
    parts.extend(&to[common..]);
    let path = parts.join("/");
    if path.starts_with("../") {
        path
    } else {
        format!("./{path}")
    }
}
