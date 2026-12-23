//! A file kept keeps the files it uses whose names it binds as Qt's.
//!
//! A file kept in Qt's QML that sets `color` on a `Button` of the project
//! whose root is a `Rectangle` needs that `Button` to have a `color`: lowered,
//! it has a `fill`. So a file that a kept file uses, by a name of it (a
//! type, a `"Button.qml"`, an imported directory or module), is kept too
//! when the kept file binds on it a name its lowering renames, and so on
//! for the files that one uses. A file that binds nothing renamed on it is
//! lowered: a kept `.qml` names a `.ljos` beside it as it names a `.qml`,
//! and `ljos migrate` renames the addresses that name it. Only a kept file
//! that does with its files what the pass cannot read keeps every one. A
//! lowered file may use a kept one: the pass lowers it knowing the type is
//! Qt's, keeping each name it binds on it ([`Root::kept`](crate::Root::kept)),
//! so a project is lowered a file at a time.

use std::collections::{BTreeMap, BTreeSet};

use ljos_syntax::{
    Allocator,
    ast::{LjosBindingValue, LjosImportSource, LjosMember, LjosObject},
};
use oxc_ast::ast::{Expression, StaticMemberExpression, StringLiteral};
use oxc_ast_visit::{Visit, walk};
use oxc_syntax::scope::ScopeFlags;

use crate::rules::font::SCREEN;
use crate::{Cause, Kept, Outcome};

/// What of the project a file may name: the words in it that could be a
/// file beside it, the `.qml` addresses its scripts hold, the directories it
/// imports. A name that is no file of the project ties nothing.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct References {
    /// Type names, as `Button` names `Button.qml` beside the file.
    pub types: Vec<String>,
    /// `.qml` addresses, as a `Loader`'s `source` or `Qt.createComponent`
    /// has them, relative to the file.
    pub files: Vec<String>,
    /// Directories imported by path, relative to the file.
    pub dirs: Vec<String>,
    /// Modules imported by name (`MyControls`, `My.Controls`): a module of
    /// the project is a directory whose path ends in the name's parts.
    pub modules: Vec<String>,
    /// The type names lowering would bring in (`App` of `Qt.platform`),
    /// which a file beside it of that name takes: the file is lowered again
    /// when one comes or goes. They tie it to no group.
    pub introduced: Vec<String>,
    /// The type the root object is written as (`Rectangle`).
    pub root: Option<String>,
    /// The properties the root object declares.
    pub declares: Vec<String>,
    /// Per object, its type and the first name of each binding on it
    /// (`Dial`, `color`): what a file binds on the types it uses. A type
    /// written qualified by a file is there as written (`Kit.Dial`, an
    /// inline component of `Kit.qml`); one qualified by a namespace the file
    /// imports, by its last name (`Rectangle` of `QQ.Rectangle`).
    pub bound: Vec<(String, String)>,
    /// The inline components the file declares, which another file names
    /// qualified by this one's name (`Kit.Dial`).
    pub components: Vec<Component>,
    /// What the file does with the files it uses that the pass cannot
    /// read, found whatever else keeps it: the lowering stops at the first
    /// reason it finds, so a file kept for an import never shows this one.
    pub hides: Option<Hidden>,
    /// Every reason the pass keeps the file, where it keeps it, in the
    /// order they stand: a later one may bear on the files it uses (a
    /// `Loader` whose `source` is made as it runs, a file whose size in a
    /// layout is not known) where the first, which the outcome gives, does
    /// not. Empty for a file the pass lowers or leaves as it is.
    pub reasons: Vec<Kept>,
    /// The arrangements of other files that lay out what the file writes,
    /// where Ljós's would lay it out otherwise as it stands: the lowering
    /// writes the difference out, and a file that is not lowered has none
    /// of it.
    pub fills: Vec<Fills>,
}

/// An arrangement of another file that lays out children a file writes
/// (`Field { Text {} }`, whose default property is an alias to a
/// `RowLayout`'s children).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fills {
    /// The types that lead to it, each as the file of the one before names
    /// it: the last is of the file it is in.
    pub through: Vec<String>,
    /// What Qt calls it (`RowLayout`), and what it is lowered to (`Row`).
    pub qt: &'static str,
    pub ljos: &'static str,
}

/// What a file does with the files it uses that the pass cannot read: a
/// kept file that does it keeps every file it uses ([`group`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hidden {
    /// It names `createQmlObject`: the QML text it makes objects from may
    /// name the files it uses and bind Qt's names on them.
    Text,
    /// It reads, sets or hears a `Loader`'s `source`, which names a file
    /// by its `.qml` address when it runs.
    LoaderSource,
    /// `ljos migrate` was not named it: it is read, not written, so what
    /// it names the files it uses by stays as it is.
    NotNamed,
}

impl Hidden {
    /// Why a file that does this keeps the files it uses.
    fn cause(self) -> Cause {
        match self {
            Hidden::Text => Cause::TextObjects,
            Hidden::LoaderSource => Cause::Loader(crate::cause::Loader::SourceRead),
            Hidden::NotNamed => Cause::NotNamed,
        }
    }
}

/// An inline component a file declares (`component Dial: Rectangle {}`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Component {
    pub name: String,
    /// The type it is built on, as written.
    pub base: String,
    /// The properties and signals it declares itself.
    pub declares: Vec<String>,
}

impl Component {
    /// Whether `name` (`color`, or its handler `onColorChanged`) is one the
    /// component declares, which its base's lowering renames nothing of.
    fn declares(&self, name: &str) -> bool {
        declared(name, |n| self.declares.iter().any(|d| d == n))
    }
}

/// Whether `name`, or the property or signal its handler is for, is one
/// `has` says is declared.
fn declared(name: &str, has: impl Fn(&str) -> bool) -> bool {
    let handled = is_handler(name).then(|| {
        let rest = &name[2..];
        format!("{}{}", rest[..1].to_ascii_lowercase(), &rest[1..])
    });
    let changed = handled
        .as_deref()
        .and_then(|h| h.strip_suffix("Changed"))
        .map(str::to_owned);
    [Some(name.to_owned()), handled, changed]
        .iter()
        .flatten()
        .any(|n| has(n))
}

