//! Type descriptions: [`MetaObject`] and what it is built from.
//!
//! A `MetaObject` describes one QML type: its properties, signals and
//! methods, its base, default property and attached type. Native types get
//! a `'static` one from `#[derive(LjosObject)]`; types declared in QML get
//! one behind an `Arc`, because hot reload replaces them (§5.5). Both are
//! held as a [`MetaRef`].
//!
//! # Flattened tables
//!
//! Each table holds the inherited entries first, then the type's own. A
//! [`PropIndex`] therefore means the same property in a type and in every
//! type derived from it, which is what lets a typed handle such as
//! `Rectangle::RADIUS` be a compile-time constant and lets the compiler
//! resolve `final` properties to an index ahead of time. Grouped properties
//! are flattened too: `border.width` is an entry of `Rectangle` itself.
//! A property or signal entry is shared, behind an `Arc`, by every type
//! that inherits it; a type copies the entry only to change it.
//! Name lookup goes through a per-meta map, built the first time a name is
//! looked up.

#[cfg(not(feature = "std"))]
crate::float::float_methods!();
use alloc::borrow::{Cow, ToOwned};
use alloc::boxed::Box;
use alloc::format;
use alloc::string::{String, ToString};
use alloc::sync::Arc;
use alloc::vec::Vec;
use core::any::{Any, TypeId};
use core::fmt;
use core::marker::PhantomData;
use core::ops::Deref;

use ljos_runtime::sync::{Lock, OnceLock};

use crate::collections::{FxHashMap, FxHashSet};

use crate::atom::Atom;
use crate::cx::Cx;
use crate::error::EngineError;
use crate::ids::{MethodIndex, PropIndex, SignalIndex};
use crate::object::{LjosObject, LjosType, TypeKey};
use crate::types::{ConvertError, TypeTag};
use crate::value::Value;

/// A shared reference to a type description: `'static` for native types,
/// reference-counted for types declared in QML.
#[derive(Clone)]
pub enum MetaRef {
    Static(&'static MetaObject),
    Shared(Arc<MetaObject>),
}

impl MetaRef {
    /// Whether both refer to the same description.
    pub fn ptr_eq(a: &MetaRef, b: &MetaRef) -> bool {
        core::ptr::eq::<MetaObject>(&**a, &**b)
    }

    /// The identity used as an attached-type key.
    pub fn type_id(&self) -> AttachedTypeId {
        self.attached_id()
    }
}

impl Deref for MetaRef {
    type Target = MetaObject;
    fn deref(&self) -> &MetaObject {
        match self {
            MetaRef::Static(m) => m,
            MetaRef::Shared(m) => m,
        }
    }
}

impl From<&'static MetaObject> for MetaRef {
    fn from(m: &'static MetaObject) -> Self {
        MetaRef::Static(m)
    }
}

impl fmt::Debug for MetaRef {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "MetaRef({})", self.name)
    }
}

/// Identifies an attaching type (`Keys`, `Layout`) by its description.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct AttachedTypeId(pub usize);

bitflags::bitflags! {
    /// Per-property flags.
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
    pub struct PropertyFlags: u16 {
        /// Not writable from QML or JS. Native code may still write it.
        const READONLY = 1 << 0;
        /// Cannot be shadowed; the compiler may resolve it statically.
        /// Every property declared in Rust is final.
        const FINAL = 1 << 1;
        /// Must be set by whoever creates the object.
        const REQUIRED = 1 << 2;
        /// The type's default property.
        const DEFAULT = 1 << 3;
        /// Never changes after creation.
        const CONSTANT = 1 << 4;
        /// The root of a grouped property (`border` of `border.width`).
        const GROUP = 1 << 5;
        /// A QML `list<T>` property: read as `Value::List`, filled through
        /// [`Engine::list_append`](crate::Engine::list_append).
        const LIST = 1 << 6;
        /// A list a `.ljos` file declares, whoever makes the object that has
        /// it: Ljós's API has no `null`, so a value that is no object, given
        /// as the whole of a list of objects, is refused, where it makes a
        /// list of `null` of one a `.qml` file declares.
        const LJOS_LIST = 1 << 12;
        /// A `property alias`: reads, writes and bindings go to the target
        /// the object creator sets with
        /// [`Engine::set_alias`](crate::Engine::set_alias).
        const ALIAS = 1 << 7;
        /// No type deriving from the declaring one may declare a member of
        /// its name: QML's `final`, which a QML file writes `final
        /// property` and a native type marks `#[ljos(sealed)]`. Unlike
        /// [`FINAL`](Self::FINAL), which every Rust property has, it is
        /// what the front end refuses an override of.
        const SEALED = 1 << 8;
        /// A list its type works out (`visibleChildren`): nobody puts
        /// anything in it or takes anything out, a script that assigns it
        /// another list included, and a file that gives it objects is told.
        const FIXED = 1 << 9;
        /// A list of the objects whose visual parent the owner is
        /// (`Item.children`): it follows the tree and does not make it, so
        /// a raw write of it takes no other object. Whoever walks the tree
        /// down such a list then walks the engine's tree, which has no
        /// ring ([`Engine::set_visual_parent`](crate::Engine::set_visual_parent)).
        const PLACED = 1 << 10;
        /// A list with an append hook that a script may give another entry
        /// in the place of one (`contentData[0] = item` of a pane), which it
        /// may not in one without the flag (`Item.data`). A list with no
        /// hook always may ([`Engine::list_replace`](crate::Engine::list_replace)).
        const REPLACES = 1 << 11;
        /// A native list that holds a `null` it is given (`Item.states`),
        /// and one in the place of an object it cannot hold, where any
        /// other native list leaves both out. Whoever walks such a list
        /// steps over its nulls, as [`LjosList::iter`](crate::LjosList::iter)
        /// does.
        const NULLS = 1 << 13;
        /// A list whose append hook is given objects of any type and puts
        /// those the list does not hold elsewhere (`Router.routes`, which
        /// makes what is no `Route` the router's own child).
        const TAKES_ANY = 1 << 14;
        /// Found on its object alone (`model.row`), and not by its bare
        /// name where the object is a context's.
        const MEMBER_ONLY = 1 << 15;
    }
}

