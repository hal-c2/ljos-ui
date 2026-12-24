//! What a name given beside a target names: the `property` of a `Binding`
//! or an animation, and a line of a `PropertyChanges` with a `target`. It
//! may go through objects (`button.opacity`) and end at a member of a value
//! (`font.pixelSize`).

use ljos_engine::{Engine, ObjectId, PropIndex, Value};

/// A name followed through the objects on its way.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Named<'n> {
    /// The last object the name goes through: the target, of a plain one.
    pub object: ObjectId,
    /// What is left of the name there.
    pub name: &'n str,
    /// The property that is, unless it is a member of a value or nothing
    /// there is.
    pub prop: Option<PropIndex>,
}

impl<'n> Named<'n> {
    /// `name` of `object` itself.
    pub fn on(engine: &Engine, object: ObjectId, name: &'n str) -> Self {
        Self {
            object,
            name,
            prop: engine.property_index(object, name).ok(),
        }
    }

    /// `name` followed from `target`.
    pub fn of(engine: &Engine, target: ObjectId, name: &'n str) -> Self {
        let mut to = Self::on(engine, target, name);
        while to.prop.is_none()
            && let Some((head, rest)) = to.name.split_once('.')
            && let Ok(p) = engine.property_index(to.object, head)
            && let Some(o) = engine
                .untrack(|| engine.read(to.object, p))
                .as_object()
                .filter(|o| engine.is_alive(*o))
        {
            to = Self::on(engine, o, rest);
        }
        to
    }

    /// Whether a file may not assign it ([`Engine::is_read_only`]): the
    /// property, or the one that holds the value it is a member of.
    pub fn is_read_only(&self, engine: &Engine) -> bool {
        self.prop
            .or_else(|| self.holder(engine))
            .is_some_and(|p| engine.is_read_only(self.object, p))
    }

    /// The property that holds the value it names a member of.
    fn holder(&self, engine: &Engine) -> Option<PropIndex> {
        let (whole, member) = self.name.rsplit_once('.')?;
        let p = engine.property_index(self.object, whole).ok()?;
        let ty = engine.meta_of(self.object)?.property(p)?.ty.clone();
        Value::Undefined
            .with_member(&ty, member, &Value::Undefined)
            .map(|_| p)
    }
}
