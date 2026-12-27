//! The members of a value a property holds (`font.pixelSize: size`), given
//! one by one: by a component, by each use of it, through aliases of a
//! member and by `Qt.binding`.
//!
//! In Qt each member has a binding of its own, and what is given later
//! replaces the same member only. Here the property is one node, so its
//! members share one binding, which works out the whole value from one
//! [`ValueMembers`]: whoever gives a member next puts it in there, and the
//! others go on following what they are bound to.

use crate::collections::HashMap;
use alloc::format;
use alloc::rc::{Rc, Weak};
use alloc::string::{String, ToString};
use alloc::vec::Vec;
use core::cell::{Cell, RefCell};

use ljos_ir::{Members, PropertyBinding, SourceSpan};
use ljos_reactive::{Leftover, OverrideId};

use super::reload::in_place::Code;
use super::{Instance, Target, name_place};
use crate::WriteKind;
use crate::atom::Atom;
use crate::delayed_errors::BindingLayer;
use crate::describe::member_type;
use crate::engine::{BindingFn, By, Engine, Free, Onto};
use crate::error::EngineError;
use crate::ids::{ObjectId, PropIndex};
use crate::member_aliases::member_refusal;
use crate::types::TypeTag;
use crate::value::{GivenMembers, Value};

/// How many properties are noted before those whose binding is gone are
/// first swept out.
pub(crate) const FIRST_SWEEP: usize = 64;

/// How many bindings one run of a value may give its members before what
/// they still give each other waits for the next.
const MOST_GIVEN: u32 = 1000;

/// How deep in each other bindings given in a run may run at once; one
/// deeper takes its turn after the others.
const DEEPEST: u32 = 8;

/// What a member is bound to.
#[derive(Clone)]
pub(crate) enum Give {
    Code(Code),
    /// Through an alias of the member, or `Qt.binding`.
    Fn(Rc<RefCell<BindingFn>>),
    /// What a state gives it for a while, and where that is written.
    Lent(Rc<RefCell<BindingFn>>, Rc<str>),
}

/// What the members are put on.
#[derive(Clone)]
enum Start {
    Value(GivenMembers),
    /// The binding of the whole property (`font: other.font`), run first.
    Whole(Whole),
}

#[derive(Clone)]
struct Whole {
    code: Code,
    /// As [`Bound::last`].
    last: Option<Value>,
    /// As [`Bound::refused`].
    refused: Option<Value>,
}

impl Start {
    fn whole(code: Code) -> Self {
        Start::Whole(Whole {
            code,
            last: None,
            refused: None,
        })
    }
}

pub(crate) struct Bound {
    /// Which it is among all the property has had.
    id: u32,
    name: Atom,
    give: Give,
    /// What it last gave that the member takes: a run that fails leaves
    /// the member as it was.
    last: Option<Value>,
    /// What it gave since that the member does not take, told of once.
    refused: Option<Value>,
    /// Whether it has had its turn in the run going on.
    ran: bool,
}

impl Bound {
    fn turn(&mut self) -> Turn {
        self.ran = true;
        Turn {
            id: self.id,
            name: self.name.clone(),
            give: self.give.clone(),
        }
    }
}

/// A [`Bound`] to run.
struct Turn {
    id: u32,
    name: Atom,
    give: Give,
}

/// The run of the binding that is going on, for what the scripts it runs do
/// to the members.
#[derive(Default)]
struct Going {
    /// It is, and its binding has not been made again since it began.
    on: bool,
    /// A member was given something, so the value is what they stand at.
    edited: bool,
    /// A member's own value changed what that member had read.
    changes_it: bool,
    /// What the run before said is held ([`Engine::holds_binding_warnings`]).
    held: bool,
    /// How many bindings members were given.
    given: u32,
    /// How many of them are running, each inside the one before.
    depth: u32,
}

/// Where the member `code` is bound to is written (`file.qml:4:3`), as Qt
/// begins what it says of the binding.
fn bound_at(code: &Code) -> Option<String> {
    let (inst, expr) = code.get();
    let ir = &inst.file.ir;
    let pb = ir.component(inst.comp).objects.iter().find_map(|o| {
        let grouped = o.grouped.iter().flat_map(|g| &g.members.bindings);
        let mut all = o.members.bindings.iter().chain(grouped);
        all.find(|pb| pb.expr == expr)
    });
    let written = ir.expr(expr).span;
    let at = pb.map_or(written, |pb| name_place(pb, written));
    Some(format!("{}:{}:{}", inst.url(), at.line, at.column))
}

/// What the one binding of a property with bound members works out.
pub(crate) struct ValueMembers {
    ty: TypeTag,
    start: Start,
    /// Members given as they are, on a [`Start::Whole`]; on a value they
    /// are part of it.
    fixed: Vec<(Atom, Value)>,
    // Qt 6.11: a bound member has the last word over one given as it is,
    // whichever was given later (`pixelSize: size` over `pointSize: 9`).
    bound: Vec<Bound>,
    /// The [`Bound::id`] of the next.
    next_id: u32,
    going: Going,
}

