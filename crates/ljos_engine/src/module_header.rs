//! What the runtime and each module library of a set export for the other
//! to read before any of the module's code runs
//! (docs/research/15-runtime-modules.md §3.2).
//!
//! A module is a Rust `dylib` built in the same build as the runtime it
//! loads into: it calls the runtime's Rust functions directly, generics
//! and all, and that is sound only when both were built by the same
//! compiler, for the same target, with the same profile, features and
//! sources. The set id says that they were: a BLAKE3 digest of all of
//! those, computed once by `ljos_dylib`'s build script and copied into
//! every module at compile time. The loader compares the module's copy
//! with the runtime's own before it calls the module's `register`, a Rust
//! function pointer it may only call once they match. So the first fields
//! of both headers are plain bytes at fixed offsets, `#[repr(C)]`, and
//! never move: a header of another layout is told by its version before
//! anything after the version is read.

use alloc::string::String;
use alloc::vec::Vec;
use core::fmt;

use crate::Engine;

/// A set's id: BLAKE3 over what the runtime was built with.
pub type SetId = [u8; 32];

/// The first bytes of a module's header.
pub const MODULE_MAGIC: [u8; 8] = *b"LJOSMOD\0";
/// The first bytes of the runtime's header.
pub const RUNTIME_MAGIC: [u8; 8] = *b"LJOSRUN\0";
/// The layout of both headers. Raised when a field after it moves, so
/// that a header of another layout is refused before the rest is read.
pub const HEADER_VERSION: u32 = 1;
/// The symbol a module library exports its [`ModuleHeader`] as.
pub const MODULE_SYMBOL: &str = "LJOS_MODULE";
/// The symbol the shared runtime exports its [`RuntimeHeader`] as. A
/// program linked statically has none, and so loads no modules.
pub const RUNTIME_SYMBOL: &str = "LJOS_RUNTIME";

/// A module library's header, exported as `LJOS_MODULE`
/// (`ljos_dylib::export_module!` writes it). The loader reads `magic`,
/// `header_version` and `set_id`, and only once they are the runtime's
/// reads `uris` and calls `register`.
#[repr(C)]
pub struct ModuleHeader {
    pub magic: [u8; 8],
    pub header_version: u32,
    pub set_id: SetId,
    /// The modules `register` registers, by URI.
    pub uris: *const UriList,
    /// Registers the module's types on an engine, on the engine's thread.
    /// Unsafe to call because it is a Rust function of another library:
    /// sound only when the set ids match.
    pub register: unsafe fn(&Engine),
}

// SAFETY: a header is immutable static data of its library, and its
// pointers lead only to other immutable statics of the same library,
// which stays loaded for the life of the process (modules are never
// unloaded).
unsafe impl Sync for ModuleHeader {}

impl ModuleHeader {
    /// The header of a module of the set `set_id`.
    #[must_use]
    pub const fn new(set_id: SetId, uris: &'static UriList, register: unsafe fn(&Engine)) -> Self {
        Self {
            magic: MODULE_MAGIC,
            header_version: HEADER_VERSION,
            set_id,
            uris,
            register,
        }
    }

    /// The URIs the header names.
    ///
    /// # Safety
    /// The header's set id must be the runtime's: before that, nothing
    /// says the pointers mean what this layout says they do.
    #[must_use]
    pub unsafe fn uris(&self) -> Vec<&'static str> {
        // SAFETY: the caller has checked the set id, so `uris` is a
        // `&'static UriList` this crate's own `new` stored.
        let list = unsafe { &*self.uris };
        // SAFETY: likewise for the list's items.
        unsafe { list.strs() }
    }
}

impl fmt::Debug for ModuleHeader {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // The pointers are not followed: a header is shown before it is
        // known to be one of this set's.
        f.debug_struct("ModuleHeader")
            .field("magic", &self.magic)
            .field("header_version", &self.header_version)
            .field("set_id", &hex(&self.set_id))
            .finish_non_exhaustive()
    }
}

/// The URIs of a module, as plain pointers and lengths.
#[repr(C)]
pub struct UriList {
    pub len: usize,
    pub items: *const ModuleStr,
}

// SAFETY: as for `ModuleHeader`: immutable statics of a library that is
// never unloaded.
unsafe impl Sync for UriList {}