/// The namespaces a file imports a module or directory as (`QQ` of
/// `import QtQuick as QQ`): a type qualified by one is that module's, named
/// by its last name, and not an inline component of a file.
type Aliases<'s> = BTreeSet<&'s str>;

/// A type as the file names it: by its last name when a namespace it
/// imports qualifies it (`Rectangle` of `QQ.Rectangle`), else as written
/// (`Kit.Dial`, an inline component of `Kit.qml`).
fn written(parts: &[&str], aliases: &Aliases<'_>) -> Option<String> {
    match parts {
        [] => None,
        [first, .., last] if aliases.contains(first) => Some((*last).to_string()),
        _ => Some(parts.join(".")),
    }
}

/// The name of the file a type written qualified is of (`Kit` of
/// `Kit.Dial`), as a type's is; a namespace the file imports is not one.
fn qualifier<'s>(parts: &[&'s str], aliases: &Aliases<'_>) -> Option<&'s str> {
    match parts {
        [first, _, ..]
            if first.starts_with(|c: char| c.is_ascii_uppercase()) && !aliases.contains(first) =>
        {
            Some(first)
        }
        _ => None,
    }
}

/// The type names `parts` ties the file to: the file it qualifies
/// (`Kit` of `Kit.Dial`), else its last name (`Rectangle` of
/// `QQ.Rectangle`, `Button`). A type qualified by a directory the file
/// imports (`P.Card` of `import "Parts" as P`) is no file beside it: the
/// import ties the file to that directory's files already.
fn type_names<'s>(parts: &[&'s str], aliases: &Aliases<'_>, dirs: &Aliases<'_>) -> Option<&'s str> {
    if let [first, _, ..] = parts
        && dirs.contains(first)
    {
        return None;
    }
    qualifier(parts, aliases).or_else(|| parts.last().copied())
}

/// What `source` names that may be a file of the project. A file that does
/// not parse names nothing: it is kept anyway.
pub fn references(source: &str) -> References {
    let allocator = Allocator::default();
    references_in(&ljos_syntax::parse(&allocator, source))
}

/// [`references`] of a file parsed already.
pub(crate) fn references_in(parsed: &ljos_syntax::Parsed<'_>) -> References {
    let mut found = References::default();
    if parsed.panicked {
        return found;
    }
    let aliases: Aliases<'_> = parsed
        .document
        .imports
        .iter()
        .filter_map(|import| import.alias.as_ref().map(|a| a.name.as_str()))
        .collect();
    let mut dirs = Aliases::new();
    for import in &parsed.document.imports {
        match &import.source {
            LjosImportSource::Path(path) if !is_script(path) => {
                found.dirs.push((*path).to_string());
                if let Some(alias) = &import.alias {
                    dirs.insert(alias.name.as_str());
                }
            }
            LjosImportSource::Module(name) => found.modules.push(name.to_string()),
            LjosImportSource::Path(_) => {}
        }
    }
    let root = &parsed.document.root;
    found.root = root.type_name.parts.last().map(|name| (*name).to_string());
    found.declares = root
        .members
        .iter()
        .filter_map(|member| match member {
            LjosMember::Property(property) => Some(property.name.name.to_string()),
            _ => None,
        })
        .collect();
    let mut named = BTreeMap::new();
    ids(root, &mut named, &aliases);
    let mut inline = BTreeMap::new();
    inline_components(root, &mut inline, &aliases);
    found.components = inline
        .iter()
        .map(|(name, component)| Component {
            name: (*name).to_string(),
            base: component.base.clone(),
            declares: component
                .declares
                .iter()
                .map(|d| (*d).to_string())
                .collect(),
        })
        .collect();
    Walk {
        found: &mut found,
        ids: &named,
        inline: &inline,
        aliases: &aliases,
        dirs: &dirs,
    }
    .object(root, None);
    found.types.sort();
    found.types.dedup();
    found.files.sort();
    found.files.dedup();
    found.introduced.sort();
    found.introduced.dedup();
    found.bound.sort();
    found.bound.dedup();
    found
}

/// Each `id` of a component of the file (the file's own, or an inline
/// one's) and its object's type as written. An inline component is a scope
/// of its own: its ids are not the file's, nor the file's its.
fn ids<'s>(object: &LjosObject<'s>, named: &mut BTreeMap<&'s str, String>, aliases: &Aliases<'_>) {
    let ty = written(&object.type_name.parts, aliases);
    for member in &object.members {
        match member {
            LjosMember::Binding(binding) if binding.name.as_simple() == Some("id") => {
                if let (Some(ty), LjosBindingValue::Expression(Expression::Identifier(id))) =
                    (&ty, &binding.value)
                {
                    named.insert(id.name.as_str(), ty.clone());
                }
            }
            LjosMember::Binding(binding) => each_object(&binding.value, |o| ids(o, named, aliases)),
            LjosMember::Property(property) => {
                if let Some(v) = &property.value {
                    each_object(v, |o| ids(o, named, aliases));
                }
            }
            LjosMember::Object(child) => ids(child, named, aliases),
            LjosMember::InlineComponent(_)
            | LjosMember::Function(_)
            | LjosMember::Signal(_)
            | LjosMember::Enum(_) => {}
        }
    }
}

/// An inline component of the file: the type it is built on, as written,
/// and the properties and signals it declares itself.
struct Inline<'s> {
    base: String,
    declares: BTreeSet<&'s str>,
}

impl Inline<'_> {
    /// Whether `name` (`color`, or its handler `onColorChanged`) is one the
    /// component declares, which its base's lowering renames nothing of.
    fn declares(&self, name: &str) -> bool {
        declared(name, |n| self.declares.contains(n))
    }
}

/// Each inline component of the file, wherever it is declared: one is
/// named in the whole file, in the other inline components too.
fn inline_components<'s>(
    object: &LjosObject<'s>,
    found: &mut BTreeMap<&'s str, Inline<'s>>,
    aliases: &Aliases<'_>,
) {
    for member in &object.members {
        match member {
            LjosMember::InlineComponent(component) => {
                let root = &component.object;
                if let Some(base) = written(&root.type_name.parts, aliases) {
                    let declares = root
                        .members
                        .iter()
                        .filter_map(|member| match member {
                            // `required color` declares nothing: it asks for
                            // the base's `color`.
                            LjosMember::Property(property) if property.type_name.is_some() => {
                                Some(property.name.name.as_str())
                            }
                            LjosMember::Signal(signal) => Some(signal.name.name.as_str()),
                            _ => None,
                        })
                        .collect();
                    found.insert(component.name.name.as_str(), Inline { base, declares });
                }
                inline_components(root, found, aliases);
            }
            LjosMember::Object(child) => inline_components(child, found, aliases),
            LjosMember::Binding(binding) => {
                each_object(&binding.value, |o| inline_components(o, found, aliases))
            }
            LjosMember::Property(property) => {
                if let Some(v) = &property.value {
                    each_object(v, |o| inline_components(o, found, aliases));
                }
            }
            LjosMember::Function(_) | LjosMember::Signal(_) | LjosMember::Enum(_) => {}
        }
    }
}

