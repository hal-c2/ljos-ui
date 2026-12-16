//! The renderer's shaders as WebGL2 runs them: WGSL translated to GLSL ES
//! 3.00, within WebGL2's downlevel limits. A browser is not needed to find
//! a shader it would refuse.

use naga::back::glsl;
use naga::valid::{Capabilities, ValidationFlags, Validator};

fn translates(name: &str, source: &str) {
    translates_entries(name, source, &["fs_main"]);
}

fn translates_entries(name: &str, source: &str, fragments: &[&str]) {
    translates_stages(name, source, &["vs_main"], fragments);
}

fn translates_stages(name: &str, source: &str, vertices: &[&str], fragments: &[&str]) {
    let module = naga::front::wgsl::parse_str(source)
        .unwrap_or_else(|e| panic!("{name}: {}", e.emit_to_string(source)));
    // WebGL2 has none of the optional capabilities.
    let info = Validator::new(ValidationFlags::all(), Capabilities::empty())
        .validate(&module)
        .unwrap_or_else(|e| panic!("{name}: {}", e.emit_to_string(source)));
    let stages = vertices
        .iter()
        .map(|v| (naga::ShaderStage::Vertex, *v))
        .chain(fragments.iter().map(|f| (naga::ShaderStage::Fragment, *f)));
    for (stage, entry) in stages {
        let options = glsl::Options {
            version: glsl::Version::Embedded {
                version: 300,
                is_webgl: true,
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

/// The most textures any of `fragments` samples. WebGL2 lets a fragment
/// shader sample 16 and a vertex shader 16 of its own, so a texture only
/// a vertex stage reads does not count.
fn fragment_textures(source: &str, fragments: &[&str]) -> usize {
    let module = naga::front::wgsl::parse_str(source).expect("parses");
    let info = Validator::new(ValidationFlags::all(), Capabilities::empty())
        .validate(&module)
        .expect("validates");
    module
        .entry_points
        .iter()
        .enumerate()
        .filter(|(_, e)| {
            e.stage == naga::ShaderStage::Fragment && fragments.contains(&e.name.as_str())
        })
        .map(|(i, _)| {
            let uses = info.get_entry_point(i);
            module
                .global_variables
                .iter()
                .filter(|(handle, var)| {
                    !uses[*handle].is_empty()
                        && matches!(module.types[var.ty].inner, naga::TypeInner::Image { .. })
                })
                .count()
        })
        .max()
        .expect("a fragment entry point")
}

const TONE: &str = include_str!("../../src/shaders/tone.wgsl");

#[test]
fn the_post_processing_passes_run_on_webgl2() {
    let source = include_str!("../../src/shaders/post.wgsl");
    translates_stages(
        "post",
        &format!("{TONE}{source}"),
        &["vs_full"],
        &[
            "fs_ao",
            "fs_ao_apply",
            "fs_dof",
            "fs_bright",
            "fs_down",
            "fs_blur",
            "fs_add",
            "fs_glow",
            "fs_final",
            "fs_ssr",
            "fs_ssr_apply",
            "fs_gi",
            "fs_gi_blur",
            "fs_gi_apply",
            "fs_flare_bright",
            "fs_flare_ghosts",
            "fs_flare_apply",
        ],
    );
}

#[test]
fn the_lit_shader_runs_on_webgl2() {
    let source = include_str!("../../src/shaders/lit.wgsl");
    // vs_extra draws meshes with a second UV set or joints; the _edges
    // ones a wireframe as lines, which is how WebGL2 draws one.
    let fragments = ["fs_main", "fs_surface", "fs_surface_unlit", "fs_edges"];
    translates_stages(
        "lit",
        &format!("{TONE}{source}"),
        &["vs_main", "vs_extra", "vs_edges", "vs_extra_edges"],
        &fragments,
    );
    // The material's maps, the lightmap, the probe's two cubes and the
    // shadow maps' array: within the 16 textures a WebGL2 fragment shader
    // may sample. The wireframe's corners are read by the vertex stage.
    let textures = fragment_textures(&format!("{TONE}{source}"), &fragments);
    assert!(textures <= 16, "{textures} textures");
    // Every light lives in one bounded array; WebGL2's smallest uniform
    // block (16 KiB) holds the frame many times over.
    assert!(source.contains("array<Light, MAX_LIGHTS>"));
}

#[test]
fn the_blit_shader_runs_on_webgl2() {
    translates("blit", include_str!("../../src/shaders/blit.wgsl"));
}

#[test]
fn the_sky_box_runs_on_webgl2() {
    let source = include_str!("../../src/shaders/sky.wgsl");
    translates("sky", &format!("{TONE}{source}"));
}

#[test]
fn the_light_probes_passes_run_on_webgl2() {
    translates_entries(
        "ibl",
        include_str!("../../src/shaders/ibl.wgsl"),
        &[
            "fs_equirect",
            "fs_downsample",
            "fs_specular",
            "fs_irradiance",
        ],
    );
}

#[test]
fn the_shadow_pass_runs_on_webgl2() {
    translates_stages(
        "shadow",
        include_str!("../../src/shaders/shadow.wgsl"),
        &["vs_main", "vs_extra"],
        &["fs_main"],
    );
}

#[test]
fn the_screen_texture_copy_runs_on_webgl2() {
    let source = include_str!("../../src/shaders/screen.wgsl");
    translates_stages(
        "screen",
        &format!("{TONE}{source}"),
        &["vs_main"],
        &["fs_copy"],
    );
}
