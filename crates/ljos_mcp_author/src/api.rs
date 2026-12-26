//! What Ljós has of a Qt Quick type or member: the one answer `api_status`
//! gives and `ljos check --port` reports from (ARCHITECTURE.md §17, §19.3).
//!
//! The status of `Module.Type[.member]` is the ledger's row when there is one.
//! The ledger is the curated record (it can say `dropped` or `partial`, and
//! which scenario proves a row), but it is a seed that grows by hand, so
//! without a row the answer is derived from the two tables of types
//! (`qt_types`):
//!
//! - **supported** when Ljós's own table (`ljos.txt`) has it;
//! - **unsupported** when it has not and Qt's table does. That needs Qt's
//!   table, which only some machines have. It is also what a name is that
//!   no table has, of a module of Qt's that Ljós does not build and no table
//!   describes ([`is_not_built`]);
//! - **supported** too when it is a method every object has (`destroy`,
//!   `toString`): neither table lists one, so the reason says where it is
//!   from;
//! - no answer when neither table has it: a slip, or (in a build without
//!   Qt's table) something only Qt could confirm.
//!
//! Ljós's own table is read here on its own. `qt_types`' lookups answer from
//! Qt's description wherever there is one, which is right for reading QML
//! but cannot say what Ljós implements.

use std::{
    collections::{HashMap, HashSet},
    sync::OnceLock,
};

use crate::{ApiStatus, Ledger, LedgerRow, MemberKind};

/// The reason of a row derived from the table of types.
pub const NOT_IN_TABLE: &str = "not in Ljós's type table";
const IN_TABLE: &str = "in Ljós's type table (no ledger row)";
/// The reason of a row for a method no table lists because every object has
/// it.
const ON_EVERY_OBJECT: &str = "every object has it, so no type lists it (no ledger row)";

/// The status of `module.type_name[.member]`, or None when neither the
/// ledger nor the tables know it. `member` may be a path (`font.pixelSize`)
/// or a handler (`onClicked`).
pub fn status(
    ledger: Option<&Ledger>,
    module: &str,
    type_name: &str,
    member: Option<&str>,
) -> Option<LedgerRow> {
    if let Some(row) = ledger.and_then(|l| l.row(module, type_name, member)) {
        return Some(row.clone());
    }
    derive(module, type_name, member)
}

/// The status of a type or member without a ledger: what the tables say, and
/// of a module Ljós does not build that no table describes, that Ljós lacks
/// whatever is named.
pub fn derive(module: &str, type_name: &str, member: Option<&str>) -> Option<LedgerRow> {
    let row = |kind, status, reason: &str| LedgerRow {
        module: module.to_owned(),
        type_name: type_name.to_owned(),
        member: member.map(str::to_owned),
        kind,
        status,
        reason: Some(reason.to_owned()),
        scenarios: Vec::new(),
    };
    let own = own();
    let ours = own.type_named(module, type_name);
    let not_built = |kind| {
        let why = is_not_built(module).then(|| not_built_reason(module))?;
        Some(row(kind, ApiStatus::Unsupported, &why))
    };
    let Some(member) = member else {
        return if ours.is_some() {
            Some(row(MemberKind::Type, ApiStatus::Supported, IN_TABLE))
        } else if qt_has_type(module, type_name) {
            Some(row(MemberKind::Type, ApiStatus::Unsupported, NOT_IN_TABLE))
        } else {
            not_built(MemberKind::Type)
        };
    };
    let qt = qt_type(module, type_name);
    if let Some(kind) = ours.and_then(|ty| own.member_path(ty, qt, member)) {
        // Of a path, the last name is what is asked about.
        let last = member.rsplit('.').next().unwrap_or(member);
        let reason = if qt_types::on_every_object(last) {
            ON_EVERY_OBJECT
        } else {
            IN_TABLE
        };
        return Some(row(kind, ApiStatus::Supported, reason));
    }
    let Some(kind) = qt_member(module, type_name, member) else {
        return not_built(undescribed_kind(member));
    };
    let reason = if ours.is_some() {
        NOT_IN_TABLE.to_owned()
    } else {
        format!("{NOT_IN_TABLE}: `{module}.{type_name}` is not either")
    };
    Some(row(kind, ApiStatus::Unsupported, &reason))
}

/// Splits `Module.Type[.member]`. Modules contain dots (`QtQuick.Controls`),
/// so the longest prefix that is a module of either table is the module, or
/// one of Qt's Ljós does not build, which neither has to have.
pub fn split_query(query: &str) -> Option<(String, String, Option<String>)> {
    let parts: Vec<&str> = query.split('.').collect();
    if parts.contains(&"") {
        return None;
    }
    let not_built = qt_types::standing_in_module(query);
    for k in (1..parts.len()).rev() {
        let module = parts[..k].join(".");
        if !(own().modules.contains_key(module.as_str())
            || qt_types::module(&module).is_some()
            || not_built == Some(module.as_str()))
        {
            continue;
        }
        let member = (k + 1 < parts.len()).then(|| parts[k + 1..].join("."));
        return Some((module, parts[k].to_owned(), member));
    }
    None
}

