//! Explicit type registration ([`module!`](crate::module)) and the type
//! dump that feeds the compiler, the LSP and the API ledger.
//!
//! Registration is explicit, not `inventory` or linker sections (§5.5):
//! the application lists its modules, so what a static iOS binary contains
//! is what the source says.

use crate::collections::FxHashMap;
use alloc::string::String;
use alloc::string::ToString;
use alloc::vec;
use alloc::vec::Vec;
use core::fmt;

use serde::{Deserialize, Serialize};

use crate::atom::Atom;
use crate::meta::{MetaObject, MetaRef, PropertyAccess, PropertyFlags};
use crate::object::LjosType;
use crate::parts::{Part, RegisteredType};
use crate::types::TypeTag;

/// A module version (`2.15`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub struct Version {
    pub major: u32,
    pub minor: u32,
}

impl Version {
    pub const fn new(major: u32, minor: u32) -> Self {
        Version { major, minor }
    }

    /// Parses `"2.15"` or `"6"`.
    pub fn parse(s: &str) -> Option<Version> {
        let (major, minor) = s.trim().split_once('.').unwrap_or((s.trim(), "0"));
        Some(Version {
            major: major.parse().ok()?,
            minor: minor.parse().ok()?,
        })
    }
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}", self.major, self.minor)
    }
}

/// A native type as a module lists it: by name, with the way to its
/// description, which is made when something first asks for it.
#[derive(Clone, Copy, Debug)]
pub struct NativeType {
    name: &'static str,
    meta: fn() -> &'static MetaObject,
}

impl NativeType {
    pub const fn of<T: LjosType>() -> Self {
        NativeType {
            name: T::TYPE_NAME,
            meta: T::static_meta,
        }
    }

    /// The name the type is written by.
    pub const fn name(&self) -> &'static str {
        self.name
    }

    /// Its description, made now if nothing asked before.
    pub fn meta(&self) -> &'static MetaObject {
        (self.meta)()
    }
}

/// What [`module!`](crate::module) produces: one module version and the
/// native types it exports.
#[derive(Clone, Debug)]
pub struct ModuleDef {
    pub uri: &'static str,
    pub version: Version,
    pub types: Vec<NativeType>,
}

impl ModuleDef {
    /// `version` as written in `module!` (`2.15`). Panics on a malformed
    /// version, which is a typo in the source.
    pub fn new(uri: &'static str, version: &str, types: Vec<NativeType>) -> Self {
        let version = Version::parse(version)
            .unwrap_or_else(|| panic!("module! {uri}: bad version {version:?}"));
        ModuleDef {
            uri,
            version,
            types,
        }
    }
}

/// Lists the native types of a module version, for
/// [`Engine::register_module`](crate::Engine::register_module).
///
/// ```ignore
/// engine.register_module(ljos_engine::module!("QtQuick" 2.15 => [Item, Rectangle]));
/// ```
#[macro_export]
macro_rules! module {
    ($uri:literal $version:literal => [$($ty:ty),* $(,)?]) => {
        $crate::ModuleDef::new(
            $uri,
            stringify!($version),
            vec![$($crate::NativeType::of::<$ty>()),*],
        )
    };
}

#[derive(Clone, Debug)]
struct Entry {
    meta: Slot,
    /// The module version that introduced the type.
    since: Version,
    /// The parts ([`Part`]) that registered it, first first: a build that
    /// keeps the type keeps them. Empty for a type registered outside any
    /// part, which every build has.
    owners: Vec<&'static str>,
}

