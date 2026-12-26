//! Whose property a name means. A file declares `p` and reads it; a file
//! made from it declares a `p` of its own. The first file's code goes on
//! reading and writing its own, by the bare name and through the object
//! alike, and everyone else finds the derived one.
//!
//! Code sees the properties of its file's level where the object is the
//! root of the very instance the code belongs to. Another object of the
//! same type, or the root met from a delegate through its id, shows what it
//! shows everyone. A bare name in a delegate belongs to the instance the
//! name was found in.

#[cfg(feature = "js")]
use core::cell::RefCell;

#[cfg(feature = "js")]
use ljos_ir::ObjRef;
use ljos_ir::{CompIdx, ComponentDef, ComponentKind, Param};
#[cfg(feature = "js")]
use ljos_js::{JsValue, Scope};

use super::Instance;
#[cfg(feature = "js")]
use crate::atom::Atom;
#[cfg(feature = "js")]
use crate::collections::HashSet;
use crate::context::{Context, IdSlots, MadeFor};
use crate::engine::Engine;
use crate::error::EngineError;
use crate::ids::{ContextId, ObjectId, PropIndex, SignalIndex};
use crate::meta::{MemberIndex, MetaObject};
#[cfg(feature = "js")]
use crate::value::Value;

/// The files whose code may see another property than everyone else: which
/// of their instances runs is noted for each script of theirs
/// ([`Engine::is_shadowed_file`]).
#[cfg(feature = "js")]
#[derive(Default)]
struct ShadowedFiles(RefCell<HashSet<Atom>>);

/// The inline component `def` is, or `None` for its file; nothing for a
/// template, which is no type of its own.
pub(crate) fn inline(def: &ComponentDef) -> Option<Option<&str>> {
    match def.kind {
        ComponentKind::File => Some(None),
        ComponentKind::Inline => Some(Some(&def.name)),
        ComponentKind::Template { .. } => None,
    }
}

impl Instance {
    /// The inline component this is an instance of, or `None` for its file;
    /// nothing for a template, which is no type of its own.
    pub(crate) fn inline(&self) -> Option<Option<&str>> {
        inline(self.file.ir.component(self.comp))
    }

    /// The type that code of this instance sees `obj`, an object of the
    /// type `meta`, as. Nothing where it sees what everyone does.
    pub(crate) fn level<'m>(&self, obj: ObjectId, meta: &'m MetaObject) -> Option<&'m MetaObject> {
        if self.objects.first() != Some(&obj) || meta.shadowed().is_empty() {
            return None;
        }
        self.level_in(meta)
    }

    /// The type this file or inline component is, in `meta`.
    pub(crate) fn level_in<'m>(&self, meta: &'m MetaObject) -> Option<&'m MetaObject> {
        meta.level(&self.file.url, self.inline()?)
    }

    /// The instance a bare name of `comp`'s belongs to, for code of this
    /// one.
    pub(crate) fn named_in(&self, comp: CompIdx) -> &Instance {
        self.find(comp).unwrap_or(self)
    }

    /// The instance whose code reads a name on what `param` is given.
    pub(crate) fn reader(&self, param: &Param) -> &Instance {
        param
            .found_on()
            .map_or(self, |at| self.named_in(at.component))
    }
}

/// The type that the file `ctx` is made for sees its root `obj`, an object
/// of the type `meta`, as.
fn root_level<'m>(ctx: &Context, obj: ObjectId, meta: &'m MetaObject) -> Option<&'m MetaObject> {
    match &ctx.made {
        MadeFor::Slots(IdSlots(inst)) => inst.level(obj, meta),
        MadeFor::Noted(noted) => meta.level(&noted.file, noted.inline.as_ref()?.as_deref()),
        MadeFor::NoInstance => None,
    }
}

impl Engine {
    /// [`Engine::property_index`] as `writer` means it: an object that
    /// names a property of another in text, such as an animation's
    /// `property` or what a state changes. Where `target` is the root of
    /// the very file `writer` is written in, that is the property the file
    /// sees by the name, which one a derived file declares by it does not
    /// take the place of.
    pub fn property_index_for(
        &self,
        writer: ObjectId,
        target: ObjectId,
        name: &str,
    ) -> Result<PropIndex, EngineError> {
        let found = {
            let store = self.inner.store.borrow();
            let contexts = self.inner.contexts.borrow();
            store.objects.get(target).and_then(|h| {
                if h.meta.shadowed().is_empty() {
                    return None;
                }
                let ctx = contexts.get(store.objects.get(writer)?.context)?;
                if ctx.root != Some(target) {
                    return None;
                }
                (h.meta).property_seen(root_level(ctx, target, &h.meta), name)
            })
        };
        found.map_or_else(|| self.property_index(target, name), Ok)
    }

