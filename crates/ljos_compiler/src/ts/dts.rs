//! The declarations of Ljós's API for TypeScript, written from the table of
//! types the checker reads (docs/DIALECT.md §4.4), so that a member renamed
//! in the table is renamed for TypeScript as well.
//!
//! What a QML type is in TypeScript is decided once, in [`Api::ts_type`]:
//! `bool` is `boolean`, a number of any kind `number`, a string, a URL or a
//! colour `string`, `var` `unknown`, a value type an interface of readonly
//! fields, an object type an interface extending what it inherits, an enum a
//! TypeScript `enum` in a namespace named after its type, and a list
//! `readonly T[]`. A date is not a value of the dialect: a member that holds
//! one is not declared.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::fmt::Write as _;

use qt_types::{Enum, Property, Type};

/// The interface every object of a file extends, with what each type that
/// attaches attaches to it.
pub const ATTACHING: &str = "__Attaching";

/// The module the dialect is written against.
pub const API: &str = "Ljos.Ui";

/// The modules of Ljós's API: the items, what is not an item, and what
/// arranges items.
pub const MODULES: &[&str] = &[API, "Ljos.Core", "Ljos.Layout"];

/// What [`Api::written_type`] makes of a type a file writes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Written {
    /// The declarations' type for it.
    Declared(String),
    /// A word the declarations do not have. Written as it is, TypeScript
    /// cannot find it, as the checker cannot find a type nothing the file
    /// imports names. A type the file does find, the project's own or one
    /// read through the name of an import, is the caller's to look for
    /// first.
    Unnamed(String),
}

/// Names of QML (and of the C++ classes Qt's table calls them by) that are a
/// TypeScript primitive.
pub(crate) const PRIMITIVES: &[(&str, &str)] = &[
    ("bool", "boolean"),
    ("boolean", "boolean"),
    ("int", "number"),
    ("uint", "number"),
    ("real", "number"),
    ("double", "number"),
    ("float", "number"),
    ("number", "number"),
    ("qreal", "number"),
    ("qint64", "number"),
    ("qlonglong", "number"),
    ("quint64", "number"),
    ("qulonglong", "number"),
    ("short", "number"),
    ("ushort", "number"),
    ("uchar", "number"),
    ("string", "string"),
    ("QString", "string"),
    ("url", "string"),
    ("QUrl", "string"),
    ("color", "string"),
    ("QColor", "string"),
    ("var", "unknown"),
    ("variant", "unknown"),
    ("unknown", "unknown"),
    ("QVariant", "unknown"),
    ("QJSValue", "unknown"),
    ("QVariantMap", "unknown"),
    ("QVariantList", "unknown"),
    ("QObject", "QtObject"),
    ("void", "void"),
];

/// Names that are a date, which the dialect leaves out.
pub(crate) const DATES: &[&str] = &["date", "QDateTime", "QDate", "QTime"];

/// Words a declaration cannot be named. A namespace holds a key or a
/// singleton's member so named as a static of its type's class instead
/// ([`Api::write_namespace`]).
const RESERVED: &[&str] = &[
    "break",
    "case",
    "catch",
    "class",
    "const",
    "continue",
    "debugger",
    "default",
    "delete",
    "do",
    "else",
    "enum",
    "export",
    "extends",
    "false",
    "finally",
    "for",
    "function",
    "if",
    "import",
    "in",
    "instanceof",
    "new",
    "null",
    "return",
    "super",
    "switch",
    "this",
    "throw",
    "true",
    "try",
    "typeof",
    "var",
    "void",
    "while",
    "with",
    "let",
    "static",
    "yield",
    "await",
    "implements",
    "interface",
    "package",
    "private",
    "protected",
    "public",
];

/// Words a strict script may not declare, as a declaration file is read:
/// TypeScript 7 rejects `let arguments` with TS1100 (#1508).
const RESTRICTED: &[&str] = &["arguments", "eval"];

/// The QML name of a primitive, as a TypeScript type.
pub fn primitive(name: &str) -> Option<&'static str> {
    let short = name.rsplit(['.', ':']).next().unwrap_or(name);
    PRIMITIVES
        .iter()
        .find(|(qml, _)| *qml == name || *qml == short)
        .map(|(_, ts)| *ts)
}

/// The value type every file may write as `name` without importing a module
/// that has it: `font`, `point`.
pub(super) fn value_type(name: &str) -> Option<&'static Type> {
    ["QtQuick", "QtQml"]
        .iter()
        .filter_map(|uri| qt_types::module(uri)?.type_named(name))
        .find(|ty| ty.is_value)
}

pub(crate) fn is_date(name: &str) -> bool {
    let short = name.rsplit(['.', ':']).next().unwrap_or(name);
    DATES.contains(&short)
}

/// The types of the API and what each is called in TypeScript.
#[derive(Debug)]
pub struct Api {
    /// Every type declared, by its class, with its TypeScript name.
    names: HashMap<&'static str, String>,
    /// The same types, in the order they are written.
    types: Vec<&'static Type>,
    /// The type of the QML name, of the API's module and those it imports.
    exported: BTreeMap<&'static str, &'static Type>,
    /// `Qt`, whose enums `Qt::Alignment` names.
    qt: Option<&'static Type>,
    /// The classes of the types a file names, those behind an alias too.
    nameable: HashSet<&'static str>,
    /// The further names the modules export a declared type by, sorted.
    aliases: Vec<(&'static str, &'static Type)>,
    /// Whether `Ljos.Core` is one of the modules, whose globals are then
    /// declared.
    core: bool,
}

impl Api {
    /// The API of Ljós's [`MODULES`]: their types, those of the modules
    /// they import and every type one of them reaches through what it
    /// inherits, holds or attaches. None when the table has no such module.
    pub fn new() -> Option<Self> {
        Self::of_all(MODULES)
    }

    /// The API a file that imports `uri` is written against.
    pub fn of(uri: &str) -> Option<Self> {
        Self::of_all(&[uri])
    }

    /// The API a file that imports every one of `modules` is written
    /// against.
    pub fn of_all(modules: &[&str]) -> Option<Self> {
        Self::of_modules(modules, &[])
    }

    /// The API a file is written against that imports the modules `bare`
    /// with no alias and `behind` under one (`import QtQuick.Templates as
    /// T`). Where two of `bare` have a type of one name, the first's is
    /// called by it. What only an alias leads to is called by its class: the
    /// file writes `T.Popup`, and a bare `Popup` is no type of its own.
    pub fn of_modules(bare: &[&str], behind: &[&str]) -> Option<Self> {
        for uri in bare.iter().chain(behind) {
            qt_types::module(uri)?;
        }
        let mut exported = exports(bare);
        let mut roots: Vec<&'static Type> = exported.values().copied().collect();
        roots.extend(exports(behind).into_values());
        let mut nameable: HashSet<&'static str> = roots.iter().map(|ty| ty.class).collect();
        let core = bare.contains(&CORE);
        if core {
            // What `Ljos.Core`'s makers make: QtQml's values, and QtQuick's
            // vectors and `quaternion`.
            let modules = ["QtQml", "QtQuick"].map(qt_types::module);
            roots.extend(
                CORE_VALUES
                    .iter()
                    .filter_map(|name| modules.iter().flatten().find_map(|m| m.type_named(name))),
            );
        }
        // `Qt` is a global of every file, whichever modules it imports.
        if let Some(qt) = qt_types::module("QtQml").and_then(|m| m.type_named("Qt"))
            && !exported.contains_key(qt.name)
        {
            exported.insert(qt.name, qt);
            nameable.insert(qt.class);
            roots.push(qt);
        }
        let mut reached: BTreeMap<&'static str, &'static Type> = BTreeMap::new();
        // What a signal hands may be a type no module exports, and is then
        // called by its class: a file may name one of its own so. Not one
        // with a small letter, so a value (`point`) keeps its name.
        let mut handed: HashSet<&'static str> = HashSet::new();
        let mut todo = roots;
        while let Some(ty) = todo.pop() {
            if reached.insert(ty.class, ty).is_some() {
                continue;
            }
            todo.extend(ty.prototype());
            todo.extend(ty.attached());
            for part in parts(ty) {
                for property in &part.properties {
                    let value = property.value_type();
                    todo.extend(value);
                    if value.is_some_and(is_locale) {
                        todo.extend(locale());
                    }
                }
                // Qt's names every value by a class too (`float`), and no
                // such class is an interface.
                if part.is_own {
                    let arguments = part.signals.iter().flat_map(|s| &s.parameter_types);
                    let arguments = arguments.filter_map(|name| by_class(name, part));
                    let given = part.method_returns.iter();
                    let given = given.filter_map(|(_, gives)| native(element(gives), part));
                    for ty in arguments.chain(given) {
                        if !ty.name.starts_with(|c: char| c.is_ascii_lowercase()) {
                            handed.insert(ty.class);
                        }
                        todo.push(ty);
                    }
                }
            }
        }
        // A primitive is no interface.
        reached.retain(|_, ty| !(ty.is_value && primitive(ty.name).is_some()) && !is_date(ty.name));
        let elsewhere = exports(&[MODULES, behind].concat());
        // A type called something else than its module calls it
        // (`AbstractControl`, the `Control` of the templates, beside a
        // style's own) goes by the module's name for it.
        let mut other_names: Vec<(&'static str, &'static Type)> = exported
            .iter()
            .filter(|(name, ty)| **name != ty.name && is_word(name))
            .map(|(name, ty)| (*name, *ty))
            .collect();
        other_names.sort_unstable_by_key(|(name, _)| *name);
        let mut by_name: HashMap<&str, Vec<&'static Type>> = HashMap::new();
        for ty in reached.values() {
            by_name.entry(ty.name).or_default().push(ty);
        }
        let names: HashMap<&'static str, String> = reached
            .values()
            .map(|ty| {
                let claimed = exported.get(ty.name).is_some_and(|e| e.class == ty.class);
                if !claimed
                    && let Some((name, _)) = other_names.iter().find(|(_, e)| e.class == ty.class)
                {
                    return (ty.class, (*name).to_string());
                }
                // A type another module of the API exports is named only by
                // a file that imports that module: here it goes by its class,
                // so a file that writes `QtObject` without `Ljos.Core` is told
                // TypeScript cannot find it, as the checker tells it.
                let alone = by_name[ty.name].len() == 1
                    && !handed.contains(ty.class)
                    && !exported.contains_key(ty.name)
                    && !elsewhere.contains_key(ty.name);
                let name = if !ty.name.is_empty() && is_word(ty.name) && (claimed || alone) {
                    ty.name.to_string()
                } else {
                    sanitized(ty.class)
                };
                (ty.class, name)
            })
            .collect();
        let qt = exported.get("Qt").copied();
        let mut types: Vec<&'static Type> = reached.into_values().collect();
        types.sort_by(|a, b| names[a.class].cmp(&names[b.class]));
        let mut aliases = other_names;
        aliases.retain(|(name, ty)| names.get(ty.class).is_some_and(|called| called != *name));
        Some(Self {
            names,
            types,
            exported,
            qt,
            nameable,
            aliases,
            core,
        })
    }

