//! Types that refer to themselves (`interface Item { items: Item[] }`,
//! `type Tree<T> = { value: T; kids: Tree<T>[] }`), on their own or
//! through each other.
//!
//! The checker reads a type from what it names, so that one which names
//! itself is asked for before it is read. It is made first, as a type with
//! nothing in it yet (open), which its name is bound to; and what it is
//! read as is put in it once all of its circle is read (`close`). Only a
//! union and an intersection look into what they are made of, so one with
//! an open type in it is open too, and is made when they are closed. A
//! generic one given type arguments is a type of its own for each list of
//! them, made in the same way, which its members come back to.

use std::cell::Cell;
use std::collections::{HashMap, HashSet};

use super::{Arena, Kind, Ty};

/// How many times over a generic type may be given type arguments made of
/// its own (`interface Nest<T> { next?: Nest<T[]> }`), one in another.
/// TypeScript makes each when it is asked for, and holds two of them
/// against each other three deep.
// DECISION: what is deeper is let by.
const MOST_NESTED: usize = 3;

/// How many may be made for one, before the rest is let by.
const MOST_GIVEN: usize = 10_000;

/// What an open type is once it is closed.
#[derive(Clone)]
enum Later {
    /// Not read yet.
    Unread,
    /// What was read of it.
    Read(Ty),
    /// The generic type given these type arguments.
    Given(Ty, Box<[Ty]>),
    Union(Box<[Ty]>),
    Meet(Box<[Ty]>),
    /// An intersection of object types whose members are being met.
    Meeting,
}

/// The types that refer to themselves.
#[derive(Default)]
pub(super) struct Circles {
    /// Each type declared so, and each made of a generic one.
    named: HashSet<Ty>,
    /// Those of `named` that a type alias names, not an interface.
    aliases: HashSet<Ty>,
    /// What each declared one was read as last, and its type parameters
    /// then.
    read: HashMap<Ty, (Ty, Box<[Ty]>)>,
    /// Each generic one given type arguments, by them.
    given: HashMap<(Ty, Box<[Ty]>), Ty>,
    /// The one each was made in the making of.
    within: HashMap<Ty, Ty>,
    /// Those being made, each for the one before it.
    making: Vec<Ty>,
    /// How many `given` were made since the outermost was asked for.
    count: usize,
    open: HashMap<Ty, Later>,
    /// The open ones with nothing in them yet, not even what is known of
    /// them so far.
    bare: HashSet<Ty>,
    /// The open ones, in the order they were made.
    order: Vec<Ty>,
    /// The open unions and intersections, by what they are made of.
    waiting: HashMap<(bool, Box<[Ty]>), Ty>,
    /// The arrays of an open type, whose members are made once it is
    /// closed.
    arrays: Vec<Ty>,
    /// The ones being closed, each for the one before it.
    closing: Vec<Ty>,
    /// Those declared that are themselves with nothing between
    /// (`type A = A | string`).
    endless: Vec<Ty>,
    /// Whether something looked into a bare one.
    peeked: Cell<bool>,
    /// While it is not 0, whoever counted closes what is open.
    busy: usize,
}

/// Where the reading of a circle began.
#[derive(Clone, Copy)]
pub(crate) struct Reading {
    order: usize,
    arrays: usize,
    types: usize,
    peeked: bool,
}

impl Arena {
    /// Notes that something looks into `ty`, where it is not known yet.
    pub(super) fn peek(&self, ty: Ty) {
        if self.circles.bare.contains(&ty) {
            self.circles.peeked.set(true);
        }
    }

    pub(super) fn has_bare(&self) -> bool {
        !self.circles.bare.is_empty()
    }

    /// Whether `ty` is a type alias that refers to itself: written by its
    /// name, as TypeScript writes it.
    pub(super) fn is_circular_alias(&self, ty: Ty) -> bool {
        self.circles.aliases.contains(&ty)
    }

    pub(super) fn is_open(&self, ty: Ty) -> bool {
        self.circles.open.contains_key(&ty)
    }

    /// Whether the members of `array` wait until its element is closed.
    pub(super) fn array_waits(&mut self, array: Ty) -> bool {
        if self.circles.open.is_empty() || !self.is_array_of_open(array) {
            return false;
        }
        if !self.circles.arrays.contains(&array) {
            self.circles.arrays.push(array);
        }
        true
    }

    fn is_array_of_open(&self, array: Ty) -> bool {
        match &self.kinds[array.0 as usize] {
            Kind::Array { elem, .. } => self.is_open(*elem) || self.is_array_of_open(*elem),
            _ => false,
        }
    }

