//! What a script reaches by the name of a type that is more than the
//! type's keys: an object a type attached (`ListView.view`), a
//! singleton (`Theme.base`), and the types and scripts behind the name of
//! an import (`Q[type]`). In a `.qml` file any object gives the types too, by
//! a name it has no member of (`item[type]`, [`Engine::named_in_scope`]).
//!
//! `ListView["view"]` and `ListView["Contain"]` read one name, so what the
//! name stands for has both: the object, and behind its own members the
//! keys of the type ([`HostObjects::named_type`](ljos_js::HostObjects)).
//! The compiler reads `ListView.Contain` as the number it is, and nothing
//! here is asked for it.

use alloc::format;
use alloc::rc::{Rc, Weak};
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;
use core::cell::{Cell, RefCell};

use ljos_ir::{ImportSource, NamedScript, NamedType, NamedTypeKind};
use ljos_js::{JsRef, JsValue, Scope, rquickjs};

use super::Instance;
use crate::atom::Atom;
use crate::collections::{FxHashMap, FxHashSet};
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
    /// The components [`Engine::tell_unlisted`] warned of, by the file that
    /// read each.
    told: RefCell<FxHashSet<(String, String)>>,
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
#[derive(Clone, Copy, Default)]
pub(super) struct Reader {
    pub(super) object: Option<ObjectId>,
    pub(super) context: Option<ContextId>,
    /// The context of the file's own component, whose scripts the delegates
    /// and templates of it share. `None` where no script is read.
    pub(super) root: Option<ContextId>,
}

impl Reader {
    /// `object`, as a script of `inst` has it.
    pub(super) fn of(inst: &Instance, object: Option<ObjectId>) -> Self {
        let mut root = inst;
        while let Some(outer) = root.outer.as_deref() {
            root = outer;
        }
        Reader {
            object,
            context: Some(inst.context),
            root: Some(root.context),
        }
    }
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

    /// The types and scripts `file` imports as `alias`, as `reader` has
    /// them: `types`, `scripts`, and the types the compiler did not list
    /// ([`Engine::unlisted_js`]).
    pub(super) fn types_behind(
        &self,
        s: &Scope<'_>,
        file: &Rc<LoadedFile>,
        reader: Reader,
        alias: &str,
        types: &[NamedType],
        scripts: &[NamedScript],
    ) -> JsValue {
        let Some(js) = self.inner.js.borrow().clone() else {
            return JsValue::Undefined;
        };
        let table = js.named.table(file, alias, types, scripts);
        if let Some((_, held)) = js.named.spaces.borrow().get(&(reader.object, table)) {
            return JsValue::Handle(held.clone());
        }
        let number = js.named.given.get();
        js.named.given.set(number + 1);
        let made = s
            .globals()
            .get::<_, rquickjs::Function>("__ljos_types")
            .and_then(|f| f.call::<_, rquickjs::Value>((table, number)));
        let Ok(made) = made else {
            return JsValue::Undefined;
        };
        let made = s.keep(made);
        // Kept on purpose where `reader.object` is `None`: a script module's types
        // are no object's and last as long as the module, so no object's end
        // takes the entry away. There is at most one per table (`spaces`).
        js.named.readers.borrow_mut().insert(number, reader);
        js.named
            .spaces
            .borrow_mut()
            .insert((reader.object, table), (number, made.clone()));
        JsValue::Handle(made)
    }

    /// `__ljos_hasTypeIn(table, name)`: whether the import has a type or a
    /// script of that name.
    pub(crate) fn has_type_in(&self, s: &Scope<'_>, table: u32, name: &str) -> bool {
        if self.script_listed(table, name).is_some() || self.type_in(table, name).is_some() {
            return true;
        }
        self.import_of(table).is_some_and(|(file, alias)| {
            self.import_member_js(s, &file, &file.url, Some(&alias), name)
                .is_some()
                || self.has_unlisted(&file, &format!("{alias}.{name}"))
        })
    }

    /// The file whose import the table is of, and what the import is named.
    fn import_of(&self, table: u32) -> Option<(Rc<LoadedFile>, ljos_ir::Text)> {
        let js = self.inner.js.borrow().clone()?;
        let tables = js.named.tables.borrow();
        let table = tables.get(table as usize)?;
        Some((table.file.upgrade()?, table.alias.clone()))
    }

