//! The [`EngineOracle`]: what the compiler is told of the native types an
//! Engine registers, beside the table of types.

use std::collections::HashSet;
use std::sync::Arc;

use ljos_engine::{Engine, MetaObject, MetaRef, PropertyAccess, PropertyFlags, TypeTag};
#[cfg(feature = "dump")]
use ljos_engine::{TypeDump, TypeEntry};
use ljos_front::{
    AnyOracle, AnyType, Property as FrontProperty, QtType, QtTypeOracle, Special, TypeOracle,
};

/// A [`TypeOracle`] over the table of types plus native types the table
/// does not describe. An application's native types do not reach the
/// table (ARCHITECTURE.md D1), so a host that compiles QML naming them
/// has to say what they are itself: from the Engine that registers them
/// ([`from_engine`](Self::from_engine)), or from the type dump that Engine
/// wrote ([`from_dump`](Self::from_dump)), which a build script reads
/// without running the program. A type the table knows stays the
/// table's — its description is the fuller one (enum numbers, flags), and
/// an example that uses no backend compiles exactly as before.
#[derive(Clone)]
pub struct EngineOracle {
    /// The native types the table lacks, and the group and attached types
    /// reachable from them (with no module: reachable, not named).
    /// Shared: a project reloaded for a text clones the oracle, and the
    /// types never change once read.
    natives: Arc<[NativeType]>,
    /// Module URIs the program's set has a library for and has not
    /// loaded yet (docs/research/15-runtime-modules.md §4): the engine
    /// loads one when the compiled file is loaded, so the compiler takes
    /// the import as installed. Their types are the table's until then.
    loadable: Arc<[String]>,
}

/// One native type as the compiler asks about it, its bases' members
/// included.
#[derive(Clone, Debug, Default)]
struct NativeType {
    module: String,
    name: String,
    /// Registered as one object ([`Engine::register_singleton`]): a file
    /// reads its members, it does not make one.
    singleton: bool,
    /// A library file that says `pragma Singleton` (a style's `IOSTheme`,
    /// or one of an application's own library), as the dump's
    /// `singletonFile` says. Whether another type is a file the dump does
    /// not say, and none is taken for one.
    file: bool,
    /// A file may make one: it is not only a holder of enums.
    creatable: bool,
    /// Inherited first; a later one of a name shadows an earlier.
    properties: Vec<NativeProperty>,
    signals: Vec<(String, Vec<String>)>,
    /// Each method's name and the type it gives, as a type is written
    /// (`int`); inherited first.
    methods: Vec<(String, String)>,
    default_property: Option<String>,
    attached: Option<String>,
    /// Inherited first.
    enums: Vec<(String, Vec<(String, i64)>)>,
    /// Group and attached types reached through the type's toolkit bases,
    /// which no dump lists.
    reached: Vec<MetaRef>,
    /// A name written on it that it lacks is an error
    /// ([`TypeOracle::members_checked`]).
    checked: bool,
    /// The toolkit type it extends, where Qt's table describes that type:
    /// a group it has from there (`anchors`) is the table's.
    toolkit: Option<QtType>,
}

#[derive(Clone, Debug)]
struct NativeProperty {
    name: String,
    ty: TypeTag,
    list: bool,
    readonly: bool,
    required: bool,
    /// QML's `final` (`PropertyFlags::SEALED`), not the `FINAL` every Rust
    /// property has.
    sealed: bool,
    /// `undefined` resets it (`PropertyInfo::reset`).
    reset: bool,
}

