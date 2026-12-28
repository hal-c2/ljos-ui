//! Which painters the shell has beside the processor's:
//!
//! - `gl_painter`: the platform has EGL and the feature `gl` is on. The
//!   shell draws with GL there (src/gl.rs), with the programs written here
//!   from ljos_render's WGSL (build/glsl.rs).
//! - `wgpu_painter`: the feature `wgpu` is on, or the platform has no EGL,
//!   where wgpu is what draws.
//!
//! The same condition on the platform picks the painters' crates in
//! Cargo.toml.

#[cfg(feature = "gl")]
#[path = "build/glsl.rs"]
mod glsl;

fn main() {
    println!("cargo::rustc-check-cfg=cfg(gl_painter)");
    println!("cargo::rustc-check-cfg=cfg(wgpu_painter)");
    println!("cargo::rerun-if-changed=build.rs");
    let var = |name: &str| std::env::var(name).unwrap_or_default();
    let unix = var("CARGO_CFG_TARGET_FAMILY")
        .split(',')
        .any(|f| f == "unix");
    let egl = unix
        && var("CARGO_CFG_TARGET_VENDOR") != "apple"
        && var("CARGO_CFG_TARGET_OS") != "android";
    if cfg!(feature = "wgpu") || !egl {
        println!("cargo::rustc-cfg=wgpu_painter");
    }
    #[cfg(feature = "gl")]
    if egl {
        println!("cargo::rustc-cfg=gl_painter");
        write_glsl(&var("OUT_DIR"));
    }
}

/// `$OUT_DIR/glsl.rs`, which src/gl_text.rs includes.
#[cfg(feature = "gl")]
fn write_glsl(out: &str) {
    let read = |name: &str| {
        let path = format!("../ljos_render/src/shaders/{name}");
        println!("cargo::rerun-if-changed={path}");
        std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"))
    };
    let (blur, glass, blend) = (
        read("backdrop_blur.wgsl"),
        read("backdrop_glass.wgsl"),
        read("blend.wgsl"),
    );
    let sources = glsl::Sources {
        blur: &blur,
        glass: &glass,
        blend: &blend,
    };
    let text = glsl::rust(&sources).unwrap_or_else(|e| panic!("the shell's GLSL: {e}"));
    let path = format!("{out}/glsl.rs");
    std::fs::write(&path, text).unwrap_or_else(|e| panic!("{path}: {e}"));
}
