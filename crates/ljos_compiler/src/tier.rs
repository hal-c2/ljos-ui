//! What a program's size tier has, and what of a file it lacks
//! (docs/research/17-size-tiers.md §4).
//!
//! The pass asks Ljós's own two sets of types ([`qt_types::sets`]) about
//! what a compiled file names: its imports, its objects' types, what they
//! are given and what its expressions read. It says nothing of a name it
//! cannot follow. What it does not see: members read inside an imported
//! TypeScript module or off a local, the types of a function's parameters,
//! members past the second of a chain, a delegate's roles, and the types a
//! program registers itself. An object is taken for a child of the item it
//! is written in; where that is not told, a member of its `parent` that a
//! component of the program declares is left alone.

use std::{collections::HashMap, fmt, str::FromStr};

use ljos_ir::{
    BindingKind, CompIdx, CompiledFile, Import, ImportSource, Literal, Members, ObjIdx, ObjRef,
    ObjectDef, ObjectValue, Resolved, SourceSpan, TypeRef,
};
use ljos_syntax::ast::LjosImportSource;
use oxc_allocator::Allocator;
use qt_types::sets::{Set, Type};

use crate::{
    Code, Diagnostic, NameRead,
    reach::{ReachFile, component_root, type_name},
};

/// How much of Ljós a program is built with, from the least. Each has what
/// the one before it has.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Tier {
    /// No operating system.
    Device,
    /// Linux with no window system.
    Panel,
    /// A small program in a window.
    Compact,
    /// The whole toolkit, less what the program does not reach.
    #[default]
    App,
    /// What `app` has, changed by the person using it.
    Full,
}

/// A name that is none of the tiers'.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{0:?} is no size tier: one of device, panel, compact, app, full")]
pub struct UnknownTier(pub String);

impl Tier {
    pub const ALL: [Tier; 5] = [
        Tier::Device,
        Tier::Panel,
        Tier::Compact,
        Tier::App,
        Tier::Full,
    ];

    /// As `Cargo.toml` and `--tier` write it.
    pub const fn name(self) -> &'static str {
        match self {
            Tier::Device => "device",
            Tier::Panel => "panel",
            Tier::Compact => "compact",
            Tier::App => "app",
            Tier::Full => "full",
        }
    }

    /// Whether a program of the tier may have the JavaScript engine.
    pub const fn has_scripts(self) -> bool {
        matches!(self, Tier::App | Tier::Full)
    }

    /// Whether a program of the tier is shown in a window, by a system that
    /// has settings of its own, such as a colour scheme.
    pub const fn has_window(self) -> bool {
        !matches!(self, Tier::Device | Tier::Panel)
    }

    /// Whether a program can be built for the tier today.
    pub const fn is_built(self) -> bool {
        !matches!(self, Tier::Compact)
    }

    /// The types a program of the tier chooses from.
    pub const fn set(self) -> Set {
        match self {
            // DECISION: `compact` is to add types of its own (`PLANNED`).
            // Until it has them it is checked as what it has for certain.
            Tier::Device | Tier::Panel | Tier::Compact => Set::Small,
            Tier::App | Tier::Full => Set::Whole,
        }
    }

    /// What a check for the tier has to say about itself: that what it
    /// finds right has not been shown to run, for a tier not built yet.
    pub fn note(self) -> Option<String> {
        (!self.is_built()).then(|| {
            format!(
                "the \"{self}\" tier is not built yet: this checks the types and scripts the \
                 \"device\" tier has, which it will have too"
            )
        })
    }

    /// That `what` is outside the tier, and the smallest tier that has it.
    fn lacks(self, what: &str, planned: bool) -> String {
        match (self, planned) {
            (Tier::Compact, true) => {
                format!("{what} is not in the \"compact\" tier yet: it is there from \"app\" on")
            }
            (_, true) => format!(
                "{what} is not in the \"{self}\" tier: it is there from \"compact\" on, where \
                 it is not built yet, so today from \"app\" on"
            ),
            (_, false) => {
                format!("{what} is not in the \"{self}\" tier: it is there from \"app\" on")
            }
        }
    }
}