impl NativeType {
    fn from_meta(meta: &MetaObject, module: String, singleton: bool) -> NativeType {
        NativeType {
            checked: !module.is_empty(),
            module,
            name: meta.name.to_string(),
            singleton,
            file: false,
            creatable: meta.create.is_some(),
            properties: meta
                .properties
                .iter()
                .map(|p| NativeProperty {
                    name: p.name.to_string(),
                    ty: p.ty.clone(),
                    list: p.is_list(),
                    readonly: p.is_readonly(),
                    required: p.flags.contains(PropertyFlags::REQUIRED),
                    sealed: p.flags.contains(PropertyFlags::SEALED),
                    reset: p.reset.is_some(),
                })
                .collect(),
            signals: meta
                .signals
                .iter()
                .map(|s| {
                    let params = s.params.iter().map(|(n, _)| n.to_string()).collect();
                    (s.name.to_string(), params)
                })
                .collect(),
            methods: meta
                .methods
                .iter()
                .map(|m| (m.name.to_string(), m.ret.name()))
                .collect(),
            default_property: meta.default_property().map(|a| a.to_string()),
            attached: meta.attached.map(|f| f().name.to_string()),
            enums: meta
                .enums
                .iter()
                .map(|e| {
                    let keys = e.keys.iter().map(|(k, v)| (k.to_string(), *v)).collect();
                    (e.name.to_string(), keys)
                })
                .collect(),
            reached: reaches(meta),
            toolkit: None,
        }
    }

    /// `entry` over its base `base`, as the Engine that wrote the dump
    /// would have flattened it.
    #[cfg(feature = "dump")]
    fn from_entry(entry: &TypeEntry, module: String, base: Option<NativeType>) -> NativeType {
        let mut ty = base.unwrap_or_default();
        ty.checked = !module.is_empty();
        ty.module = module;
        ty.name.clone_from(&entry.name);
        // A singleton file is one object as a native singleton is, so
        // `Theme.member` reads that object; `file` is what refuses a file
        // that declares one.
        ty.singleton = entry.singleton || entry.singleton_file;
        ty.file = entry.singleton_file;
        ty.creatable = entry.creatable;
        for p in &entry.properties {
            ty.properties.push(NativeProperty {
                name: p.name.clone(),
                ty: p.type_tag(),
                list: p.list,
                readonly: p.readonly,
                required: p.required,
                sealed: p.sealed,
                // The dump does not say which properties reset: a type
                // known only from it takes `undefined` nowhere.
                reset: false,
            });
        }
        // The dump leaves out the change signals the Engine makes for a
        // property; a handler of one is as good as any other. A property
        // may name a signal it inherits, whose arguments stay.
        for s in entry.own_signals() {
            let inherited = entry.signals.iter().all(|own| own.name != s.name)
                && ty.signals.iter().any(|(name, _)| *name == s.name);
            if !inherited {
                let params = s.parameters.iter().map(|p| p.name.clone()).collect();
                ty.signals.push((s.name.clone(), params));
            }
        }
        ty.methods.extend(
            entry
                .methods
                .iter()
                .map(|m| (m.name.clone(), m.return_type.clone())),
        );
        if entry.default_property.is_some() {
            ty.default_property.clone_from(&entry.default_property);
        }
        ty.attached.clone_from(&entry.attached);
        ty.enums
            .extend(entry.enums.iter().map(|e| (e.name.clone(), e.keys.clone())));
        ty
    }

    fn property(&self, name: &str) -> Option<&NativeProperty> {
        self.properties.iter().rev().find(|p| p.name == name)
    }

    fn signal(&self, name: &str) -> Option<&[String]> {
        self.signals
            .iter()
            .rev()
            .find(|(n, _)| n == name)
            .map(|(_, params)| params.as_slice())
    }

    fn enumeration(&self, name: &str) -> Option<&[(String, i64)]> {
        self.enums
            .iter()
            .rev()
            .find(|(n, _)| n == name)
            .map(|(_, keys)| keys.as_slice())
    }

    fn enum_key(&self, key: &str) -> Option<i64> {
        self.enums
            .iter()
            .rev()
            .find_map(|(_, keys)| keys.iter().find(|(k, _)| k == key).map(|(_, v)| *v))
    }
}

impl std::fmt::Debug for EngineOracle {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("EngineOracle")
            .field("natives", &self.natives.len())
            .field("loadable", &self.loadable.len())
            .finish()
    }
}

