//! What a shader file declares, as the properties of the type importing it
//! makes (`import "ripple.wgsl" as Ripple`, docs/DIALECT.md §4.23): each
//! uniform a typed property, each texture an `Item`.
//!
//! WGSL keeps Ljós's resources in `@group(0)` (the item's matrix, opacity
//! and size, declared here and appended to the file, so the author's line
//! numbers stay theirs) and the author's in `@group(1)`: one `var<uniform>`
//! struct, whose fields are the properties, and textures. GLSL keeps Qt's
//! layout: one block with `qt_Matrix` and `qt_Opacity` first, and samplers.

use naga::valid::{Capabilities, ValidationFlags, Validator};
use naga::{AddressSpace, Module, ScalarKind, ShaderStage, TypeInner, VectorSize};

use crate::Error;
use crate::rewrite::{TEXTURE_SUFFIX, rewrite};

/// The language of a shader file, by its extension.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Language {
    /// `.wgsl`: both stages in one file.
    Wgsl,
    /// `.frag` (GLSL 440, Qt's layout): a `.vert` of the same stem beside
    /// it is its vertex stage.
    Glsl,
}

impl Language {
    /// The language of the file at `path`, if it is a shader a type is
    /// made of.
    pub fn of(path: &str) -> Option<Self> {
        if path.ends_with(".wgsl") {
            Some(Self::Wgsl)
        } else if path.ends_with(".frag") {
            Some(Self::Glsl)
        } else {
            None
        }
    }
}

/// What Ljós appends to a WGSL file: its resources, which the painter fills
/// from where the item is. An author's code reads `ljos.opacity`.
pub const WGSL_PRELUDE: &str = "
struct Ljos {
    matrix: mat4x4f,
    opacity: f32,
    size: vec2f,
}
@group(0) @binding(0) var<uniform> ljos: Ljos;
";

/// The entry points of a WGSL file.
pub const WGSL_FRAGMENT: &str = "fragment";
pub const WGSL_VERTEX: &str = "vertex";

/// The uniforms an item already has: fed from its own member, never a
/// second property.
pub const ITEM_MEMBERS: [&str; 3] = ["width", "height", "opacity"];

/// Qt's uniforms, which the painter fills.
const QT_MEMBERS: [&str; 2] = ["qt_Matrix", "qt_Opacity"];

/// The property type a uniform is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PropertyType {
    Real,
    Int,
    Bool,
    Vector2d,
    Vector3d,
    Vector4d,
    /// A `vec4` named or annotated as a colour: passed premultiplied.
    Color,
    Matrix4x4,
    /// Anything else the shader declares (an `ivec2`, a `mat3`, an array):
    /// a property of no type, packed as numbers.
    Var,
}

impl PropertyType {
    /// Its name in a QML file.
    pub fn name(self) -> &'static str {
        match self {
            Self::Real => "real",
            Self::Int => "int",
            Self::Bool => "bool",
            Self::Vector2d => "vector2d",
            Self::Vector3d => "vector3d",
            Self::Vector4d => "vector4d",
            Self::Color => "color",
            Self::Matrix4x4 => "matrix4x4",
            Self::Var => "var",
        }
    }
}

/// One uniform of the shader.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Uniform {
    pub name: String,
    pub ty: PropertyType,
}

/// What a shader file declares.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Reflected {
    /// In the order the file declares them, less [`ITEM_MEMBERS`] and Qt's.
    pub uniforms: Vec<Uniform>,
    /// The textures by the names the file gives them, in the order of their
    /// bindings.
    pub textures: Vec<String>,
    /// Whether the file has its own vertex stage (a WGSL `@vertex fn
    /// vertex`); a GLSL file's is the `.vert` beside it.
    pub vertex: bool,
}

/// Reads what the shader `source`, in `language`, declares. The text of an
/// error is naga's, at the file's own lines.
pub fn reflect(source: &str, language: Language) -> Result<Reflected, Error> {
    match language {
        Language::Wgsl => reflect_wgsl(source),
        Language::Glsl => reflect_glsl(source),
    }
}

fn validate(module: &Module, text: &str) -> Result<(), Error> {
    Validator::new(ValidationFlags::all(), Capabilities::all())
        .validate(module)
        .map(|_| ())
        .map_err(|e| Error::Compile(e.emit_to_string(text).trim_end().to_owned()))
}

/// The WGSL `source` with Ljós's resources appended.
pub fn wgsl_with_prelude(source: &str) -> String {
    let mut text = String::with_capacity(source.len() + WGSL_PRELUDE.len() + 1);
    text.push_str(source);
    if !text.ends_with('\n') {
        text.push('\n');
    }
    text.push_str(WGSL_PRELUDE);
    text
}