impl fmt::Display for Tier {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

impl FromStr for Tier {
    type Err = UnknownTier;

    fn from_str(name: &str) -> Result<Self, UnknownTier> {
        Tier::ALL
            .into_iter()
            .find(|tier| tier.name() == name)
            .ok_or_else(|| UnknownTier(name.to_owned()))
    }
}

/// The types `compact` is to have beside the small set's (#2016).
const PLANNED: &[&str] = &[
    "FocusScope",
    "Flickable",
    "Image",
    "KeyNavigation",
    "ListView",
    "Loader",
    "TextEdit",
    "TextInput",
];

/// The design system's module: its types but [`DESIGN_OUTSIDE`] are QML
/// files, which a build for a device compiles with the program's own.
const DESIGN: &str = "Ljos.Design";

/// The types of [`DESIGN`] the small set cannot make: one in Rust, and two
/// files that set a value with `PropertyAction`.
const DESIGN_OUTSIDE: &[&str] = &["Appearance", "EnterTransition", "ExitTransition"];

/// Something of a file that runs only in the JavaScript engine, as the
/// caller found by the rule a run without one refuses it by.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NeedsEngine {
    Expression {
        kind: BindingKind,
        span: SourceSpan,
        /// Why the binding VM does not run it.
        tier1: String,
        /// Why it is not compiled ahead of time.
        ahead: String,
    },
    /// An imported script, by the path the file writes or else its key.
    Script { path: String },
}

/// What an expression of the kind `kind` is to its author.
pub fn kind_name(kind: BindingKind) -> &'static str {
    match kind {
        BindingKind::Property => "binding",
        BindingKind::Handler => "signal handler",
        BindingKind::Function => "function",
    }
}

/// What an import is of, as a file writes it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Imported<'a> {
    /// `import QtQuick as Q`: never the name it is imported by.
    Module(&'a str),
    /// `import "./Kit.ljos"`, `import { a } from "./logic.lts"`.
    Path(&'a str),
}

/// The line and column, from 1, of the import of `what` in `source`. An
/// import keeps no place of its own in the IR, so the text is read for it;
/// 1:1 if none is found.
pub fn import_at(source: &str, what: Imported<'_>) -> (usize, usize) {
    let allocator = Allocator::default();
    // What the scripts are read as says nothing of the imports.
    let document = ljos_syntax::parse_as(&allocator, source, ljos_syntax::Scripts::Typed).document;
    let named = document.imports.iter().filter(|import| match what {
        Imported::Module(uri) => {
            matches!(&import.source, LjosImportSource::Module(name) if name.to_string() == uri)
        }
        Imported::Path(path) => {
            matches!(&import.source, LjosImportSource::Path(of) if *of == path)
        }
    });
    let of_names = document
        .module_imports
        .iter()
        .filter(|import| matches!(what, Imported::Path(path) if import.specifier == path));
    named
        .map(|import| import.span.start)
        .chain(of_names.map(|import| import.span.start))
        .min()
        .map_or((1, 1), |start| ljos_syntax::position(source, start))
}

/// A type both sets have, as each has it.
#[derive(Clone, Copy)]
struct Both {
    whole: Type,
    small: Type,
}

impl Both {
    /// How many of the names of `path`, each a member of the one before,
    /// it takes to come to one the whole set has and the small one lacks,
    /// and the type that one is read off, as the whole set has it.
    fn outside(self, path: &[&str]) -> Option<(usize, Type)> {
        let has = |ty: Type, name: &str| {
            ty.has_property(name) || ty.has_signal(name) || ty.has_method(name)
        };
        let mut at = self;
        for (i, name) in path.iter().enumerate() {
            if !has(at.whole, name) {
                return None;
            }
            if !has(at.small, name) {
                return Some((i + 1, at.whole));
            }
            // The small set declares many an object as a `QtObject` where
            // the whole one says which (`Item.parent`): it is the same
            // object, so of the same type.
            let whole = at.whole.value_type(name)?;
            let small = Set::Small.same_as(whole).or_else(|| {
                at.small
                    .value_type(name)
                    .filter(|small| !small.is_any_object())
            })?;
            at = Both { whole, small };
        }
        None
    }

    fn attached(self) -> Option<Both> {
        Some(Both {
            whole: self.whole.attached()?,
            small: self.small.attached()?,
        })
    }
}

/// What the two sets say of a type a file names.
enum Found {
    /// Neither has it, as far as the pass can tell.
    Unknown,
    /// The whole set alone has it.
    Outside,
    In(Both),
}

impl Found {
    fn both(self) -> Option<Both> {
        match self {
            Found::In(both) => Some(both),
            Found::Unknown | Found::Outside => None,
        }
    }
}

/// Looks through a project's files for what a tier lacks.
#[derive(Debug)]
pub struct Checker<'a> {
    tier: Tier,
    files: HashMap<&'a str, ReachFile<'a>>,
    /// The members the files' objects declare, and by each what native types
    /// the objects that do are made of: none for one the pass cannot tell.
    declared: HashMap<&'a str, Vec<Option<Type>>>,
}