fn each_object<'s>(value: &LjosBindingValue<'s>, mut f: impl FnMut(&LjosObject<'s>)) {
    match value {
        LjosBindingValue::Object(o) => f(o),
        LjosBindingValue::Objects(objects) => objects.iter().for_each(f),
        LjosBindingValue::Expression(_) | LjosBindingValue::Statement(_) => {}
    }
}

/// The walk of a file that finds its [`References`], knowing its ids.
struct Walk<'f, 's> {
    found: &'f mut References,
    ids: &'f BTreeMap<&'s str, String>,
    inline: &'f BTreeMap<&'s str, Inline<'s>>,
    aliases: &'f Aliases<'s>,
    /// The namespaces of the directories the file imports (`P` of
    /// `import "Parts" as P`).
    dirs: &'f Aliases<'s>,
}

impl<'f, 's> Walk<'f, 's> {
    /// `name` bound on an object of type `ty`. An inline component has its
    /// base's properties, so what it does not declare itself is bound on the
    /// base (`LocalDial { color: "red" }` binds `color` on the `Dial` that
    /// `component LocalDial: Dial {}` is built on).
    fn bind(&mut self, ty: &str, name: &str) {
        let mut ty = ty;
        // Bounded by the components' count: one cannot be built on itself,
        // but a file that tries is not followed for ever.
        for _ in 0..=self.inline.len() {
            let Some(component) = self.inline.get(ty) else {
                break;
            };
            if component.declares(name) {
                return;
            }
            ty = &component.base;
        }
        self.found.bound.push((ty.to_string(), name.to_string()));
    }

