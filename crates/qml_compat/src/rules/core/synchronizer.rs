//! A `Synchronizer` names the members it keeps in step as strings:
//! `sourceProperty: "color"` of `sourceObject`, `targetProperty` of
//! `targetObject`. It looks each up on its object by the name that object
//! has, so where Ljós renames the member (`color` is a `Rectangle`'s
//! `fill`) the string is renamed with it, as an animation's is
//! ([`crate::rules::states::animation`]).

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
        _a_root: bool,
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
            // Between the quotes, as written: a name has no escapes.
            let at = text.span.start as usize + 1..text.span.end as usize - 1;
            let name = &file.source()[at.clone()];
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
                Rename::To(new) if new != name => changes.push(Change {
                    range: at.clone(),
                    replacement: new,
                }),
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
