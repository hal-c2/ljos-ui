//! The backdrop shaders as a host runs them: they parse, their uniform
//! blocks are the size the Rust side writes, and they translate to the
//! GLSL ES 3.00 a GL host (and WebGL2) compiles. No GPU is needed.
//!
//! Sources: crates/ljos_render/src/shaders/backdrop_*.wgsl and
//! crates/ljos_render/src/backdrop.rs; naga's public API.

use ljos_render::{
    BLEND_UNIFORMS_SIZE, BLEND_WGSL, BLUR_PASS_SIZE, BLUR_WGSL, GLASS_WGSL, GlassUniforms,
    QUAD_SIZE,
};
use naga::back::glsl;
use naga::valid::{Capabilities, ModuleInfo, ValidationFlags, Validator};

fn parse(name: &str, source: &str) -> (naga::Module, ModuleInfo) {
    let module = naga::front::wgsl::parse_str(source)
        .unwrap_or_else(|e| panic!("{name}: {}", e.emit_to_string(source)));
    let info = Validator::new(ValidationFlags::all(), Capabilities::empty())
        .validate(&module)
        .unwrap_or_else(|e| panic!("{name}: {}", e.emit_to_string(source)));
    (module, info)
}

fn uniform_size(module: &naga::Module, name: &str) -> u32 {
    let (_, var) = module
        .global_variables
        .iter()
        .find(|(_, v)| v.name.as_deref() == Some(name))
        .unwrap_or_else(|| panic!("no global {name}"));
    module.types[var.ty].inner.size(module.to_ctx())
}

fn translates(name: &str, source: &str, stages: &[(naga::ShaderStage, &str)]) {
    let (module, info) = parse(name, source);
    for &(stage, entry) in stages {
        let options = glsl::Options {
            version: glsl::Version::Embedded {
                version: 300,
                is_webgl: false,
            },
            ..Default::default()
        };
        let pipeline = glsl::PipelineOptions {
            shader_stage: stage,
            entry_point: entry.into(),
            multiview: None,
        };
        let mut out = String::new();
        glsl::Writer::new(
            &mut out,
            &module,
            &info,
            &options,
            &pipeline,
            naga::proc::BoundsCheckPolicies::default(),
        )
        .and_then(|mut w| w.write())
        .unwrap_or_else(|e| panic!("{name} {entry}: {e}"));
        assert!(out.starts_with("#version 300 es"), "{name} {entry}");
    }
}

#[test]
fn the_glass_uniforms_are_the_size_the_renderer_writes() {
    let (module, _) = parse("glass", GLASS_WGSL);
    assert_eq!(uniform_size(&module, "glass") as usize, GlassUniforms::SIZE);
    assert_eq!(uniform_size(&module, "quad") as usize, QUAD_SIZE);
}

#[test]
fn the_blur_uniforms_are_the_size_the_renderer_writes() {
    let (module, _) = parse("blur", BLUR_WGSL);
    assert_eq!(uniform_size(&module, "pass_") as usize, BLUR_PASS_SIZE);
}

#[test]
fn the_blend_uniforms_are_the_size_the_renderer_writes() {
    let (module, _) = parse("blend", BLEND_WGSL);
    assert_eq!(uniform_size(&module, "blend") as usize, BLEND_UNIFORMS_SIZE);
}

#[test]
fn the_backdrop_shaders_translate_to_glsl_es() {
    use naga::ShaderStage::{Fragment, Vertex};
    translates(
        "blur",
        BLUR_WGSL,
        &[
            (Vertex, "vs_main"),
            (Fragment, "fs_down"),
            (Fragment, "fs_up"),
        ],
    );
    translates(
        "glass",
        GLASS_WGSL,
        &[(Vertex, "vs_main"), (Fragment, "fs_main")],
    );
    translates(
        "blend",
        BLEND_WGSL,
        &[(Vertex, "vs_main"), (Fragment, "fs_main")],
    );
}
