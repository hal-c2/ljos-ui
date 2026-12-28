//! `ljos_engine`: the engine core (ARCHITECTURE.md §6).
//!
//! - [`Value`], the 16-byte dynamic value, with ECMAScript coercions;
//!   strings are [`Atom`]s.
//! - [`MetaObject`], the type description, built by
//!   `#[derive(LjosObject)]` / `#[ljos_impl]` for native types and by
//!   [`MetaBuilder`] for types declared in QML.
//! - [`Engine`]: the object store, reactive properties on
//!   [`ljos_reactive::Graph`], signals, contexts and the type registry.
//!
//! The engine is a runtime crate: it knows nothing of QML source. The
//! compiler talks to it through `ljos_ir`, natives through the macros.
//!
//! ```
//! use ljos_engine::{Engine, LjosObject, ljos_impl};
//!
//! #[derive(Default, LjosObject)]
//! #[ljos(module = "Example", name = "Counter")]
//! pub struct Counter {
//!     #[ljos(notify)]
//!     count: i32,
//! }
//!
//! #[ljos_impl]
//! impl Counter {
//!     #[ljos(invokable)]
//!     fn increment(cx: &ljos_engine::Cx) -> Result<(), ljos_engine::EngineError> {
//!         let n = cx.get(Counter::COUNT)?;
//!         cx.set(Counter::COUNT, n + 1)
//!     }
//! }
//!
//! let engine = Engine::new();
//! engine.register_module(ljos_engine::module!("Example" 1.0 => [Counter]));
//! let c = engine.create_by_name("Example", "Counter", None).unwrap();
//! engine.invoke_by_name(c, "increment", &[]).unwrap();
//! assert_eq!(engine.get(c, Counter::COUNT), Ok(1));
//! ```

// Android has no native thread locals, and std's fallback for them turns a
// `const { }` initialiser into the same lazy function as any other, which
// this lint then reports. Every initialiser here is checked on Linux.
#![cfg_attr(
    target_os = "android",
    allow(
        clippy::missing_const_for_thread_local,
        reason = "a false report where thread locals are not native"
    )
)]
// Without the `js` feature, much of the machinery that serves scripts
// (handles, faces, the calling context) has no caller. Tracing each of those
// helpers through a cfg would split code that changes together. The default
// `js` build still catches dead code.
#![cfg_attr(not(feature = "js"), allow(dead_code))]
// Without `std` the engine needs an allocator and nothing else: no files,
// no threads, no system clock. What only std gives is behind the feature;
// `collections` and `float` stand in for std's maps and float functions.
#![cfg_attr(not(feature = "std"), no_std)]

extern crate alloc;

// Lets the derive's `::ljos_engine::…` paths work inside this crate too.
extern crate self as ljos_engine;

