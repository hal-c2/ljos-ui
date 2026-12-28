//! The GL painter's programs written from ljos_render's WGSL: naga's GLSL
//! for ES 3.00 and for desktop 3.30, and what each program binds.
//!
//! Run by build.rs, so that a program carries the text and not naga, and
//! by src/gl_text.rs's test, which holds the text a program carries
//! against what naga writes now.
//!
//! Sources: naga's public API; crates/ljos_render/src/shaders, whose
//! shaders these are; ARCHITECTURE.md §7.1.1.
//!
//! GL counts rows from the bottom, the shaders from the top. The pictures
//! of the blur keep the shaders' order (row 0 at the top, as in wgpu), so
//! naga flips the blur's clip space. The glass draws onto the window, so
//! its vertex shader is translated without that flip, and its fragment
//! shader is given the pixel's position counted from the top in place of
//! `gl_FragCoord` ([`from_top`]): the device pixels it works in, its grain
//! and its light are then those B0 computes for it and R draws.

use naga::back::glsl;
use std::fmt::Write as _;

/// The GLSL of one program and how its resources are bound.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Text {
    pub(crate) vertex: String,
    pub(crate) fragment: String,
    /// Each uniform block's name and the buffer binding it takes.
    pub(crate) blocks: Vec<(String, u32)>,
    /// The combined samplers and the texture unit each reads.
    pub(crate) samplers: Vec<(String, u32)>,
}

/// The WGSL the programs are written from.
pub(crate) struct Sources<'a> {
    pub(crate) blur: &'a str,
    pub(crate) glass: &'a str,
    pub(crate) blend: &'a str,
}

/// Every program for one GLSL version, each under the name of its field in
/// src/gl_text.rs's `Texts`.
pub(crate) fn texts(sources: &Sources<'_>, es: bool) -> Result<[(&'static str, Text); 4], String> {
    let [down, up] = blur(sources.blur, es)?;
    Ok([
        ("blur_down", down),
        ("blur_up", up),
        ("glass", glass(sources.glass, es)?),
        ("blend", blend(sources.blend, es)?),
    ])
}

/// The Rust src/gl_text.rs includes: `ES`, `DESKTOP` and `TARGET_HEIGHT`.
pub(crate) fn rust(sources: &Sources<'_>) -> Result<String, String> {
    let mut out = format!(
        "/// The uniform the glass is told the target's height by.\n\
         pub(crate) const TARGET_HEIGHT: &str = {TARGET_HEIGHT:?};\n"
    );
    for (name, es) in [("ES", true), ("DESKTOP", false)] {
        // Writing to a String does not fail.
        let _ = writeln!(out, "static {name}: Texts = Texts {{");
        for (field, text) in texts(sources, es)? {
            let _ = writeln!(
                out,
                "    {field}: Text {{ vertex: {:?}, fragment: {:?}, blocks: &{:?}, samplers: &{:?} }},",
                text.vertex, text.fragment, text.blocks, text.samplers
            );
        }
        let _ = writeln!(out, "}};");
    }
    Ok(out)
}

/// The GLSL version GL runs: ES 3.00 on GLES, 3.30 on desktop GL, as the
/// `ShaderEffect` programs do.
fn version(es: bool) -> glsl::Version {
    if es {
        glsl::Version::Embedded {
            version: 300,
            is_webgl: false,
        }
    } else {
        glsl::Version::Desktop(330)
    }
}

/// The WGSL `source` parsed and validated, as ljos_render's shader test
/// does.
fn parse(source: &str) -> Result<(naga::Module, naga::valid::ModuleInfo), String> {
    let module = naga::front::wgsl::parse_str(source).map_err(|e| e.emit_to_string(source))?;
    let info = naga::valid::Validator::new(
        naga::valid::ValidationFlags::all(),
        naga::valid::Capabilities::empty(),
    )
    .validate(&module)
    .map_err(|e| e.emit_to_string(source))?;
    Ok((module, info))
}

/// One entry point in GLSL. `flip` is naga's own move from wgpu's clip
/// space to GL's, which turns the picture upside down in GL's rows: what
/// keeps a picture drawn into a texture in wgpu's order.
fn write(
    module: &naga::Module,
    info: &naga::valid::ModuleInfo,
    stage: naga::ShaderStage,
    entry: &str,
    es: bool,
    flip: bool,
) -> Result<(String, glsl::ReflectionInfo), String> {
    let options = glsl::Options {
        version: version(es),
        writer_flags: if flip {
            glsl::WriterFlags::ADJUST_COORDINATE_SPACE
        } else {
            glsl::WriterFlags::empty()
        },
        ..Default::default()
    };
    let pipeline = glsl::PipelineOptions {
        shader_stage: stage,
        entry_point: entry.into(),
        multiview: None,
    };
    let mut out = String::new();
    let reflection = glsl::Writer::new(
        &mut out,
        module,
        info,
        &options,
        &pipeline,
        naga::proc::BoundsCheckPolicies::default(),
    )
    .and_then(|mut w| w.write())
    .map_err(|e| format!("{entry}: {e}"))?;
    Ok((out, reflection))
}