/// What a registered type is known by.
#[derive(Clone, Debug)]
pub(crate) enum Slot {
    Meta(MetaRef),
    /// A type written in Rust, by the way to its description. A device
    /// registers the engine's own types and uses a few of them, and the
    /// description of one is some kilobytes of heap.
    Native(fn() -> &'static MetaObject),
    /// A type written in QML whose description is made the first time it
    /// is looked up, from the library file of this key: a library
    /// registers many more types than a program uses.
    Qml(Atom),
}

impl Slot {
    /// The type's description, made now for a type written in Rust; `None`
    /// for one written in QML that has none yet, which takes the engine.
    fn meta(&self) -> Option<MetaRef> {
        match self {
            Slot::Meta(m) => Some(m.clone()),
            Slot::Native(meta) => Some(MetaRef::Static(meta())),
            Slot::Qml(_) => None,
        }
    }
}

#[derive(Clone, Debug, Default)]
struct Module {
    versions: Vec<Version>,
    types: FxHashMap<Atom, Entry>,
    order: Vec<Atom>,
}

/// Registered modules and their types.
#[derive(Debug, Default)]
pub struct Registry {
    modules: FxHashMap<Atom, Module>,
    order: Vec<Atom>,
    /// The part whose registration is running: what it registers is its.
    pub(crate) owner: Option<&'static str>,
    /// The parts registered, in the order they were.
    pub(crate) parts: Vec<&'static Part>,
}

impl Registry {
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers every type of `def` under its module and version. A type
    /// registered again (a later version re-exporting it) keeps its first
    /// version. None of them is described before it is looked up. A module
    /// with no types of its own is there too: it may only bring another's.
    pub fn register_module(&mut self, def: ModuleDef) {
        self.module(def.uri, def.version);
        for ty in def.types {
            let name = Atom::intern(ty.name);
            self.register_slot(def.uri, def.version, name, Slot::Native(ty.meta));
        }
    }

    /// Registers one type; QML-declared types come through here.
    pub fn register_type(&mut self, uri: &str, version: Version, meta: MetaRef) {
        let name = meta.name.clone();
        self.register_slot(uri, version, name, Slot::Meta(meta));
    }

    /// Registers `meta` under `name` rather than its own: a module that has
    /// a type of its own by the type's name exports the type under another
    /// (`Ljos.Controls`' `AbstractControl`, the template its styled
    /// `Control` is built on).
    pub fn register_type_as(&mut self, uri: &str, version: Version, name: &str, meta: MetaRef) {
        self.register_slot(uri, version, Atom::intern(name), Slot::Meta(meta));
    }

    /// Registers the type `name`, written in the library file `key`, to be
    /// described when it is first looked up.
    pub(crate) fn register_qml(&mut self, uri: &str, version: Version, name: &str, key: &str) {
        self.register_slot(
            uri,
            version,
            Atom::intern(name),
            Slot::Qml(Atom::intern(key)),
        );
    }

    /// The module `uri`, there from now on at `version` if it was not.
    fn module(&mut self, uri: &str, version: Version) -> &mut Module {
        let uri = Atom::intern(uri);
        let module = self.modules.entry(uri.clone()).or_insert_with(|| {
            self.order.push(uri);
            Module::default()
        });
        if !module.versions.contains(&version) {
            module.versions.push(version);
            module.versions.sort();
        }
        module
    }

    fn register_slot(&mut self, uri: &str, version: Version, name: Atom, meta: Slot) {
        let owner = self.owner;
        let module = self.module(uri, version);
        match module.types.get_mut(&name) {
            // Hot reload replaces a QML type's description in place. A part
            // that registers the type again (a style's file over the
            // controls') owns it too: which of them made the description a
            // program sees depends on the order they ran in.
            Some(e) => {
                e.meta = meta;
                if let Some(owner) = owner
                    && !e.owners.contains(&owner)
                {
                    e.owners.push(owner);
                }
            }
            None => {
                module.order.push(name.clone());
                module.types.insert(
                    name,
                    Entry {
                        meta,
                        since: version,
                        owners: owner.into_iter().collect(),
                    },
                );
            }
        }
    }

