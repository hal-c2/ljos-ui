//! What a script reaches by the name of a type that is more than the
//! type's keys: an object a type attached (`ListView.view`), a
//! singleton (`Theme.base`), and the types and scripts behind the name of
//! an import (`Q[type]`).
//!
//! `ListView["view"]` and `ListView["Contain"]` read one name, so what the
//! name stands for has both: the object, and behind its own members the
//! keys of the type ([`HostObjects::named_type`](ljos_js::HostObjects)).
//! The compiler reads `ListView.Contain` as the number it is, and nothing
//! here is asked for it.

use alloc::format;
use alloc::rc::{Rc, Weak};
use alloc::vec::Vec;
use core::cell::{Cell, RefCell};

use ljos_ir::{ImportSource, NamedScript, NamedType, NamedTypeKind, TypeRef};
use ljos_js::{JsRef, JsValue, Scope, rquickjs};

use super::Instance;
use crate::atom::Atom;
use crate::collections::FxHashMap;
use crate::engine::Engine;
use crate::ids::{ContextId, ObjectId};
use crate::js::WrittenIn;
use crate::loader::LoadedFile;
use crate::meta::{AttachedTypeId, MetaRef};
use crate::object::ObjectFlags;
use crate::value::Value;

/// The types objects are named by. The index of one is the number the
/// script host knows it by. Beside a type that a file of Ljós's API reads
/// more than keys of (`Component.load`), the file.
#[derive(Default)]
pub(crate) struct NamedTypes {
    types: RefCell<Vec<(MetaRef, Option<Atom>)>>,
    /// The type that attached an object, by the key the object is kept
    /// under.
    attachers: RefCell<FxHashMap<AttachedTypeId, MetaRef>>,
}

impl NamedTypes {
    /// `attacher` attached an object under `key`.
    pub(crate) fn attached(&self, key: AttachedTypeId, attacher: &MetaRef) {
        let mut attachers = self.attachers.borrow_mut();
        if !attachers.contains_key(&key)
            && let Some(ty) = at(attacher, key)
        {
            attachers.insert(key, ty);
        }
    }

    fn index(&self, meta: &MetaRef, file: Option<&Atom>) -> u32 {
        let mut types = self.types.borrow_mut();
        let found = types
            .iter()
            .position(|(m, f)| MetaRef::ptr_eq(m, meta) && f.as_ref() == file);
        let index = found.unwrap_or_else(|| {
            types.push((meta.clone(), file.cloned()));
            types.len() - 1
        });
        index as u32
    }
}

/// `meta` or the base of it whose identity is `key`.
fn at(meta: &MetaRef, key: AttachedTypeId) -> Option<MetaRef> {
    core::iter::successors(Some(meta), |m| m.base.as_ref())
        .find(|m| m.type_id() == key)
        .cloned()
}

/// The name of an import as one object reads it: the object, and the number
/// of the import's [`Table`].
type Space = (Option<ObjectId>, u32);

/// What scripts hold by names of types, until the object it is for goes.
#[derive(Default)]
pub(crate) struct NamedValues {
    /// The wrappers of attached objects that go by another type than the
    /// one that attached them.
    wrappers: RefCell<FxHashMap<(ObjectId, u32), JsRef>>,
    /// The types behind the name of an import, as each object reads them.
    spaces: RefCell<FxHashMap<Space, (u32, JsRef)>>,
    /// Where the types behind a name are read from, by the number a script
    /// asks with.
    readers: RefCell<FxHashMap<u32, Reader>>,
    given: Cell<u32>,
    tables: RefCell<Vec<Table>>,
}

/// Who reads the types behind a name.
#[derive(Clone, Copy)]
struct Reader {
    object: Option<ObjectId>,
    context: ContextId,
    /// The context of the file's own component, whose scripts the delegates
    /// and templates of it share.
    root: ContextId,
}

/// The types and scripts behind the name of one import of a file.
struct Table {
    file: Weak<LoadedFile>,
    alias: ljos_ir::Text,
    types: Rc<[NamedType]>,
    scripts: Rc<[NamedScript]>,
}

impl NamedValues {
    pub(crate) fn forget(&self, objects: &[ObjectId]) {
        if !self.wrappers.borrow().is_empty() {
            self.wrappers
                .borrow_mut()
                .retain(|(o, _), _| !objects.contains(o));
        }
        if self.spaces.borrow().is_empty() {
            return;
        }
        let mut readers = self.readers.borrow_mut();
        self.spaces.borrow_mut().retain(|(o, _), (reader, _)| {
            let stays = o.is_none_or(|o| !objects.contains(&o));
            if !stays {
                readers.remove(reader);
            }
            stays
        });
    }