/// Reads a native field. The argument is the struct that declares it.
pub type Getter = fn(&dyn LjosObject) -> Value;
/// Writes a native field. The argument is the struct that declares it.
pub type Setter = fn(&mut dyn LjosObject, &Value) -> Result<(), ConvertError>;
/// Decides what a write to a native field stores, before it is stored or
/// heard: `Some` is the value to store (the one written, or a corrected
/// one), `None` refuses the write. It sees every write, one of the value
/// the field already holds too. The value is already of the property's
/// type.
#[derive(Clone, Copy, Debug)]
pub enum WriteFilter {
    /// Gets the struct that declares the field (`fn(&self, T)`).
    Native(fn(&dyn LjosObject, &Value) -> Result<Option<Value>, ConvertError>),
    /// Gets the engine and the object (`fn(cx: &Cx, T)`), and runs with
    /// nothing borrowed, so it may read and write the object's other
    /// properties, as a WRITE function in Qt may. What it writes goes
    /// through their own filters and is heard before the write that ran
    /// it is stored. A write of the property it filters is refused
    /// ([`EngineError::WriteInOwnSetter`]); its reads are not tracked.
    Cx(CxWrite),
    /// Ignores a NaN, as the setters of an item's geometry do in Qt. On its
    /// own and not a [`WriteFilter::Native`] so that these properties, the
    /// ones written the most, keep the short ways of a property with no
    /// filter for every other number.
    NotNaN,
}
/// A [`WriteFilter::Cx`] setter.
pub type CxWrite = fn(&Cx<'_>, &Value) -> Result<Option<Value>, ConvertError>;
/// Told that the property (its index on `cx.this`) was just given a value,
/// a binding or an override ([`MetaBuilder::given`]). It runs with nothing
/// borrowed and its reads are not tracked.
pub type GivenHook = fn(&Cx<'_>, PropIndex);
/// Told that the property (its index on `cx.this`) changed, or may have:
/// its binding may come out otherwise ([`MetaBuilder::change`]). It runs
/// with nothing borrowed and its reads are not tracked.
pub type ChangeHook = fn(&Cx<'_>, PropIndex);
/// Gets the group struct (`Border`) from the struct that holds it.
pub type GroupGet = fn(&dyn LjosObject) -> &dyn LjosObject;
/// Mutable [`GroupGet`].
pub type GroupGetMut = fn(&mut dyn LjosObject) -> &mut dyn LjosObject;
/// A native method: arguments in, result out. JS calls it through the same
/// pointer.
pub type MethodThunk = fn(&Cx<'_>, &[Value]) -> Result<Value, EngineError>;
/// A native `on_create` or `on_complete` hook.
pub type CompleteThunk = fn(&Cx<'_>) -> Result<(), EngineError>;
/// Intercepts appends to a list property (`Item.data` sorts children into
/// `children` and `resources`). `cx.this` is the list's object.
pub type ListAppend = fn(&Cx<'_>, crate::ids::ObjectId) -> Result<(), EngineError>;
/// Puts an item right before another (`anchor`) in a list property whose
/// appends go through a [`ListAppend`], or at the end when `anchor` is not
/// in the list. `cx.this` is the list's object.
pub type ListInsert =
    fn(&Cx<'_>, crate::ids::ObjectId, crate::ids::ObjectId) -> Result<(), EngineError>;
/// Takes an item out of a list property whose appends go through a
/// [`ListAppend`], when a script shortens the list. `cx.this` is the
/// list's object.
pub type ListRemove = fn(&Cx<'_>, crate::ids::ObjectId) -> Result<(), EngineError>;
/// Gets a native list field from the struct that declares it, to change it
/// where it is: an append then costs the same however long the list is.
pub type ListField = fn(&mut dyn LjosObject) -> &mut crate::list::LjosList;

/// What a property holds while nothing has given it a value: `engine`, the
/// object and the property in, the value out. It runs as part of a binding,
/// so what it reads is followed.
pub type ResetValue = fn(&crate::Engine, crate::ids::ObjectId, PropIndex) -> Value;
/// Takes a property back to the state it had before anything gave it a
/// value.
pub type ResetApply =
    fn(&crate::Engine, crate::ids::ObjectId, PropIndex) -> Result<(), EngineError>;

/// How a property is taken back, which is what assigning `undefined` to it
/// does (`width = undefined`), also when a binding on it yields
/// `undefined`. Qt calls it the property's reset; a property without one
/// refuses `undefined`.
#[derive(Clone, Copy, Debug)]
pub enum Reset {
    /// The value the type gives a new object, and the property counts as
    /// never set ([`Provenance::Default`](crate::Provenance::Default)).
    Default,
    /// The property follows the value this gives until something else is
    /// assigned: a side margin follows the margins.
    Follow(ResetValue),
    /// [`Reset::Follow`], and a new object holds what `value` gives before
    /// any of its bindings runs: a popup's `parent` is the item it is
    /// declared in when its own `width: parent.width` first runs.
    FollowFromCreation(ResetValue),
    /// The type does it itself. `value` is what the property holds then,
    /// for a binding that yields `undefined` and stays in place.
    Custom {
        apply: ResetApply,
        value: ResetValue,
    },
    /// [`Reset::Custom`], and a new object holds what `value` gives before
    /// any of its bindings runs, as with [`Reset::FollowFromCreation`]: a
    /// control's `locale` is a locale while the control is being made.
    CustomFromCreation {
        apply: ResetApply,
        value: ResetValue,
    },
    /// The property holds what `value` gives while it was given nothing,
    /// and a value `absent` says yes to counts as nothing given: an empty
    /// `baseUrl` is the document's address. `value` is asked once each
    /// time; the property does not follow it.
    Absent {
        absent: fn(&Value) -> bool,
        value: ResetValue,
    },
}

impl Reset {
    /// Whether assigning `v` takes the property back.
    pub(crate) fn takes_back(&self, v: &Value) -> bool {
        match self {
            _ if matches!(v, Value::Undefined) => true,
            Reset::Absent { absent, .. } => absent(v),
            _ => false,
        }
    }
}

/// Where a property's value is stored.
#[derive(Clone, Copy)]
pub enum PropertyAccess {
    /// A field of the native struct `owner`, which is the object's native or
    /// one of its bases.
    Field {
        owner: TypeId,
        get: Getter,
        set: Setter,
        /// What a write goes through first ([`MetaBuilder::write`]).
        write: Option<WriteFilter>,
    },
    /// A leaf of a grouped property: `leaf` of `meta` (the group's type),
    /// reached through a field of `owner`.
    Group {
        owner: TypeId,
        get: GroupGet,
        get_mut: GroupGetMut,
        meta: &'static MetaObject,
        leaf: PropIndex,
    },
    /// The group itself; it holds no value of its own.
    GroupRoot,
    /// A property declared in QML, stored in the object's dynamic slots.
    Dynamic { slot: u32 },
    /// What `read` makes of the value another property has in `slot`; it
    /// holds none of its own ([`MetaBuilder::reading`]).
    Reading {
        slot: u32,
        read: fn(&Value) -> Value,
    },
}

impl fmt::Debug for PropertyAccess {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PropertyAccess::Field { .. } => f.write_str("Field"),
            PropertyAccess::Group { leaf, .. } => write!(f, "Group({})", leaf.0),
            PropertyAccess::GroupRoot => f.write_str("GroupRoot"),
            PropertyAccess::Dynamic { slot } => write!(f, "Dynamic({slot})"),
            PropertyAccess::Reading { slot, .. } => write!(f, "Reading({slot})"),
        }
    }
}

/// The list part of a [`PropertyInfo`].
#[derive(Clone, Debug, Default)]
struct ListInfo {
    append: Option<ListAppend>,
    insert: Option<ListInsert>,
    remove: Option<ListRemove>,
    field: Option<ListField>,
    holds_in: Option<Atom>,
}

/// One property.
#[derive(Clone, Debug)]
pub struct PropertyInfo {
    pub name: Atom,
    pub ty: TypeTag,
    pub flags: PropertyFlags,
    /// The `nameChanged` signal, if the property has one.
    pub notify: Option<SignalIndex>,
    pub access: PropertyAccess,
    /// What only a list property says of itself, `None` where it says
    /// nothing. Boxed, as hardly any property is a list and a device holds
    /// one of these records for each property of its types.
    list: Option<Box<ListInfo>>,
    /// How `undefined` takes the property back, if it can be.
    pub reset: Option<Reset>,
    /// For an object property that takes any object, the class a
    /// description of the type says it holds: a control's part holds an
    /// `Item` once made, though a style gives it as a `Component` first.
    /// For the list a native type keeps, the type of its entries: an object
    /// of another type is not let in, and `QtObject` is any.
    pub holds: Option<Atom>,
    /// What is told when the property is given a value, a binding or an
    /// override.
    pub given: Option<GivenHook>,
    /// What is told when the property changes, however it does.
    pub change: Option<ChangeHook>,
}

impl PropertyInfo {
    pub fn is_readonly(&self) -> bool {
        self.flags.contains(PropertyFlags::READONLY)
    }

    pub fn is_list(&self) -> bool {
        self.flags.contains(PropertyFlags::LIST)
    }

    pub fn is_alias(&self) -> bool {
        self.flags.contains(PropertyFlags::ALIAS)
    }

    /// Whether only the type itself says what is in the list.
    pub fn is_fixed(&self) -> bool {
        self.flags.contains(PropertyFlags::FIXED)
    }

    /// For a list property, the hook appends go through.
    pub fn list_append(&self) -> Option<ListAppend> {
        self.list.as_ref()?.append
    }

    /// For a list property with an append hook, the hook that puts an item
    /// before another, if the type has one.
    pub fn list_insert(&self) -> Option<ListInsert> {
        self.list.as_ref()?.insert
    }

    /// For a list property with an append hook, the hook that takes an item
    /// out, if the type has one.
    pub fn list_remove(&self) -> Option<ListRemove> {
        self.list.as_ref()?.remove
    }

    /// For a native list property, the field itself.
    pub fn list_field(&self) -> Option<ListField> {
        self.list.as_ref()?.field
    }

    /// For a list property, the module the type it [holds](Self::holds) is
    /// in, `None` for a type of no module: a list takes no object of a type
    /// of the same name in another one.
    pub fn holds_in(&self) -> Option<&Atom> {
        self.list.as_ref()?.holds_in.as_ref()
    }

    fn list_mut(&mut self) -> &mut ListInfo {
        self.list.get_or_insert_default()
    }
}

/// One enum of a type: `Component.Status` with `Null`, `Ready`, ...
#[derive(Clone, Debug)]
pub struct EnumInfo {
    pub name: Atom,
    pub keys: Vec<(Atom, i64)>,
    /// A key is negative, so a number the enum holds reads signed (see
    /// [`Value::of_enum_field`]).
    pub signed: bool,
    /// Its keys are combined with `|`. A plain enum is a union of its keys
    /// to the checker, which holds a `switch` on one to cover them; a
    /// flags' value can be any mix, so no switch covers it.
    pub flags: bool,
}

/// One signal.
#[derive(Clone, Debug)]
pub struct SignalInfo {
    pub name: Atom,
    pub params: Vec<(Atom, TypeTag)>,
    /// For a synthesised change signal, the property it reports, of the type
    /// that declares the signal. That is another one than the object's where
    /// a group's member has it.
    pub notify_of: Option<PropIndex>,
}

/// One method.
#[derive(Clone)]
pub struct MethodInfo {
    pub name: Atom,
    pub params: Vec<(Atom, TypeTag)>,
    pub ret: TypeTag,
    /// `None` for methods declared in QML, which the JS host runs.
    pub thunk: Option<MethodThunk>,
    /// Calling it once more changes nothing a program can tell
    /// ([`MethodDecl::reads_only`]).
    pub reads_only: bool,
}

impl MethodInfo {
    /// Whether a call with `args` only looks something up. A script's own
    /// object may run its code as the method reads it (a getter, a
    /// `toString`), which may do anything. A record counts as one, for that
    /// is what the script hands over where compiled code hands a record.
    pub(crate) fn only_reads(&self, args: &[Value]) -> bool {
        fn object(v: &Value) -> bool {
            match v {
                Value::Js(_) | Value::Map(_) => true,
                Value::List(items) => items.iter().any(object),
                _ => false,
            }
        }
        self.reads_only && !args.iter().any(object)
    }
}

impl fmt::Debug for MethodInfo {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("MethodInfo")
            .field("name", &self.name)
            .field("params", &self.params)
            .field("ret", &self.ret)
            .field("native", &self.thunk.is_some())
            .field("reads_only", &self.reads_only)
            .finish()
    }
}

/// What a script finds by a name on an object ([`MetaObject::member`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MemberIndex {
    Property(PropIndex),
    Signal(SignalIndex),
    Method(MethodIndex),
}

impl MemberIndex {
    pub fn property(self) -> Option<PropIndex> {
        match self {
            MemberIndex::Property(p) => Some(p),
            MemberIndex::Signal(_) | MemberIndex::Method(_) => None,
        }
    }
}

#[derive(Default)]
struct Lookup {
    props: FxHashMap<Atom, PropIndex>,
    signals: FxHashMap<Atom, SignalIndex>,
    methods: FxHashMap<Atom, MethodIndex>,
    /// What a script finds by each name that is in more than one of the
    /// three, or that a script finds nothing the type declares by. Empty
    /// for nearly every type.
    mixed: FxHashMap<Atom, Option<MemberIndex>>,
    /// The properties with a [`Reset::Absent`] or a
    /// [`Reset::FollowFromCreation`], and what gives each its first value.
    /// Empty for nearly every type.
    absent: Vec<(PropIndex, ResetValue)>,
    /// The `required` properties, inherited ones included. Empty for
    /// nearly every type.
    required: Vec<PropIndex>,
    /// The default property, inherited if the type sets none.
    default: Option<PropIndex>,
}

/// The methods every object has of its own, which nothing a type declared
/// in QML declares takes the place of for a script.
const OBJECT_OWN: [&str; 2] = ["destroy", "toString"];

/// What a script may call on any object, though its type lists none of
/// them, and by the bare name on the object it belongs to. What the
/// compiler takes for a member (`ljos_front::names`) says the same.
pub(crate) const OBJECT_METHODS: [&str; 7] = [
    "destroy",
    "hasOwnProperty",
    "isPrototypeOf",
    "propertyIsEnumerable",
    "toLocaleString",
    "toString",
    "valueOf",
];

/// What in QML declares a type: an object prints by it (`String(item)`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Declared {
    /// The root of a file: the type the file is.
    File,
    /// The root of an inline component.
    Inline,
    /// An object that declares members of its own.
    Object,
}

/// Where a type QML declares is written: a file, and in it the inline
/// component the type is, if it is one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Place {
    pub(crate) url: Atom,
    pub(crate) inline: Option<Atom>,
}

/// What code of the files a type is made from sees of it.
#[derive(Default)]
struct OwnNames {
    /// The file or the inline component the type is, whose code sees its
    /// properties whatever a type derived from it declares.
    place: Option<Place>,
    /// The names that are a property to code of a file this type is made
    /// from and another member to everyone else: a derived file declared
    /// them again. Empty for nearly every type, and worked out as the type
    /// is built: every type described is asked for them, and one that is
    /// only described must not keep a [`Lookup`] for the answer.
    shadowed: Box<[Atom]>,
}

/// A property as it is found again on a type made anew by a reload: by its
/// name, and by the file that sees it where that says which of two it is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct PropName {
    pub(crate) name: Atom,
    /// The lowest file or inline component that has the property.
    place: Option<Place>,
    /// Whether another file of the type had one of the name too.
    shadowed: bool,
}

impl PropName {
    /// Whether the two are properties of one file, or both of none.
    pub(crate) fn same_place(&self, other: &PropName) -> bool {
        self.place == other.place
    }

    /// Whether this is the property code of the file `url` finds by `name`
    /// where others find another.
    #[cfg(feature = "js")]
    pub(crate) fn kept_in(&self, url: &str, name: &str) -> bool {
        self.shadowed && *self.name == *name && self.place.as_ref().is_some_and(|p| *p.url == *url)
    }
}

/// What declares a type a functional block (`#[ljos(block)]`): a palette's
/// grouping and one line of what it does. Its contract is the type's own
/// members, so nothing else is kept here.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BlockInfo {
    pub category: Option<String>,
    pub summary: Option<String>,
}

