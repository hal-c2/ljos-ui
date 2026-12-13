//! Computes the set id (docs/research/15-runtime-modules.md §3.2): one
//! BLAKE3 digest of everything that decides whether a module library and
//! the runtime it is loaded into agree on the Rust interface between
//! them. The compiler (`rustc -vV`), the target, the profile's settings,
//! the flags, the runtime's features, and the sources of the crates under
//! `crates/`, the vendored ones under `vendor/`, the manifest and the
//! lockfile. The runtime exports the id (`LJOS_RUNTIME`) and every module
//! copies it at compile time (`export_module!`), so a module of another
//! build is told before any of its code runs.
//!
//! Every crate under `crates/` is hashed, not only those the runtime is
//! built from: which those are is cargo's resolve, which a build script
//! cannot read without running cargo again. A change to a tool crate then
//! gives the runtime a new id and a relink, which costs a build of the
//! set; taking a stale id would cost a wrong program. The workspace's
//! `examples/` members are not walked: they are programs, and the runtime
//! and its modules are built from no crate there.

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
        // The name and the value each go in after their length, so no two
        // different lists of fields hash the same bytes.
        hasher.update(&(name.len() as u64).to_le_bytes());
        hasher.update(name.as_bytes());
        hasher.update(&(value.len() as u64).to_le_bytes());
        hasher.update(value);
    };

    let rustc = env::var_os("RUSTC").unwrap_or_else(|| "rustc".into());
    let shown = Path::new(&rustc).display();
    let version = Command::new(&rustc)
        .arg("-vV")
        .output()
        .unwrap_or_else(|e| panic!("cannot run {shown} -vV: {e}"));
    if !version.status.success() {
        panic!(
            "{shown} -vV failed ({}): {}",
            version.status,
            String::from_utf8_lossy(&version.stderr).trim()
        );
    }
    field("rustc", &version.stdout);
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

    let mut walk = Walk::default();
    // Directories cargo watches whole (it compares the newest time below
    // each); a file outside them is named on its own.
    let mut watched: Vec<PathBuf> = Vec::new();
    for top in ["Cargo.toml", "Cargo.lock"] {
        walk.files.push(root.join(top));
    }
    let crates = root.join("crates");
    let mut members: Vec<PathBuf> = fs::read_dir(&crates)
        .unwrap_or_else(|e| panic!("cannot read {}: {e}", crates.display()))
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .filter(|path| path.join("Cargo.toml").is_file())
        .collect();
    members.sort();
    for member in &members {
        walk.files.push(member.join("Cargo.toml"));
        let script = member.join("build.rs");
        if script.is_file() {
            walk.files.push(script);
        }
        let src = member.join("src");
        if src.is_dir() {
            walk.below(&src, false);
            watched.push(src);
        }
    }
    let vendor = root.join("vendor");
    if vendor.is_dir() {
        walk.below(&vendor, false);
        watched.push(vendor);
    }
    for path in watched.iter().chain(&walk.linked) {
        println!("cargo:rerun-if-changed={}", path.display());
    }
    let mut files = walk.files;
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

    export_quickjs(&out);
}

/// Exports QuickJS's C functions, which a module's own code calls: rquickjs
/// is generic, so its instances are compiled into the module (Lottie's
/// expressions), while the C under them is in this library alone, the one
/// copy of the set. rustc's version script for a `dylib` exports Rust
/// symbols and makes every other one local, so without this the module
/// fails to load with "undefined symbol: JS_Call".
///
/// A second version script names them. LLD reads both and ranks a named
/// pattern above the first one's `local: *`; GNU ld refuses two anonymous
/// scripts, so this is only for the linker rustc picks itself on x86-64
/// Linux, rust-lld, when nothing chose another. Elsewhere such a module
/// stays unloadable until the set's other layouts (D9, D10) export them
/// their own way.
fn export_quickjs(out: &Path) {
    let rust_lld = env::var("TARGET").is_ok_and(|t| t == "x86_64-unknown-linux-gnu")
        && env::var_os("RUSTC_LINKER").is_none()
        && !env::var("CARGO_ENCODED_RUSTFLAGS")
            .is_ok_and(|f| f.contains("linker") || f.contains("link-self-contained"));
    if !rust_lld || env::var_os("CARGO_FEATURE_JS").is_none() {
        return;
    }
    let script = out.join("quickjs.ver");
    fs::write(
        &script,
        "{\n  global:\n    JS_*;\n    js_*;\n    __JS_*;\n};\n",
    )
    .unwrap_or_else(|e| panic!("cannot write {}: {e}", script.display()));
    println!(
        "cargo:rustc-link-arg=-Wl,--version-script={}",
        script.display()
    );
}

/// The files the set id hashes, gathered by walking directories.
#[derive(Default)]
struct Walk {
    files: Vec<PathBuf>,
    /// Files and directories reached through a symbolic link, each watched
    /// on its own: cargo's watch of the directory above may not follow the
    /// link, and an edit behind one changes the build as much as any.
    linked: Vec<PathBuf>,
    /// The directories being walked, canonical and outermost first: a link
    /// to one of them is a loop.
    open: Vec<PathBuf>,
}

impl Walk {
    /// Every regular file below `dir`, following symbolic links, since a
    /// source reached through one is compiled like any other. A link that
    /// leads nowhere is left out: it holds no source for rustc either.
    fn below(&mut self, dir: &Path, through_link: bool) {
        let canonical =
            fs::canonicalize(dir).unwrap_or_else(|e| panic!("cannot read {}: {e}", dir.display()));
        if let Some(outer) = self.open.iter().find(|open| **open == canonical) {
            panic!(
                "{} links back to {}, a directory it is inside, so the set id would hash it forever: \
                 remove the loop",
                dir.display(),
                outer.display()
            );
        }
        self.open.push(canonical);
        let entries =
            fs::read_dir(dir).unwrap_or_else(|e| panic!("cannot read {}: {e}", dir.display()));
        for entry in entries {
            let entry = entry.unwrap_or_else(|e| panic!("cannot read {}: {e}", dir.display()));
            let path = entry.path();
            let linked = through_link || entry.file_type().is_ok_and(|kind| kind.is_symlink());
            let Ok(kind) = fs::metadata(&path) else {
                continue;
            };
            if kind.is_dir() {
                if linked {
                    self.linked.push(path.clone());
                }
                self.below(&path, linked);
            } else if kind.is_file() {
                if linked {
                    self.linked.push(path.clone());
                }
                self.files.push(path);
            }
        }
        self.open.pop();
    }
}