pub mod aot;
mod atom;
pub mod backoff;
mod boundary;
mod builtins;
mod chooser;
mod clock_global;
mod collections;
mod components;
mod context;
mod cx;
mod delayed_errors;
mod delegate_row;
mod delegates;
mod describe;
#[cfg(feature = "js")]
mod devtools;
mod diagnostic_url;
pub use diagnostic_url::diagnostic_url;
mod difference;
pub use difference::Difference;
mod engine;
mod env;
mod error;
mod family_list;
#[cfg(not(feature = "std"))]
mod float;
pub use family_list::FamilyList;
mod fault;
#[cfg(feature = "std")]
mod followed_files;
mod foreign;
mod freeze;
#[cfg(feature = "js")]
mod group_objects;
mod held_members;
pub use held_members::HeldMember;
mod hooks;
mod i18n;
mod ids;
mod in_use;
mod incubate;
mod incubator;
mod instantiator;
mod introspect;
mod item_model;
mod item_selection;
#[cfg(feature = "js")]
mod js;
#[cfg(not(feature = "js"))]
#[path = "js_absent.rs"]
mod js;
mod js_common;
mod lent_members;
pub use js_common::NEEDS_JS;
pub use lent_members::{Lent, OwnMember};
mod list;
mod list_faces;
mod listmodel;
mod loader;
mod log;
mod lookups;
mod made_on_read;
pub use made_on_read::{BindOnRead, KeepOnRead, Kept, MakeOnRead};
mod journal;
mod keyed;
pub use keyed::{Keyed, KeyedRows, KeyedSource};
pub mod ljos_enums;
mod made_when_reached;
#[cfg(feature = "js")]
mod md5;
mod member_aliases;
mod memory;
mod meta;
mod model;
mod module_header;
pub use module_header::{
    HEADER_VERSION, MODULE_MAGIC, MODULE_SYMBOL, ModuleHeader, ModuleStr, RUNTIME_MAGIC,
    RUNTIME_SYMBOL, RuntimeHeader, SetId, UriList, hex as set_id_hex,
};
#[cfg(feature = "std")]
mod module_loader;
#[cfg(not(feature = "std"))]
#[path = "module_loader_absent.rs"]
mod module_loader;
#[cfg(feature = "std")]
pub use module_loader::{
    LOG_CATEGORY as MODULES_LOG_CATEGORY, LoadableModule, LoadedModule, MappedSize, RuntimeLibrary,
};
mod number;
mod number_slot;
mod object;
mod parts;
pub use parts::{Part, RegisteredType};
mod plan;
mod profile;
mod property_map;
mod qml_types;
mod qt_enums;
#[cfg(feature = "js")]
mod qt_global;
mod qt_keys;
mod qtqml;
mod rarely;
#[cfg(feature = "js")]
mod records;
mod registry;
mod reset;
mod role_text;
mod runtime_owned;
mod script_arrays;
mod script_owned;
mod shaken;
pub use shaken::LEFT_OUT;
mod signal;
mod slow;
mod sort_filter;
mod stand_in;
mod synchronizer;
mod table_model;
mod text_match;
mod timing;
mod trace;
mod tree;
mod tree_model;
mod turns;
mod types;
pub mod update;
#[cfg(feature = "js")]
mod url_global;
#[cfg(feature = "std")]
mod user;
#[cfg(feature = "std")]
pub use user::{
    COMPILER_CAPABILITY, ReloadHost, SlotSource, SourceSlot, UserLayer, UserLayers, UserQml,
    UserQmlParts, UserRun, UserStart,
};
mod diag;
mod unwind;
mod url_text;
mod value;
mod value_custom;
pub use value_custom::{CustomMember, CustomType, CustomValue};
#[cfg(feature = "js")]
mod value_casts;
#[cfg(feature = "js")]
mod value_faces;
mod value_types;
mod whole_group;

