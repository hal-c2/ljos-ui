//! Engine errors.

use alloc::borrow::ToOwned;
use alloc::string::String;
use alloc::string::ToString;
use ljos_reactive::ReactiveError;

use crate::ids::ObjectId;
use crate::types::ConvertError;

/// What can go wrong when Rust or JS talks to the engine. The messages
/// follow Qt's wording where Qt has one, so warnings read the same.
#[derive(Clone, Debug, PartialEq, thiserror::Error)]
pub enum EngineError {
    /// The object was destroyed (or the id never existed).
    #[error("object {0:?} has been destroyed")]
    DeadObject(ObjectId),
    #[error("{ty} has no property \"{name}\"")]
    UnknownProperty { ty: String, name: String },
    #[error("{ty} has no signal \"{name}\"")]
    UnknownSignal { ty: String, name: String },
    #[error("{ty} has no method \"{name}\"")]
    UnknownMethod { ty: String, name: String },
    /// A typed handle (`Rectangle::RADIUS`) used on an object that is not a
    /// `Rectangle`.
    #[error("{ty} is not a {expected}")]
    WrongType { ty: String, expected: String },
    /// An item given itself, or something inside it, for its parent.
    #[error("the parent is the item itself or inside it")]
    InsideItself,
    /// Native code put an object straight in a list of placed children
    /// ([`PropertyFlags::PLACED`](crate::meta::PropertyFlags::PLACED))
    /// whose owner is not its visual parent.
    #[error(
        "\"{0}\" lists the objects whose visual parent its owner is, and this one's is another: list_append places it"
    )]
    NotPlaced(String),
    /// A layer (an override, a hold) on a list whose entries its append
    /// hook places: [`Engine::cover_list`](crate::Engine::cover_list)
    /// gives it another list for a while.
    #[error("\"{0}\" cannot be held: each object goes in it through its append hook")]
    HeldList(String),
    #[error("Invalid property assignment: \"{0}\" is a read-only property")]
    ReadOnly(String),
    /// An alias through an object that a property holds
    /// (`property alias open: panel.sub.open`) was given a value while
    /// `through` holds none.
    #[error("Cannot set \"{name}\": \"{through}\" holds no object")]
    NothingHeld { name: String, through: String },
    /// A list its type works out ([`crate::PropertyFlags::FIXED`]) was
    /// asked to change: `0` is what Qt says it has no function for.
    #[error("List doesn't define {0} function")]
    FixedList(&'static str),
    /// A list was to be filled with `null`s up to a length over
    /// [`Engine::LIST_FILL_LIMIT`](crate::Engine::LIST_FILL_LIMIT).
    #[error("Invalid list length.")]
    ListLength,
    /// `border` in `border.width` is not itself assignable.
    #[error("Cannot assign to grouped property \"{0}\"; assign its members")]
    GroupProperty(String),
    /// A setter that gets a `Cx` wrote the property it is the setter of:
    /// the value it returns is what is stored.
    #[error(
        "{ty}.{name} cannot be written from inside its own setter; the setter returns the value to store"
    )]
    WriteInOwnSetter { ty: String, name: String },
    #[error(transparent)]
    Convert(#[from] ConvertError),
    #[error("{name}: expected {expected} arguments, got {got}")]
    ArgumentCount {
        name: String,
        expected: usize,
        got: usize,
    },
    /// A method thunk (or a native method returning `Err`) failed.
    #[error("{0}")]
    Invoke(String),
    /// A method declared in QML; only the JS host can run it.
    #[error("{0} has no native implementation")]
    NotNative(String),
    #[error("{0} is not creatable")]
    NotCreatable(String),
    #[error("{0} has no attached type")]
    NoAttachedType(String),
    /// `hint` is empty, or `: ` and what brings the type
    /// ([`Engine::register_type_hint`](crate::Engine::register_type_hint)).
    #[error("type \"{name}\" is not in module \"{uri}\"{hint}")]
    UnknownType {
        uri: String,
        name: String,
        hint: String,
    },
    /// A type of a module written in a library file that did not load:
    /// the module no longer has the type, and `cause` is why, so the
    /// reader is told the file's own error and not only that the type is
    /// missing.
    #[error("type \"{name}\" is not in module \"{uri}\": {}", not_loaded(.file, .cause))]
    TypeNotLoaded {
        uri: String,
        name: String,
        /// Where the library says the file is.
        file: String,
        cause: alloc::boxed::Box<EngineError>,
    },
    /// A type whose module library is named by the program's set and cannot
    /// be loaded. `why` names the library and what is wrong with it.
    #[error("type \"{name}\" is not in module \"{uri}\": {why}")]
    LibraryNotLoaded {
        uri: String,
        name: String,
        why: String,
    },
    /// `bind` and override writes on a property that has no reactive node
    /// cannot happen; this reports graph misuse that slipped through.
    #[error(transparent)]
    Reactive(#[from] ReactiveError),
    /// A component could not be loaded or made.
    #[error("{0}")]
    Load(String),
    /// `required property` left unset by whoever created the object: a
    /// line for each, as Qt words it, where it is declared.
    #[error("{0}")]
    RequiredNotSet(String),
    /// A file gives a member through a property that holds no object
    /// (`sub.x: 5` where `sub` is null), as Qt words it, where the file
    /// writes the property.
    #[error("{0}")]
    NullMember(String),
    /// The `Component` is written in a tree that was told it is going
    /// ([`Engine::past_making`](crate::Engine::past_making)): what it would
    /// make would see that tree half torn down.
    #[error("QQmlComponent: Cannot create a component in an invalid context")]
    InvalidContext,
    /// A script gave a native function a value it does not take where it
    /// needs one of its own kind. A script catches it as a `TypeError`.
    #[error("Passing incompatible arguments to C++ functions from JavaScript is not allowed.")]
    IncompatibleArguments,
    /// A JS exception or fault.
    #[error("{0}")]
    Js(String),
    /// JS that ran past its time budget and was stopped. Apart from
    /// [`EngineError::Js`] so a caller can tell a timeout by its kind,
    /// not by searching the words.
    #[error("{0}")]
    JsInterrupted(String),
    /// JS that found the script heap full. Apart from [`EngineError::Js`]
    /// so a caller can load again once there is room, as it may after an
    /// interrupt, not give up as on an error in the script.
    #[error("{0}")]
    JsOutOfMemory(String),
    /// Native work panicked while it ran: a fault of the work, not of the
    /// script or component that asked for it, so what it stopped may be
    /// tried again ([`crate::backoff`]).
    #[error("{0}")]
    Panic(String),
}

/// Why [`Engine::try_call_js`](crate::Engine::try_call_js) or
/// [`Engine::try_call_value`](crate::Engine::try_call_value) gave no value:
/// what Qt's `QJSValue::call` answers with an error value for.
#[derive(Clone, Debug, PartialEq, thiserror::Error)]
pub enum JsError {
    /// The function threw. `message` is what the thrown value prints as
    /// (`Error: why it failed`); `value` is the value thrown, an `Error`
    /// or any object as a [`Value::Js`](crate::Value::Js) whose members
    /// [`Engine::js_member`](crate::Engine::js_member) reads, or a
    /// primitive; `file` and `line` place the throw, in QML terms when
    /// the code came from QML; `stack` is the QML trace, given when the
    /// throw passed through more than one function.
    ///
    /// `value` holds a JS object by reference, which keeps it from being
    /// collected while the error is held; once the engine is gone it holds
    /// nothing, and dropping it is still safe.
    #[error("{message}")]
    Thrown {
        message: String,
        value: crate::Value,
        file: Option<String>,
        line: Option<u32>,
        stack: Option<String>,
    },
    /// What was called is not a JS function (`QJSValue::isCallable` false).
    #[error("not a function")]
    NotCallable,
    /// The call did not finish: interrupted over its time budget, out of
    /// heap, or the JS host could not start.
    #[error("{0}")]
    Failed(String),
}

impl JsError {
    /// What went wrong, for a person: the `message` of what was thrown
    /// when it has one that is a string (`no` for `new Error('no')`, a
    /// subclass or a plain object alike), else what it prints as. A
    /// failure that was not a throw gives its description.
    pub fn message(&self, engine: &crate::Engine) -> String {
        match self {
            JsError::Thrown { message, value, .. } => {
                let own = match value {
                    crate::Value::Js(_) => engine.js_member(value, "message"),
                    crate::Value::Object(o) => engine
                        .property_index(*o, "message")
                        .ok()
                        .map(|_| engine.read_by_name(*o, "message")),
                    _ => None,
                };
                match own {
                    Some(crate::Value::String(s)) => s.to_string(),
                    _ => message.clone(),
                }
            }
            other => other.to_string(),
        }
    }
}

/// Lets a native method return `Result<T, String>` (or `&str`): the
/// message becomes an [`EngineError::Invoke`].
impl EngineError {
    /// [`EngineError::DeadObject`], for `ok_or_else`: built eagerly, the
    /// error is dropped on every lookup that finds its object, and the hot
    /// lookups run hundreds of thousands of times a second.
    #[cold]
    pub fn dead(obj: ObjectId) -> Self {
        Self::DeadObject(obj)
    }

    #[cfg(feature = "js")]
    /// [`EngineError::Js`], or the kind of fault that is not the script's
    /// own ([`EngineError::is_resource_fault`]), for `map_err` on a
    /// [`ljos_js::JsFault`].
    pub(crate) fn js(e: ljos_js::JsFault) -> Self {
        match e {
            ljos_js::JsFault::JsInterrupted { .. } => Self::JsInterrupted(e.to_string()),
            ljos_js::JsFault::JsOutOfMemory { .. } => Self::JsOutOfMemory(e.to_string()),
            ljos_js::JsFault::Panic { .. } => Self::Panic(e.to_string()),
            e => Self::Js(e.to_string()),
        }
    }
}

impl From<String> for EngineError {
    fn from(s: String) -> Self {
        EngineError::Invoke(s)
    }
}

impl From<&str> for EngineError {
    fn from(s: &str) -> Self {
        EngineError::Invoke(s.to_owned())
    }
}

/// That the library file `file` did not load, and why. A cause that
/// already starts with the file (`file:3:5: …`) is not given it twice.
pub(crate) fn not_loaded(file: &str, cause: &EngineError) -> String {
    let cause = cause.to_string();
    if cause.starts_with(file) {
        alloc::format!("its file did not load: {cause}")
    } else {
        alloc::format!("its file {file} did not load: {cause}")
    }
}
