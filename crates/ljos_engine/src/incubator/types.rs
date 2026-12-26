//! A QML type written as a value in a script (`Text.AlignLeft`,
//! `item instanceof Rectangle`).
//!
//! What stands for the type is one object for the engine: its enums as
//! members, and `Symbol.hasInstance`, so that `instanceof` asks whether an
//! object's type is this one or derives from it, as Qt answers.

use alloc::format;
use alloc::string::String;
use alloc::string::ToString;
use alloc::vec::Vec;
use core::cell::RefCell;

use ljos_js::{JsRef, JsValue, Scope};

use crate::collections::FxHashMap;

use crate::atom::Atom;
use crate::engine::Engine;
use crate::ids::ObjectId;
use crate::meta::{MetaObject, MetaRef};

/// The name `__ljos_typeStatics` knows `meta` by: `module.name`.
fn face_name(meta: &MetaRef) -> String {
    match &meta.module {
        Some(module) => format!("{module}.{}", meta.name),
        None => meta.name.to_string(),
    }
}

/// Each type a script was given, with what stands for it there. The index
/// is the number `__ljos_instanceOf` is asked with.
#[derive(Default)]
pub(crate) struct TypeFaces {
    /// The face of each type a file of Qt's QML is given: its enums, and
    /// none of Ljós's homes for what was `Qt`'s. Beside it, which homes the
    /// type has in a file of Ljós's API: none, ones every file shares, or
    /// ones that read an address from the file that asks.
    faces: RefCell<Vec<(MetaRef, JsRef, Homes)>>,
    /// The face of such a type in a file of Ljós's API, by its index and,
    /// for a type with members that read an address, the file.
    ljos: RefCell<FxHashMap<(usize, Option<Atom>), JsRef>>,
}

/// Puts `Symbol.hasInstance` on the enums of a type, and the name it prints
/// by. A type lists nothing, as on Qt, and neither does an enum of it: its
/// keys are read by name. In a file of Ljós's API it lists nothing either: a
/// type is one thing whichever file names it, and a list of its keys would
/// have those of every enum of it together, each beside the enums
/// themselves. What stands for a type is one object
/// for every script that names it, so it is frozen: a script that writes
/// `ListView["Contain"]` changes no other's. In a file of Ljós's API, a type
/// `__ljos_typeStatics` names by `module.name` also gets those members, its
/// homes for what was `Qt`'s (docs/DIALECT.md §4.3.1): `Locale.current`,
/// `Font.of`. One `__ljos_typeStaticsAt` names gets, in each such file,
/// members made with that file's address: `Component.load`, which reads a
/// relative address from the file whose script asks, as
/// `Qt.createComponent` does. A file of Qt's QML has `Qt`, and none of them.
/// `__ljos_as` is what the compiler writes for a cast (`value as Type`).
pub(crate) const TYPE_FACES: &str = r#"
{
  const unlisted = (o) => {
    for (const key of Object.keys(o)) Object.defineProperty(o, key, { enumerable: false });
  };
  const named = (enums, index, root, title) => {
    // A scoped enum (`Text.HAlignment.AlignRight`) is an object of its own.
    for (const value of Object.values(enums)) {
      unlisted(value);
      Object.freeze(value);
    }
    if (title !== undefined) {
      unlisted(enums);
      Object.defineProperty(enums, "toString", { value: () => title });
    }
    return Object.defineProperty(enums, Symbol.hasInstance, {
      // A group (`rect.border`) is an object of its own to a script, though the
      // engine keeps its members with the object that has it (js.rs).
      value: (v) => {
        // An array is no object of the engine's, and it would go there as a
        // copy of all it holds, however often it holds the same array.
        try { if (Array.isArray(v)) return false; } catch { return false; }
        return __ljos_instanceOf(v, index) || (root && __ljos_isGroup(v));
      },
    });
  };
  globalThis.__ljos_typeFace = (enums, index, root, title) =>
    Object.freeze(named(enums, index, root, title));
  globalThis.__ljos_typeFaceAt = (enums, index, root, title, name, url) => {
    const face = named(enums, index, root, title);
    const put = (statics) => {
      for (const [key, d] of Object.entries(Object.getOwnPropertyDescriptors(statics ?? {})))
        Object.defineProperty(face, key, { ...d, enumerable: false });
    };
    put(globalThis.__ljos_typeStatics?.[name]);
    if (url !== undefined) put(globalThis.__ljos_typeStaticsAt?.[name]?.(url));
    return Object.freeze(face);
  };
}
// Qt 6.11: `value as Type` is null where the value is not of the type, where
// it is no object, and where what stands for the type is none. A singleton
// type stands for its one object. A value type has a cast of its own
// (value_casts.rs), which `__ljos_casting` gives it.
{
  const casts = new WeakMap();
  globalThis.__ljos_casting = (type, cast) => { casts.set(type, cast); };
  globalThis.__ljos_as = (value, type) => {
    const cast = casts.get(type);
    if (cast !== undefined) return cast(value);
    if (value === null || (typeof value !== "object" && typeof value !== "function")) return null;
    try {
      if (value === type) return Object.hasOwn(type, Symbol.hasInstance) ? null : value;
      return value instanceof type ? value : null;
    } catch {
      return null;
    }
  };
}
"#;