    /// Every type registered, in registration order, with the parts that
    /// own it. A type written in QML that is not described yet has no
    /// description here, only its file.
    pub(crate) fn registered(&self) -> Vec<RegisteredType> {
        let mut out = Vec::new();
        for uri in &self.order {
            let module = &self.modules[uri];
            for name in &module.order {
                let entry = &module.types[name];
                let file = match &entry.meta {
                    Slot::Qml(key) => Some(key.to_string()),
                    Slot::Meta(_) | Slot::Native(_) => None,
                };
                out.push(RegisteredType {
                    module: uri.to_string(),
                    name: name.to_string(),
                    owners: entry.owners.clone(),
                    meta: entry.meta.meta(),
                    file,
                });
            }
        }
        out
    }

    pub fn has_module(&self, uri: &str) -> bool {
        self.modules.contains_key(uri)
    }

    /// The type `name` of module `uri`, at any version. A QML type not yet
    /// described is not found here; the engine's lookups describe it.
    pub fn lookup(&self, uri: &str, name: &str) -> Option<MetaRef> {
        self.slot(uri, name)?.meta()
    }

    /// The type `name` in whichever module has it, first registered first.
    pub fn lookup_any(&self, name: &str) -> Option<MetaRef> {
        self.slot_any(name)?.meta()
    }

    /// The type `name` as an `import uri version` sees it: types added in
    /// a later version are hidden.
    pub fn lookup_versioned(&self, uri: &str, version: Version, name: &str) -> Option<MetaRef> {
        self.slot_versioned(uri, version, name)?.meta()
    }

    pub(crate) fn slot(&self, uri: &str, name: &str) -> Option<Slot> {
        crate::lookups::type_();
        Some(self.modules.get(uri)?.types.get(name)?.meta.clone())
    }

    pub(crate) fn slot_any(&self, name: &str) -> Option<Slot> {
        crate::lookups::type_();
        self.order
            .iter()
            .find_map(|uri| Some(self.modules.get(uri)?.types.get(name)?.meta.clone()))
    }

    pub(crate) fn slot_versioned(&self, uri: &str, version: Version, name: &str) -> Option<Slot> {
        crate::lookups::type_();
        let e = self.modules.get(uri)?.types.get(name)?;
        (e.since <= version).then(|| e.meta.clone())
    }

    /// Every library file whose types are not described yet.
    pub(crate) fn undescribed(&self) -> Vec<Atom> {
        let mut keys: Vec<Atom> = Vec::new();
        for uri in &self.order {
            for name in &self.modules[uri].order {
                if let Slot::Qml(key) = &self.modules[uri].types[name].meta
                    && !keys.contains(key)
                {
                    keys.push(key.clone());
                }
            }
        }
        keys
    }

    /// Gives every type written in `key` its description, or, with `None`
    /// (the file did not load), takes those types away.
    pub(crate) fn describe(&mut self, key: &str, meta: Option<&MetaRef>) {
        for module in self.modules.values_mut() {
            let names: Vec<Atom> = module
                .types
                .iter()
                .filter(|(_, e)| matches!(&e.meta, Slot::Qml(k) if k.as_str() == key))
                .map(|(n, _)| n.clone())
                .collect();
            for name in names {
                match meta {
                    Some(m) => {
                        if let Some(e) = module.types.get_mut(&name) {
                            e.meta = Slot::Meta(m.clone());
                        }
                    }
                    None => {
                        module.types.remove(&name);
                        module.order.retain(|n| *n != name);
                    }
                }
            }
        }
    }