/// What the bindings of a value last gave, for those that take their place
/// when the file is edited: one that fails from then on leaves its member
/// what it was.
#[derive(Default)]
pub(super) struct Given {
    whole: Option<Value>,
    members: Vec<(Atom, Value)>,
    /// The value without what a state gives of it, where one holds any: a
    /// binding of the whole that fails would take what shows for its own.
    held: Option<Value>,
}

impl Given {
    /// The member `name` of a `ty` starts again, as a new object's does.
    pub(super) fn forget(&mut self, ty: &TypeTag, name: &str) {
        let name = Value::member_key(ty, name);
        self.members.retain(|(n, _)| *n != name);
        self.held = None;
    }

    /// The whole value is given no more; its members may be.
    pub(super) fn forget_whole(&mut self) {
        self.whole = None;
        self.held = None;
    }

    fn last_of(&self, ty: &TypeTag, name: &str) -> Option<Value> {
        let name = Value::member_key(ty, name);
        let (_, last) = self.members.iter().find(|(n, _)| *n == name)?;
        Some(last.clone())
    }
}

/// What a member had of its own when another took its place for a while
/// (`lent_members.rs`).
pub(crate) enum Own {
    Given(Value),
    Bound(Bound),
    /// Nothing: it was the whole binding's, which gave it this.
    OfWhole(Value),
}

impl Own {
    /// Whether it is what `by` gives, lent to the member before.
    pub(crate) fn is_by(&self, by: &Rc<RefCell<BindingFn>>) -> bool {
        matches!(self, Own::Bound(b) if b.is_by(by))
    }

    /// What it last gave the member. None where that is the whole
    /// binding's to say.
    fn last(&self) -> Option<&Value> {
        let last = match self {
            Own::Given(v) => Some(v),
            Own::Bound(b) => b.last.as_ref(),
            Own::OfWhole(_) => None,
        };
        last.filter(|v| !matches!(v, Value::Undefined))
    }
}

impl Bound {
    fn is_by(&self, by: &Rc<RefCell<BindingFn>>) -> bool {
        matches!(&self.give, Give::Lent(f, _) if Rc::ptr_eq(f, by))
    }
}

pub(crate) type SharedMembers = Rc<RefCell<ValueMembers>>;
type WeakMembers = Weak<RefCell<ValueMembers>>;

impl ValueMembers {
    pub(crate) fn on_value(ty: TypeTag, v: Value) -> Self {
        Self::new(ty, Start::Value(GivenMembers::new(v)))
    }

    fn new(ty: TypeTag, start: Start) -> Self {
        ValueMembers {
            ty,
            start,
            fixed: Vec::new(),
            bound: Vec::new(),
            next_id: 0,
            going: Going::default(),
        }
    }

    /// The member `name` is `v` from now on, whatever it was bound to.
    pub(crate) fn fix(&mut self, name: &str, v: Value) {
        self.going.edited = true;
        let name = Value::member_key(&self.ty, name);
        self.bound.retain(|b| b.name != name);
        match &mut self.start {
            Start::Value(on) => {
                on.give(&self.ty, name, &v);
            }
            Start::Whole(_) => {
                self.fixed.retain(|(n, _)| *n != name);
                self.fixed.push((Atom::new(name), v));
            }
        }
    }

    /// The member `name` follows `give` from now on. Until that gives a
    /// value the member takes, it stays what it is.
    pub(crate) fn follow(&mut self, name: &str, give: Give) {
        self.going.edited = true;
        let name = Value::member_key(&self.ty, name);
        // On a value, a member given as it is is part of the value.
        let fixed = self.fixed.iter().position(|(n, _)| *n == name);
        let mut last = fixed.map(|at| self.fixed.remove(at).1);
        if let Some(at) = self.bound.iter().position(|b| b.name == name) {
            last = self.bound.remove(at).last.or(last);
        }
        let bound = self.binding(name, give);
        self.bound.push(Bound { last, ..bound });
    }

    fn given(&self) -> Given {
        let bound = self.bound.iter();
        let bound = bound.filter_map(|b| Some((b.name.clone(), b.last.clone()?)));
        Given {
            whole: match &self.start {
                Start::Value(_) => None,
                Start::Whole(whole) => whole.last.clone(),
            },
            members: self.fixed.iter().cloned().chain(bound).collect(),
            held: None,
        }
    }

    /// What has given nothing yet last gave what it did in `before`.
    fn goes_on_from(&mut self, before: Given) {
        if let Start::Whole(whole) = &mut self.start
            && whole.last.is_none()
        {
            whole.last = before.whole.or(before.held);
        }
        for (name, v) in before.members {
            if let Some(b) = self.bound.iter_mut().find(|b| b.name == name) {
                b.last.get_or_insert(v);
            }
        }
    }

