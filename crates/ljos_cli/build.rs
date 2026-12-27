//! Link options of the `ljos` binary, and the revision it is built from.

use std::path::Path;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-env-changed=LJOS_TOOLKIT_REV");
    if let Some(revision) = revision() {
        println!("cargo:rustc-env=LJOS_BUILT_FROM={revision}");
    }
    let os = std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    // With `webengine`, CEF's libcef.so is beside the binary, as cef-dll-sys
    // copies it into the target directory and as an installed app ships it.
    if os == "linux" && std::env::var_os("CARGO_FEATURE_WEBENGINE").is_some() {
        println!("cargo:rustc-link-arg-bins=-Wl,-rpath,$ORIGIN");
    }
    let env = std::env::var("CARGO_CFG_TARGET_ENV").unwrap_or_default();
    // A position-independent binary is relocated as it loads, and glibc's
    // loader reads one 24-byte entry per pointer: 140 000 of them, 3.3 MB
    // of the file, read and walked before `main`. Packed (DT_RELR), a run of
    // pointers takes one word. The binary then needs glibc 2.36 (2022),
    // which the loader checks by version and refuses with a message, so
    // only the shipped `dist` build pays that; a debug or release build
    // still runs on an older system.
    if os == "linux" && env == "gnu" && is_dist_profile() {
        println!("cargo:rustc-link-arg-bins=-Wl,-z,pack-relative-relocs");
    }
    // The functions apps run, laid out together (`mise run bench:hot`
    // writes the list): left in crate order, the 10 MB of code an app runs
    // is spread over nearly all of the binary's 50 MB, and every page it
    // touches stays resident. A name no longer in the binary is passed
    // over, so the list only goes stale, never wrong.
    let hot = Path::new(env!("CARGO_MANIFEST_DIR")).join("link/hot.txt");
    println!("cargo:rerun-if-changed={}", hot.display());
    if os == "linux" && is_dist_profile() && hot.exists() {
        println!(
            "cargo:rustc-link-arg-bins=-Wl,--symbol-ordering-file={}",
            hot.display()
        );
        println!("cargo:rustc-link-arg-bins=-Wl,--no-warn-symbol-ordering");
    }
}

/// The revision `ljos bundle` has cargo fetch where the sources `ljos` was
/// built from are gone: the one a release names, or that of the tree cargo
/// checked out for `cargo install --git`. A developer's checkout has none,
/// as a commit would then link `ljos` again.
fn revision() -> Option<String> {
    let whole = |text: String| {
        let text = text.trim().to_ascii_lowercase();
        (text.len() == 40 && text.bytes().all(|b| b.is_ascii_hexdigit())).then_some(text)
    };
    if let Ok(named) = std::env::var("LJOS_TOOLKIT_REV")
        && !named.is_empty()
    {
        let revision = whole(named);
        assert!(
            revision.is_some(),
            "LJOS_TOOLKIT_REV is not a revision's 40 hex digits"
        );
        return revision;
    }
    let tree = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    if !tree.join(".cargo-ok").is_file() {
        return None;
    }
    std::fs::read_to_string(tree.join(".git/HEAD"))
        .ok()
        .and_then(whole)
}

/// Whether this is the `dist` profile. Cargo tells a build script only the
/// profile a custom one inherits (`release`), but builds each profile in a
/// directory of its own name: `<target>[/<triple>]/dist/build/<pkg>/out`.
fn is_dist_profile() -> bool {
    let Ok(out) = std::env::var("OUT_DIR") else {
        return false;
    };
    Path::new(&out)
        .ancestors()
        .find(|dir| dir.file_name().is_some_and(|name| name == "build"))
        .and_then(Path::parent)
        .and_then(Path::file_name)
        .is_some_and(|profile| profile == "dist")
}
