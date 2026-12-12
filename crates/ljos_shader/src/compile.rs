//! GLSL 440 and WGSL to GLSL ES 3.00, GLSL 3.30 and WGSL, with naga.

use naga::back::glsl;
use naga::valid::{Capabilities, ModuleInfo, ValidationFlags, Validator};
use naga::{
    AddressSpace, Handle, Module, ResourceBinding, ScalarKind, ShaderStage, TypeInner, VectorSize,
};

use crate::reflect::{WGSL_FRAGMENT, WGSL_VERTEX, wgsl_with_prelude};
use crate::rewrite::{TEXTURE_SUFFIX, rewrite};
use crate::{
    Block, Compiled, Error, MATRIX_MEMBER, Member, OPACITY_MEMBER, OWN_BLOCK_OFFSET, SIZE_MEMBER,
    Sampler, Stage, Type,
};

/// The first binding of a GLSL vertex stage's textures in WGSL: half of
/// the bindings wgpu allows in a group, so far past a fragment stage's.
const VERTEX_TEXTURES: u32 = 500;

/// Compiles the shader file `name` (by its suffix: GLSL 440 `.vert` or
/// `.frag`, one stage; `.wgsl`, its fragment stage and its vertex stage if
/// it has one) to the stages its `.ljsh` holds. `None`: `name` is no
/// shader file. What `ljos shaders` writes, and what a build carries for a
/// program that links no naga.
pub fn compile_file(name: &str, source: &str) -> Option<Result<Vec<Compiled>, Error>> {
    let suffix = name.rsplit_once('.')?.1;
    Some(match suffix {
        "vert" => compile(source, Stage::Vertex).map(|stage| vec![stage]),
        "frag" => compile(source, Stage::Fragment).map(|stage| vec![stage]),
        "wgsl" => compile_wgsl_file(source),
        _ => return None,
    })
}

fn compile_wgsl_file(source: &str) -> Result<Vec<Compiled>, Error> {
    let mut stages = Vec::with_capacity(2);
    match compile_wgsl(source, Stage::Vertex) {
        Ok(vertex) => stages.push(vertex),
        // The item's default vertex stage draws it.
        Err(Error::NoVertex) => {}
        Err(e) => return Err(e),
    }
    stages.push(compile_wgsl(source, Stage::Fragment)?);
    Ok(stages)
}

/// Compiles one stage of a GLSL 440 shader (Qt's layout).
pub fn compile(source: &str, stage: Stage) -> Result<Compiled, Error> {
    let text = rewrite(source);
    let naga_stage = naga_stage(stage);
    let mut module = naga::front::glsl::Frontend::default()
        .parse(&naga::front::glsl::Options::from(naga_stage), &text)
        .map_err(|e| Error::Compile(e.emit_to_string(&text).trim_end().to_owned()))?;
    let info = validate(&module, &text)?;
    let gl = gl_texts(&module, &info, stage, "main")?;
    let blocks = blocks(&module, &gl.reflection, |_, name| name.to_owned());
    let pairs = pairs(&module, &gl.reflection);
    // WGSL for wgpu: the rewrite's samplers sit 1000 bindings past their
    // textures, past what wgpu allows in a group, so the module's
    // resources are numbered again, in group 0: the block where Qt put
    // it, then each texture and its sampler after the last binding. Each
    // stage is compiled alone, so a vertex stage's textures start at
    // `VERTEX_TEXTURES`, where the fragment stage's do not reach: two
    // stages sampling different textures never share a binding.
    let mut next = module
        .global_variables
        .iter()
        .filter(|(_, v)| v.space == AddressSpace::Uniform)
        .filter_map(|(_, v)| v.binding.as_ref().map(|b| b.binding + 1))
        .max()
        .unwrap_or(0);
    if stage == Stage::Vertex {
        next = next.max(VERTEX_TEXTURES);
    }
    let mut samplers = Vec::with_capacity(pairs.len());
    for pair in pairs {
        let texture = (0, next);
        let sampler = (0, next + 1);
        next += 2;
        module.global_variables.get_mut(pair.texture).binding = Some(ResourceBinding {
            group: texture.0,
            binding: texture.1,
        });
        if let Some(s) = pair.sampler {
            module.global_variables.get_mut(s).binding = Some(ResourceBinding {
                group: sampler.0,
                binding: sampler.1,
            });
        }
        let name = pair.name.strip_suffix(TEXTURE_SUFFIX).unwrap_or(&pair.name);
        samplers.push(Sampler {
            name: name.to_owned(),
            gl_name: pair.gl_name,
            texture,
            sampler,
        });
    }
    let wgsl =
        naga::back::wgsl::write_string(&module, &info, naga::back::wgsl::WriterFlags::empty())
            .map_err(|e| Error::Compile(format!("cannot write WGSL: {e}")))?;
    Ok(Compiled {
        stage,
        es300: gl.es300,
        gl330: gl.gl330,
        wgsl,
        entry: "main".to_owned(),
        blocks,
        samplers,
    })
}