impl<'a> Checker<'a> {
    /// `files` are all the program's, those of its import path with them,
    /// and none that is no part of it: what a component is made of is read
    /// in the file it is written in, and an object whose component is not
    /// known may be of any of them ([`Checker::may_declare`]).
    pub fn new(tier: Tier, files: &[ReachFile<'a>]) -> Self {
        let mut checker = Self {
            tier,
            files: files.iter().map(|file| (file.key, *file)).collect(),
            declared: HashMap::new(),
        };
        if tier.set() == Set::Whole {
            return checker;
        }
        let mut declared: HashMap<&str, Vec<Option<Type>>> = HashMap::new();
        for file in files {
            let objects = file.compiled.components.iter().flat_map(|c| &c.objects);
            for object in objects {
                let properties = object.properties.iter().map(|p| p.name.as_str());
                let signals = object.signals.iter().map(|s| s.name.as_str());
                let functions = object.functions.iter().map(|f| f.name.as_str());
                let mut names = properties.chain(signals).chain(functions).peekable();
                if names.peek().is_none() {
                    continue;
                }
                let made_of = checker
                    .made_of(file.compiled, object, |_| false)
                    .map(|both| both.whole);
                for name in names {
                    declared.entry(name).or_default().push(made_of);
                }
            }
        }
        checker.declared = declared;
        checker
    }

    /// What the file `key` uses that the tier lacks, each an error where it
    /// is written: none for a tier with everything. `reads` are the names
    /// its expressions read ([`crate::Compiled::reads`]), and `scripts` what
    /// of it needs the JavaScript engine.
    pub fn file(&self, key: &str, reads: &[NameRead], scripts: &[NeedsEngine]) -> Vec<Diagnostic> {
        let Some(file) = self.files.get(key) else {
            return Vec::new();
        };
        let mut pass = Pass {
            checker: self,
            file: *file,
            found: Vec::new(),
        };
        if self.tier.set() == Set::Small {
            pass.imports();
            for (at, component) in file.compiled.components.iter().enumerate() {
                for (index, object) in component.objects.iter().enumerate() {
                    pass.object(at, index, object);
                }
            }
            for read in reads {
                pass.read(read, &read.resolved);
            }
        }
        if !self.tier.has_scripts() {
            pass.scripts(scripts);
        }
        let mut found = pass.found;
        found.sort_by(|a, b| {
            (a.span.line, a.span.column, &a.message).cmp(&(b.span.line, b.span.column, &b.message))
        });
        found.dedup_by(|a, b| {
            a.span.line == b.span.line && a.span.column == b.span.column && a.message == b.message
        });
        found
    }

    /// The native type, as both sets have it, that `object` and the
    /// components it is one of come down to: none where one is `barred`.
    fn made_of(
        &self,
        file: &'a CompiledFile,
        object: &'a ObjectDef,
        barred: impl Fn(&ObjectDef) -> bool,
    ) -> Option<Both> {
        let (mut file, mut object) = (file, object);
        // The bound only stops components made of each other.
        for _ in 0..16 {
            if barred(object) {
                return None;
            }
            match &object.ty {
                TypeRef::Native { module, name } => return look_up(file, module, name).both(),
                TypeRef::Component { file: key, inline } => {
                    file = self.files.get(key.as_str())?.compiled;
                    object = component_root(file, inline.as_deref())?;
                }
                TypeRef::Unresolved(_) => return None,
            }
        }
        None
    }

    /// How many of the names of `path`, a member of the object `at` of
    /// `file`, it takes to come to one the tier lacks: none where a
    /// component declares it, or may.
    fn lacking(&self, file: &'a CompiledFile, at: ObjRef, path: &[&str]) -> Option<usize> {
        let (first, rest) = path.split_first()?;
        let object = object_at(file, at)?;
        let both = self.made_of(file, object, |object| declares(object, first))?;
        // An object written in the file is known with all it declares, where
        // a type says only that a parent is an item.
        if *first == "parent"
            && let Some(parent) = self.parent(file, at)
        {
            return self.lacking(file, parent, rest).map(|count| count + 1);
        }
        self.outside(both, path)
    }

    /// As [`Checker::lacking`], of what a `both` has by itself.
    fn outside(&self, both: Both, path: &[&str]) -> Option<usize> {
        let (count, of) = both.outside(path)?;
        (count == 1 || !self.may_declare(of, path[count - 1])).then_some(count)
    }

    /// Whether an object of which only the native type `of` is known may be
    /// one whose component declares `name`. What is no object, a `font`, is
    /// of no component.
    fn may_declare(&self, of: Type, name: &str) -> bool {
        let object = Set::Whole.type_named("QtQml", "QtObject");
        if !object.is_some_and(|object| of.inherits(object)) {
            return false;
        }
        [Some(name), name.strip_suffix("Changed")]
            .into_iter()
            .flatten()
            .filter_map(|name| self.declared.get(name))
            .flatten()
            .any(|made_of| made_of.is_none_or(|ty| ty.inherits(of)))
    }

    /// What `parent` is of the object `at`, where the file says: an object
    /// among the children of an item that keeps them itself.
    fn parent(&self, file: &'a CompiledFile, at: ObjRef) -> Option<ObjRef> {
        let object = object_at(file, at)?;
        let parent = ObjRef {
            component: at.component,
            object: object.parent?,
        };
        let holder = object_at(file, parent)?;
        let is_child = holder
            .children
            .iter()
            .any(|child| matches!(child, ObjectValue::Object(child) if *child == at.object));
        let members = &object.members;
        let is_given = members.assignments.iter().any(|a| a.name == "parent")
            || members.bindings.iter().any(|b| b.name == "parent")
            || members.objects.iter().any(|o| o.name == "parent");
        if !is_child || is_given || object.on.is_some() {
            return None;
        }
        // A component with a default property of its own puts its children
        // where it likes, and one with a `contentItem` puts them in that.
        let ty = self
            .made_of(file, holder, |object| {
                object.properties.iter().any(|p| p.is_default)
            })?
            .whole;
        let item = Set::Whole.type_named("QtQuick", "Item")?;
        (ty.inherits(item)
            && ty.default_property() == Some("data")
            && !ty.has_property("contentItem"))
        .then_some(parent)
    }
}

/// One file's check.
struct Pass<'c, 'a> {
    checker: &'c Checker<'a>,
    file: ReachFile<'a>,
    found: Vec<Diagnostic>,
}

impl<'a> Pass<'_, 'a> {
    fn error(&mut self, message: String, span: SourceSpan) {
        self.found
            .push(Diagnostic::error(Code::OutsideTier, message, span));
    }