    /// Everything registered, in registration order.
    pub fn dump(&self) -> TypeDump {
        let mut dump = TypeDump {
            format: TypeDump::FORMAT,
            unnamed: Vec::new(),
            modules: self
                .order
                .iter()
                .map(|uri| {
                    let m = &self.modules[uri];
                    ModuleDump {
                        uri: uri.to_string(),
                        versions: m.versions.iter().map(Version::to_string).collect(),
                        types: exact(m.order.iter().filter_map(|n| {
                            let meta = m.types[n].meta.meta()?;
                            let mut entry = type_entry(&meta, m.types[n].since);
                            // The name the module exports it by, which
                            // `register_type_as` makes another than its own.
                            entry.name = n.to_string();
                            Some(entry)
                        })),
                    }
                })
                .collect(),
        };
        let metas: Vec<MetaRef> = self
            .order
            .iter()
            .flat_map(|uri| {
                let m = &self.modules[uri];
                m.order.iter().filter_map(|n| m.types[n].meta.meta())
            })
            .collect();
        dump.unnamed = reached(&dump, &metas);
        dump
    }
}

/// The group and attached types `dump`'s types reach that no module
/// exports by a name of its own, each once.
fn reached(dump: &TypeDump, metas: &[MetaRef]) -> Vec<TypeEntry> {
    let mut seen: Vec<MetaRef> = Vec::new();
    let mut todo: Vec<MetaRef> = metas.to_vec();
    let mut out = Vec::new();
    while let Some(meta) = todo.pop() {
        let mut next: Vec<MetaRef> = meta
            .own_properties()
            .iter()
            .filter_map(|p| match p.access {
                PropertyAccess::Group { meta, .. } => Some(MetaRef::Static(meta)),
                _ => None,
            })
            .collect();
        next.extend(meta.attached.map(|f| f()));
        for m in next {
            if seen.iter().any(|s| MetaRef::ptr_eq(s, &m)) {
                continue;
            }
            seen.push(m.clone());
            let named = dump
                .modules
                .iter()
                .any(|md| md.types.iter().any(|t| t.name == m.name.as_str()));
            if !named {
                out.push(type_entry(&m, Version::default()));
            }
            todo.push(m);
        }
    }
    out.shrink_to_fit();
    out
}

/// What `items` gives, in a list with no room for more. A filtered iterator
/// does not say how many it has, so a list collected from one grows as it
/// is filled and may keep as much room again: over every type of a dump,
/// which lives as long as the type oracle made from it, that was a good
/// part of what the dump kept.
fn exact<T>(items: impl Iterator<Item = T>) -> Vec<T> {
    let mut all: Vec<T> = items.collect();
    all.shrink_to_fit();
    all
}

/// A property's type as the dump writes it: its name and what kind of
/// name that is, which the name alone does not say (`TransformOrigin` is
/// an enum, `border` a group, `Item` an object).
fn property_kind(ty: &TypeTag) -> PropertyKind {
    match ty {
        TypeTag::Object(_) => PropertyKind::Object,
        TypeTag::List(_) => PropertyKind::List,
        TypeTag::Enum(_) => PropertyKind::Enum,
        TypeTag::Flags(_) => PropertyKind::Flags,
        TypeTag::Group(_) => PropertyKind::Group,
        _ => PropertyKind::Value,
    }
}

impl PropertyEntry {
    /// The property's type, as the engine knows it; a `var` that a Rust
    /// type reads as data is a `var` here.
    pub fn type_tag(&self) -> TypeTag {
        let name = || Atom::intern(&self.ty);
        match self.kind {
            // A list a native type keeps says what it holds in `type`
            // alone, where a declared one writes `list<T>`.
            PropertyKind::List if self.ty != "list" && !self.ty.starts_with("list<") => {
                TypeTag::List(Some(name()))
            }
            PropertyKind::Value | PropertyKind::List => TypeTag::parse(&self.ty),
            PropertyKind::Object if self.ty == "QtObject" => TypeTag::Object(None),
            PropertyKind::Object => TypeTag::Object(Some(name())),
            PropertyKind::Enum => TypeTag::Enum(name()),
            PropertyKind::Flags => TypeTag::Flags(name()),
            PropertyKind::Group => TypeTag::Group(name()),
        }
    }
}

fn type_entry(meta: &MetaObject, since: Version) -> TypeEntry {
    let base_enums = meta.base.as_ref().map_or(0, |b| b.enums.len());
    TypeEntry {
        name: meta.name.to_string(),
        since: since.to_string(),
        base: meta.base.as_ref().map(|b| b.name.to_string()),
        base_module: meta
            .base
            .as_ref()
            .and_then(|b| b.module.as_ref().map(Atom::to_string)),
        singleton: false,
        singleton_file: false,
        enums: meta
            .enums
            .get(base_enums..)
            .unwrap_or_default()
            .iter()
            .map(|e| EnumEntry {
                name: e.name.to_string(),
                keys: e.keys.iter().map(|(k, v)| (k.to_string(), *v)).collect(),
            })
            .collect(),
        creatable: meta.create.is_some(),
        default_property: meta.default_property.as_ref().map(Atom::to_string),
        attached: meta.attached.map(|f| f().name.to_string()),
        properties: exact(
            meta.own_properties()
                .iter()
                .filter(|p| !matches!(p.access, PropertyAccess::Group { .. }))
                .map(|p| PropertyEntry {
                    name: p.name.to_string(),
                    ty: p
                        .holds
                        .as_ref()
                        .map_or_else(|| p.ty.name(), Atom::to_string),
                    kind: property_kind(&p.ty),
                    list: p.flags.contains(PropertyFlags::LIST),
                    readonly: p.flags.contains(PropertyFlags::READONLY),
                    is_final: p.flags.contains(PropertyFlags::FINAL),
                    sealed: p.flags.contains(PropertyFlags::SEALED),
                    required: p.flags.contains(PropertyFlags::REQUIRED),
                    constant: p.flags.contains(PropertyFlags::CONSTANT),
                    group: p.flags.contains(PropertyFlags::GROUP),
                    notify: p
                        .notify
                        .map(|s| meta.signals[s.0 as usize].name.to_string()),
                }),
        ),
        signals: exact(
            meta.own_signals()
                .iter()
                .filter(|s| s.notify_of.is_none())
                .map(|s| SignalEntry {
                    name: s.name.to_string(),
                    parameters: s
                        .params
                        .iter()
                        .map(|(n, t)| ParamEntry {
                            name: n.to_string(),
                            ty: t.name(),
                        })
                        .collect(),
                }),
        ),
        methods: meta
            .own_methods()
            .iter()
            .map(|m| MethodEntry {
                name: m.name.to_string(),
                parameters: m
                    .params
                    .iter()
                    .map(|(n, t)| ParamEntry {
                        name: n.to_string(),
                        ty: t.name(),
                    })
                    .collect(),
                return_type: m.ret.name(),
            })
            .collect(),
        block: meta.block.as_deref().map(|b| BlockEntry {
            category: b.category.clone(),
            summary: b.summary.clone(),
        }),
    }
}

/// The `ljostypes.json` shape: every registered type with its own members
/// (inherited ones are found through `base`), enough for a compiler to
/// check QML against the types without the program that registers them.
/// Group leaves are omitted; a group's type, and an attached type, that
/// no module exports is in `unnamed`.
///
/// A type's `signals` follow the same rule as its properties: its own,
/// with each argument's name and type, and what it inherits through
/// `base`. A property's change signal is not listed: it is implied by the
/// property's `notify`, and takes no arguments. [`TypeDump::signals_of`]
/// gives all of them for one type.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TypeDump {
    pub format: u32,
    pub modules: Vec<ModuleDump>,
    /// Types reachable only as a group or an attached type.
    #[serde(default)]
    pub unnamed: Vec<TypeEntry>,
}