fn reflect_wgsl(source: &str) -> Result<Reflected, Error> {
    let text = wgsl_with_prelude(source);
    let module = naga::front::wgsl::parse_str(&text)
        .map_err(|e| Error::Compile(e.emit_to_string(&text).trim_end().to_owned()))?;
    validate(&module, &text)?;
    if !module
        .entry_points
        .iter()
        .any(|e| e.stage == ShaderStage::Fragment && e.name == WGSL_FRAGMENT)
    {
        return Err(Error::Compile(format!(
            "the file has no `@fragment fn {WGSL_FRAGMENT}`, which draws each pixel"
        )));
    }
    let vertex = module
        .entry_points
        .iter()
        .any(|e| e.stage == ShaderStage::Vertex && e.name == WGSL_VERTEX);
    let mut uniforms = Vec::new();
    let mut textures: Vec<(u32, String)> = Vec::new();
    let colours = colour_marks(source);
    for (_, var) in module.global_variables.iter() {
        let Some(binding) = &var.binding else {
            continue;
        };
        let name = var.name.clone().unwrap_or_default();
        if binding.group == 0 {
            if name != "ljos" {
                return Err(Error::Compile(format!(
                    "`{name}` is in @group(0), which is Ljós's; put it in @group(1)"
                )));
            }
            continue;
        }
        if binding.group != 1 {
            return Err(Error::Compile(format!(
                "`{name}` is in @group({}); a shader's own resources are in @group(1)",
                binding.group
            )));
        }
        match &module.types[var.ty].inner {
            TypeInner::Struct { members, .. } if var.space == AddressSpace::Uniform => {
                if !uniforms.is_empty() {
                    return Err(Error::Compile(format!(
                        "`{name}` is a second uniform struct; a shader has one, whose fields are its properties"
                    )));
                }
                for m in members {
                    let Some(field) = m.name.clone() else {
                        continue;
                    };
                    if ITEM_MEMBERS.contains(&field.as_str()) {
                        continue;
                    }
                    let mut ty = property_type(&module.types[m.ty].inner);
                    if ty == PropertyType::Vector4d
                        && (is_colour_name(&field) || colours.contains(&field))
                    {
                        ty = PropertyType::Color;
                    }
                    uniforms.push(Uniform { name: field, ty });
                }
            }
            TypeInner::Image { .. } => textures.push((binding.binding, name)),
            _ => {}
        }
    }
    textures.sort();
    Ok(Reflected {
        uniforms,
        textures: textures.into_iter().map(|(_, name)| name).collect(),
        vertex,
    })
}

fn reflect_glsl(source: &str) -> Result<Reflected, Error> {
    let text = rewrite(source);
    let module = naga::front::glsl::Frontend::default()
        .parse(
            &naga::front::glsl::Options::from(ShaderStage::Fragment),
            &text,
        )
        .map_err(|e| Error::Compile(e.emit_to_string(&text).trim_end().to_owned()))?;
    validate(&module, &text)?;
    let mut uniforms = Vec::new();
    if let Some((_, var)) = module
        .global_variables
        .iter()
        .find(|(_, v)| v.space == AddressSpace::Uniform)
        && let TypeInner::Struct { members, .. } = &module.types[var.ty].inner
    {
        for m in members {
            let Some(field) = m.name.clone() else {
                continue;
            };
            if QT_MEMBERS.contains(&field.as_str()) || ITEM_MEMBERS.contains(&field.as_str()) {
                continue;
            }
            let mut ty = property_type(&module.types[m.ty].inner);
            if ty == PropertyType::Vector4d && is_colour_name(&field) {
                ty = PropertyType::Color;
            }
            uniforms.push(Uniform { name: field, ty });
        }
    }
    let mut textures: Vec<(u32, String)> = module
        .global_variables
        .iter()
        .filter(|(_, v)| matches!(module.types[v.ty].inner, TypeInner::Image { .. }))
        .filter_map(|(_, v)| {
            let name = v.name.as_deref()?;
            Some((
                v.binding.as_ref().map_or(0, |b| b.binding),
                name.strip_suffix(TEXTURE_SUFFIX).unwrap_or(name).to_owned(),
            ))
        })
        .collect();
    textures.sort();
    Ok(Reflected {
        uniforms,
        textures: textures.into_iter().map(|(_, name)| name).collect(),
        vertex: false,
    })
}

fn is_colour_name(name: &str) -> bool {
    name.ends_with("Color") || name.ends_with("color")
}