/// Whether the table has `uri`'s `name` as a type Ljós builds: one the
/// table describes only from Qt's is the registered type's, if the
/// program registers one.
fn built_in_table(qt: &QtTypeOracle, uri: &str, name: &str) -> bool {
    qt.module_type(uri, name).is_some_and(|ty| qt.is_built(ty))
}

impl EngineOracle {
    /// The table of types alone: with no example a render compiles
    /// exactly as it did before `--example` existed.
    #[cfg(feature = "dump")]
    pub fn table_only() -> Self {
        EngineOracle {
            natives: Arc::default(),
            loadable: Arc::default(),
        }
    }

    pub fn from_engine(engine: &Engine) -> Self {
        let qt = QtTypeOracle;
        let mut natives: Vec<NativeType> = Vec::new();
        for module in engine.type_dump().modules {
            for ty in &module.types {
                if built_in_table(&qt, &module.uri, &ty.name) {
                    continue;
                }
                if let Some(meta) = engine.lookup_type(&module.uri, &ty.name) {
                    // A library file that says `pragma Singleton` (a style's
                    // `IOSTheme`) is one object too, so `Theme.member` reads
                    // that object rather than an attached or static member
                    // of a type. The dump says so, as it does for a build
                    // that reads only the dump ([`from_dump`](Self::from_dump)).
                    let singleton = ty.singleton || ty.singleton_file;
                    let mut native = NativeType::from_meta(&meta, module.uri.clone(), singleton);
                    native.file = ty.singleton_file;
                    natives.push(native);
                }
            }
        }
        let mut oracle = Self::with_reached(natives, &table_reached(engine));
        oracle.loadable = engine
            .loadable_modules()
            .into_iter()
            .filter(|uri| !engine.has_module(uri))
            .collect();
        oracle
    }

    /// The native types `dump` describes ([`Engine::type_dump`], written
    /// by the program that registers them) that the table lacks. A base
    /// the dump does not have is one of the toolkit's, read from `engine`,
    /// an Engine with the standard modules. `Err` names a base neither has.
    #[cfg(feature = "dump")]
    pub fn from_dump(dump: &TypeDump, engine: &Engine) -> Result<Self, NativeTypeError> {
        let qt = QtTypeOracle;
        let mut natives: Vec<NativeType> = Vec::new();
        for module in &dump.modules {
            for ty in &module.types {
                if built_in_table(&qt, &module.uri, &ty.name) {
                    continue;
                }
                natives.push(flatten(dump, engine, ty, module.uri.clone(), 0)?);
            }
        }
        for ty in &dump.unnamed {
            natives.push(flatten(dump, engine, ty, String::new(), 0)?);
        }
        Ok(Self::with_reached(natives, &table_reached(engine)))
    }

    /// `natives` and the group and attached types reachable from them:
    /// a grouped property's type and an attached type are types the
    /// compiler is asked about too, and no module exports them by a name
    /// of their own. Those are checked as the application's types are,
    /// except the ones the table's types reach (`table`): a toolkit's
    /// group, as `anchors` of an application's `Item`, is left as the
    /// table's types are.
    fn with_reached(mut natives: Vec<NativeType>, table: &HashSet<String>) -> Self {
        let mut seen: Vec<MetaRef> = Vec::new();
        let mut i = 0;
        while i < natives.len() {
            for meta in std::mem::take(&mut natives[i].reached) {
                if seen.iter().any(|m| MetaRef::ptr_eq(m, &meta))
                    || natives.iter().any(|n| n.name == meta.name.as_str())
                {
                    continue;
                }
                seen.push(meta.clone());
                natives.push(NativeType::from_meta(&meta, String::new(), false));
            }
            i += 1;
        }
        for native in &mut natives {
            if native.module.is_empty() {
                native.checked = !table.contains(&native.name);
            }
        }
        EngineOracle {
            natives: natives.into(),
            loadable: Arc::default(),
        }
    }

    /// The module and name of every native type a file can write: what a
    /// reader that goes by the table of types alone has to be told besides,
    /// as a name of one of these modules is this type and none of the
    /// table's.
    pub fn named_types(&self) -> impl Iterator<Item = (&str, &str)> {
        self.natives
            .iter()
            .filter(|ty| !ty.module.is_empty())
            .map(|ty| (ty.module.as_str(), ty.name.as_str()))
    }

