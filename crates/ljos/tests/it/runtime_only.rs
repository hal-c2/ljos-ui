//! A program built to run, and not to be changed while it runs, links
//! neither the workers' runtime nor the shader compiler unless its QML
//! needs them: the workers (`ljos_worker`) come with `worker`, which
//! `standard` and a shaken build that reaches a `WorkerScript` turn on,
//! and naga with `shader-compile`, which `standard` leaves off, as the
//! `.ljsh` a build packs beside each shader is read without it. This asks
//! cargo, as `no_mcp.rs` does. The shell links naga through wgpu as well,
//! so the shader compiler's absence is asked of a build without it.

use std::process::Command;

/// The crates a build of `ljos` links (no dev- or build-dependencies),
/// with its default features or without them, and `features`.
fn linked(defaults: bool, features: &[&str]) -> Vec<String> {
    let mut cargo = Command::new(env!("CARGO"));
    cargo
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .args(["tree", "-p", "ljos", "--edges", "normal"])
        .args(["--prefix", "none", "--format", "{p}", "--offline"]);
    if !defaults {
        cargo.arg("--no-default-features");
    }
    if !features.is_empty() {
        cargo.args(["--features", &features.join(",")]);
    }
    let out = cargo.output().expect("cargo tree runs");
    assert!(
        out.status.success(),
        "cargo tree failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout)
        .expect("cargo tree prints text")
        .lines()
        .filter_map(|l| l.split_whitespace().next())
        .map(str::to_owned)
        .collect()
}

fn links(crates: &[String], name: &str) -> bool {
    crates.iter().any(|c| c == name)
}

#[test]
fn a_build_without_its_defaults_links_no_workers_and_no_shader_compiler() {
    let crates = linked(false, &[]);
    assert!(
        links(&crates, "ljos_quick"),
        "the facade's list: {crates:?}"
    );
    for name in ["ljos_worker", "naga"] {
        assert!(
            !links(&crates, name),
            "ljos links {name} without its defaults"
        );
    }
}

#[test]
fn a_shell_without_the_standard_modules_links_no_workers() {
    let crates = linked(false, &["shell"]);
    assert!(
        links(&crates, "ljos_shell"),
        "the facade's list: {crates:?}"
    );
    assert!(
        !links(&crates, "ljos_worker"),
        "the shell links the workers"
    );
}

#[test]
fn the_standard_modules_bring_the_workers_and_no_shader_compiler() {
    let crates = linked(false, &["standard"]);
    assert!(
        links(&crates, "ljos_worker"),
        "`standard` leaves the workers out"
    );
    assert!(
        !links(&crates, "naga"),
        "`standard` links the shader compiler"
    );
}

#[test]
fn each_feature_is_what_brings_its_crate_in() {
    // So that the tests above cannot pass because the names went stale.
    assert!(links(&linked(false, &["worker"]), "ljos_worker"));
    assert!(links(&linked(false, &["shader-compile"]), "naga"));
    let defaults = linked(true, &[]);
    for name in ["ljos_worker", "naga"] {
        assert!(links(&defaults, name), "the defaults leave {name} out");
    }
}