/// The modules either table has: what an answer to an unknown query may
/// suggest.
pub fn modules() -> Vec<String> {
    let mut all: Vec<String> = own().modules.keys().map(|m| (*m).to_owned()).collect();
    all.extend(qt_types::modules().into_iter().map(str::to_owned));
    all.sort();
    all.dedup();
    all
}

/// Whether this build can tell what Qt has that Ljós has not. Without Qt's
/// table [`derive`] has no answer for anything Ljós lacks, and a caller has to
/// decide what that silence means.
pub fn has_qt_table() -> bool {
    qt_types::has_qt_table()
}

/// Whether Ljós's own table has the module.
pub fn has_module(module: &str) -> bool {
    own().modules.contains_key(module)
}

/// Whether the module is one of Qt's that Ljós does not build, or builds
/// only part of, and no table describes the rest of: all that can be said of
/// a type of it that Ljós has not is that Ljós lacks it. Ljós's own table
/// describes the part it builds and nothing else, so only Qt's can speak for
/// a module built in part. A Qt installed without the module has a table
/// without it.
pub fn is_not_built(module: &str) -> bool {
    qt_types::stands_in(module)
        && qt_types::module(module).is_none_or(|m| m.is_own && qt_types::builds_part_of(module))
}

/// Why a name of a module that [`is_not_built`] is missing.
fn not_built_reason(module: &str) -> String {
    if qt_types::builds_part_of(module) {
        format!("Ljós builds only part of `{module}`, and not this")
    } else {
        format!("Ljós does not build `{module}`")
    }
}

/// What a member no table describes is taken to be, by its name.
pub(crate) fn undescribed_kind(member: &str) -> MemberKind {
    let first = member.split('.').next().unwrap_or(member);
    if ljos_front::scope::handled(first).is_some() {
        MemberKind::Signal
    } else if qt_types::on_every_object(first) {
        MemberKind::Method
    } else {
        MemberKind::Property
    }
}

fn qt_type(module: &str, name: &str) -> Option<&'static qt_types::Type> {
    if !qt_types::has_qt_table() {
        return None;
    }
    let module = qt_types::module(module).filter(|m| !m.is_own)?;
    module.type_named(name).filter(|ty| !ty.is_own)
}

/// Whether Qt's table, when this build has one, has the type.
fn qt_has_type(module: &str, name: &str) -> bool {
    qt_type(module, name).is_some()
}

/// What Qt's table says `member` is on the type, when it has it.
fn qt_member(module: &str, type_name: &str, member: &str) -> Option<MemberKind> {
    let ty = qt_type(module, type_name)?;
    let mut path = member.split('.');
    let first = path.next()?;
    let kind = qt_kind(ty, first)?;
    let rest: Vec<&str> = path.collect();
    // The rest of a path are members of the value the first holds.
    let known = rest.is_empty() || held(ty, first).any(|value| leads(value, &rest) == Some(true));
    known.then_some(kind)
}

/// What a path may go on from after the property `name` of `ty`: the type of
/// the value its own holds, and of the one it attaches (`Drag.hotSpot`). A
/// type may have both, `vertical` of a `ScrollBar` being a bool and what
/// `ScrollBar.vertical` is on another object a `ScrollBar`. None for a value
/// the table does not describe.
fn held(
    ty: &'static qt_types::Type,
    name: &str,
) -> impl Iterator<Item = Option<&'static qt_types::Type>> {
    [Some(ty), ty.attached()]
        .into_iter()
        .flatten()
        .filter_map(move |ty| ty.property(name))
        .map(qt_types::Property::value_type)
}

/// Whether each name of `rest` is a member of the value before it, the first
/// of `value`, and none follows a method, which holds no value. None where the
/// table does not describe a value on the way.
fn leads(mut value: Option<&'static qt_types::Type>, rest: &[&str]) -> Option<bool> {
    for (at, name) in rest.iter().enumerate() {
        let next = value?;
        match qt_kind(next, name) {
            None => return Some(false),
            Some(MemberKind::Method) => return Some(at + 1 == rest.len()),
            Some(_) => value = next.property(name).and_then(qt_types::Property::value_type),
        }
    }
    Some(true)
}