impl TypeDump {
    /// 2 added what a compiler needs: property kinds, enums, singletons,
    /// bases' modules and the unnamed types.
    pub const FORMAT: u32 = 2;

    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).expect("type dump serialises")
    }

    /// Reads what [`to_json`](Self::to_json) wrote. `Err` for text that is
    /// not a dump, or one of a format this engine does not read.
    pub fn from_json(text: &str) -> Result<TypeDump, TypeDumpError> {
        let dump: TypeDump = serde_json::from_str(text)?;
        if dump.format != Self::FORMAT {
            return Err(TypeDumpError::Format { found: dump.format });
        }
        Ok(dump)
    }
}

/// The signals [`TypeDump::signals_of`] found for a type.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TypeSignals {
    /// Every signal the dump knows the type has, a derived type's before
    /// its base's: declared, and implied by a property's `notify`.
    pub signals: Vec<SignalEntry>,
    /// The base the dump does not describe, one of the toolkit's, and its
    /// module where the dump says it: that type's signals are the type's
    /// too, and the table of types has them.
    pub toolkit_base: Option<(Option<String>, String)>,
}

impl TypeEntry {
    /// The signals of the type itself: those it declares, and then the
    /// change signals its properties imply.
    pub fn own_signals(&self) -> impl Iterator<Item = SignalEntry> + '_ {
        let implied = self.properties.iter().filter_map(|p| {
            let name = p.notify.as_ref()?;
            let declared = self.signals.iter().any(|s| &s.name == name);
            (!declared).then(|| SignalEntry {
                name: name.clone(),
                parameters: Vec::new(),
            })
        });
        self.signals.iter().cloned().chain(implied)
    }
}