    /// `give` as the member `name` has it for its own.
    fn binding(&mut self, name: &str, give: Give) -> Bound {
        let id = self.next_id;
        self.next_id = id.wrapping_add(1);
        Bound {
            id,
            name: Atom::new(Value::member_key(&self.ty, name)),
            give,
            last: None,
            refused: None,
            ran: false,
        }
    }

    /// The member `name` is what `give` gives, in the place of what it has
    /// of its own, which is the caller's to keep. It shows `shown` now, and
    /// stays that until `give` gives a value it takes.
    pub(crate) fn lend(&mut self, name: &str, give: Give, shown: Value) -> Own {
        let own = self.take(name, &shown);
        let bound = self.binding(name, give);
        self.bound.push(Bound {
            last: Some(shown),
            ..bound
        });
        own
    }

    /// Whether the member `name` is lent to `by`, and nothing has taken it
    /// from that since.
    pub(crate) fn is_lent_to(&self, name: &str, by: &Rc<RefCell<BindingFn>>) -> bool {
        let name = Value::member_key(&self.ty, name);
        self.bound.iter().any(|b| b.name == name && b.is_by(by))
    }

    /// What the member `name` follows, to put on other members too.
    pub(crate) fn followed(&self, name: &str) -> Option<Own> {
        let name = Value::member_key(&self.ty, name);
        let b = self.bound.iter().find(|b| b.name == name)?;
        Some(Own::Bound(Bound {
            id: b.id,
            name: b.name.clone(),
            give: b.give.clone(),
            last: b.last.clone(),
            refused: b.refused.clone(),
            ran: false,
        }))
    }

    /// Whether the member `name` follows anything of its own.
    pub(crate) fn binds(&self, name: &str) -> bool {
        let name = Value::member_key(&self.ty, name);
        self.bound.iter().any(|b| b.name == name)
    }

    /// Takes out what the member `name`, which shows `shown`, has of its
    /// own.
    pub(crate) fn take(&mut self, name: &str, shown: &Value) -> Own {
        self.going.edited = true;
        let name = Value::member_key(&self.ty, name);
        if let Some(at) = self.bound.iter().position(|b| b.name == name) {
            return Own::Bound(self.bound.remove(at));
        }
        match &self.start {
            Start::Value(v) => {
                let own = v.clone().into_value().member(name);
                Own::Given(own.unwrap_or(Value::Undefined))
            }
            Start::Whole(_) => match self.fixed.iter().position(|(n, _)| *n == name) {
                Some(at) => Own::Given(self.fixed.remove(at).1),
                None => Own::OfWhole(shown.clone()),
            },
        }
    }

    /// The member `name` has `own` for its own again.
    pub(crate) fn put_back(&mut self, name: &str, own: Own) {
        let whole = matches!(self.start, Start::Whole(_));
        match own {
            Own::Given(v) => self.fix(name, v),
            Own::OfWhole(v) if !whole => self.fix(name, v),
            Own::OfWhole(_) => self.clear(name),
            Own::Bound(b) => {
                self.clear(name);
                // It may come from other members, which count on their own.
                let id = self.next_id;
                self.next_id = id.wrapping_add(1);
                self.bound.push(Bound {
                    id,
                    ran: false,
                    ..b
                });
            }
        }
    }

    /// The value as its last run left it, which nothing shows under a
    /// cover. None where the whole has given none yet.
    pub(crate) fn stands(&self) -> Option<GivenMembers> {
        let start = match &self.start {
            Start::Value(v) => v.clone(),
            Start::Whole(whole) => GivenMembers::new(whole.last.clone()?),
        };
        Some(self.put_on(start))
    }

    /// `v` with each member as it was last given.
    fn put_on(&self, mut v: GivenMembers) -> GivenMembers {
        let bound = self.bound.iter();
        let bound = bound.filter_map(|b| Some((&b.name, b.last.as_ref()?)));
        let fixed = self.fixed.iter().map(|(name, v)| (name, v));
        for (name, last) in fixed.chain(bound) {
            v.give(&self.ty, name, last);
        }
        v
    }

    fn clear(&mut self, name: &str) {
        self.going.edited = true;
        let name = Value::member_key(&self.ty, name);
        self.fixed.retain(|(n, _)| *n != name);
        self.bound.retain(|b| b.name != name);
    }

    /// What was bound whole is `v` from now on; the bound members stay.
    pub(crate) fn end_whole(&mut self, v: Value) {
        if matches!(self.start, Start::Whole(_)) {
            self.going.edited = true;
            self.start = Start::Value(GivenMembers::new(v));
            self.fixed.clear();
        }
    }

    /// The value, where nothing in it follows anything any more.
    pub(crate) fn settled(&self) -> Option<Value> {
        match &self.start {
            Start::Value(v) if self.bound.is_empty() => Some(v.clone().into_value()),
            _ => None,
        }
    }