/// The description of one QML type. See the module docs.
pub struct MetaObject {
    pub name: Atom,
    /// The module that exports it; `None` for types only reachable as a
    /// base, a group or an attached type.
    pub module: Option<Atom>,
    pub base: Option<MetaRef>,
    /// The Rust struct behind the type, for native types.
    pub native: Option<TypeId>,
    /// What declared the type, for a type declared in QML.
    pub declared: Option<Declared>,
    /// What code of the type's files sees of it. Boxed: a type made from no
    /// file has none.
    own_names: Option<Box<OwnNames>>,
    /// All properties, inherited first. Each is shared with the types
    /// that inherit it, so a derived type copies a pointer per inherited
    /// member rather than the member: across every registered type the
    /// copies were most of the type registry's memory. So are the signals,
    /// methods and enums.
    pub properties: Vec<Arc<PropertyInfo>>,
    pub signals: Vec<Arc<SignalInfo>>,
    pub methods: Vec<Arc<MethodInfo>>,
    /// Where this type's own entries start in each table.
    pub property_offset: u32,
    pub signal_offset: u32,
    pub method_offset: u32,
    /// Number of dynamic slots, inherited included.
    pub dynamic_slots: u32,
    pub default_property: Option<Atom>,
    /// The type `Name.` attaches to other objects (`Keys`, `Layout`).
    pub attached: Option<fn() -> MetaRef>,
    /// Makes the native part of a new object. Inherited by QML types.
    pub create: Option<fn() -> Box<dyn LjosObject>>,
    /// Told of each new object of the type, before anything is written in
    /// it. Inherited, unless the type has one of its own.
    pub on_create: Option<CompleteThunk>,
    /// This type's own completion hook; the engine runs the chain base
    /// first.
    pub on_complete: Option<CompleteThunk>,
    /// Enums, inherited first.
    pub enums: Vec<Arc<EnumInfo>>,
    /// Where this type's own `required property` declarations are
    /// written: `url:line:column: `, by property index.
    pub required_at: Vec<(PropIndex, Atom)>,
    /// Scripts see a plain object, not a QObject: it prints as one. A group
    /// of such a type is a value: no `QtObject`, with no `destroy()`.
    pub plain_object: bool,
    /// The base's `final` properties are not final here
    /// ([`MetaBuilder::unseal_base`]).
    pub unsealed_base: bool,
    /// The type is its base under other names ([`MetaBuilder::face`]).
    face: bool,
    /// A face of the faced type's base, which a description of this face
    /// builds on ([`MetaBuilder::face_over`]).
    face_base: Option<MetaRef>,
    /// How many of the faced type's own bases a face describes as its own,
    /// for a member of theirs it renames ([`MetaBuilder::rename`]).
    face_depth: u8,
    /// Declared a functional block. Boxed: nearly no type is one.
    pub block: Option<Box<BlockInfo>>,
    lookup: OnceLock<Lookup>,
    /// What other crates worked out about the type ([`MetaObject::class`]),
    /// one entry per Rust type asked for.
    classes: Lock<Vec<(TypeId, Box<dyn Any + Send + Sync>)>>,
}

impl fmt::Debug for MetaObject {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("MetaObject")
            .field("name", &self.name)
            .field("module", &self.module)
            .field("base", &self.base.as_ref().map(|b| b.name.clone()))
            .finish_non_exhaustive()
    }
}

/// The change signal a group's member has in the group's own type.
fn leaf_signal(access: PropertyAccess) -> Option<&'static SignalInfo> {
    let PropertyAccess::Group { meta, leaf, .. } = access else {
        return None;
    };
    let change = meta.signals.iter().find(|s| s.notify_of == Some(leaf));
    match change {
        Some(s) => Some(s),
        // A member of a group in the group (`palette.disabled.window`).
        None => leaf_signal(meta.property(leaf)?.access),
    }
}

/// What the type of the group a member is in calls the member.
fn member_name(access: PropertyAccess) -> Option<&'static str> {
    let PropertyAccess::Group { meta, leaf, .. } = access else {
        return None;
    };
    let p = meta.property(leaf)?;
    member_name(p.access).or(Some(&*p.name))
}

impl MetaObject {
    fn lookup(&self) -> &Lookup {
        self.lookup.get_or_init(|| {
            // Later entries win, so a derived type's property shadows a
            // base's of the same name.
            let mut l = Lookup::default();
            for (i, p) in self.properties.iter().enumerate() {
                l.props.insert(p.name.clone(), PropIndex(i as u32));
                if p.flags.contains(PropertyFlags::REQUIRED) {
                    l.required.push(PropIndex(i as u32));
                }
                if let Some(
                    Reset::Absent { value, .. }
                    | Reset::FollowFromCreation(value)
                    | Reset::CustomFromCreation { value, .. },
                ) = p.reset
                {
                    l.absent.push((PropIndex(i as u32), value));
                }
            }
            for (i, s) in self.signals.iter().enumerate() {
                l.signals.insert(s.name.clone(), SignalIndex(i as u32));
            }
            for (i, m) in self.methods.iter().enumerate() {
                l.methods.insert(m.name.clone(), MethodIndex(i as u32));
            }
            for (name, m) in &l.methods {
                let m = MemberIndex::Method(*m);
                let p = l.props.get(name).copied().map(MemberIndex::Property);
                let s = l.signals.get(name).copied().map(MemberIndex::Signal);
                if p.is_some() || s.is_some() {
                    let found = self.nearest([p, Some(m), s]);
                    l.mixed.insert(name.clone(), found);
                }
            }
            for (name, s) in &l.signals {
                if let Some(p) = l.props.get(name)
                    && !l.methods.contains_key(name)
                {
                    let found = self.nearest([
                        Some(MemberIndex::Property(*p)),
                        Some(MemberIndex::Signal(*s)),
                    ]);
                    l.mixed.insert(name.clone(), found);
                }
            }
            // Qt 6.11: a member declared as `toString` or `destroy` loads,
            // and a script still reaches the object's own.
            if self.declared.is_some() {
                for name in OBJECT_OWN {
                    if l.props.contains_key(name)
                        || l.signals.contains_key(name)
                        || l.methods.contains_key(name)
                    {
                        l.mixed.insert(Atom::new(name), None);
                    }
                }
            }
            l.default = self
                .default_property()
                .and_then(|name| l.props.get(name).copied());
            l
        })
    }

    /// The file or the inline component this type itself is.
    fn place(&self) -> Option<&Place> {
        self.own_names.as_ref()?.place.as_ref()
    }

    /// The properties of a type below this one that code of a file sees
    /// and this type, or one between, declares a member over.
    fn find_shadowed(&self) -> Vec<Atom> {
        let Some(base) = (self.base.as_ref()).filter(|b| b.chain().any(|m| m.place().is_some()))
        else {
            return Vec::new();
        };
        let mut found = base.shadowed().to_vec();
        let own: FxHashSet<&Atom> = (self.own_properties().iter().map(|p| &p.name))
            .chain(self.own_signals().iter().map(|s| &s.name))
            .chain(self.own_methods().iter().map(|m| &m.name))
            .filter(|name| !OBJECT_OWN.contains(&name.as_str()))
            .collect();
        if own.is_empty() {
            return found;
        }
        for p in &base.properties {
            if own.contains(&p.name) && !found.contains(&p.name) {
                found.push(p.name.clone());
            }
        }
        found
    }

    /// The names code of a file this type is made from may see another
    /// property by than everyone else does ([`MetaObject::member_seen`]).
    pub(crate) fn shadowed(&self) -> &[Atom] {
        self.own_names.as_ref().map_or(&[], |own| &own.shadowed)
    }

    /// The type a file or an inline component is, for its own code: this
    /// type or the base of it that is written there.
    pub(crate) fn level(&self, url: &str, inline: Option<&str>) -> Option<&MetaObject> {
        self.chain().find(|m| {
            m.place()
                .is_some_and(|p| *p.url == *url && p.inline.as_deref() == inline)
        })
    }

    /// [`MetaObject::level`] of the file `url`, for code of which no more
    /// is known. Nothing where several of the types are written there.
    #[cfg(feature = "js")]
    pub(crate) fn only_level(&self, url: &str) -> Option<&MetaObject> {
        let mut there = self
            .chain()
            .filter(|m| m.place().is_some_and(|p| *p.url == *url));
        let first = there.next()?;
        there.next().is_none().then_some(first)
    }

    /// The files of the types this one is made from.
    #[cfg(feature = "js")]
    pub(crate) fn files(&self) -> impl Iterator<Item = &Atom> {
        self.chain().filter_map(MetaObject::place).map(|p| &p.url)
    }

    /// What code written in the type `level`, a base of this one, finds by
    /// `name` on its own object: the property that type has, which one
    /// declared again in a type derived from it does not take the place
    /// of, and else what everyone finds ([`MetaObject::member`]).
    ///
    /// Qt 6.12: properties alone keep to the file. A function or a signal
    /// is the most derived one from everywhere.
    pub(crate) fn member_seen(
        &self,
        level: Option<&MetaObject>,
        name: &str,
    ) -> Option<MemberIndex> {
        self.property_kept(level, name)
            .map(MemberIndex::Property)
            .or_else(|| self.member(name))
    }

    /// [`MetaObject::property_index`] for code written in the type `level`,
    /// as [`MetaObject::member_seen`].
    pub(crate) fn property_seen(
        &self,
        level: Option<&MetaObject>,
        name: &str,
    ) -> Option<PropIndex> {
        self.property_kept(level, name)
            .or_else(|| self.property_index(name))
    }

    /// The signal a handler written in the type `level` as `name` is for.
    /// `onPChanged` is of the property that code there reads as `p`.
    pub(crate) fn handled_signal(
        &self,
        level: Option<&MetaObject>,
        name: &str,
    ) -> Option<SignalIndex> {
        name.strip_suffix("Changed")
            .filter(|p| self.property_kept(level, p).is_some())
            .and(level)
            .and_then(|l| l.signal_index(name))
            .or_else(|| self.signal_index(name))
    }