    /// The type a file names `name`.
    pub fn named(&self, name: &str) -> Option<&'static Type> {
        self.exported.get(name).copied()
    }

    /// Whether `ty`, or what it inherits, has a member called `name`: the
    /// same members the declarations of `ty` and its ancestors are written
    /// from, so a file's `Omit` of them matches what is declared.
    pub fn has_member(&self, ty: &'static Type, name: &str) -> bool {
        members_of(ty).any(|member| member == name) || self.inherited(ty).contains(name)
    }

    /// What TypeScript calls the type.
    pub fn name_of(&self, ty: &Type) -> Option<&str> {
        self.names.get(ty.class).map(String::as_str)
    }

    /// The TypeScript type of a value of the QML type called `name` (a QML
    /// name or a class), seen from `owner`, whose enums it may name. None
    /// for a date.
    pub fn ts_type(&self, name: &str, owner: Option<&'static Type>) -> Option<String> {
        if is_date(name) {
            return None;
        }
        Some(
            self.resolved(name, owner)
                .unwrap_or_else(|| "unknown".to_string()),
        )
    }

    /// The TypeScript type of a declaration the file writes as `name`: the
    /// declarations' type for it, that of a value type included, which every
    /// file may write (`font`), or [`Written::Unnamed`] for a word they do
    /// not have. None for a date.
    pub fn written_type(&self, name: &str) -> Option<Written> {
        if is_date(name) {
            return None;
        }
        if let Some(found) = self.resolved(name, None) {
            return Some(Written::Declared(found));
        }
        let value = value_type(name);
        if is_word(name) && value.is_none() {
            return Some(Written::Unnamed(name.to_string()));
        }
        Some(Written::Declared(
            value
                .and_then(|ty| self.object_type(ty))
                .unwrap_or_else(|| "unknown".to_string()),
        ))
    }

    fn resolved(&self, name: &str, owner: Option<&'static Type>) -> Option<String> {
        if let Some(ty) = owner.and_then(|owner| by_class(name, owner))
            && let Some(found) = self.object_type(ty)
        {
            return Some(found);
        }
        if let Some(ts) = primitive(name) {
            return Some(ts.to_string());
        }
        if let Some(ty) = self.named(name)
            && let Some(found) = self.object_type(ty)
        {
            return Some(found);
        }
        // A type handed to the file that it cannot name is still declared
        // where what it does import reaches it: the `QtObject` a
        // `PointerArea` gives a handler in a file of `Ljos.Ui` alone. A type
        // the file writes (no `owner`) is one it names, or none.
        if owner.is_some()
            && let Some(ty) = self.types.iter().find(|ty| ty.name == name)
            && let Some(found) = self.object_type(ty)
        {
            return Some(found);
        }
        self.enum_type(name, owner)
    }

    /// The TypeScript type of a value of the type `ty`; None for a date, and
    /// for a type the declarations lack.
    pub(crate) fn object_type(&self, ty: &'static Type) -> Option<String> {
        if is_date(ty.name) {
            return None;
        }
        if ty.is_value
            && let Some(ts) = primitive(ty.name)
        {
            return Some(ts.to_string());
        }
        if is_component(ty) {
            return Some(self.component());
        }
        // Qt's table has a `locale` property hold `QLocale`, which `Locale`
        // is built on: what is there is a locale, as the checker reads it.
        let ty = if is_locale(ty) { locale()? } else { ty };
        self.name_of(ty).map(str::to_string)
    }

    /// The TypeScript type of what the method `method` of `ty` gives, where
    /// the table says it: Qt's never does, and Ljós's own description of
    /// one of Qt's types may.
    fn gives(&self, ty: &'static Type, method: &str) -> String {
        std::iter::once(ty)
            .chain(ty.additions())
            .filter_map(|from| self.native_type(from.method_returns(method)?, from))
            .next()
            .unwrap_or_else(|| "unknown".to_string())
    }

    /// The TypeScript type of `written`, as Ljós's own table writes what a
    /// method of `from` gives.
    fn native_type(&self, written: &str, from: &'static Type) -> Option<String> {
        if let Some(inner) = inside(written, "list<") {
            return Some(format!(
                "readonly {}[]",
                wrapped(&self.native_type(inner, from)?)
            ));
        }
        if let Some(inner) = inside(written, "Promise<") {
            return Some(format!("Promise<{}>", self.native_type(inner, from)?));
        }
        if let Some(ts) = primitive(written) {
            return Some(ts.to_string());
        }
        self.object_type(native(written, from)?)
    }

    /// What the declarations call QtQml's `Component`: by its name where
    /// the file imports `Ljos.Core`, by its class where it reaches it only
    /// through what it does import (a `ListView`'s delegate in a file of
    /// `Ljos.Ui` alone).
    fn component(&self) -> String {
        qt_types::module("QtQml")
            .and_then(|m| m.type_named("Component"))
            .and_then(|ty| self.name_of(ty))
            .unwrap_or("unknown")
            .to_string()
    }

    /// The enum `name` names, as `Owner.Enum`: one of `owner`'s or of what it
    /// inherits, or `Qt::Name`. Flags are numbers: what `|` makes of keys.
    pub(crate) fn enum_type(&self, name: &str, owner: Option<&'static Type>) -> Option<String> {
        let (scope, short) = match name.rsplit_once("::") {
            Some((scope, short)) => (Some(scope), short),
            None => (None, name),
        };
        let mut ty = match scope {
            Some("Qt") => self.qt,
            Some(scope) => self.named(scope).or(owner),
            None => owner,
        };
        while let Some(found) = ty {
            let enumeration = enums_of(found).find(|e| e.name == short || e.alias == Some(short));
            if let Some(enumeration) = enumeration {
                if enumeration.is_flag || enumeration.alias == Some(short) {
                    return Some("number".to_string());
                }
                return Some(format!("{}.{}", self.name_of(found)?, enumeration.name));
            }
            ty = found.prototype();
        }
        None
    }

    /// The parameters of `signal`, as TypeScript writes them.
    pub fn parameters(&self, signal: &qt_types::Signal, owner: &'static Type) -> String {
        param_names(signal.parameters.iter().copied())
            .into_iter()
            .enumerate()
            .map(|(i, param)| {
                let ty = signal
                    .parameter_types
                    .get(i)
                    .and_then(|ty| self.ts_type(ty, Some(owner)))
                    .unwrap_or_else(|| "unknown".to_string());
                format!("{param}: {ty}")
            })
            .collect::<Vec<_>>()
            .join(", ")
    }

    fn property_type(&self, property: &Property, owner: &'static Type) -> Option<String> {
        // A class of Qt's no file can name is `any`, as the checker lets by
        // what is read from it: `unknown` would refuse a program for what
        // only the table does not say.
        let ty = match property.value_type() {
            // What is written there is code, which runs later.
            _ if property.is_script => None,
            Some(value) => self.object_type(value),
            None if is_date(property.type_name) => return None,
            None => self.resolved(property.type_name, Some(owner)),
        }
        .unwrap_or_else(|| "any".to_string());
        let ty = if property.is_component {
            self.component()
        } else {
            ty
        };
        Some(if property.is_list {
            format!("readonly {}[]", wrapped(&ty))
        } else {
            ty
        })
    }

    /// The declarations, in one file TypeScript reads as a script: the API's
    /// types are global, as a QML file's are.
    pub fn declarations(&self) -> String {
        let mut out = String::new();
        out.push_str(HEADER);
        out.push_str(PRELUDE);
        out.push_str(WEB);
        if self.core {
            out.push_str(CORE_MAKERS);
            let matrix = value_type("matrix4x4").and_then(|ty| self.object_type(ty));
            let _ = writeln!(
                out,
                "declare function matrix4x4(...args: readonly unknown[]): {};",
                matrix.as_deref().unwrap_or("any")
            );
            out.push_str("declare ");
            out.push_str(&app("url", |name| {
                let ty = self.named(name)?;
                enums_of(ty)
                    .any(|e| e.name == name)
                    .then(|| Some(format!("{}.{name}", self.name_of(ty)?)))?
            }));
            out.push_str(CORE_PRELUDE);
            out.push_str(MESSAGES);
        }
        for ty in &self.types {
            self.write_type(&mut out, ty);
        }
        for (name, ty) in &self.aliases {
            let called = &self.names[ty.class];
            let _ = if self.has_namespace(ty) {
                writeln!(out, "\nimport {name} = {called};")
            } else {
                writeln!(out, "\ntype {name} = {called};")
            };
        }
        self.write_attaching(&mut out);
        out
    }

    /// What a script reads off an object through the name of a type that
    /// attaches (`row.ListView.isCurrentItem`): the object that type attaches
    /// to it, as the checker reads it. Every object of a file extends this.
    fn write_attaching(&self, out: &mut String) {
        let members: Vec<(&str, &str)> = self
            .exported
            .iter()
            .filter(|(name, _)| is_word(name))
            .filter_map(|(name, ty)| Some((*name, self.name_of(ty.attached()?)?)))
            .collect();
        out.push_str(&format!("\ninterface {ATTACHING} {{\n"));
        for (name, attached) in members {
            let _ = writeln!(out, "    readonly {name}: {attached};");
        }
        out.push_str("}\n");
    }

    /// The type table gives an Item's `parent` as the object that owns it;
    /// what a script reads there is the visual parent, an Item, as the
    /// checker reads it.
    ///
    /// DECISION: an Item's `parent` is an Item, as Qt documents it.
    fn item_parent(&self, property: &Property, owner: &'static Type) -> Option<String> {
        if property.name != "parent" {
            return None;
        }
        let item = qt_types::module("QtQuick")?.type_named("Item")?;
        std::iter::successors(Some(owner), |ty| ty.prototype())
            .any(|ty| std::ptr::eq(ty, item))
            .then(|| self.name_of(item).map(str::to_string))?
    }

    /// The members each declared ancestor of `ty` has, which `ty` cannot
    /// declare again with another type.
    fn inherited(&self, ty: &'static Type) -> HashSet<&'static str> {
        let mut names = HashSet::new();
        let mut at = ty.prototype();
        while let Some(found) = at {
            names.extend(members_of(found));
            at = found.prototype();
        }
        names
    }

    /// The properties `ty` inherits that hold something else on it than on
    /// its base, with what they hold on it: an enum `ty` declares again
    /// (`TextEdit.HAlignment`, which justifies, for the
    /// `horizontalAlignment` of the base both editors share). An interface
    /// cannot declare an inherited member with another type, so `ty`
    /// extends its base without them.
    fn held_again(&self, ty: &'static Type) -> Vec<(&'static Property, String)> {
        let Some(base) = ty.prototype() else {
            return Vec::new();
        };
        let own: HashSet<&str> = members_of(ty).collect();
        let mut seen = HashSet::new();
        let mut again = Vec::new();
        let mut at = Some(base);
        while let Some(found) = at {
            for property in parts(found).into_iter().flat_map(|t| &t.properties) {
                if own.contains(property.name) || !seen.insert(property.name) {
                    continue;
                }
                // Only the enum is read from the type that has the member;
                // what else it holds is named alike on both.
                let held = self.enum_type(property.type_name, Some(ty));
                if held.is_none() || held == self.enum_type(property.type_name, Some(base)) {
                    continue;
                }
                if let Some(here) = self.property_type(property, ty) {
                    again.push((property, here));
                }
            }
            at = found.prototype();
        }
        again
    }

    /// The keys of the enums `ty` inherits and does not declare again,
    /// that `ty`'s namespace does not have of its own, by the nearest type
    /// that declares each enum, named as the declarations name it: what a
    /// file reads through `ty`'s name (`TextInput.AlignRight`, of the base
    /// both editors share). Empty for a type no file names (`QQmlLocale`,
    /// reached as what `Locale` inherits), which is read through no name.
    fn inherited_keys(
        &self,
        ty: &'static Type,
        own: &[(&'static str, &'static Enum)],
    ) -> Vec<(&str, Vec<&str>)> {
        if !self.nameable.contains(ty.class) {
            return Vec::new();
        }
        let ancestors: Vec<Ancestor<'_>> =
            std::iter::successors(ty.prototype(), |found| found.prototype())
                .filter_map(|found| {
                    Some(Ancestor {
                        name: self.name_of(found)?,
                        enums: enums_of(found).map(|e| e.name).collect(),
                        keys: own_keys(found)
                            .into_iter()
                            .map(|(key, enumeration)| (key, enumeration.name))
                            .collect(),
                    })
                })
                .collect();
        let namespace = Namespace {
            enums: enums_of(ty).map(|e| e.name).collect(),
            keys: own.iter().map(|(key, _)| *key).collect(),
            // What else the namespace declares: a singleton's members.
            members: if ty.is_singleton {
                singleton_parts(ty)
                    .flat_map(parts)
                    .flat_map(|part| {
                        let properties = part.properties.iter().map(|p| p.name);
                        properties.chain(part.methods.iter().copied())
                    })
                    .collect()
            } else {
                HashSet::new()
            },
            properties: ty.properties.iter().map(|p| p.name).collect(),
        };
        held_keys(namespace, &ancestors)
    }

    fn write_type(&self, out: &mut String, ty: &'static Type) {
        let Some(name) = self.name_of(ty) else {
            return;
        };
        let generic = is_component(ty);
        let base = ty.prototype().and_then(|p| self.name_of(p));
        let again = self.held_again(ty);
        let extends = match base {
            Some(p) if !again.is_empty() => {
                let names: Vec<String> = again
                    .iter()
                    .map(|(property, _)| format!("\"{}\"", property.name))
                    .collect();
                format!(" extends Omit<{p}, {}>", names.join(" | "))
            }
            Some(p) => format!(" extends {p}"),
            None => String::new(),
        };
        let params = if generic {
            format!("<T = {}>", base.unwrap_or("unknown"))
        } else {
            String::new()
        };
        let _ = writeln!(
            out,
            "\n/** {} */\ninterface {name}{params}{extends} {{",
            ty.class
        );
        let inherited = self.inherited(ty);
        let mut seen: BTreeSet<&str> = BTreeSet::new();
        let own = parts(ty);
        for &part in &own {
            let owner = said_by(part, ty);
            for property in &part.properties {
                if inherited.contains(property.name) || !seen.insert(property.name) {
                    continue;
                }
                let Some(ts) = self
                    .item_parent(property, ty)
                    .or_else(|| self.property_type(property, owner))
                else {
                    continue;
                };
                let readonly = if property.is_readonly || ty.is_value {
                    "readonly "
                } else {
                    ""
                };
                let _ = writeln!(out, "    {readonly}{}: {ts};", member(property.name));
            }
        }
        for (property, ts) in &again {
            let readonly = if property.is_readonly {
                "readonly "
            } else {
                ""
            };
            let _ = writeln!(out, "    {readonly}{}: {ts};", member(property.name));
        }
        if generic {
            out.push_str("    createObject(parent: Item, props?: Partial<T>): T;\n");
            seen.insert("createObject");
        }
        for &part in &own {
            let owner = said_by(part, ty);
            for signal in &part.signals {
                if inherited.contains(signal.name) || !seen.insert(signal.name) {
                    continue;
                }
                let (signal, owner) = object_signal(ty, signal).unwrap_or((signal, owner));
                let params = self.parameters(signal, owner);
                let _ = writeln!(out, "    {}({params}): void;", member(signal.name));
            }
        }
        for part in &own {
            for method in &part.methods {
                if inherited.contains(method) || !seen.insert(method) {
                    continue;
                }
                // The table has no method's arguments.
                let _ = writeln!(
                    out,
                    "    {}(...args: readonly unknown[]): {};",
                    member(method),
                    self.gives(ty, method)
                );
            }
        }
        out.push_str("}\n");
        self.write_namespace(out, ty, name, &params);
        if let Some(given) = self.given(ty, name) {
            out.push_str(&given);
        }
    }

    /// Whether the declarations have a namespace for `ty`, not its
    /// interface alone: `import X = Y` names one that has, and nothing else.
    pub(crate) fn has_namespace(&self, ty: &'static Type) -> bool {
        enums_of(ty).next().is_some()
            || !self.inherited_keys(ty, &own_keys(ty)).is_empty()
            || ty.is_singleton
            || ty.attached().is_some()
            || self
                .name_of(ty)
                .is_some_and(|name| self.given(ty, name).is_some())
    }

    /// What the language gives `ty`, called `name`, that no table lists:
    /// what `Ljos.Core`'s types have a script call on their name
    /// (docs/DIALECT.md §4.3), and the members of an `Instant` and a
    /// `Locale`. TypeScript merges it with the rest of the type.
    fn given(&self, ty: &'static Type, name: &str) -> Option<String> {
        let core = qt_types::module(CORE)?;
        let is = |name: &str| {
            core.type_named(name)
                .is_some_and(|own| own.class == ty.class)
        };
        let named = |ty: Option<&'static Type>| {
            ty.and_then(|ty| self.object_type(ty))
                .unwrap_or_else(|| "any".to_string())
        };
        let space = |body: String| format!("declare namespace {name} {{\n{body}}}\n");
        if is("Clock") {
            let instant = named(core.type_named("Instant"));
            return Some(space(format!(
                "    function now(resolution: number): {instant};\n"
            )));
        }
        if is("Instant") {
            return Some(format!(
                "interface {name} {{\n{INSTANT}}}\n{}",
                space(format!(
                    "    function of(ms: number): {name};
    function parseIso(text: string): {name} | undefined;
    function parseRfc2822(text: string): {name} | undefined;
"
                ))
            ));
        }
        if is("Locale") {
            return Some(format!(
                "interface {name} {{\n{LOCALE}}}\n{}",
                space(format!(
                    "    const current: {name};\n    function named(name: string): {name};\n"
                ))
            ));
        }
        if is("Font") {
            return Some(space(format!(
                "    function of(font: unknown): {};\n    function families(): readonly string[];\n",
                named(value_type("font"))
            )));
        }
        if is_component(ty) {
            let object = named(qt_types::module("QtQml").and_then(|m| m.type_named("QtObject")));
            return Some(space(format!(
                "    function load(address: string): {name};
    function createFromText(text: string, parent: {object}, place?: string | undefined): {object};
"
            )));
        }
        None
    }

    /// The type's enums, what a singleton is, and what the type attaches: a
    /// namespace named as the interface is, which TypeScript merges with it.
    ///
    /// A namespace's values are declarations, and no declaration may be
    /// named as a reserved word, nor in a strict script `arguments` or
    /// `eval`: what it cannot hold is a static of a class named as the
    /// interface (`Application.arguments`), which TypeScript merges with
    /// both, so that it is read through the type's name all the same. The
    /// class has no constructor a script can call, as the type has none.
    fn write_namespace(&self, out: &mut String, ty: &'static Type, name: &str, params: &str) {
        let enums: Vec<&Enum> = enums_of(ty).collect();
        let own = own_keys(ty);
        let inherited = self.inherited_keys(ty, &own);
        let attached = ty.attached();
        if enums.is_empty() && inherited.is_empty() && !ty.is_singleton && attached.is_none() {
            return;
        }
        // The class comes first: TypeScript merges a namespace into a class
        // declared before it.
        let start = out.len();
        let mut statics = Vec::new();
        let _ = writeln!(out, "declare namespace {name} {{");
        for enumeration in &enums {
            let _ = write!(out, "    enum {} {{", enumeration.name);
            let mut first = true;
            let mut written = HashSet::new();
            for (key, number) in &enumeration.keys {
                if !written.insert(*key) {
                    continue;
                }
                out.push_str(if first { " " } else { ", " });
                first = false;
                match number {
                    Some(number) => {
                        let _ = write!(out, "{key} = {number}");
                    }
                    None => out.push_str(key),
                }
            }
            out.push_str(" }\n");
        }
        write_own_keys(
            out,
            &mut statics,
            name,
            enums.iter().map(|enumeration| enumeration.name),
            own.iter()
                .map(|(key, enumeration)| (*key, enumeration.name)),
        );
        // A namespace cannot extend another, so each inherited key is
        // declared again; taken from the namespace that declares it, so
        // that it is named once rather than typed again (every item has
        // `Item`'s keys, `Locale` the hundreds of `QLocale`'s).
        for (owner, held) in &inherited {
            let (bound, unbound): (Vec<&str>, Vec<&str>) = held.iter().partition(|key| binds(key));
            if !bound.is_empty() {
                let _ = writeln!(out, "    const {{ {} }}: typeof {owner};", bound.join(", "));
            }
            statics.extend(unbound.into_iter().map(|key| {
                format!(
                    "static readonly {}: (typeof {owner})[{key:?}];",
                    member(key)
                )
            }));
        }
        let mut keys: HashSet<&str> = own
            .iter()
            .map(|(key, _)| *key)
            .chain(inherited.iter().flat_map(|(_, held)| held.iter().copied()))
            .chain(enums.iter().map(|enumeration| enumeration.name))
            .collect();
        if ty.is_singleton {
            self.write_members(out, &mut statics, ty, singleton_parts(ty), &mut keys);
        }
        // `ListView.isCurrentItem`: QML reads what the type attaches to the
        // object a script is in through the type's name. The attached type's
        // root (`QtObject`) is no part of it.
        if let Some(attached) = attached {
            let parts = std::iter::successors(Some(attached), |part| part.prototype())
                .filter(|part| std::ptr::eq(*part, attached) || part.prototype().is_some());
            self.write_members(out, &mut statics, attached, parts, &mut keys);
        }
        out.push_str("}\n");
        if !statics.is_empty() {
            let mut class =
                format!("declare class {name}{params} {{\n    private constructor();\n");
            for declared in &statics {
                let _ = writeln!(class, "    {declared}");
            }
            class.push_str("}\n");
            out.insert_str(start, &class);
        }
    }

    /// The properties and methods of `parts`, which make up `owner`, as the
    /// values of a namespace: a property a script may not write is a
    /// `const`. A name in `taken` is declared there already, and one the
    /// namespace cannot hold is one of `statics`.
    fn write_members(
        &self,
        out: &mut String,
        statics: &mut Vec<String>,
        owner: &'static Type,
        parts: impl Iterator<Item = &'static Type>,
        taken: &mut HashSet<&str>,
    ) {
        // What the runtime adds comes after all that Qt's table has, on a
        // base too, as the checker reads them: `Application` has its
        // `arguments` from `QQmlApplication` there, as strings, and Ljós's
        // own table has a list of anything on `Application` itself.
        let is_added = |part: &Type, ty: &Type| part.is_own && !ty.is_own;
        let (added, described): (Vec<_>, Vec<_>) = parts
            .flat_map(|ty| self::parts(ty).into_iter().map(move |part| (part, ty)))
            .partition(|(part, ty)| is_added(part, ty));
        let parts: Vec<&'static Type> = described
            .into_iter()
            .chain(added)
            .map(|(part, _)| part)
            .collect();
        for &part in &parts {
            let owner = said_by(part, owner);
            for property in &part.properties {
                if taken.contains(property.name) {
                    continue;
                }
                let Some(ts) = self.property_type(property, owner) else {
                    continue;
                };
                taken.insert(property.name);
                if binds(property.name) {
                    let binding = if property.is_readonly { "const" } else { "let" };
                    let _ = writeln!(out, "    {binding} {}: {ts};", property.name);
                } else {
                    let readonly = if property.is_readonly {
                        "readonly "
                    } else {
                        ""
                    };
                    statics.push(format!("static {readonly}{}: {ts};", member(property.name)));
                }
            }
        }
        for part in parts {
            for method in &part.methods {
                if !taken.insert(*method) {
                    continue;
                }
                let gives = self.gives(part, method);
                if binds(method) {
                    let _ = writeln!(
                        out,
                        "    function {method}(...args: readonly unknown[]): {gives};"
                    );
                } else {
                    statics.push(format!(
                        "static {}(...args: readonly unknown[]): {gives};",
                        member(method)
                    ));
                }
            }
        }
    }
}

