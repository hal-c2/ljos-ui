//! What the project's own components are to TypeScript in a file that uses
//! them: an interface of what each declares, its types read in the words of
//! the file it is in, as the checker reads them. So a handler of a
//! component's signal is given the arguments that signal declares, wherever
//! in the chain of components it is declared.
//!
//! Each component is written as two interfaces. `__M1` holds what it
//! declares and extends what its root is. `__C1`, the type of a value, says
//! too that it may have more than is written here. They are two because
//! `Omit`, which leaves out what a component declares again, gives back none
//! of the members of an interface that says so. `__K1` is what the
//! component's name reads as in a script that says it (`Dial.Kind.Flat`).

use std::{
    cell::RefCell,
    collections::{BTreeMap, BTreeSet},
};

use ljos_front::{
    QtType, QtTypeOracle,
    project::{Declaration, FunctionShape, Key, ParamShape, Shape, Written},
    types::{Kind, Types, component_name},
};

use super::dts::{self, Api};
use crate::{Project, script::module};

/// How many components a type is followed through: a chain that comes back
/// to itself is reported where it is written.
const DEPTH: usize = 64;

/// What an object is built on, one after the other.
enum Step<'s> {
    /// A component of the project, with the words of its file.
    File(&'s Key, &'s Shape, &'s Types<'s, QtTypeOracle>),
    /// The native type under them all.
    Native(&'static qt_types::Type),
}

/// The components one file reaches, each written once.
pub(super) struct Components<'p> {
    project: &'p Project<QtTypeOracle>,
    api: &'p Api,
    /// The path the project's modules are under.
    modules: &'p str,
    reached: RefCell<Vec<Key>>,
    /// Those of them a script says the name of, by their number.
    said: RefCell<Vec<usize>>,
}

/// Whether the file at `key` is a script a program reads.
pub(super) fn is_script(key: &str) -> bool {
    module::is_module(key) || module::is_javascript(key)
}

/// Whether the types of the script at `key` are TypeScript's to read: a
/// module's are, and a JavaScript file's through the declarations beside it.
pub(super) fn is_typed(project: &Project<QtTypeOracle>, key: &str) -> bool {
    module::is_module(key)
        || module::declarations_of(key).is_some_and(|d| project.declaration(&d).is_some())
}

impl<'p> Components<'p> {
    pub(super) fn new(project: &'p Project<QtTypeOracle>, api: &'p Api, modules: &'p str) -> Self {
        Self {
            project,
            api,
            modules,
            reached: RefCell::default(),
            said: RefCell::default(),
        }
    }

    /// What TypeScript imports the script at `key` from; None when it has no
    /// types for it to read.
    pub(super) fn module(&self, key: &str) -> Option<String> {
        is_typed(self.project, key).then(|| format!("{}/{key}", self.modules))
    }