    /// `prop`, to be found again on another type ([`MetaObject::prop_named`]).
    pub(crate) fn prop_name(&self, prop: PropIndex) -> Option<PropName> {
        let name = &self.property(prop)?.name;
        Some(PropName {
            name: name.clone(),
            place: self.lowest_place(prop, name).cloned(),
            shadowed: self.shadowed().contains(name),
        })
    }

    /// The property `named` is here: the one its file has. Nothing where
    /// the file it was declared in declares it no more and another file's
    /// goes by the name.
    pub(crate) fn prop_named(&self, named: &PropName) -> Option<PropIndex> {
        let level = (named.place.as_ref()).and_then(|p| self.level(&p.url, p.inline.as_deref()));
        let found = (level.and_then(|l| l.property_index(&named.name)))
            .or_else(|| self.property_index(&named.name))?;
        (!named.shadowed || self.lowest_place(found, &named.name) == named.place.as_ref())
            .then_some(found)
    }

    fn lowest_place(&self, prop: PropIndex, name: &str) -> Option<&Place> {
        self.chain()
            .filter(|m| m.property_index(name) == Some(prop))
            .filter_map(MetaObject::place)
            .last()
    }

    /// The property `name` is to code of the type `level` where it is
    /// another member, or none, to everyone else.
    pub(crate) fn property_kept(
        &self,
        level: Option<&MetaObject>,
        name: &str,
    ) -> Option<PropIndex> {
        let level = level?;
        if !self.shadowed().iter().any(|n| n.as_str() == name) {
            return None;
        }
        level.member(name)?.property()
    }

    /// The one of `found` that the most derived type declares, and of two
    /// that one type declares the first.
    fn nearest<const N: usize>(&self, found: [Option<MemberIndex>; N]) -> Option<MemberIndex> {
        // `min_by_key` keeps the first of equals.
        found
            .into_iter()
            .flatten()
            .min_by_key(|m| self.declared_above(*m))
    }

    /// How many bases up from this type the one that declares `m` is.
    fn declared_above(&self, m: MemberIndex) -> usize {
        self.chain()
            .position(|t| match m {
                MemberIndex::Property(p) => p.0 >= t.property_offset,
                MemberIndex::Signal(s) => s.0 >= t.signal_offset,
                MemberIndex::Method(m) => m.0 >= t.method_offset,
            })
            .unwrap_or(usize::MAX)
    }

    /// What a script finds by `name` on an object of this type: what the
    /// most derived type that has the name declares by it. Where one type
    /// declares a property and a signal or a method of one name, it is the
    /// property. [`MetaObject::property_index`] and its two siblings each
    /// find a name among their own kind alone, whatever hides it.
    pub fn member(&self, name: &str) -> Option<MemberIndex> {
        crate::lookups::member();
        let l = self.lookup();
        if !l.mixed.is_empty()
            && let Some(found) = l.mixed.get(name)
        {
            return *found;
        }
        let property = l.props.get(name).copied().map(MemberIndex::Property);
        property
            .or_else(|| l.methods.get(name).copied().map(MemberIndex::Method))
            .or_else(|| l.signals.get(name).copied().map(MemberIndex::Signal))
    }

    /// The properties that hold what a function gives until they are given
    /// a value ([`Reset::Absent`]), inherited ones included.
    pub(crate) fn absent(&self) -> &[(PropIndex, ResetValue)] {
        &self.lookup().absent
    }

    /// The `required` properties, inherited ones included.
    pub(crate) fn required(&self) -> &[PropIndex] {
        &self.lookup().required
    }

    /// A property by name, inherited ones included.
    pub fn property_index(&self, name: &str) -> Option<PropIndex> {
        crate::lookups::member();
        self.lookup().props.get(name).copied()
    }

    /// [`MetaObject::property_index`] for a name a script wrote alone, on
    /// an object that is in its scope.
    pub(crate) fn property_in_scope(&self, name: &str) -> Option<PropIndex> {
        self.property_index(name)
            .filter(|p| !self.is_member_only(*p))
    }

    /// [`MetaObject::signal_index`], as [`MetaObject::property_in_scope`]:
    /// the change signal goes with its property.
    pub(crate) fn signal_in_scope(&self, name: &str) -> Option<SignalIndex> {
        self.signal_index(name).filter(|s| {
            !(self.signal(*s).and_then(|s| s.notify_of)).is_some_and(|p| self.is_member_only(p))
        })
    }

    fn is_member_only(&self, p: PropIndex) -> bool {
        self.property(p)
            .is_some_and(|p| p.flags.contains(PropertyFlags::MEMBER_ONLY))
    }

    /// The property a native type calls `name`, whatever this type calls
    /// it. A [face](MetaBuilder::face) renames members, and a type built on
    /// a face inherits the new names, but a member keeps its native index
    /// under every name. A tool that speaks the toolkit's own names reads
    /// an application written in any module's names through this.
    pub fn native_property_index(&self, name: &str) -> Option<PropIndex> {
        self.property_index(name).or_else(|| {
            self.chain()
                .skip(1)
                .filter(|m| m.face_of().is_none())
                .find_map(|m| m.property_index(name))
        })
    }

    pub fn property(&self, i: PropIndex) -> Option<&PropertyInfo> {
        self.properties.get(i.0 as usize).map(Arc::as_ref)
    }

    /// Where the `required property` `i` is declared, in this type or the
    /// one that declares it: `url:line:column: `.
    pub fn required_at(&self, i: PropIndex) -> Option<&Atom> {
        let mut m = self;
        loop {
            if i.0 >= m.property_offset {
                return m
                    .required_at
                    .iter()
                    .find(|(p, _)| *p == i)
                    .map(|(_, at)| at);
            }
            m = m.base.as_ref()?;
        }
    }

    /// A signal by name, inherited ones included. A group's own is found
    /// under the group's name, as its members are: `border.widthChanged`.
    pub fn signal_index(&self, name: &str) -> Option<SignalIndex> {
        crate::lookups::member();
        let found = self.lookup().signals.get(name).copied();
        found.or_else(|| {
            let (group, signal) = name.rsplit_once('.')?;
            self.group_signals(group)
                .find(|(n, _)| n == signal)
                .map(|(_, i)| i)
        })
    }

    pub fn signal(&self, i: SignalIndex) -> Option<&SignalInfo> {
        match i.group_member() {
            None => self.signals.get(i.0 as usize).map(Arc::as_ref),
            Some(p) => {
                let p = self.property(p)?;
                if p.flags.contains(PropertyFlags::GROUP) {
                    let object = <crate::QtObject as crate::LjosType>::static_meta();
                    return object.signal(object.signal_index("objectNameChanged")?);
                }
                leaf_signal(p.access)
            }
        }
    }

    /// The property a change signal reports the change of, on the object
    /// that has the signal.
    pub(crate) fn notifies(&self, i: SignalIndex) -> Option<PropIndex> {
        match i.group_member() {
            None => self.signals.get(i.0 as usize)?.notify_of,
            // A group's `objectName` is not kept, so it never changes.
            Some(p) => (!self.property(p)?.flags.contains(PropertyFlags::GROUP)).then_some(p),
        }
    }