    fn is_loadable(&self, uri: &str) -> bool {
        self.loadable.iter().any(|u| u == uri)
    }

    fn native(&self, index: u32) -> &NativeType {
        &self.natives[index as usize]
    }

    fn named(&self, name: &str) -> Option<AnyType> {
        self.natives
            .iter()
            .position(|n| n.name == name)
            .map(|i| AnyType::Native(i as u32))
    }
}

/// The types of `meta`'s grouped properties, and the type it attaches.
fn reaches(meta: &MetaObject) -> Vec<MetaRef> {
    let mut reached: Vec<MetaRef> = meta
        .properties
        .iter()
        .filter_map(|p| match p.access {
            PropertyAccess::Group { meta, .. } => Some(MetaRef::Static(meta)),
            _ => None,
        })
        .collect();
    reached.extend(meta.attached.map(|f| f()));
    reached
}

/// The names of the group and attached types the table's types reach
/// in `engine`, however deep: the toolkit's, which the table describes
/// only in part.
fn table_reached(engine: &Engine) -> HashSet<String> {
    let qt = QtTypeOracle;
    let mut todo: Vec<MetaRef> = engine
        .type_dump()
        .modules
        .iter()
        .flat_map(|module| {
            module
                .types
                .iter()
                .filter(|ty| qt.module_type(&module.uri, &ty.name).is_some())
                .filter_map(|ty| engine.lookup_type(&module.uri, &ty.name))
        })
        .collect();
    let mut names = HashSet::new();
    while let Some(meta) = todo.pop() {
        for next in reaches(&meta) {
            if names.insert(next.name.to_string()) {
                todo.push(next);
            }
        }
    }
    names
}

/// Why [`EngineOracle::from_dump`] cannot describe a type of the dump.
#[cfg(feature = "dump")]
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum NativeTypeError {
    /// The type's chain of bases comes back to itself, or is deeper than
    /// any program registers.
    #[error("the bases of {name} loop")]
    BasesLoop { name: String },
    /// The type's base is neither in the dump nor a toolkit type.
    #[error("{name}: its base {base} is neither in the type dump nor one of the toolkit's types")]
    UnknownBase { name: String, base: String },
}

/// How deep a dump's chain of bases is followed before it is taken to
/// loop.
#[cfg(feature = "dump")]
const BASE_DEPTH: usize = 64;

/// `entry` with its bases' members: a base the dump has, or one the
/// toolkit registers on `engine`.
#[cfg(feature = "dump")]
fn flatten(
    dump: &TypeDump,
    engine: &Engine,
    entry: &TypeEntry,
    module: String,
    depth: usize,
) -> Result<NativeType, NativeTypeError> {
    if depth > BASE_DEPTH {
        return Err(NativeTypeError::BasesLoop {
            name: entry.name.clone(),
        });
    }
    let Some(base) = &entry.base else {
        return Ok(NativeType::from_entry(entry, module, None));
    };
    let in_dump = dump
        .modules
        .iter()
        .filter(|m| entry.base_module.as_ref().is_none_or(|b| *b == m.uri))
        .find_map(|m| Some((m.uri.clone(), m.types.iter().find(|t| &t.name == base)?)))
        .or_else(|| {
            let t = dump.unnamed.iter().find(|t| &t.name == base)?;
            Some((String::new(), t))
        });
    let base = match in_dump {
        Some((uri, t)) => flatten(dump, engine, t, uri, depth + 1)?,
        None => {
            let meta = match &entry.base_module {
                Some(uri) => engine.lookup_type(uri, base),
                None => engine.lookup_type_any(base),
            }
            .ok_or_else(|| NativeTypeError::UnknownBase {
                name: entry.name.clone(),
                base: base.clone(),
            })?;
            let mut base = NativeType::from_meta(&meta, String::new(), false);
            base.toolkit = entry
                .base_module
                .as_deref()
                .and_then(|uri| QtTypeOracle.module_type(uri, &meta.name));
            base
        }
    };
    Ok(NativeType::from_entry(entry, module, Some(base)))
}

