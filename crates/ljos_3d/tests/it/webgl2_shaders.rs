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

/// The textures each pipeline of `pipelines`, a vertex and a fragment
/// entry point, reads, by name, in both stages together: on GL wgpu gives
/// every texture of a pipeline one of 16 units, so a texture only the
/// vertex stage reads takes one as much as the fragment stage's do (#1464).
fn pipeline_textures<'a>(
    source: &str,
    pipelines: &[(&'a str, &'a str)],
) -> Vec<((&'a str, &'a str), usize)> {
    let module = naga::front::wgsl::parse_str(source).expect("parses");
    let info = Validator::new(ValidationFlags::all(), Capabilities::empty())
        .validate(&module)
        .expect("validates");
    let reads = |name: &str| {
        let (i, _) = module
            .entry_points
            .iter()
            .enumerate()
            .find(|(_, e)| e.name == name)
            .unwrap_or_else(|| panic!("no entry point {name}"));
        let uses = info.get_entry_point(i);
        module
            .global_variables
            .iter()
            .filter(|(handle, var)| {
                !uses[*handle].is_empty()
                    && matches!(module.types[var.ty].inner, naga::TypeInner::Image { .. })
            })
            .map(|(handle, _)| handle)
            .collect::<std::collections::HashSet<_>>()
    };
    pipelines
        .iter()
        .map(|&(vertex, fragment)| {
            let both = reads(vertex).union(&reads(fragment)).count();
            ((vertex, fragment), both)
        })
        .collect()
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
    translates_stages(
        "lit",
        &format!("{TONE}{source}"),
        &["vs_main", "vs_extra", "vs_edges", "vs_extra_edges"],
        &[
            "fs_main",
            "fs_surface",
            "fs_surface_unlit",
            "fs_edges",
            "fs_edges_unbaked",
        ],
    );
    // Every pipeline the renderer makes of it on GL: the material's maps,
    // the lightmap, the probe's two cubes and the shadow maps' array; a
    // wireframe's corners in place of the lightmap.
    let pipelines = [
        ("vs_main", "fs_main"),
        ("vs_extra", "fs_main"),
        ("vs_main", "fs_surface"),
        ("vs_extra", "fs_surface"),
        ("vs_main", "fs_surface_unlit"),
        ("vs_extra", "fs_surface_unlit"),
        ("vs_edges", "fs_edges_unbaked"),
        ("vs_extra_edges", "fs_edges_unbaked"),
    ];
    for (pipeline, textures) in pipeline_textures(&format!("{TONE}{source}"), &pipelines) {
        assert!(textures <= 16, "{pipeline:?} reads {textures} textures");
    }
    // Every light lives in one bounded array; WebGL2's smallest uniform
    // block (16 KiB) holds the frame many times over.
    assert!(source.contains("array<Light, MAX_LIGHTS>"));
}

#[test]
fn a_lightmapped_wireframe_reads_more_textures_than_gl_has() {
    // Why the renderer draws a wireframe's edges on GL with
    // fs_edges_unbaked: fs_edges reads the lightmap beside the corners.
    let source = format!("{TONE}{}", include_str!("../../src/shaders/lit.wgsl"));
    let [(_, textures)] = pipeline_textures(&source, &[("vs_edges", "fs_edges")])[..] else {
        unreachable!()
    };
    assert_eq!(textures, 17);
}

#[test]
fn the_blit_shader_runs_on_webgl2() {
    translates("blit", include_str!("../../src/shaders/blit.wgsl"));
}

#[test]
fn the_sky_box_runs_on_webgl2() {
    let source = format!("{TONE}{}", include_str!("../../src/shaders/sky.wgsl"));
    translates("sky", &source);
    let pipelines = [("vs_main", "fs_main"), ("vs_main", "fs_cube")];
    for (pipeline, textures) in pipeline_textures(&source, &pipelines) {
        assert!(textures <= 16, "{pipeline:?} reads {textures} textures");
    }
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
