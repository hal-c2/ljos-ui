//! Component contexts: the scopes that map QML `id`s to objects.

use crate::collections::FxHashMap;

use alloc::boxed::Box;
use alloc::rc::Rc;

use crate::atom::Atom;
use crate::ids::{ContextId, ObjectId};
use crate::incubator::Instance;
use crate::value::Value;

/// One context. Each component instance gets one, whose parent is the
/// context it was created in; an `id` resolves in the nearest context that
/// defines it.
#[derive(Debug, Default)]
pub struct Context {
    pub parent: Option<ContextId>,
    pub ids: FxHashMap<Atom, ObjectId>,
    /// The object whose properties are in scope unqualified (the
    /// component's root, or a context object set by the host).
    pub context_object: Option<ObjectId>,
    /// The root of the instance the context is made for, or the object a
    /// Loader makes its item in: a name a script in a file made here
    /// cannot place is looked for among its members, after the ids and
    /// before `context_object` (a delegate's own member hides its row's).
    pub(crate) root: Option<ObjectId>,
    /// Names the host puts in scope (`setContextProperty`).
    pub props: FxHashMap<Atom, Value>,
    /// Grows with every context made, so siblings can be told apart by
    /// age (`Component.onDestruction` runs the youngest first).
    pub serial: u64,
    /// The instance the context is made for, if it is for one.
    pub(crate) made: MadeFor,
}

/// The instance a [`Context`] is made for. Every instance has a context, so
/// what only a reload needs is kept out of line.
#[derive(Debug, Default)]
pub(crate) enum MadeFor {
    /// None: the host made the context, or a Loader did for its item.
    #[default]
    NoInstance,
    /// This one: its ids are found by their slots
    /// ([`ljos_ir::ComponentDef::ids`]) instead of being written into
    /// [`Context::ids`] one by one as each instance is made.
    Slots(IdSlots),
    /// One whose ids were written down one by one ([`Context::note_ids`]).
    Noted(Box<Noted>),
}

/// See [`MadeFor::Slots`].
pub(crate) struct IdSlots(pub(crate) Rc<Instance>);

/// See [`MadeFor::Noted`].
#[derive(Debug)]
pub(crate) struct Noted {
    /// The url of the instance's file.
    pub(crate) file: Atom,
    /// What of that file it is ([`Instance::inline`]).
    pub(crate) inline: Option<Option<Atom>>,
}

impl core::fmt::Debug for IdSlots {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str("IdSlots")
    }
}

/// The object `name` is an id of in `inst`.
fn id_in(inst: &Instance, name: &str) -> Option<ObjectId> {
    let ids = &inst.file.ir.component(inst.comp).ids;
    let (_, at) = ids.iter().find(|(id, _)| id == name)?;
    inst.objects.get(at.index()).copied()
}

impl Context {
    /// The object `name` is an id of in this context.
    pub fn id(&self, name: &str) -> Option<ObjectId> {
        if let Some(o) = self.ids.get(name) {
            return Some(*o);
        }
        id_in(self.slots()?, name)
    }

    /// The instance the ids are found in by their slots.
    pub(crate) fn slots(&self) -> Option<&Rc<Instance>> {
        match &self.made {
            MadeFor::Slots(IdSlots(inst)) => Some(inst),
            MadeFor::Noted(_) | MadeFor::NoInstance => None,
        }
    }

    /// The url of the file whose instance the context is made for. An id
    /// where a Bound inline component is made is looked for no further out
    /// than its file ([`ljos_ir::Arg::MadeIn`]).
    pub(crate) fn file(&self) -> Option<&Atom> {
        match &self.made {
            MadeFor::Slots(IdSlots(inst)) => Some(&inst.file.url),
            MadeFor::Noted(noted) => Some(&noted.file),
            MadeFor::NoInstance => None,
        }
    }

    /// The nearest context around this one that `stands`, once the one it
    /// was made in is gone. An object may outlive the tree its component
    /// is written in (one made with `createObject` for an owner that
    /// stays), and what it runs then still finds the names around that
    /// component, as it finds those the compiler placed. `None` where one
    /// that is gone had `name` for an id: it hides what is further out.
    /// An instance (`Foo {}`) does not know the file it is used in, so the
    /// names of that file end with it.
    pub(crate) fn past_gone(
        &self,
        name: &str,
        root: ContextId,
        stands: impl Fn(ContextId) -> bool,
    ) -> Option<ContextId> {
        let mut around = self.slots().and_then(|inst| inst.outer.as_ref());
        while let Some(inst) = around {
            if stands(inst.context) {
                return Some(inst.context);
            }
            if id_in(inst, name).is_some() {
                return None;
            }
            around = inst.outer.as_ref();
        }
        // What the host puts in scope is there for every file.
        Some(root)
    }

    /// Makes the context one for `inst`, whose ids are written down one by
    /// one.
    pub(crate) fn note_instance(&mut self, inst: &Instance) {
        self.note_ids();
        self.made = MadeFor::Noted(Box::new(Noted {
            file: inst.file.url.clone(),
            inline: inst.inline().map(|name| name.map(Atom::intern)),
        }));
    }

    /// Writes the ids the slots stand for into `ids`, for what changes
    /// them one by one (a reload in place).
    pub(crate) fn note_ids(&mut self) {
        let MadeFor::Slots(IdSlots(inst)) = &self.made else {
            return;
        };
        let inst = inst.clone();
        // Before the instance is noted, which writes down what is in slots.
        self.made = MadeFor::NoInstance;
        self.note_instance(&inst);
        for (id, at) in &inst.file.ir.component(inst.comp).ids {
            if let Some(&o) = inst.objects.get(at.index()) {
                self.ids.entry(Atom::intern(id)).or_insert(o);
            }
        }
    }
}