const HEADER: &str = "\
// Ljós's API for TypeScript: what a file that imports `Ljos.Ui` reads and
// writes. Written by `ljos types --dts` from the table of types; do not edit.
";

/// What QML gives every script, of what the dialect allows (docs/DIALECT.md
/// §4.3), and the names a QML function's parameters are typed with.
const PRELUDE: &str = "
type real = number;
type double = number;
type int = number;
type bool = boolean;
type color = string;
type url = string;
type variant = unknown;
type list<T> = readonly T[];

declare const console: {
    log(...data: readonly unknown[]): void;
    warn(...data: readonly unknown[]): void;
    error(...data: readonly unknown[]): void;
};
declare function qsTr(text: string, comment?: string, n?: number): string;
declare function qsTrId(id: string, n?: number): string;
/** A Controller a module exports (docs/DIALECT.md §4.20): `self` is the
 * Controller, its properties and what its bindings give. */
declare function controller<P extends object = {}, B extends object = {}>(spec: {
    readonly properties?: P;
    readonly bindings?: { readonly [K in keyof B]: (host: Item, self: P & Readonly<B>) => B[K] };
    attached?(host: Item, self: P & Readonly<B>): void | (() => void);
    detached?(host: Item, self: P & Readonly<B>): void;
    updated?(host: Item, self: P & Readonly<B>): void;
}): unknown;