impl From<EngineOracle> for AnyOracle {
    fn from(oracle: EngineOracle) -> Self {
        AnyOracle::new(oracle)
    }
}

impl From<&EngineOracle> for AnyOracle {
    fn from(oracle: &EngineOracle) -> Self {
        AnyOracle::new(oracle.clone())
    }
}

impl TypeOracle for EngineOracle {
    type Type = AnyType;

    fn has_module(&self, uri: &str) -> bool {
        QtTypeOracle.has_module(uri)
            || self.natives.iter().any(|n| n.module == uri)
            || self.is_loadable(uri)
    }

    fn module_type(&self, uri: &str, name: &str) -> Option<AnyType> {
        let qt = QtTypeOracle.module_type(uri, name);
        if let Some(ty) = qt
            && QtTypeOracle.is_built(ty)
        {
            return Some(AnyType::Qt(ty));
        }
        // A type of Qt's that Ljós does not build itself, which a module
        // the program registers has (an opt-in module, as QtWebEngine).
        self.natives
            .iter()
            .position(|n| n.module == uri && n.name == name)
            .map(|i| AnyType::Native(i as u32))
            .or(qt.map(AnyType::Qt))
    }

    fn type_names(&self, uri: &str) -> Vec<String> {
        let mut names = QtTypeOracle.type_names(uri);
        let registered = self.natives.iter().filter(|n| n.module == uri);
        names.extend(registered.map(|n| n.name.clone()));
        names
    }

    /// A type only the program registers under the module is that module's.
    fn only_brings(&self, uri: &str, name: &str) -> bool {
        QtTypeOracle.only_brings(uri, name)
    }

    fn name(&self, ty: AnyType) -> &str {
        match ty {
            AnyType::Qt(ty) => QtTypeOracle.name(ty),
            AnyType::Native(i) => &self.native(i).name,
        }
    }

    fn special(&self, ty: AnyType) -> Option<Special> {
        match ty {
            AnyType::Qt(ty) => QtTypeOracle.special(ty),
            AnyType::Native(_) => None,
        }
    }

    fn is_singleton(&self, ty: AnyType) -> bool {
        match ty {
            AnyType::Qt(ty) => QtTypeOracle.is_singleton(ty),
            AnyType::Native(i) => self.native(i).singleton,
        }
    }

    fn is_creatable(&self, ty: AnyType) -> bool {
        match ty {
            AnyType::Qt(ty) => QtTypeOracle.is_creatable(ty),
            AnyType::Native(i) => self.native(i).creatable,
        }
    }

    /// A native type is taken for a file only when it is a library's
    /// singleton file; the engine is not asked about other files.
    fn is_file(&self, ty: AnyType) -> bool {
        match ty {
            AnyType::Qt(ty) => QtTypeOracle.is_file(ty),
            AnyType::Native(i) => self.native(i).file,
        }
    }

    fn property(&self, ty: AnyType, name: &str) -> Option<FrontProperty<AnyType>> {
        match ty {
            AnyType::Qt(ty) => QtTypeOracle
                .property(ty, name)
                .map(|property| property.map(AnyType::Qt)),
            AnyType::Native(i) => {
                let native = self.native(i);
                let info = native.property(name)?;
                // A group the toolkit type has, as the table has it.
                if let (TypeTag::Group(n), Some(qt)) = (&info.ty, native.toolkit)
                    && self
                        .named(n.as_str())
                        .is_none_or(|g| !self.members_checked(g))
                    && let Some(p) = QtTypeOracle.property(qt, name)
                {
                    return Some(p.map(AnyType::Qt));
                }
                Some(FrontProperty {
                    is_component: matches!(&info.ty, TypeTag::Object(Some(n)) if n.as_str() == "Component"),
                    is_url: info.ty == TypeTag::Url,
                    is_text: info.ty == TypeTag::String,
                    is_script: false,
                    takes_key: info.ty == TypeTag::Int && !info.list,
                    is_list: info.list || matches!(info.ty, TypeTag::List(_)),
                    is_readonly: info.readonly,
                    is_final: info.sealed,
                    has_reset: info.reset,
                    value: match &info.ty {
                        TypeTag::Group(n) | TypeTag::Object(Some(n)) | TypeTag::List(Some(n)) => {
                            self.named(n.as_str())
                        }
                        // What a file may give a member of it is the
                        // table's to say (`title.pixelSize`).
                        ty => ty
                            .members_module()
                            .and_then(|uri| QtTypeOracle.module_type(uri, &ty.name()))
                            .map(AnyType::Qt),
                    },
                })
            }
        }
    }