impl Engine {
    /// What stands for `meta` in a script of the file at `at`, or of no
    /// file; `ljos` for a file of Ljós's API, which reads the type's homes
    /// for what was `Qt`'s off it.
    pub(crate) fn type_face(
        &self,
        s: &Scope<'_>,
        meta: &MetaRef,
        at: Option<&Atom>,
        ljos: bool,
    ) -> JsValue {
        let all = self.extension::<TypeFaces>();
        let found = all
            .faces
            .borrow()
            .iter()
            .position(|(m, _, _)| MetaRef::ptr_eq(m, meta));
        let index = match found {
            Some(index) => index,
            None => match self.shared_type_face(s, meta) {
                Some(index) => index,
                None => return super::singletons::enum_keys(meta),
            },
        };
        let (face, homes) = {
            let faces = all.faces.borrow();
            (faces[index].1.clone(), faces[index].2)
        };
        if !ljos || homes == Homes::None {
            return JsValue::Handle(face);
        }
        let name = face_name(meta);
        let url = at.filter(|_| homes == Homes::PerFile).cloned();
        let key = (index, url.clone());
        if let Some(face) = all.ljos.borrow().get(&key) {
            return JsValue::Handle(face.clone());
        }
        let made = (|| {
            let make: ljos_js::rquickjs::Function = s.ctx().globals().get("__ljos_typeFaceAt")?;
            let enums = super::singletons::enum_keys(meta);
            let url = url.as_ref().map(ToString::to_string);
            let value: ljos_js::rquickjs::Value = make.call((
                s.to_value(&enums)?,
                index,
                is_root(meta),
                title(meta),
                name,
                url,
            ))?;
            Ok::<_, ljos_js::rquickjs::Error>(s.keep(value))
        })();
        match made {
            Ok(made) => {
                all.ljos.borrow_mut().insert(key, made.clone());
                JsValue::Handle(made)
            }
            Err(_) => JsValue::Handle(face),
        }
    }

    /// Whether a file of Ljós's API reads more of `meta` than its keys: its
    /// homes for what was `Qt`'s.
    pub(super) fn has_homes(&self, s: &Scope<'_>, meta: &MetaRef) -> bool {
        let all = self.extension::<TypeFaces>();
        let found = all
            .faces
            .borrow()
            .iter()
            .position(|(m, _, _)| MetaRef::ptr_eq(m, meta));
        found
            .or_else(|| self.shared_type_face(s, meta))
            .is_some_and(|index| all.faces.borrow()[index].2 != Homes::None)
    }

    /// Makes the face of `meta` every file of Qt's QML shares, and gives
    /// its index.
    fn shared_type_face(&self, s: &Scope<'_>, meta: &MetaRef) -> Option<usize> {
        let all = self.extension::<TypeFaces>();
        let enums = super::singletons::enum_keys(meta);
        let index = all.faces.borrow().len();
        let name = face_name(meta);
        let made = (|| {
            let globals = s.ctx().globals();
            let make: ljos_js::rquickjs::Function = globals.get("__ljos_typeFace")?;
            let homes = if names(s, "__ljos_typeStaticsAt", &name) {
                Homes::PerFile
            } else if names(s, "__ljos_typeStatics", &name) {
                Homes::Shared
            } else {
                Homes::None
            };
            let value: ljos_js::rquickjs::Value =
                make.call((s.to_value(&enums)?, index, is_root(meta), title(meta)))?;
            Ok::<_, ljos_js::rquickjs::Error>((s.keep(value), homes))
        })();
        let (face, homes) = made.ok()?;
        all.faces.borrow_mut().push((meta.clone(), face, homes));
        Some(index)
    }

    /// `__ljos_instanceOf(value, index)`, where `value` is the object `o`:
    /// whether its type is the one at `index`, or derives from it. Every
    /// object is a `QtObject`, what a type attaches (`item.Keys`) too, whose
    /// type names no base. A group (`area.pinch`) is one of its type by the
    /// type's name: its object has a description of its own.
    pub(crate) fn instance_of(&self, o: ObjectId, index: usize) -> bool {
        let all = self.extension::<TypeFaces>();
        let faces = all.faces.borrow();
        let Some((ty, _, _)) = faces.get(index) else {
            return false;
        };
        self.meta_of(o).is_some_and(|meta| {
            is_root(ty)
                || meta.inherits(ty)
                || (self.group_of(o).is_some() && meta.inherits_name(&ty.name))
        })
    }
}

/// What `meta` prints as: `QtQuick/Text`, or the name alone of a type a
/// file declares, which is of no module. None for the two that are
/// singletons on Qt 6.12.1, objects that list their members and print a
/// class: each keeps listing its keys here.
fn title(meta: &MetaRef) -> Option<String> {
    let Some(module) = &meta.module else {
        return Some(meta.name.to_string());
    };
    let object = meta.is_called("Easing") || meta.is_called("Calendar");
    (!object).then(|| format!("{module}/{}", meta.name))
}

/// Whether `meta` is `QtObject`, which every object is one of.
fn is_root(meta: &MetaObject) -> bool {
    meta.module.as_ref().is_some_and(|m| **m == *"QtQml") && meta.is_called("QtObject")
}

/// Whether the global table `table` has members of the type `name`.
fn names(s: &Scope<'_>, table: &str, name: &str) -> bool {
    s.ctx()
        .globals()
        .get::<_, Option<ljos_js::rquickjs::Object>>(table)
        .ok()
        .flatten()
        .is_some_and(|at| at.contains_key(name).unwrap_or(false))
}

/// What a type has of Ljós's homes for what was `Qt`'s.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Homes {
    None,
    /// The same in every file (`Locale.current`).
    Shared,
    /// Some read an address from the file that asks (`Component.load`).
    PerFile,
}