    /// The type of the object of the id `id`.
    fn of(&self, id: &str) -> Option<&'f str> {
        let ids: &'f BTreeMap<&'s str, String> = self.ids;
        ids.get(id).map(String::as_str)
    }

    fn hides(&mut self, hidden: Hidden) {
        self.found.hides.get_or_insert(hidden);
    }

    /// `name` set or heard on an object of type `ty` from outside it: on a
    /// `Loader`, its `source` is set or heard where the pass cannot see.
    fn aimed(&mut self, ty: &str, name: &str) {
        if ty == "Loader" && matches!(name, "source" | "onSourceChanged") {
            self.hides(Hidden::LoaderSource);
        }
        self.bind(ty, name);
    }

    fn strings(&mut self) -> Strings<'_, 's> {
        Strings {
            found: &mut *self.found,
            ids: self.ids,
        }
    }

    /// The types of the objects `value` names by their ids: one
    /// (`target: dial`) or a list of them (`targets: [dial, knob]`).
    fn targets(&self, value: &LjosBindingValue<'_>) -> Vec<&'f str> {
        if let LjosBindingValue::Expression(Expression::ArrayExpression(list)) = value {
            return list
                .elements
                .iter()
                .filter_map(|element| element.as_expression())
                .filter_map(|e| self.of_expression(e))
                .collect();
        }
        self.target(value).into_iter().collect()
    }

    /// What names a member of an object of the file by a string, as the
    /// object looks it up by its own name when it runs: a `Synchronizer`'s
    /// `sourceProperty` of its `sourceObject` and `targetProperty` of its
    /// `targetObject`, and an animation's `property` or `properties`
    /// (`"x,color"`) of its `target` and `targets`. That name is bound on
    /// the object's type, as a `Binding`'s `property` is
    /// ([`Self::sets_on_target`]).
    fn names_by_string(&mut self, object: &LjosObject<'_>) {
        let binding = |name: &str| {
            object.members.iter().find_map(|member| match member {
                LjosMember::Binding(binding) if binding.name.as_simple() == Some(name) => {
                    Some(&binding.value)
                }
                _ => None,
            })
        };
        let string = |name: &str| match binding(name) {
            Some(LjosBindingValue::Expression(Expression::StringLiteral(s))) => {
                Some(s.value.as_str())
            }
            _ => None,
        };
        let mut found: Vec<(&'f str, String)> = Vec::new();
        for (property, of) in [
            ("sourceProperty", "sourceObject"),
            ("targetProperty", "targetObject"),
        ] {
            if let (Some(name), Some(ty)) =
                (string(property), binding(of).and_then(|v| self.target(v)))
            {
                found.push((ty, name.to_string()));
            }
        }
        // A `Binding`'s `property` is read with its `target` already.
        if object.type_name.parts.last() != Some(&"Binding") {
            let moved: Vec<&'f str> = ["target", "targets"]
                .into_iter()
                .filter_map(binding)
                .flat_map(|v| self.targets(v))
                .collect();
            let names: Vec<&str> = ["property", "properties"]
                .into_iter()
                .filter_map(string)
                .flat_map(|names| names.split(','))
                .map(str::trim)
                .filter(|name| !name.is_empty())
                .collect();
            for ty in moved {
                for name in &names {
                    found.push((ty, (*name).to_string()));
                }
            }
        }
        for (ty, name) in found {
            self.bind(ty, name.split('.').next().unwrap_or(&name));
        }
    }

    /// The type of the object an expression names by its id, in
    /// parentheses or not.
    fn of_expression(&self, expression: &Expression<'_>) -> Option<&'f str> {
        let mut expression = expression;
        while let Expression::ParenthesizedExpression(inner) = expression {
            expression = &inner.expression;
        }
        match expression {
            Expression::Identifier(id) => self.of(&id.name),
            _ => None,
        }
    }

    /// The type of the object `target` names by its id.
    fn target(&self, value: &LjosBindingValue<'_>) -> Option<&'f str> {
        let LjosBindingValue::Expression(expression) = value else {
            return None;
        };
        // `target: (dial)` is the parser's parenthesized expression.
        self.of_expression(expression)
    }

    /// What `object` names, in the object of type `parent` when it is one's
    /// child.
    fn object(&mut self, object: &LjosObject<'_>, parent: Option<&str>) {
        let parts = &object.type_name.parts;
        let written = written(parts, self.aliases);
        let ty = written.as_deref();
        if let Some(name) = type_names(parts, self.aliases, self.dirs) {
            self.found.types.push(name.to_string());
        }
        if ty == Some("Loader") && hears_its_source(object) {
            self.hides(Hidden::LoaderSource);
        }
        self.sets_on_target(object, parent);
        self.names_by_string(object);
        for member in &object.members {
            match member {
                LjosMember::Object(child) => {
                    // `Behavior on color { }` and `font { bold: true }` bind
                    // that name on the object as a binding does.
                    let grouped = child
                        .type_name
                        .parts
                        .first()
                        .filter(|name| name.starts_with(|c: char| c.is_ascii_lowercase()));
                    let on = child.on.as_ref().and_then(|on| on.parts.first());
                    if let (Some(ty), Some(name)) = (ty, on.or(grouped)) {
                        self.bind(ty, name);
                    }
                    self.object(child, ty);
                }
                LjosMember::Binding(binding) => {
                    if let (Some(ty), Some(name)) = (ty, binding.name.parts.first()) {
                        self.bind(ty, name);
                    }
                    // `font.pointSize` is lowered to `Screen.points(…)`.
                    if binding.name.parts.last() == Some(&"pointSize") {
                        self.found.introduced.push(SCREEN.to_string());
                    }
                    self.value(&binding.value, ty);
                }
                LjosMember::Property(property) => {
                    if let Some(type_name) = &property.type_name {
                        // `property Button b`, `property list<Button> bs`,
                        // `property Kit.Dial d`.
                        let written = type_name.name.to_string();
                        let parts: Vec<&str> = written.split('.').collect();
                        if let Some(name) = type_names(&parts, self.aliases, self.dirs) {
                            self.found.types.push(name.to_string());
                        }
                    }
                    if let Some(v) = &property.value {
                        self.value(v, ty);
                    }
                }
                LjosMember::Function(function) => {
                    self.strings()
                        .visit_function(function, ScopeFlags::Function);
                }
                LjosMember::InlineComponent(component) => {
                    let mut named = BTreeMap::new();
                    ids(&component.object, &mut named, self.aliases);
                    Walk {
                        found: &mut *self.found,
                        ids: &named,
                        inline: self.inline,
                        aliases: self.aliases,
                        dirs: self.dirs,
                    }
                    .object(&component.object, None);
                }
                LjosMember::Signal(_) | LjosMember::Enum(_) => {}
            }
        }
    }

    /// What a `PropertyChanges` or a `Binding` sets on the object its
    /// `target` names, on the object an id of a binding's name does
    /// (`dial.color: "red"`) or on the one an id of a group names
    /// (`dial { color: "red" }`), and the handlers a `Connections` has for
    /// its `target`, else for its `parent`: bound on that object's type as
    /// a binding on it is.
    fn sets_on_target(&mut self, object: &LjosObject<'_>, parent: Option<&str>) {
        let kind = object.type_name.parts.last().copied();
        if !matches!(kind, Some("PropertyChanges" | "Binding" | "Connections")) {
            return;
        }
        let bindings = || {
            object.members.iter().filter_map(|member| match member {
                LjosMember::Binding(binding) => Some(binding),
                _ => None,
            })
        };
        let named = bindings().find(|b| b.name.as_simple() == Some("target"));
        let target = named.and_then(|b| self.target(&b.value));
        if kind == Some("Connections") {
            let Some(ty) = (if named.is_some() { target } else { parent }) else {
                return;
            };
            for member in &object.members {
                let name = match member {
                    LjosMember::Function(function) => {
                        function.id.as_ref().map(|id| id.name.as_str())
                    }
                    LjosMember::Binding(binding) => binding.name.as_simple(),
                    _ => None,
                };
                if let Some(name) = name.filter(|name| is_handler(name)) {
                    self.aimed(ty, name);
                }
            }
            return;
        }
        if kind == Some("Binding") {
            let property = bindings()
                .find(|b| b.name.as_simple() == Some("property"))
                .and_then(|b| match &b.value {
                    LjosBindingValue::Expression(Expression::StringLiteral(s)) => {
                        Some(s.value.as_str())
                    }
                    _ => None,
                });
            if let (Some(ty), Some(name)) = (target, property) {
                self.aimed(ty, name.split('.').next().unwrap_or(name));
            }
        }
        for binding in bindings() {
            match binding.name.parts.as_slice() {
                [name]
                    if kind == Some("PropertyChanges")
                        && !matches!(*name, "target" | "explicit" | "restoreEntryValues") =>
                {
                    if let Some(ty) = target {
                        self.aimed(ty, name);
                    }
                }
                [id, name, ..] => {
                    if let Some(ty) = self.of(id) {
                        self.aimed(ty, name);
                    }
                }
                _ => {}
            }
        }
        for member in &object.members {
            if let LjosMember::Object(group) = member
                && let [id] = group.type_name.parts.as_slice()
                && let Some(ty) = self.of(id)
            {
                for inner in &group.members {
                    if let LjosMember::Binding(binding) = inner
                        && let Some(name) = binding.name.parts.first()
                    {
                        self.aimed(ty, name);
                    }
                }
            }
        }
    }

    /// What a value names. An object it holds is a child of the object of
    /// type `parent` (its QObject parent, which a `Connections` with no
    /// `target` connects to), as one declared among its members is.
    fn value(&mut self, value: &LjosBindingValue<'_>, parent: Option<&str>) {
        match value {
            LjosBindingValue::Expression(expression) => {
                self.strings().visit_expression(expression);
            }
            LjosBindingValue::Statement(statement) => self.strings().visit_statement(statement),
            LjosBindingValue::Object(o) => self.object(o, parent),
            LjosBindingValue::Objects(objects) => {
                objects.iter().for_each(|o| self.object(o, parent))
            }
        }
    }
}

/// The members a script reads, sets or hears a `Loader`'s `source` by.
const LOADER_SOURCE: [&str; 3] = ["source", "setSource", "sourceChanged"];

/// Whether a `Loader` hears its `source` change, or its own scripts name
/// its `source` unqualified (`setSource(…)`). A name one binds itself (a
/// parameter, a local) is read as the `Loader`'s too: keeping more than
/// need be keeps the files in Qt's QML, which is never wrong.
fn hears_its_source(object: &LjosObject<'_>) -> bool {
    struct Names(bool);
    impl<'a> Visit<'a> for Names {
        fn visit_identifier_reference(&mut self, it: &oxc_ast::ast::IdentifierReference<'a>) {
            self.0 |= LOADER_SOURCE.contains(&it.name.as_str());
        }
    }
    let mut names = Names(false);
    for member in &object.members {
        match member {
            LjosMember::Binding(binding) => {
                if binding.name.as_simple() == Some("onSourceChanged") {
                    return true;
                }
                match &binding.value {
                    LjosBindingValue::Expression(e) => names.visit_expression(e),
                    LjosBindingValue::Statement(s) => names.visit_statement(s),
                    LjosBindingValue::Object(_) | LjosBindingValue::Objects(_) => {}
                }
            }
            LjosMember::Function(function) => {
                if function.id.as_ref().map(|id| id.name.as_str()) == Some("onSourceChanged") {
                    return true;
                }
                names.visit_function(function, ScopeFlags::Function);
            }
            LjosMember::Property(property) => {
                if let Some(LjosBindingValue::Expression(e)) = &property.value {
                    names.visit_expression(e);
                }
            }
            _ => {}
        }
    }
    names.0
}

/// Whether `name` is a signal handler's (`onColorChanged`).
fn is_handler(name: &str) -> bool {
    name.strip_prefix("on")
        .is_some_and(|rest| rest.starts_with(|c: char| c.is_ascii_uppercase()))
}

/// The `.qml` addresses and the type names a script holds, and what it
/// does with the files it uses that the pass cannot read.
struct Strings<'f, 's> {
    found: &'f mut References,
    /// The file's ids, and their objects' types.
    ids: &'f BTreeMap<&'s str, String>,
}

impl Strings<'_, '_> {
    fn hides(&mut self, hidden: Hidden) {
        self.found.hides.get_or_insert(hidden);
    }
}

impl<'a> Visit<'a> for Strings<'_, '_> {
    fn visit_string_literal(&mut self, it: &StringLiteral<'a>) {
        if it.value.ends_with(".qml") {
            self.found.files.push(it.value.to_string());
        }
        // `q["createQmlObject"](…)`.
        if it.value == "createQmlObject" {
            self.hides(Hidden::Text);
        }
    }

    fn visit_expression(&mut self, it: &Expression<'a>) {
        // `Button.Pressed`, an enum of a file of the project.
        if let Expression::Identifier(id) = it
            && id.name.starts_with(|c: char| c.is_ascii_uppercase())
        {
            self.found.types.push(id.name.to_string());
        }
        walk::walk_expression(self, it);
    }

    fn visit_static_member_expression(&mut self, it: &StaticMemberExpression<'a>) {
        if let Expression::Identifier(qt) = &it.object
            && qt.name == "Qt"
            && let Some(name) = crate::qt_members::introduced(&it.property.name)
        {
            self.found.introduced.push(name.to_string());
        }
        // Off `Qt` too: lowered, `Qt.createQmlObject` is Ljós's, but a file
        // kept is not lowered, and its text binds Qt's names.
        if it.property.name == "createQmlObject" {
            self.hides(Hidden::Text);
        }
        // `loader.source = …`, `loader.setSource(…)`.
        if let Expression::Identifier(id) = &it.object
            && LOADER_SOURCE.contains(&it.property.name.as_str())
            && self.ids.get(id.name.as_str()).map(String::as_str) == Some("Loader")
        {
            self.hides(Hidden::LoaderSource);
        }
        walk::walk_static_member_expression(self, it);
    }
}

/// A file of a project, as [`group`] is given it: what the pass made of it
/// alone, and what it names.
#[derive(Clone, Debug)]
pub struct Alone {
    pub outcome: Outcome,
    pub references: References,
    /// The files of the project its imports bring, keyed as [`group`]'s
    /// files are, as the project's loader finds them: a module's files may
    /// be anywhere a build or a `qmldir` says.
    pub uses: Vec<String>,
    /// Whether a `qmldir` describes the file's directory: a module of its
    /// own, not one of a module whose directory is above it.
    pub described: bool,
    /// Whether it is a `.ljos` file: a reason that names it says so.
    pub ljos: bool,
}

/// What each file of a project is lowered to, keyed as `files` is by the
/// file's path without `.qml` (`qml/Button`): a file the pass lowered stays
/// lowered unless a file left as it is, or kept, binds on it a name its
/// lowering renames, or a kept file whose dealings with the files it uses
/// the pass cannot read ([`hides_its_uses`]) uses it, or uses a file that
/// one uses, or one that stays Qt's QML gives an arrangement of its children
/// written for Qt's ([`Fills`]). Then it is kept, saying which file keeps it.
pub fn group(files: &BTreeMap<String, Alone>) -> BTreeMap<String, Outcome> {
    let uses = uses(files);
    let keys: Vec<&String> = files.keys().collect();
    // Per file, the kept file that keeps it, found from each kept file
    // that hides what it does with the files it uses, along what it uses:
    // the first to reach it. A file left as it is goes on in Qt's names
    // too, so what it uses is reached through it, and only a lowered file
    // changes. This comes first, so the reason a file gives is the kept
    // file that hides its uses rather than a name one binds on it.
    let mut kept_by: Vec<Option<(usize, Kept)>> = vec![None; keys.len()];
    let mut reached = vec![false; keys.len()];
    let mut next: Vec<(usize, usize, &Kept)> = Vec::new();
    let mut alone: Vec<Outcome> = files.values().map(|file| file.outcome.clone()).collect();
    let first = alone.clone();
    // A file kept for a reason of its own that also hides its uses keeps
    // them for what it hides, which the reason it gives does not say: a
    // later reason of the pass's, or what the file does that no reason
    // reads.
    let hiding: Vec<Option<Kept>> = first
        .iter()
        .zip(files.values())
        .map(|(outcome, file)| match outcome {
            Outcome::Kept(kept) if hides_its_uses(&kept.cause) => Some(kept.clone()),
            Outcome::Kept(kept) => file
                .references
                .reasons
                .iter()
                .find(|reason| hides_its_uses(&reason.cause))
                .cloned()
                .or_else(|| {
                    file.references.hides.map(|hidden| Kept {
                        cause: hidden.cause(),
                        at: kept.at,
                    })
                }),
            Outcome::Lowered(_) | Outcome::Unchanged => None,
        })
        .collect();
    for (at, kept) in hiding.iter().enumerate() {
        if let Some(kept) = kept {
            reached[at] = true;
            next.push((at, at, kept));
        }
    }
    while !next.is_empty() {
        let mut after = Vec::new();
        for (from, at, kept) in next {
            for &used in &uses[at] {
                if reached[used] {
                    continue;
                }
                match first[used] {
                    Outcome::Lowered(_) => kept_by[used] = Some((from, kept.clone())),
                    Outcome::Unchanged | Outcome::Kept(_) => {}
                }
                reached[used] = true;
                after.push((from, used, kept));
            }
        }
        next = after;
    }
    // A kept file's reason that names a file it uses for what Qt's layout
    // reads of it (its size, the items its `Repeater` root makes) keeps
    // that file: lowered, it would be laid out as Ljós's, which the reason
    // says the pass cannot tell is Qt's.
    for (by, (outcome, file)) in first.iter().zip(files.values()).enumerate() {
        let Outcome::Kept(kept) = outcome else {
            continue;
        };
        for reason in std::iter::once(kept).chain(&file.references.reasons) {
            let Some(name) = laid_out(&reason.cause) else {
                continue;
            };
            for used in files_named(&keys, &uses, by, name) {
                if matches!(first[used], Outcome::Lowered(_)) && kept_by[used].is_none() {
                    kept_by[used] = Some((by, reason.clone()));
                }
            }
        }
    }
    for (at, kept) in kept_by.into_iter().enumerate() {
        if let Some((by, why)) = kept {
            alone[at] = Outcome::Kept(Kept {
                cause: Cause::Group {
                    with: shown(keys[at], keys[by], &files[keys[by]]),
                    cause: Box::new(why.cause),
                },
                at: 0,
            });
        }
    }
    // A file left as it is, or kept, that uses one in Qt's QML binds Qt's
    // names on it: lowered, the file would rename what that one binds. A
    // file kept so is Qt's QML too, and may bind Qt's names on the files it
    // uses, so this goes on until no file is kept anew. Each round keeps a
    // file more, so there are at most as many rounds as files.
    loop {
        let found: Vec<(usize, Cause)> = (0..keys.len())
            .filter(|&at| matches!(alone[at], Outcome::Lowered(_)))
            .filter_map(|at| {
                let cause = bound_as_qt(files, &alone, &keys, &uses, at)
                    .or_else(|| filled_as_qt(files, &alone, &keys, &uses, at))?;
                Some((at, cause))
            })
            .collect();
        if found.is_empty() {
            break;
        }
        for (at, cause) in found {
            alone[at] = Outcome::Kept(Kept { cause, at: 0 });
        }
    }
    files.keys().cloned().zip(alone).collect()
}

/// Why the file at `at`, which the pass lowered, is kept for a file written
/// as it is in Qt's QML that gives one of its arrangements children: they
/// are written for Qt's, which centres one across a row, say, where Ljós's
/// does only what it is told.
fn filled_as_qt(
    files: &BTreeMap<String, Alone>,
    alone: &[Outcome],
    keys: &[&String],
    uses: &[BTreeSet<usize>],
    at: usize,
) -> Option<Cause> {
    files.iter().enumerate().find_map(|(by, (key, file))| {
        if by == at || !as_qt(&alone[by]) {
            return None;
        }
        let fills = file.references.fills.iter().find(|fills| {
            let mut found = BTreeSet::from([by]);
            for name in &fills.through {
                // `Kit.Dial` is an inline component of `Kit.qml`.
                let name = name.split('.').next().unwrap_or(name);
                let next: BTreeSet<usize> = found
                    .iter()
                    .flat_map(|&from| files_named(keys, uses, from, name))
                    .collect();
                // An inline component is of the file that names it.
                if !next.is_empty() {
                    found = next;
                }
            }
            found.contains(&at)
        })?;
        Some(
            crate::cause::Layout::GivenQt {
                by: shown(keys[at], key, file),
                qt: fills.qt,
                ljos: fills.ljos,
            }
            .into(),
        )
    })
}

/// Whether a file kept for `cause` does with the files it uses what the
/// pass cannot read: it makes objects from QML text, which may name them
/// and bind Qt's names on them, or it reads, sets or makes as it runs a
/// `Loader`'s `source`, which names a file by its `.qml` address at run
/// time (`page + ".qml"` may be any file beside it); or it is one
/// `ljos migrate` was not named, which it reads but does not migrate. Such
/// a file keeps every file it uses. Any other kept file binds on the files
/// it uses only what [`bound_as_qt`] reads.
fn hides_its_uses(cause: &Cause) -> bool {
    use crate::cause::Loader;
    matches!(
        cause,
        Cause::ComponentText
            | Cause::TextObjects
            | Cause::Loader(Loader::SourceRead | Loader::SourceMade)
            | Cause::NotNamed
    )
}

/// The file of the project a reason says Qt's layout reads what the pass
/// cannot of: its size, or the items its `Repeater` root makes.
pub(crate) fn laid_out(cause: &Cause) -> Option<&str> {
    use crate::cause::Layout;
    let Cause::Layout(layout) = cause else {
        return None;
    };
    let mut layout = layout;
    while let Layout::Content { cause, .. } = layout {
        layout = cause;
    }
    match layout {
        Layout::FileSize { name, .. } | Layout::FileRepeater { name, .. } => Some(name),
        _ => None,
    }
}

/// Whether the pass writes the file of `outcome` as it is in Qt's QML: it
/// leaves it as it is, or keeps it.
fn as_qt(outcome: &Outcome) -> bool {
    matches!(outcome, Outcome::Unchanged | Outcome::Kept(_))
}

/// Why the file at `at`, which the pass lowered, is kept for a file
/// written as it is in Qt's QML that uses it (one the pass leaves as it is,
/// as one in Ljós's API or one that imports no Qt module the pass lowers,
/// or one it keeps): that one binds on it a name its lowering renames
/// (`color` on a `Dial` whose root is a `Rectangle`, which Ljós's calls
/// `fill`), in a binding, a `Behavior on color`, a grouped property, or a
/// `PropertyChanges` or `Binding` whose `target` is the `Dial`'s id; also on
/// a file written as it is that is built on it, through such files. What a
/// script of that file sets is not read, nor a target that is no id of the
/// file: `ljos check` says it once the file is lowered. `alone` is each
/// file's outcome so far.
fn bound_as_qt(
    files: &BTreeMap<String, Alone>,
    alone: &[Outcome],
    keys: &[&String],
    uses: &[BTreeSet<usize>],
    at: usize,
) -> Option<Cause> {
    let wrappers = wrappers(files, alone, keys, uses, at);
    files.values().enumerate().find_map(|(by, user)| {
        if !as_qt(&alone[by]) {
            return None;
        }
        // What `by` binds on the file, or on a file written as it is that
        // is built on it (`Bridge.qml`, `Swatch {}`), which has its names.
        let (qt, (name, now)) = wrappers.iter().find_map(|(wrapper, between)| {
            if !uses[by].contains(wrapper) {
                return None;
            }
            let ty = file_name(keys[*wrapper]);
            user.references.bound.iter().find_map(|(on, name)| {
                let depth = keys.len();
                let declares = |w: &usize| {
                    let declares = &files[keys[*w]].references.declares;
                    declared(name, |n| declares.iter().any(|d| d == n))
                };
                if between.iter().any(declares) {
                    return None;
                }
                let found = if on == ty {
                    renamed(files, alone, keys, uses, at, name, depth)
                } else if *wrapper == at {
                    let component = on.strip_prefix(ty)?.strip_prefix('.')?;
                    component_renamed(files, alone, keys, uses, at, component, name, depth)
                } else {
                    None
                };
                found.map(|(qt, now)| (qt, (name, now)))
            })
        })?;
        Some(Cause::BoundAsQt {
            by: shown(keys[at], keys[by], user),
            name: name.clone(),
            ty: crate::rules::new_name(qt).unwrap_or(qt).to_owned(),
            now,
        })
    })
}

/// How a reason about the file `key` names the file `other`, `file`:
/// from `key`'s directory, with the file's own extension (`Main.ljos`).
fn shown(key: &str, other: &str, file: &Alone) -> String {
    let extension = if file.ljos { "ljos" } else { "qml" };
    format!("{}.{extension}", from_dir_of(key, other))
}

/// A file's name, which is its type's (`Dial` of `app/Dial`).
fn file_name(key: &str) -> &str {
    key.rsplit('/').next().unwrap_or(key)
}

/// The files of `uses[at]` the type `root` may be: each beside it of that
/// name, as the imports that pick one are not followed.
fn files_named<'u>(
    keys: &'u [&String],
    uses: &'u [BTreeSet<usize>],
    at: usize,
    root: &'u str,
) -> impl Iterator<Item = usize> + 'u {
    uses[at]
        .iter()
        .copied()
        .filter(move |&other| file_name(keys[other]) == root)
}

/// The file at `at`, and each file left as it is built on it through
/// files left as it is (`Bridge.qml`, `Swatch {}`, of `Swatch.qml`): a file
/// that uses one binds on it the names of `at`. With each, the files left
/// as they are between them, any of which may declare a name itself.
fn wrappers(
    files: &BTreeMap<String, Alone>,
    alone: &[Outcome],
    keys: &[&String],
    uses: &[BTreeSet<usize>],
    at: usize,
) -> Vec<(usize, Vec<usize>)> {
    let mut found: Vec<(usize, Vec<usize>)> = vec![(at, Vec::new())];
    let mut seen = BTreeSet::from([at]);
    let mut next = 0;
    while next < found.len() {
        let (on, between) = found[next].clone();
        next += 1;
        for (wrapper, file) in files.values().enumerate() {
            if seen.contains(&wrapper) || !as_qt(&alone[wrapper]) {
                continue;
            }
            let Some(root) = file.references.root.as_deref() else {
                continue;
            };
            if files_named(keys, uses, wrapper, root).any(|f| f == on) {
                seen.insert(wrapper);
                let mut between = between.clone();
                between.push(wrapper);
                found.push((wrapper, between));
            }
        }
    }
    found
}

/// [`renamed`] for the inline component `component` of the file at `at`
/// (`Dial` of `Kit.Dial`): through the components of the file it is built
/// on, to the type of the project or Qt's they end on.
#[allow(clippy::too_many_arguments)]
fn component_renamed<'f>(
    files: &'f BTreeMap<String, Alone>,
    alone: &[Outcome],
    keys: &[&String],
    uses: &[BTreeSet<usize>],
    at: usize,
    component: &str,
    name: &str,
    depth: usize,
) -> Option<(&'f str, String)> {
    let components = &files[keys[at]].references.components;
    let of = |ty: &str| components.iter().find(|c| c.name == ty);
    let mut on = of(component)?;
    // Bounded by the components' count, as the walk is.
    for _ in 0..=components.len() {
        if on.declares(name) {
            return None;
        }
        match of(&on.base) {
            Some(base) => on = base,
            None => return renamed_on(files, alone, keys, uses, at, &on.base, name, depth),
        }
    }
    None
}

