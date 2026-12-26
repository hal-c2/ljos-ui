//! What a dotted name leads to, in a state's change and in a `Binding`.

use ljos_engine::{
    Atom, Engine, EngineError, ForeignMember, MetaRef, ObjectId, PropIndex, TypeTag, VALUE_TYPES,
    Value,
};
use ljos_reactive::WriteKind;

use crate::named::{Named, type_of};

/// A property, or one member of the value it holds (`font.pixelSize`).
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Place {
    pub target: ObjectId,
    pub prop: PropIndex,
    /// By its one name ([`Value::member_key`]).
    pub member: Option<Atom>,
}

impl Place {
    /// What is there now.
    pub fn shown(&self, engine: &Engine) -> Option<Value> {
        let whole = engine.untrack(|| engine.read(self.target, self.prop));
        match &self.member {
            Some(member) => whole.member(member),
            None => Some(whole),
        }
    }

    /// The type of what is there.
    pub fn ty(&self, engine: &Engine) -> TypeTag {
        let whole = type_of(engine, self.target, self.prop);
        match &self.member {
            Some(member) => member_type(&whole, member, self.shown(engine).as_ref()),
            None => whole,
        }
    }

    /// Gives it `v` as a script's assignment does, which ends what it
    /// followed.
    pub fn assign(&self, engine: &Engine, v: Value) -> Result<(), EngineError> {
        match &self.member {
            Some(member) => engine.assign_member(self.target, self.prop, member, &v),
            None => engine.write_internal(self.target, self.prop, v, WriteKind::Imperative),
        }
    }
}

/// The place `to` names: one of an object's properties, dotted for one of a
/// group (`border.width`), or a member of a value (`font.pixelSize`,
/// `sourceSize.height`).
pub(super) fn place_of(engine: &Engine, to: &Named) -> Option<Place> {
    let (prop, member) = match to.prop {
        Some(prop) => (prop, None),
        None => {
            let (whole, member) = to.member(engine)?;
            let ty = type_of(engine, to.object, whole);
            (whole, Some(Atom::new(Value::member_key(&ty, member))))
        }
    };
    Some(Place {
        target: to.object,
        prop,
        member,
    })
}

/// The type of `member` of a value of the type `whole`, which shows `shown`
/// now: `var` for one that converts nothing.
pub(super) fn member_type(whole: &TypeTag, member: &str, shown: Option<&Value>) -> TypeTag {
    // A font's pixel size is read as a real.
    let int = || {
        VALUE_TYPES
            .iter()
            .any(|t| (t.tag)() == *whole && t.members.contains(&(member, "int")))
    };
    match shown {
        Some(Value::Real(_)) if int() => TypeTag::Int,
        Some(Value::Real(_)) => TypeTag::Real,
        Some(Value::Int(_)) => TypeTag::Int,
        Some(Value::Bool(_)) => TypeTag::Bool,
        Some(Value::String(_)) => TypeTag::String,
        _ => TypeTag::Var,
    }
}

/// Adds `member` to `members`, or puts it in the place of the one it is
/// again (a reload's edit), which it tells.
pub(super) fn keep_member(members: &mut Vec<ForeignMember>, member: ForeignMember) -> bool {
    let at = members.iter().position(|m| {
        m.object == member.object
            && m.name == member.name
            && match (&m.attached, &member.attached) {
                (Some(a), Some(b)) => MetaRef::ptr_eq(a, b),
                (a, b) => a.is_none() && b.is_none(),
            }
    });
    match at {
        Some(i) => members[i] = member,
        None => members.push(member),
    }
    at.is_some()
}