    /// [`Engine::find_member`] for code of `inst`.
    pub(crate) fn member_from(
        &self,
        inst: &Instance,
        obj: ObjectId,
        name: &str,
    ) -> Option<MemberIndex> {
        let store = self.inner.store.borrow();
        let meta = &store.objects.get(obj)?.meta;
        meta.member_seen(inst.level(obj, meta), name)
    }

    /// [`Engine::property_index`] for code of `inst`, or for no file's.
    pub(crate) fn property_from(
        &self,
        inst: Option<&Instance>,
        obj: ObjectId,
        name: &str,
    ) -> Result<PropIndex, EngineError> {
        let found = {
            let store = self.inner.store.borrow();
            store.objects.get(obj).and_then(|h| {
                let level = inst?.level(obj, &h.meta)?;
                h.meta.property_seen(Some(level), name)
            })
        };
        found.map_or_else(|| self.property_index(obj, name), Ok)
    }

    /// The signal a handler `inst`'s file gives `obj` is for.
    pub(crate) fn handled_signal(
        &self,
        inst: &Instance,
        obj: ObjectId,
        name: &str,
    ) -> Result<SignalIndex, EngineError> {
        let found = {
            let store = self.inner.store.borrow();
            store.objects.get(obj).and_then(|h| {
                let level = inst.level(obj, &h.meta)?;
                h.meta.handled_signal(Some(level), name)
            })
        };
        found.map_or_else(|| self.signal_index(obj, name), Ok)
    }

    /// The type that a file sees `obj`, an object of the type `meta`, as
    /// where `obj` is a root met from `ctx` outwards: the names of a file
    /// made inside another reach the other's own properties.
    pub(crate) fn context_level<'m>(
        &self,
        ctx: ContextId,
        obj: ObjectId,
        meta: &'m MetaObject,
    ) -> Option<&'m MetaObject> {
        if meta.shadowed().is_empty() {
            return None;
        }
        let contexts = self.inner.contexts.borrow();
        let mut cur = Some(ctx);
        while let Some(c) = cur.and_then(|at| contexts.get(at)) {
            if c.root == Some(obj) {
                return root_level(c, obj, meta);
            }
            cur = c.parent;
        }
        None
    }

    /// Notes that code of the files `meta` is made from may see another
    /// property by some name than everyone else.
    #[cfg(feature = "js")]
    pub(super) fn note_shadowed(&self, meta: &MetaObject) {
        if !meta.shadowed().is_empty() {
            let known = self.extension::<ShadowedFiles>();
            known.0.borrow_mut().extend(meta.files().cloned());
        }
    }

    /// Whether some type made from the file `url` declares a property of
    /// its again.
    #[cfg(feature = "js")]
    pub(super) fn is_shadowed_file(&self, url: &Atom) -> bool {
        self.extension::<ShadowedFiles>().0.borrow().contains(url)
    }

    /// `obj`, found at `ctx` or further out, for a script that reads a bare
    /// name on it.
    #[cfg(feature = "js")]
    pub(super) fn holder_js(&self, s: &Scope<'_>, ctx: ContextId, obj: ObjectId) -> JsValue {
        match self.meta_of(obj) {
            Some(meta) => self.js_seen(s, obj, &meta, self.context_level(ctx, obj, &meta)),
            None => self.to_js(&Value::Object(obj)),
        }
    }

    /// The object `at` for code of `inst` that reads a bare name on it. An
    /// object of an instance around it is given as that one sees it; its
    /// own is asked for by the file of the script ([`HostObjects::seen`]).
    ///
    /// [`HostObjects::seen`]: ljos_js::HostObjects::seen
    #[cfg(feature = "js")]
    pub(super) fn named_js(&self, s: &Scope<'_>, inst: &Instance, at: ObjRef) -> JsValue {
        let Some(obj) = inst.resolve(at) else {
            return JsValue::Undefined;
        };
        let of = inst.named_in(at.component);
        match self.meta_of(obj).filter(|_| !core::ptr::eq(of, inst)) {
            Some(meta) => self.js_seen(s, obj, &meta, of.level(obj, &meta)),
            None => self.to_js(&Value::Object(obj)),
        }
    }

    /// Whether code of a file `obj` is made from may see another property
    /// by some name than everyone else.
    pub(crate) fn has_shadowed(&self, obj: ObjectId) -> bool {
        let store = self.inner.store.borrow();
        (store.objects.get(obj)).is_some_and(|h| !h.meta.shadowed().is_empty())
    }
}
