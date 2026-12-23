//! What an interface is held to by what it extends (tsc's TS2320 and
//! TS2430), and the type parameters a generic interface or type alias
//! declares.

use ljos_front::TypeOracle;
use ljos_syntax::js::{TSInterfaceDeclaration, TSTypeParameterDeclaration};

use super::Checker;
use super::module::listed;
use super::ty::{Field, Indexed, Ty};
use crate::Code;

impl<'c, 't, 'a, 'p, O: TypeOracle> Checker<'c, 't, 'a, 'p, O> {
    /// Binds each type parameter `generics` declares, as `bind_generics`
    /// does, and reads the default written for each: the parameters, and
    /// their defaults, in their order. The caller unbinds them once it has
    /// read what declares them, so that inside it each name is its type
    /// parameter, whatever outside is called the same.
    pub(super) fn declared_generics(
        &mut self,
        generics: Option<&TSTypeParameterDeclaration<'a>>,
    ) -> (Vec<Ty>, Vec<Option<Ty>>) {
        let params = self.bind_generics(generics);
        let defaults = generics
            .iter()
            .flat_map(|g| g.params.iter())
            .map(|param| param.default.as_ref().map(|default| self.annot(default)))
            .collect();
        (params, defaults)
    }

    /// tsc's checks of an interface against what it extends: a member two
    /// `bases` (each type with its members) give it, and it does not
    /// declare, is declared alike in both (TS2320); then each member of
    /// its `members` goes where each base's of the same key goes, and what it
    /// reads by a key of each base's index signature fits that (TS2430).
    /// Said at its name. False where two bases differ, as tsc then holds
    /// it to nothing else, its index signatures neither.
    pub(super) fn heritage_fit(
        &mut self,
        members: &Indexed,
        own: &Indexed,
        (types, bases): (&[Ty], &[Indexed]),
        interface: &TSInterfaceDeclaration<'a>,
    ) -> bool {
        let name = interface.id.name.as_str();
        let at = interface.id.span;
        let shown = |checker: &Self, ty: Ty| checker.arena.display(ty, &|o| checker.obj_name(o));
        // DECISION: tsc says TS2320 once per member, all at the
        // interface's name; a check says one thing per place, so one
        // finding names each two bases that differ, with every member they
        // declare differently: a second would be dropped.
        let mut differ: Vec<((Ty, Ty), Vec<&Field>)> = Vec::new();
        for field in members.fields.iter() {
            if own.fields.iter().any(|f| f.same_key(field)) {
                continue;
            }
            let mut given = types.iter().zip(bases).filter_map(|(ty, base)| {
                let found = base.fields.iter().find(|f| f.same_key(field))?;
                Some((*ty, found))
            });
            let Some((first, declared)) = given.next() else {
                continue;
            };
            let differs: Vec<Ty> = given
                .filter(|(_, other)| !self.identical(declared, other))
                .map(|(ty, _)| ty)
                .collect();
            for other in differs {
                match differ.iter_mut().find(|(pair, _)| *pair == (first, other)) {
                    // A base written twice differs once.
                    Some((_, keys)) if keys.iter().any(|key| key.same_key(field)) => {}
                    Some((_, keys)) => keys.push(field),
                    None => differ.push(((first, other), vec![field])),
                }
            }
        }
        if !differ.is_empty() {
            let pairs: Vec<String> = differ
                .iter()
                .map(|((first, other), keys)| {
                    let (first, other) = (shown(self, *first), shown(self, *other));
                    let keys: Vec<String> = keys.iter().map(|f| format!("`{}`", f.name)).collect();
                    let keys = listed(&keys);
                    format!("`{first}` and `{other}`, which declare {keys} differently")
                })
                .collect();
            let pairs = pairs.join(", and ");
            let mut keys = differ.iter().flat_map(|(_, keys)| keys);
            let one = keys
                .next()
                .is_some_and(|first| keys.all(|key| key.same_key(first)));
            let it = if one { "it" } else { "them" };
            self.report(
                Code::TsAssignType,
                format!("`{name}` extends {pairs}: declare {it} in `{name}`"),
                at,
            );
            return false;
        }
        // DECISION: tsc says TS2430 once per base, all at the
        // interface's name, each naming the first of that base's members
        // the interface breaks, or, where it breaks none, the first of its
        // index signatures; a check says one thing per place, so the first
        // base's is said. A member's type is told before its being
        // optional, as tsc tells them.
        let misfit = types.iter().zip(bases).find_map(|(&base, inherited)| {
            self.base_member_misfit(members, base, inherited, name)
                .or_else(|| self.base_index_misfit(members, base, inherited, name))
        });
        if let Some(message) = misfit {
            self.report(Code::TsAssignType, message, at);
        }
        true
    }

    /// The first member of `base`, whose members are `inherited`, that the
    /// interface `name` with the members `members` does not fit, in a
    /// message's words.
    fn base_member_misfit(
        &self,
        members: &Indexed,
        base: Ty,
        inherited: &Indexed,
        name: &str,
    ) -> Option<String> {
        inherited.fields.iter().find_map(|field| {
            let mine = members.fields.iter().find(|f| f.same_key(field))?;
            let key = &field.name;
            let message = if !self.takes(field.ty, mine.ty) {
                let want_word = self.word(field.ty);
                let (want, got) = self.told_apart(field.ty, want_word, mine.ty);
                format!("is {want}; this makes it {got}")
            } else if mine.optional && !field.optional {
                "is required; this makes it optional".to_string()
            } else {
                return None;
            };
            let base = self.arena.display(base, &|o| self.obj_name(o));
            Some(format!(
                "`{name}` extends `{base}`, where `{key}` {message}"
            ))
        })
    }

    /// Whether two bases declare a member alike, as tsc's TS2320 holds them
    /// to: of one type, both optional or neither, both readonly or neither.
    fn identical(&self, one: &Field, other: &Field) -> bool {
        self.arena.same(one.ty, other.ty)
            && one.optional == other.optional
            && one.readonly == other.readonly
    }
}
