//! The engine's maps and sets, with or without the standard library.
//!
//! With `std` they are std's and `rustc_hash`'s own, so the types the engine
//! shows (`Context::ids`, say) are the ones other crates name. Without it
//! they are hashbrown's, which std's are built on: the same tables and the
//! same Fx hasher where the engine picked it, and foldhash for the rest
//! (seeded without the operating system's randomness, which a device does
//! not have).

#[cfg(feature = "std")]
pub(crate) use rustc_hash::{FxHashMap, FxHashSet};
#[cfg(feature = "std")]
pub(crate) use std::collections::{HashMap, HashSet};

#[cfg(not(feature = "std"))]
pub(crate) use hashbrown::{HashMap, HashSet};

/// `rustc_hash::FxHashMap`, which needs std.
#[cfg(not(feature = "std"))]
pub(crate) type FxHashMap<K, V> = hashbrown::HashMap<K, V, rustc_hash::FxBuildHasher>;
/// `rustc_hash::FxHashSet`, which needs std.
#[cfg(not(feature = "std"))]
pub(crate) type FxHashSet<T> = hashbrown::HashSet<T, rustc_hash::FxBuildHasher>;

pub(crate) use alloc::collections::{BTreeMap, BTreeSet, VecDeque};