    /// The signals of the group `group`: the change of its name, then one
    /// for each member that has one, in the members' order. Qt has a value
    /// where some groups are (`button.icon`), and a value has none.
    pub(crate) fn group_signals<'a>(
        &'a self,
        group: &'a str,
    ) -> impl Iterator<Item = (Cow<'a, str>, SignalIndex)> + 'a {
        let root = self
            .property_index(group)
            .filter(|p| {
                self.property(*p)
                    .is_some_and(|p| p.flags.contains(PropertyFlags::GROUP))
            })
            .filter(|_| !self.is_value_group(group));
        let name = root.map(|p| (Cow::Borrowed("objectNameChanged"), SignalIndex::of_group(p)));
        let members = self.properties.iter().enumerate();
        let changes = members
            .filter(move |_| root.is_some())
            .filter_map(move |(i, p)| {
                let member = p.name.strip_prefix(group)?.strip_prefix('.')?;
                // A type a file can name has an object's name (`Pinch`), which
                // its group has already.
                if member.contains('.') || member == "objectName" {
                    return None;
                }
                let signal = &*leaf_signal(p.access)?.name;
                // Named after the member under the name it has here, which a
                // face may have changed, unless its type names it apart.
                let own = member_name(p.access)?;
                let name = if signal.strip_suffix("Changed") == Some(own) {
                    Cow::Owned(format!("{member}Changed"))
                } else {
                    Cow::Borrowed(signal)
                };
                Some((name, SignalIndex::of_group(PropIndex(i as u32))))
            });
        name.into_iter().chain(changes)
    }

    /// Whether the group `name` is one whose type says it is a value.
    pub(crate) fn is_value_group(&self, name: &str) -> bool {
        self.properties.iter().any(|p| {
            matches!(p.access, PropertyAccess::Group { meta, .. } if meta.plain_object)
                && p.name
                    .strip_prefix(name)
                    .is_some_and(|member| member.starts_with('.'))
        })
    }

    /// Whether the signal was declared in QML (`signal sent(var list)`)
    /// and not by a native type.
    pub(crate) fn signal_is_script(&self, i: SignalIndex) -> bool {
        let mut m = self;
        loop {
            if m.native.is_some() {
                return false;
            }
            if i.0 >= m.signal_offset {
                return m
                    .signals
                    .get(i.0 as usize)
                    .is_some_and(|s| s.notify_of.is_none());
            }
            match &m.base {
                Some(b) => m = b,
                None => return false,
            }
        }
    }

    pub fn method_index(&self, name: &str) -> Option<MethodIndex> {
        crate::lookups::member();
        self.lookup().methods.get(name).copied()
    }

    pub fn method(&self, i: MethodIndex) -> Option<&MethodInfo> {
        self.methods.get(i.0 as usize).map(Arc::as_ref)
    }

    /// The type's own properties, without inherited ones.
    pub fn own_properties(&self) -> &[Arc<PropertyInfo>] {
        &self.properties[self.property_offset as usize..]
    }

    pub fn own_signals(&self) -> &[Arc<SignalInfo>] {
        &self.signals[self.signal_offset as usize..]
    }

    pub fn own_methods(&self) -> &[Arc<MethodInfo>] {
        &self.methods[self.method_offset as usize..]
    }

    /// [`MetaObject::default_property`] as an index, found once per type.
    pub(crate) fn default_property_index(&self) -> Option<PropIndex> {
        self.lookup().default
    }

    /// The default property, inherited if the type sets none.
    pub fn default_property(&self) -> Option<&Atom> {
        self.default_property
            .as_ref()
            .or_else(|| self.base.as_ref()?.default_property())
    }

    /// The type this one is under other names, when it is a face of one
    /// ([`MetaBuilder::face`]).
    pub fn face_of(&self) -> Option<&MetaRef> {
        self.base.as_ref().filter(|_| self.face)
    }

    /// The type a description of this one names as what it builds on: the
    /// base, or for a face the base of the type it faces, whose own
    /// members are the face's own under their new names.
    pub fn prototype(&self) -> Option<&MetaRef> {
        match self.face_of() {
            Some(_) if self.face_base.is_some() => self.face_base.as_ref(),
            Some(of) => {
                let mut at = of.base.as_ref();
                for _ in 0..self.face_depth {
                    at = at?.base.as_ref();
                }
                at
            }
            None => self.base.as_ref(),
        }
    }

    /// This type and its bases, most derived first.
    pub fn chain(&self) -> impl Iterator<Item = &MetaObject> {
        core::iter::successors(Some(self), |m| m.base.as_deref())
    }

    /// The type that says what `Name.` of this one attaches, if anything
    /// does. A type declared in QML attaches what the first type under it
    /// that is not does, and the same object: `ScrollBar.vertical` names one
    /// object whether `ScrollBar` is the template or a style's
    /// `ScrollBar.qml`. A face attaches what the type it faces does, so it
    /// is never the face itself. A built type has only what it says itself:
    /// `RowLayout` is a `Layout` and attaches nothing, as in Qt.
    pub(crate) fn attacher(&self) -> Option<&MetaObject> {
        self.chain()
            .find(|m| m.declared.is_none() && m.face_of().is_none())
            .filter(|m| m.attached.is_some())
    }

    /// [`MetaRef::type_id`], of a description at hand.
    pub(crate) fn attached_id(&self) -> AttachedTypeId {
        AttachedTypeId(core::ptr::from_ref(self) as usize)
    }

    /// What `make` works out about this type, worked out once: a fact
    /// that follows from the type alone (which native type it derives
    /// from) is asked of each new object of it and need not walk its
    /// bases each time. Kept with the description, so a type declared in
    /// QML drops it with its load. `make` may ask for the class of another
    /// type, never of this one.
    pub fn class<T: Copy + Send + Sync + 'static>(&self, make: impl FnOnce(&MetaObject) -> T) -> T {
        let id = TypeId::of::<T>();
        let known = |classes: &[(TypeId, Box<dyn Any + Send + Sync>)]| {
            classes
                .iter()
                .find(|(t, _)| *t == id)
                .and_then(|(_, c)| c.downcast_ref::<T>().copied())
        };
        if let Some(c) = self.classes.read(|read| known(read)) {
            return c;
        }
        // Outside the lock: `make` may ask for another type's class.
        let c = make(self);
        self.classes.write(|write| {
            // Another thread may have worked it out meanwhile: the same
            // answer.
            if known(write).is_none() {
                write.push((id, Box::new(c)));
            }
        });
        c
    }

    /// Whether this type is `other` or derives from it.
    pub fn inherits(&self, other: &MetaObject) -> bool {
        self.chain().any(|m| core::ptr::eq(m, other))
    }

    /// Whether this type is the native type `T` or derives from it: what
    /// [`inherits`](Self::inherits) says of `T`'s description, asked without
    /// it. Naming a description links the whole type behind it.
    pub fn is<T: LjosType>(&self) -> bool {
        self.derives_from(T::NATIVE)
    }

    pub(crate) fn derives_from(&self, ty: &TypeKey) -> bool {
        self.chain().any(|m| m.native == Some(ty.id))
    }

    /// Whether this type is, or derives from, a type called `name`.
    pub fn inherits_name(&self, name: &str) -> bool {
        self.chain().any(|m| m.is_called(name))
    }

    /// Whether this type is, or derives from, the native type `name` of
    /// `module`. A type a document declares, and one of another module, may
    /// be called the same and is not it.
    pub(crate) fn is_native_type(&self, module: Option<&Atom>, name: &Atom) -> bool {
        self.chain().any(|m| {
            m.native.is_some()
                && m.declared.is_none()
                && m.name == *name
                && m.module.as_ref() == module
        })
    }

    /// Whether QML calls this type `name`. A type written in `Name.ui.qml`
    /// keeps `Name.ui` as its class name, as Qt's does, and is `Name` to
    /// the files that use it.
    pub(crate) fn is_called(&self, name: &str) -> bool {
        *self.name == *name || ljos_ir::files::without_form(&self.name) == name
    }

    /// The value of an enum key (`Ready` of `Component.Status`), searching
    /// every enum of the type, inherited ones included. Later wins.
    pub fn enum_key(&self, key: &str) -> Option<i64> {
        self.enums
            .iter()
            .rev()
            .find_map(|e| e.keys.iter().find(|(k, _)| k == key).map(|(_, v)| *v))
    }

    /// The enum called `name`, the type's own or an inherited one. Later
    /// wins.
    pub fn enumeration(&self, name: &str) -> Option<&EnumInfo> {
        let found = self.enums.iter().rev().find(|e| e.name == name);
        found.map(Arc::as_ref)
    }

    /// Converts `v` for a property that holds the enum `name` of this type
    /// (see [`TypeTag::Enum`]): a number as it is (a real is rounded), a
    /// bool as 0 or 1, and a string when it is one of the enum's keys. The
    /// result is the key's number, a [`Value::Int`]: an enum reads as a
    /// number in QML.
    ///
    /// A number that is no key is taken as it is, as Qt takes it. What Qt
    /// then keeps of it differs from one property to the next (some store
    /// a few bits), which is not copied here.
    ///
    /// `name` with `Qt.` in front is an enum of the `Qt` namespace, which
    /// no type declares: `Qt.LayoutDirection`.
    pub fn coerce_enum(&self, name: &str, v: &Value) -> Result<Value, ConvertError> {
        self.coerce_keys(name, v, false)
    }

    /// As [`coerce_enum`](Self::coerce_enum) for a property that holds
    /// flags (see [`TypeTag::Flags`]): a string may name several keys with
    /// `|` between them, and is then their numbers combined. Spaces around
    /// a key are not part of it.
    pub fn coerce_flags(&self, name: &str, v: &Value) -> Result<Value, ConvertError> {
        self.coerce_keys(name, v, true)
    }

    fn coerce_keys(&self, name: &str, v: &Value, flags: bool) -> Result<Value, ConvertError> {
        let whole = match v {
            Value::Int(i) => Some(*i),
            Value::Enum(e) => Some(e.value),
            Value::Bool(b) => Some(i32::from(*b)),
            // Half away from zero; past the range it wraps, as `int` does.
            Value::Real(r) if !r.is_nan() => Some(r.round() as i64 as i32),
            Value::String(text) => {
                let number = if flags {
                    text.split('|')
                        .map(|key| self.key_of(name, key.trim()))
                        .try_fold(0, |all, one| Some(all | one?))
                } else {
                    self.key_of(name, text)
                };
                number.and_then(|n| i32::try_from(n).ok())
            }
            _ => None,
        };
        // A mask of flags may set the sign bit; it stays the number Rust
        // code combines. Only a negative number asks what the enum is.
        whole
            .map(|n| Value::of_enum_field(n, flags || n >= 0 || self.enum_signed(name)))
            .ok_or_else(|| ConvertError::new(crate::types::describe(v), self.enum_name(name)))
    }

    /// Whether the enum `name` a property is declared with has a negative
    /// key, so that what it holds reads signed. An enum that is not found
    /// reads unsigned, as Qt's own do.
    pub fn enum_signed(&self, name: &str) -> bool {
        match name.strip_prefix("Qt.") {
            Some(of_qt) => {
                crate::qt_enums::qt_enum(of_qt).is_some_and(|e| e.keys.iter().any(|(_, n)| *n < 0))
            }
            None => self.held_enumeration(name).is_some_and(|e| e.signed),
        }
    }

    /// The number of `key` in the enum `name`.
    fn key_of(&self, name: &str, key: &str) -> Option<i64> {
        let keys = match name.strip_prefix("Qt.") {
            Some(of_qt) => {
                let found = crate::qt_enums::qt_enum(of_qt)?;
                return found.keys.iter().find(|(k, _)| *k == key).map(|(_, n)| *n);
            }
            None => &self.held_enumeration(name)?.keys,
        };
        keys.iter().find(|(k, _)| k == key).map(|(_, n)| *n)
    }

    /// The enum a property of this type is declared with: one of the
    /// type's, or for the member of a group (`easing.type`) one of the
    /// group's type, whose members are this type's properties but whose
    /// enums are not this type's (`Easing.InQuad`, not
    /// `NumberAnimation.InQuad`). The type's own wins.
    fn held_enumeration(&self, name: &str) -> Option<&EnumInfo> {
        self.enumeration(name).or_else(|| {
            self.properties.iter().find_map(|p| match p.access {
                PropertyAccess::Group { meta, .. } => meta.enumeration(name),
                _ => None,
            })
        })
    }

    /// Whether the enum a property is declared with exists: one of this
    /// type's, or with `Qt.` in front one of the `Qt` namespace's.
    pub fn has_enumeration(&self, name: &str) -> bool {
        match name.strip_prefix("Qt.") {
            Some(of_qt) => crate::qt_enums::qt_enum(of_qt).is_some(),
            None => self.held_enumeration(name).is_some(),
        }
    }

    /// An enum as messages name it: `Item::TransformOrigin`, with the type
    /// that declares it.
    fn enum_name(&self, name: &str) -> String {
        if let Some(of_qt) = name.strip_prefix("Qt.") {
            return format!("Qt::{of_qt}");
        }
        match self.enum_owner(name) {
            Some(owner) => format!("{owner}::{name}"),
            None => name.to_owned(),
        }
    }

    /// The type that declares the enum `name` of this type or of one of
    /// its groups.
    fn enum_owner(&self, name: &str) -> Option<&str> {
        let has = |m: &MetaObject| m.enums.iter().any(|e| e.name == name);
        // Enums are inherited, so the last type of the chain to have it is
        // where it was declared.
        if let Some(owner) = self.chain().filter(|m| has(m)).last() {
            return Some(&*owner.name);
        }
        self.properties.iter().find_map(|p| match p.access {
            PropertyAccess::Group { meta, .. } if has(meta) => Some(&*meta.name),
            _ => None,
        })
    }

    /// `v`, held by a property of this type declared with `ty`, as QML
    /// writes it: `Text.AlignHCenter`, or for flags the keys it combines,
    /// `Qt.LeftButton | Qt.RightButton`. `None` when `ty` is no enum, or
    /// when no key, nor keys combined, make the number.
    pub fn key_text(&self, ty: &TypeTag, v: &Value) -> Option<String> {
        let (name, flags) = match ty {
            TypeTag::Enum(name) => (name, false),
            TypeTag::Flags(name) => (name, true),
            _ => return None,
        };
        let n = match v {
            Value::Int(i) => *i,
            Value::Enum(e) => e.value,
            _ => return None,
        };
        let (owner, keys): (&str, Vec<(&str, i64)>) = match name.strip_prefix("Qt.") {
            Some(of_qt) => {
                let found = crate::qt_enums::qt_enum(of_qt)?;
                ("Qt", found.keys.to_vec())
            }
            None => {
                let found = self.held_enumeration(name)?;
                let keys = found.keys.iter().map(|(k, n)| (&**k, *n)).collect();
                (self.enum_owner(name)?, keys)
            }
        };
        // Keys are 32-bit in QML; a Qt key with the top bit set is kept
        // negative.
        let bits = |n: i64| n as i32 as u32;
        // Of two keys with one number (`BackButton`, `XButton1`) the one
        // declared first is the name.
        if let Some((key, _)) = keys.iter().find(|(_, k)| bits(*k) == n as u32) {
            return Some(format!("{owner}.{key}"));
        }
        if !flags || n == 0 {
            return None;
        }
        let want = n as u32;
        let mut have = 0u32;
        let mut parts = Vec::new();
        for (key, k) in &keys {
            let k = bits(*k);
            if k != 0 && k & want == k && k & have == 0 {
                have |= k;
                parts.push(format!("{owner}.{key}"));
            }
        }
        (have == want).then(|| parts.join(" | "))
    }
}