    /// That the type or module `name` is outside the tier.
    fn lacks(&mut self, name: &str, span: SourceSpan) {
        let message = self.checker.tier.lacks(name, PLANNED.contains(&name));
        self.error(message, span);
    }

    /// Where the file imports `what`.
    fn import_span(&self, what: Imported<'_>) -> SourceSpan {
        let (line, column) = self
            .file
            .source
            .map_or((1, 1), |source| import_at(source, what));
        SourceSpan {
            start: 0,
            end: 0,
            line: line as u32,
            column: column as u32,
        }
    }

    fn imports(&mut self) {
        let file = self.file.compiled;
        for import in &file.imports {
            let ImportSource::Module(uri) = &import.source else {
                continue;
            };
            // An import of the prelude's never fails a load, and one whose
            // types stand in has its warning.
            if import.implicit
                || import.in_project
                || import.stands_in
                || file.from_prelude(import)
                || uri == DESIGN
                || !Set::Whole.has_module(uri)
                || Set::Small.has_module(uri)
            {
                continue;
            }
            self.lacks(uri, self.import_span(Imported::Module(uri)));
        }
    }

    fn scripts(&mut self, scripts: &[NeedsEngine]) {
        let tier = self.checker.tier;
        for script in scripts {
            match script {
                NeedsEngine::Expression {
                    kind, span, ahead, ..
                } => self.error(
                    format!(
                        "this {} runs as a script, and the \"{tier}\" tier has no JavaScript \
                         engine: {ahead}",
                        kind_name(*kind)
                    ),
                    *span,
                ),
                NeedsEngine::Script { path } => self.error(
                    format!(
                        "\"{path}\" runs as a script, and the \"{tier}\" tier has no JavaScript \
                         engine"
                    ),
                    self.import_span(Imported::Path(path)),
                ),
            }
        }
    }

