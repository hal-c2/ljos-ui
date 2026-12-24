//! Component contexts: the scopes that map QML `id`s to objects.

use crate::collections::FxHashMap;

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
    /// The instance the context is made for: its ids are found by their
    /// slots ([`ljos_ir::ComponentDef::ids`]) instead of being written
    /// into `ids` one by one as each instance is made.
    pub(crate) slots: Option<IdSlots>,
    /// The url of the file whose instance the context is made for. An id
    /// where a Bound inline component is made is looked for no further out
    /// than its file ([`ljos_ir::Arg::MadeIn`]).
    pub(crate) file: Option<Atom>,
}

/// See [`Context::slots`].
pub(crate) struct IdSlots(pub(crate) Rc<Instance>);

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
        id_in(&self.slots.as_ref()?.0, name)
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
        let mut around = self.slots.as_ref().and_then(|s| s.0.outer.as_ref());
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

    /// Writes the ids the slots stand for into `ids`, for what changes
    /// them one by one (a reload in place).
    pub(crate) fn note_ids(&mut self) {
        let Some(IdSlots(inst)) = self.slots.take() else {
            return;
        };
        for (id, at) in &inst.file.ir.component(inst.comp).ids {
            if let Some(&o) = inst.objects.get(at.index()) {
                self.ids.entry(Atom::intern(id)).or_insert(o);
            }
        }
    }
}
