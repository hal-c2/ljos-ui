//! What an interface is held to by what it extends (tsc's TS2320 and
//! TS2430), and the type parameters a generic interface or type alias
//! declares.

use ljos_front::TypeOracle;
use ljos_syntax::js::{TSInterfaceDeclaration, TSType, TSTypeParameterDeclaration};

use super::module::listed;
use super::signatures::Bodies;
use super::ty::{Field, Indexed, Kind, Ty};
use super::{Binding, Checker};
use crate::Code;

/// The type parameters a declaration has, and the default of each.
pub(super) type Generics = (Vec<Ty>, Vec<Option<Ty>>);

impl<'c, 't, 'a, 'p, O: TypeOracle> Checker<'c, 't, 'a, 'p, O> {
    /// Binds each type parameter `generics` declares, as `bind_generics`
    /// does, and reads the default written for each: the parameters, and
    /// their defaults, in their order. The caller unbinds them once it has
    /// read what declares them, so that inside it each name is its type
    /// parameter, whatever outside is called the same. A default reads the
    /// parameters before it alone (tsc's TS2744), and one without a default
    /// stands before each that has one (TS2706).
    pub(super) fn declared_generics(
        &mut self,
        generics: Option<&TSTypeParameterDeclaration<'a>>,
    ) -> Generics {
        let params = self.bind_generics(generics);
        let declared: Vec<_> = generics.iter().flat_map(|g| g.params.iter()).collect();
        let mut defaults = Vec::with_capacity(declared.len());
        let mut defaulted = None;
        for (at, param) in declared.iter().enumerate() {
            let name = param.name.name.as_str();
            let Some(default) = &param.default else {
                if let Some(before) = defaulted {
                    self.report(
                        Code::TsAssignType,
                        format!(
                            "`{name}` has no default, and `{before}` before it has one: give `{name}` a default, or declare it first"
                        ),
                        param.name.span,
                    );
                }
                defaults.push(None);
                continue;
            };
            defaulted = Some(name);
            let locals = self.locals.len();
            for later in &declared[at..] {
                self.bind(later.name.name.as_str(), Ty::ERROR, Binding::Later);
            }
            defaults.push(Some(self.annot(default)));
            self.locals.truncate(locals);
        }
        (params, defaults)
    }

    /// Binds each type parameter `generics` names as the one of `params` in
    /// its place, for what declares them to be read; without them, as what
    /// lets anything by.
    pub(super) fn bind_params(
        &mut self,
        generics: Option<&TSTypeParameterDeclaration<'a>>,
        params: Option<&[Ty]>,
    ) {
        let named = generics.iter().flat_map(|g| g.params.iter());
        for (at, param) in named.enumerate() {
            let ty = params.and_then(|params| params.get(at).copied());
            let ty = ty.unwrap_or(Ty::ERROR);
            self.bind(param.name.name.as_str(), ty, Binding::Type);
        }
    }