/// A typed handle to a native property: `Rectangle::RADIUS`. Generated by
/// the derive; the index is a constant, so reads and writes through it skip
/// the name lookup.
pub struct Prop<T> {
    pub index: PropIndex,
    /// The type that declares it. The engine checks the object derives
    /// from it before using the index.
    pub owner: &'static TypeKey,
    _t: PhantomData<fn() -> T>,
}

impl<T> Prop<T> {
    pub const fn new(index: u32, owner: &'static TypeKey) -> Self {
        Prop {
            index: PropIndex(index),
            owner,
            _t: PhantomData,
        }
    }
}

impl<T> Clone for Prop<T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T> Copy for Prop<T> {}

impl<T> fmt::Debug for Prop<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Prop({}.{})", self.owner.name, self.index.0)
    }
}

/// A signal as `#[ljos_impl]` declares it.
#[derive(Clone, Debug)]
pub struct SignalDecl {
    pub name: &'static str,
    pub params: Vec<(&'static str, TypeTag)>,
}

/// A method as `#[ljos_impl]` declares it.
#[derive(Clone, Debug)]
pub struct MethodDecl {
    pub name: &'static str,
    pub params: Vec<(&'static str, TypeTag)>,
    pub ret: TypeTag,
    pub thunk: MethodThunk,
    /// `#[ljos(invokable, reads_only)]`: the method only looks something
    /// up, and calling it once more changes nothing a program can tell.
    /// Compiled code that reads what such a call gives stays compiled
    /// (`crate::aot`); of any other native method it cannot know what the
    /// call did, and leaves the expression to the script.
    pub reads_only: bool,
}

/// What `#[ljos_impl]` contributes to a type's description.
#[derive(Clone, Debug, Default)]
pub struct ImplInfo {
    pub signals: Vec<SignalDecl>,
    pub methods: Vec<MethodDecl>,
    pub on_create: Option<CompleteThunk>,
    pub on_complete: Option<CompleteThunk>,
}

/// Implemented by `#[ljos_impl]`.
pub trait LjosImplInfo {
    fn impl_info() -> ImplInfo;
}

/// Lets the derive pick up `#[ljos_impl]` output without knowing whether the
/// type has an impl block: method resolution prefers [`ImplViaTrait`] (no
/// autoref) when the type implements [`LjosImplInfo`] and falls back to
/// [`ImplFallback`] otherwise.
#[derive(Debug)]
pub struct Probe<T>(PhantomData<T>);

impl<T> Probe<T> {
    pub const fn new() -> Self {
        Probe(PhantomData)
    }
}

impl<T> Default for Probe<T> {
    fn default() -> Self {
        Self::new()
    }
}

pub trait ImplViaTrait {
    fn ljos_impl_info(&self) -> ImplInfo;
}

impl<T: LjosImplInfo> ImplViaTrait for Probe<T> {
    fn ljos_impl_info(&self) -> ImplInfo {
        T::impl_info()
    }
}

pub trait ImplFallback {
    fn ljos_impl_info(&self) -> ImplInfo {
        ImplInfo::default()
    }
}

impl<T> ImplFallback for &Probe<T> {}

/// Builds a [`MetaObject`]. The derive uses it for native types; the
/// compiler and runtime use it for types declared in QML.
///
/// Call order: `native`/`base` first, then members.
///
/// Every native type's description is built by a chain of these calls,
/// once, the first time the type is used. The description is boxed and
/// the calls are kept out of line so that each of the hundreds of chains
/// is a list of calls passing one pointer, not a copy of every method's
/// body and a move of the whole description per call.
#[derive(Debug)]
pub struct MetaBuilder {
    meta: Box<MetaObject>,
}

impl MetaBuilder {
    #[inline(never)]
    pub fn new(name: &str) -> Self {
        MetaBuilder {
            meta: Box::new(MetaObject {
                name: Atom::intern(name),
                module: None,
                base: None,
                native: None,
                declared: None,
                own_names: None,
                properties: Vec::new(),
                signals: Vec::new(),
                methods: Vec::new(),
                property_offset: 0,
                signal_offset: 0,
                method_offset: 0,
                dynamic_slots: 0,
                default_property: None,
                attached: None,
                create: None,
                on_create: None,
                on_complete: None,
                enums: Vec::new(),
                required_at: Vec::new(),
                plain_object: false,
                unsealed_base: false,
                face: false,
                face_base: None,
                face_depth: 0,
                block: None,
                lookup: OnceLock::new(),
                classes: Lock::new(Vec::new()),
            }),
        }
    }

    /// The Rust struct behind the type.
    pub fn native<T: LjosObject>(mut self) -> Self {
        self.meta.native = Some(TypeId::of::<T>());
        self
    }

    /// What in QML declares the type.
    #[inline(never)]
    pub fn declared(mut self, by: Declared) -> Self {
        self.meta.declared = Some(by);
        self
    }

    /// The file or the inline component the type is.
    #[inline(never)]
    pub(crate) fn place(mut self, place: Place) -> Self {
        self.meta.own_names.get_or_insert_default().place = Some(place);
        self
    }

    #[inline(never)]
    pub fn module(mut self, uri: &str) -> Self {
        self.meta.module = Some(Atom::intern(uri));
        self
    }

    /// Inherits `base`'s members, which come first in every table, and its
    /// constructor.
    pub fn base(self, base: impl Into<MetaRef>) -> Self {
        self.base_ref(base.into())
    }

    #[inline(never)]
    fn base_ref(mut self, base: MetaRef) -> Self {
        let m = &mut self.meta;
        m.properties = base.properties.clone();
        m.signals = base.signals.clone();
        m.methods = base.methods.clone();
        m.property_offset = m.properties.len() as u32;
        m.signal_offset = m.signals.len() as u32;
        m.method_offset = m.methods.len() as u32;
        m.dynamic_slots = base.dynamic_slots;
        m.create = base.create;
        m.on_create = base.on_create;
        m.enums = base.enums.clone();
        m.base = Some(base);
        self
    }

    fn push_property(
        &mut self,
        name: Atom,
        ty: TypeTag,
        flags: PropertyFlags,
        notify: bool,
        access: PropertyAccess,
    ) {
        let index = PropIndex(self.meta.properties.len() as u32);
        let notify = notify.then(|| {
            let s = SignalIndex(self.meta.signals.len() as u32);
            self.meta.signals.push(Arc::new(SignalInfo {
                name: Atom::intern(&format!("{name}Changed")),
                params: Vec::new(),
                notify_of: Some(index),
            }));
            s
        });
        self.meta.properties.push(Arc::new(PropertyInfo {
            name,
            ty,
            flags,
            notify,
            access,
            list: None,
            reset: None,
            holds: None,
            given: None,
            change: None,
        }));
    }

    /// The property just added, to finish describing it.
    fn last_property(&mut self) -> Option<&mut PropertyInfo> {
        self.meta.properties.last_mut().map(Arc::make_mut)
    }

    /// An inherited property, copied for this type alone before it changes.
    fn inherited_property(&mut self, name: &str) -> Option<&mut PropertyInfo> {
        self.meta
            .properties
            .iter_mut()
            .rev()
            .find(|p| p.name == name)
            .map(Arc::make_mut)
    }

    /// A property stored in a field of the native struct set by
    /// [`MetaBuilder::native`]. `notify` adds a `nameChanged` signal.
    #[inline(never)]
    pub fn field(
        mut self,
        name: &str,
        ty: TypeTag,
        flags: PropertyFlags,
        notify: bool,
        get: Getter,
        set: Setter,
    ) -> Self {
        let owner = self
            .meta
            .native
            .expect("MetaBuilder::field needs MetaBuilder::native first");
        self.push_property(
            Atom::intern(name),
            ty,
            flags | PropertyFlags::FINAL,
            notify,
            PropertyAccess::Field {
                owner,
                get,
                set,
                write: None,
            },
        );
        self
    }

    /// A grouped property: `name` itself plus `name.leaf` for every
    /// property of `group`.
    #[inline(never)]
    pub fn group(
        mut self,
        name: &str,
        group: &'static MetaObject,
        flags: PropertyFlags,
        get: GroupGet,
        get_mut: GroupGetMut,
    ) -> Self {
        let owner = self
            .meta
            .native
            .expect("MetaBuilder::group needs MetaBuilder::native first");
        self.push_property(
            Atom::intern(name),
            TypeTag::Group(group.name.clone()),
            flags | PropertyFlags::GROUP | PropertyFlags::FINAL | PropertyFlags::READONLY,
            false,
            PropertyAccess::GroupRoot,
        );
        for (i, leaf) in group.properties.iter().enumerate() {
            self.push_property(
                Atom::intern(&format!("{name}.{}", leaf.name)),
                leaf.ty.clone(),
                leaf.flags | PropertyFlags::FINAL,
                false,
                PropertyAccess::Group {
                    owner,
                    get,
                    get_mut,
                    meta: group,
                    leaf: PropIndex(i as u32),
                },
            );
            // The leaf's reset is the member's: it is given the object that
            // holds the group and the member's index there.
            if let Some(p) = self.last_property() {
                p.reset = leaf.reset;
                p.given = leaf.given;
                p.change = leaf.change;
            }
        }
        self
    }

    /// Makes the group `name`, added with [`MetaBuilder::group`], one that
    /// is assigned and taken back whole, as a palette is: `undefined` takes
    /// back each of its members, and another object's group or an object
    /// of the group's type gives it the members given a value there
    /// (`whole_group.rs`).
    pub fn whole_group(mut self, name: &str) -> Self {
        if let Some(p) = self.inherited_property(name) {
            p.flags.remove(PropertyFlags::READONLY);
            p.reset = Some(crate::whole_group::RESET);
        }
        self
    }

    /// A grouped property with no native struct behind it: `name` and
    /// `name.leaf` for each of `leaves`, stored in dynamic slots.
    #[inline(never)]
    pub fn dynamic_group(
        mut self,
        name: &str,
        group: &str,
        leaves: impl IntoIterator<Item = (String, TypeTag, PropertyFlags)>,
    ) -> Self {
        self.push_property(
            Atom::intern(name),
            TypeTag::Group(Atom::intern(group)),
            PropertyFlags::GROUP | PropertyFlags::FINAL | PropertyFlags::READONLY,
            false,
            PropertyAccess::GroupRoot,
        );
        for (leaf, ty, flags) in leaves {
            self = self.property(&format!("{name}.{leaf}"), ty, flags, false);
        }
        self
    }