    /// A type with nothing in it yet.
    fn bare(&mut self, generic: bool, later: Later) -> Ty {
        let ty = Ty(self.kinds.len() as u32);
        self.kinds.push(Kind::Error);
        self.alone.push(ty);
        self.generic.push(generic);
        self.circles.open.insert(ty, later);
        self.circles.bare.insert(ty);
        self.circles.order.push(ty);
        ty
    }

    /// Makes `ty`, whose place is its own, what `of` is.
    fn put_in(&mut self, ty: Ty, of: Ty) {
        self.circles.bare.remove(&ty);
        let kind = self.kind(of).clone();
        self.by_name.remove(&ty);
        self.keep_order(of, ty);
        if matches!(kind, Kind::Array { .. }) && !self.is_generic(ty) {
            if !self.arrays.contains(&ty) {
                self.arrays.push(ty);
            }
            if !self.circles.arrays.contains(&ty) {
                self.circles.arrays.push(ty);
            }
        }
        self.kinds[ty.0 as usize] = kind;
        match self.meets.get(&of).cloned() {
            Some(met) => _ = self.meets.insert(ty, met),
            None => _ = self.meets.remove(&ty),
        }
        match self.joint.get(&of).copied() {
            Some(joint) => _ = self.joint.insert(ty, joint),
            None => _ = self.joint.remove(&ty),
        }
        match self.bases.get(&of).copied() {
            Some(base) => _ = self.bases.insert(ty, base),
            None => _ = self.bases.remove(&ty),
        }
        if self.valueless.contains(&of) {
            self.valueless.insert(ty);
        } else {
            self.valueless.remove(&ty);
        }
    }

    /// Begins to read types that refer to each other, each made with
    /// `circular`. What is made until `end_reading` may be of them.
    pub(crate) fn begin_reading(&mut self) -> Reading {
        self.circles.busy += 1;
        Reading {
            order: self.circles.order.len(),
            arrays: self.arrays.len(),
            types: self.kinds.len(),
            peeked: self.circles.peeked.replace(false),
        }
    }

    /// The type that the interface or type alias `name` declares, before
    /// it is read. It takes type arguments where it is `generic`.
    pub(crate) fn circular(&mut self, name: &str, interface: bool, generic: bool) -> Ty {
        let ty = self.bare(generic, Later::Unread);
        self.interfaces.insert(ty, name.into());
        self.circles.named.insert(ty);
        if !interface {
            self.circles.aliases.insert(ty);
        }
        ty
    }

    /// Gives `ty`, made with `circular`, its type parameters `params` and
    /// the `defaults` written for them.
    pub(crate) fn circular_generics(&mut self, ty: Ty, params: Vec<Ty>, defaults: Vec<Option<Ty>>) {
        let arguments = params.clone().into_boxed_slice();
        self.instances.insert(ty, (ty, arguments));
        self.declare_generic(ty, params, defaults);
    }

    /// Says that `ty`, made with `circular`, was read as `read`. Until the
    /// reading ends, what looks into it sees that.
    pub(crate) fn circular_read(&mut self, ty: Ty, read: Ty) {
        let params = self.generic_declared.get(&ty);
        let params = params.map_or_else(Box::default, |generic| generic.params.clone());
        self.circles.read.insert(ty, (read, params));
        self.circles.open.insert(ty, Later::Read(read));
        if !self.circles.bare.contains(&read) {
            self.put_in(ty, read);
        }
    }

    /// Opens `types`, whose `reading` has ended, to be read once more: what
    /// they were read as is in them still for what looks into them, and
    /// nothing else made in that reading is kept for this one.
    pub(crate) fn read_again(&mut self, types: &[Ty], reading: Reading) -> Reading {
        let next = Reading {
            types: reading.types,
            arrays: reading.arrays,
            ..self.begin_reading()
        };
        let before = |ty: &Ty| (ty.0 as usize) < reading.types;
        self.circles.given.retain(|_, ty| before(ty));
        self.met.retain(|_, ty| before(ty));
        self.keyof.retain(|_, ty| before(ty));
        for at in reading.arrays..self.arrays.len() {
            let array = self.arrays[at];
            self.array_members.remove(&array);
            self.circles.arrays.push(array);
        }
        for &ty in types {
            self.circles.open.insert(ty, Later::Unread);
            self.circles.order.push(ty);
        }
        next
    }

