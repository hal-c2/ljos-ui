//! What a program's size tier has, and what of a file it lacks
//! (docs/research/17-size-tiers.md §4).
//!
//! The pass asks Ljós's own two sets of types ([`qt_types::sets`]) about
//! what a compiled file names: its imports, its objects' types, what they
//! are given and what its expressions read. It says nothing of a name it
//! cannot follow. What it does not see: members read inside an imported
//! TypeScript module or off a local, the types of a function's parameters,
//! members past the second of a chain, a delegate's roles, and the types a
//! program registers itself.

use std::{
    collections::{HashMap, HashSet},
    fmt,
    str::FromStr,
};

use ljos_ir::{
    BindingKind, CompiledFile, Import, ImportSource, Literal, Members, ObjectDef, ObjectValue,
    Resolved, SourceSpan, TypeRef,
};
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

    /// Whether a program can be built for the tier today.
    pub const fn is_built(self) -> bool {
        !matches!(self, Tier::Panel | Tier::Compact)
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

/// The line and column, from 1, of the import of `what` in `source`: a
/// module, or a path in quotes. An import keeps no place of its own in the
/// IR; 1:1 if none is found.
pub fn import_at(source: &str, what: &str) -> (usize, usize) {
    source
        .lines()
        .enumerate()
        .find_map(|(i, line)| {
            let text = line.trim_start();
            let rest = text.strip_prefix("import")?;
            // `important: true` is no import, `import{ a }` is one.
            if rest.starts_with(|c: char| c.is_alphanumeric() || c == '_' || c == '$') {
                return None;
            }
            rest.split(|c: char| c.is_whitespace() || matches!(c, ';' | ',' | '{' | '}'))
                .any(|word| word.trim_matches(['"', '\'']) == what)
                .then(|| (i + 1, line.chars().count() - text.chars().count() + 1))
        })
        .unwrap_or((1, 1))
}

/// A type both sets have, as each has it.
#[derive(Clone, Copy)]
struct Both {
    whole: Type,
    small: Type,
}

impl Both {
    /// How many of the names of `path`, each a member of the one before,
    /// it takes to come to one the whole set has and the small one lacks.
    fn outside(self, path: &[&str]) -> Option<usize> {
        let has = |ty: Type, name: &str| {
            ty.has_property(name) || ty.has_signal(name) || ty.has_method(name)
        };
        let mut at = self;
        for (i, name) in path.iter().enumerate() {
            if !has(at.whole, name) {
                return None;
            }
            if !has(at.small, name) {
                return Some(i + 1);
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
    /// The members the project's files declare, whatever on: an object read
    /// off another (`parent.state`) may be of a component that has its own.
    declared: HashSet<&'a str>,
}

impl<'a> Checker<'a> {
    /// `files` are the project's: what a component of one is made of is
    /// read in the file it is written in.
    pub fn new(tier: Tier, files: &[ReachFile<'a>]) -> Self {
        Self {
            tier,
            files: files.iter().map(|file| (file.key, *file)).collect(),
            declared: files
                .iter()
                .flat_map(|file| &file.compiled.components)
                .flat_map(|component| &component.objects)
                .flat_map(|object| {
                    let properties = object.properties.iter().map(|p| p.name.as_str());
                    let signals = object.signals.iter().map(|s| s.name.as_str());
                    let functions = object.functions.iter().map(|f| f.name.as_str());
                    properties.chain(signals).chain(functions)
                })
                .collect(),
        }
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
                for object in &component.objects {
                    pass.object(at, object);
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

    /// The type as both sets have it that has the member `name` of
    /// `object`, unless a file of the project declares the member.
    fn native(&self, file: &'a CompiledFile, object: &'a ObjectDef, name: &str) -> Option<Both> {
        let (mut file, mut object) = (file, object);
        // The bound only stops components made of each other.
        for _ in 0..16 {
            if declares(object, name) {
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
    fn import_span(&self, what: &str) -> SourceSpan {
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
            self.lacks(uri, self.import_span(uri));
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
                    self.import_span(path),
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

    fn object(&mut self, component: usize, object: &'a ObjectDef) {
        let file = self.file.compiled;
        if let TypeRef::Native { module, name } = &object.ty
            && matches!(look_up(file, module, name), Found::Outside)
        {
            // What is set on it is of a type that is not there.
            self.lacks(self.written(object), object.span);
            return;
        }
        let siblings = &file.components[component].objects;
        if let (Some(path), Some(parent)) = (&object.on, object.parent)
            && let Some(parent) = siblings.get(parent.index())
        {
            let path: Vec<&str> = path.iter().map(String::as_str).collect();
            self.member(parent, &path, object.span);
        }
        self.members(object, component, &[], &object.members);
        for group in &object.grouped {
            let path: Vec<&str> = group.path.iter().map(String::as_str).collect();
            self.members(object, component, &path, &group.members);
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
                let target = alias.object.and_then(|at| {
                    let component = file.components.get(at.component.index())?;
                    component.objects.get(at.object.index())
                });
                if let Some(target) = target {
                    let path: Vec<&str> = alias.path.iter().map(String::as_str).collect();
                    self.member(target, &path, property.span);
                }
            } else if !property.names_component {
                self.named(&property.ty, property.span);
            }
        }
        for signal in &object.signals {
            for param in signal.params.iter().filter(|param| !param.names_component) {
                if let Some(ty) = &param.ty {
                    self.named(ty, object.span);
                }
            }
        }
    }

    /// What `object` is given, under the group `path`.
    fn members(
        &mut self,
        object: &'a ObjectDef,
        component: usize,
        path: &[&str],
        members: &'a Members,
    ) {
        for (name, span) in places(self.file.compiled, component, object, members) {
            let path: Vec<&str> = path.iter().copied().chain(name.split('.')).collect();
            self.member(object, &path, span);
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

    /// The member `path` of `object`.
    fn member(&mut self, object: &'a ObjectDef, path: &[&str], span: SourceSpan) {
        let Some(first) = path.first() else {
            return;
        };
        let Some(both) = self.checker.native(self.file.compiled, object, first) else {
            return;
        };
        if let Some(count) = both.outside(path) {
            self.lacks_member(type_name(&object.ty), &path[..count], span);
        }
    }

    /// The member `path` of what the type `name` attaches.
    fn attached(&mut self, name: &str, ty: Both, path: &[&str], span: SourceSpan) {
        if let Some(count) = ty.attached().and_then(|both| both.outside(path)) {
            self.lacks_member(name, &path[..count], span);
        }
    }

    /// The member the names of `path` lead to from a `ty`, unless what is
    /// before the last may be an object that declares it.
    fn lacks_member(&mut self, ty: &str, path: &[&str], span: SourceSpan) {
        if let [_, .., last] = path
            && self.checker.declared.contains(last)
        {
            return;
        }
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
        let file = self.file.compiled;
        let chain: Vec<&str> = read.chain.iter().map(String::as_str).collect();
        let object = |at: ljos_ir::ObjRef| {
            file.components
                .get(at.component.index())?
                .objects
                .get(at.object.index())
        };
        let from = |object: Option<&'a ObjectDef>, pass: &mut Self| {
            if let Some(object) = object {
                let path: Vec<&str> = std::iter::once(read.name.as_str())
                    .chain(chain.iter().copied())
                    .collect();
                pass.member(object, &path, read.span);
            }
        };
        match resolved {
            Resolved::ScopeProp => from(object(read.scope), self),
            Resolved::RootProp => from(
                file.components
                    .get(read.scope.component.index())
                    .and_then(|component| component.objects.first()),
                self,
            ),
            Resolved::OuterProp(at) => from(object(*at), self),
            Resolved::Id(at) | Resolved::OuterId(at) => {
                if let Some(object) = object(*at) {
                    self.member(object, &chain, read.span);
                }
            }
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
                    if let Some(count) = both.outside(&chain) {
                        self.lacks_member(type_name(ty), &chain[..count], read.span);
                    }
                }
            },
            Resolved::Type(ty) => self.type_used(ty, read.span),
            Resolved::ImportNs(ImportSource::Module(uri)) => {
                if let Some(name) = chain.first()
                    && name.starts_with(char::is_uppercase)
                    && matches!(among([uri.as_str()], name), Found::Outside)
                {
                    self.lacks(name, read.span);
                }
            }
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
                    | Resolved::ImportNs(_)
            ) =>
            {
                self.read(read, fallback);
            }
            Resolved::Enum(_)
            | Resolved::ImportNs(ImportSource::Path(_))
            | Resolved::ContextProp { .. }
            | Resolved::Local
            | Resolved::Global { .. }
            | Resolved::Unknown => {}
        }
    }
}

/// The names given in `members`, each with where it is written: an object
/// given to a property is written where the first of its values is.
fn places<'a>(
    file: &'a CompiledFile,
    component: usize,
    object: &ObjectDef,
    members: &'a Members,
) -> Vec<(&'a str, SourceSpan)> {
    let value_span = |value: &ObjectValue| {
        match value {
            ObjectValue::Object(at) => file.components[component].objects.get(at.index()),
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

    use super::{PLANNED, Tier};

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