impl TypeDump {
    /// The type `name` of the module `uri`.
    pub fn type_entry(&self, uri: &str, name: &str) -> Option<&TypeEntry> {
        self.modules
            .iter()
            .filter(|m| m.uri == uri)
            .find_map(|m| m.types.iter().find(|t| t.name == name))
    }

    /// The base of `entry`, when this dump describes it, and its module
    /// (empty for an unnamed type).
    pub fn base_of(&self, entry: &TypeEntry) -> Option<(&str, &TypeEntry)> {
        let base = entry.base.as_ref()?;
        self.modules
            .iter()
            .filter(|m| entry.base_module.as_ref().is_none_or(|b| *b == m.uri))
            .find_map(|m| {
                let found = m.types.iter().find(|t| &t.name == base)?;
                Some((m.uri.as_str(), found))
            })
            .or_else(|| {
                let found = self.unnamed.iter().find(|t| &t.name == base)?;
                Some(("", found))
            })
    }

    /// Everything `onName:` may handle on the type `name` of the module
    /// `uri`, as far as the dump describes it; `None` for a type it does
    /// not have. A chain of bases that comes back to itself ends there.
    pub fn signals_of(&self, uri: &str, name: &str) -> Option<TypeSignals> {
        let mut entry = self.type_entry(uri, name)?;
        let mut seen = vec![entry];
        let mut signals: Vec<SignalEntry> = Vec::new();
        loop {
            for signal in entry.own_signals() {
                if !signals.iter().any(|s| s.name == signal.name) {
                    signals.push(signal);
                }
            }
            match self.base_of(entry) {
                Some((_, base)) if seen.iter().any(|s| core::ptr::eq(*s, base)) => {
                    return Some(TypeSignals {
                        signals,
                        toolkit_base: None,
                    });
                }
                Some((_, base)) => {
                    seen.push(base);
                    entry = base;
                }
                None => {
                    let toolkit_base = entry
                        .base
                        .clone()
                        .map(|base| (entry.base_module.clone(), base));
                    return Some(TypeSignals {
                        signals,
                        toolkit_base,
                    });
                }
            }
        }
    }
}

