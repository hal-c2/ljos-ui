//! Types that name themselves, on their own or through each other
//! (`interface Item { items: Item[] }`): the declarations of a circle are
//! read at once.
//!
//! Each name is bound first to a type with nothing in it (`ty/circle.rs`),
//! so that what names it has it, whichever is read first. Most declarations
//! only name the others, and are read once. One that looks into another
//! (`extends`, `keyof`) before that is read found nothing there, so then
//! all are read again, now with what they were read as in them. What a
//! declaration does wrong is said by the last reading alone.

use ljos_front::TypeOracle;
use ljos_syntax::Span;
use ljos_syntax::js::{Declaration, TSTypeParameterDeclaration};

use super::interface::Generics;
use super::module::Ahead;
use super::ty::{Kind, Ty};
use super::{Binding, Checker};

impl<'d, 'a> Ahead<'d, 'a> {
    /// The name of the type it declares, and where that is.
    fn type_name(&self) -> Option<(&'a str, Span)> {
        let id = match self.declaration {
            Declaration::TSInterfaceDeclaration(first) => &first.id,
            Declaration::TSTypeAliasDeclaration(alias) => &alias.id,
            _ => return None,
        };
        Some((id.name.as_str(), id.span))
    }

    /// The type parameters it declares: of an interface declared more than
    /// once, those of the declaration with the most.
    fn type_parameters(&self) -> Option<&'d TSTypeParameterDeclaration<'a>> {
        match self.declaration {
            Declaration::TSTypeAliasDeclaration(alias) => alias.type_parameters.as_deref(),
            _ => self
                .interfaces()
                .filter_map(|interface| interface.type_parameters.as_deref())
                .max_by_key(|generics| generics.params.len()),
        }
    }
}

impl<'c, 't, 'a, 'p, O: TypeOracle> Checker<'c, 't, 'a, 'p, O> {
    /// The type parameters of the type `ahead` declares, and whether all
    /// its declarations declare the same.
    pub(super) fn type_generics(&mut self, ahead: &Ahead<'_, 'a>) -> (Generics, bool) {
        match ahead.declaration {
            Declaration::TSInterfaceDeclaration(first) => {
                self.interface_generics(first, &ahead.again)
            }
            Declaration::TSTypeAliasDeclaration(alias) => {
                let locals = self.locals.len();
                let generics = self.declared_generics(alias.type_parameters.as_deref());
                self.locals.truncate(locals);
                (generics, true)
            }
            _ => (Generics::default(), true),
        }
    }

    /// What the type `ahead` declares is, its type parameters `params`:
    /// what a type alias names, or an interface's members.
    pub(super) fn type_body(&mut self, ahead: &Ahead<'_, 'a>, params: Option<&[Ty]>) -> Ty {
        match ahead.declaration {
            Declaration::TSInterfaceDeclaration(first) => {
                self.interface_members(first, &ahead.again, params)
            }
            Declaration::TSTypeAliasDeclaration(alias) => {
                let locals = self.locals.len();
                self.bind_params(alias.type_parameters.as_deref(), params);
                let ty = self.annot(&alias.type_annotation);
                self.locals.truncate(locals);
                ty
            }
            _ => Ty::ERROR,
        }
    }

    /// Binds the types of `circle`, which name each other, or the one that
    /// names itself.
    pub(super) fn bind_circle(&mut self, circle: &[&Ahead<'_, 'a>]) {
        // DECISION: inside a function with type parameters of its own, what
        // names one of the circle before that is bound is let by, as each
        // of them would have to take those type parameters too.
        let within_generic = self.locals.iter().any(|local| {
            local.binding == Binding::Type
                && matches!(self.arena.kind(local.ty), Kind::Param { .. })
        });
        if within_generic {
            for (name, _) in circle.iter().filter_map(|ahead| ahead.type_name()) {
                self.bind(name, Ty::ERROR, Binding::Type);
            }
            for ahead in circle {
                self.bind_alone(ahead);
            }
            return;
        }
        let hushed = self.hushed;
        self.quiet += 1;
        let reading = self.arena.begin_reading();
        let types: Vec<Ty> = circle.iter().map(|ahead| self.bind_unread(ahead)).collect();
        self.read_circle(circle, &types);
        let (peeked, endless) = self.arena.end_reading(reading);
        self.quiet -= 1;
        self.taken.borrow_mut().clear();
        let silent = self.hushed == hushed;
        self.hushed = hushed;
        if !endless.is_empty() {
            return self.bind_endless(circle, &types, &endless);
        }
        if peeked {
            self.quiet += 1;
            let again = self.arena.read_again(&types, reading);
            self.read_circle(circle, &types);
            self.arena.end_reading(again);
            self.quiet -= 1;
            self.taken.borrow_mut().clear();
            self.hushed = hushed;
        }
        if peeked || !silent {
            let again = self.arena.read_again(&types, reading);
            self.read_circle(circle, &types);
            self.arena.end_reading(again);
            self.taken.borrow_mut().clear();
        }
    }

    /// Binds the name of the type `ahead` declares to a type not read yet,
    /// which takes the type arguments it is declared to.
    fn bind_unread(&mut self, ahead: &Ahead<'_, 'a>) -> Ty {
        let Some((name, _)) = ahead.type_name() else {
            return Ty::ERROR;
        };
        let interface = matches!(ahead.declaration, Declaration::TSInterfaceDeclaration(_));
        let generics = ahead.type_parameters();
        let ty = self.arena.circular(name, interface, generics.is_some());
        if let Some(generics) = generics {
            let mut params = Vec::with_capacity(generics.params.len());
            let mut defaults = Vec::with_capacity(generics.params.len());
            for (at, param) in (0..).zip(&generics.params) {
                let name = param.name.name.as_str();
                params.push(self.arena.param(name, at, Ty::UNKNOWN));
                defaults.push(param.default.as_ref().map(|_| Ty::ERROR));
            }
            self.arena.circular_generics(ty, params, defaults);
        }
        self.bind(name, ty, Binding::Type);
        ty
    }

    /// Reads each of `circle`, whose names are bound to `types`: the type
    /// parameters of them all, which a type argument is put for, and then
    /// what each is.
    fn read_circle(&mut self, circle: &[&Ahead<'_, 'a>], types: &[Ty]) {
        let mut generics = Vec::with_capacity(circle.len());
        for (ahead, &ty) in circle.iter().zip(types) {
            let ((params, defaults), alike) = self.type_generics(ahead);
            if !params.is_empty() {
                self.arena.circular_generics(ty, params.clone(), defaults);
            }
            generics.push(alike.then_some(params));
        }
        for ((ahead, &ty), params) in circle.iter().zip(types).zip(generics) {
            let read = self.type_body(ahead, params.as_deref());
            self.arena.circular_read(ty, read);
        }
    }

    /// Says that each of `endless` is itself with nothing between (tsc's
    /// TS2456), lets what names it by, and binds the rest of `circle`, which
    /// were bound to `types`.
    fn bind_endless(&mut self, circle: &[&Ahead<'_, 'a>], types: &[Ty], endless: &[Ty]) {
        let mut rest = Vec::with_capacity(circle.len());
        for (ahead, ty) in circle.iter().zip(types) {
            if !endless.contains(ty) {
                rest.push(*ahead);
            } else if let Some((name, span)) = ahead.type_name() {
                self.untyped(
                    name,
                    "it is declared as itself: name it only inside an object, an array or a function",
                    span,
                );
                self.bind(name, Ty::ERROR, Binding::Type);
            }
        }
        if !rest.is_empty() {
            self.bind_circle(&rest);
        }
    }
}