    /// What the members stand on, from one run of the binding of the whole
    /// value. One that fails, or gives what the property does not take,
    /// leaves it as it was, and the members are run all the same.
    fn run_whole(
        this: &RefCell<Self>,
        e: &Engine,
        (obj, prop): (ObjectId, PropIndex),
        ty: &TypeTag,
        was: Whole,
        held: bool,
    ) -> Value {
        let (i, expr) = was.code.get();
        let given = e.eval_expr(&i, expr, ty, &[]);
        let taken = given.as_ref().map(|w| ty.coerce(&e.plain(w)));
        // A script it ran may have written the property, which ends it.
        let note = |last: Option<Value>, refused: Option<Value>| {
            if let Start::Whole(now) = &mut this.borrow_mut().start {
                now.last = last;
                now.refused = refused;
            }
        };
        match (given, taken) {
            (_, Some(Ok(w))) => {
                note(Some(w.clone()), None);
                return w;
            }
            (Some(given), Some(Err(why))) if held || was.refused.as_ref() != Some(&given) => {
                let why = e.refusal(&given, &why.into());
                note(was.last.clone(), Some(given));
                e.warn(match bound_at(&was.code) {
                    Some(at) => format!("{at}: {why}"),
                    None => why,
                });
            }
            _ => {}
        }
        was.last.unwrap_or_else(|| e.peek(obj, prop))
    }

    /// One run of the binding on `obj`'s `prop`, inside
    /// [`Engine::run_binding`]. Nothing is borrowed while a script runs: it
    /// may give the property another member, which has its turn in this run.
    fn run(this: &RefCell<Self>, e: &Engine, obj: ObjectId, prop: PropIndex) -> Option<Value> {
        // This run takes the place of the one before, and so does what it
        // says while that is held: what is still refused is said again.
        let held = e.holds_binding_warnings(obj, prop, BindingLayer::OWN);
        let (ty, start) = {
            let mut m = this.borrow_mut();
            m.going = Going {
                on: true,
                held,
                ..Going::default()
            };
            for b in &mut m.bound {
                b.ran = false;
            }
            (m.ty.clone(), m.start.clone())
        };
        let mut v = match start {
            Start::Value(v) => v,
            Start::Whole(whole) => {
                let w = Self::run_whole(this, e, (obj, prop), &ty, whole, held);
                let mut w = GivenMembers::new(w);
                for (name, v) in &this.borrow().fixed {
                    w.give(&ty, name, v);
                }
                w
            }
        };
        loop {
            let (turn, given) = {
                let mut m = this.borrow_mut();
                let next = m.bound.iter_mut().find(|b| !b.ran);
                (next.map(Bound::turn), m.going.given)
            };
            let Some(turn) = turn else {
                break;
            };
            if given > MOST_GIVEN {
                e.warn_binding_loop(obj, prop);
                break;
            }
            v = Self::run_member(this, e, (obj, prop), &ty, turn, v);
        }
        let changes_it = {
            let mut m = this.borrow_mut();
            m.going.on = false;
            if m.going.edited {
                v = m.stands().unwrap_or_else(|| m.put_on(v));
            }
            m.going.changes_it
        };
        if changes_it {
            e.graph().self_read();
        }
        Some(v.into_value())
    }

    /// Runs what a member is bound to. `v` with what that gave, or with what
    /// it last gave where it gives nothing the member takes.
    fn run_member(
        this: &RefCell<Self>,
        e: &Engine,
        (obj, prop): (ObjectId, PropIndex),
        ty: &TypeTag,
        Turn { id, name, give }: Turn,
        mut v: GivenMembers,
    ) -> GivenMembers {
        let mv = match &give {
            Give::Code(code) => {
                let (i, expr) = code.get();
                e.eval_expr(&i, expr, &TypeTag::Var, &[])
            }
            Give::Fn(f) | Give::Lent(f, _) => f.try_borrow_mut().ok().and_then(|mut f| (*f)(e)),
        };
        let mv = mv.map(|mv| e.plain_member(ty, &name, &mv));
        let read_it = e.graph().take_self_read();
        // What it ran may have given this member something else: what the
        // binding before gives is not a value of that.
        let (stays, changes_it) = {
            let m = this.borrow();
            (m.bound.iter().any(|b| b.id == id), m.going.changes_it)
        };
        if !stays {
            return v;
        }
        // Qt binds each member alone: one that reads the value it is a
        // member of and gives back what it read changes nothing, so its
        // read is no loop. Here the members share one binding, whose
        // value the others change: the read is given back only where a
        // member's own value changed what it read.
        if read_it
            && !changes_it
            && let Some(mv) = &mv
        {
            // What it read: the value as it stands, not as this run
            // is making it.
            let was = e.untrack(|| e.read(obj, prop));
            if was.with_member(ty, &name, mv).is_some_and(|w| w != was) {
                this.borrow_mut().going.changes_it = true;
            }
        }
        let mut m = this.borrow_mut();
        let held = m.going.held;
        let Some(b) = m.bound.iter_mut().find(|b| b.id == id) else {
            return v;
        };
        let taken = mv.as_ref().map(|mv| e.give_member(&mut v, ty, &name, mv));
        let why = match taken {
            Some(Ok(true)) => {
                b.last = mv;
                b.refused = None;
                return v;
            }
            Some(Ok(false)) => {
                b.refused = None;
                None
            }
            Some(Err(why)) if held || b.refused != mv => Some(why),
            _ => None,
        };
        if let Some(last) = &b.last {
            v.give(ty, &name, last);
        }
        if let Some(why) = why {
            b.refused = mv;
            drop(m);
            let place = match &give {
                Give::Code(code) => bound_at(code),
                Give::Fn(_) => e.binding_place(obj, prop),
                Give::Lent(_, at) => Some(at.to_string()),
            };
            let msg = match place {
                Some(at) => format!("{at}: {why}"),
                None => {
                    let (t, p) = e.describe(obj, prop);
                    format!("QML {t}: {why} (property \"{p}.{name}\")")
                }
            };
            e.warn(msg);
        }
        v
    }