    /// The name of `object`'s type as the file writes it, `Tap` where the
    /// type is `TapHandler` by another module's name.
    fn written(&self, object: &'a ObjectDef) -> &'a str {
        let from_source = || {
            let text = self.file.source?.get(object.span.start as usize..)?;
            let end = text
                .find(|c: char| !(c.is_alphanumeric() || c == '_' || c == '.'))
                .unwrap_or(text.len());
            let name = text[..end].rsplit('.').next()?;
            name.starts_with(char::is_uppercase).then_some(name)
        };
        from_source().unwrap_or_else(|| type_name(&object.ty))
    }

    fn object(&mut self, component: usize, index: usize, object: &'a ObjectDef) {
        let file = self.file.compiled;
        if let TypeRef::Native { module, name } = &object.ty
            && matches!(look_up(file, module, name), Found::Outside)
        {
            // What is set on it is of a type that is not there.
            self.lacks(self.written(object), object.span);
            return;
        }
        let component = CompIdx(component as u32);
        let at = ObjRef {
            component,
            object: ObjIdx(index as u32),
        };
        if let (Some(path), Some(parent)) = (&object.on, object.parent) {
            let path: Vec<&str> = path.iter().map(String::as_str).collect();
            let parent = ObjRef {
                component,
                object: parent,
            };
            self.member(parent, &path, object.span);
        }
        self.members(at, object, &[], &object.members);
        for group in &object.grouped {
            let path: Vec<&str> = group.path.iter().map(String::as_str).collect();
            self.members(at, object, &path, &group.members);
        }
        for attached in &object.attached {
            let places = places(file, component, object, &attached.members);
            let Some(first) = places.first().map(|(_, span)| *span) else {
                continue;
            };
            let name = type_name(&attached.ty);
            match self.type_ref(&attached.ty) {
                Found::Unknown => {}
                Found::Outside => self.lacks(name, first),
                Found::In(both) => {
                    for (member, span) in places {
                        self.attached(name, both, &member.split('.').collect::<Vec<_>>(), span);
                    }
                }
            }
            self.enums(&attached.members);
        }
        for property in &object.properties {
            if let Some(alias) = &property.alias {
                if let Some(target) = alias.object {
                    let path: Vec<&str> = alias.path.iter().map(String::as_str).collect();
                    self.member(target, &path, property.span);
                }
            } else if !property.names_component {
                self.named(&property.ty, property.span);
            }
        }
    }

    /// What `object`, which is at `at`, is given under the group `path`.
    fn members(&mut self, at: ObjRef, object: &'a ObjectDef, path: &[&str], members: &'a Members) {
        for (name, span) in places(self.file.compiled, at.component, object, members) {
            let path: Vec<&str> = path.iter().copied().chain(name.split('.')).collect();
            self.member(at, &path, span);
        }
        self.enums(members);
    }

    /// The enum values among what is given whose number is only known to
    /// the type itself, which must then be there.
    fn enums(&mut self, members: &Members) {
        for assignment in &members.assignments {
            self.literal(&assignment.value, assignment.span);
        }
    }

    fn literal(&mut self, value: &Literal, span: SourceSpan) {
        match value {
            Literal::Enum(of) if of.value.is_none() => self.type_used(&of.ty, span),
            Literal::List(items) => {
                for item in items {
                    self.literal(item, span);
                }
            }
            Literal::Object(entries) => {
                for (_, value) in entries {
                    self.literal(value, span);
                }
            }
            _ => {}
        }
    }

    /// The member `path` of the object `at`.
    fn member(&mut self, at: ObjRef, path: &[&str], span: SourceSpan) {
        let file = self.file.compiled;
        if let Some(count) = self.checker.lacking(file, at, path)
            && let Some(object) = object_at(file, at)
        {
            self.lacks_member(type_name(&object.ty), &path[..count], span);
        }
    }

    /// The member `path` of what the type `name` attaches.
    fn attached(&mut self, name: &str, ty: Both, path: &[&str], span: SourceSpan) {
        if let Some(count) = ty
            .attached()
            .and_then(|both| self.checker.outside(both, path))
        {
            self.lacks_member(name, &path[..count], span);
        }
    }

    /// That the member the names of `path` lead to from a `ty` is outside.
    fn lacks_member(&mut self, ty: &str, path: &[&str], span: SourceSpan) {
        let what = format!("{ty}.{}", path.join("."));
        let message = self.checker.tier.lacks(&what, false);
        self.error(message, span);
    }

    fn type_ref(&self, ty: &TypeRef) -> Found {
        match ty {
            TypeRef::Native { module, name } => look_up(self.file.compiled, module, name),
            // One of the project's is checked where it is written.
            TypeRef::Component { .. } | TypeRef::Unresolved(_) => Found::Unknown,
        }
    }

    fn type_used(&mut self, ty: &TypeRef, span: SourceSpan) {
        if matches!(self.type_ref(ty), Found::Outside) {
            self.lacks(type_name(ty), span);
        }
    }

    /// The type a declaration names, as written: `Item`, `Q.Item`.
    fn named(&mut self, written: &str, span: SourceSpan) {
        let (alias, name) = match written.rsplit_once('.') {
            Some((alias, name)) => (Some(alias), name),
            None => (None, written),
        };
        if !name.starts_with(char::is_uppercase) {
            return;
        }
        let modules = self
            .file
            .compiled
            .imports
            .iter()
            .filter(|import| import.alias.as_deref() == alias)
            .filter_map(module);
        if matches!(among(modules, name), Found::Outside) {
            self.lacks(name, span);
        }
    }

    /// A name an expression reads, taken for `resolved`.
    fn read(&mut self, read: &NameRead, resolved: &Resolved) {
        let chain: Vec<&str> = read.chain.iter().map(String::as_str).collect();
        let from = |at: ObjRef, pass: &mut Self| {
            let path: Vec<&str> = std::iter::once(read.name.as_str())
                .chain(chain.iter().copied())
                .collect();
            pass.member(at, &path, read.span);
        };
        match resolved {
            Resolved::ScopeProp => from(read.scope, self),
            Resolved::RootProp => from(
                ObjRef {
                    component: read.scope.component,
                    object: ObjIdx(0),
                },
                self,
            ),
            Resolved::OuterProp(at) => from(*at, self),
            Resolved::Id(at) | Resolved::OuterId(at) => self.member(*at, &chain, read.span),
            Resolved::Attached { ty, member } => match self.type_ref(ty) {
                Found::Unknown => {}
                Found::Outside => self.lacks(type_name(ty), read.span),
                Found::In(both) => {
                    let path = if chain.is_empty() && !member.is_empty() {
                        vec![member.as_str()]
                    } else {
                        chain
                    };
                    self.attached(type_name(ty), both, &path, read.span);
                }
            },
            Resolved::Enum(of) if of.value.is_none() => self.type_used(&of.ty, read.span),
            Resolved::Singleton(ty) => match self.type_ref(ty) {
                Found::Unknown => {}
                Found::Outside => self.lacks(type_name(ty), read.span),
                Found::In(both) => {
                    if let Some(count) = self.checker.outside(both, &chain) {
                        self.lacks_member(type_name(ty), &chain[..count], read.span);
                    }
                }
            },
            Resolved::Type(ty) => self.type_used(ty, read.span),
            // What the context has of the name is only known at run time;
            // a type is what it is with or without one.
            Resolved::ContextProp {
                fallback: Some(fallback),
                ..
            } if matches!(
                **fallback,
                Resolved::Type(_)
                    | Resolved::Singleton(_)
                    | Resolved::Attached { .. }
                    | Resolved::Enum(_)
            ) =>
            {
                self.read(read, fallback);
            }
            // A type read through an import's name is resolved as the type:
            // what is left of the import alone names none.
            Resolved::Enum(_)
            | Resolved::ImportNs(_)
            | Resolved::ContextProp { .. }
            | Resolved::Local
            | Resolved::Global { .. }
            | Resolved::Unknown => {}
        }
    }
}

fn object_at(file: &CompiledFile, at: ObjRef) -> Option<&ObjectDef> {
    file.components
        .get(at.component.index())?
        .objects
        .get(at.object.index())
}

/// The names given in `members`, each with where it is written: an object
/// given to a property is written where the first of its values is.
fn places<'a>(
    file: &'a CompiledFile,
    component: CompIdx,
    object: &ObjectDef,
    members: &'a Members,
) -> Vec<(&'a str, SourceSpan)> {
    let value_span = |value: &ObjectValue| {
        match value {
            ObjectValue::Object(object) => object_at(
                file,
                ObjRef {
                    component,
                    object: *object,
                },
            ),
            ObjectValue::Component(at) => file.components.get(at.index())?.objects.first(),
        }
        .map(|object| object.span)
    };
    let mut places: Vec<(&str, SourceSpan)> = Vec::new();
    places.extend(
        members
            .assignments
            .iter()
            .map(|a| (a.name.as_str(), a.span)),
    );
    places.extend(
        members
            .bindings
            .iter()
            .map(|b| (b.name.as_str(), b.name_span)),
    );
    places.extend(
        members
            .handlers
            .iter()
            .map(|h| (h.signal.as_str(), h.name_span)),
    );
    places.extend(members.objects.iter().map(|given| {
        let span = given.values.first().and_then(value_span);
        (given.name.as_str(), span.unwrap_or(object.span))
    }));
    places
}