interface String {
    /** QML's: the lowest `%n` of the text replaced by `value`; with more
     * values, the next lowest by each in turn, in one pass. */
    arg(value: string | number | boolean, ...values: (string | number | boolean)[]): string;
}
";

/// `fetch` and the classes around it (docs/DIALECT.md §4.19), under
/// lib.dom's names and in the subset the checker types (`check/web.rs`):
/// a member lib.dom has and the subset does not, `mode` say, is unknown to
/// TypeScript too. The language's own library has `ArrayBuffer` and
/// `Uint8Array`.
const WEB: &str = "
type HeadersInit = Headers | readonly (readonly string[])[] | Record<string, string>;
type BodyInit = string | ArrayBuffer | Uint8Array;
interface RequestInit {
    method?: string;
    headers?: HeadersInit;
    body?: BodyInit;
    signal?: AbortSignal;
}
declare function fetch(input: string | Request, init?: RequestInit): Promise<Response>;
interface Headers {
    get(name: string): string | null;
    has(name: string): boolean;
    set(name: string, value: string): void;
    append(name: string, value: string): void;
    delete(name: string): void;
    forEach(callback: (value: string, name: string) => void): void;
    entries(): readonly (readonly string[])[];
}
declare const Headers: {
    new (init?: HeadersInit): Headers;
};
interface Request {
    readonly url: string;
    readonly method: string;
    readonly headers: Headers;
    readonly signal: AbortSignal;
}
declare const Request: {
    new (input: string, init?: RequestInit): Request;
};
interface Response {
    readonly ok: boolean;
    readonly status: number;
    readonly statusText: string;
    readonly url: string;
    readonly redirected: boolean;
    readonly headers: Headers;
    readonly bodyUsed: boolean;
    json(): Promise<unknown>;
    text(): Promise<string>;
    arrayBuffer(): Promise<ArrayBuffer>;
}
declare const Response: {
    /** A reply of no request: `status` 0, an empty body. */
    error(): Response;
};
interface AbortSignal {
    readonly aborted: boolean;
    readonly reason: unknown;
    onabort: (() => void) | undefined;
    throwIfAborted(): void;
}
declare const AbortSignal: {
    timeout(milliseconds: number): AbortSignal;
    any(signals: readonly AbortSignal[]): AbortSignal;
    abort(reason?: unknown): AbortSignal;
};
interface AbortController {
    readonly signal: AbortSignal;
    abort(reason?: unknown): void;
}
declare const AbortController: {
    new (): AbortController;
};
interface DOMException {
    readonly name: string;
    readonly message: string;
    readonly code: number;
}
";

const CORE: &str = "Ljos.Core";

/// The value types `Ljos.Core`'s makers make.
const CORE_VALUES: &[&str] = &[
    "point",
    "size",
    "rect",
    "vector2d",
    "vector3d",
    "vector4d",
    "quaternion",
    "matrix4x4",
];

/// What `Ljos.Core` gives a file that imports it in place of Qt's `Qt`
/// (docs/DIALECT.md §4.3). TypeScript reads `color` as `string`, so a
/// colour's own members are declared on `String`; the checker holds them
/// to colours.
const CORE_MAKERS: &str = "
declare function later(f: (...args: readonly unknown[]) => unknown, ...args: readonly unknown[]): void;
declare function point(x: number, y: number): point;
declare function size(width: number, height: number): size;
declare function rect(x: number, y: number, width: number, height: number): rect;
declare function vector2d(x: number, y: number): vector2d;
declare function vector3d(x: number, y: number, z: number): vector3d;
declare function vector4d(x: number, y: number, z: number, w: number): vector4d;
declare function quaternion(scalar: number, x: number, y: number, z: number): quaternion;
declare function rgba(r: number, g: number, b: number, a?: number): color;
declare function hsla(h: number, s: number, l: number, a?: number): color;
declare function hsva(h: number, s: number, v: number, a?: number): color;
/** The address `url` names, from the file that asks. */
declare function url(url: string): url;
/** A value a script gives a property as a binding, which the property
 * reads again when what it reads changes. */
declare function bind(f: () => unknown): any;
declare const Color: {
    /** The colour `color` is written as. */
    of(color: string): color;
};
";

/// What an `Instant` has (docs/DIALECT.md §4.3).
const INSTANT: &str = "\
    readonly local: {
        readonly day: number;
        readonly dayOfWeek: number;
        readonly hours: number;
        readonly minutes: number;
        readonly month: number;
        readonly seconds: number;
        readonly year: number;
    };
    readonly ms: number;
    since(other: unknown): {
        readonly days: number;
        readonly hours: number;
        readonly minutes: number;
        readonly ms: number;
        readonly seconds: number;
    };
    toJSON(): string;
    toString(): string;
    valueOf(): number;
