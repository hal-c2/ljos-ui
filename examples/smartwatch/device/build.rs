//! Compiles the smartwatch for a device (`ljos::build::Device`): the files
//! `Main.ljos` reaches and what they use of `Ljos.Design` into Rust
//! `static`s, which the engine reads where the flash has them, their
//! bindings and handlers into the Rust that runs them, and the glyphs the
//! program draws into a bake.

use std::path::PathBuf;

use ljos::build::Device;

fn main() {
    let package = PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").expect("cargo sets it"));
    let out = PathBuf::from(std::env::var_os("OUT_DIR").expect("cargo sets it"));
    let app = package.join("..");
    Device::of_package(package)
        .compile_dirs(&[&app], &out)
        .unwrap_or_else(|e| panic!("{e}"));
}