    fn signal(&self, ty: AnyType, name: &str) -> Option<Vec<String>> {
        match ty {
            AnyType::Qt(ty) => QtTypeOracle.signal(ty, name),
            AnyType::Native(i) => self.native(i).signal(name).map(<[String]>::to_vec),
        }
    }

    // A native type of the engine's table is flat (its bases' members are
    // its own) and names its signals' arguments without types: the
    // checker takes it as built on nothing and its arguments as unknown.
    fn prototype(&self, ty: AnyType) -> Option<AnyType> {
        match ty {
            AnyType::Qt(ty) => QtTypeOracle.prototype(ty).map(AnyType::Qt),
            AnyType::Native(_) => None,
        }
    }

    fn template(&self, ty: AnyType) -> Option<AnyType> {
        match ty {
            AnyType::Qt(ty) => QtTypeOracle.template(ty).map(AnyType::Qt),
            AnyType::Native(_) => None,
        }
    }

    fn toolkit_base(&self, ty: AnyType) -> Option<AnyType> {
        match ty {
            AnyType::Qt(_) => None,
            AnyType::Native(i) => self.native(i).toolkit.map(AnyType::Qt),
        }
    }

    fn type_of_class(&self, class: &str) -> Option<AnyType> {
        QtTypeOracle.type_of_class(class).map(AnyType::Qt)
    }

    fn signal_types(&self, ty: AnyType, name: &str) -> Option<Vec<String>> {
        match ty {
            AnyType::Qt(ty) => QtTypeOracle.signal_types(ty, name),
            AnyType::Native(_) => None,
        }
    }

    fn is_value(&self, ty: AnyType) -> bool {
        match ty {
            AnyType::Qt(ty) => QtTypeOracle.is_value(ty),
            AnyType::Native(_) => false,
        }
    }

    fn has_method(&self, ty: AnyType, name: &str) -> bool {
        match ty {
            AnyType::Qt(ty) => QtTypeOracle.has_method(ty, name),
            AnyType::Native(i) => self.native(i).methods.iter().any(|(m, _)| m == name),
        }
    }

    fn method_returns(&self, ty: AnyType, name: &str) -> Option<String> {
        match ty {
            AnyType::Qt(ty) => QtTypeOracle.method_returns(ty, name),
            // DECISION: a method that gives nothing stays `unknown`, as the
            // checker has no written name for `void`.
            AnyType::Native(i) => self
                .native(i)
                .methods
                .iter()
                .rev()
                .find(|(m, _)| m == name)
                .map(|(_, returns)| returns)
                .filter(|returns| *returns != "void")
                .cloned(),
        }
    }

    fn default_property(&self, ty: AnyType) -> Option<&str> {
        match ty {
            AnyType::Qt(ty) => QtTypeOracle.default_property(ty),
            AnyType::Native(i) => self.native(i).default_property.as_deref(),
        }
    }

    fn attached(&self, ty: AnyType) -> Option<AnyType> {
        match ty {
            AnyType::Qt(ty) => QtTypeOracle.attached(ty).map(AnyType::Qt),
            AnyType::Native(i) => self.named(self.native(i).attached.as_deref()?),
        }
    }

