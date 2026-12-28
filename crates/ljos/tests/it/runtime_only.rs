//! A program built to run, and not to be changed while it runs, links
//! neither the workers' runtime nor the shader compiler unless its QML
//! needs them: the workers (`ljos_worker`) come with `worker`, which
//! `standard` and a shaken build that reaches a `WorkerScript` turn on,
//! and naga with `shader-compile`, which `standard` leaves off, as the
//! `.ljsh` a build packs beside each shader is read without it. This asks
//! cargo, as `no_mcp.rs` does. Nor does the shell of such a program, on a
//! platform with EGL, link wgpu unless it is asked for: the shell's own
//! shaders are in GLSL by then, so naga is gone with it. Its X11 and the
//! title bar it draws itself are linked by `x11` and `title-bar` alone.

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

/// Where the shell has a painter on EGL. Elsewhere wgpu is all there is,
/// and every shell links it.
#[cfg(all(unix, not(target_vendor = "apple"), not(target_os = "android")))]
mod painters {
    use super::{linked, links};

    #[test]
    fn a_shell_that_draws_with_gl_links_no_wgpu_and_no_shader_compiler() {
        let crates = linked(false, &["shell", "standard", "js", "gl"]);
        assert!(links(&crates, "egui_glow"), "`gl` brings no GL: {crates:?}");
        for name in ["egui-wgpu", "wgpu", "wgpu-core", "wgpu-hal", "naga"] {
            assert!(!links(&crates, name), "a shell drawn with GL links {name}");
        }
    }

    #[test]
    fn a_shell_the_processor_draws_links_no_gpu_painter() {
        let crates = linked(false, &["shell", "standard", "js"]);
        assert!(links(&crates, "vello_cpu"), "{crates:?}");
        for name in ["egui_glow", "glow", "glutin", "egui-wgpu", "wgpu", "naga"] {
            assert!(!links(&crates, name), "the processor's shell links {name}");
        }
    }

    #[test]
    fn a_shell_links_x11_and_the_title_bar_only_where_it_is_asked_for_them() {
        // Each part, and a crate that nothing else brings. Not x11rb: the
        // clipboard asks the X server too, on any desktop.
        let parts = [("x11", "x11-dl"), ("title-bar", "sctk-adwaita")];
        let without = linked(false, &["shell", "standard", "js", "gl"]);
        assert!(links(&without, "wayland-client"), "{without:?}");
        for (part, brought) in parts {
            assert!(!links(&without, brought), "a shell links {brought} unasked");
            let with = linked(false, &["shell", "gl", part]);
            assert!(links(&with, brought), "`{part}` brings no {brought}");
            for (other, theirs) in parts {
                assert!(
                    other == part || !links(&with, theirs),
                    "`{part}` brings {theirs}"
                );
            }
        }
        let defaults = linked(true, &[]);
        for (part, brought) in parts {
            assert!(links(&defaults, brought), "the defaults leave {part} out");
        }
    }

    #[test]
    fn wgpu_and_3d_views_bring_wgpu() {
        for feature in ["wgpu", "quick3d"] {
            let crates = linked(false, &["shell", feature]);
            assert!(links(&crates, "egui-wgpu"), "`{feature}` brings no wgpu");
        }
        let defaults = linked(true, &[]);
        for name in ["egui_glow", "egui-wgpu"] {
            assert!(links(&defaults, name), "the defaults leave {name} out");
        }
    }
}