/// The fields a `// @ljos color` comment marks: the field on its line, or
/// on the next line that declares one.
fn colour_marks(source: &str) -> Vec<String> {
    let field = |code: &str| {
        let (name, _) = code.split_once(':')?;
        let name = name.trim();
        (!name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'))
            .then(|| name.to_owned())
    };
    let mut marked = Vec::new();
    let mut pending = false;
    for line in source.lines() {
        let (code, comment) = line.split_once("//").unwrap_or((line, ""));
        let marks = comment.trim() == "@ljos color";
        match field(code) {
            Some(name) if marks || pending => {
                marked.push(name);
                pending = false;
            }
            Some(_) => pending = false,
            None => pending = pending || marks,
        }
    }
    marked
}

fn property_type(inner: &TypeInner) -> PropertyType {
    match *inner {
        TypeInner::Scalar(s) => match s.kind {
            ScalarKind::Float => PropertyType::Real,
            ScalarKind::Sint | ScalarKind::Uint => PropertyType::Int,
            ScalarKind::Bool => PropertyType::Bool,
            _ => PropertyType::Var,
        },
        TypeInner::Vector { size, scalar } if scalar.kind == ScalarKind::Float => match size {
            VectorSize::Bi => PropertyType::Vector2d,
            VectorSize::Tri => PropertyType::Vector3d,
            VectorSize::Quad => PropertyType::Vector4d,
        },
        TypeInner::Matrix {
            columns: VectorSize::Quad,
            rows: VectorSize::Quad,
            ..
        } => PropertyType::Matrix4x4,
        _ => PropertyType::Var,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RIPPLE: &str = "struct Params {
    time: f32,
    center: vec2f,
    tintColor: vec4f,
    glow: vec4f, // @ljos color
    // @ljos color
    edge: vec4f,
    plain: vec4f,
    count: i32,
    width: f32,
}
@group(1) @binding(0) var<uniform> params: Params;
@group(1) @binding(1) var source: texture_2d<f32>;
@group(1) @binding(2) var source_sampler: sampler;

@fragment fn fragment(@location(0) uv: vec2f) -> @location(0) vec4f {
    let c = textureSample(source, source_sampler, uv);
    return (c + params.tintColor * params.time + params.glow + params.edge + params.plain
        + vec4f(params.center, f32(params.count), params.width)) * ljos.opacity;
}
";

    #[test]
    fn a_wgsl_file_s_uniforms_are_typed_properties() {
        let r = reflect(RIPPLE, Language::Wgsl).unwrap();
        let typed: Vec<(&str, &str)> = r
            .uniforms
            .iter()
            .map(|u| (u.name.as_str(), u.ty.name()))
            .collect();
        assert_eq!(
            typed,
            [
                ("time", "real"),
                ("center", "vector2d"),
                ("tintColor", "color"),
                ("glow", "color"),
                ("edge", "color"),
                ("plain", "vector4d"),
                ("count", "int"),
            ]
        );
        assert_eq!(r.textures, ["source"]);
        assert!(!r.vertex);
    }

    #[test]
    fn a_wgsl_file_without_its_fragment_entry_point_is_refused() {
        let e = reflect(
            "@fragment fn main() -> @location(0) vec4f { return vec4f(1.0); }",
            Language::Wgsl,
        )
        .unwrap_err();
        assert!(e.to_string().contains("@fragment fn fragment"), "{e}");
    }

    #[test]
    fn a_wgsl_resource_of_ljos_s_group_is_refused() {
        let e = reflect(
            "@group(0) @binding(1) var<uniform> mine: f32;
            @fragment fn fragment() -> @location(0) vec4f { return vec4f(mine); }",
            Language::Wgsl,
        )
        .unwrap_err();
        assert!(e.to_string().contains("@group(0)"), "{e}");
    }

    #[test]
    fn a_wgsl_vertex_stage_is_found() {
        let r = reflect(
            "@vertex fn vertex(@location(0) p: vec4f) -> @builtin(position) vec4f {
                return ljos.matrix * p;
            }
            @fragment fn fragment() -> @location(0) vec4f { return vec4f(ljos.opacity); }",
            Language::Wgsl,
        )
        .unwrap();
        assert!(r.vertex);
        assert!(r.uniforms.is_empty());
    }

    #[test]
    fn a_glsl_file_s_uniforms_leave_out_qt_s() {
        let r = reflect(
            "#version 440
            layout(location = 0) in vec2 qt_TexCoord0;
            layout(location = 0) out vec4 fragColor;
            layout(std140, binding = 0) uniform buf {
                mat4 qt_Matrix;
                float qt_Opacity;
                vec4 tintColor;
                vec3 iResolution;
                float height;
            };
            layout(binding = 1) uniform sampler2D source;
            void main() {
                fragColor = texture(source, qt_TexCoord0) * tintColor * qt_Opacity
                    * iResolution.x * height;
            }",
            Language::Glsl,
        )
        .unwrap();
        let typed: Vec<(&str, &str)> = r
            .uniforms
            .iter()
            .map(|u| (u.name.as_str(), u.ty.name()))
            .collect();
        assert_eq!(typed, [("tintColor", "color"), ("iResolution", "vector3d")]);
        assert_eq!(r.textures, ["source"]);
    }

    #[test]
    fn a_broken_shader_says_where() {
        let e = reflect(
            "@fragment fn fragment() -> @location(0) vec4f { return nothing; }",
            Language::Wgsl,
        )
        .unwrap_err();
        assert!(e.to_string().contains("nothing"), "{e}");
    }
}