impl UriList {
    /// A list of the `'static` strings `items`.
    #[must_use]
    pub const fn new(items: &'static [ModuleStr]) -> Self {
        Self {
            len: items.len(),
            items: items.as_ptr(),
        }
    }

    /// # Safety
    /// `items` points to `len` [`ModuleStr`]s of `'static` UTF-8, as
    /// [`UriList::new`] makes it.
    unsafe fn strs(&self) -> Vec<&'static str> {
        if self.len == 0 {
            return Vec::new();
        }
        // SAFETY: the caller's guarantee.
        let items = unsafe { core::slice::from_raw_parts(self.items, self.len) };
        // SAFETY: each item is a `&'static str` `ModuleStr::new` took apart.
        items.iter().map(|s| unsafe { s.as_str() }).collect()
    }
}

impl fmt::Debug for UriList {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("UriList")
            .field("len", &self.len)
            .finish_non_exhaustive()
    }
}

/// A `&'static str` as a pointer and a length.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct ModuleStr {
    pub ptr: *const u8,
    pub len: usize,
}

// SAFETY: it points to immutable `'static` text.
unsafe impl Sync for ModuleStr {}

impl ModuleStr {
    #[must_use]
    pub const fn new(text: &'static str) -> Self {
        Self {
            ptr: text.as_ptr(),
            len: text.len(),
        }
    }

    /// # Safety
    /// `ptr` and `len` are those of a `&'static str`.
    unsafe fn as_str(&self) -> &'static str {
        // SAFETY: the caller's guarantee: `new` took them from a
        // `&'static str`, which is UTF-8 and lives as long as the library.
        unsafe { core::str::from_utf8_unchecked(core::slice::from_raw_parts(self.ptr, self.len)) }
    }
}

impl fmt::Debug for ModuleStr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ModuleStr")
            .field("len", &self.len)
            .finish_non_exhaustive()
    }
}

/// The shared runtime's header, exported as `LJOS_RUNTIME` by
/// `ljos_dylib`: the set id every module of the set must carry.
#[repr(C)]
#[derive(Debug)]
pub struct RuntimeHeader {
    pub magic: [u8; 8],
    pub header_version: u32,
    pub set_id: SetId,
}

impl RuntimeHeader {
    #[must_use]
    pub const fn new(set_id: SetId) -> Self {
        Self {
            magic: RUNTIME_MAGIC,
            header_version: HEADER_VERSION,
            set_id,
        }
    }
}

/// A set id as the manifest and the log write it: 64 lowercase hex digits.
#[must_use]
pub fn hex(id: &SetId) -> String {
    use fmt::Write as _;
    let mut out = String::with_capacity(64);
    for byte in id {
        let _ = write!(out, "{byte:02x}");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::{HEADER_VERSION, MODULE_MAGIC, ModuleHeader, ModuleStr, UriList, hex};
    use crate::Engine;

    fn register(_: &Engine) {}

    static URIS: [ModuleStr; 2] = [ModuleStr::new("Qt.labs.lottieqt"), ModuleStr::new("A.B")];
    static LIST: UriList = UriList::new(&URIS);
    static HEADER: ModuleHeader = ModuleHeader::new([7; 32], &LIST, register);

    #[test]
    fn the_checked_fields_sit_at_fixed_offsets() {
        // What a loader of any later version reads first, and what the
        // scenario that swaps in a module of another build rewrites.
        assert_eq!(core::mem::offset_of!(ModuleHeader, magic), 0);
        assert_eq!(core::mem::offset_of!(ModuleHeader, header_version), 8);
        assert_eq!(core::mem::offset_of!(ModuleHeader, set_id), 12);
        assert_eq!(HEADER.magic, MODULE_MAGIC);
        assert_eq!(HEADER.header_version, HEADER_VERSION);
    }

    #[test]
    fn a_header_gives_back_the_uris_it_was_made_with() {
        // SAFETY: the header is this test's own.
        assert_eq!(unsafe { HEADER.uris() }, ["Qt.labs.lottieqt", "A.B"]);
    }

    #[test]
    fn an_id_is_written_as_lowercase_hex() {
        let mut id = [0u8; 32];
        id[0] = 0xab;
        id[31] = 0x01;
        let text = hex(&id);
        assert_eq!(text.len(), 64);
        assert!(text.starts_with("ab00"));
        assert!(text.ends_with("0001"));
    }
}
