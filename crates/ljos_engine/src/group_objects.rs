//! A group (`rect.border`, `item.anchors`) where an object is asked for:
//! `Connections { target: rect.border }`, `property QtObject held:
//! rect.border`, an animation's `target`.
//!
//! The engine keeps a group's members with the object that has the group,
//! and a script is given an object made for it (js.rs). Qt has an object
//! there, so what holds or watches one here is given an object too: made
//! the first time one is asked for, as what a type attaches is, and gone
//! with the object that has the group. Its properties are aliases of the
//! members, so that reading, writing, binding, animating and watching them
//! is what it is on the object itself, and to a script it is the very
//! object `rect.border` reads.
//!
//! A group that is a value to Qt (`button.icon`) is no object here either.

use alloc::borrow::ToOwned;
use alloc::boxed::Box;
use alloc::string::{String, ToString};
use alloc::vec::Vec;
use core::cell::RefCell;

use ljos_js::rquickjs;
use ljos_js::{JsRef, JsValue, Scope};

use crate::atom::Atom;
use crate::builtins::QtObject;
use crate::collections::FxHashMap;
use crate::engine::Engine;
use crate::ids::{ObjectId, PropIndex};
use crate::js_common::{group_class, obj_to_u64, u64_to_obj};
use crate::{
    LjosObject, LjosType, MetaBuilder, MetaObject, MetaRef, PropertyAccess, PropertyFlags, TypeTag,
};

/// What the object of every group is built on. Not a type a file can name.
#[derive(Default, LjosObject)]
#[ljos(name = "GroupObject", extends = QtObject, uncreatable)]
pub(crate) struct GroupObject {
    #[ljos(base)]
    object: QtObject,
    /// The group's name on the object that has it.
    #[ljos(skip)]
    group: Atom,
}

/// The descriptions made for groups, by the native type that has the group
/// and the group's place in it. That type is held with its groups', so that
/// no other can come to be at its address.
#[derive(Default)]
struct GroupTypes {
    made: RefCell<FxHashMap<(usize, PropIndex), GroupType>>,
}

struct GroupType {
    _of: MetaRef,
    meta: MetaRef,
}

impl Engine {
    /// The object the script's object `r` stands for: a group, or `Qt`
    /// itself. `None` for any other.
    pub(crate) fn object_stood_for(&self, scope: &Scope<'_>, r: &JsRef) -> Option<ObjectId> {
        let is_group: rquickjs::Function = scope.globals().get("__ljos_isGroup").ok()?;
        if !is_group.call::<_, bool>((scope.restore(r).ok()?,)).ok()? {
            return None;
        }
        if let Ok(JsValue::Object(qt)) = scope.get_field(r, "__ljosSelf") {
            return Some(u64_to_obj(qt));
        }
        let JsValue::Object(owner) = scope.get_field(r, "__ljosGroupOf").ok()? else {
            return None;
        };
        let JsValue::String(prefix) = scope.get_field(r, "__ljosGroupPrefix").ok()? else {
            return None;
        };
        self.group_object(u64_to_obj(owner), prefix.strip_suffix('.')?)
    }

    /// The object of the group `name` of `owner`, made on first use. `None`
    /// where the group is a value, and for what is no group.
    fn group_object(&self, owner: ObjectId, name: &str) -> Option<ObjectId> {
        let owner = self.reload_forwarded(owner).map_or(owner, |(new, _)| new);
        let meta = self.group_type(&self.meta_of(owner)?, name)?;
        let key = meta.type_id();
        {
            let store = self.inner.store.borrow();
            let attached = &store.objects.get(owner)?.attached;
            if let Some((_, made)) = attached.iter().find(|(k, _)| *k == key) {
                return Some(*made);
            }
        }
        let of = self.meta_of(owner)?;
        let members: Vec<(PropIndex, PropIndex)> = meta
            .properties
            .iter()
            .enumerate()
            .skip(meta.property_offset as usize)
            .filter_map(|(i, p)| {
                let member = of.property_index(&alloc::format!("{name}.{}", p.name))?;
                Some((PropIndex(i as u32), member))
            })
            .collect();
        // As what a type attaches: made while a binding reads the group.
        let _own = self
            .graph()
            .binding_evaluating()
            .then(|| self.own_queue(self.changes_so_far()));
        let native = GroupObject {
            object: QtObject::default(),
            group: Atom::intern(name),
        };
        let made = self
            .create_with(meta, Box::new(native), Some(owner))
            .and_then(|made| {
                let aliased = members.into_iter().try_for_each(|(alias, member)| {
                    self.set_alias(made, alias, owner, Some(member))
                });
                // The owner has it already: one that is not whole goes.
                match aliased {
                    Ok(()) => self.complete_made(made),
                    Err(e) => {
                        self.destroy_now(made);
                        Err(e)
                    }
                }
            });
        let made = match made {
            Ok(made) => made,
            Err(e) => {
                self.warn(e.to_string());
                return None;
            }
        };
        self.inner
            .store
            .borrow_mut()
            .objects
            .get_mut(owner)?
            .attached
            .push((key, made));
        Some(made)
    }