pub use atom::Atom;
pub use boundary::{APPLICATION_PROC, Boundary, BoundaryConfig, SubtreeSnapshot, SupervisorInfo};
pub use builtins::QtObject;
pub use chooser::{DelegateChoice, DelegateChooser};
pub use clock_global::{ClockType, InstantType, LocalTime};
pub use components::{ComponentKind, LoadedComponent};
pub use context::Context;
pub use cx::Cx;
pub use delayed_errors::BindingLayer;
pub use delegate_row::DelegateRow;
pub use delegates::{DelegateHost, Delegates, RemovalOrder};
pub use delegates::{Made, Urgency, ViewDelegates, ViewHost};
pub use describe::{
    DescribedMember, DescribedValue, QtNamespaceEnum, VALUE_TYPES, ValueType, qt_namespace,
};
#[cfg(feature = "js")]
pub use devtools::{BindingGraph, DependencyReport, EvalJson, MAX_EVAL_TIME};
pub use engine::{
    DestroyListener, Engine, IncubatedListener, OverrideContent, ParentListener, WeakEngine,
    resolve_urls_on_assignment_asked,
};
pub use error::{EngineError, JsError};
pub use fault::{FaultReport, StackFrame, TakenBy, fault_kind};
#[cfg(feature = "std")]
pub use followed_files::{FollowedFiles, file_identity};
pub use foreign::{ForeignBinding, ForeignKeeper, ForeignMember, ForeignValue};
pub use hooks::{Interception, Interceptor, Placement};
pub use ids::{ConnectionId, ContextId, MethodIndex, ObjectId, PropIndex, PropKey, SignalIndex};
pub use in_use::OutOfUse;
pub use incubate::Incubator;
pub use incubator::dynamic::{ComponentText, ComponentTextCompiler, ComponentTextError};
pub use incubator::initial::Settled;
pub use incubator::reload::{Migrate, ReloadError, ReloadFault, ReloadOutcome};
pub use incubator::request::{Allocated, By, Request};
pub use incubator::singletons::{
    LjosSingleton, ScopedEvent, ScopedSingleton, SingletonScope, WindowScope,
};
pub use incubator::tier1::{Tier1Stats, lowered};
pub use incubator::{Caller, CreationHandle, CreationJob, Initial, SharedCreation};
pub use instantiator::Instantiator;
pub use introspect::{BindingTier, ObjectReport, PropertyReport, SourcePlace};
pub use item_selection::{ItemSelectionModel, invalid_model_index, model_index};
pub use journal::{Journal, JournalEntry, JournalKind, MAX_JOURNAL_RUNS};
pub use list::{CoveredList, LjosList};
pub use listmodel::{CarriedCell, CarriedRows, ListElement, ListModel};
#[cfg(feature = "js")]
pub use ljos_js::{JsClock, Timing as JsTiming};
pub use loader::{ComponentSource, MapSource, OnDisk, PACK_VERSION, ResourceBytes, encoded_url};
#[cfg(feature = "std")]
pub use loader::{file_url, url_path};
#[cfg(feature = "std")]
pub use log::log_to_stderr;
pub use log::{LogEntry, LogLevel, LogListenerId};
pub use lookups::Lookups;
#[cfg(feature = "lookup-counts")]
pub use lookups::lookups;
pub use memory::{CompiledMemory, OwnerMemory, ScriptHolder, ScriptHolders, TypeMemory};
pub use meta::{
    AttachedTypeId, BlockInfo, ChangeHook, CompleteThunk, Declared, EnumInfo, Getter, GivenHook,
    GroupGet, GroupGetMut, ImplInfo, ListAppend, ListField, ListInsert, ListRemove, LjosImplInfo,
    MemberIndex, MetaBuilder, MetaObject, MetaRef, MethodDecl, MethodInfo, MethodThunk, Prop,
    PropertyAccess, PropertyFlags, PropertyInfo, Reset, ResetApply, ResetValue, Setter, SignalDecl,
    SignalInfo, WriteFilter,
};
pub use model::{
    DelegateFreed, DelegateGone, DelegateListener, DelegateMade, DelegateNews, DelegateRows,
    DelegateSource, LetGo, Listeners, ObjectRows, Reader, RowObjects, RowsEdit, RowsGuard,
    TookFreed,
};
pub use model::{Fresh, LjosListModel, ModelSeen, ModelSignals, list_model};
pub use model::{ItemModel, ModelChange, ModelListener, ModelListeners, RowKey, models_read};
pub use number::{number_to_string, string_to_number, to_int32};
pub use number_slot::NumberSlot;
pub use object::{
    LjosObject, LjosType, ObjectFlags, ScriptMethod, TypeKey, downcast_chain, downcast_chain_mut,
    find_native, find_native_mut,
};
pub use profile::{BindingLoopSeen, HotCause, HotEntry, HotKind, HotRun, MAX_RUNS, Profile};
pub use property_map::PropertyMap;
pub use qtqml::{
    Component, ComponentAttached, Connections, LocaleEnums, RunningTimer, Timer, handler_name,
};
pub use registry::{
    BlockEntry, EnumEntry, MethodEntry, ModuleDef, ModuleDump, NativeType, ParamEntry,
    PropertyEntry, PropertyKind, Registry, SignalEntry, TypeDump, TypeDumpError, TypeEntry,
    TypeSignals, Version,
};
pub use script_owned::ScriptMemory;
pub use signal::Handler;
pub use slow::SlowCall;
pub use sort_filter::{
    FilterBase, RoleFilter, RoleSorter, SortFilterProxyModel, SorterBase, StringSorter, ValueFilter,
};
pub use stand_in::{StandInError, StandIns};
pub use table_model::TableModel;
pub use text_match::TextMatch;
pub use timing::EngineTimes;
pub use trace::{TraceSink, Traced};
pub use tree::{ItemTree, TreeChange, TreeListener, TreeListeners, tree_model};
pub use tree_model::{TableModelColumn, TreeModel};
pub use turns::{
    BUDGET_VARIABLE, DEFAULT_TURN_BUDGET, DEFAULT_WATCHDOG_THRESHOLD, JS_SLICE_VARIABLE,
    KEPT_TURNS, Phase, PhaseGuard, RecordedHandler, RecordedTurn, TurnCause, TurnGuard,
    TurnInProgress, TurnMarker, TurnRecord, WATCHDOG_VARIABLE, watchdog_threshold,
};
pub use types::{AsPassed, ConvertError, Copied, LjosValue, Promised, Strings, TypeTag, Url};
pub use value::{
    Color, EnumValue, Font, GivenMembers, JsHandle, Point, Rect, Size, Unwritten, Value,
};
pub use value_types::{
    IntPoint, Quaternion, Vector2d, Vector3d, Vector4d, general as number_to_general,
};

