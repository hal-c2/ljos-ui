//! Computes the set id (docs/research/15-runtime-modules.md §3.2): one
//! BLAKE3 digest of everything that decides whether a module library and
//! the runtime it is loaded into agree on the Rust interface between
//! them. The compiler (`rustc -vV`), the target, the profile's settings,
//! the flags, the runtime's features, and the sources of the workspace's
//! crates, the vendored ones, the manifest and the lockfile. The runtime
//! exports the id (`LJOS_RUNTIME`) and every module copies it at compile
//! time (`export_module!`), so a module of another build is told before
//! any of its code runs.
//!
//! Every crate of the workspace is hashed, not only those the runtime
//! is built from: which those are is cargo's resolve, which a build
//! script cannot read without running cargo again. A change to a tool
//! crate then gives the runtime a new id and a relink, which costs a
//! build of the set; taking a stale id would cost a wrong program.

use std::{
    env, fs,
    path::{Path, PathBuf},
    process::Command,
};

fn main() {
    let manifest = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").expect("cargo sets it"));
    let root = manifest
        .ancestors()
        .nth(2)
        .expect("crates/ljos_dylib is two below the workspace")
        .to_path_buf();
    let out = PathBuf::from(env::var_os("OUT_DIR").expect("cargo sets it"));

    let mut hasher = blake3::Hasher::new();
    let mut field = |name: &str, value: &[u8]| {
        // Each field is named and its length given, so no two different
        // lists of fields hash the same.
        hasher.update(name.as_bytes());
        hasher.update(&(value.len() as u64).to_le_bytes());
        hasher.update(value);
    };

    let rustc = env::var_os("RUSTC").unwrap_or_else(|| "rustc".into());
    let version = Command::new(&rustc)
        .arg("-vV")
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| o.stdout)
        .unwrap_or_else(|| panic!("cannot run {} -vV", Path::new(&rustc).display()));
    field("rustc", &version);
    for var in [
        "TARGET",
        "PROFILE",
        "OPT_LEVEL",
        "DEBUG",
        "CARGO_ENCODED_RUSTFLAGS",
        "CARGO_CFG_PANIC",
        "CARGO_CFG_TARGET_FEATURE",
    ] {
        field(var, env::var(var).unwrap_or_default().as_bytes());
    }
    // Cargo gives a build script the profile's settings but not its name
    // (`PROFILE` is `release` for every profile that inherits release, the
    // `dylib` one too), nor `lto` or `codegen-units`. The directory it runs
    // the script in is named by a hash of the profile, the features, the
    // target and the compiler, so it stands for what is missing.
    let unit = out
        .parent()
        .and_then(Path::file_name)
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    field("unit", unit.as_bytes());
    let mut features: Vec<String> = env::vars()
        .filter_map(|(name, _)| name.strip_prefix("CARGO_FEATURE_").map(str::to_owned))
        .collect();
    features.sort();
    field("features", features.join(",").as_bytes());

    let mut files = Vec::new();
    // Directories cargo watches whole (it compares the newest time below
    // each); a file outside them is named on its own.
    let mut watched: Vec<PathBuf> = Vec::new();
    for top in ["Cargo.toml", "Cargo.lock"] {
        files.push(root.join(top));
    }
    let crates = root.join("crates");
    let mut members: Vec<PathBuf> = fs::read_dir(&crates)
        .unwrap_or_else(|e| panic!("cannot read {}: {e}", crates.display()))
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .filter(|path| path.join("Cargo.toml").is_file())
        .collect();
    members.sort();
    for member in &members {
        files.push(member.join("Cargo.toml"));
        let script = member.join("build.rs");
        if script.is_file() {
            files.push(script);
        }
        let src = member.join("src");
        if src.is_dir() {
            files_below(&src, &mut files);
            watched.push(src);
        }
    }
    let vendor = root.join("vendor");
    if vendor.is_dir() {
        files_below(&vendor, &mut files);
        watched.push(vendor);
    }
    for dir in &watched {
        println!("cargo:rerun-if-changed={}", dir.display());
    }
    files.sort();
    for file in &files {
        if !watched.iter().any(|dir| file.starts_with(dir)) {
            println!("cargo:rerun-if-changed={}", file.display());
        }
        let name = file.strip_prefix(&root).unwrap_or(file);
        let bytes =
            fs::read(file).unwrap_or_else(|e| panic!("cannot read {}: {e}", file.display()));
        field(&name.to_string_lossy(), &bytes);
    }

    let id = hasher.finalize();
    let bytes: Vec<String> = id.as_bytes().iter().map(|b| format!("{b:#04x}")).collect();
    let text = format!("[{}]\n", bytes.join(", "));
    let path = out.join("set_id.rs");
    fs::write(&path, text).unwrap_or_else(|e| panic!("cannot write {}: {e}", path.display()));
}

/// Every regular file below `dir`.
fn files_below(dir: &Path, into: &mut Vec<PathBuf>) {
    let entries =
        fs::read_dir(dir).unwrap_or_else(|e| panic!("cannot read {}: {e}", dir.display()));
    for entry in entries {
        let entry = entry.unwrap_or_else(|e| panic!("cannot read {}: {e}", dir.display()));
        let path = entry.path();
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        if kind.is_dir() {
            files_below(&path, into);
        } else if kind.is_file() {
            into.push(path);
        }
    }
}
