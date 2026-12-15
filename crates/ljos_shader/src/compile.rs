//! GLSL 440 and WGSL to GLSL ES 3.00, GLSL 3.30 and WGSL, with naga.

use naga::back::glsl;
use naga::valid::{Capabilities, ModuleInfo, ValidationFlags, Validator};
use naga::{
    AddressSpace, ArraySize, Binding, BuiltIn, Expression, Handle, Module, ResourceBinding,
    ScalarKind, ShaderStage, Span, TypeInner, VectorSize,
};

use crate::reflect::{WGSL_FRAGMENT, WGSL_VERTEX, wgsl_with_prelude};
use crate::rewrite::{TEXTURE_SUFFIX, rewrite};
use crate::{
    BLOCK_ALIGNMENT, Block, Compiled, Error, MATRIX_MEMBER, Member, OPACITY_MEMBER,
    OWN_BLOCK_OFFSET, SIZE_MEMBER, Sampler, Stage, Type,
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
    let info = if drop_point_size(&mut module) {
        validate(&module, &text)?
    } else {
        info
    };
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
    same_as_std140(&module)?;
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

/// The uniform blocks the GL text has, each a range of the program's
/// buffer: by group and binding, the first at its start, group 1's from
/// [`OWN_BLOCK_OFFSET`], and each after the one before it at the next
/// multiple of [`BLOCK_ALIGNMENT`]. `name` gives a member's name by its
/// group and its name in the source.
fn blocks(
    module: &Module,
    reflection: &glsl::ReflectionInfo,
    name: impl Fn(u32, &str) -> String,
) -> Vec<Block> {
    let mut all: Vec<_> = module
        .global_variables
        .iter()
        .filter(|(_, v)| v.space == AddressSpace::Uniform)
        .filter_map(|(handle, var)| {
            let TypeInner::Struct { members, span } = &module.types[var.ty].inner else {
                return None;
            };
            let at = var
                .binding
                .as_ref()
                .map_or((0, 0), |b| (b.group, b.binding));
            // GL binds the block's std140 size, which is at least a
            // `vec4`; WGSL's span can be shorter.
            let size = (*span)
                .max(std140(module, var.ty).size)
                .next_multiple_of(16);
            Some((at, handle, members, size))
        })
        .collect();
    all.sort_by_key(|b| b.0);
    // Every block of the module is laid out, read or not: both stages
    // come from one module, so a block is where the other stage has it.
    // Stages from two files are placed again by `Program::new`.
    let mut end: u32 = 0;
    let mut found = Vec::new();
    for ((group, binding), handle, members, size) in all {
        let mut offset = end.next_multiple_of(BLOCK_ALIGNMENT);
        if group > 0 {
            offset = offset.max(OWN_BLOCK_OFFSET);
        }
        end = offset + size;
        // Only what the stage reads is in its GL text.
        let Some(gl_name) = reflection.uniforms.get(&handle) else {
            continue;
        };
        found.push(Block {
            gl_name: gl_name.clone(),
            group,
            binding,
            offset,
            size,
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
        });
    }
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

/// WGSL has no point size and wgpu draws every point one pixel wide, so
/// a vertex stage's `gl_PointSize` stays in its GL text: the WGSL entry
/// point's result leaves it out, and the WGSL keeps only what the entry
/// point uses. Says whether it did.
fn drop_point_size(module: &mut Module) -> bool {
    let mut dropped = false;
    for ep in &mut module.entry_points {
        let Some(result) = ep.function.result.as_mut() else {
            continue;
        };
        let old = result.ty;
        let ty = &module.types[old];
        let TypeInner::Struct { members, span } = &ty.inner else {
            continue;
        };
        let Some(at) = members
            .iter()
            .position(|m| m.binding == Some(Binding::BuiltIn(BuiltIn::PointSize)))
        else {
            continue;
        };
        let mut kept = members.clone();
        kept.remove(at);
        let without = naga::Type {
            name: ty.name.clone(),
            inner: TypeInner::Struct {
                members: kept,
                span: *span,
            },
        };
        let new = module.types.insert(without, Span::UNDEFINED);
        result.ty = new;
        for (_, e) in ep.function.expressions.iter_mut() {
            if let Expression::Compose { ty, components } = e
                && *ty == old
            {
                *ty = new;
                components.remove(at);
            }
        }
        dropped = true;
    }
    if dropped {
        // The WGSL writer prints every struct in the module, used or not,
        // so the old result type would bring the point size back.
        // Compacting keeps what the entry points reach.
        naga::compact::compact(module, naga::compact::KeepUnused::No);
    }
    dropped
}

/// Where a type sits in a std140 block.
#[derive(Clone, Copy)]
struct Std140 {
    align: u32,
    size: u32,
}

/// A type's alignment and size under std140, the layout of the GL text's
/// blocks.
fn std140(module: &Module, ty: Handle<naga::Type>) -> Std140 {
    let vec4 = |a: u32| a.next_multiple_of(16);
    match &module.types[ty].inner {
        TypeInner::Scalar(s) | TypeInner::Atomic(s) => Std140 {
            align: u32::from(s.width),
            size: u32::from(s.width),
        },
        TypeInner::Vector { size, scalar } => {
            let width = u32::from(scalar.width);
            let n = *size as u32;
            Std140 {
                align: width * if n == 2 { 2 } else { 4 },
                size: width * n,
            }
        }
        // Columns are an array of vectors, each a `vec4` apart.
        TypeInner::Matrix {
            columns, scalar, ..
        } => Std140 {
            align: 16,
            size: vec4(u32::from(scalar.width) * 4) * *columns as u32,
        },
        TypeInner::Array { base, size, .. } => {
            let element = std140(module, *base);
            let stride = element.size.next_multiple_of(vec4(element.align));
            let count = match size {
                ArraySize::Constant(n) => n.get(),
                _ => 1,
            };
            Std140 {
                align: vec4(element.align),
                size: stride * count,
            }
        }
        TypeInner::Struct { members, .. } => {
            let mut end: u32 = 0;
            let mut align = 16;
            for m in members {
                let t = std140(module, m.ty);
                align = align.max(t.align);
                end = end.next_multiple_of(t.align) + t.size;
            }
            Std140 {
                align,
                size: end.next_multiple_of(align),
            }
        }
        _ => Std140 { align: 4, size: 4 },
    }
}

/// The GL text declares a WGSL file's blocks member by member, so GL lays
/// them out as std140. Where WGSL puts a member elsewhere (`@size`,
/// `@align`, a matrix of two rows, an array of narrow elements), GL would
/// read other bytes than wgpu: the file is refused, naming the member.
fn same_as_std140(module: &Module) -> Result<(), Error> {
    for (_, var) in module.global_variables.iter() {
        if var.space == AddressSpace::Uniform {
            same_struct(module, var.ty)?;
        }
    }
    Ok(())
}

fn same_struct(module: &Module, ty: Handle<naga::Type>) -> Result<(), Error> {
    let t = &module.types[ty];
    let TypeInner::Struct { members, .. } = &t.inner else {
        return Ok(());
    };
    let struct_name = t.name.as_deref().unwrap_or("struct");
    let mut end: u32 = 0;
    for m in members {
        let gl = std140(module, m.ty);
        let at = end.next_multiple_of(gl.align);
        end = at + gl.size;
        let name = || format!("`{struct_name}.{}`", m.name.as_deref().unwrap_or("?"));
        if m.offset != at {
            return Err(Error::Compile(format!(
                "{} is at byte {} in WGSL but {at} in the GL text's std140 block, so GL would \
                 read other bytes; leave out @size and @align, or pad with members of its own",
                name(),
                m.offset,
            )));
        }
        same_inside(module, m.ty).map_err(|why| Error::Compile(format!("{}: {why}", name())))?;
    }
    Ok(())
}

/// What makes a member's own layout differ between WGSL and std140.
fn same_inside(module: &Module, ty: Handle<naga::Type>) -> Result<(), String> {
    match &module.types[ty].inner {
        TypeInner::Matrix { rows, .. } if *rows == VectorSize::Bi => Err(
            "a matrix of two rows has its columns 8 bytes apart in WGSL but 16 in the GL \
             text's std140 block; use vec4f members"
                .to_owned(),
        ),
        TypeInner::Array { base, stride, .. } => {
            let element = std140(module, *base);
            let gl = element
                .size
                .next_multiple_of(element.align.next_multiple_of(16));
            if *stride != gl {
                return Err(format!(
                    "its elements are {stride} bytes apart in WGSL but {gl} in the GL text's \
                     std140 block; use elements of 16 bytes"
                ));
            }
            same_inside(module, *base)
        }
        TypeInner::Struct { .. } => same_struct(module, ty).map_err(|e| e.to_string()),
        _ => Ok(()),
    }
}