fn module(import: &Import) -> Option<&str> {
    match &import.source {
        ImportSource::Module(uri) => Some(uri),
        ImportSource::Path(_) => None,
    }
}

/// The type `name` the compiler found in the module `of`. It chose among
/// what its own table has, and Ljós may have the type in another of the
/// modules the file imports.
fn look_up(file: &CompiledFile, of: &str, name: &str) -> Found {
    // Ljós's description has no module `QML`, where Qt's has `Component`.
    let of = if of == "QML" { "QtQml" } else { of };
    among(
        std::iter::once(of).chain(file.imports.iter().filter_map(module)),
        name,
    )
}

fn among<'u>(modules: impl IntoIterator<Item = &'u str>, name: &str) -> Found {
    let (mut whole, mut small) = (None, None);
    for uri in modules {
        if whole.is_none() {
            whole = Set::Whole.type_named(uri, name);
            if whole.is_some() && uri == DESIGN {
                return if DESIGN_OUTSIDE.contains(&name) {
                    Found::Outside
                } else {
                    Found::Unknown
                };
            }
        }
        small = small.or_else(|| Set::Small.type_named(uri, name));
    }
    match (whole, small) {
        (None, _) => Found::Unknown,
        (Some(_), None) => Found::Outside,
        (Some(whole), Some(small)) => Found::In(Both { whole, small }),
    }
}

