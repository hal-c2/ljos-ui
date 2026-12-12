//! A `Synchronizer` names the members it keeps in step as strings:
//! `sourceProperty: "color"` of `sourceObject`, `targetProperty` of
//! `targetObject`. It looks each up on its object by the name that object
//! has, so where Ljós renames the member (`color` is a `Rectangle`'s
//! `fill`) the string is renamed with it, as an animation's is
//! ([`crate::rules::states::animation`]). The new name is right for the
//! object written alone, so a synchronizer that may be given another (the
//! root of a type, or one whose `id` the file names) keeps the file, as
//! does a name written with escapes.

use ljos_edit::Change;
use ljos_syntax::ast::{LjosBindingValue, LjosMember, LjosObject};
use oxc_ast::ast::Expression;

use crate::rules::{File, Rule};
use crate::{Kept, Rename, Synchronized, Ty, is_renamed_member};

/// The rule of `Qt.labs.synchronizer`'s `Synchronizer`.
pub(crate) struct SynchronizerRule;

pub(crate) const SYNCHRONIZER: SynchronizerRule = SynchronizerRule;

/// Each name binding with the binding of the object it is a member of.
const PAIRS: [(&str, &str); 2] = [
    ("sourceProperty", "sourceObject"),
    ("targetProperty", "targetObject"),
];

impl Rule for SynchronizerRule {
    fn owns(&self) -> &'static [&'static str] {
        &["Synchronizer"]
    }

    fn object(
        &self,
        object: &LjosObject<'_>,
        _on: Ty,
        a_root: bool,
        file: &dyn File,
    ) -> Result<Vec<Change>, Kept> {
        let binding = |name: &str| {
            object.members.iter().find_map(|member| match member {
                LjosMember::Binding(binding) if binding.name.as_simple() == Some(name) => {
                    Some(binding)
                }
                _ => None,
            })
        };
        let mut changes = Vec::new();
        for (property, of) in PAIRS {
            let Some(named) = binding(property) else {
                continue;
            };
            let LjosBindingValue::Expression(Expression::StringLiteral(text)) = &named.value else {
                return Err(Kept {
                    cause: Synchronized::Made {
                        binding: property.to_owned(),
                    }
                    .into(),
                    at: named.name.span.start as usize,
                });
            };
            // Between the quotes, as written. A name written with escapes
            // (`"c\u006flor"`) is another text than the one it is.
            let at = text.span.start as usize + 1..text.span.end as usize - 1;
            let name = &file.source()[at.clone()];
            if name.contains('\\') {
                return Err(Kept {
                    cause: Synchronized::Escaped {
                        binding: property.to_owned(),
                    }
                    .into(),
                    at: at.start,
                });
            }
            if !is_renamed_member(name) {
                continue;
            }
            // Without its object a `Synchronizer` on a property is on its
            // parent's, which the pass does not follow here.
            let ty = binding(of).map_or(Ty::Unknown, |object| match &object.value {
                LjosBindingValue::Expression(Expression::Identifier(id)) => {
                    file.id(&id.name).unwrap_or(Ty::Unknown)
                }
                _ => Ty::Unknown,
            });
            let unknown = || Kept {
                cause: Synchronized::Unknown {
                    name: name.to_owned(),
                }
                .into(),
                at: at.start,
            };
            match file.member_of(name, ty) {
                Rename::To(new) if new != name => {
                    // The new name is right for this object alone.
                    if let Some(id) = reached(object, a_root, file.source()) {
                        return Err(Kept {
                            cause: Synchronized::Reached { id }.into(),
                            at: at.start,
                        });
                    }
                    changes.push(Change {
                        range: at.clone(),
                        replacement: new,
                    });
                }
                Rename::To(_) | Rename::Keep => {}
                Rename::No(cause) => {
                    return Err(Kept {
                        cause,
                        at: at.start,
                    });
                }
                Rename::Unknown => return Err(unknown()),
            }
        }
        Ok(changes)
    }
}

/// How the synchronizer `object` may be given another object than the ones
/// it is written with, where it may: as the root of a type (`Some(None)`),
/// whose maker may set its objects, or through its `id`, named in `source`
/// other than where it is given (`Some(Some(id))`), by a script, a
/// `PropertyChanges` or an alias. The pass does not follow where those
/// lead, so a name renamed for the object it is written with is kept.
fn reached(object: &LjosObject<'_>, a_root: bool, source: &str) -> Option<Option<String>> {
    if a_root {
        return Some(None);
    }
    let id = crate::object_id(object)?;
    let word = |c: char| c.is_alphanumeric() || c == '_' || c == '$';
    let named = source
        .match_indices(id)
        .filter(|(at, _)| {
            !source[..*at].ends_with(word) && !source[at + id.len()..].starts_with(word)
        })
        .count();
    (named > 1).then(|| Some(id.to_owned()))
}

#[cfg(test)]
mod tests {
    use super::*;

    // The names the rule reads are what Ljos.Core's `Synchronizer` has, so
    // a file in Ljós's API says them as a lowered one does.
    #[test]
    fn what_it_reads_are_properties_of_ljos_core_s_synchronizer() {
        let core = qt_types::module(crate::CORE).expect("Ljos.Core is described");
        let ty = core.type_named("Synchronizer").expect("Synchronizer");
        for (property, of) in PAIRS {
            for name in [property, of] {
                assert!(ty.property(name).is_some(), "Synchronizer.{name}");
            }
        }
    }
}