/// Why [`TypeDump::from_json`] read no dump.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum TypeDumpError {
    /// The text is not a type dump.
    #[error(transparent)]
    Json(#[from] serde_json::Error),
    /// A dump of another format: written by another version, to be
    /// written again.
    #[error(
        "type dump format {found} where {} is read; write it again",
        TypeDump::FORMAT
    )]
    Format { found: u32 },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModuleDump {
    pub uri: String,
    pub versions: Vec<String>,
    pub types: Vec<TypeEntry>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TypeEntry {
    pub name: String,
    pub since: String,
    pub base: Option<String>,
    /// The module that exports `base`; `None` for a base no module
    /// exports.
    #[serde(default)]
    pub base_module: Option<String>,
    /// Registered as one object: a file reads its members and makes none.
    #[serde(default)]
    pub singleton: bool,
    /// A library file that says `pragma Singleton`: one object as a
    /// native singleton is, written in QML, so a file that declares one
    /// is refused (Qt: "Composite Singleton Type … is not creatable"). A
    /// build reads only the dump, and nothing else tells it the file is
    /// one. Absent for every other type, so a dump without one reads and
    /// writes as format 2 always did.
    #[serde(default, skip_serializing_if = "core::ops::Not::not")]
    pub singleton_file: bool,
    /// This type's own enums.
    #[serde(default)]
    pub enums: Vec<EnumEntry>,
    pub creatable: bool,
    pub default_property: Option<String>,
    pub attached: Option<String>,
    pub properties: Vec<PropertyEntry>,
    pub signals: Vec<SignalEntry>,
    pub methods: Vec<MethodEntry>,
    /// Declared a functional block (`#[ljos(block)]`). Absent for every
    /// other type, so a dump without blocks reads and writes as format 2
    /// always did.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub block: Option<BlockEntry>,
}

/// What a type declared a functional block says of itself for a palette.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BlockEntry {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub category: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub summary: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PropertyEntry {
    pub name: String,
    #[serde(rename = "type")]
    pub ty: String,
    /// What `type` names; see [`PropertyEntry::type_tag`].
    #[serde(default)]
    pub kind: PropertyKind,
    /// A list property (`list<T>` or a native `LjosList`).
    #[serde(default)]
    pub list: bool,
    pub readonly: bool,
    #[serde(rename = "final")]
    pub is_final: bool,
    /// QML's `final`: no type deriving from this one may declare a member
    /// of its name. Unlike `final`, which every Rust property has.
    #[serde(default, skip_serializing_if = "core::ops::Not::not")]
    pub sealed: bool,
    pub required: bool,
    pub constant: bool,
    pub group: bool,
    pub notify: Option<String>,
}

/// What a property's type name names.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PropertyKind {
    /// A value type (`int`, `color`, `var`).
    #[default]
    Value,
    Object,
    List,
    Enum,
    Flags,
    Group,
}

