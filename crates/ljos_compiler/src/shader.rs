//! A shader file is a type (docs/DIALECT.md §4.14, issue #1259): `import
//! "ripple.wgsl" as Ripple` names a `ShaderItem` drawn with the file,
//! whose properties are the file's uniforms, typed as the file declares
//! them, and its textures, which are items. The type is made a QML file
//! keyed under the shader (`ripple.wgsl/Shader`), as a module's
//! Controllers are ([`crate::controller`]), so the front end, the compiler
//! and the runtime read it as any other file; an import's alias names it,
//! whatever the alias is.
//!
//! A shader its reflection cannot read is still a type, with no uniforms:
//! the `ShaderItem` says why in its `state` once it is drawn.

use ljos_ir::CompiledFile;
use ljos_shader::{Language, Reflected, reflect};

/// The name of the file a shader's type is, under the shader's key.
pub(crate) const TYPE: &str = ljos_front::types::SHADER_TYPE;

/// The file of the type the shader at `key` is, and its text: none when
/// `key` is no shader.
pub(crate) fn files(key: &str, source: &str) -> Vec<(String, String)> {
    let Some(language) = Language::of(key) else {
        return Vec::new();
    };
    let reflected = reflect(source, language).unwrap_or_default();
    let shader = key.rsplit('/').next().unwrap_or(key);
    vec![(format!("{key}/{TYPE}"), file(shader, &reflected))]
}

/// The shader file, without its directory, whose type `compiled`, the file
/// at `key`, is. None for a file an author wrote, even one that has such a
/// key: a directory may be named `glow.frag` and hold a `Shader.qml`. The
/// compiler's own is known by its text, which nothing but the shader's name
/// and the properties it declares goes into.
pub(crate) fn of_type<'k>(key: &'k str, compiled: &CompiledFile) -> Option<&'k str> {
    let shader = at(key)?;
    let root = compiled.components.first()?.objects.first()?;
    let declared = root
        .properties
        .iter()
        .map(|p| (p.ty.as_str(), p.name.as_str()));
    crate::reach::compiled_from(compiled, &text(shader, declared)).then_some(shader)
}

/// The shader file, without its directory, whose type a file at `key` is
/// if the compiler wrote it.
pub(crate) fn at(key: &str) -> Option<&str> {
    let (path, ty) = key.rsplit_once('/')?;
    (ty == TYPE && ljos_ir::is_shader_path(path)).then(|| path.rsplit('/').next().unwrap_or(path))
}

fn file(shader: &str, reflected: &Reflected) -> String {
    let uniforms = reflected
        .uniforms
        .iter()
        .map(|uniform| (uniform.ty.name(), uniform.name.as_str()));
    let textures = reflected
        .textures
        .iter()
        .map(|texture| ("Item", texture.as_str()));
    text(shader, uniforms.chain(textures))
}

/// The text of the type of `shader`, whose properties are `declared` as
/// (type, name).
fn text<'d>(shader: &str, declared: impl Iterator<Item = (&'d str, &'d str)>) -> String {
    let mut lines = vec![
        "import Ljos.Core".to_string(),
        "import Ljos.Ui".to_string(),
        String::new(),
        "ShaderItem {".to_string(),
        // The file's own directory is the shader's key, so the shader is
        // one up from it. `url` takes it from this file: a plain string
        // would be read from the file using the type, as a URL written on
        // a component's root is, and look a folder too high.
        format!("    shader: url(\"../{shader}\")"),
    ];
    for (ty, name) in declared {
        lines.push(format!("    property {ty} {name}"));
    }
    lines.push("}".to_string());
    lines.push(String::new());
    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wgsl_file_is_a_shader_item_of_its_uniforms_and_textures() {
        let made = files(
            "effects/ripple.wgsl",
            "struct Params { time: f32, tintColor: vec4f, width: f32 }
             @group(1) @binding(0) var<uniform> params: Params;
             @group(1) @binding(1) var source: texture_2d<f32>;
             @group(1) @binding(2) var sourceSampler: sampler;
             @fragment fn fragment() -> @location(0) vec4f {
                 return textureSample(source, sourceSampler, vec2f(params.time))
                     * params.tintColor * params.width * ljos.opacity;
             }",
        );
        assert_eq!(made.len(), 1);
        let (key, text) = &made[0];
        assert_eq!(key, "effects/ripple.wgsl/Shader");
        assert_eq!(
            text,
            "import Ljos.Core\nimport Ljos.Ui\n\nShaderItem {\n    shader: url(\"../ripple.wgsl\")\n    \
             property real time\n    property color tintColor\n    \
             property Item source\n}\n"
        );
    }

    #[test]
    fn a_shader_that_does_not_compile_is_a_type_of_no_uniforms() {
        let made = files("broken.frag", "this is not GLSL");
        assert_eq!(
            made,
            vec![(
                "broken.frag/Shader".to_string(),
                "import Ljos.Core\nimport Ljos.Ui\n\nShaderItem {\n    shader: url(\"../broken.frag\")\n}\n".to_string()
            )]
        );
    }

    #[test]
    fn other_files_are_no_shaders() {
        assert!(files("calc.js", "export const a = 1").is_empty());
        assert!(files("glow.vert", "void main() {}").is_empty());
    }
}