/// Compiles one stage of a WGSL shader file: its `@fragment fn fragment`,
/// or its `@vertex fn vertex` ([`Error::NoVertex`] when it has none).
/// The WGSL kept is the file with Ljós's resources appended, as
/// [`crate::reflect`] reads it.
pub fn compile_wgsl(source: &str, stage: Stage) -> Result<Compiled, Error> {
    let text = wgsl_with_prelude(source);
    let module = naga::front::wgsl::parse_str(&text)
        .map_err(|e| Error::Compile(e.emit_to_string(&text).trim_end().to_owned()))?;
    let entry = match stage {
        Stage::Vertex => WGSL_VERTEX,
        Stage::Fragment => WGSL_FRAGMENT,
    };
    if !module
        .entry_points
        .iter()
        .any(|e| e.stage == naga_stage(stage) && e.name == entry)
    {
        return Err(match stage {
            Stage::Vertex => Error::NoVertex,
            Stage::Fragment => Error::Compile(format!(
                "the file has no `@fragment fn {WGSL_FRAGMENT}`, which draws each pixel"
            )),
        });
    }
    let info = validate(&module, &text)?;
    let gl = gl_texts(&module, &info, stage, entry)?;
    // The `ljos` block's members by the names the painter fills.
    let blocks = blocks(&module, &gl.reflection, |group, name| {
        let filled = match (group, name) {
            (0, "matrix") => MATRIX_MEMBER,
            (0, "opacity") => OPACITY_MEMBER,
            (0, "size") => SIZE_MEMBER,
            _ => name,
        };
        filled.to_owned()
    });
    let at = |h: Handle<naga::GlobalVariable>| {
        module.global_variables[h]
            .binding
            .as_ref()
            .map_or((0, 0), |b| (b.group, b.binding))
    };
    let samplers = pairs(&module, &gl.reflection)
        .into_iter()
        .map(|pair| Sampler {
            texture: at(pair.texture),
            sampler: pair.sampler.map_or((0, 0), at),
            name: pair.name,
            gl_name: pair.gl_name,
        })
        .collect();
    Ok(Compiled {
        stage,
        es300: gl.es300,
        gl330: gl.gl330,
        wgsl: text,
        entry: entry.to_owned(),
        blocks,
        samplers,
    })
}

fn naga_stage(stage: Stage) -> ShaderStage {
    match stage {
        Stage::Vertex => ShaderStage::Vertex,
        Stage::Fragment => ShaderStage::Fragment,
    }
}

fn validate(module: &Module, text: &str) -> Result<ModuleInfo, Error> {
    Validator::new(ValidationFlags::all(), Capabilities::all())
        .validate(module)
        .map_err(|e| Error::Compile(e.emit_to_string(text).trim_end().to_owned()))
}

struct GlTexts {
    es300: String,
    gl330: String,
    reflection: glsl::ReflectionInfo,
}