    /// The number of the table of what `file` imports as `alias`: one with
    /// what the compiler knew there, or an empty one for a script that reads
    /// names it did not.
    fn table(
        &self,
        file: &Rc<LoadedFile>,
        alias: &str,
        types: &[NamedType],
        scripts: &[NamedScript],
    ) -> u32 {
        let mut tables = self.tables.borrow_mut();
        let found = tables.iter().position(|t| {
            core::ptr::eq(t.file.as_ptr(), Rc::as_ptr(file))
                && t.alias == alias
                && (t.types.is_empty() && t.scripts.is_empty())
                    == (types.is_empty() && scripts.is_empty())
        });
        let index = found.unwrap_or_else(|| {
            // A file a reload replaced is asked for no more; its number
            // stays its own, since a script may still hold it.
            for t in tables.iter_mut().filter(|t| t.file.strong_count() == 0) {
                t.types = Rc::from([]);
                t.scripts = Rc::from([]);
            }
            tables.push(Table {
                file: Rc::downgrade(file),
                alias: alias.into(),
                types: types.into(),
                scripts: scripts.into(),
            });
            tables.len() - 1
        });
        index as u32
    }
}

/// The types behind the name of an import, for a script that reads one by
/// a name it worked out or keeps the import's name itself: each is looked
/// up when it is read. A frozen object stands behind it, so nothing is
/// written to it and it still has what any object has (`toString`).
pub(crate) const NAMED_TYPES: &str = r#"
globalThis.__ljos_types = (table, reader) => new Proxy(Object.freeze({}), {
  get: (none, name) => (typeof name === "string"
    ? __ljos_typeIn(table, reader, name) : undefined) ?? none[name],
  has: (none, name) =>
    (typeof name === "string" && __ljos_hasTypeIn(table, name)) || name in none,
});
"#;

impl Engine {
    /// The type a script names `obj` by, by its number: the one that
    /// attached it, or a singleton's own.
    pub(crate) fn named_type(&self, obj: ObjectId) -> Option<u32> {
        let named = self.extension::<NamedTypes>();
        let meta = {
            let store = self.inner.store.borrow();
            let h = store.objects.get(obj)?;
            if h.flags.contains(ObjectFlags::SINGLETON) {
                h.meta.clone()
            } else {
                let owner = store.objects.get(h.owner?)?;
                let (key, _) = owner.attached.iter().find(|(_, a)| *a == obj)?;
                named.attachers.borrow().get(key)?.clone()
            }
        };
        Some(named.index(&meta, None))
    }

    /// What stands for the type numbered `ty` ([`Engine::named_type`]) in a
    /// script.
    pub(crate) fn type_statics(&self, s: &Scope<'_>, ty: u32) -> Option<JsRef> {
        let named = self.extension::<NamedTypes>();
        let (meta, file) = named.types.borrow().get(ty as usize)?.clone();
        match self.type_face(s, &meta, file.as_ref(), file.is_some()) {
            JsValue::Handle(face) => Some(face),
            _ => None,
        }
    }

    /// `obj` is the object a singleton type is.
    pub(crate) fn mark_singleton(&self, obj: ObjectId) {
        if let Some(h) = self.inner.store.borrow_mut().objects.get_mut(obj) {
            h.flags |= ObjectFlags::SINGLETON;
        }
    }

    /// What `meta` attached, `attached`, as a script that wrote the name of
    /// `meta` has it. A type made from one that attaches names the same
    /// object, and may have keys that one does not: the object goes by both
    /// names then. So it does in `file`, one of Ljós's API, where the type
    /// has members beside its keys (`Component.load`).
    pub(crate) fn attached_js(
        &self,
        s: &Scope<'_>,
        meta: &MetaRef,
        attached: ObjectId,
        file: &LoadedFile,
    ) -> JsValue {
        let whole = || self.to_js(&Value::Object(attached));
        let homes = (file.is_ljos_ui() && self.has_homes(s, meta)).then_some(&file.url);
        if homes.is_none() && !adds_keys(meta) {
            return whole();
        }
        let Some(js) = self.inner.js.borrow().clone() else {
            return whole();
        };
        let key = (attached, self.extension::<NamedTypes>().index(meta, homes));
        if let Some(held) = js.named.wrappers.borrow().get(&key) {
            return JsValue::Handle(held.clone());
        }
        let Ok(made) = s.named_wrapper(crate::js::obj_to_u64(attached), key.1) else {
            return whole();
        };
        js.named.wrappers.borrow_mut().insert(key, made.clone());
        JsValue::Handle(made)
    }