    /// Ends what `begin_reading` began: whether something looked into a
    /// type before it was known, and so is to be read again, and those of
    /// the types that are themselves with nothing between.
    pub(crate) fn end_reading(&mut self, reading: Reading) -> (bool, Vec<Ty>) {
        let peeked = self.circles.peeked.get();
        self.close(reading.order);
        self.circles.peeked.set(reading.peeked);
        self.circles.busy -= 1;
        self.circles.count = 0;
        (peeked, std::mem::take(&mut self.circles.endless))
    }

    /// Reads on as if no circle were being read, as a module does that one
    /// of them imports: gives what `take_up` takes back.
    pub(crate) fn set_aside(&mut self) -> usize {
        std::mem::take(&mut self.circles.busy)
    }

    pub(crate) fn take_up(&mut self, aside: usize) {
        self.circles.busy = aside;
    }

    /// The type `make` makes, with all that was open for it closed, unless
    /// one it is made for closes them.
    fn at_once(&mut self, make: impl FnOnce(&mut Self) -> Ty) -> Ty {
        let from = self.circles.order.len();
        self.circles.busy += 1;
        let ty = make(self);
        if self.circles.busy == 1 {
            self.close(from);
            self.circles.count = 0;
        }
        self.circles.busy -= 1;
        ty
    }

    /// The generic type `declared`, one that refers to itself, given
    /// `arguments`; `None` where it is not such a one.
    pub(super) fn circular_given(&mut self, declared: Ty, arguments: &[Ty]) -> Option<Ty> {
        if !self.circles.named.contains(&declared) {
            return None;
        }
        let own = self.generic_declared.get(&declared);
        if own.is_some_and(|generic| *generic.params == *arguments) {
            return Some(declared);
        }
        let key = (declared, Box::<[Ty]>::from(arguments));
        if let Some(found) = self.circles.given.get(&key) {
            return Some(*found);
        }
        let by = self.circles.making.last().copied();
        let mut nested = 0;
        let mut within = by;
        while let Some(ty) = within {
            nested += usize::from(
                self.instances
                    .get(&ty)
                    .is_some_and(|(of, _)| *of == declared),
            );
            within = self.circles.within.get(&ty).copied();
        }
        if nested >= MOST_NESTED || self.circles.count >= MOST_GIVEN {
            return Some(Ty::ERROR);
        }
        self.circles.count += 1;
        Some(self.at_once(|arena| {
            let generic = arguments.iter().any(|ty| arena.is_generic(*ty));
            let ty = arena.bare(generic, Later::Given(declared, key.1.clone()));
            arena.circles.named.insert(ty);
            if arena.is_circular_alias(declared) {
                arena.circles.aliases.insert(ty);
            }
            if let Some(name) = arena.interfaces.get(&declared).cloned() {
                arena.interfaces.insert(ty, name);
            }
            if let Some(by) = by {
                arena.circles.within.insert(ty, by);
            }
            arena.instances.insert(ty, key.clone());
            arena.circles.given.insert(key, ty);
            // While a circle is read, what is known of it so far is what is
            // looked into; after that it is closed at once.
            if arena.circles.busy > 1
                && arena.circles.closing.is_empty()
                && let Some(made) = arena.given_of(ty, declared, arguments)
                && !arena.circles.bare.contains(&made)
            {
                arena.put_in(ty, made);
            }
            ty
        }))
    }

    /// What `declared` was read as, given `arguments`, for `ty`, which it is.
    fn given_of(&mut self, ty: Ty, declared: Ty, arguments: &[Ty]) -> Option<Ty> {
        let (read, params) = self.circles.read.get(&declared).cloned()?;
        self.circles.making.push(ty);
        let given = self.substitute(read, &|param| {
            let at = params.iter().position(|p| *p == param)?;
            arguments.get(at).copied()
        });
        self.circles.making.pop();
        Some(given)
    }

    /// The union of `parts`, or with `meet` their intersection, where one
    /// of them is open: open with them. `None` where none is.
    pub(super) fn waits(&mut self, meet: bool, parts: &[Ty]) -> Option<Ty> {
        if self.circles.open.is_empty() || !parts.iter().any(|ty| self.is_open(*ty)) {
            return None;
        }
        if parts.contains(&Ty::ERROR) {
            return Some(Ty::ERROR);
        }
        // What is nothing to either is left out, and so is one said twice.
        let nothing = if meet { Ty::UNKNOWN } else { Ty::NEVER };
        let mut each: Vec<Ty> = Vec::with_capacity(parts.len());
        for ty in parts {
            if *ty != nothing && !each.contains(ty) {
                each.push(*ty);
            }
        }
        let parts = &each[..];
        if let [one] = parts {
            return Some(*one);
        }
        let key = (meet, Box::<[Ty]>::from(parts));
        if let Some(found) = self.circles.waiting.get(&key) {
            return Some(*found);
        }
        let generic = parts.iter().any(|ty| self.is_generic(*ty));
        let later = if meet { Later::Meet } else { Later::Union };
        let ty = self.bare(generic, later(key.1.clone()));
        // Before it is made of them, so that a type of itself stops here.
        self.circles.waiting.insert(key, ty);
        if !parts.iter().any(|ty| self.circles.bare.contains(ty)) {
            let made = if meet {
                self.meet_known(parts.to_vec())
            } else {
                self.union_known(parts.to_vec())
            };
            if !self.circles.bare.contains(&made) {
                self.put_in(ty, made);
            }
        }
        Some(ty)
    }