";

/// What a `Locale` has.
const LOCALE: &str = "\
    readonly amText: string;
    readonly decimalPoint: string;
    readonly exponential: string;
    readonly firstDayOfWeek: number;
    readonly groupSeparator: string;
    readonly measurementSystem: number;
    readonly name: string;
    readonly negativeSign: string;
    readonly percent: string;
    readonly pmText: string;
    readonly positiveSign: string;
    readonly textDirection: number;
    readonly uiLanguages: readonly string[];
    readonly weekDays: readonly number[];
    readonly zeroDigit: string;
    dateFormat(format?: number): string;
    dateTimeFormat(format?: number): string;
    dayName(index: number, format?: number): string;
    formatDate(date: unknown, format?: string | number): string;
    formatDateTime(date: unknown, format?: string | number): string;
    formatTime(date: unknown, format?: string | number): string;
    formattedDataSize(bytes: number, precision?: number, format?: number): string;
    monthName(index: number, format?: number): string;
    standaloneDayName(index: number, format?: number): string;
    standaloneMonthName(index: number, format?: number): string;
    timeFormat(format?: number): string;
    toString(value?: number | boolean | object, format?: string | number, precision?: number): string;
";

/// `App`, a constant: its `openUrlExternally` takes a `url`, and `enumeration`
/// names an enum of `Ljos.Ui` by the type it is in, a number where the reader
/// has none. A property the checker leaves to QML is `any`.
fn app(url: &str, enumeration: impl Fn(&str) -> Option<String>) -> String {
    let mut out = String::from(
        "\
const App: {
    readonly platform: { readonly os: string; readonly pluginName: string };
    /** The UI language, which messages are translated into: one with `Qt.uiLanguage`. */
    language: string;
    name: string;
    displayName: string;
    version: string;
    organization: string;
    domain: string;
    readonly arguments: readonly string[];
    readonly layoutDirection: number;
    readonly state: number;
    readonly supportsMultipleWindows: boolean;
    readonly font: any;
    readonly inputMethod: any;
    readonly screens: any;
    readonly quitting: any;
    readonly hints: {
",
    );
    let mut hint = |readonly: bool, name: &str, ty: &str| {
        let readonly = if readonly { "readonly " } else { "" };
        let _ = writeln!(out, "        {readonly}{name}: {ty};");
        let _ = writeln!(out, "        readonly {name}Changed: any;");
    };
    let named = |name: &str| enumeration(name).unwrap_or_else(|| "number".to_string());
    hint(false, "colorScheme", &named("ColorScheme"));
    hint(false, "contextMenuTrigger", &named("ContextMenuTrigger"));
    hint(true, "tabFocusBehavior", &named("TabFocusBehavior"));
    hint(true, "accentColor", "string");
    hint(true, "passwordMaskCharacter", "string");
    for (name, ty) in HINTS_WRITTEN {
        hint(false, name, ty);
    }
    for name in HINT_NUMBERS {
        hint(true, name, "number");
    }
    for name in HINT_SWITCHES {
        hint(true, name, "boolean");
    }
    out.push_str("        readonly accessibility: {\n");
    for (name, ty) in [
        ("contrastPreference", named("ContrastPreference").as_str()),
        ("motionPreference", named("MotionPreference").as_str()),
        ("fontScale", "number"),
        ("differentiateWithoutColor", "boolean"),
        ("reducedTransparency", "boolean"),
        ("screenReaderActive", "boolean"),
        ("showBorders", "boolean"),
    ] {
        let _ = writeln!(out, "            readonly {name}: {ty};");
        let _ = writeln!(out, "            readonly {name}Changed: any;");
    }
    let _ = write!(
        out,
        "        }};
    }};
    openUrlExternally(url: {url}): boolean;
    quit(): void;
    exit(code?: number): void;
}};
"
    );
    out
}

/// The hints a script may write, with what they hold.
const HINTS_WRITTEN: &[(&str, &str)] = &[
    ("mouseQuickSelectionThreshold", "number"),
    ("showShortcutsInContextMenus", "boolean"),
    ("useHoverEffects", "boolean"),
];

/// The hints that are a number.
const HINT_NUMBERS: &[&str] = &[
    "cursorFlashTime",
    "fontSmoothingGamma",
    "glassLook",
    "glassTint",
    "keyboardAutoRepeatRate",
    "keyboardAutoRepeatRateF",
    "keyboardInputInterval",
    "mouseDoubleClickDistance",
    "mouseDoubleClickInterval",
    "mousePressAndHoldInterval",
    "passwordMaskDelay",
    "sidebarRowHeight",
    "startDragDistance",
    "startDragTime",
    "startDragVelocity",
    "touchDoubleTapDistance",
    "wheelScrollLines",
];

/// The hints that are on or off.
const HINT_SWITCHES: &[&str] = &[
    "liquidGlass",
    "menuSelectionWraps",
    "setFocusOnTouchRelease",
    "showIsFullScreen",
    "showIsMaximized",
    "singleClickActivation",
    "useRtlExtensions",
];

/// The rest of what `Ljos.Core` gives: a Task's types and a colour's
/// members.
const CORE_PRELUDE: &str = "
/** A Task's (docs/DIALECT.md §4.19), typed from its run: what the run
 * takes before its signal (optional or not) is what `args` holds, and what
 * its promise gives is what the Task gives; `start` is given none of it or
 * all of it. `ljos check --tsc` makes each Task of a file one. */
type __TaskArgs<F> = F extends (...args: infer A) => unknown
    ? (A extends [...infer B, AbortSignal] ? B
        : Required<A> extends [...infer B, AbortSignal] ? B : A)
    : unknown[];
