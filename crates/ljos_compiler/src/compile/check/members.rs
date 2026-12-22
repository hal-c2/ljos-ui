//! The members of an object literal while it is read. A literal may be a
//! table of thousands, and each member, one written again and one a spread
//! gives, asks for the one of its name: it is found by name, not by going
//! through them all.

use std::collections::HashMap;

use ljos_syntax::Span;

use super::ty::{FEW, Field};

/// A member written so far, with what the literal's reader keeps of it.
pub(super) struct Member<N> {
    pub(super) field: Field,
    /// Where a spread that always writes it again says so, and where the
    /// key written last starts: `None` of a member no such spread is said
    /// to overwrite.
    pub(super) written: Option<(Span, u32)>,
    pub(super) nested: Option<N>,
}

/// The members written so far, in the order TypeScript lists them.
pub(super) struct Members<N> {
    /// `None` where a member was, written again further on.
    members: Vec<Option<Member<N>>>,
    /// The places of the members by name, and of those whose key is a
    /// symbol, once there are more than a few.
    names: [HashMap<Box<str>, usize>; 2],
}

impl<N> Default for Members<N> {
    fn default() -> Self {
        Members {
            members: Vec::new(),
            names: Default::default(),
        }
    }
}

impl<N> Members<N> {
    fn find(&self, name: &str, symbol: bool) -> Option<usize> {
        if self.members.len() > FEW {
            return self.names[usize::from(symbol)].get(name).copied();
        }
        self.members.iter().position(|member| {
            member
                .as_ref()
                .is_some_and(|member| member.field.symbol == symbol && *member.field.name == *name)
        })
    }

    pub(super) fn get(&mut self, name: &str, symbol: bool) -> Option<&mut Member<N>> {
        let at = self.find(name, symbol)?;
        self.members[at].as_mut()
    }

    /// Takes out the member that one of its name is about to replace.
    pub(super) fn take(&mut self, name: &str, symbol: bool) -> Option<Member<N>> {
        let at = self.find(name, symbol)?;
        self.names[usize::from(symbol)].remove(name);
        self.members[at].take()
    }

    /// Adds a member no other has the name of.
    pub(super) fn push(&mut self, member: Member<N>) {
        self.members.push(Some(member));
        let new = match self.members.len() {
            count if count <= FEW => return,
            count if count == FEW + 1 => 0,
            count => count - 1,
        };
        for (at, member) in self.members.iter().enumerate().skip(new) {
            if let Some(Member { field, .. }) = member {
                self.names[usize::from(field.symbol)].insert(field.name.clone(), at);
            }
        }
    }

    /// The members, in order.
    pub(super) fn into_members(self) -> impl Iterator<Item = Member<N>> {
        self.members.into_iter().flatten()
    }
}

#[cfg(test)]
mod tests {
    use super::super::ty::Ty;
    use super::*;

    fn member(name: &str, symbol: bool, nested: usize) -> Member<usize> {
        Member {
            field: Field {
                name: name.into(),
                ty: Ty::NUMBER,
                optional: false,
                readonly: false,
                symbol,
                numeric: false,
            },
            written: None,
            nested: Some(nested),
        }
    }

    #[test]
    fn a_member_is_found_by_name_however_many_there_are() {
        for count in [FEW - 1, FEW, FEW + 1, 4 * FEW] {
            let mut members = Members::default();
            for at in 0..count {
                members.push(member(&format!("m{at}"), false, at));
            }
            // A symbol's member is not the one its text spells.
            members.push(member("m1", true, count));
            assert_eq!(members.get("m1", false).and_then(|s| s.nested), Some(1));
            assert_eq!(members.get("m1", true).and_then(|s| s.nested), Some(count));
            // One written again is the last.
            assert_eq!(members.take("m2", false).and_then(|s| s.nested), Some(2));
            assert!(members.get("m2", false).is_none());
            members.push(member("m2", false, count + 1));
            assert_eq!(
                members.get("m2", false).and_then(|s| s.nested),
                Some(count + 1)
            );
            let order: Vec<_> = members.into_members().filter_map(|s| s.nested).collect();
            let expected: Vec<_> = (0..count)
                .filter(|at| *at != 2)
                .chain([count, count + 1])
                .collect();
            assert_eq!(order, expected);
        }
    }
}
