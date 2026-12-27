//! Qt's `ShaderEffect` and `ShaderEffectSource`, which are `ShaderItem` and
//! `Capture` in Ljós's API (docs/DIALECT.md §4.14, #1259).
//!
//! A `ShaderEffect` is a `ShaderItem` whose `shader` is the file its
//! `fragmentShader` names: `"wobble.frag.qsb"` is `"wobble.frag"`, the
//! source `qsb` was given, which a build without the shader compiler finds
//! as `wobble.frag.ljsh` beside it. Its declared properties stay as they
//! are; a `ShaderItem` feeds its shader the uniforms it declares, as a
//! shader file's own type does. A `vertexShader` goes where it is the
//! `.vert` of the fragment shader's name, which a `ShaderItem` reads by
//! itself.
//!
//! A `ShaderEffectSource` is a `Capture`; its members are renamed by the
//! area's table.
//!
//! DECISION: what is written as one of Qt's enum values (`cullMode`,
//! `wrapMode`), a `mesh`, and what a `ShaderItem` says through its `state`
//! union (`status`, `log`) keep the file: the pass changes no text inside a
//! value it lowers, so the values that become strings are left for a rule
//! that writes them whole.

use ljos_edit::Change;
use ljos_syntax::ast::{LjosBinding, LjosBindingValue, LjosMember, LjosObject};
use oxc_ast::ast::Expression;

use crate::rules::{File, Rule};
use crate::{Kept, Shader, Ty, member_extent, names_member, object_id};

/// `ShaderEffect`'s members `ShaderItem` has nothing of by that name, and
/// the signals and handlers of their changes.
const EFFECT_GONE: &[&str] = &[
    "mesh",
    "status",
    "log",
    "supportsAtlasTextures",
    "cullMode",
    "meshChanged",
    "statusChanged",
    "logChanged",
    "supportsAtlasTexturesChanged",
    "cullModeChanged",
    "onMeshChanged",
    "onStatusChanged",
    "onLogChanged",
    "onSupportsAtlasTexturesChanged",
    "onCullModeChanged",
    "vertexShaderChanged",
    "onVertexShaderChanged",
];

/// `ShaderEffectSource`'s members `Capture` has nothing of by that name,
/// and the signals and handlers of their changes. `scheduleUpdate()` is
/// `capture()`, a method the table of renames cannot say.
const SOURCE_GONE: &[&str] = &[
    "wrapMode",
    "recursive",
    "format",
    "samples",
    "textureMirroring",
    "scheduleUpdate",
    "wrapModeChanged",
    "recursiveChanged",
    "formatChanged",
    "samplesChanged",
    "textureMirroringChanged",
    "onWrapModeChanged",
    "onRecursiveChanged",
    "onFormatChanged",
    "onSamplesChanged",
    "onTextureMirroringChanged",
];

/// The rule of Qt's `ShaderEffect`.
pub(crate) struct EffectRule;

pub(crate) const EFFECT: EffectRule = EffectRule;

/// The rule of Qt's `ShaderEffectSource`.
pub(crate) struct SourceRule;

pub(crate) const SOURCE: SourceRule = SourceRule;

