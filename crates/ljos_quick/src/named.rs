//! What a name given beside a target names: the `property` of a `Binding`
//! or an animation, and a line of a `PropertyChanges` with a `target`. It
//! may go through objects (`button.opacity`) and end at a member of a value
//! (`font.pixelSize`).

use ljos_engine::{Engine, ObjectId, PropIndex, TypeTag, Value};

/// A name followed through the objects on its way, as the file that gives
/// it sees them ([`Engine::property_index_for`]).
#[derive(Clone, Copy, Debug)]
pub(crate) struct Named<'n> {
    /// The object the name is given in: a `Binding`, an animation.
    writer: ObjectId,
    /// The last object the name goes through: the target, of a plain one.
    pub object: ObjectId,
    /// What is left of the name there.
    pub name: &'n str,
    /// The property that is, unless it is a member of a value or nothing
    /// there is.
    pub prop: Option<PropIndex>,
}

impl<'n> Named<'n> {
    /// `name` of `object` itself, given in `writer`.
    pub fn on(engine: &Engine, writer: ObjectId, object: ObjectId, name: &'n str) -> Self {
        Self {
            writer,
            object,
            name,
            prop: engine.property_index_for(writer, object, name).ok(),
        }
    }

    /// `name` followed from `target`, given in `writer`.
    pub fn of(engine: &Engine, writer: ObjectId, target: ObjectId, name: &'n str) -> Self {
        let mut to = Self::on(engine, writer, target, name);
        while to.prop.is_none()
            && let Some((head, rest)) = to.name.split_once('.')
            && let Ok(p) = engine.property_index_for(writer, to.object, head)
            && let Some(o) = engine
                .untrack(|| engine.read(to.object, p))
                .as_object()
                .filter(|o| engine.is_alive(*o))
        {
            to = Self::on(engine, writer, o, rest);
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
        self.member(engine).map(|(p, _)| p)
    }

    /// The property that holds the value it names a member of, and which.
    pub fn member(&self, engine: &Engine) -> Option<(PropIndex, &'n str)> {
        let (whole, member) = self.name.rsplit_once('.')?;
        // Qt 6.11: of a group that is a value (`button.icon`) a file names a
        // member, but no member of that (`icon.color.b`).
        if let Some((group, _)) = whole.split_once('.')
            && engine.meta_of(self.object)?.is_value_group(group)
        {
            return None;
        }
        let p = engine
            .property_index_for(self.writer, self.object, whole)
            .ok()?;
        Value::has_member(&type_of(engine, self.object, p), member).then_some((p, member))
    }
}

/// The type of the property, past an alias of it, which has none of its own.
pub(crate) fn type_of(engine: &Engine, obj: ObjectId, prop: PropIndex) -> TypeTag {
    let (obj, prop) = match engine.member_place(obj, prop) {
        (place, None) => place,
        (_, Some(_)) => (obj, prop),
    };
    engine
        .meta_of(obj)
        .and_then(|m| m.property(prop).map(|p| p.ty.clone()))
        .unwrap_or(TypeTag::Var)
}