    fn attaches_nothing(&self, ty: AnyType) -> bool {
        match ty {
            AnyType::Qt(ty) => QtTypeOracle.attaches_nothing(ty),
            AnyType::Native(i) => self.native(i).attached.is_none(),
        }
    }

    fn has_enum_key(&self, ty: AnyType, scope: Option<&str>, key: &str) -> bool {
        match ty {
            AnyType::Qt(ty) => QtTypeOracle.has_enum_key(ty, scope, key),
            AnyType::Native(i) => match scope {
                Some(scope) => self
                    .native(i)
                    .enumeration(scope)
                    .is_some_and(|keys| keys.iter().any(|(k, _)| k == key)),
                None => self.native(i).enum_key(key).is_some(),
            },
        }
    }

    fn has_enum(&self, ty: AnyType, name: &str) -> bool {
        match ty {
            AnyType::Qt(ty) => QtTypeOracle.has_enum(ty, name),
            AnyType::Native(i) => self.native(i).enumeration(name).is_some(),
        }
    }

    fn enum_home(&self, ty: AnyType, name: &str) -> Option<AnyType> {
        match ty {
            AnyType::Qt(ty) => QtTypeOracle.enum_home(ty, name).map(AnyType::Qt),
            // A native type is no other's base here: what it has, it has.
            AnyType::Native(i) => self.native(i).enumeration(name).is_some().then_some(ty),
        }
    }

    fn enum_is_flags(&self, ty: AnyType, name: &str) -> bool {
        match ty {
            AnyType::Qt(ty) => QtTypeOracle.enum_is_flags(ty, name),
            // What a property of the type says it holds; a type that only
            // has the enum may hold several keys, as the trait allows.
            AnyType::Native(i) => !self
                .native(i)
                .properties
                .iter()
                .any(|p| matches!(&p.ty, TypeTag::Enum(n) if n.as_str() == name)),
        }
    }

    fn plain_enum_keys(&self, ty: AnyType, name: &str) -> Option<Vec<String>> {
        match ty {
            AnyType::Qt(ty) => QtTypeOracle.plain_enum_keys(ty, name),
            AnyType::Native(i) => {
                if self.enum_is_flags(ty, name) {
                    return None;
                }
                let keys = self.native(i).enumeration(name)?;
                Some(keys.iter().map(|(key, _)| key.to_string()).collect())
            }
        }
    }

    fn required(&self, ty: AnyType) -> Vec<String> {
        match ty {
            AnyType::Qt(ty) => QtTypeOracle.required(ty),
            AnyType::Native(i) => {
                let mut required: Vec<String> = Vec::new();
                for p in &self.native(i).properties {
                    if p.required && !required.contains(&p.name) {
                        required.push(p.name.clone());
                    }
                }
                required
            }
        }
    }

    fn is_member_name(&self, name: &str) -> bool {
        QtTypeOracle.is_member_name(name) || self.natives.iter().any(|n| n.property(name).is_some())
    }

    fn property_type(&self, ty: AnyType, name: &str) -> Option<String> {
        match ty {
            AnyType::Qt(ty) => QtTypeOracle.property_type(ty, name),
            AnyType::Native(i) => self.native(i).property(name).map(|p| p.ty.name()),
        }
    }

    fn enum_value(&self, ty: AnyType, scope: Option<&str>, key: &str) -> Option<i64> {
        match ty {
            AnyType::Qt(ty) => QtTypeOracle.enum_value(ty, scope, key),
            AnyType::Native(i) => match scope {
                Some(scope) => self
                    .native(i)
                    .enumeration(scope)?
                    .iter()
                    .find(|(k, _)| k == key)
                    .map(|(_, v)| *v),
                None => self.native(i).enum_key(key),
            },
        }
    }

    fn module(&self, ty: AnyType) -> Option<String> {
        match ty {
            AnyType::Qt(ty) => QtTypeOracle.module(ty),
            AnyType::Native(i) => {
                let module = &self.native(i).module;
                (!module.is_empty()).then(|| module.clone())
            }
        }
    }