    /// [`ValueMembers::follow`], given by a script the run going on runs.
    /// As in Qt it runs at once, so what the script reads next is what it
    /// gave; from inside another run or deep in others it waits its turn.
    fn follow_in_run(
        this: &RefCell<Self>,
        e: &Engine,
        (obj, prop): (ObjectId, PropIndex),
        name: &str,
        give: Give,
    ) {
        let g = e.graph();
        let reading = e
            .node_if_any(obj, prop)
            .is_some_and(|node| g.is_reading(node));
        let (ty, turn, on) = {
            let mut m = this.borrow_mut();
            m.follow(name, give);
            m.going.given += 1;
            if !reading || m.going.depth >= DEEPEST || m.going.given > MOST_GIVEN {
                return;
            }
            let on = m.stands();
            let Some(turn) = m.bound.last_mut().map(Bound::turn) else {
                return;
            };
            m.going.depth += 1;
            (m.ty.clone(), turn, on)
        };
        let on = on.unwrap_or_else(|| GivenMembers::new(e.peek(obj, prop)));
        // The member whose script this is asks after its own reads only.
        let read_it = g.take_self_read();
        Self::run_member(this, e, (obj, prop), &ty, turn, on);
        if read_it {
            g.self_read();
        }
        let mut m = this.borrow_mut();
        m.going.depth = m.going.depth.saturating_sub(1);
    }
}

/// A property, and the override of it where it is not its own layer.
pub(crate) type LayerOf = (ObjectId, PropIndex, Option<OverrideId>);

/// The members of each property that has some bound, and of each override
/// of it that has: what is given while a state is on goes on the state's
/// value, and the property's own members come back with its binding. The
/// binding holds them, so they are gone with it: once the whole property is
/// written or bound, or its object is.
#[derive(Default)]
struct BoundMembers {
    of: RefCell<HashMap<LayerOf, WeakMembers>>,
    sweep_at: Cell<usize>,
}

impl Engine {
    /// The members of the value `prop` holds, where the binding on it is
    /// theirs, on the layer a write or a binding given now goes to. `obj`
    /// and `prop` are past every alias.
    pub(crate) fn members_bound(&self, obj: ObjectId, prop: PropIndex) -> Option<SharedMembers> {
        let node = self.node_if_any(obj, prop)?;
        let g = &self.inner.graph;
        if !g.written_is_bound(node) {
            return None;
        }
        let members = self
            .extension::<BoundMembers>()
            .of
            .borrow()
            .get(&(obj, prop, g.written_override(node)))?
            .upgrade()?;
        // Their run still holds them, but the property was bound whole in it.
        let replaced = members.borrow().going.on && !g.written_is_running(node);
        (!replaced).then_some(members)
    }

    /// Whether a script that the binding of `members`, those of `obj`'s
    /// `prop`, is running now is what gives one of them something. That
    /// binding then goes on: made again, it would run that script again,
    /// which gives the member the same again.
    pub(crate) fn in_members_run(
        &self,
        obj: ObjectId,
        prop: PropIndex,
        members: &SharedMembers,
    ) -> bool {
        members.borrow().going.on
            && self
                .node_if_any(obj, prop)
                .is_some_and(|node| self.inner.graph.written_is_running(node))
    }

    /// Binds the member `name` to `give` in a run of the binding of
    /// `members` ([`Engine::in_members_run`]).
    pub(crate) fn follow_in_run(
        &self,
        obj: ObjectId,
        prop: PropIndex,
        members: &SharedMembers,
        name: &str,
        give: Give,
    ) -> Result<(), EngineError> {
        ValueMembers::follow_in_run(members, self, (obj, prop), name, give);
        self.show_members(obj, prop, members)
    }

