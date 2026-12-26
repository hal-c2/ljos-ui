//! The tier-2 JS host (ARCHITECTURE.md sections 3.2, 5.4, 8.5, 9.2, 9.3).
//!
//! One [`JsHost`] owns one QuickJS `Runtime` and `Context` and lives on the
//! UI thread (it is `!Send`). Everything that runs JS goes through
//! [`JsHost::enter`], which arms the interrupt deadline and maps every way a
//! run can fail onto a [`JsFault`]. The crate does not know about the Engine:
//! the Engine plugs in through the [`HostObjects`] trait.
//!
//! # Module format
//!
//! Each compiled QML file is one ES module whose exported functions take their
//! resolved references as parameters. We declare and evaluate it with
//! `Module::declare`, then walk the module namespace and keep every exported
//! function as a `Persistent<Function>` in a slotmap, addressed by [`FnId`].
//! Modules cannot `import` yet (no loader is installed); that arrives with
//! `.pragma library` scripts. QuickJS has no module-unload API, so
//! [`JsHost::unload_module`] only drops our handles.
//!
//! # Re-entrancy
//!
//! rquickjs holds a runtime lock for the duration of `Context::with`, and a
//! nested `with` panics. Host callbacks receive a [`Scope`] that lets them
//! call back into JS on the context that is already entered, and a nested
//! [`JsHost::enter`] reuses that context too: a lazy binding pulled from
//! inside JS runs its own JS under the outer run's deadline (ARCHITECTURE.md
//! section 6.1). Only the operations that must own the lock (`pump_jobs`,
//! collection, memory statistics) refuse to run inside a run.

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

mod ahead;
mod bytecode;
mod color;
mod config;
mod fault;
mod heap;
mod held;
mod host;
mod objects;
mod stack;
mod thread_time;
mod value;

pub use ahead::compile_ahead;
pub use bytecode::{Bytecode, BytecodeOptions};
pub use config::{FALLBACK_MAX_STACK, JsConfig, Slice, default_memory_limit};
pub use fault::{JsFault, SourceMapper, SourceText};
pub use held::Held;
pub use host::{
    DirectCall, DirectParam, FnId, HeapOwner, HeapPressure, HostFn, JsClock, JsHost, MemoryStats,
    ModuleHandle, OwnerUse, Pumped, Scope, Timing, describe_thrown,
};
pub use objects::{
    HostError, HostObjects, HostTypeId, MethodDef, MethodFace, PlainValue, PropDef, Seen,
    SignalDef, TypeDef,
};
pub use value::{DateAt, JsRef, JsValue, ValueKind};

/// The stack size to give QuickJS on the calling thread, for a most of
/// `given` (`None`: all the thread has, less a reserve for native code).
/// A runtime made on a thread of its own (a worker's) asks here, on that
/// thread, so that its scripts may use the thread's stack and still throw
/// before it runs out.
pub fn stack_for_this_thread(given: Option<usize>) -> usize {
    stack::for_js(given)
}

/// The lowest address of the calling thread's stack, where it runs out;
/// `None` where the platform does not say. Read once per thread: on a
/// process's main thread finding it reads `/proc`. Native code that
/// recurses on what a script made (a copy of a nested value) stops short of
/// it rather than overflow when the script left it little room.
pub fn stack_end_of_this_thread() -> Option<usize> {
    stack::end()
}

/// Re-export so callers write closures against the exact rquickjs we link.
pub use rquickjs;