type __TaskValue<F> = F extends (...args: never) => infer R ? Awaited<R> : unknown;
type __TaskState<T> =
    | { readonly status: \"initial\" }
    | { readonly status: \"pending\"; readonly value: T | undefined }
    | { readonly status: \"done\"; readonly value: T }
    | { readonly status: \"failed\"; readonly error: unknown; readonly value: T | undefined };
interface __TaskOf<A extends unknown[], T>
    extends Omit<Task, \"args\" | \"state\" | \"status\" | \"value\" | \"done\" | \"start\" | \"abort\"> {
    args: A;
    readonly state: __TaskState<T>;
    readonly status: __TaskState<T>[\"status\"];
    readonly value: T | undefined;
    done(value: T): void;
    start(...args: [] | Required<A>): void;
    abort(): void;
}

interface String {
    /** A colour's: its channels, from 0 to 1. */
    readonly r: number;
    readonly g: number;
    readonly b: number;
    readonly a: number;
    readonly hsvHue: number;
    readonly hsvSaturation: number;
    readonly hsvValue: number;
    readonly hslHue: number;
    readonly hslSaturation: number;
    readonly hslLightness: number;
    /** A colour's: whether it is one. */
    readonly valid: boolean;
    /** A colour's: the same colour, darker by `factor` (2 by default). */
    darker(factor?: number): color;
    /** A colour's: the same colour, lighter by `factor` (1.5 by default). */
    lighter(factor?: number): color;
    /** A colour's: the same colour with the alpha `alpha`. */
    alpha(alpha: number): color;
    /** A colour's: `tint` over it. */
    tint(tint: color): color;
    /** A colour's: whether `other` is the same colour. */
    equals(other: string): boolean;
}
";

/// The message macros of `Ljos.Core` (docs/I18N.md), as a QML file sees
/// them and as `@ljos/core` exports them.
const MESSAGES: &str = "
/** A message `msg` made, for `t` to translate where it is shown (Lingui's name). */
interface MessageDescriptor {
    readonly id: string;
    readonly message: string;
    readonly context?: string;
    readonly values?: { readonly [name: string]: unknown };
}
/** Forms by plural category or `=N`; `other` is shown when none matches. */
type PluralForms = { readonly other: string; readonly [form: string]: string };
/** The text of a message in the UI language: ``t`Hello ${name}` ``. */
declare function t(strings: TemplateStringsArray, ...values: readonly unknown[]): string;
declare function t(message: MessageDescriptor | { readonly id: string; readonly message?: string; readonly context?: string; readonly comment?: string } | { readonly id?: string; readonly message: string; readonly context?: string; readonly comment?: string }): string;
/** A message to translate where it is shown, with `t(message)`. */
declare function msg(strings: TemplateStringsArray, ...values: readonly unknown[]): MessageDescriptor;
declare function msg(descriptor: { readonly id?: string; readonly message?: string; readonly context?: string; readonly comment?: string }): MessageDescriptor;
declare function plural(count: number, forms: PluralForms): string;
declare function selectOrdinal(count: number, forms: PluralForms): string;
declare function select(value: string, forms: { readonly other: string; readonly [choice: string]: string }): string;
";

/// What `@ljos/core` gives a TypeScript module: the messages, `later` and
/// `App`. The value makers make the API's types, which a module does not
/// see.
pub fn core_module() -> String {
    let mut out = String::from("// What `@ljos/core` gives a module (docs/DIALECT.md §4.3).\n");
    let exported = |line: &str| {
        line.strip_prefix("declare ")
            .or_else(|| line.strip_prefix("interface ").map(|_| line))
            .or_else(|| line.strip_prefix("type ").map(|_| line))
            .map(|rest| {
                format!(
                    "export {}{rest}",
                    if rest == line { "" } else { "declare " }
                )
            })
    };
    for line in MESSAGES.lines() {
        out.push_str(&exported(line).unwrap_or_else(|| line.to_owned()));
        out.push('\n');
    }
    out.push_str(
        "export declare function later(f: (...args: readonly unknown[]) => unknown, ...args: readonly unknown[]): void;
export declare ",
    );
    out.push_str(&app("string", |_| None));
    out
}

/// Whether `ty` is QtQml's `Component`, which the declarations make generic
/// in what it creates.
fn is_component(ty: &Type) -> bool {
    ty.name == "Component" && qt_types::module("QtQml").is_some_and(|qml| qml.has(ty))
}

/// The names of the members a type declares itself: its own and those of
/// the class that extends it with members.
fn members_of(ty: &'static Type) -> impl Iterator<Item = &'static str> {
    parts(ty).into_iter().flat_map(|own| {
        let properties = own.properties.iter().map(|p| p.name);
        let signals = own.signals.iter().map(|s| s.name);
        properties.chain(signals).chain(own.methods.iter().copied())
    })
}

/// What a type's own members are read from: the type, the class that
/// extends it with members, and, beside Qt's table, Ljós's own description
/// of it, which has what the runtime adds (`font.size`). A member the first
/// has is the first's.
fn parts(ty: &'static Type) -> Vec<&'static Type> {
    let inherited = ty.prototype().map(Type::additions).unwrap_or_default();
    let added = ty.additions().into_iter();
    [Some(ty), ty.member_extension()]
        .into_iter()
        .flatten()
        .chain(added.filter(|ty| !inherited.iter().any(|base| std::ptr::eq(*base, *ty))))
        .collect()
}

/// The type whose words `part`, one of the [`parts`] of `ty`, is written in:
/// what the runtime adds to a type of Qt's is written in Ljós's own.
fn said_by(part: &'static Type, ty: &'static Type) -> &'static Type {
    if part.is_own && !ty.is_own { part } else { ty }
}

/// `signal` of `Ljos.Core`'s `Object`, as QtQml's `QtObject` has it, and that
/// type. Every object is an `Object`, and with Qt's table those of Qt's types
/// are built on its `QtObject`, whose `objectNameChanged` has a parameter that
/// Ljós's own table does not say: TypeScript would take none for an `Object`.
fn object_signal(
    ty: &'static Type,
    signal: &qt_types::Signal,
) -> Option<(&'static qt_types::Signal, &'static Type)> {
    if ty.class != "Ljos.Core.Object" {
        return None;
    }
    let base = qt_types::module("QtQml")?.type_named("QtObject")?;
    let found = base.signals.iter().find(|s| s.name == signal.name)?;
    Some((found, base))
}

/// QtQml's `Locale`.
fn locale() -> Option<&'static Type> {
    qt_types::module("QtQml")?.type_named("Locale")
}

/// Whether `ty` is `Locale` or a type it is built on, as the checker asks.
fn is_locale(ty: &'static Type) -> bool {
    std::iter::successors(locale(), |ty| ty.prototype()).any(|base| base.class == ty.class)
}

/// What is inside `list<…>` or `Promise<…>`, for `open` the part before it.
fn inside<'a>(written: &'a str, open: &str) -> Option<&'a str> {
    written.strip_prefix(open)?.strip_suffix('>')
}

/// The type `written` names inside every `list<…>` and `Promise<…>`.
fn element(written: &str) -> &str {
    ["list<", "Promise<"]
        .iter()
        .find_map(|open| inside(written, open))
        .map_or(written, element)
}

/// The type Ljós's own table names `written` in the description of `from`,
/// as the checker reads it: one of the module that has `from`, else of
/// QtQuick or QtQml, else a class. None for a primitive.
fn native(written: &str, from: &'static Type) -> Option<&'static Type> {
    if primitive(written).is_some() {
        return None;
    }
    if !written.contains('.') {
        // `QML` is Qt's pseudo-module for its builtins.
        let home = from.own_module().unwrap_or(match from.module {
            "QML" => "QtQml",
            module => module,
        });
        let found = [home, "QtQuick", "QtQml"]
            .iter()
            .find_map(|uri| qt_types::module(uri)?.type_named(written));
        if found.is_some() {
            return found;
        }
    }
    // `QtObject` is also Qt's class of the `Qt` singleton.
    qt_types::type_of_class(written).filter(|ty| ty.name != written)
}

/// What a type's namespace declares before the keys it inherits, by name.
struct Namespace<'a> {
    enums: HashSet<&'a str>,
    keys: HashSet<&'a str>,
    /// A singleton's properties and methods, written into the namespace.
    members: HashSet<&'a str>,
    /// The type's properties, which no key is named as.
    properties: HashSet<&'a str>,
}

/// A type `ty` inherits from, nearest first, as the declarations name it.
struct Ancestor<'a> {
    name: &'a str,
    /// Every enum a file reaches through its name.
    enums: Vec<&'a str>,
    /// Its own keys, each with the enum that has it.
    keys: Vec<(&'a str, &'a str)>,
}

/// The keys a namespace takes from each ancestor, by the nearest one that
/// declares their enum. Inside the namespace a name it declares (an enum,
/// a key, a singleton's member) named as an ancestor hides that ancestor,
/// so `typeof` it would not be the ancestor: its keys are left out, and so
/// is a key named as an ancestor.
fn held_keys<'a>(
    mut namespace: Namespace<'a>,
    ancestors: &[Ancestor<'a>],
) -> Vec<(&'a str, Vec<&'a str>)> {
    let mut inherited = Vec::new();
    for ancestor in ancestors {
        let hidden = namespace.enums.contains(ancestor.name)
            || namespace.keys.contains(ancestor.name)
            || namespace.members.contains(ancestor.name);
        let held: Vec<&'a str> = ancestor
            .keys
            .iter()
            .filter(|&&(key, enumeration)| {
                !hidden
                    && !namespace.enums.contains(enumeration)
                    && !namespace.properties.contains(key)
                    && !ancestors.iter().any(|a| a.name == key)
                    && namespace.keys.insert(key)
            })
            .map(|&(key, _)| key)
            .collect();
        namespace.enums.extend(ancestor.enums.iter().copied());
        if !held.is_empty() {
            inherited.push((ancestor.name, held));
        }
    }
    inherited
}

/// The types a singleton's members are read from: its own and those of
/// its bases but the root (`QtObject`), whose members no script reads
/// through the singleton's name. Qt's table gives `Application` its
/// `arguments` through its base `QQmlApplication`, Ljós's own table gives
/// them to `Application` itself: TypeScript reads both the same way.
fn singleton_parts(ty: &'static Type) -> impl Iterator<Item = &'static Type> + Clone {
    std::iter::successors(Some(ty), |part| part.prototype())
        .filter(move |part| std::ptr::eq(*part, ty) || part.prototype().is_some())
}

/// Declares each of `own`, a key and the name of its enum, in the
/// namespace `name` whose enums are `enums`: `Text.AlignLeft`, as QML
/// writes a key, as well as `Text.HAlignment.AlignLeft`. A key the
/// namespace cannot hold is one of `statics`.
fn write_own_keys<'a>(
    out: &mut String,
    statics: &mut Vec<String>,
    name: &str,
    enums: impl IntoIterator<Item = &'a str>,
    own: impl IntoIterator<Item = (&'a str, &'a str)>,
) {
    // An enum named as its type (`Flow.Flow`) hides the namespace inside
    // it, so its enums are named alone there: Qt's
    // `StandardKey.NativeText` is a `SequenceFormat`, which
    // `StandardKey.SequenceFormat` would look for in the enum.
    let hidden = enums.into_iter().any(|enumeration| enumeration == name);
    for (key, enumeration) in own {
        if !binds(key) {
            // Outside the namespace no enum hides it.
            statics.push(format!(
                "static readonly {}: {name}.{enumeration};",
                member(key)
            ));
        } else if hidden {
            let _ = writeln!(out, "    const {key}: {enumeration};");
        } else {
            let _ = writeln!(out, "    const {key}: {name}.{enumeration};");
        }
    }
}

/// The keys `ty`'s namespace declares of its own enums, each with the
/// first enum that has it. A key named as a property of the type is not
/// one.
fn own_keys(ty: &'static Type) -> Vec<(&'static str, &'static Enum)> {
    let mut keys = HashSet::new();
    enums_of(ty)
        .flat_map(|enumeration| {
            enumeration
                .keys
                .iter()
                .map(move |(key, _)| (*key, enumeration))
        })
        .filter(|(key, _)| {
            is_word(key) && !ty.properties.iter().any(|p| p.name == *key) && keys.insert(*key)
        })
        .collect()
}

/// The enums a file reaches through `ty`'s name: its own, then those of
/// its extension that it has no enum of the same name for (`Qt.Key_W`,
/// whose enum beside Qt's table is the namespace's that extends `Qt`).
fn enums_of(ty: &'static Type) -> impl Iterator<Item = &'static Enum> {
    let extension = ty.enum_extension().into_iter().flat_map(|extension| {
        extension
            .enums
            .iter()
            .filter(|e| !ty.enums.iter().any(|own| own.name == e.name))
    });
    ty.enums.iter().chain(extension)
}

/// Whether a namespace can hold `name` as a value of its own.
fn binds(name: &str) -> bool {
    is_word(name) && !RESERVED.contains(&name) && !RESTRICTED.contains(&name)
}

fn is_word(name: &str) -> bool {
    let mut chars = name.chars();
    chars
        .next()
        .is_some_and(|c| c.is_ascii_alphabetic() || c == '_' || c == '$')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '$')
}

/// The types a file that imports `modules` has by name, those of the
/// modules they bring included; the first module's where two have one.
fn exports(modules: &[&str]) -> BTreeMap<&'static str, &'static Type> {
    let mut exported = BTreeMap::new();
    for module in modules.iter().filter_map(|uri| qt_types::module(uri)) {
        for name in module.type_names() {
            // A value type is every file's (`value_type`).
            if name.starts_with(|c: char| c.is_ascii_uppercase())
                && let Some(ty) = module.type_named(name)
            {
                exported.entry(name).or_insert(ty);
            }
        }
    }
    exported
}

/// The type whose class the description of `owner` names. Only Qt's names one
/// by a bare class. A file, and Ljós's own table, name a type as QML does,
/// and beside Qt's table a QML name can be another type's class: `QtObject`
/// is the class of the `Qt` singleton there. Ljós's own names one no module
/// exports by its class, which has a dot (`QtQuick.TextLine`).
fn by_class(name: &str, owner: &Type) -> Option<&'static Type> {
    if owner.is_own && !name.contains('.') {
        return None;
    }
    qt_types::type_of_class(name)
}

/// A class as a TypeScript name: `QtQuick.Anchors` is `QtQuick_Anchors`.
fn sanitized(class: &str) -> String {
    class
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect()
}

/// A member's name as a key of an interface.
fn member(name: &str) -> String {
    if is_word(name) {
        name.to_string()
    } else {
        format!("{name:?}")
    }
}