    /// Shows what a run of the binding of `members` has given so far, which
    /// the script that gave it may read back. The binding stays.
    pub(crate) fn show_members(
        &self,
        obj: ObjectId,
        prop: PropIndex,
        members: &SharedMembers,
    ) -> Result<(), EngineError> {
        // What the script just ran may have bound the property whole.
        if !self.in_members_run(obj, prop, members) {
            return Ok(());
        }
        let node = self.node_if_any(obj, prop);
        if node.is_some_and(|node| self.inner.graph.is_covered(node)) {
            return Ok(());
        }
        let stands = members.borrow().stands();
        match stands {
            Some(v) => self.write_internal(obj, prop, v.into_value(), WriteKind::Layout),
            None => Ok(()),
        }
    }

    /// What the property's own members of `prop` last gave, for an edit of
    /// the file that gives them again. What a state gives is none of that.
    pub(super) fn members_given(&self, obj: ObjectId, prop: PropIndex) -> Given {
        let (obj, prop) = self.redirect(obj, prop);
        let mut given = self
            .members_under(obj, prop)
            .map(|members| members.borrow().given())
            .unwrap_or_default();
        let lent = self.lent_now((obj, prop, None));
        let node = self.node_if_any(obj, prop);
        let covered = node.is_some_and(|n| self.inner.graph.override_count(n) > 0);
        if lent.is_empty() && !covered {
            return given;
        }
        let mut held = GivenMembers::new(self.own_value(obj, prop));
        for (name, kept) in lent {
            given.members.retain(|(n, _)| *n != name);
            let kept = kept.borrow();
            let own = match &*kept {
                Own::OfWhole(v) => Some(v),
                own => own.last(),
            };
            if let Some(v) = own
                && let Ok(ty) = self.check_member(obj, prop, &name)
            {
                held.give(&ty, &name, v);
            }
            if let Some(v) = kept.last() {
                given.members.push((name.clone(), v.clone()));
            }
        }
        given.held = Some(held.into_value());
        given
    }

    /// [`Engine::members_bound`] for the property's own layer, whatever is
    /// over it: what a file gives.
    pub(crate) fn members_under(&self, obj: ObjectId, prop: PropIndex) -> Option<SharedMembers> {
        self.members_on((obj, prop, None))
    }

    /// [`Engine::members_bound`] for the layer `at`, whatever is over it.
    pub(crate) fn members_on(&self, at: LayerOf) -> Option<SharedMembers> {
        let (obj, prop, over) = at;
        if over.is_none() && !self.base_is_bound(obj, prop) {
            return None;
        }
        let node = self.node_if_any(obj, prop)?;
        let members = self
            .extension::<BoundMembers>()
            .of
            .borrow()
            .get(&at)?
            .upgrade()?;
        // As in `members_bound`.
        let g = &self.inner.graph;
        let replaced = members.borrow().going.on
            && g.written_override(node) == over
            && !g.written_is_running(node);
        (!replaced).then_some(members)
    }

    /// The override `id` let go of `at`: members bound over its value go
    /// where `left` says they were left. The binding that was there is gone
    /// by then, and the members only it held with it: as in Qt, what was
    /// given over the override's value takes the place of all of them.
    ///
    /// Members still alive may be gone all the same: a run of theirs that
    /// lets go holds them until it ends.
    pub(crate) fn members_let_go(&self, at: (ObjectId, PropIndex), id: OverrideId, left: Leftover) {
        let all = self.extension::<BoundMembers>();
        let mut of = all.of.borrow_mut();
        if let Some(members) = of.remove(&(at.0, at.1, Some(id)))
            && let Leftover::Left(to) = left
        {
            of.insert((at.0, at.1, to), members);
        }
    }

    /// Makes `members` the binding of `obj`'s `prop`.
    pub(crate) fn bind_members(
        &self,
        obj: ObjectId,
        prop: PropIndex,
        members: SharedMembers,
        internal: bool,
        free: Free,
        onto: Onto,
    ) -> Result<(), EngineError> {
        // One made in a run of the same members takes the place of that run.
        members.borrow_mut().going.on = false;
        let node = self.node_if_any(obj, prop);
        let layer = match onto {
            Onto::Written => node.and_then(|n| self.inner.graph.written_override(n)),
            Onto::Own => None,
        };
        let all = self.extension::<BoundMembers>();
        {
            let mut of = all.of.borrow_mut();
            if of.len() >= all.sweep_at.get().max(FIRST_SWEEP) {
                of.retain(|_, m| m.strong_count() > 0);
                all.sweep_at.set(of.len() * 2);
            }
            of.insert((obj, prop, layer), Rc::downgrade(&members));
        }
        self.bind_free(
            obj,
            prop,
            move |e| e.run_binding(obj, prop, || ValueMembers::run(&members, e, obj, prop)),
            internal,
            free,
            (By::Author, onto),
        )?;
        self.keep_held_place(obj, prop);
        Ok(())
    }