/// Whether the names after the first of `path` are members of the value the
/// first holds, as far as the table can say. A value it does not describe may
/// have any; a method holds none.
pub(crate) fn value_path_known(ty: &'static qt_types::Type, path: &[&str]) -> bool {
    let [first, rest @ ..] = path else {
        return true;
    };
    let mut values = held(ty, first).peekable();
    if values.peek().is_none() {
        return rest.is_empty() || qt_kind(ty, first) != Some(MemberKind::Method);
    }
    values.any(|value| leads(value, rest) != Some(false))
}

pub(crate) fn qt_kind(ty: &'static qt_types::Type, name: &str) -> Option<MemberKind> {
    if let Some(signal) = ljos_front::scope::handled(name)
        && ty.property(name).is_none()
    {
        let changed = signal
            .strip_suffix("Changed")
            .is_some_and(|p| ty.property(p).is_some());
        if ty.signal(&signal).is_some() || changed || ty.attaches(&signal) {
            return Some(MemberKind::Signal);
        }
        return None;
    }
    if ty.property(name).is_some() {
        Some(MemberKind::Property)
    } else if ty.signal(name).is_some() {
        Some(MemberKind::Signal)
    } else if ty.has_method(name) || ty.has_unlisted_method(name) {
        Some(MemberKind::Method)
    } else if ty.enum_value(name).is_some() {
        Some(MemberKind::Enum)
    } else if ty.attaches(name) {
        Some(MemberKind::Property)
    } else {
        None
    }
}

// ---- Ljós's own table ----------------------------------------------------