    /// The intersection of the object types `parts`, which `join` puts
    /// their members in: a member of one of them may come back to it.
    pub(super) fn meeting(&mut self, parts: &[Ty], join: impl FnOnce(&mut Self, Ty)) -> Ty {
        let generic = parts.iter().any(|ty| self.is_generic(*ty));
        self.at_once(|arena| {
            let ty = arena.bare(generic, Later::Meeting);
            // One of an open type is another once that is closed.
            if !parts.iter().any(|part| arena.is_open(*part)) {
                arena.met.insert(parts.into(), ty);
            }
            join(arena, ty);
            arena.circles.bare.remove(&ty);
            arena.circles.open.remove(&ty);
            ty
        })
    }

    /// Closes each type opened since `from`, with those that opens.
    fn close(&mut self, from: usize) {
        let mut at = from;
        while let Some(&ty) = self.circles.order.get(at) {
            self.close_one(ty);
            at += 1;
        }
        self.circles.order.truncate(from);
        let open = &self.circles.open;
        self.circles.waiting.retain(|_, ty| open.contains_key(ty));
        // Making one's members may make another array.
        for array in std::mem::take(&mut self.circles.arrays) {
            if self.array_waits(array) {
                continue;
            }
            self.array_members.remove(&array);
            let mut at = 0;
            while let Some(&name) = self.wanted.get(at) {
                self.make_array_member(array, name);
                at += 1;
            }
        }
    }

    /// Closes `ty`, after those it is made of: false where one of them is
    /// `ty` itself, which is then let by.
    fn close_one(&mut self, ty: Ty) -> bool {
        let Some(later) = self.circles.open.get(&ty).cloned() else {
            return true;
        };
        if let Some(at) = self.circles.closing.iter().position(|open| *open == ty) {
            for at in at..self.circles.closing.len() {
                let ty = self.circles.closing[at];
                let declared = matches!(self.circles.open.get(&ty), Some(Later::Read(_)));
                if declared && !self.circles.endless.contains(&ty) {
                    self.circles.endless.push(ty);
                }
            }
            return false;
        }
        self.circles.closing.push(ty);
        self.circles.busy += 1;
        let before = self.kinds.len();
        let made = match later {
            Later::Unread | Later::Meeting => None,
            Later::Read(read) => self.close_one(read).then_some(read),
            Later::Given(declared, arguments) => {
                let given = self.close_one(declared);
                let given = given.then(|| self.given_of(ty, declared, &arguments));
                given.flatten().filter(|given| self.close_one(*given))
            }
            Later::Union(parts) => {
                let closed = self.close_each(&parts);
                closed.then(|| self.union_known(parts.into_vec()))
            }
            Later::Meet(parts) => {
                let closed = self.close_each(&parts);
                closed.then(|| self.meet_known(parts.into_vec()))
            }
        };
        // What an intersection's union is of may have been opened with it.
        let made = made.filter(|made| self.close_one(*made));
        self.circles.busy -= 1;
        self.circles.closing.pop();
        let known = made.is_some();
        let made = made.unwrap_or(Ty::ERROR);
        self.put_in(ty, made);
        self.circles.open.remove(&ty);
        // What is made of the same from here on is this one, where it is
        // the first.
        if made.0 as usize >= before && !self.circles.named.contains(&ty) {
            let kind = self.kind(ty).clone();
            if self.index.get(&kind) == Some(&made) {
                self.index.insert(kind, ty);
            }
            if let Some(met) = self.meets.get(&ty) {
                self.met.insert(met.parts.clone(), ty);
            }
        }
        known
    }

    fn close_each(&mut self, types: &[Ty]) -> bool {
        let mut known = true;
        for ty in types {
            // Each is closed, also after one that is not known.
            known &= self.close_one(*ty);
        }
        known
    }
}