/// The program of `vs_main` and `fragment`. `uniforms` are the WGSL
/// bindings of the uniform blocks, in the order of the buffer bindings
/// they take, and `textures` those of the textures, in the order of the
/// units they are read from.
fn program(
    source: &str,
    fragment: &str,
    es: bool,
    flip: bool,
    uniforms: &[u32],
    textures: &[u32],
) -> Result<Text, String> {
    let (module, info) = parse(source)?;
    let (vertex, vr) = write(
        &module,
        &info,
        naga::ShaderStage::Vertex,
        "vs_main",
        es,
        flip,
    )?;
    let (fragment, fr) = write(
        &module,
        &info,
        naga::ShaderStage::Fragment,
        fragment,
        es,
        flip,
    )?;
    let slot = |handle: naga::Handle<naga::GlobalVariable>, wanted: &[u32]| {
        let binding = module.global_variables[handle].binding.as_ref()?.binding;
        Some(wanted.iter().position(|&w| w == binding)? as u32)
    };
    let mut blocks = Vec::new();
    let mut samplers = Vec::new();
    for r in [&vr, &fr] {
        for (&handle, name) in &r.uniforms {
            let slot = slot(handle, uniforms)
                .ok_or_else(|| format!("{name}: a uniform block of no known binding"))?;
            blocks.push((name.clone(), slot));
        }
        for (name, mapping) in &r.texture_mapping {
            let unit = slot(mapping.texture, textures)
                .ok_or_else(|| format!("{name}: a texture of no known binding"))?;
            samplers.push((name.clone(), unit));
        }
    }
    // naga reflects into hash maps: sorted, two builds write one text.
    for bound in [&mut blocks, &mut samplers] {
        bound.sort();
        bound.dedup();
    }
    Ok(Text {
        vertex,
        fragment,
        blocks,
        samplers,
    })
}

/// The blur's two programs: `vs_main` with `fs_down`, and with `fs_up`.
/// Both draw into the blur's pictures, so both are flipped.
fn blur(source: &str, es: bool) -> Result<[Text; 2], String> {
    let program = |entry| program(source, entry, es, true, &[0], &[1]);
    Ok([program("fs_down")?, program("fs_up")?])
}

/// The glass: drawn onto the target, so not flipped, and told where its
/// pixel is from the top ([`from_top`]). `glass` takes buffer binding 0
/// and `quad` 1; the blurred picture is on unit 0, the sharp one on 1 and
/// the wider gaussian on 2.
fn glass(source: &str, es: bool) -> Result<Text, String> {
    let mut text = program(source, "fs_main", es, false, &[0, 3], &[1, 4, 5])?;
    text.fragment = from_top(&text.fragment);
    Ok(text)
}

/// The composite of a blend group: drawn onto the target, so not flipped.
/// The uniforms take buffer binding 0; the layer is read from texture unit
/// 0 and the copy beneath from unit 1.
fn blend(source: &str, es: bool) -> Result<Text, String> {
    program(source, "fs_main", es, false, &[0], &[1, 2])
}

/// The uniform the glass is told the target's height by.
const TARGET_HEIGHT: &str = "ljos_target_height";

/// `fragment` with `gl_FragCoord` counted from the target's top, as WGSL's
/// `@builtin(position)` is: pixel centres, so `height - y` is exact.
pub(crate) fn from_top(fragment: &str) -> String {
    let flipped =
        format!("vec4(gl_FragCoord.x, {TARGET_HEIGHT} - gl_FragCoord.y, gl_FragCoord.zw)");
    let body = fragment.replace("gl_FragCoord", &flipped);
    // `highp` is allowed by GLSL 3.30 and needed before ES's default
    // precision is declared.
    let declared = format!("uniform highp float {TARGET_HEIGHT};\n");
    let mut at = 0;
    for line in body.split_inclusive('\n') {
        let t = line.trim();
        if t.is_empty() || t.starts_with('#') || t.starts_with("precision ") {
            at += line.len();
        } else {
            break;
        }
    }
    let mut out = String::with_capacity(body.len() + declared.len());
    out.push_str(&body[..at]);
    out.push_str(&declared);
    out.push_str(&body[at..]);
    out
}