/// How a type refers to another: by class, or `named` as a file that
/// imports the module would (`QtQuick.Item`).
#[derive(Clone, Copy)]
enum Link {
    Class(&'static str),
    Named(&'static str),
}

struct Prop {
    name: &'static str,
    type_name: &'static str,
    named: bool,
}

#[derive(Default)]
struct Ty {
    prototype: Option<Link>,
    extension: Option<(Link, bool)>,
    attached: Option<Link>,
    /// Written in QML: it attaches what the type it is written on does.
    is_file: bool,
    props: Vec<Prop>,
    signals: HashSet<&'static str>,
    methods: HashSet<&'static str>,
    /// Enum names, aliases and keys alike: each is a name `Type.name`.
    enums: HashSet<&'static str>,
    /// A value, which is copied, not an object: `font`, `point`.
    is_value: bool,
    is_uncreatable: bool,
    is_singleton: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ImportKind {
    Always,
    Default,
    Optional,
}

#[derive(Default)]
struct Module {
    imports: Vec<(&'static str, ImportKind)>,
    exports: HashMap<&'static str, &'static str>,
}

struct Own {
    modules: HashMap<&'static str, Module>,
    types: HashMap<&'static str, Ty>,
}

/// How many links of a chain are followed before it is taken to loop.
const DEPTH: usize = 64;

fn own() -> &'static Own {
    static OWN: OnceLock<Own> = OnceLock::new();
    OWN.get_or_init(|| Own::read(qt_types::own_text()))
}

impl Own {
    /// The format is `qt_types`'; only what the lookups here need is kept.
    fn read(text: &'static str) -> Self {
        let mut own = Own {
            modules: HashMap::new(),
            types: HashMap::new(),
        };
        let mut module = "";
        let mut class = "";
        for line in text.lines() {
            let depth = line.len() - line.trim_start_matches('\t').len();
            let mut words = line.split_ascii_whitespace();
            let mut word = || words.next().unwrap_or("");
            match (depth, word()) {
                (0, "module") => {
                    module = word();
                    own.modules.entry(module).or_default();
                }
                (0, _) => {}
                (1, "import") => {
                    let uri = word();
                    let kind = match word() {
                        "default" => ImportKind::Default,
                        "optional" => ImportKind::Optional,
                        _ => ImportKind::Always,
                    };
                    if let Some(m) = own.modules.get_mut(module) {
                        m.imports.push((uri, kind));
                    }
                }
                (1, "type") => {
                    class = word();
                    own.types.entry(class).or_default().is_file = class.ends_with(".qml");
                }
                (1, name) => {
                    let exported = word();
                    if let Some(m) = own.modules.get_mut(module) {
                        m.exports.insert(name, exported);
                    }
                }
                (_, member) => {
                    let Some(ty) = own.types.get_mut(class) else {
                        continue;
                    };
                    let link = |to, named| {
                        if named {
                            Link::Named(to)
                        } else {
                            Link::Class(to)
                        }
                    };
                    match member {
                        "prototype" => {
                            let to = word();
                            ty.prototype = Some(link(to, word() == "named"));
                        }
                        "attached" => {
                            let to = word();
                            ty.attached = Some(link(to, word() == "named"));
                        }
                        "extension" => {
                            let to = word();
                            ty.extension = Some((Link::Class(to), word() == "namespace"));
                        }
                        "prop" => {
                            let (name, type_name) = (word(), word());
                            ty.props.push(Prop {
                                name,
                                type_name,
                                named: words.any(|w| w == "named"),
                            });
                        }
                        "signal" => {
                            ty.signals.insert(word());
                        }
                        "method" => {
                            ty.methods.insert(word());
                        }
                        "enum" | "flags" => {
                            let name = word();
                            for part in name.split('=') {
                                ty.enums.insert(part);
                            }
                            for key in words {
                                ty.enums.insert(key.split('=').next().unwrap_or(key));
                            }
                        }
                        "is" => {
                            for flag in words {
                                ty.is_value |= flag == "value";
                                ty.is_uncreatable |= flag == "uncreatable";
                                ty.is_singleton |= flag == "singleton";
                            }
                        }
                        _ => {}
                    }
                }
            }
        }
        own
    }

    /// The type `name` is in a file that imports `module`: one of its own,
    /// or of a module that comes with it.
    fn type_named(&self, module: &str, name: &str) -> Option<&Ty> {
        let class = self.class_named(module, name, &mut Vec::new())?;
        self.types.get(class)
    }

    fn class_named(
        &self,
        uri: &str,
        name: &str,
        seen: &mut Vec<&'static str>,
    ) -> Option<&'static str> {
        let (key, module) = self.modules.get_key_value(uri)?;
        if seen.contains(key) {
            return None;
        }
        seen.push(key);
        if let Some(class) = module.exports.get(name) {
            return Some(class);
        }
        let chooses = module
            .imports
            .iter()
            .any(|(_, kind)| *kind == ImportKind::Optional);
        module
            .imports
            .iter()
            .filter(|(_, kind)| match kind {
                ImportKind::Always => true,
                ImportKind::Default => chooses,
                ImportKind::Optional => false,
            })
            .find_map(|(uri, _)| self.class_named(uri, name, seen))
    }

    fn resolve(&self, link: Link) -> Option<&Ty> {
        match link {
            Link::Class(class) => self.types.get(class),
            Link::Named(named) => {
                let (module, name) = named.rsplit_once('.')?;
                self.type_named(module, name)
            }
        }
    }

    /// The type, then what it inherits, nearest first.
    fn chain<'s>(&'s self, ty: &'s Ty) -> impl Iterator<Item = &'s Ty> {
        let mut next = Some(ty);
        let mut left = DEPTH;
        std::iter::from_fn(move || {
            let current = next?;
            left = left.checked_sub(1)?;
            next = current.prototype.and_then(|link| self.resolve(link));
            Some(current)
        })
    }

    fn kind_in(&self, ty: &Ty, name: &str) -> Option<MemberKind> {
        for t in self.chain(ty) {
            if t.props.iter().any(|p| p.name == name) {
                return Some(MemberKind::Property);
            }
            if t.signals.contains(name) {
                return Some(MemberKind::Signal);
            }
            if t.methods.contains(name) {
                return Some(MemberKind::Method);
            }
            if t.enums.contains(name) {
                return Some(MemberKind::Enum);
            }
            // A namespace extension is there for its enums alone.
            if let Some((link, namespace)) = t.extension
                && let Some(ext) = self.resolve(link)
                && (!namespace || ext.enums.contains(name))
                && let Some(kind) = self.kind_in(ext, name)
            {
                return Some(kind);
            }
        }
        None
    }

    /// Whether the type or what it inherits declares the signal. A name can
    /// be a property and a signal at once (`MouseArea.pressed`,
    /// `Popup.opened`), and [`kind_in`](Self::kind_in) answers the
    /// property.
    fn has_signal(&self, ty: &Ty, name: &str) -> bool {
        self.chain(ty).any(|t| {
            t.signals.contains(name)
                || t.extension.is_some_and(|(link, namespace)| {
                    !namespace
                        && self
                            .resolve(link)
                            .is_some_and(|ext| self.has_signal(ext, name))
                })
        })
    }

    /// `name` on the type or what it inherits; a handler (`onClicked`) is its
    /// signal, and a property's `Changed` signal needs no line of its own.
    fn member(&self, ty: &Ty, name: &str) -> Option<MemberKind> {
        if let Some(signal) = ljos_front::scope::handled(name)
            && self.kind_in(ty, name).is_none()
        {
            let changed = signal
                .strip_suffix("Changed")
                .is_some_and(|p| self.kind_in(ty, p) == Some(MemberKind::Property));
            return (self.has_signal(ty, &signal) || changed).then_some(MemberKind::Signal);
        }
        if let Some(kind) = self.kind_in(ty, name) {
            return Some(kind);
        }
        if let Some(property) = name.strip_suffix("Changed")
            && self.kind_in(ty, property) == Some(MemberKind::Property)
        {
            return Some(MemberKind::Signal);
        }
        self.has_unlisted_method(ty, name)
            .then_some(MemberKind::Method)
    }

    /// Whether what a script holds by the type has the method as every
    /// object has it ([`qt_types::on_every_object`]). `Qt` is an object of
    /// the script's, not one of QML's: it has no `destroy`, as a value and a
    /// name that stands for enums alone have none.
    fn has_unlisted_method(&self, ty: &Ty, name: &str) -> bool {
        if name != qt_types::DESTROY {
            return qt_types::OBJECT_METHODS.contains(&name);
        }
        let enums_alone = ty.is_uncreatable
            && !ty.is_singleton
            && ty.prototype.is_none()
            && ty.attached.is_none()
            && ty.props.is_empty()
            && ty.signals.is_empty()
            && ty.methods.is_empty();
        let is_qt = self
            .types
            .get("QtQml.Qt")
            .is_some_and(|qt| std::ptr::eq(qt, ty));
        !(ty.is_value || enums_alone || is_qt)
    }

    /// As [`member`](Self::member), then among what the type attaches to
    /// other objects: `Layout.fillWidth`, `Keys.onPressed`.
    fn member_or_attached(&self, ty: &Ty, name: &str) -> Option<MemberKind> {
        if let Some(kind) = self.member(ty, name) {
            return Some(kind);
        }
        self.member(self.attached(ty)?, name)
    }

    /// What `Name.` is on another object, for a type that attaches, as
    /// [`qt_types::Type::attached`] says it.
    fn attached(&self, ty: &Ty) -> Option<&Ty> {
        let of = self
            .chain(ty)
            .find(|ty| ty.attached.is_some() || !ty.is_file)?;
        self.resolve(of.attached?)
    }

    /// A member that may be a path through value types: `font.pixelSize`.
    /// `qt` is the type in Qt's table, when this build has it.
    fn member_path(
        &self,
        ty: &Ty,
        qt: Option<&'static qt_types::Type>,
        path: &str,
    ) -> Option<MemberKind> {
        let mut names = path.split('.');
        let first = names.next()?;
        let kind = self.member_or_attached(ty, first)?;
        let rest: Vec<&str> = names.collect();
        if rest.is_empty() {
            return Some(kind);
        }
        // What the path goes on from, as `held` says. Nothing follows a
        // method, whether the type lists it or every object has it.
        let of = |ty: Option<&Ty>, qt: Option<&'static qt_types::Type>| {
            let ty = ty.filter(|ty| {
                self.member(ty, first)
                    .is_some_and(|kind| kind != MemberKind::Method)
            })?;
            let qt = qt.and_then(|qt| qt.property(first)?.value_type());
            Some((self.value_type(ty, first), qt))
        };
        [
            of(Some(ty), qt),
            of(self.attached(ty), qt.and_then(|qt| qt.attached())),
        ]
        .into_iter()
        .flatten()
        .any(|(value, qt)| self.leads(value, qt, &rest))
        .then_some(kind)
    }

    /// Whether each name of `rest` is a member of the value before it, the
    /// first of `value`, which Qt's table says is a `qt`, and none follows a
    /// method. A value whose type this table does not describe cannot be told
    /// to lack a name.
    fn leads<'a>(
        &'a self,
        mut value: Option<&'a Ty>,
        mut qt: Option<&'static qt_types::Type>,
        rest: &[&str],
    ) -> bool {
        for (at, name) in rest.iter().enumerate() {
            let Some(next) = value else {
                return true;
            };
            // This table may say less of what a property holds than Qt's
            // (`ComboBox.popup` is a `QtObject` here, a `Popup` in Qt's):
            // the member is then looked for on Ljós's type of that name.
            let next = if self.member(next, name).is_some() {
                next
            } else {
                let named = qt.and_then(|qt| self.type_named(qt.module, qt.name));
                match named.filter(|ty| self.member(ty, name).is_some()) {
                    Some(named) => named,
                    None => return false,
                }
            };
            if self.member(next, name) == Some(MemberKind::Method) {
                return at + 1 == rest.len();
            }
            value = self.value_type(next, name);
            qt = qt.and_then(|qt| qt.property(name)?.value_type());
        }
        true
    }