impl Rule for EffectRule {
    fn owns(&self) -> &'static [&'static str] {
        &["ShaderEffect"]
    }

    fn unqualified(&self) -> &'static [&'static str] {
        EFFECT_GONE
    }

    fn object(
        &self,
        object: &LjosObject<'_>,
        _on: Ty,
        _a_root: bool,
        file: &dyn File,
    ) -> Result<Vec<Change>, Kept> {
        let at = object.type_name.span.start as usize;
        gone(object, file, "ShaderEffect", EFFECT_GONE, at)?;
        let mut changes = Vec::new();
        // A `fragmentShader` made as it runs stays as it is: a `ShaderItem`
        // finds a shader as Qt's `ShaderEffect` does, `.qsb` and all.
        let stem = match own(object, "fragmentShader").and_then(literal) {
            Some((span, path)) => {
                let source = path.strip_suffix(".qsb").unwrap_or(path);
                if source.len() != path.len() {
                    let quote = &file.source()[span.start..span.start + 1];
                    changes.push(Change {
                        range: span,
                        replacement: format!("{quote}{source}{quote}"),
                    });
                }
                source.strip_suffix(".frag").map(str::to_owned)
            }
            None => None,
        };
        if let Some(vertex) = own(object, "vertexShader") {
            let named = literal(vertex).map(|(_, path)| path.to_owned());
            let beside = match (&stem, &named) {
                (Some(stem), Some(path)) => {
                    let path = path.strip_suffix(".qsb").unwrap_or(path);
                    path.strip_suffix(".vert") == Some(stem.as_str())
                }
                _ => false,
            };
            if !beside {
                return Err(Kept {
                    cause: Shader::Vertex { file: named }.into(),
                    at: vertex.name.span.start as usize,
                });
            }
            changes.push(Change {
                range: member_extent(
                    file.source(),
                    vertex.span.start as usize,
                    vertex.span.end as usize,
                ),
                replacement: String::new(),
            });
        }
        Ok(changes)
    }
}

impl Rule for SourceRule {
    fn owns(&self) -> &'static [&'static str] {
        &["ShaderEffectSource"]
    }

    fn unqualified(&self) -> &'static [&'static str] {
        SOURCE_GONE
    }

    fn object(
        &self,
        object: &LjosObject<'_>,
        _on: Ty,
        _a_root: bool,
        file: &dyn File,
    ) -> Result<Vec<Change>, Kept> {
        let at = object.type_name.span.start as usize;
        gone(object, file, "ShaderEffectSource", SOURCE_GONE, at)?;
        Ok(Vec::new())
    }
}

/// Keeps the file where `object`, of Qt's type `ty`, binds or handles one
/// of `names`, or a script reads one through its id or unqualified, or
/// names the type itself (`ShaderEffect.Compiled`).
fn gone(
    object: &LjosObject<'_>,
    file: &dyn File,
    ty: &'static str,
    names: &'static [&'static str],
    at: usize,
) -> Result<(), Kept> {
    let no = |name: &str, at: usize| Kept {
        cause: Shader::Member {
            ty,
            name: name.to_owned(),
        }
        .into(),
        at,
    };
    for member in &object.members {
        let (name, at) = match member {
            LjosMember::Binding(binding) => {
                let Some(name) = binding.name.as_simple() else {
                    continue;
                };
                (name, binding.name.span.start as usize)
            }
            LjosMember::Function(function) => {
                let Some(id) = &function.id else { continue };
                (id.name.as_str(), id.span.start as usize)
            }
            _ => continue,
        };
        if names.contains(&name) {
            return Err(no(name, at));
        }
    }
    if let Some(id) = object_id(object)
        && let Some(name) = names
            .iter()
            .find(|name| names_member(file.source(), id, name))
    {
        return Err(no(name, at));
    }
    if file.names_unqualified(object, names) {
        let name = names
            .iter()
            .find(|name| file.is_read(name))
            .unwrap_or(&names[0]);
        return Err(no(name, at));
    }
    if file.is_read(ty) {
        return Err(Kept {
            cause: Shader::Named { ty }.into(),
            at,
        });
    }
    Ok(())
}

/// The binding of `object`'s own member `name`.
fn own<'o, 'a>(object: &'o LjosObject<'a>, name: &str) -> Option<&'o LjosBinding<'a>> {
    object.members.iter().find_map(|member| match member {
        LjosMember::Binding(binding) if binding.name.as_simple() == Some(name) => Some(binding),
        _ => None,
    })
}

/// Where a binding's string, written out, is, and what it says.
fn literal<'b>(binding: &'b LjosBinding<'_>) -> Option<(std::ops::Range<usize>, &'b str)> {
    let LjosBindingValue::Expression(Expression::StringLiteral(url)) = &binding.value else {
        return None;
    };
    Some((
        url.span.start as usize..url.span.end as usize,
        url.value.as_str()?,
    ))
}