    /// A property declared in QML, stored in a dynamic slot.
    #[inline(never)]
    pub fn property(mut self, name: &str, ty: TypeTag, flags: PropertyFlags, notify: bool) -> Self {
        let slot = self.meta.dynamic_slots;
        self.meta.dynamic_slots += 1;
        self.push_property(
            Atom::intern(name),
            ty,
            flags,
            notify,
            PropertyAccess::Dynamic { slot },
        );
        self
    }

    /// A read-only property that is what `read` makes of the property `of`,
    /// one with a dynamic slot: it costs an object nothing. Whoever writes
    /// `of` tells who reads this one ([`Engine::notify`](crate::Engine::notify)).
    ///
    /// # Panics
    ///
    /// If `of` is no property with a dynamic slot.
    #[inline(never)]
    pub(crate) fn reading(
        mut self,
        name: &str,
        ty: TypeTag,
        flags: PropertyFlags,
        of: &str,
        read: fn(&Value) -> Value,
    ) -> Self {
        let slot = (self.meta.properties.iter().rev())
            .find(|p| p.name == of)
            .and_then(|p| match p.access {
                PropertyAccess::Dynamic { slot } => Some(slot),
                _ => None,
            })
            .expect("a property with a slot");
        self.push_property(
            Atom::intern(name),
            ty,
            flags | PropertyFlags::READONLY,
            true,
            PropertyAccess::Reading { slot, read },
        );
        self
    }

    #[inline(never)]
    pub fn signal(mut self, name: &str, params: Vec<(Atom, TypeTag)>) -> Self {
        self.meta.signals.push(Arc::new(SignalInfo {
            name: Atom::intern(name),
            params,
            notify_of: None,
        }));
        self
    }

    #[inline(never)]
    pub fn method(
        mut self,
        name: &str,
        params: Vec<(Atom, TypeTag)>,
        ret: TypeTag,
        thunk: Option<MethodThunk>,
    ) -> Self {
        self.meta.methods.push(Arc::new(MethodInfo {
            name: Atom::intern(name),
            params,
            ret,
            thunk,
            reads_only: false,
        }));
        self
    }

    /// The method just added only looks something up
    /// ([`MethodDecl::reads_only`]).
    #[inline(never)]
    pub fn reads_only(mut self) -> Self {
        if let Some(m) = self.meta.methods.last_mut() {
            Arc::make_mut(m).reads_only = true;
        }
        self
    }

    /// Routes appends to the property just added through `f`.
    #[inline(never)]
    pub fn list_append(mut self, f: ListAppend) -> Self {
        if let Some(p) = self.last_property() {
            p.list_mut().append = Some(f);
        }
        self
    }

    /// Routes inserts before an item of the property just added through
    /// `f` ([`Engine::list_insert`](crate::Engine::list_insert)).
    #[inline(never)]
    pub fn list_insert(mut self, f: ListInsert) -> Self {
        if let Some(p) = self.last_property() {
            p.list_mut().insert = Some(f);
        }
        self
    }

    /// Routes what a script takes out of the property just added through
    /// `f` ([`Engine::list_truncate`](crate::Engine::list_truncate)).
    #[inline(never)]
    pub fn list_remove(mut self, f: ListRemove) -> Self {
        if let Some(p) = self.last_property() {
            p.list_mut().remove = Some(f);
        }
        self
    }

    /// Sends writes to the field just added through `f` before they are
    /// stored, so a type can clamp or refuse a value, or change other
    /// properties, where Qt's setter would: nothing hears a write `f`
    /// corrects to the value already held, nor one it refuses. QML
    /// assignments, bindings, animation steps and writes from Rust all go
    /// through it; taking the property back with `undefined` does not.
    #[inline(never)]
    pub fn write(mut self, f: WriteFilter) -> Self {
        if let Some(PropertyAccess::Field { write, .. }) =
            self.last_property().map(|p| &mut p.access)
        {
            *write = Some(f);
        }
        self
    }

    /// Tells `f` each time the property just added is given a value, a
    /// binding or an override, once it is in place: what an author gives
    /// it, from QML, a script or Rust, and the states that override it.
    /// What a binding gives it as it runs is not told, nor what animations,
    /// layouts and the toolkit itself write. A type that follows what few
    /// of its objects set (an item's anchors) then follows just those,
    /// where an effect on each object would read it on all of them.
    #[inline(never)]
    pub fn given(mut self, f: GivenHook) -> Self {
        if let Some(p) = self.last_property() {
            p.given = Some(f);
        }
        self
    }

    /// Tells `f` each time the property just added changes: a value written
    /// to it by anyone, a binding put on it, or a change that reaches its
    /// binding, which is then told before it has run again. Told once the
    /// change has spread, and at most once until it is told. What follows
    /// the property on many objects (a scene, the geometry of each item)
    /// keeps a mark per object this way, where an effect on each object
    /// would cost a graph node per object and a run per change.
    #[inline(never)]
    pub fn change(mut self, f: ChangeHook) -> Self {
        if let Some(p) = self.last_property() {
            p.change = Some(f);
        }
        self
    }

    /// Says what class of object the property just added is described as
    /// holding, and for a list lets in ([`PropertyInfo::holds`]): a type of
    /// the module this one is in, or `Module.Name` of another.
    #[inline(never)]
    pub fn holds(mut self, class: &str) -> Self {
        let (module, name) = match class.rsplit_once('.') {
            Some((module, name)) => (Some(Atom::intern(module)), name),
            None => (self.meta.module.clone(), class),
        };
        if let Some(p) = self.last_property() {
            p.holds = Some(Atom::intern(name));
            if p.is_list() {
                p.list_mut().holds_in = module;
            }
        }
        self
    }

    /// Names the change signal of the property just added, where it is not
    /// the property's name and `Changed`.
    #[inline(never)]
    pub fn change_signal(mut self, name: &str) -> Self {
        if let Some(s) = self.last_property().and_then(|p| p.notify)
            && let Some(s) = self.meta.signals.get_mut(s.0 as usize)
        {
            Arc::make_mut(s).name = Atom::intern(name);
        }
        self
    }

    /// Says how assigning `undefined` takes the property just added back.
    #[inline(never)]
    pub fn reset(mut self, reset: Reset) -> Self {
        if let Some(p) = self.last_property() {
            p.reset = Some(reset);
        }
        self
    }

    /// Says how assigning `undefined` takes back a property a base
    /// declares and cannot take back itself: an item only stores its
    /// `baselineOffset`, a control works one out.
    #[inline(never)]
    pub fn reset_inherited(mut self, name: &str, reset: Reset) -> Self {
        if let Some(p) = self.inherited_property(name) {
            p.reset = Some(reset);
        }
        self
    }

    /// Says that an object property a base declares holds `class` here,
    /// a narrower one than the base says: every `Accelerometer`'s
    /// `reading` is an `AccelerometerReading`, though a `Sensor`'s is any
    /// `SensorReading`.
    ///
    /// # Panics
    ///
    /// If no base declares an object property `name`.
    #[inline(never)]
    pub fn object_inherited(mut self, name: &str, class: &str) -> Self {
        let type_name = self.meta.name.clone();
        // Only what a base declares: an own property of the name is this
        // type's to declare, not to narrow.
        let inherited = self.meta.property_offset as usize;
        let found = self.meta.properties[..inherited]
            .iter_mut()
            .rev()
            .find(|p| p.name == name)
            .map(Arc::make_mut);
        match found {
            Some(p) if matches!(p.ty, TypeTag::Object(_)) => {
                p.ty = TypeTag::Object(Some(Atom::intern(class)));
            }
            _ => panic!("{type_name}: no base declares an object property `{name}` to narrow"),
        }
        self
    }

    /// Says that a property a base declares is read-only in this type and
    /// its subtypes, or writable again: every item's `implicitWidth` may
    /// be set, but a text or an image works its own out and a file that
    /// binds it is refused, while a text field lets a program set it once
    /// more. Native code still writes it ([`Engine::write_internal`]).
    ///
    /// [`Engine::write_internal`]: crate::Engine::write_internal
    ///
    /// # Panics
    ///
    /// If no base declares a property `name`.
    #[inline(never)]
    pub fn readonly_inherited(mut self, name: &str, readonly: bool) -> Self {
        let type_name = self.meta.name.clone();
        let inherited = self.meta.property_offset as usize;
        let Some(p) = self.meta.properties[..inherited]
            .iter_mut()
            .rev()
            .find(|p| p.name == name)
            .map(Arc::make_mut)
        else {
            panic!("{type_name}: no base declares a property `{name}`");
        };
        p.flags.set(PropertyFlags::READONLY, readonly);
        self
    }

    /// Says where the list property just added keeps its items.
    #[inline(never)]
    pub fn list_field(mut self, f: ListField) -> Self {
        if let Some(p) = self.last_property() {
            p.list_mut().field = Some(f);
        }
        self
    }

    /// Marks an inherited property required (`required property` on a name
    /// a base declares).
    #[inline(never)]
    pub fn require(mut self, name: &str) -> Self {
        if let Some(p) = self.inherited_property(name) {
            p.flags |= PropertyFlags::REQUIRED;
        }
        self
    }

    /// Notes where the `required property` just added, the last property,
    /// is declared: `at` is `url:line:column: `.
    #[inline(never)]
    pub fn required_at(mut self, at: Atom) -> Self {
        if let Some(last) = self.meta.properties.len().checked_sub(1) {
            self.meta.required_at.push((PropIndex(last as u32), at));
        }
        self
    }

    /// Adds an enum.
    #[inline(never)]
    pub fn enumeration(mut self, name: &str, keys: &[(&str, i64)]) -> Self {
        self.meta.enums.push(Arc::new(EnumInfo {
            name: Atom::intern(name),
            keys: keys.iter().map(|(k, v)| (Atom::intern(k), *v)).collect(),
            signed: keys.iter().any(|(_, v)| *v < 0),
            flags: false,
        }));
        self
    }

    /// As [`enumeration`](Self::enumeration), for an enum whose keys are
    /// combined with `|` (see [`EnumInfo::flags`]).
    pub fn flags(mut self, name: &str, keys: &[(&str, i64)]) -> Self {
        self = self.enumeration(name, keys);
        if let Some(last) = self.meta.enums.last_mut() {
            Arc::make_mut(last).flags = true;
        }
        self
    }

    /// Adds several enums (what `#[ljos(enums = f)]` passes).
    #[inline(never)]
    pub fn enumerations(mut self, enums: Vec<(&'static str, Vec<(&'static str, i64)>)>) -> Self {
        for (name, keys) in enums {
            self = self.enumeration(name, &keys);
        }
        self
    }