    /// The type a property holds, when this table describes it.
    fn value_type(&self, ty: &Ty, property: &str) -> Option<&Ty> {
        let prop = self
            .chain(ty)
            .find_map(|t| t.props.iter().find(|p| p.name == property))?;
        self.resolve(if prop.named {
            Link::Named(prop.type_name)
        } else {
            Link::Class(prop.type_name)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_modules_that_contain_dots() {
        let (module, ty, member) = split_query("QtQuick.Controls.Button.checked").unwrap();
        assert_eq!(
            (module.as_str(), ty.as_str()),
            ("QtQuick.Controls", "Button")
        );
        assert_eq!(member.as_deref(), Some("checked"));
        let (module, ty, member) = split_query("QtQuick.Item").unwrap();
        assert_eq!(
            (module.as_str(), ty.as_str(), member),
            ("QtQuick", "Item", None)
        );
        assert!(split_query("Nowhere.Item").is_none());
        assert!(split_query("QtQuick").is_none());
        assert!(split_query("QtQuick.").is_none());
        assert!(split_query("QtQuick.Item.").is_none());
    }

    /// No table has to have such a module for its name to be known.
    #[test]
    fn splits_the_name_of_a_module_ljos_does_not_build() {
        for (query, module, ty, member) in [
            (
                "QtWebEngine.WebEngineView",
                "QtWebEngine",
                "WebEngineView",
                None,
            ),
            (
                "QtWebEngine.WebEngineView.settings.javascriptEnabled",
                "QtWebEngine",
                "WebEngineView",
                Some("settings.javascriptEnabled"),
            ),
            // The start of it is a module Ljós has.
            (
                "QtQuick3D.Helpers.SceneGizmo",
                "QtQuick3D.Helpers",
                "SceneGizmo",
                None,
            ),
            ("Qt3D.Core.Entity", "Qt3D.Core", "Entity", None),
        ] {
            assert_eq!(
                split_query(query),
                Some((module.to_owned(), ty.to_owned(), member.map(str::to_owned))),
                "{query}"
            );
        }
        assert!(split_query("QtWebEngine").is_none());
        assert!(split_query("Qt3D.Core").is_none());
        assert!(split_query("QtWebEngine..url").is_none());
    }

    /// A Qt whose table describes the module may say that Qt has the name.
    #[test]
    fn what_ljos_does_not_build_is_unsupported_whatever_it_is_called() {
        for (member, kind) in [
            (None, MemberKind::Type),
            (Some("components"), MemberKind::Property),
            (Some("onComponentsChanged"), MemberKind::Signal),
            (Some("destroy"), MemberKind::Method),
        ] {
            let row = derive("Qt3D.Core", "Entity", member).unwrap();
            assert_eq!(
                (row.status, row.kind),
                (ApiStatus::Unsupported, kind),
                "{member:?}"
            );
        }
        for module in qt_types::PARTLY_BUILT {
            let row = derive(module, "ZzNoSuchType", None);
            if is_not_built(module) {
                let why = format!("Ljós builds only part of `{module}`, and not this");
                assert_eq!(row.unwrap().reason, Some(why));
            } else {
                assert!(row.is_none(), "{row:?}");
            }
        }
    }

    #[test]
    fn a_type_of_ljos_is_supported_and_members_come_along_the_base_chain() {
        let row = derive("QtQuick", "Rectangle", None).unwrap();
        assert_eq!(row.status, ApiStatus::Supported);
        // `width` is Item's, `color` Rectangle's.
        for (member, kind) in [
            ("width", MemberKind::Property),
            ("color", MemberKind::Property),
            ("widthChanged", MemberKind::Signal),
            ("onWidthChanged", MemberKind::Signal),
            ("border.width", MemberKind::Property),
            ("forceActiveFocus", MemberKind::Method),
        ] {
            let row = derive("QtQuick", "Rectangle", Some(member)).unwrap();
            assert_eq!(
                (row.status, row.kind),
                (ApiStatus::Supported, kind),
                "{member}"
            );
        }
    }

    #[test]
    fn a_handler_of_a_signal_named_as_a_property_is_a_signal() {
        for (module, ty, member) in [
            ("QtQuick", "MouseArea", "onPressed"),
            ("QtQuick.Controls", "Popup", "onOpened"),
            ("QtQuick.Controls", "Dialog", "onOpened"),
            ("QtQuick.Controls", "Popup", "onOpenedChanged"),
        ] {
            let row = derive(module, ty, Some(member)).unwrap();
            assert_eq!(
                (row.status, row.kind),
                (ApiStatus::Supported, MemberKind::Signal),
                "{ty}.{member}"
            );
        }
    }

    #[test]
    fn attached_members_are_members_of_the_type_that_attaches() {
        let row = derive("QtQuick", "Keys", Some("onPressed")).unwrap();
        assert_eq!(row.status, ApiStatus::Supported);
        let row = derive("QtQuick.Layouts", "Layout", Some("fillWidth")).unwrap();
        assert_eq!(row.status, ApiStatus::Supported);
    }

    /// None of it is inherited, but by a type written in QML.
    #[test]
    fn a_type_built_on_one_that_attaches_does_not_attach() {
        for (module, ty, member) in [
            ("QtQuick.Layouts", "RowLayout", "fillWidth"),
            ("QtQuick", "TreeView", "view"),
            ("QtQuick", "Row", "isFirstItem"),
        ] {
            assert!(derive(module, ty, Some(member)).is_none(), "{ty}.{member}");
        }
        for module in ["QtQuick.Controls", "QtQuick.Templates"] {
            let row = derive(module, "ToolTip", Some("delay")).unwrap();
            assert_eq!(row.status, ApiStatus::Supported);
            let row = derive(module, "ScrollBar", Some("horizontal")).unwrap();
            assert_eq!(row.status, ApiStatus::Supported);
        }
    }

    /// `ScrollBar.vertical` attached is a `ScrollBar`, and a `ScrollBar` has
    /// a `vertical` of its own, a bool.
    #[test]
    fn a_path_goes_on_from_what_an_attached_property_holds() {
        for (module, ty, member) in [
            ("QtQuick.Controls", "ScrollBar", "vertical.policy"),
            ("QtQuick", "Drag", "hotSpot.x"),
        ] {
            let row = derive(module, ty, Some(member)).unwrap();
            assert_eq!(
                (row.status, row.kind),
                (ApiStatus::Supported, MemberKind::Property),
                "{ty}.{member}"
            );
        }
        assert!(derive("QtQuick.Controls", "ScrollBar", Some("vertical.nowhere")).is_none());
        assert!(derive("QtQuick", "Drag", Some("hotSpot.nowhere")).is_none());
    }

    #[test]
    fn a_runtime_loader_is_supported_in_the_module_qt_has_it_in() {
        for member in [None, Some("source")] {
            let row = derive("QtQuick3D.AssetUtils", "RuntimeLoader", member).unwrap();
            assert_eq!(
                (row.status, row.module.as_str()),
                (ApiStatus::Supported, "QtQuick3D.AssetUtils"),
                "{member:?}"
            );
        }
    }

    #[test]
    fn what_no_table_has_has_no_derived_status() {
        assert!(derive("QtQuick", "Nope", None).is_none());
        assert!(derive("QtQuick", "Nope", Some("width")).is_none());
        assert!(derive("QtQuick", "Rectangle", Some("colr")).is_none());
        assert!(derive("Nowhere", "Item", None).is_none());
    }

    /// No table lists them, so without an answer of its own `Item.destroy`
    /// would read as a misspelt name does.
    #[test]
    fn what_every_object_has_is_supported_and_says_so() {
        for (module, ty, member) in [
            ("QtQuick", "Item", "destroy"),
            ("QtQuick", "Rectangle", "toString"),
            ("QtQuick", "Rectangle", "hasOwnProperty"),
            ("QtQuick", "Keys", "destroy"),
            ("QtQuick", "Application", "destroy"),
            ("QtQuick", "font", "toString"),
            ("QtQuick.Controls", "Button", "contentItem.destroy"),
            ("QtQuick", "Text", "font.toString"),
            ("QtQml", "Qt", "toString"),
        ] {
            let row = derive(module, ty, Some(member))
                .unwrap_or_else(|| panic!("no answer for {ty}.{member}"));
            assert_eq!(row.status, ApiStatus::Supported, "{ty}.{member}");
            assert_eq!(
                row.reason.as_deref(),
                Some(ON_EVERY_OBJECT),
                "{ty}.{member}"
            );
        }
        let kind = derive("QtQuick", "Item", Some("destroy")).unwrap().kind;
        assert_eq!(kind, MemberKind::Method);
    }

    /// A method holds no value to go on from, whether the type lists it or
    /// every object has it. A signal is an object with members of its own.
    #[test]
    fn nothing_follows_a_method() {
        for (ty, member) in [
            ("Item", "destroy.nowhere"),
            ("Item", "toString.nowhere"),
            ("Item", "destroy.toString"),
            ("Item", "forceActiveFocus.nowhere"),
            ("Text", "font.toString.nowhere"),
        ] {
            let row = derive("QtQuick", ty, Some(member));
            assert!(row.is_none(), "{ty}.{member}: {row:?}");
        }
        for (ty, member) in [
            ("Item", "forceActiveFocus"),
            ("Text", "font.toString"),
            ("MouseArea", "clicked.connect"),
        ] {
            let row = derive("QtQuick", ty, Some(member));
            assert!(
                row.is_some_and(|row| row.status == ApiStatus::Supported),
                "{ty}.{member}"
            );
        }
    }

    /// Measured on Ljós: `typeof Qt.font({}).destroy` is `undefined`, and so
    /// are a locale's and `Qt`'s. (Qt has `Qt.destroy`, so with its table
    /// that one is a method Ljós lacks.)
    #[test]
    fn what_is_no_object_of_qml_s_has_no_destroy() {
        for (module, ty, member) in [
            ("QtQuick", "font", "destroy"),
            ("QtQuick", "Text", "font.destroy"),
            ("QtQml", "Locale", "destroy"),
            ("QtQml", "Qt", "destroy"),
        ] {
            let row = derive(module, ty, Some(member));
            assert!(
                row.is_none_or(|row| row.status == ApiStatus::Unsupported),
                "{ty}.{member}"
            );
        }
        assert!(derive("QtQuick", "Item", Some("destory")).is_none());
        assert!(derive("QtQuick", "Nope", Some("destroy")).is_none());
    }

    /// Measured on Ljós, as on Qt: a singleton's name stands for its one
    /// object, which has `destroy` though the type declares enums alone.
    #[test]
    fn a_singleton_of_enums_alone_has_destroy() {
        let own = Own::read(
            "\
module Shared
\tKinds Kinds
\tCodec Codec
\ttype Kinds Kinds
\t\tis singleton uncreatable
\t\tenum Kind Audio Video
\ttype Codec Codec
\t\tis uncreatable
\t\tenum Kind Audio Video
",
        );
        for (name, destroy) in [("Kinds", true), ("Codec", false)] {
            let has = own.has_unlisted_method(&own.types[name], "destroy");
            assert_eq!(has, destroy, "{name}");
        }
    }

    /// `Qt` is one object every script has and no module registers: its own
    /// table says what the engine puts on it.
    #[test]
    fn what_a_script_finds_on_qt_is_supported() {
        for (member, kind) in [
            ("color", MemberKind::Method),
            ("colorEqual", MemberKind::Method),
            ("callLater", MemberKind::Method),
            ("url", MemberKind::Method),
            ("application", MemberKind::Property),
            ("AlignLeft", MemberKind::Enum),
        ] {
            let row = derive("QtQml", "Qt", Some(member)).unwrap();
            assert_eq!(
                (row.status, row.kind),
                (ApiStatus::Supported, kind),
                "{member}"
            );
        }
        assert!(derive("QtQml", "Qt", Some("noSuchFunction")).is_none());
    }

    /// Ljós's table says `ComboBox.popup` holds a `QtObject`; Qt's says a
    /// `Popup`, and that is where the rest of the path is looked for.
    #[test]
    fn a_path_through_an_object_follows_the_type_qt_says_it_holds() {
        if !qt_types::test_has_qt_table(
            "a_path_through_an_object_follows_the_type_qt_says_it_holds",
        ) {
            return;
        }
        for member in ["popup.width", "popup.topMargin", "indicator.visible"] {
            let row = derive("QtQuick.Controls", "ComboBox", Some(member)).unwrap();
            assert_eq!(row.status, ApiStatus::Supported, "{member}");
        }
        assert!(derive("QtQuick.Controls", "ComboBox", Some("popup.widht")).is_none());
    }

    /// Only with Qt's table can a type or member Ljós lacks be told from a
    /// slip.
    #[test]
    fn what_qt_has_and_ljos_lacks_is_unsupported() {
        if !qt_types::test_has_qt_table("what_qt_has_and_ljos_lacks_is_unsupported") {
            return;
        }
        let missing = qt_types::modules()
            .into_iter()
            .filter(|m| !qt_types::module(m).is_some_and(|m| m.is_own))
            .flat_map(|m| {
                qt_types::native_types(m)
                    .into_iter()
                    .flatten()
                    .map(move |t| (m, t))
            })
            .find(|(m, t)| derive(m, t, None).is_some_and(|r| r.status == ApiStatus::Unsupported));
        let Some((module, name)) = missing else {
            return; // Ljós has everything of Qt's: nothing to find.
        };
        let row = derive(module, name, None).unwrap();
        assert_eq!(row.reason.as_deref(), Some(NOT_IN_TABLE));
    }

    #[test]
    fn the_ledger_wins_over_the_tables() {
        let ledger = Ledger::parse(
            "[[row]]\nmodule='QtQuick'\ntype='Rectangle'\nmember='color'\nkind='property'\n\
             status='dropped'\nreason='use palette'\n",
        )
        .unwrap();
        let row = status(Some(&ledger), "QtQuick", "Rectangle", Some("color")).unwrap();
        assert_eq!(row.status, ApiStatus::Dropped);
        // A row for a member says nothing of the type or of its other members.
        let row = status(Some(&ledger), "QtQuick", "Rectangle", None).unwrap();
        assert_eq!(row.status, ApiStatus::Supported);
        let row = status(Some(&ledger), "QtQuick", "Rectangle", Some("radius")).unwrap();
        assert_eq!(row.status, ApiStatus::Supported);
    }
}