/// One enum and its keys' numbers.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EnumEntry {
    pub name: String,
    pub keys: Vec<(String, i64)>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SignalEntry {
    pub name: String,
    pub parameters: Vec<ParamEntry>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MethodEntry {
    pub name: String,
    pub parameters: Vec<ParamEntry>,
    pub return_type: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ParamEntry {
    pub name: String,
    #[serde(rename = "type")]
    pub ty: String,
}

#[cfg(test)]
mod tests {
    use core::sync::atomic::{AtomicUsize, Ordering};

    use super::*;

    /// How often `Watched` was described: its description asks for its enums.
    static DESCRIBED: AtomicUsize = AtomicUsize::new(0);

    fn watched_enums() -> Vec<(&'static str, Vec<(&'static str, i64)>)> {
        DESCRIBED.fetch_add(1, Ordering::Relaxed);
        Vec::new()
    }

    #[derive(Debug, Default, crate::LjosObject)]
    #[ljos(module = "Test", name = "Watched", enums = watched_enums)]
    struct Watched {
        #[ljos(notify)]
        value: f64,
    }

    /// A device's heap held the description of every type of the engine's
    /// own modules, most of which its program never names (#1898).
    #[test]
    fn a_native_type_is_described_when_it_is_looked_up() {
        let engine = crate::Engine::new();
        engine.register_module(crate::module!("Test" 1.0 => [Watched]));
        engine.register_module(crate::module!("Test.Again" 1.0 => [Watched]));
        engine.register_open_body::<Watched>();
        assert!(engine.has_module("Test"));
        assert!(engine.lookup_type("Test", "Other").is_none());
        assert_eq!(DESCRIBED.load(Ordering::Relaxed), 0);

        let meta = engine.lookup_type("Test", "Watched").expect("registered");
        assert_eq!(meta.name, "Watched");
        assert!(meta.property_index("value").is_some());
        assert_eq!(DESCRIBED.load(Ordering::Relaxed), 1);

        // Another module that has it, and all that lists the types, give
        // the one description.
        let again = engine.lookup_type_any("Watched").expect("registered");
        assert!(MetaRef::ptr_eq(&meta, &again));
        assert!(engine.has_open_body(&meta));
        let dump = engine.type_dump();
        for uri in ["Test", "Test.Again"] {
            let entry = dump.type_entry(uri, "Watched").expect("listed");
            assert_eq!(entry.properties.len(), 1);
        }
        let listed = engine.registered_types();
        assert!(listed.iter().all(|t| t.meta.is_some()));
        assert_eq!(DESCRIBED.load(Ordering::Relaxed), 1);
    }

    #[test]
    fn a_type_has_its_own_implied_and_inherited_signals() {
        let dump = TypeDump::from_json(
            r#"{"format": 2, "modules": [{"uri": "M", "versions": ["1.0"], "types": [
              {"name": "Base", "since": "1.0", "base": "Item", "baseModule": "QtQuick",
               "creatable": true, "defaultProperty": null, "attached": null, "properties": [],
               "signals": [{"name": "opened", "parameters": [{"name": "url", "type": "url"}]}],
               "methods": []},
              {"name": "Top", "since": "1.0", "base": "Base", "baseModule": "M",
               "creatable": true, "defaultProperty": null, "attached": null,
               "properties": [{"name": "v", "type": "int", "readonly": false, "final": true,
                 "required": false, "constant": false, "group": false, "notify": "vChanged"}],
               "signals": [], "methods": []}]}]}"#,
        )
        .unwrap();
        let found = dump.signals_of("M", "Top").unwrap();
        let names: Vec<_> = found.signals.iter().map(|s| s.name.as_str()).collect();
        assert_eq!(names, ["vChanged", "opened"]);
        assert_eq!(found.signals[1].parameters[0].ty, "url");
        assert_eq!(
            found.toolkit_base,
            Some((Some("QtQuick".to_owned()), "Item".to_owned()))
        );
        assert!(dump.signals_of("M", "Nothing").is_none());
    }

    #[test]
    fn a_module_without_types_is_there() {
        let mut registry = Registry::default();
        registry.register_module(ModuleDef {
            uri: "Bringer",
            version: Version::new(1, 0),
            types: Vec::new(),
        });
        assert!(registry.has_module("Bringer"));
        assert!(!registry.has_module("Nothing"));
        assert!(registry.registered().is_empty());
    }

    #[test]
    fn versions_parse() {
        assert_eq!(Version::parse("2.15"), Some(Version::new(2, 15)));
        assert_eq!(Version::parse("6"), Some(Version::new(6, 0)));
        assert_eq!(Version::parse("x"), None);
        assert!(Version::new(2, 9) < Version::new(2, 15));
    }

    #[test]
    fn a_dump_of_another_format_says_to_write_it_again() {
        let text = r#"{"format": 1, "modules": []}"#;
        let e = TypeDump::from_json(text).unwrap_err();
        assert!(matches!(e, TypeDumpError::Format { found: 1 }), "{e:?}");
        assert_eq!(
            e.to_string(),
            "type dump format 1 where 2 is read; write it again"
        );
        let e = TypeDump::from_json("{").unwrap_err();
        assert!(matches!(e, TypeDumpError::Json(_)), "{e:?}");
    }
}
