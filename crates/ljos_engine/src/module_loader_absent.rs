//! The module loader without the standard library: what `module_loader.rs`
//! is when the `std` feature is off.
//!
//! There is no file system to read a manifest from and no dynamic linker
//! to open a library with, so the program is linked statically and has
//! everything it will ever have. That is what the loader says for any
//! program linked statically, so the answers are the same.

use alloc::string::String;
use alloc::vec::Vec;

use crate::{Engine, EngineError};

impl Engine {
    /// The URIs the program could load if a file imported them: none,
    /// since a program linked statically loads no modules.
    #[must_use]
    pub fn loadable_modules(&self) -> Vec<String> {
        Vec::new()
    }

    /// `Ok(false)`: no manifest names `uri`, as for any program linked
    /// statically, so the import is reported as not installed.
    pub(crate) fn load_module_for(&self, _url: &str, _uri: &str) -> Result<bool, EngineError> {
        Ok(false)
    }

    /// `Ok(false)`: no library adds a type to a module without a dynamic
    /// linker.
    pub(crate) fn load_type(&self, _uri: &str, _name: &str) -> Result<bool, String> {
        Ok(false)
    }

    /// `Ok(false)`: no library provides `capability` without a dynamic
    /// linker.
    pub fn load_capability(&self, _capability: &str) -> Result<bool, EngineError> {
        Ok(false)
    }

    /// `false`: no library provides `capability` without a dynamic linker.
    #[must_use]
    pub fn has_capability(&self, _capability: &str) -> bool {
        false
    }
}