    fn walk<T>(
        &self,
        kind: &Kind<QtType>,
        mut look: impl FnMut(Step<'_>) -> Option<T>,
    ) -> Option<T> {
        let mut kind = kind.clone();
        for _ in 0..DEPTH {
            let key = match kind {
                Kind::Builtin(ty) => return look(Step::Native(ty.0)),
                Kind::Component(key) => key,
            };
            let shape = self.project.front.shape(&key)?;
            let types = Types::new(&self.project.front, &self.project.oracle, &key.file);
            if let Some(found) = look(Step::File(&key, shape, &types)) {
                return Some(found);
            }
            kind = found(&types, &shape.root)?;
        }
        None
    }

    fn number(&self, key: &Key) -> usize {
        let mut reached = self.reached.borrow_mut();
        reached.iter().position(|k| k == key).unwrap_or_else(|| {
            reached.push(key.clone());
            reached.len() - 1
        })
    }

    /// What an object of the component at `key` extends.
    pub(super) fn members(&self, key: &Key) -> String {
        format!("__M{}", self.number(key))
    }

    /// The type of a value that is an object of the component at `key`.
    pub(super) fn object(&self, key: &Key) -> String {
        format!("__C{}", self.number(key))
    }

    /// The type of the component's name where a script reads a member of it.
    pub(super) fn value(&self, key: &Key) -> String {
        let number = self.number(key);
        let mut said = self.said.borrow_mut();
        if !said.contains(&number) {
            said.push(number);
        }
        format!("__K{number}")
    }

    /// The enums the component at `key` and those it is built on declare.
    pub(super) fn enums(&self, key: &Key) -> BTreeSet<String> {
        let mut names = BTreeSet::new();
        self.walk(&Kind::Component(key.clone()), |step| {
            if let Step::File(_, shape, _) = step {
                names.extend(shape.enums.keys().cloned());
            }
            None::<()>
        });
        names
    }

    /// Whether TypeScript's interface of an object of the type `kind` has a
    /// member `name`.
    pub(super) fn has_member(&self, kind: &Kind<QtType>, name: &str) -> bool {
        self.walk(kind, |step| match step {
            Step::File(_, shape, _) => (shape.properties.contains_key(name)
                || shape.signals.contains_key(name)
                || shape.functions.contains_key(name))
            .then_some(true),
            Step::Native(ty) => {
                let (declared, _) = self.nearest(ty)?;
                Some(self.api.has_member(declared, name))
            }
        })
        .unwrap_or(false)
    }

    /// Whether the property `name` of an object of the type `kind` is only
    /// to be read; None when it has no such property.
    pub(super) fn is_readonly(&self, kind: &Kind<QtType>, name: &str) -> Option<bool> {
        self.walk(kind, |step| match step {
            Step::File(_, shape, _) => shape.properties.get(name).map(|p| p.is_readonly),
            Step::Native(ty) => ty.property(name).map(|p| p.is_readonly),
        })
    }

    /// The parameters of the signal `name` of an object of the type `kind`,
    /// as TypeScript writes them.
    pub(super) fn signal(&self, kind: &Kind<QtType>, name: &str) -> Option<String> {
        self.walk(kind, |step| match step {
            Step::File(_, shape, types) => match shape.signals.get(name) {
                Some(parameters) => Some(self.parameters(types, parameters, None, &[])),
                None => name
                    .strip_suffix("Changed")
                    .is_some_and(|property| shape.properties.contains_key(property))
                    .then(String::new),
            },
            Step::Native(ty) => Some(self.api.parameters(ty.signal(name)?, ty)),
        })
    }

    /// The type a file writes as `name` where the declarations cannot say
    /// it: an enum of a type (`Text.HAlignment`), a component of the
    /// project's, or the type of a module the file imports by name.
    pub(super) fn named(&self, types: &Types<'_, QtTypeOracle>, name: &str) -> Option<String> {
        // The type of a script goes before one of the prelude and before an
        // enum of its name (`import * as Text from "./rows.ts"`), as the
        // checker takes them.
        if let Some((script, exported)) = types.script_type(name) {
            return Some(if is_typed(self.project, &script) {
                format!("import(\"{}/{script}\").{exported}", self.modules)
            } else {
                "any".to_owned()
            });
        }
        if let Some((owner, name)) = name.rsplit_once('.')
            && let Some(owner) = types.find(&owner.split('.').collect::<Vec<_>>())
            && let Some(ty) = self.walk(&owner.kind, |step| match step {
                // The keys of a component's own are numbers.
                Step::File(_, shape, _) => {
                    shape.enums.contains_key(name).then(|| "number".to_owned())
                }
                Step::Native(ty) => self.api.enum_type(name, Some(ty)),
            })
        {
            return Some(ty);
        }
        let parts: Vec<&str> = name.split('.').collect();
        match types.find(&parts)?.kind {
            Kind::Component(key) => Some(self.object(&key)),
            Kind::Builtin(_) => None,
        }
    }

    /// The type another file writes as `name`. What that file cannot name,
    /// or may not, is told there and let by here, as the checker lets it by.
    fn written(&self, types: &Types<'_, QtTypeOracle>, name: &str) -> String {
        if let Some(item) = name
            .strip_prefix("list<")
            .and_then(|rest| rest.strip_suffix('>'))
        {
            return format!("readonly {}[]", dts::wrapped(&self.written(types, item)));
        }
        if let Some(item) = name.strip_suffix("[]") {
            return format!("{}[]", dts::wrapped(&self.written(types, item)));
        }
        if matches!(name, "undefined" | "never") {
            return name.to_owned();
        }
        if dts::is_date(name) {
            return "any".to_owned();
        }
        if let Some(ty) = dts::primitive(name) {
            return ty.to_owned();
        }
        if let Some(ty) = self.named(types, name) {
            return ty;
        }
        let parts: Vec<&str> = name.split('.').collect();
        let native = match types.find(&parts).map(|found| found.kind) {
            Some(Kind::Builtin(ty)) => Some(ty.0),
            _ => dts::value_type(name),
        };
        match native {
            Some(ty) => self
                .api
                .object_type(ty)
                .unwrap_or_else(|| "unknown".to_owned()),
            None => "any".to_owned(),
        }
    }

    /// What `written` is, where a name among `generics` is the function's
    /// own; `missing` where nothing is written.
    fn declared(
        &self,
        types: &Types<'_, QtTypeOracle>,
        written: &Written,
        missing: &str,
        generics: &[&str],
    ) -> String {
        match written {
            Written::Missing => missing.to_owned(),
            Written::Other => "any".to_owned(),
            Written::Name(name) if generics.contains(&name.trim_end_matches("[]")) => name.clone(),
            Written::Name(name) => self.written(types, name),
        }
    }

    /// `parameters`, and `rest` after them, which its shape gives no name.
    fn parameters(
        &self,
        types: &Types<'_, QtTypeOracle>,
        parameters: &[ParamShape],
        rest: Option<&Written>,
        generics: &[&str],
    ) -> String {
        let names = dts::param_names(parameters.iter().map(|p| p.name.as_str()));
        let rest = rest.map(|rest| {
            let name = dts::free_name("rest".to_owned(), &names);
            let ty = self.declared(types, rest, "any[]", generics);
            format!("...{name}: {ty}")
        });
        // One a call may leave out before one it may not is written all the
        // same, as `undefined`.
        let needed = parameters
            .iter()
            .rposition(|p| !p.optional)
            .map_or(0, |last| last + 1);
        parameters
            .iter()
            .zip(&names)
            .enumerate()
            .map(|(i, (p, name))| {
                let ty = self.declared(types, &p.written, "any", generics);
                match (p.optional, i < needed) {
                    (false, _) => format!("{name}: {ty}"),
                    (true, false) => format!("{name}?: {ty}"),
                    (true, true) => format!("{name}: {ty} | undefined"),
                }
            })
            .chain(rest)
            .collect::<Vec<_>>()
            .join(", ")
    }

    /// The type of a function of a component, as the checker reads it: one
    /// that writes no type takes anything.
    fn function(&self, types: &Types<'_, QtTypeOracle>, function: &FunctionShape) -> String {
        if !function.is_typed() {
            return "(...args: unknown[]) => unknown".to_owned();
        }
        let generics: Vec<&str> = function.generics.iter().map(|g| g.name.as_str()).collect();
        let declared: Vec<String> = function
            .generics
            .iter()
            .map(|g| {
                let constraint = self.declared(types, &g.constraint, "unknown", &generics);
                format!("{} extends {constraint}", g.name)
            })
            .collect();
        let declared = if declared.is_empty() {
            String::new()
        } else {
            format!("<{}>", declared.join(", "))
        };
        let rest = function.rest.as_ref();
        let parameters = self.parameters(types, &function.params, rest, &generics);
        let returns = self.declared(types, &function.returns, "unknown", &generics);
        format!("{declared}({parameters}) => {returns}")
    }

    /// What the property `name` of the component at `key` holds.
    fn property(
        &self,
        key: &Key,
        shape: &Shape,
        types: &Types<'_, QtTypeOracle>,
        name: &str,
        property: &Declaration,
    ) -> String {
        if property.is_alias() {
            return self
                .alias(shape, types, property)
                .unwrap_or_else(|| "unknown".to_owned());
        }
        if property.is_list {
            return self.written(types, &format!("list<{}>", property.type_name));
        }
        let mut ty = self.written(types, &property.type_name);
        // An object property of a `.ljos` file reads `undefined` until it is
        // given one, unless whoever makes the object has to.
        let parts: Vec<&str> = property.type_name.split('.').collect();
        if !property.has_value
            && !shape.required.iter().any(|required| required == name)
            && self.project.dialect(&key.file) == ljos_ir::files::Dialect::Ljos
            && dts::primitive(&property.type_name).is_none()
            && types.find(&parts).is_some_and(|found| match found.kind {
                Kind::Builtin(ty) => !ty.0.is_value,
                Kind::Component(_) => true,
            })
        {
            ty.push_str(" | undefined");
        }
        ty
    }

    /// What an alias holds: the object it names, or a property of it.
    ///
    /// DECISION: one that goes through more than one property
    /// (`label.font.bold`) is `unknown`, as an alias of the file's own is.
    fn alias(
        &self,
        shape: &Shape,
        types: &Types<'_, QtTypeOracle>,
        alias: &Declaration,
    ) -> Option<String> {
        let (held, path) = types.alias(shape, alias)?;
        let kind = found(types, &held.typed)?;
        let object = match &kind {
            Kind::Component(key) => self.object(key),
            Kind::Builtin(ty) => self.api.object_type(ty.0)?,
        };
        let [name] = path else {
            return path.is_empty().then_some(object);
        };
        match held.properties.get(name) {
            Some(own) if own.is_alias() => None,
            Some(own) if own.is_list => {
                Some(self.written(types, &format!("list<{}>", own.type_name)))
            }
            Some(own) => Some(self.written(types, &own.type_name)),
            None => self
                .has_member(&kind, name)
                .then(|| format!("{object}[{name:?}]")),
        }
    }

    /// The interfaces of every component reached, and of those reached
    /// through them, line by line, with what the names said are. Each line
    /// comes with the key of the file whose component it is of.
    pub(super) fn interfaces(&self) -> Vec<(String, String)> {
        let mut lines = Vec::new();
        let (mut next, mut next_said) = (0, 0);
        loop {
            // Each may reach more of either.
            let key = self.reached.borrow().get(next).cloned();
            if let Some(key) = key {
                let mut own = Vec::new();
                self.interface(next, &key, &mut own);
                lines.extend(own.into_iter().map(|line| (key.file.clone(), line)));
                next += 1;
                continue;
            }
            let said = self.said.borrow().get(next_said).copied();
            let Some(number) = said else {
                return lines;
            };
            let key = self.reached.borrow()[number].clone();
            let line = self.said_as(number, &key);
            lines.push((key.file, line));
            next_said += 1;
        }
    }

    /// What the project calls each component reached, by its number.
    pub(super) fn called(&self) -> Vec<String> {
        let reached = self.reached.borrow();
        let called = reached.iter().map(|key| match &key.inline {
            Some(inline) => inline.clone(),
            None => component_name(&key.file).to_owned(),
        });
        called.collect()
    }

    /// What the name of the component at `key` is: its enums and their keys,
    /// those of what it is built on, and the object itself of a singleton.
    fn said_as(&self, number: usize, key: &Key) -> String {
        let front = &self.project.front;
        let types = Types::new(front, &self.project.oracle, &key.file);
        let empty = Shape::default();
        let shape = front.shape(key).unwrap_or(&empty);
        let mut enums: Vec<_> = shape.enums.iter().collect();
        enums.sort_unstable_by_key(|(name, _)| *name);
        let mut members: BTreeMap<&str, String> = BTreeMap::new();
        for (name, keys) in enums {
            let keys: Vec<String> = keys
                .iter()
                .map(|key| format!("readonly {}: number;", key.name))
                .collect();
            members.insert(name, format!("{{ {} }}", keys.join(" ")));
        }
        for key in shape.enums.values().flatten() {
            members
                .entry(&key.name)
                .or_insert_with(|| "number".to_owned());
        }
        let members: Vec<String> = members
            .into_iter()
            .map(|(name, ty)| format!("readonly {name}: {ty};"))
            .collect();
        let mut line = format!("type __K{number} = {{ {} }}", members.join(" "));
        match found(&types, &shape.root).filter(|base| !self.comes_back(key, base)) {
            Some(Kind::Component(base)) => line += &format!(" & {}", self.value(&base)),
            Some(Kind::Builtin(ty)) => {
                if let Some((ty, name)) = self.nearest(ty.0)
                    && self.api.has_namespace(ty)
                {
                    line += &format!(" & typeof {name}");
                }
            }
            None => {}
        }
        let is_singleton = front
            .summary(&key.file)
            .is_some_and(|summary| summary.is_singleton);
        if is_singleton && key.inline.is_none() {
            line += &format!(" & {}", self.object(key));
        }
        line + ";"
    }

    fn interface(&self, number: usize, key: &Key, lines: &mut Vec<String>) {
        let front = &self.project.front;
        let types = Types::new(front, &self.project.oracle, &key.file);
        let empty = Shape::default();
        let shape = front.shape(key).unwrap_or(&empty);
        let base = found(&types, &shape.root).filter(|base| !self.comes_back(key, base));

        // A property before a signal of its name, and that before a function,
        // as the checker looks them up.
        let mut members: Vec<(&str, String)> = Vec::new();
        for (name, property) in &shape.properties {
            let readonly = if property.is_readonly {
                "readonly "
            } else {
                ""
            };
            let ty = self.property(key, shape, &types, name, property);
            members.push((name, format!("    {readonly}{name}: {ty};")));
        }
        for (name, parameters) in &shape.signals {
            if !shape.properties.contains_key(name) {
                let parameters = self.parameters(&types, parameters, None, &[]);
                members.push((name, format!("    {name}({parameters}): void;")));
            }
        }
        for (name, function) in &shape.functions {
            if !shape.properties.contains_key(name) && !shape.signals.contains_key(name) {
                let ty = self.function(&types, function);
                members.push((name, format!("    readonly {name}: {ty};")));
            }
        }
        members.sort_unstable();

        let extends = match &base {
            Some(Kind::Component(base)) => self.members(base),
            Some(Kind::Builtin(ty)) => self
                .nearest(ty.0)
                .map_or("QtObject", |(_, name)| name)
                .to_owned(),
            None => "QtObject".to_owned(),
        };
        let again: Vec<String> = members
            .iter()
            .filter(|(name, _)| base.as_ref().is_some_and(|b| self.has_member(b, name)))
            .map(|(name, _)| format!("{name:?}"))
            .collect();
        lines.push(format!(
            "interface __M{number} extends {} {{",
            omitting(&extends, &again)
        ));
        lines.extend(members.into_iter().map(|(_, line)| line));
        lines.push("}".to_owned());
        lines.push(format!("interface __C{number} extends __M{number} {{"));
        lines.push("    [member: string]: unknown;".to_owned());
        lines.push("}".to_owned());
    }

    /// The nearest type under `ty` that the declarations have, with what
    /// they call it.
    fn nearest(&self, ty: &'static qt_types::Type) -> Option<(&'static qt_types::Type, &str)> {
        std::iter::successors(Some(ty), |ty| ty.prototype())
            .find_map(|ty| Some((ty, self.api.name_of(ty)?)))
    }

    /// Whether the component at `key` is built on itself.
    fn comes_back(&self, key: &Key, base: &Kind<QtType>) -> bool {
        self.walk(base, |step| match step {
            Step::File(at, ..) => (at == key).then_some(true),
            Step::Native(_) => Some(false),
        })
        .unwrap_or(false)
    }
}

/// `extends` without the members named in `again`, each in quotes.
pub(super) fn omitting(extends: &str, again: &[String]) -> String {
    if again.is_empty() {
        extends.to_owned()
    } else {
        format!("Omit<{extends}, {}>", again.join(" | "))
    }
}

fn found(types: &Types<'_, QtTypeOracle>, written: &[String]) -> Option<Kind<QtType>> {
    let parts: Vec<&str> = written.iter().map(String::as_str).collect();
    Some(types.find(&parts)?.kind)
}