/// The Qt type the root of the file at `at` is built on, and what Ljós's
/// calls `name` on it, when the file lowered renames `name`: through the
/// files of the project its root is written as, while they are lowered
/// too. A handler (`onColorChanged`) follows its property.
fn renamed<'f>(
    files: &'f BTreeMap<String, Alone>,
    alone: &[Outcome],
    keys: &[&String],
    uses: &[BTreeSet<usize>],
    at: usize,
    name: &str,
    depth: usize,
) -> Option<(&'f str, String)> {
    let file = &files[keys[at]];
    if depth == 0 || file.references.declares.iter().any(|d| d == name) {
        return None;
    }
    let root = file.references.root.as_deref()?;
    renamed_on(files, alone, keys, uses, at, root, name, depth)
}

/// What [`renamed`] finds for `name` on the type `root`, as the file at
/// `at` names it: a file of the project beside it while it is lowered too,
/// else Qt's.
#[allow(clippy::too_many_arguments)]
fn renamed_on<'f>(
    files: &'f BTreeMap<String, Alone>,
    alone: &[Outcome],
    keys: &[&String],
    uses: &[BTreeSet<usize>],
    at: usize,
    root: &'f str,
    name: &str,
    depth: usize,
) -> Option<(&'f str, String)> {
    // Where two files beside it may be the root, what either renames
    // counts: keeping the file is safe, lowering it under the wrong one not.
    let mut bases = files_named(keys, uses, at, root).peekable();
    if bases.peek().is_some() {
        return bases.find_map(|base| match alone[base] {
            Outcome::Lowered(_) => renamed(files, alone, keys, uses, base, name, depth - 1),
            _ => None,
        });
    }
    let (_, renames) = crate::rules::member_renames().find(|(ty, _)| *ty == root)?;
    renames.iter().find_map(|(old, new)| {
        if name == *old {
            Some((root, (*new).to_owned()))
        } else {
            (name == handler(old)).then(|| (root, handler(new)))
        }
    })
}