    /// The description of the object of the group `name` of an object of
    /// the type `of`. It is the native type's that has the group: one for
    /// all the types a file declares over it.
    fn group_type(&self, of: &MetaRef, name: &str) -> Option<MetaRef> {
        let mut native = of;
        while native.declared.is_some() {
            native = native.base.as_ref()?;
        }
        let at = native.property_index(name)?;
        let types = self.extension::<GroupTypes>();
        let key = (native.type_id().0, at);
        if let Some(found) = types.made.borrow().get(&key) {
            return Some(found.meta.clone());
        }
        let meta = described(native, at, name)?;
        let made = GroupType {
            _of: native.clone(),
            meta: meta.clone(),
        };
        types.made.borrow_mut().insert(key, made);
        Some(meta)
    }

    /// The object that has the group `obj` is, and the group's name;
    /// `None` for an object that is no group's.
    pub(crate) fn group_of(&self, obj: ObjectId) -> Option<(ObjectId, Atom)> {
        if !self.inherits(obj, GroupObject::static_meta()) {
            return None;
        }
        let name = self.with::<GroupObject, _>(obj, |g| g.group.clone()).ok()?;
        Some((self.owner(obj)?, name))
    }

    /// What a script has for the group `obj` is: the object `rect.border`
    /// reads. `None` for an object that is no group's.
    pub(crate) fn group_face(&self, scope: &Scope<'_>, obj: ObjectId) -> Option<JsRef> {
        let (owner, name) = self.group_of(obj)?;
        match crate::js::group_proxy(scope, self, owner, &name) {
            Ok(JsValue::Handle(r)) => Some(r),
            _ => None,
        }
    }

    /// The address `obj` prints: a group's is its own, as a script prints
    /// it.
    pub(crate) fn printed_address(&self, obj: ObjectId) -> u64 {
        self.group_of(obj)
            .and_then(|(owner, name)| {
                let at = self.meta_of(owner)?.property_index(&name)?;
                Some(group_address(owner, at))
            })
            .unwrap_or_else(|| obj_to_u64(obj))
    }

    /// The class of the group the script's object `r` is, of one that is a
    /// value too, as Qt's engine names it. `None` for any other object.
    pub(crate) fn group_class_of(scope: &Scope<'_>, r: &JsRef) -> Option<GroupClass> {
        let v = scope.restore(r).ok()?;
        let is = |asked: &str| {
            let asked: rquickjs::Result<rquickjs::Function> = scope.globals().get(asked);
            asked
                .and_then(|f| f.call::<_, bool>((v.clone(),)))
                .unwrap_or(false)
        };
        let is_object = is("__ljos_isGroup");
        if !is_object && !is("__ljos_isValueGroup") {
            return None;
        }
        // It prints its class, then its members or its address.
        let printed = scope.display(&JsValue::Handle(r.clone()));
        let (name, _) = printed.split_once('(')?;
        Some(GroupClass {
            name: name.to_owned(),
            is_object,
        })
    }
}

/// The class of a group, in the words of an error about it.
pub(crate) struct GroupClass {
    /// As the group prints it (`QQuickPen`).
    pub(crate) name: String,
    /// Whether the group is an object (`rect.border`), or a value
    /// (`button.icon`).
    pub(crate) is_object: bool,
}

/// The address the group at `at` of `owner` prints, which no two groups of
/// an object share.
pub(crate) fn group_address(owner: ObjectId, at: PropIndex) -> u64 {
    obj_to_u64(owner) ^ ((u64::from(at.0) + 1) << 48)
}

/// The class an object of `meta` prints as when it is a group's.
pub(crate) fn printed_as_group(meta: &MetaObject) -> Option<String> {
    meta.inherits(GroupObject::static_meta())
        .then(|| group_class(&meta.name))
}

/// Whether what goes to a `ty` is an object, or a list of objects.
pub(crate) fn takes_objects(ty: &TypeTag) -> bool {
    match ty {
        TypeTag::Object(_) | TypeTag::List(None) => true,
        TypeTag::List(Some(of)) => matches!(TypeTag::parse(of), TypeTag::Object(_)),
        _ => false,
    }
}