/// The names the parameters declared as `names` are written under, each its
/// own. TypeScript refuses a list that says a word it keeps for itself, or
/// one name twice, and a signal may be declared with either. Of two of one
/// name the last keeps it, the one a handler reads by it on Qt.
pub(crate) fn param_names<'n>(names: impl IntoIterator<Item = &'n str>) -> Vec<String> {
    let names: Vec<&str> = names.into_iter().collect();
    let stays = |index: usize, name: &str| {
        name.starts_with(|c: char| c.is_alphabetic() || c == '_' || c == '$')
            && name
                .chars()
                .all(|c| c.is_alphanumeric() || c == '_' || c == '$')
            && !RESERVED.contains(&name)
            && !RESTRICTED.contains(&name)
            && !names[index + 1..].contains(&name)
    };
    names
        .iter()
        .enumerate()
        .map(|(index, &name)| {
            if stays(index, name) {
                name.to_owned()
            } else {
                free_name(format!("arg{index}"), &names)
            }
        })
        .collect()
}

/// `name`, or the first like it that is none of `taken`.
pub(crate) fn free_name<T: PartialEq<String>>(mut name: String, taken: &[T]) -> String {
    while taken.iter().any(|other| *other == name) {
        name.push('_');
    }
    name
}

/// `T` as the element of an array type.
pub(crate) fn wrapped(ty: &str) -> String {
    if ty.contains([' ', '|', '&']) {
        format!("({ty})")
    } else {
        ty.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_parameter_has_a_name_of_its_own() {
        let lists: [(&[&str], &[&str]); 4] = [
            (&["x", "größe", "_"], &["x", "größe", "_"]),
            // What TypeScript keeps, or has no name for: a pattern's.
            (&["class", "eval", ""], &["arg0", "arg1", "arg2"]),
            (&["arg1", "class", "arg1_"], &["arg1", "arg1__", "arg1_"]),
            (&["a", "a", "b", "a"], &["arg0", "arg1", "b", "a"]),
        ];
        for (declared, written) in lists {
            assert_eq!(param_names(declared.iter().copied()), written);
        }
        assert_eq!(free_name("rest".to_owned(), &["more".to_owned()]), "rest");
        assert_eq!(free_name("rest".to_owned(), &["rest".to_owned()]), "rest_");
    }

    /// A module types what `msg` makes by Lingui's name for it.
    #[test]
    fn core_module_exports_the_message_descriptor() {
        let module = core_module();
        assert!(
            module.contains("export interface MessageDescriptor {"),
            "{module}"
        );
        assert!(module.contains("): MessageDescriptor;"), "{module}");
    }

    #[test]
    fn rectangle_is_declared_with_fill_and_without_color() {
        let declarations = Api::new().expect("Ljos.Ui").declarations();
        let start = declarations
            .find("interface Rectangle extends Item {")
            .expect("Rectangle is declared");
        let body = &declarations[start..];
        let body = &body[..body.find("\n}\n").expect("closed")];
        assert!(body.contains("\n    fill: string;\n"), "{body}");
        assert!(!body.contains("\n    color:"), "{body}");
    }

    #[test]
    fn an_excerpt_is_pinned() {
        // The comment is the class of the description the table has:
        // Ljós's `QtQml.point`, or Qt's own class beside Qt's table, which
        // also gives `point` its `toString`.
        let point = qt_types::module("QtQml")
            .and_then(|m| m.type_named("point"))
            .expect("QtQml's point");
        let head = format!("/** {} */", point.class);
        let declarations = Api::new().expect("Ljos.Ui").declarations();
        let start = declarations.find(&head).expect("point is declared");
        let excerpt: String = declarations[start..]
            .lines()
            .take(4)
            .collect::<Vec<_>>()
            .join("\n");
        assert_eq!(
            excerpt,
            format!("{head}\ninterface point {{\n    readonly x: number;\n    readonly y: number;")
        );
        if point.is_own {
            assert_eq!(
                declarations[start..].lines().nth(4),
                Some("}"),
                "Ljós's point has x and y alone"
            );
        }
    }

    #[test]
    fn ljos_core_and_the_qt_global_are_declared() {
        let api = Api::new().expect("Ljos.Ui");
        assert_eq!(api.named("Timer").map(|t| t.module), Some("QtQml"));
        let declarations = api.declarations();
        assert!(declarations.contains("\ninterface Timer extends QtObject {"));
        assert!(declarations.contains("\ndeclare namespace Qt {"));
        assert!(declarations.contains("\ndeclare function later("));
        assert!(declarations.contains("\ninterface vector3d {"));
        assert!(declarations.contains("\ndeclare const App: {"));
        let ui = Api::of("Ljos.Ui").expect("the table has Ljos.Ui");
        assert!(!ui.declarations().contains("declare function later("));
        // A file of `Ljos.Ui` alone has neither.
        assert!(Api::of(API).expect("Ljos.Ui").named("Timer").is_none());
    }

    #[test]
    fn a_component_ljos_ui_reaches_is_declared_by_its_class() {
        let component = qt_types::module("QtQml")
            .and_then(|m| m.type_named("Component"))
            .expect("QtQml's Component");
        let class = sanitized(component.class);
        assert_ne!(class, "Component");
        // A file of `Ljos.Ui` alone reaches it through a view's delegate.
        let declarations = Api::of(API).expect("Ljos.Ui").declarations();
        assert!(!declarations.contains("interface Component<"));
        assert!(
            declarations.contains(&format!("\ninterface {class}<T = ")),
            "{class} is not declared"
        );
        assert!(
            declarations.contains(&format!("    delegate: {class};\n")),
            "a delegate is not a {class}"
        );
        // Beside `Ljos.Core`, it goes by its name.
        let declarations = Api::new().expect("Ljos.Ui").declarations();
        assert!(declarations.contains("\ninterface Component<T = QtObject>"));
        assert!(declarations.contains("    delegate: Component;\n"));
    }

    #[test]
    fn an_enum_named_as_its_type_is_named_in_its_namespace() {
        let declarations = Api::of("QtQuick").expect("QtQuick").declarations();
        let start = declarations
            .find("declare namespace Flow {")
            .expect("Flow's enums are declared");
        let body = &declarations[start..];
        let body = &body[..body.find("\n}\n").expect("closed")];
        assert!(body.contains("\n    const LeftToRight: Flow;"), "{body}");
    }

    /// Beside Qt's table, `StandardKey` has an enum `StandardKey` and an
    /// enum `SequenceFormat`; the first hides the namespace inside it, so
    /// `StandardKey.SequenceFormat` would be looked for in the enum.
    #[test]
    fn a_namespace_hidden_by_its_enum_names_its_other_enums_alone() {
        let mut out = String::new();
        write_own_keys(
            &mut out,
            &mut Vec::new(),
            "StandardKey",
            ["StandardKey", "SequenceFormat"],
            [("Copy", "StandardKey"), ("NativeText", "SequenceFormat")],
        );
        assert_eq!(
            out,
            "    const Copy: StandardKey;\n    const NativeText: SequenceFormat;\n"
        );
        // One that no enum hides names each through it.
        let mut out = String::new();
        write_own_keys(
            &mut out,
            &mut Vec::new(),
            "Text",
            ["HAlignment"],
            [("AlignLeft", "HAlignment")],
        );
        assert_eq!(out, "    const AlignLeft: Text.HAlignment;\n");
    }

    /// The body of the namespace `name` declares.
    fn namespace<'a>(declarations: &'a str, name: &str) -> &'a str {
        let start = declarations
            .find(&format!("\ndeclare namespace {name} {{"))
            .unwrap_or_else(|| panic!("{name} has no namespace"));
        let body = &declarations[start..];
        &body[..body.find("\n}\n").expect("closed")]
    }

    /// What types `key` in a namespace's body, each time it is declared:
    /// the enum of its own, or the namespace it is taken from.
    fn typed_as<'a>(body: &'a str, key: &str) -> Vec<&'a str> {
        body.lines()
            .filter_map(|line| line.trim().strip_prefix("const "))
            .filter_map(|line| {
                if let Some(held) = line.strip_prefix("{ ") {
                    let (held, from) = held.split_once(" }: ")?;
                    held.split(", ").any(|k| k == key).then_some(from)
                } else {
                    line.strip_prefix(key)?.strip_prefix(": ")
                }
            })
            .map(|ty| ty.trim_end_matches(';'))
            .collect()
    }

    #[test]
    fn a_key_of_an_inherited_enum_is_declared_on_the_type() {
        let declarations = Api::of(API).expect("Ljos.Ui").declarations();
        // Item's, which every item inherits, is taken from Item.
        let rectangle = namespace(&declarations, "Rectangle");
        assert_eq!(
            typed_as(rectangle, "TopLeft"),
            ["typeof Item"],
            "{rectangle}"
        );
        assert!(!rectangle.contains("enum TransformOrigin"), "{rectangle}");
        // A key of an enum the type declares again is its own, once.
        let edit = namespace(&declarations, "TextEdit");
        assert_eq!(
            typed_as(edit, "AlignLeft"),
            ["TextEdit.HAlignment"],
            "{edit}"
        );
        assert_eq!(
            typed_as(edit, "AlignJustify"),
            ["TextEdit.HAlignment"],
            "{edit}"
        );
        assert_eq!(typed_as(edit, "Wrap").len(), 1, "{edit}");
        let input = namespace(&declarations, "TextInput");
        assert_eq!(typed_as(input, "AlignRight").len(), 1, "{input}");
        assert!(typed_as(input, "AlignJustify").is_empty(), "{input}");
    }

    #[test]
    fn an_items_parent_is_an_item() {
        let declarations = Api::of(API).expect("Ljos.Ui").declarations();
        let start = declarations
            .find("\ninterface Item ")
            .expect("Item is declared");
        let item = &declarations[start..];
        let item = &item[..item.find("\n}").expect("Item's declaration ends")];
        assert!(item.contains("\n    parent: Item;"), "{item}");
    }

    #[test]
    fn what_a_type_attaches_is_read_through_its_name_and_off_an_object() {
        let api = Api::of(API).expect("Ljos.Ui");
        let attached = api
            .named("ListView")
            .and_then(|ty| ty.attached())
            .and_then(|ty| api.name_of(ty))
            .expect("ListView attaches")
            .to_string();
        let declarations = api.declarations();
        let list = namespace(&declarations, "ListView");
        assert_eq!(typed_as(list, "isCurrentItem"), ["boolean"], "{list}");
        // Each still once beside the keys it declares.
        assert_eq!(typed_as(list, "Horizontal").len(), 1, "{list}");
        assert!(list.contains("\n    let delayRemove: boolean;"), "{list}");
        let start = declarations
            .find(&format!("\ninterface {ATTACHING} {{"))
            .expect("what is attached off an object is declared");
        assert!(
            declarations[start..].contains(&format!("\n    readonly ListView: {attached};")),
            "{}",
            &declarations[start..]
        );
    }

    /// `Owner`, which declares `Origin { TopLeft }`, beside a namespace of
    /// a type that inherits it and declares nothing else.
    fn beside_owner<'a>(
        members: &[&'a str],
        keys: &[&'a str],
    ) -> (Namespace<'a>, [Ancestor<'a>; 1]) {
        let namespace = Namespace {
            enums: HashSet::new(),
            keys: keys.iter().copied().collect(),
            members: members.iter().copied().collect(),
            properties: HashSet::new(),
        };
        let owner = Ancestor {
            name: "Owner",
            enums: vec!["Origin"],
            keys: vec![("TopLeft", "Origin")],
        };
        (namespace, [owner])
    }

    #[test]
    fn a_name_the_namespace_declares_as_an_ancestor_hides_its_keys() {
        let (namespace, ancestors) = beside_owner(&[], &[]);
        assert_eq!(
            held_keys(namespace, &ancestors),
            [("Owner", vec!["TopLeft"])]
        );
        // `typeof Owner` inside the namespace would be the singleton's
        // `function Owner()` or `let Owner`, which has no `TopLeft`.
        let (namespace, ancestors) = beside_owner(&["Owner"], &[]);
        assert!(held_keys(namespace, &ancestors).is_empty());
        let (namespace, ancestors) = beside_owner(&[], &["Owner"]);
        assert!(held_keys(namespace, &ancestors).is_empty());
    }

    #[test]
    fn the_keys_of_qt_are_declared_on_qt() {
        // Beside Qt's table they are the namespace's that extends `Qt`.
        let declarations = Api::of(API).expect("Ljos.Ui").declarations();
        let start = declarations
            .find("\ndeclare namespace Qt {")
            .expect("Qt's enums are declared");
        let body = &declarations[start..];
        let body = &body[..body.find("\n}\n").expect("closed")];
        assert!(body.contains("\n    const Key_W: "), "no Qt.Key_W");
        assert!(
            body.contains("\n    const ControlModifier: "),
            "no Qt.ControlModifier"
        );
    }

    #[test]
    fn a_name_a_file_writes_is_a_qml_name_not_a_class() {
        // Beside Qt's table, `QtObject` is the class of the `Qt` singleton;
        // a file of `Ljos.Ui` alone cannot name QtQml's `QtObject` either way.
        let api = Api::of(API).expect("Ljos.Ui");
        assert!(matches!(
            api.written_type("QtObject"),
            Some(Written::Unnamed(word)) if word == "QtObject"
        ));
        // What `WindowContainer` hands a handler is QtQml's `QtObject` in
        // Ljós's table; Qt's names the window's own class.
        let container = api.named("WindowContainer").expect("WindowContainer");
        let handed = if container.is_own {
            qt_types::module("QtQml").and_then(|m| m.type_named("QtObject"))
        } else {
            qt_types::type_of_class("QWindow")
        };
        let window = handed
            .and_then(|ty| api.name_of(ty))
            .expect("what is handed is declared");
        let qt = api
            .qt
            .and_then(|qt| api.name_of(qt))
            .expect("Qt is declared");
        assert_ne!(window, qt);
        assert_eq!(
            handed_by(&api, "WindowContainer", "containedWindowChanged"),
            format!("window: {window}")
        );
    }

    #[test]
    fn a_signal_hands_a_handler_the_event_by_its_class() {
        let api = Api::of(API).expect("Ljos.Ui");
        for (ty, signal, handed) in [
            ("PointerArea", "clicked", "mouse: MouseEvent"),
            ("PointerArea", "wheel", "wheel: WheelEvent"),
            ("DropArea", "entered", "drag: DragEvent"),
            ("Window", "closing", "close: CloseEvent"),
        ] {
            assert_eq!(handed_by(&api, ty, signal), handed);
        }
    }

    fn handed_by(api: &Api, ty: &str, signal: &str) -> String {
        let owner = api.named(ty).expect(ty);
        // As a handler finds it, on what the type inherits too: `closing` is
        // of `Window`'s base in Qt's table.
        api.parameters(owner.signal(signal).expect(signal), owner)
    }

    #[test]
    fn an_event_no_module_exports_goes_by_its_class() {
        // Qt's table names the two and describes neither, and Ljós's
        // description of a module of Qt's is passed over beside it.
        if qt_types::module("QtQuick").is_some_and(|module| !module.is_own) {
            return;
        }
        let api = Api::of(API).expect("Ljos.Ui");
        let line = "line: QtQuick_TextLine";
        assert_eq!(handed_by(&api, "Text", "lineLaidOut"), line);
        let pinch = "pinch: QtQuick_PinchEvent";
        assert_eq!(handed_by(&api, "PinchArea", "pinchUpdated"), pinch);
        let declarations = api.declarations();
        assert!(declarations.contains("\ninterface QtQuick_TextLine extends"));
        // The name stays a file's to give.
        assert!(matches!(
            api.written_type("TextLine"),
            Some(Written::Unnamed(word)) if word == "TextLine"
        ));
    }

    /// The body of the interface `name`.
    fn interface<'d>(declarations: &'d str, name: &str) -> &'d str {
        let start = declarations
            .find(&format!("\ninterface {name} "))
            .unwrap_or_else(|| panic!("{name} is declared"));
        let body = &declarations[start + 1..];
        &body[..body.find("\n}\n").expect("closed")]
    }

    #[test]
    fn a_type_of_every_module_a_file_imports_is_declared() {
        let api = Api::of_modules(&["Ljos.Controls", API], &[]).expect("Ljós's modules");
        let declarations = api.declarations();
        let bar = api.named("TabBar").expect("Ljos.Controls' TabBar");
        // The style's own, or the template it is built on, has the member.
        let holder = std::iter::successors(Some(bar), |ty| ty.prototype())
            .find(|ty| members_of(ty).any(|member| member == "currentIndex"))
            .and_then(|ty| api.name_of(ty))
            .expect("currentIndex is a member");
        let body = interface(&declarations, holder);
        assert!(body.contains("\n    currentIndex: number;"), "{body}");
    }

    #[test]
    fn what_only_an_alias_leads_to_is_called_by_its_class() {
        let popup = qt_types::module("QtQuick.Templates")
            .and_then(|module| module.type_named("Popup"))
            .expect("the templates' Popup");
        let api = Api::of_modules(&[API], &["QtQuick.Templates"]).expect("in the table");
        assert_eq!(api.name_of(popup), Some(&*sanitized(popup.class)));
        assert!(api.named("Popup").is_none());
        let bare = Api::of_modules(&["QtQuick.Templates", API], &[]).expect("in the table");
        assert_eq!(bare.name_of(popup), Some("Popup"));
    }

    #[test]
    fn a_name_is_the_type_of_the_module_seen_first() {
        let of = |uri: &str| {
            let module = qt_types::module(uri).expect("in the table");
            module.type_named("Button").expect("a Button").class
        };
        let (style, template) = ("Ljos.Controls", "QtQuick.Templates");
        assert_ne!(of(style), of(template));
        for modules in [[style, template], [template, style]] {
            let api = Api::of_modules(&modules, &[]).expect("in the table");
            let button = api.named("Button").expect("a Button");
            assert_eq!(button.class, of(modules[0]), "{modules:?}");
            assert_eq!(api.name_of(button), Some("Button"));
        }
    }

    /// Beside Qt's table, what both tables have holds what Qt's says, also
    /// where they have it on different types of a chain (`arguments`, of
    /// `Application` in Ljós's and of its base in Qt's): the checker reads
    /// it so.
    #[test]
    fn a_singleton_s_member_is_declared_as_the_table_that_describes_it_has_it() {
        let api = Api::new().expect("Ljos.Ui");
        let mut seen = Vec::new();
        for &ty in api.types.iter().filter(|ty| ty.is_singleton) {
            let (mut out, mut statics) = (String::new(), Vec::new());
            let parts = singleton_parts(ty);
            api.write_members(
                &mut out,
                &mut statics,
                ty,
                parts.clone(),
                &mut HashSet::new(),
            );
            out.push_str(&statics.join("\n"));
            for property in parts.flat_map(|part| &part.properties) {
                let is_read = ty
                    .property(property.name)
                    .is_some_and(|read| std::ptr::eq(read, property));
                let Some(ts) = api.property_type(property, ty).filter(|_| is_read) else {
                    continue;
                };
                let declared = format!("{}: {ts};", property.name);
                assert!(out.contains(&declared), "{}: no {declared}\n{out}", ty.name);
                seen.push(property.name);
            }
        }
        assert!(seen.contains(&"arguments"), "{seen:?}");
    }

    #[test]
    fn what_a_script_calls_on_the_types_of_ljos_core_is_declared() {
        let declarations = Api::new().expect("Ljos.Ui").declarations();
        for given in [
            "\n    function now(resolution: number): Instant;",
            "\n    function of(ms: number): Instant;",
            "\n    readonly ms: number;",
            "\n    function named(name: string): Locale;",
            "\ntype list<T> = readonly T[];",
        ] {
            assert!(declarations.contains(given), "no {given}");
        }
        let app = &declarations[declarations.find("const App: {").expect("App")..];
        let app = &app[..app.find("\n};").expect("closed")];
        assert!(app.contains("\n        colorScheme: "), "{app}");
        // One that sees no `Ljos.Core` has none of them.
        let ui = Api::of(API).expect("Ljos.Ui").declarations();
        assert!(!ui.contains("function now(resolution"));
        assert!(!ui.contains("const App: {"));
    }

    #[test]
    fn the_declarations_are_written_the_same_each_time() {
        let once = Api::new().expect("Ljos.Ui").declarations();
        let again = Api::new().expect("Ljos.Ui").declarations();
        assert_eq!(once, again);
    }
}