    #[inline(never)]
    pub fn default_property(mut self, name: &str) -> Self {
        self.meta.default_property = Some(Atom::intern(name));
        self
    }

    #[inline(never)]
    pub fn attached(mut self, f: fn() -> MetaRef) -> Self {
        self.meta.attached = Some(f);
        self
    }

    #[inline(never)]
    pub fn creatable(mut self, f: fn() -> Box<dyn LjosObject>) -> Self {
        self.meta.create = Some(f);
        self
    }

    /// Takes `final` off every property the base declared so far: a type
    /// that is an item underneath without being one in QML (a `Window`)
    /// lets its own subtypes declare `x` or `left`.
    #[inline(never)]
    pub fn unseal_base(mut self) -> Self {
        for p in &mut self.meta.properties {
            if p.flags.contains(PropertyFlags::SEALED) {
                Arc::make_mut(p).flags.remove(PropertyFlags::SEALED);
            }
        }
        self.meta.unsealed_base = true;
        self
    }

    /// Scripts see a plain object, not a QObject.
    #[inline(never)]
    pub fn plain_object(mut self) -> Self {
        self.meta.plain_object = true;
        self
    }

    /// Declares the type a functional block, with an optional palette
    /// category and one-line summary.
    #[inline(never)]
    pub fn block(mut self, category: Option<&str>, summary: Option<&str>) -> Self {
        self.meta.block = Some(Box::new(BlockInfo {
            category: category.map(str::to_string),
            summary: summary.map(str::to_string),
        }));
        self
    }

    /// A face of `of`: the same type under other names, which
    /// [`rename`](Self::rename) gives it. It is `of` to everything that asks
    /// what a type is ([`MetaObject::inherits`]), makes, paints and takes
    /// input as `of`, and has `of`'s members at `of`'s indices, so a
    /// renamed member costs nothing once its name is linked. A name it
    /// renamed is not one of its names: a module that renames a member has
    /// only the new name.
    ///
    /// It is how a module of other names is put over native types before
    /// those are renamed themselves (docs/DIALECT.md).
    #[inline(never)]
    pub fn face(self, of: impl Into<MetaRef>) -> Self {
        let of = of.into();
        let mut b = self.base_ref(of.clone());
        let m = &mut b.meta;
        // The faced type's own members are the face's own: that is what
        // a description of it says it adds to its prototype.
        m.property_offset = of.property_offset;
        m.signal_offset = of.signal_offset;
        m.method_offset = of.method_offset;
        m.native = of.native;
        m.plain_object = of.plain_object;
        m.unsealed_base = of.unsealed_base;
        m.attached = of.attached;
        m.default_property = of.default_property.clone();
        m.required_at = of.required_at.clone();
        m.face = true;
        b
    }

    /// Builds a [face](Self::face) on `base`, a face of the faced type's
    /// base, so that what it inherits is named as `base` names it: renamed
    /// here too ([`rename`](Self::rename) finds an inherited member), and
    /// described as `base`'s. Panics when `base` is not such a face.
    #[inline(never)]
    pub fn face_over(mut self, base: impl Into<MetaRef>) -> Self {
        let base = base.into();
        let m = &mut self.meta;
        assert!(m.face, "{}: only a face builds on a face", m.name);
        assert_eq!(
            m.face_depth, 0,
            "{}: a face builds on a face before it renames what a base declares",
            m.name
        );
        let faced_base = m.base.as_ref().and_then(|of| of.base.clone());
        assert!(
            base.face_of()
                .zip(faced_base.as_ref())
                .is_some_and(|(of, b)| MetaRef::ptr_eq(of, b)),
            "{}: {} is not a face of its base",
            m.name,
            base.name
        );
        m.face_base = Some(base);
        self
    }

    /// Calls the member `old` of a [face](Self::face) `new`: a property,
    /// with its change signal, a signal or a method. Panics when the type
    /// has no member `old`, which is a mistake in the module's source.
    ///
    /// A member a base of the faced type declares is renamed too, and the
    /// face then describes that base's members as its own, its prototype
    /// being the base's: a description has the member under one name only.
    /// A face [over](Self::face_over) a face of the base leaves what it
    /// inherits to that face to describe.
    #[inline(never)]
    pub fn rename(mut self, old: &str, new: &str) -> Self {
        assert!(self.meta.face, "{}: only a face renames", self.meta.name);
        let m = &self.meta;
        let over = m.face_base.is_some();
        let property = m.properties.iter().rposition(|p| p.name == old);
        let signal = m.signals.iter().rposition(|s| s.name == old);
        let method = m.methods.iter().rposition(|f| f.name == old);
        match (property, signal, method) {
            _ if over => {}
            (Some(i), ..) => self.own_from(|o| i as u32 >= o.property_offset),
            (None, Some(i), _) => self.own_from(|o| i as u32 >= o.signal_offset),
            (None, None, Some(i)) => self.own_from(|o| i as u32 >= o.method_offset),
            (None, None, None) => {}
        }
        let m = &mut self.meta;
        if let Some(i) = m.properties.iter().rposition(|p| p.name == old) {
            let p = Arc::make_mut(&mut m.properties[i]);
            p.name = Atom::intern(new);
            if let Some(s) = p.notify {
                let s = Arc::make_mut(&mut m.signals[s.0 as usize]);
                s.name = Atom::intern(&format!("{new}Changed"));
            }
            if m.default_property().is_some_and(|d| *d == old) {
                m.default_property = Some(Atom::intern(new));
            }
        } else if let Some(i) = m.signals.iter().rposition(|s| s.name == old) {
            Arc::make_mut(&mut m.signals[i]).name = Atom::intern(new);
        } else if let Some(i) = m.methods.iter().rposition(|f| f.name == old) {
            Arc::make_mut(&mut m.methods[i]).name = Atom::intern(new);
        } else {
            panic!("{} has no member `{old}` to call `{new}`", m.name);
        }
        self
    }

    /// Takes as the face's own members those of the nearest of the faced
    /// type and its bases whose own members `holds` says a renamed one is.
    fn own_from(&mut self, holds: impl Fn(&MetaObject) -> bool) {
        let mut depth = 0u8;
        let mut level = self.meta.base.clone();
        while let Some(at) = level {
            let m = &mut self.meta;
            if depth > m.face_depth {
                // Where a `required` member of the base is declared is the
                // face's to say now.
                m.required_at.extend(at.required_at.iter().cloned());
            }
            if holds(&at) {
                if depth > m.face_depth {
                    m.face_depth = depth;
                    m.property_offset = at.property_offset;
                    m.signal_offset = at.signal_offset;
                    m.method_offset = at.method_offset;
                }
                return;
            }
            depth += 1;
            level = at.base.clone();
        }
    }

    /// Not creatable from QML, even if a base is.
    #[inline(never)]
    pub fn uncreatable(mut self) -> Self {
        self.meta.create = None;
        self
    }

    #[inline(never)]
    pub fn on_complete(mut self, f: CompleteThunk) -> Self {
        self.meta.on_complete = Some(f);
        self
    }

    /// Adds what `#[ljos_impl]` declared.
    #[inline(never)]
    pub fn impl_info(mut self, info: ImplInfo) -> Self {
        let named = |params: Vec<(&'static str, TypeTag)>| {
            params
                .into_iter()
                .map(|(n, t)| (Atom::intern(n), t))
                .collect::<Vec<_>>()
        };
        for s in info.signals {
            self = self.signal(s.name, named(s.params));
        }
        for m in info.methods {
            self = self.method(m.name, named(m.params), m.ret, Some(m.thunk));
            if m.reads_only {
                self = self.reads_only();
            }
        }
        if let Some(f) = info.on_create {
            self.meta.on_create = Some(f);
        }
        if let Some(f) = info.on_complete {
            self.meta.on_complete = Some(f);
        }
        self
    }

    #[inline(never)]
    pub fn build(mut self) -> MetaObject {
        // A table copied from the base and then grown keeps up to as much
        // room again as it holds, for every type, for as long as it lives.
        let m = &mut self.meta;
        m.properties.shrink_to_fit();
        m.signals.shrink_to_fit();
        m.methods.shrink_to_fit();
        m.enums.shrink_to_fit();
        m.required_at.shrink_to_fit();
        let shadowed = m.find_shadowed();
        if !shadowed.is_empty() {
            m.own_names.get_or_insert_default().shadowed = shadowed.into();
        }
        *self.meta
    }

    /// Builds a reference-counted description (types declared in QML).
    #[inline(never)]
    pub fn build_shared(self) -> MetaRef {
        MetaRef::Shared(Arc::new(self.build()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(name: &str, base: MetaRef, properties: &[&str]) -> MetaRef {
        let b = MetaBuilder::new(name).base(base).place(Place {
            url: Atom::intern(&format!("file:///{name}.qml")),
            inline: None,
        });
        (properties.iter())
            .fold(b, |b, p| {
                b.property(p, TypeTag::Var, PropertyFlags::empty(), true)
            })
            .build_shared()
    }

    /// A type dump asks every type of every module for what it shadows; a
    /// name table kept on each for that was most of what the dump held.
    #[test]
    fn what_a_type_shadows_is_known_with_no_name_table() {
        let native = MetaBuilder::new("Native")
            .property("n", TypeTag::Var, PropertyFlags::empty(), true)
            .build_shared();
        let base = file("Base", native, &["p", "q"]);
        let derived = file("Derived", base.clone(), &["n", "p", "r"]);
        let last = file("Last", derived.clone(), &["p", "q"]);

        assert!(base.shadowed().is_empty());
        assert_eq!(*derived.shadowed(), ["n", "p"]);
        assert_eq!(*last.shadowed(), ["n", "p", "q"]);
        let types = [&base, &derived, &last];
        assert!(types.iter().all(|m| m.lookup.get().is_none()));
    }

    #[derive(Debug, Default, crate::LjosObject)]
    #[ljos(name = "EdgeGroup", uncreatable)]
    struct Edge {
        #[ljos(notify)]
        wide: f64,
    }

    #[derive(Debug, Default, crate::LjosObject)]
    #[ljos(module = "Test", name = "Edged")]
    struct Edged {
        #[ljos(notify)]
        first: f64,
        #[ljos(notify)]
        second: f64,
        #[ljos(group)]
        edge: Edge,
    }

    /// The signal is found in the group's type, which numbers its
    /// properties from the start: the object has another at that place.
    #[test]
    fn a_groups_signal_notifies_the_member_the_object_has() {
        let meta = <Edged as crate::LjosType>::static_meta();
        let signal = meta.signal_index("edge.wideChanged").unwrap();
        let member = meta.property_index("edge.wide");
        assert!(member.is_some());
        assert_eq!(meta.notifies(signal), member);
        assert_ne!(meta.signal(signal).unwrap().notify_of, member);

        let own = meta.signal_index("secondChanged").unwrap();
        assert_eq!(meta.notifies(own), meta.property_index("second"));
    }
}