fn gl_texts(
    module: &Module,
    info: &ModuleInfo,
    stage: Stage,
    entry: &str,
) -> Result<GlTexts, Error> {
    let write = |version| -> Result<(String, glsl::ReflectionInfo), Error> {
        let options = glsl::Options {
            version,
            // Not ADJUST_COORDINATE_SPACE: qt_Matrix already maps to GL's
            // clip space.
            writer_flags: glsl::WriterFlags::empty(),
            ..Default::default()
        };
        let pipeline = glsl::PipelineOptions {
            shader_stage: naga_stage(stage),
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
        .map_err(|e| Error::Compile(format!("cannot write GLSL {version}: {e}")))?;
        Ok((out, reflection))
    };
    let (es300, reflection) = write(glsl::Version::Embedded {
        version: 300,
        is_webgl: false,
    })?;
    let (gl330, _) = write(glsl::Version::Desktop(330))?;
    Ok(GlTexts {
        es300,
        gl330,
        reflection,
    })
}

/// The uniform blocks the GL text has, by group: group 0 at the start of
/// the program's buffer, group 1 at [`OWN_BLOCK_OFFSET`]. `name` gives a
/// member's name by its group and its name in the source.
fn blocks(
    module: &Module,
    reflection: &glsl::ReflectionInfo,
    name: impl Fn(u32, &str) -> String,
) -> Vec<Block> {
    let mut found: Vec<Block> = module
        .global_variables
        .iter()
        .filter(|(_, v)| v.space == AddressSpace::Uniform)
        .filter_map(|(handle, var)| {
            let TypeInner::Struct { members, span } = &module.types[var.ty].inner else {
                return None;
            };
            let (group, binding) = var
                .binding
                .as_ref()
                .map_or((0, 0), |b| (b.group, b.binding));
            let offset = if group == 0 { 0 } else { OWN_BLOCK_OFFSET };
            Some(Block {
                // Only what the stage reads is in its GL text.
                gl_name: reflection.uniforms.get(&handle)?.clone(),
                group,
                binding,
                offset,
                size: *span,
                members: members
                    .iter()
                    .filter_map(|m| {
                        Some(Member {
                            name: name(group, m.name.as_deref()?),
                            offset: offset + m.offset,
                            ty: ty(&module.types[m.ty].inner),
                        })
                    })
                    .collect(),
            })
        })
        .collect();
    found.sort_by_key(|b| (b.group, b.binding));
    found
}

fn dim(size: VectorSize) -> u8 {
    size as u8
}

fn ty(inner: &TypeInner) -> Type {
    match *inner {
        TypeInner::Scalar(s) => match s.kind {
            ScalarKind::Float => Type::Float,
            ScalarKind::Sint => Type::Int,
            ScalarKind::Uint => Type::Uint,
            _ => Type::Other,
        },
        TypeInner::Vector { size, scalar } => match scalar.kind {
            ScalarKind::Float => Type::Vec(dim(size)),
            ScalarKind::Sint => Type::IVec(dim(size)),
            _ => Type::Other,
        },
        TypeInner::Matrix { columns, rows, .. } => Type::Mat {
            columns: dim(columns),
            rows: dim(rows),
        },
        _ => Type::Other,
    }
}

/// A texture the GL text samples, with the sampler that samples it.
struct Pair {
    /// The texture's name in the source.
    name: String,
    gl_name: String,
    texture: Handle<naga::GlobalVariable>,
    sampler: Option<Handle<naga::GlobalVariable>>,
}

/// The textures the stage samples, in the order of their bindings.
fn pairs(module: &Module, reflection: &glsl::ReflectionInfo) -> Vec<Pair> {
    let mut found: Vec<((u32, u32), Pair)> = reflection
        .texture_mapping
        .iter()
        .filter_map(|(gl_name, mapping)| {
            let var = &module.global_variables[mapping.texture];
            let name = var.name.clone()?;
            Some((
                var.binding
                    .as_ref()
                    .map_or((0, 0), |b| (b.group, b.binding)),
                Pair {
                    name,
                    gl_name: gl_name.clone(),
                    texture: mapping.texture,
                    sampler: mapping.sampler,
                },
            ))
        })
        .collect();
    found.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.name.cmp(&b.1.name)));
    found.into_iter().map(|(_, p)| p).collect()
}