/// `onColorChanged` for `color`.
fn handler(property: &str) -> String {
    let mut chars = property.chars();
    let first = chars.next().map(|c| c.to_ascii_uppercase());
    format!(
        "on{}{}Changed",
        first.map(String::from).unwrap_or_default(),
        chars.as_str()
    )
}

/// Per file of `files`, in their order, the files it uses: by a type of
/// one beside it, a `.qml` address, a module the loader finds, or an
/// imported directory or module of the project.
pub(crate) fn uses(files: &BTreeMap<String, Alone>) -> Vec<BTreeSet<usize>> {
    let keys: Vec<&String> = files.keys().collect();
    let index = |key: &str| keys.binary_search_by(|k| k.as_str().cmp(key)).ok();
    let mut sets = Uses(vec![BTreeSet::new(); keys.len()]);
    for (at, (key, file)) in files.iter().enumerate() {
        let dir = key.rsplit_once('/').map_or("", |(dir, _)| dir);
        let beside = |name: &str| join(dir, name);
        for name in &file.references.types {
            if let Some(other) = index(&beside(name)) {
                sets.join(at, other);
            }
        }
        for address in &file.references.files {
            let path = address.strip_suffix(".qml").unwrap_or(address);
            if let Some(other) = index(&normal(&beside(path))) {
                sets.join(at, other);
            }
        }
        for used in &file.uses {
            if let Some(other) = index(used) {
                sets.join(at, other);
            }
        }
        for imported in &file.references.dirs {
            let prefix = format!("{}/", imported_dir(dir, imported));
            for (other, k) in keys.iter().enumerate() {
                if k.strip_prefix(&prefix)
                    .is_some_and(|rest| !rest.contains('/'))
                {
                    sets.join(at, other);
                }
            }
        }
    }
    // An import path makes a module of a directory whose path ends in the
    // module's name, wherever the path starts: every file below such a
    // directory may be the module's (a qmldir may name files in its
    // subdirectories), and joining one that is not only keeps it with the
    // importer. A subdirectory a qmldir describes is a module of its own
    // (`Ljos/Controls/Material` below `Ljos/Controls`): its files are
    // another module's, which the file uses only by importing that one.
    let dirs: Vec<Vec<&str>> = keys
        .iter()
        .map(|key| {
            let mut parts: Vec<&str> = key.split('/').collect();
            parts.pop();
            parts
        })
        .collect();
    let described: BTreeSet<&[&str]> = files
        .values()
        .zip(&dirs)
        .filter(|(file, _)| file.described)
        .map(|(_, dir)| dir.as_slice())
        .collect();
    for (at, (_, file)) in files.iter().enumerate() {
        for module in &file.references.modules {
            let name: Vec<&str> = module.split('.').collect();
            for (other, dir) in dirs.iter().enumerate() {
                let below = (0..dir.len()).any(|end| {
                    dir[..=end].ends_with(&name)
                        && !(end + 1..dir.len()).any(|deeper| described.contains(&dir[..=deeper]))
                });
                if below {
                    sets.join(at, other);
                }
            }
        }
    }
    sets.0
}