/// Whether `object` declares the member `name` itself.
fn declares(object: &ObjectDef, name: &str) -> bool {
    let property = |name: &str| object.properties.iter().any(|p| p.name == name);
    property(name)
        || name.strip_suffix("Changed").is_some_and(property)
        || object.signals.iter().any(|signal| signal.name == name)
        || object
            .functions
            .iter()
            .any(|function| function.name == name)
        || object.enums.iter().any(|of| of.name == name)
}

#[cfg(test)]
mod tests {
    use qt_types::sets::Set;

    use super::{Imported, PLANNED, Tier, import_at};

    /// What `compact` is to add is there to add, and is not already there:
    /// a name that comes to the small set leaves the list.
    #[test]
    fn what_is_planned_is_in_the_whole_set_and_not_in_the_small_one() {
        for name in PLANNED {
            assert!(Set::Whole.type_named("QtQuick", name).is_some(), "{name}");
            assert!(Set::Small.type_named("QtQuick", name).is_none(), "{name}");
        }
    }

    #[test]
    fn an_import_is_found_by_what_it_is_of_and_not_by_its_name() {
        let source = "import QtQuick as Widgets\n\
                      import { Kit, Widgets } from \"./my kit.lts\"\n  import Widgets;\n\
                      import \"Widgets\" as W\nimport{ a } from './a.ts'\n\
                      Item {\n    important: true\n}\n";
        for (what, at) in [
            (Imported::Module("QtQuick"), (1, 1)),
            (Imported::Module("Widgets"), (3, 3)),
            (Imported::Path("./my kit.lts"), (2, 1)),
            (Imported::Path("Widgets"), (4, 1)),
            (Imported::Path("./a.ts"), (5, 1)),
            (Imported::Module("Nowhere"), (1, 1)),
        ] {
            assert_eq!(import_at(source, what), at, "{what:?}");
        }
    }