    /// The type parameters of the interface that `first` and those after it,
    /// `again`, declare as one type, and whether they all declare the same.
    pub(super) fn interface_generics(
        &mut self,
        first: &TSInterfaceDeclaration<'a>,
        again: &[&TSInterfaceDeclaration<'a>],
    ) -> (Generics, bool) {
        let locals = self.locals.len();
        let mut declared = Vec::with_capacity(1 + again.len());
        for interface in std::iter::once(first).chain(again.iter().copied()) {
            declared.push(self.declared_generics(interface.type_parameters.as_deref()));
            self.locals.truncate(locals);
        }
        self.merged_generics(first, again, declared)
    }

    /// The members of that interface: those of each declaration of it, and
    /// of what each extends. Each names its type parameters, `params`,
    /// whether it says what they extend or leaves that to another; `None`
    /// where they do not all declare the same.
    pub(super) fn interface_members(
        &mut self,
        first: &TSInterfaceDeclaration<'a>,
        again: &[&TSInterfaceDeclaration<'a>],
        params: Option<&[Ty]>,
    ) -> Ty {
        let locals = self.locals.len();
        let mut bodies = Bodies::default();
        let mut extends = Vec::new();
        for interface in std::iter::once(first).chain(again.iter().copied()) {
            self.locals.truncate(locals);
            self.bind_params(interface.type_parameters.as_deref(), params);
            self.read_body(&mut bodies, &interface.body.body);
            for heritage in &interface.extends {
                let arguments: &[TSType<'a>] = match &heritage.type_arguments {
                    Some(arguments) => &arguments.params,
                    None => &[],
                };
                extends.push(self.reference(&heritage.type_name, arguments));
            }
        }
        let (own, places) = self.declared_members(bodies);
        let ty = self.extended(own, &places, &extends, first);
        self.locals.truncate(locals);
        ty
    }

    /// The type parameters of an interface declared more than once, and
    /// their defaults, where each declaration gives those of `declared`: a
    /// constraint or a default one of them leaves out is another's. Where
    /// they do not go together, tsc's TS2428 is said at each, and it is false.
    fn merged_generics(
        &mut self,
        first: &TSInterfaceDeclaration<'a>,
        again: &[&TSInterfaceDeclaration<'a>],
        mut declared: Vec<Generics>,
    ) -> (Generics, bool) {
        if again.is_empty() {
            return (declared.pop().unwrap_or_default(), true);
        }
        let interfaces = || std::iter::once(first).chain(again.iter().copied());
        let names = |interface: &TSInterfaceDeclaration<'a>| -> Vec<&'a str> {
            let generics = interface.type_parameters.iter().flat_map(|g| &g.params);
            generics.map(|param| param.name.name.as_str()).collect()
        };
        let longest = interfaces().map(names).max_by_key(Vec::len);
        let longest = longest.unwrap_or_default();
        // Each declaration has type parameters of its own: what it says of
        // them is put as said of one list, which all are then compared by.
        let standing: Vec<Ty> = (0..)
            .zip(&longest)
            .map(|(at, name)| self.arena.param(name, at, Ty::UNKNOWN))
            .collect();
        for (params, defaults) in &mut declared {
            let own = params.clone();
            let one = |param: Ty| {
                let at = own.iter().position(|&own| own == param)?;
                standing.get(at).copied()
            };
            for param in params {
                let constraint = match *self.arena.kind(*param) {
                    Kind::Param { constraint, .. } => constraint,
                    _ => Ty::UNKNOWN,
                };
                *param = self.arena.substitute(constraint, &one);
            }
            for default in defaults.iter_mut().flatten() {
                *default = self.arena.substitute(*default, &one);
            }
        }
        let mut constraints: Vec<Ty> = Vec::with_capacity(longest.len());
        let mut defaults: Vec<Option<Ty>> = Vec::with_capacity(longest.len());
        let mut alike = interfaces().all(|interface| longest.starts_with(&names(interface)));
        for at in 0..longest.len() {
            let given = declared.iter().filter_map(|(said, _)| said.get(at));
            let mut constrained = given.clone().filter(|&&said| said != Ty::UNKNOWN);
            let constraint = constrained.next();
            alike &= constrained.all(|other| Some(other) == constraint);
            let mut written = declared
                .iter()
                .filter_map(|(_, defaults)| defaults.get(at)?.as_ref());
            let default = written.next();
            alike &= written.all(|other| Some(other) == default);
            // One that a declaration leaves out has a default in another.
            alike &= default.is_some() || given.count() == declared.len();
            constraints.push(constraint.copied().unwrap_or(Ty::UNKNOWN));
            defaults.push(default.copied());
        }
        if !alike {
            for interface in interfaces() {
                let message = format!(
                    "All declarations of '{}' must have identical type parameters.",
                    interface.id.name
                );
                self.report(Code::TsAssignType, message, interface.id.span);
            }
        }
        let params = self.made_generics(&longest, &standing, &constraints);
        for default in defaults.iter_mut().flatten() {
            *default = self.arena.substitute(*default, &|param| {
                let at = standing.iter().position(|&s| s == param)?;
                params.get(at).copied()
            });
        }
        ((params, defaults), alike)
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
