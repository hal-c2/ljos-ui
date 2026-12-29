//! Why a member a file gives leads to no property: a name on the way that
//! is not there, or a property on the way that holds no object.
//!
//! The two are not alike. A name no type has (`contentItem.z` in a `Label`)
//! is the file's mistake whatever the program does: a compiled file is made
//! without the member and says so ([`Engine::not_assignable`]). A property
//! that is there and null (`sub.x` where nothing gave `sub` an object) is
//! known only as the object is made, and Qt refuses the object for it, as
//! it does for a required property left out: whoever asked for the object
//! is told.

use super::dynamic::Dynamic;
use super::{Instance, Target};
use crate::engine::Engine;
use crate::error::EngineError;
use crate::ids::ObjectId;
use crate::meta::PropertyFlags;
use crate::types::TypeTag;
use alloc::borrow::ToOwned;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use ljos_ir::{Members, ObjIdx, ObjRef, Text};

/// A member no property was found for.
pub(super) struct Member<'a> {
    pub(super) inst: &'a Instance,
    /// The object of the file that gives it.
    pub(super) owner: ObjectId,
    /// What the names are looked up on: the owner, or what a type attached
    /// to it.
    pub(super) on: ObjectId,
    /// The type that attached that, as written.
    pub(super) attached: Option<Text>,
    /// The names it is given through, and its own, or its signal's.
    pub(super) names: Vec<Text>,
    pub(super) is_handler: bool,
    /// Where to say its own name is missing (`Main.qml:3:12: `).
    pub(super) at: String,
}

/// Which of the names leads no further.
#[derive(Clone, Copy)]
enum Lost {
    /// What is before it has no such name.
    Missing(usize),
    /// Its property holds no object.
    Null(usize),
}

/// `path` and then `name`, which may be dotted, name by name.
pub(super) fn names(path: &[Text], name: &str) -> Vec<Text> {
    path.iter()
        .cloned()
        .chain(name.split('.').map(Text::from))
        .collect()
}

impl Engine {
    /// Tells why `m` leads to no property. `said` is what was told of the
    /// members beside it: a name they all go through is told of once.
    pub(super) fn lost_member(&self, m: &Member<'_>, said: &mut Vec<String>) {
        let (at, name) = match self.lost(m) {
            Some(Lost::Null(i)) => {
                let at = self.named_at(m, i);
                let name = &m.names[i];
                self.extension::<Dynamic>().nulls.borrow_mut().push((
                    m.owner,
                    format!("{at}Cannot set properties on {name} as it is null"),
                ));
                return;
            }
            Some(Lost::Missing(i)) if i + 1 < m.names.len() => {
                (self.named_at(m, i), m.names[i].as_str().to_owned())
            }
            found => {
                let name = match (found, m.names.split_last()) {
                    (Some(_), Some((own, _))) if !m.is_handler => own.as_str().to_owned(),
                    (Some(_), Some((own, _))) => crate::qtqml::handler_name(own),
                    (None, Some((own, before))) if m.is_handler => {
                        let own = Text::from(crate::qtqml::handler_name(own).as_str());
                        [before, &[own]].concat().join(".")
                    }
                    _ => m.names.join("."),
                };
                (m.at.clone(), name)
            }
        };
        let told = format!("{at}Cannot assign to non-existent property \"{name}\"");
        if !said.contains(&told) {
            said.push(told.clone());
            self.not_assignable(told);
        }
    }

    /// The name of `m` that leads no further. None where all that can be
    /// told is that the whole does not: one of them holds a value.
    fn lost(&self, m: &Member<'_>) -> Option<Lost> {
        let from = Some(m.inst);
        // Written on an object of the file by a type's name, which its own
        // names say nothing of.
        if m.names
            .first()
            .is_none_or(|first| first.starts_with(char::is_uppercase))
        {
            return None;
        }
        let is_group = |obj, p| self.property_flags(obj, p).contains(PropertyFlags::GROUP);
        let mut cur = m.on;
        // A group of `cur`'s own, whose members are written dotted.
        let mut group = String::new();
        for (i, name) in m.names.iter().enumerate() {
            if !group.is_empty() {
                group.push('.');
            }
            group.push_str(name);
            let Some(next) = m.names.get(i + 1) else {
                return Some(Lost::Missing(i));
            };
            let Ok(prop) = self.property_from(from, cur, &group) else {
                return Some(Lost::Missing(i));
            };
            if is_group(cur, prop) {
                continue;
            }
            if let Some((target, held, aliased)) = self.aliased_property(from, cur, &group)
                && is_group(target, held)
            {
                (cur, group) = (target, (*aliased).to_owned());
                continue;
            }
            let held = self.untrack(|| self.read(cur, prop)).as_object();
            if let Some(held) = held.filter(|held| self.is_alive(*held)) {
                cur = held;
                group.clear();
                continue;
            }
            let (obj, prop) = self.redirect(cur, prop);
            let Some(TypeTag::Object(ty)) = self.declared_type(&Target { obj, prop }) else {
                return None;
            };
            // What it would hold may have no such name either, which is so
            // whatever it holds.
            let has_next = ty
                .and_then(|ty| self.lookup_type_any(&ty))
                .is_none_or(|meta| {
                    meta.property_index(next).is_some()
                        || m.is_handler
                            && i + 2 == m.names.len()
                            && meta.signal_index(next).is_some()
                });
            return Some(match has_next {
                true => Lost::Null(i),
                false => Lost::Missing(i + 1),
            });
        }
        None
    }

    /// Where the file first writes the name `i` of `m`, else where its
    /// object is.
    fn named_at(&self, m: &Member<'_>, i: usize) -> String {
        let names = &m.names[..=i];
        let path = match &m.attached {
            Some(ty) => format!("{ty}.{}", names.join(".")),
            None => names.join("."),
        };
        let object = m.inst.objects.iter().position(|o| *o == m.owner);
        object
            .and_then(|object| {
                let at = ObjRef {
                    component: m.inst.comp,
                    object: ObjIdx(object as u32),
                };
                let mut through = m.inst.file.ir.through.iter();
                through.find(|n| n.at == at && n.path == path.as_str())
            })
            .map(|n| format!("{}:{}:{}: ", m.inst.url(), n.line, n.column))
            .or_else(|| self.declared_at(m.owner))
            .unwrap_or_default()
    }

    /// The type that attached what the members `is` tells of are given to,
    /// as `owner`'s object of the file writes it. None for its own.
    pub(super) fn attached_as(
        &self,
        inst: &Instance,
        owner: ObjectId,
        is: impl Fn(&Members) -> bool,
    ) -> Option<Text> {
        let object = inst.objects.iter().position(|o| *o == owner)?;
        let def = &inst.file.ir.component(inst.comp).objects[object];
        let mut attached = def.attached.iter();
        Some(attached.find(|a| is(&a.members))?.written.clone())
    }

    /// Whether all of `given` have the members their file gives them: Qt's
    /// words for the first that goes through a property which holds no object.
    pub(super) fn check_reached(&self, given: &[ObjectId]) -> Result<(), EngineError> {
        let state = self.extension::<Dynamic>();
        let mut nulls = state.nulls.borrow_mut();
        if nulls.is_empty() {
            return Ok(());
        }
        // What was let go before it was done has no one to tell.
        nulls.retain(|(owner, _)| self.is_alive(*owner));
        let first = nulls.iter().position(|(owner, _)| given.contains(owner));
        let refused = first.map(|first| nulls.swap_remove(first).1);
        nulls.retain(|(owner, _)| !given.contains(owner));
        refused.map_or(Ok(()), |why| Err(EngineError::NullMember(why)))
    }
}