    /// The binding just installed took the place of one of the same
    /// creation, with another member in it: it runs where that one would.
    fn keep_held_place(&self, obj: ObjectId, prop: PropIndex) {
        let node = {
            let mut hold = self.inner.eager_hold.borrow_mut();
            let Some(held) = hold.as_mut() else {
                return;
            };
            let mut here = held
                .iter_mut()
                .rev()
                .filter(|h| h.obj == obj && h.prop == prop);
            let Some(now) = here.next().filter(|h| h.place.is_none()) else {
                return;
            };
            let Some(place) = here.find_map(|h| h.place) else {
                return;
            };
            now.place = Some(place);
            now.node
        };
        if self.is_qt_bindable(obj, prop) {
            let _ = self.inner.graph.hold(node);
        }
    }

    /// `font.pixelSize: 24; font.bold: flag`: members of a value-type
    /// property (`font`, `point`, `size`, `rect`) rather than of a group.
    /// They replace what the component the object is made from gives the
    /// same members, and the ones it binds go on following. `whole` is the
    /// binding the same object gives the whole property (`font: other.font`),
    /// which replaces all the component gives; each run starts from the
    /// whole value as it is then, and the members written on their own go
    /// on top. An edit of the file says what the members had `before`.
    /// Returns false when `path` does not lead to a value-type property.
    pub(super) fn apply_value_members(
        &self,
        inst: &Rc<Instance>,
        on: ObjectId,
        m: &Members,
        path: &[ljos_ir::Text],
        whole: Option<&PropertyBinding>,
        before: Option<Given>,
    ) -> bool {
        let Some((Target { obj, prop }, ty)) = self.value_target(Some(inst), on, path) else {
            return false;
        };
        let live = match whole {
            Some(_) => None,
            None => self.members_under(obj, prop),
        };
        // Most are only literals, which need no shared record.
        let mut own = None;
        let members = match &live {
            Some(live) => &**live,
            None => {
                let start = match whole {
                    Some(pb) => Start::whole(self.reload_code(inst, pb.expr)),
                    None => match self.component_whole(inst, on, (obj, prop)) {
                        Some(code) => Start::whole(code),
                        None => Start::Value(GivenMembers::new(self.own_value(obj, prop))),
                    },
                };
                own.insert(RefCell::new(ValueMembers::new(ty.clone(), start)))
            }
        };
        let to = (obj, prop, &ty);
        let (gave, first) = self.give_members(inst, to, m, path, members, before.as_ref());
        if !gave && whole.is_none() {
            return true;
        }
        if let Some(before) = before {
            members.borrow_mut().goes_on_from(before);
        }
        let settled = members.borrow().settled();
        if let Some(v) = settled {
            if let Err(e) = self.write_internal(obj, prop, v, WriteKind::Initial) {
                let at = self.declared_at(obj).unwrap_or_default();
                self.warn(format!("{at}{e}"));
            }
            return true;
        }
        let first = whole.or(first);
        let Some(members) = live.or_else(|| own.map(Rc::new)) else {
            return true;
        };
        let r = self.bind_members(obj, prop, members, true, Free::First, Onto::Own);
        // Only literals of its own: the binding is the component's still,
        // and so is its place.
        let Some(first) = first else {
            if let Err(e) = r {
                let at = self.declared_at(obj).unwrap_or_default();
                self.warn(format!("{at}{e}"));
            }
            return true;
        };
        let expr_at = inst.file.ir.expr(first.expr).span;
        match r {
            Ok(()) => {
                let member = whole
                    .is_none()
                    .then(|| Atom::new(&format!("{}.{}", path.join("."), first.name)));
                self.set_binding_loc(obj, prop, inst, name_place(first, expr_at), member);
            }
            Err(e) => self.warn(format!(
                "{}:{}:{}: {e}",
                inst.url(),
                expr_at.line,
                expr_at.column
            )),
        }
        true
    }