/// Describes the group `name`, at `at` of the type `of`: a type for each
/// the group's own is built on, by its name, so that a group of the type
/// `Pinch` is a `Pinch`, and on the last an alias for each member.
fn described(of: &MetaRef, at: PropIndex, name: &str) -> Option<MetaRef> {
    let root = of.property(at)?;
    if !root.flags.contains(PropertyFlags::GROUP) || of.is_value_group(name) {
        return None;
    }
    let class = match &root.ty {
        TypeTag::Group(class) => class.as_str(),
        _ => name,
    };
    let members = || {
        of.properties.iter().enumerate().filter_map(|(i, p)| {
            let member = p.name.strip_prefix(name)?.strip_prefix('.')?;
            Some((PropIndex(i as u32), member, p.access))
        })
    };
    let own = members().find_map(|(_, _, access)| match access {
        PropertyAccess::Group { meta, .. } if meta.is_called(class) => Some(meta),
        _ => None,
    });
    let mut base = MetaRef::Static(GroupObject::static_meta());
    let levels: Vec<&MetaObject> = own
        .into_iter()
        .flat_map(MetaObject::chain)
        .filter(|m| !m.is_called("QtObject"))
        .collect();
    // The first is the group's own, described last.
    for level in levels.iter().skip(1).rev() {
        base = level_over(base, &level.name, level.module.as_ref())
            .uncreatable()
            .build_shared();
    }
    let module = levels.first().and_then(|m| m.module.as_ref());
    let mut last = level_over(base, class, module);
    for (i, member, _) in members() {
        // A group's own group ("disabled.window") is told of by itself, and
        // the object has its name already.
        if member.contains('.') || member == "objectName" {
            continue;
        }
        let signal = of
            .group_signals(name)
            .find(|(_, s)| s.group_member() == Some(i));
        last = last.property(member, TypeTag::Var, PropertyFlags::ALIAS, signal.is_some());
        if let Some((signal, _)) = signal {
            last = last.change_signal(&signal);
        }
    }
    Some(last.uncreatable().build_shared())
}

fn level_over(base: MetaRef, name: &str, module: Option<&Atom>) -> MetaBuilder {
    let level = MetaBuilder::new(name);
    match module {
        Some(module) => level.module(module).base(base),
        None => level.base(base),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::value::Value;

    #[derive(Debug, Default, LjosObject)]
    #[ljos(name = "PenGroup", uncreatable)]
    struct Pen {
        #[ljos(notify)]
        wide: f64,
        plain: f64,
    }

    #[derive(Debug, Default, LjosObject)]
    #[ljos(module = "Test", name = "Penned")]
    struct Penned {
        #[ljos(notify)]
        first: f64,
        #[ljos(group)]
        pen: Pen,
    }

    #[test]
    fn a_groups_object_is_made_once_and_goes_with_its_owner() {
        let e = Engine::new();
        let owner = e.create_native(Penned::default(), None).unwrap();
        assert_eq!(e.group_object(owner, "first"), None);
        let pen = e.group_object(owner, "pen").unwrap();
        assert_eq!(e.group_object(owner, "pen"), Some(pen));
        assert_eq!(e.group_of(pen), Some((owner, Atom::intern("pen"))));
        assert_eq!(e.group_of(owner), None);

        let other = e.create_native(Penned::default(), None).unwrap();
        let others = e.group_object(other, "pen").unwrap();
        let (a, b) = (e.meta_of(pen).unwrap(), e.meta_of(others).unwrap());
        assert!(MetaRef::ptr_eq(&a, &b));
        assert!(a.inherits_name("PenGroup") && a.inherits_name("QtObject"));

        assert!(e.destroy_now(owner));
        assert!(!e.is_alive(pen));
        assert!(e.is_alive(others));
    }

    #[test]
    fn a_groups_object_reads_and_writes_the_members() {
        let e = Engine::new();
        let owner = e.create_native(Penned::default(), None).unwrap();
        let pen = e.group_object(owner, "pen").unwrap();
        let meta = e.meta_of(pen).unwrap();
        let wide = meta.property_index("wide").unwrap();
        e.write(pen, wide, Value::Real(4.0), crate::WriteKind::Imperative)
            .unwrap();
        assert!(
            e.read_by_name(owner, "pen.wide")
                .strict_equals(&Value::Real(4.0))
        );
        assert!(e.read(pen, wide).strict_equals(&Value::Real(4.0)));
        // A member that tells nobody of a change has no signal here either.
        assert!(meta.signal_index("wideChanged").is_some());
        assert!(meta.signal_index("plainChanged").is_none());
    }
}