/// `other` as a path from the directory of `key`: `Gauges/Dial` below it,
/// and its name otherwise, as beside it.
fn from_dir_of<'k>(key: &str, other: &'k str) -> &'k str {
    let below = match key.rsplit_once('/') {
        Some((dir, _)) => other
            .strip_prefix(dir)
            .and_then(|rest| rest.strip_prefix('/')),
        None => Some(other),
    };
    below.unwrap_or_else(|| other.rsplit('/').next().unwrap_or(other))
}

/// The key of the directory a file in `dir` imports by `path`.
pub(crate) fn imported_dir(dir: &str, path: &str) -> String {
    normal(&join(dir, path.trim_end_matches('/')))
}

/// Whether a file in `dir` that imports `path` may import the directory
/// `key`. A URL (`file:///…`) is the project's to resolve, against the
/// places it reads, so it may be any directory: lowering a file again
/// costs only time.
pub(crate) fn may_import(dir: &str, path: &str, key: &str) -> bool {
    path.contains(':') || imported_dir(dir, path) == key
}

fn join(dir: &str, name: &str) -> String {
    if dir.is_empty() {
        name.to_string()
    } else {
        format!("{dir}/{name}")
    }
}

/// `a/./b/../c` as `a/c`.
fn normal(path: &str) -> String {
    let mut parts: Vec<&str> = Vec::new();
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            part => parts.push(part),
        }
    }
    let joined = parts.join("/");
    if path.starts_with('/') {
        format!("/{joined}")
    } else {
        joined
    }
}

/// Per file index, the indices of the files it uses.
struct Uses(Vec<BTreeSet<usize>>);

impl Uses {
    /// `a` uses `b`.
    fn join(&mut self, a: usize, b: usize) {
        if a != b {
            self.0[a].insert(b);
        }
    }
}

/// `import "lib.js"`, `import "filter.ts"`: a script, not a directory of
/// types (as `ljos_front::project::is_script`, which this crate does not
/// link, says).
pub(crate) fn is_script(path: &str) -> bool {
    path.ends_with(".js")
        || path.ends_with(".mjs")
        || path.ends_with(".lts")
        || (path.ends_with(".ts") && !path.ends_with(".d.ts"))
}