    /// What `file` has under `name` that is no type from what it imports
    /// as `alias`, for a script at `url`: `Qt`, or a function of
    /// `Ljos.Core`'s.
    pub(super) fn import_member_js(
        &self,
        s: &Scope<'_>,
        file: &LoadedFile,
        url: &str,
        alias: Option<&str>,
        name: &str,
    ) -> Option<JsValue> {
        let of = |has: fn(&ImportSource) -> bool| {
            let mut imports = file.ir.imports.iter();
            imports.any(|i| i.alias.as_deref() == alias && has(&i.source))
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

    /// Whether [`Engine::unlisted_js`] has anything under `written`.
    fn has_unlisted(&self, file: &LoadedFile, written: &str) -> bool {
        if file.is_ljos_ui() {
            return self.imported_singleton(&file.ir, written).is_some();
        }
        file.ir.named_type(written).is_some() || self.imported_type(&file.ir, written).is_some()
    }

    /// The type `written` (`Theme`, `C.Theme`) of what `file` imports, that
    /// a script comes to by a name the compiler did not see it read, as
    /// `reader` has it.
    ///
    /// Qt gives a `.qml` file any type it imports. The running program has
    /// the native ones by their names. It has no list of what a directory
    /// or a module of the project's holds, so of those it finds what the
    /// compiler wrote down ([`CompiledFile::named`](ljos_ir::CompiledFile)):
    /// the names the file spells, and all of them where it saw an object
    /// read by a key. [`Engine::tell_unlisted`] warns of one it did not see.
    /// In a file of Ljós's API a type is read by the name it is imported
    /// by, and only a singleton no table lists is looked for.
    pub(super) fn unlisted_js(
        &self,
        s: &Scope<'_>,
        file: &Rc<LoadedFile>,
        written: &str,
        reader: Reader,
    ) -> Option<JsValue> {
        let is_ljos_ui = file.is_ljos_ui();
        if !is_ljos_ui && let Some(named) = file.ir.named_type(written) {
            return self.listed_js(s, file, named, reader);
        }
        if let Some(ty) = self.imported_singleton(&file.ir, written) {
            return Some(self.singleton_js(self.singleton_handle(&ty, reader.context)));
        }
        if is_ljos_ui {
            return None;
        }
        let (module, name) = self.imported_type(&file.ir, written)?;
        let meta = self.lookup_type(&module, &name)?;
        let attached = reader
            .object
            .and_then(|obj| self.attached_by_type(obj, &meta));
        Some(self.type_or_attached_js(s, file, &meta, attached))
    }

    /// The type `named` of `file`, as `reader` has it. `None` for one that
    /// does not load.
    fn listed_js(
        &self,
        s: &Scope<'_>,
        file: &Rc<LoadedFile>,
        named: &NamedType,
        reader: Reader,
    ) -> Option<JsValue> {
        if named.kind == NamedTypeKind::Singleton {
            return Some(self.singleton_js(self.singleton_handle(&named.ty, reader.context)));
        }
        let meta = self.type_for_script(self.type_meta(file, &named.ty))?;
        let attached = (named.kind == NamedTypeKind::Attached)
            .then(|| self.attached_object(reader.object?, &meta).ok())
            .flatten();
        Some(self.type_or_attached_js(s, file, &meta, attached))
    }

    /// The name of `meta` in a script of `file`: what it attached, or with
    /// nothing attached the type.
    fn type_or_attached_js(
        &self,
        s: &Scope<'_>,
        file: &LoadedFile,
        meta: &MetaRef,
        attached: Option<ObjectId>,
    ) -> JsValue {
        match attached {
            Some(attached) => self.attached_js(s, meta, attached, file),
            None => self.type_face(s, meta, Some(&file.url), file.is_ljos_ui()),
        }
    }

    /// What the script `script` reads off `obj` by `name`, which is no
    /// member of it: `item[key]`, and `item.Name` where the compiler does
    /// not read the name for what it is.
    ///
    /// In a `.qml` file that is whatever the bare name is in the file the
    /// script is written in, as Qt has it: `Qt`, a type, a singleton, the
    /// name of an import. A type that attaches gives what it attaches to
    /// `obj`. A script file has the names of a file that imports it.
    ///
    /// A file of Ljós's API gives only what is the object's, which is what
    /// a type attaches: everything else has a name of its own to be read
    /// by.
    ///
    /// A singleton has its type's keys and members alone where its type's
    /// name gave it. In its own file it is an object like any other, read
    /// by its `id` or as `this`. One value stands for both here, so there
    /// `Theme["Inner"]` gives what `theme["Inner"]` does.
    pub(crate) fn named_in_scope(
        &self,
        s: &Scope<'_>,
        obj: ObjectId,
        name: &str,
        script: &str,
    ) -> Option<JsValue> {
        // What a type attached, and a singleton, have the type's keys.
        if self.named_type(obj).is_some() && !self.is_own_singleton(obj) {
            return None;
        }
        let js = self.inner.js.borrow().clone()?;
        // Not borrowed below, where a script may run.
        let (written, url) = {
            let lines = js.lines.borrow();
            (lines.written_in(script)?, Atom::new(lines.url(script)?))
        };
        let is_file = matches!(written, WrittenIn::Qml(_));
        let running = || self.file_of_context(self.calling_context()?);
        match written {
            WrittenIn::Qml(ir) | WrittenIn::Text(ir) => {
                // The file of the object that runs, where the script is
                // written in it. A text made into an object has no other:
                // the file at the address it was given is not it.
                let file = running()
                    .filter(|file| Arc::ptr_eq(&file.ir, &ir))
                    .or_else(|| self.file_at(&url).filter(|_| is_file));
                match file {
                    Some(file) => {
                        let found = self.in_scope_js(s, &file, &url, obj, name);
                        if found.is_none() {
                            self.tell_unlisted(&file, None, name);
                        }
                        found
                    }
                    None => {
                        let meta = self.selected_native(&ir, None, name)?;
                        let attached = self.attached_by_type(obj, &meta)?;
                        Some(self.to_js(&Value::Object(attached)))
                    }
                }
            }
            WrittenIn::Script(url, _) => {
                // The importer whose copy of the script runs has the say; any
                // may be the one where none of them does.
                let files = self.importers_of(&url, ljos_ir::Script::sees_its_importer);
                let running =
                    running().filter(|file| files.iter().any(|other| Rc::ptr_eq(other, file)));
                if let Some(file) = running {
                    let found = self.in_scope_js(s, &file, &url, obj, name);
                    if found.is_none() {
                        self.tell_unlisted(&file, None, name);
                    }
                    return found;
                }
                files
                    .iter()
                    .find_map(|file| self.in_scope_js(s, file, &url, obj, name))
            }
        }
    }

    /// `obj` is a singleton written in QML, and a script of its file runs.
    fn is_own_singleton(&self, obj: ObjectId) -> bool {
        let is_singleton = {
            let store = self.inner.store.borrow();
            let header = store.objects.get(obj);
            header.is_some_and(|h| h.flags.contains(ObjectFlags::SINGLETON))
        };
        let file = |ctx: Option<ContextId>| Some(self.context_instance(ctx?)?.file.clone());
        is_singleton
            && file(self.context_of(obj))
                .zip(file(self.calling_context()))
                .is_some_and(|(own, running)| Rc::ptr_eq(&own, &running))
    }

    /// Warns, once, that a script of `file` read `name` (behind the import
    /// name `alias`) and got nothing, where Qt gives the component of the
    /// name: the program has its file, in the directory of `file` or in one
    /// that `file` imports, but the compiler did not see it read
    /// ([`CompiledFile::named`](ljos_ir::CompiledFile)).
    ///
    /// The component is not given all the same: a build cut down to what
    /// the program uses leaves its file out, and there it would be missing
    /// without a word.
    fn tell_unlisted(&self, file: &LoadedFile, alias: Option<&str>, name: &str) {
        let is_type_name = name.starts_with(char::is_uppercase)
            && name.chars().all(|c| c.is_alphanumeric() || c == '_');
        if !is_type_name || file.is_ljos_ui() {
            return;
        }
        let listed = match alias {
            Some(alias) => file.ir.named_type(&format!("{alias}.{name}")),
            None => file.ir.named_type(name),
        };
        // One that is listed did not load, which was told.
        if listed.is_some() {
            return;
        }
        let own = file.key.rsplit_once('/').map_or("", |(dir, _)| dir);
        let imports = file.ir.imports.iter();
        let imported = imports.filter_map(|import| match &import.source {
            ImportSource::Path(path)
                if import.alias.as_deref() == alias
                    && !ljos_ir::is_script_path(path)
                    && !ljos_ir::is_shader_path(path) =>
            {
                directory_at(own, path)
            }
            _ => None,
        });
        let own = alias.is_none().then(|| String::from(own));
        let found = own.into_iter().chain(imported).find_map(|dir| {
            let key = match dir.as_str() {
                "" => String::from(name),
                dir => format!("{dir}/{name}"),
            };
            // Qt 6.12.1: a file's own name is not in its scope.
            let is_there = key != file.key
                && (self.has_component(&key) || self.has_component(&format!("{key}.ui")));
            is_there.then_some(key)
        });
        let Some(key) = found else { return };
        let named = self.extension::<NamedTypes>();
        if !named.told.borrow_mut().insert((file.key.clone(), key)) {
            return;
        }
        self.warn(format!(
            "{}: \"{name}\" is read by a name worked out as the program runs, off what the \
             compiler does not know to be an object, so it is undefined and not the component \
             {name}: write the name out somewhere in the file, or read it off an id",
            file.url
        ));
    }

    /// Whether the program or a library of its has the file `key`.
    fn has_component(&self, key: &str) -> bool {
        let source = self.inner.loader.borrow().source.clone();
        source.is_some_and(|source| source.contains(key))
            || self.inner.loader.borrow().qml_types.has(key)
    }

    /// What `name` is in `file` to a script at `url` that reads it off
    /// `obj` ([`Engine::named_in_scope`]).
    fn in_scope_js(
        &self,
        s: &Scope<'_>,
        file: &Rc<LoadedFile>,
        url: &str,
        obj: ObjectId,
        name: &str,
    ) -> Option<JsValue> {
        if file.is_ljos_ui() {
            let meta = self.selected_native(&file.ir, None, name)?;
            let attached = self.attached_by_type(obj, &meta)?;
            return Some(self.to_js(&Value::Object(attached)));
        }
        if name == "Qt" {
            return self.import_member_js(s, file, url, None, name);
        }
        let reader = Reader {
            object: Some(obj),
            context: self.calling_context(),
            root: None,
        };
        // A script is not read this way on Qt, and a shader's name is a type.
        let is_types = |source: &ImportSource| match source {
            ImportSource::Module(_) => true,
            ImportSource::Path(path) => {
                !ljos_ir::is_script_path(path) && !ljos_ir::is_shader_path(path)
            }
        };
        let mut imports = file.ir.imports.iter();
        if imports.any(|i| i.alias.as_deref() == Some(name) && is_types(&i.source)) {
            return Some(self.types_behind(s, file, reader, name, &[], &[]));
        }
        self.unlisted_js(s, file, name, reader)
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
            .and_then(|js| js.named.readers.borrow().get(&reader).copied())
            .unwrap_or_default();
        if let Some((file, path)) = self.script_listed(table, name) {
            return match reader.root {
                Some(root) => self.script_in(s, &file, root, &path),
                None => JsValue::Undefined,
            };
        }
        let found = match self.type_in(table, name) {
            Some((file, types, at)) => self.listed_js(s, &file, &types[at], reader),
            None => self.import_of(table).and_then(|(file, alias)| {
                let found = self
                    .import_member_js(s, &file, &file.url, Some(&alias), name)
                    .or_else(|| self.unlisted_js(s, &file, &format!("{alias}.{name}"), reader));
                if found.is_none() {
                    self.tell_unlisted(&file, Some(&alias), name);
                }
                found
            }),
        };
        found.unwrap_or(JsValue::Undefined)
    }
}

/// The directory `path` names in a file of the directory `dir`, both as
/// the keys of files have them. `None` for an address, which no key is under.
fn directory_at(dir: &str, path: &str) -> Option<String> {
    if path.starts_with('/') || path.contains(':') {
        return None;
    }
    let mut parts: Vec<&str> = dir.split('/').filter(|part| !part.is_empty()).collect();
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." if parts.last().is_some_and(|last| *last != "..") => {
                parts.pop();
            }
            part => parts.push(part),
        }
    }
    Some(parts.join("/"))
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