pub use ljos_macros::{LjosObject, ljos_impl, ljos_singleton};
// rename-qml: keep-start
/// The names from before the rename away from "QML", for one release.
#[doc(hidden)]
pub mod deprecated;
#[doc(hidden)]
pub use deprecated::*;
// rename-qml: keep-end
pub use ljos_reactive::{NodeId, OverrideId, Provenance, RestoreMode, ScopeId, WriteKind};

/// Paths for generated code. Not a public API.
#[doc(hidden)]
pub mod __private {
    pub use alloc::boxed::Box;
    pub use alloc::string::ToString;
    pub use alloc::vec::Vec;
    pub use core::any::{Any, TypeId};
    pub use core::option::Option;
    pub use core::result::Result;
    // std's with `std`; guarded by a critical section without it.
    pub use ljos_runtime::sync::{LazyLock, OnceLock};

    pub use crate::meta::{ImplFallback, ImplViaTrait, Probe};

    /// Describes a native type. It happens at the type's first use, which may
    /// be in the app's own work; the description is the runtime's memory.
    pub fn describe(of: fn() -> crate::MetaObject) -> crate::MetaObject {
        ljos_runtime::runtime_work(of)
    }

    /// Which of the two setter forms a `#[ljos(write = ..)]` path is: the
    /// derive passes trampolines for both, and the method's signature
    /// picks one (the marker `M` is inferred).
    #[diagnostic::on_unimplemented(
        message = "a setter is `fn(&self, T) -> Option<T>` or `fn(cx: &Cx, T) -> Option<T>`, with `T` the field's type"
    )]
    pub trait WriteFn<S, T, M> {
        fn filter(&self, native: NativeWrite, cx: CxWrite) -> crate::WriteFilter;
        fn on_native(&self, this: &S, v: T) -> Option<T>;
        fn on_cx(&self, cx: &crate::Cx<'_>, v: T) -> Option<T>;
    }

    #[derive(Debug)]
    pub struct ByRef;
    #[derive(Debug)]
    pub struct ByCx;
    type NativeWrite =
        fn(&dyn LjosObject, &crate::Value) -> Result<Option<crate::Value>, crate::ConvertError>;
    type CxWrite = crate::meta::CxWrite;

    impl<S, T, F: Fn(&S, T) -> Option<T>> WriteFn<S, T, ByRef> for F {
        fn filter(&self, native: NativeWrite, _: CxWrite) -> crate::WriteFilter {
            crate::WriteFilter::Native(native)
        }
        fn on_native(&self, this: &S, v: T) -> Option<T> {
            self(this, v)
        }
        fn on_cx(&self, _: &crate::Cx<'_>, _: T) -> Option<T> {
            unreachable!("ljos_engine: a `&self` setter was given a Cx")
        }
    }

    impl<S, T, F: Fn(&crate::Cx<'_>, T) -> Option<T>> WriteFn<S, T, ByCx> for F {
        fn filter(&self, _: NativeWrite, cx: CxWrite) -> crate::WriteFilter {
            crate::WriteFilter::Cx(cx)
        }
        fn on_native(&self, _: &S, _: T) -> Option<T> {
            unreachable!("ljos_engine: a `Cx` setter was given the struct")
        }
        fn on_cx(&self, cx: &crate::Cx<'_>, v: T) -> Option<T> {
            self(cx, v)
        }
    }

    use crate::object::LjosObject;

    /// The struct a generated accessor was registered for. The engine has
    /// already matched the type id, so failure is a bug in the derive.
    pub fn downcast<T: LjosObject>(o: &dyn LjosObject) -> &T {
        o.as_any()
            .downcast_ref::<T>()
            .expect("ljos_engine: accessor called on the wrong native type")
    }

    pub fn downcast_mut<T: LjosObject>(o: &mut dyn LjosObject) -> &mut T {
        o.as_any_mut()
            .downcast_mut::<T>()
            .expect("ljos_engine: accessor called on the wrong native type")
    }

    /// The argument at `i`, `undefined` when missing (JS semantics).
    pub fn arg(args: &[crate::Value], i: usize) -> &crate::Value {
        static UNDEFINED: crate::Value = crate::Value::Undefined;
        args.get(i).unwrap_or(&UNDEFINED)
    }

    /// What an exposed method's return is to QML: the value it gives and
    /// whether it failed. The macro sees only the tokens of the return
    /// type, so it cannot tell an alias of `Result` (`type Answer<T> =
    /// Result<T, EngineError>`) from a value; the compiler can.
    #[diagnostic::on_unimplemented(
        message = "an exposed method returns a value QML takes (`LjosValue`), `()`, or a `Result` of one whose error converts into `EngineError`; `{Self}` is none of them"
    )]
    pub trait Returns {
        /// The value QML is given.
        type Value: crate::LjosValue;
        fn returned(self) -> Result<Self::Value, crate::EngineError>;
    }

    impl<T: crate::LjosValue> Returns for T {
        type Value = T;
        fn returned(self) -> Result<T, crate::EngineError> {
            Ok(self)
        }
    }

    impl<T: crate::LjosValue, E: Into<crate::EngineError>> Returns for Result<T, E> {
        type Value = T;
        fn returned(self) -> Result<T, crate::EngineError> {
            self.map_err(Into::into)
        }
    }

    /// `#[ljos(object = "T")]`: an object the member takes or gives is a `T`,
    /// and a list of objects a `list<T>`, so the checker types what a
    /// script reads from it.
    pub fn narrow(tag: crate::TypeTag, object: Option<&str>) -> crate::TypeTag {
        match (tag, object) {
            (crate::TypeTag::Object(None), Some(t)) => {
                crate::TypeTag::Object(Some(crate::Atom::intern(t)))
            }
            (crate::TypeTag::List(None), Some(t)) => {
                crate::TypeTag::List(Some(crate::Atom::intern(t)))
            }
            (tag, _) => tag,
        }
    }

    /// `narrow` for what a method gives: one that gives `null` where there
    /// is no object returns a `Value`, whose tag says nothing, and an
    /// object of the type it names is what a script reads there too.
    pub fn gives(tag: crate::TypeTag, object: Option<&str>) -> crate::TypeTag {
        match (tag, object) {
            (crate::TypeTag::Var, Some(t)) => crate::TypeTag::Object(Some(crate::Atom::intern(t))),
            (tag, _) => narrow(tag, object),
        }
    }
}