    /// Puts what `m` gives in `members`, and tells of what the value has no
    /// member for. `before` is what the members last gave, on an edit of the
    /// file. Whether it gave any, and the first it binds.
    fn give_members<'m>(
        &self,
        inst: &Rc<Instance>,
        (obj, prop, ty): (ObjectId, PropIndex, &TypeTag),
        m: &'m Members,
        path: &[ljos_ir::Text],
        members: &RefCell<ValueMembers>,
        before: Option<&Given>,
    ) -> (bool, Option<&'m PropertyBinding>) {
        let mut gave = false;
        for a in &m.assignments {
            if Value::has_member(ty, &a.name) {
                let v = self.literal_value(inst, &a.value);
                // A number written as text is none to Qt, though a script's
                // would be read as one.
                let number = member_type(ty, &a.name) == Some(TypeTag::Real);
                let text = matches!(v, Value::String(_));
                if number && text || Value::Undefined.with_member(ty, &a.name, &v).is_none() {
                    let why = match number {
                        true => "Invalid property assignment: number expected".into(),
                        false => member_refusal(ty, &a.name, &v).to_string(),
                    };
                    self.not_assignable(format!(
                        "{}:{}:{}: {why}",
                        inst.url(),
                        a.span.line,
                        a.span.column
                    ));
                    continue;
                }
                gave = true;
                if let Some(own) = self.give_lent(obj, prop, ty, &a.name, Own::Given(v)) {
                    members.borrow_mut().put_back(&a.name, own);
                }
            } else {
                self.no_member(inst, a.span, path, ty, &a.name);
            }
        }
        let mut first = None;
        for pb in &m.bindings {
            if Value::has_member(ty, &pb.name) {
                let code = self.reload_code(inst, pb.expr);
                if let Some(kept) = self.own_of_lent(obj, prop, ty, &pb.name) {
                    let mut own = members.borrow_mut().binding(&pb.name, Give::Code(code));
                    // It first runs when the member goes back, and one that
                    // fails then leaves that what it was of its own.
                    own.last = before
                        .and_then(|before| before.last_of(ty, &pb.name))
                        .or_else(|| kept.borrow().last().cloned());
                    kept.replace(Own::Bound(own));
                } else {
                    members.borrow_mut().follow(&pb.name, Give::Code(code));
                }
                first.get_or_insert(pb);
            } else {
                let b = inst.file.ir.expr(pb.expr);
                self.no_member(inst, b.span, path, ty, &pb.name);
            }
        }
        for oa in &m.objects {
            self.not_assignable(format!(
                "{}Cannot assign to non-existent property \"{}.{}\"",
                self.declared_at(obj).unwrap_or_default(),
                path.join("."),
                oa.name
            ));
        }
        for h in &m.handlers {
            let b = inst.file.ir.expr(h.expr);
            self.no_property(
                inst,
                b.span.line,
                b.span.column,
                path,
                &crate::qtqml::handler_name(&h.signal),
            );
        }
        (gave || first.is_some(), first)
    }

    /// Tells of `name` given to a value of the type `ty`, which cannot be
    /// given it: it is only read, or there is none.
    fn no_member(
        &self,
        inst: &Rc<Instance>,
        at: SourceSpan,
        path: &[ljos_ir::Text],
        ty: &TypeTag,
        name: &str,
    ) {
        if !Value::shows_member(ty, name) {
            return self.no_property(inst, at.line, at.column, path, name);
        }
        self.not_assignable(format!(
            "{}:{}:{}: {}",
            inst.url(),
            at.line,
            at.column,
            EngineError::ReadOnly(name.into())
        ));
    }

    /// The binding a component `on` is made from, or one that is made from
    /// in turn, gives the whole of `to`: a style's `font: scheme.body`. A
    /// member a use gives stands on that, and it goes on being followed.
    /// None where the binding there now is not one of theirs.
    fn component_whole(
        &self,
        inst: &Rc<Instance>,
        on: ObjectId,
        to: (ObjectId, PropIndex),
    ) -> Option<Code> {
        if !self.base_is_bound(to.0, to.1) || self.own_is_following(to.0, to.1) {
            return None;
        }
        let i = inst.objects.iter().position(|o| *o == on)?;
        self.whole_in(inst.inner.get(i)?.as_ref()?, to)
    }

    fn whole_in(&self, inst: &Rc<Instance>, to: (ObjectId, PropIndex)) -> Option<Code> {
        let objects = &inst.file.ir.component(inst.comp).objects;
        // An alias leads to an object inside, which the file may give the
        // value itself, through an alias of its own or not at all.
        let its = inst.objects.first() == Some(&to.0);
        let gives = objects
            .iter()
            .zip(&inst.objects)
            .take(if its { 1 } else { objects.len() })
            .find_map(|(def, o)| {
                let own = def.members.bindings.iter().map(|pb| (&[][..], pb));
                let grouped = def
                    .grouped
                    .iter()
                    .flat_map(|g| g.members.bindings.iter().map(|pb| (&g.path[..], pb)));
                own.chain(grouped).find_map(|(path, pb)| {
                    let t = self.unalias(self.member_target(Some(inst), *o, path, &pb.name).ok()?);
                    ((t.obj, t.prop) == to).then_some(pb)
                })
            });
        if let Some(pb) = gives {
            return Some(self.reload_code(inst, pb.expr));
        }
        match inst.objects.iter().position(|o| *o == to.0) {
            Some(j) => self.whole_in(inst.inner.get(j)?.as_ref()?, to),
            None => inst.inner().find_map(|inner| self.whole_in(inner, to)),
        }
    }
}