    /// The types and scripts `inst`'s file imports as `alias`, as the object
    /// `object` reads them: `types`, `scripts`, and the singletons the
    /// compiler did not know.
    pub(crate) fn types_behind(
        &self,
        s: &Scope<'_>,
        inst: &Instance,
        alias: &str,
        object: Option<ObjectId>,
        types: &[NamedType],
        scripts: &[NamedScript],
    ) -> JsValue {
        let Some(js) = self.inner.js.borrow().clone() else {
            return JsValue::Undefined;
        };
        let table = js.named.table(&inst.file, alias, types, scripts);
        if let Some((_, held)) = js.named.spaces.borrow().get(&(object, table)) {
            return JsValue::Handle(held.clone());
        }
        let reader = js.named.given.get();
        js.named.given.set(reader + 1);
        let made = s
            .globals()
            .get::<_, rquickjs::Function>("__ljos_types")
            .and_then(|f| f.call::<_, rquickjs::Value>((table, reader)));
        let Ok(made) = made else {
            return JsValue::Undefined;
        };
        let made = s.keep(made);
        let mut root = inst;
        while let Some(outer) = root.outer.as_deref() {
            root = outer;
        }
        // Kept on purpose where `object` is `None`: a script module's types
        // are no object's and last as long as the module, so no object's end
        // takes the entry away. There is at most one per table (`spaces`).
        js.named.readers.borrow_mut().insert(
            reader,
            Reader {
                object,
                context: inst.context,
                root: root.context,
            },
        );
        js.named
            .spaces
            .borrow_mut()
            .insert((object, table), (reader, made.clone()));
        JsValue::Handle(made)
    }

    /// `__ljos_hasTypeIn(table, name)`: whether the import has a type or a
    /// script of that name.
    pub(crate) fn has_type_in(&self, s: &Scope<'_>, table: u32, name: &str) -> bool {
        if self.script_listed(table, name).is_some() || self.type_in(table, name).is_some() {
            return true;
        }
        self.import_of(table).is_some_and(|(file, alias)| {
            self.import_member_js(s, &file, &file.url, &alias, name)
                .is_some()
                || self.unlisted_singleton(&file, &alias, name).is_some()
        })
    }

    /// The file whose import the table is of, and what the import is named.
    fn import_of(&self, table: u32) -> Option<(Rc<LoadedFile>, ljos_ir::Text)> {
        let js = self.inner.js.borrow().clone()?;
        let tables = js.named.tables.borrow();
        let table = tables.get(table as usize)?;
        Some((table.file.upgrade()?, table.alias.clone()))
    }

    /// What the import `alias` of `file` has under `name` that is no type,
    /// for a script at `url`: `Qt`, or a function of `Ljos.Core`'s.
    pub(super) fn import_member_js(
        &self,
        s: &Scope<'_>,
        file: &LoadedFile,
        url: &str,
        alias: &str,
        name: &str,
    ) -> Option<JsValue> {
        let of = |has: fn(&ImportSource) -> bool| {
            let mut imports = file.ir.imports.iter();
            imports.any(|i| i.alias.as_deref() == Some(alias) && has(&i.source))
        };
        let qt = || {
            let of = s.globals().get::<_, rquickjs::Function>("__ljos_qt")?;
            of.call::<_, rquickjs::Object>((url,))
        };
        let found = match name {
            "Qt" if !file.is_ljos_ui() && of(ImportSource::has_qt_object) => {
                qt().map(rquickjs::Object::into_value)
            }
            // What translates is lowered where it is called, so nothing
            // reads it through the name of its module.
            "Qt" | "t" | "msg" | "plural" | "select" | "selectOrdinal" => return None,
            _ if !of(|from| matches!(from, ImportSource::Module(uri) if uri == "Ljos.Core")) => {
                return None;
            }
            // It resolves against the file that reads it.
            "url" => qt().and_then(|qt| qt.get("resolvedUrl")),
            _ => {
                let found = super::core(s, name);
                return (!matches!(found, JsValue::Undefined)).then_some(found);
            }
        };
        s.from_value(&found.ok()?).ok()
    }

    /// The singleton `name` of what `file` imports as `alias`, in a module
    /// the compiler did not know: what [`Engine::singleton_named`] is for a
    /// bare name.
    pub(super) fn unlisted_singleton(
        &self,
        file: &LoadedFile,
        alias: &str,
        name: &str,
    ) -> Option<TypeRef> {
        self.imported_singleton(&file.ir, &format!("{alias}.{name}"))
    }