    #[test]
    fn an_import_is_found_where_it_starts_however_it_is_laid_out() {
        let source = "// import Kit\n/*\nimport Kit\n*/\nimport\n    QtQuick.Controls\n\
                      import /* the parts */ Kit\nimport {\n    a,\n    b,\n} from \"./b.lts\"\n\
                      /* first */ import { c } from \"./c.lts\"\n\
                      Item {\n    property string path: \"./d.lts\"\n}\n";
        for (what, at) in [
            (Imported::Module("QtQuick.Controls"), (5, 1)),
            (Imported::Module("Kit"), (7, 1)),
            (Imported::Path("./b.lts"), (8, 1)),
            (Imported::Path("./c.lts"), (12, 13)),
            (Imported::Path("./d.lts"), (1, 1)),
        ] {
            assert_eq!(import_at(source, what), at, "{what:?}");
        }
    }

    #[test]
    fn a_tier_is_read_by_its_name_and_only_what_is_not_built_has_a_note() {
        for tier in Tier::ALL {
            assert_eq!(tier.name().parse(), Ok(tier));
            assert_eq!(tier.note().is_some(), !tier.is_built());
        }
        let error = "tiny".parse::<Tier>().unwrap_err().to_string();
        let all = Tier::ALL.map(Tier::name).join(", ");
        assert!(error.ends_with(&all), "{error}");
    }
}