    fn members_known(&self, ty: AnyType) -> bool {
        match ty {
            AnyType::Qt(ty) => QtTypeOracle.members_known(ty),
            AnyType::Native(_) => true,
        }
    }

    fn members_checked(&self, ty: AnyType) -> bool {
        // A native type's members are what it registered, and the Engine
        // makes none at run time: a name it lacks is a mistake in the file.
        // So are those of the group and attached types it reaches; one the
        // table's types reach too is the toolkit's, and is left as the
        // table's types are.
        match ty {
            AnyType::Qt(ty) => QtTypeOracle.members_checked(ty),
            AnyType::Native(i) => self.native(i).checked,
        }
    }

    fn members_complete(&self, ty: AnyType) -> bool {
        match ty {
            AnyType::Qt(ty) => QtTypeOracle.members_complete(ty),
            AnyType::Native(_) => self.members_checked(ty),
        }
    }

    fn members_warned(&self, ty: AnyType) -> bool {
        match ty {
            AnyType::Qt(ty) => QtTypeOracle.members_warned(ty),
            AnyType::Native(_) => false,
        }
    }

    fn is_unlisted(&self, ty: AnyType) -> bool {
        match ty {
            AnyType::Qt(ty) => QtTypeOracle.is_unlisted(ty),
            AnyType::Native(_) => false,
        }
    }

    fn reads_checked(&self, ty: AnyType) -> bool {
        match ty {
            AnyType::Qt(ty) => QtTypeOracle.reads_checked(ty),
            AnyType::Native(_) => self.members_checked(ty),
        }
    }

    fn adds_member(&self, ty: AnyType, name: &str) -> bool {
        match ty {
            AnyType::Qt(ty) => QtTypeOracle.adds_member(ty, name),
            AnyType::Native(_) => false,
        }
    }

    fn additions(&self, ty: AnyType) -> Vec<AnyType> {
        match ty {
            AnyType::Qt(ty) => QtTypeOracle
                .additions(ty)
                .into_iter()
                .map(AnyType::Qt)
                .collect(),
            AnyType::Native(_) => Vec::new(),
        }
    }

    fn unknown_type_note(&self, name: &str) -> Option<&'static str> {
        QtTypeOracle.unknown_type_note(name)
    }

    fn stands_in(&self, uri: &str) -> bool {
        // An application that registers types of the module has those
        // types (`is_built`); the rest still stand in. One the set has a
        // library for is the module itself, once loaded.
        QtTypeOracle.stands_in(uri) && !self.is_loadable(uri)
    }

    fn stands_in_as_item(&self, name: &str) -> bool {
        QtTypeOracle.stands_in_as_item(name)
    }

    fn builds_part_of(&self, uri: &str) -> bool {
        // A module the program registers types of is built that far.
        QtTypeOracle.builds_part_of(uri)
            || self.natives.iter().any(|n| n.module == uri)
            || self.is_loadable(uri)
    }

    fn has_below(&self, uri: &str, name: &str) -> Option<&str> {
        QtTypeOracle.has_below(uri, name)
    }

    fn is_built(&self, ty: AnyType) -> bool {
        match ty {
            AnyType::Qt(ty) => QtTypeOracle.is_built(ty),
            AnyType::Native(_) => true,
        }
    }

    fn holds_object(&self, ty: AnyType, name: &str) -> bool {
        match ty {
            AnyType::Qt(ty) => QtTypeOracle.holds_object(ty, name),
            AnyType::Native(i) => self
                .native(i)
                .property(name)
                .is_some_and(|p| matches!(p.ty, TypeTag::Object(_))),
        }
    }

    fn always_holds(&self, ty: AnyType, name: &str) -> bool {
        match ty {
            AnyType::Qt(ty) => QtTypeOracle.always_holds(ty, name),
            AnyType::Native(_) => ljos_front::always_holds_as_described(self, ty, name),
        }
    }

    fn class_name(&self, ty: AnyType) -> Option<&str> {
        match ty {
            AnyType::Qt(ty) => QtTypeOracle.class_name(ty),
            AnyType::Native(_) => None,
        }
    }
}