    /// What the type `name` attaches to `obj`, where the script `script` has
    /// a type of that name in scope that attaches: `item[key]`, which the
    /// compiler cannot read as the `item.Layout` it stands for. The scope is
    /// that of the file the script is written in, or for a script file the
    /// one of a file that imports it, as Qt has it.
    ///
    /// Qt gives any type in scope this way, and what an import is named.
    /// Those have a name of their own to be read by, so only what is the
    /// object's is given here. A component of the project's by the name of
    /// a type that attaches is not known to the running program
    /// ([`Engine::selected_native`]).
    pub(crate) fn attached_in_scope(
        &self,
        obj: ObjectId,
        name: &str,
        script: &str,
    ) -> Option<ObjectId> {
        // Most names are no type's at all.
        self.lookup_type_any(name)?;
        // What a type attached, and a singleton, have the type's keys.
        if self.named_type(obj).is_some() {
            return None;
        }
        let js = self.inner.js.borrow().clone()?;
        let written = js.lines.borrow().written_in(script)?;
        let meta = match written {
            WrittenIn::Qml(file) | WrittenIn::Text(file) => {
                self.selected_native(&file, None, name)?
            }
            WrittenIn::Script(url, _) => self
                .importers_of(&url, ljos_ir::Script::sees_its_importer)
                .iter()
                .find_map(|file| self.selected_native(&file.ir, None, name))?,
        };
        self.attached_by_type(obj, &meta)
    }

    /// The file of the table and the path of the script it has as `name`.
    fn script_listed(&self, table: u32, name: &str) -> Option<(Rc<LoadedFile>, ljos_ir::Text)> {
        let js = self.inner.js.borrow().clone()?;
        let tables = js.named.tables.borrow();
        let table = tables.get(table as usize)?;
        let at = table
            .scripts
            .binary_search_by(|t| t.name.as_str().cmp(name))
            .ok()?;
        Some((table.file.upgrade()?, table.scripts[at].path.clone()))
    }

    fn type_in(&self, table: u32, name: &str) -> Option<(Rc<LoadedFile>, Rc<[NamedType]>, usize)> {
        let js = self.inner.js.borrow().clone()?;
        let tables = js.named.tables.borrow();
        let table = tables.get(table as usize)?;
        let at = table
            .types
            .binary_search_by(|t| t.name.as_str().cmp(name))
            .ok()?;
        Some((table.file.upgrade()?, table.types.clone(), at))
    }

    /// `__ljos_typeIn(table, reader, name)`: the type or script as its bare
    /// name gives it where the script is written, or `undefined` for a name
    /// the import does not have. Once the object that read the import's name
    /// is gone nothing is attached to it, and the type is its keys; a script
    /// it had not made is made for nobody.
    pub(crate) fn named_type_js(
        &self,
        s: &Scope<'_>,
        table: u32,
        reader: u32,
        name: &str,
    ) -> JsValue {
        let reader = self
            .inner
            .js
            .borrow()
            .as_ref()
            .and_then(|js| js.named.readers.borrow().get(&reader).copied());
        if let Some((file, path)) = self.script_listed(table, name) {
            return match reader {
                Some(reader) => self.script_in(s, &file, reader.root, &path),
                None => JsValue::Undefined,
            };
        }
        let singleton =
            |ty: &TypeRef| self.singleton_js(self.singleton_handle(ty, reader.map(|r| r.context)));
        let Some((file, types, at)) = self.type_in(table, name) else {
            let Some((file, alias)) = self.import_of(table) else {
                return JsValue::Undefined;
            };
            return self
                .import_member_js(s, &file, &file.url, &alias, name)
                .or_else(|| Some(singleton(&self.unlisted_singleton(&file, &alias, name)?)))
                .unwrap_or(JsValue::Undefined);
        };
        let NamedType { ty, kind, .. } = &types[at];
        if *kind == NamedTypeKind::Singleton {
            return singleton(ty);
        }
        let Ok(meta) = self.type_meta(&file, ty) else {
            return JsValue::Undefined;
        };
        let attached = (*kind == NamedTypeKind::Attached)
            .then(|| self.attached_object(reader?.object?, &meta).ok())
            .flatten();
        match attached {
            Some(attached) => self.attached_js(s, &meta, attached, &file),
            None => self.type_face(s, &meta, Some(&file.url), file.is_ljos_ui()),
        }
    }
}

/// Whether a type has keys that the type it attaches by does not.
pub(super) fn adds_keys(meta: &MetaRef) -> bool {
    meta.class::<AddsKeys>(find_added).0
}

#[derive(Clone, Copy)]
struct AddsKeys(bool);

fn find_added(meta: &crate::meta::MetaObject) -> AddsKeys {
    AddsKeys(meta.attacher().is_some_and(|by| {
        !core::ptr::eq(by, meta)
            && meta.enums.iter().any(|e| {
                !by.enums
                    .iter()
                    .any(|b| b.name == e.name && b.keys == e.keys)
            })
    }))
}
