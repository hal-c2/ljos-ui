//! Module types written in QML: a library crate compiles its QML files to
//! IR when it is built, and registers them here as types of a module
//! (`QtQuick.Controls`' `Button` is the file `Button.qml` of the style).
//!
//! An application file that uses such a type names it as a native type of
//! the module, which is all the compiler knows; the object creator then
//! instantiates the library's component on that object, exactly as it does
//! for a component file of the application itself.
//!
//! Library files are kept apart from the application's: setting another
//! component source (a hot reload) drops the application's files, and the
//! registered types have to stay the ones the library's files describe.

use crate::collections::FxHashMap as HashMap;
use alloc::borrow::ToOwned;
use alloc::format;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;

use crate::atom::Atom;
use crate::engine::Engine;
use crate::error::EngineError;
use crate::loader::{ComponentSource, LoadedFile};
use crate::meta::MetaRef;
use crate::registry::Slot;
use crate::registry::Version;

/// What the engine keeps for the QML-defined types of modules.
#[derive(Default)]
pub(crate) struct QmlTypes {
    sources: Vec<Rc<dyn ComponentSource>>,
    files: HashMap<String, Rc<LoadedFile>>,
    /// Module URI, then type name, to the key of the file that defines it.
    types: HashMap<String, HashMap<String, String>>,
    /// The files being described. One that names its own type while it is
    /// being described does not find it, as it did not when every type was
    /// described as it was registered.
    describing: Vec<String>,
    /// The library file each described type is written in, by the address
    /// of its description.
    keys: HashMap<usize, Atom>,
    /// The types made for the objects of a library file let go of after
    /// it was read only to be described ([`Engine::type_dump`]), by key:
    /// the file read again later makes no other types, so an object of it
    /// is of the type the registry already gives the file.
    released: HashMap<String, crate::collections::FxHashMap<(u32, u32), MetaRef>>,
    /// The library files whose type is the one they are built on, by key
    /// ([`Engine::file_type_is_its_template`]).
    templates: crate::collections::FxHashSet<String>,
    /// Whether each library file read says `pragma Singleton`, by key:
    /// asked of every type a dump names, after the files it read were let
    /// go of, and reading them again to answer kept them all.
    singleton_files: HashMap<String, bool>,
    /// The types whose file did not load, by module URI and type name, to
    /// where the file is and why: the registry has let go of each, and a
    /// lookup of it after says why it is not there rather than only that
    /// the module lacks it.
    failed: HashMap<(String, String), (String, EngineError)>,
}

impl QmlTypes {
    /// Whether a library has the file `key`.
    pub(crate) fn has(&self, key: &str) -> bool {
        self.sources.iter().any(|source| source.contains(key))
    }

    /// The library files loaded.
    pub(crate) fn loaded(&self) -> impl Iterator<Item = &Rc<LoadedFile>> {
        self.files.values()
    }
}

impl Engine {
    /// Adds compiled files that module types are made of
    /// ([`Engine::register_file_type`]). A library keeps its keys apart from
    /// an application's by a prefix (`QtQuick/Controls/Basic/Button`).
    pub fn add_component_library(&self, source: impl ComponentSource + 'static) {
        self.inner
            .loader
            .borrow_mut()
            .qml_types
            .sources
            .push(Rc::new(source));
    }

    /// Adds a library whose files replace those of the same keys in the
    /// libraries added before it: a crate of further styles
    /// (`ljos_styles`) draws `QtQuick/Controls/Material/Button` in full
    /// where `ljos_controls` has a partial one.
    ///
    /// A key is looked up in the libraries in order, first added first,
    /// so [`Engine::add_component_library`] cannot replace a file; the
    /// registration of a type can be replaced by registering it again
    /// ([`Engine::register_file_type`]), but the key it names would still
    /// find the first library's file. This one goes first. A file of
    /// the replaced key already read is forgotten; a type already
    /// described keeps its description, so add the library before any
    /// file is loaded (where the controls are registered).
    pub fn add_component_library_over(&self, source: impl ComponentSource + 'static) {
        let mut l = self.inner.loader.borrow_mut();
        let types = &mut l.qml_types;
        types.files.retain(|key, _| !source.contains(key));
        types.released.retain(|key, _| !source.contains(key));
        types.singleton_files.retain(|key, _| !source.contains(key));
        types.sources.insert(0, Rc::new(source));
    }

    /// Registers the file `key` of a component library as a type of module
    /// `uri`. The type is named by the file, as QML names a component:
    /// `…/Button` is `Button`. The file is read, and the type described,
    /// when the type is first looked up; the modules the file imports have
    /// to be registered by then. A file that does not load then is warned
    /// about and its type taken away, and the error of a later lookup of
    /// the type is the file's ([`EngineError::TypeNotLoaded`]). Registered
    /// again under the same module and name, the later registration is the
    /// type.
    pub fn register_file_type(
        &self,
        uri: &str,
        version: Version,
        key: &str,
    ) -> Result<(), EngineError> {
        let known = self.inner.loader.borrow().qml_types.has(key);
        if !known {
            return Err(EngineError::Load(format!(
                "{key}: no component library has it"
            )));
        }
        let name = ljos_ir::files::component_name(key);
        self.inner
            .registry
            .borrow_mut()
            .register_qml(uri, version, name, key);
        let mut l = self.inner.loader.borrow_mut();
        let types = &mut l.qml_types;
        types.failed.remove(&(uri.to_owned(), name.to_owned()));
        types
            .types
            .entry(uri.to_owned())
            .or_default()
            .insert(name.to_owned(), key.to_owned());
        Ok(())
    }

    /// Says that the library file `key` only sizes or arranges the type it
    /// is built on, and adds no kind of object: as a type it is that one,
    /// so every object built on it is of the file's type too. A style's
    /// `AbstractButton.qml` is `QtQuick.Templates`' `AbstractButton` so,
    /// and a `Button`, which is built on the template and not on the file,
    /// is one still.
    pub fn file_type_is_its_template(&self, key: &str) {
        let mut l = self.inner.loader.borrow_mut();
        l.qml_types.templates.insert(key.to_owned());
    }

    /// Whether `meta` is the type of such a file
    /// ([`Engine::file_type_is_its_template`]).
    pub fn is_its_template(&self, meta: &MetaRef) -> bool {
        let l = self.inner.loader.borrow();
        let key = l.qml_types.keys.get(&meta_address(meta));
        key.is_some_and(|key| l.qml_types.templates.contains(key.as_str()))
    }

    /// The description of a registered type, made now for one that has
    /// none yet.
    pub(crate) fn described(&self, slot: Slot) -> Option<MetaRef> {
        match slot {
            Slot::Meta(meta) => Some(meta),
            Slot::Native(meta) => Some(MetaRef::Static(meta())),
            Slot::Qml(key) => self.describe_qml_type(&key),
        }
    }

    /// Describes the types written in the library file `key`.
    pub(crate) fn describe_qml_type(&self, key: &str) -> Option<MetaRef> {
        {
            let mut l = self.inner.loader.borrow_mut();
            if l.qml_types.describing.iter().any(|k| k == key) {
                return None;
            }
            l.qml_types.describing.push(key.to_owned());
        }
        let meta = self.qml_type_meta(key);
        self.inner
            .loader
            .borrow_mut()
            .qml_types
            .describing
            .retain(|k| k != key);
        if let Err(err) = &meta {
            let uris: Vec<String> = {
                let l = self.inner.loader.borrow();
                l.qml_types
                    .types
                    .iter()
                    .filter(|(_, names)| names.values().any(|k| k == key))
                    .map(|(uri, _)| uri.clone())
                    .collect()
            };
            let name = ljos_ir::files::component_name(key);
            for uri in &uris {
                self.warn(format!("{uri}.{name}: {err}"));
            }
            let mut l = self.inner.loader.borrow_mut();
            let types = &mut l.qml_types;
            let file = types
                .sources
                .iter()
                .find(|s| s.contains(key))
                .map_or_else(|| key.to_owned(), |s| s.url(key));
            for uri in uris {
                types
                    .failed
                    .insert((uri, name.to_owned()), (file.clone(), err.clone()));
            }
            for names in types.types.values_mut() {
                names.retain(|_, k| k != key);
            }
        }
        let meta = meta.ok();
        self.inner
            .registry
            .borrow_mut()
            .describe(key, meta.as_ref());
        meta
    }

    /// Why `name` is not a type of `uri` when it was one whose file did not
    /// load. A name the compiler could not place in a module (`uri` empty)
    /// is any module's that lost a type of that name so.
    pub(crate) fn type_not_loaded(&self, uri: &str, name: &str) -> Option<EngineError> {
        let l = self.inner.loader.borrow();
        let failed = &l.qml_types.failed;
        if failed.is_empty() {
            return None;
        }
        let ((uri, name), (file, cause)) =
            match failed.get_key_value(&(uri.to_owned(), name.to_owned())) {
                Some(found) => found,
                None if uri.is_empty() => failed
                    .iter()
                    .filter(|((_, n), _)| n == name)
                    .min_by(|(a, _), (b, _)| a.cmp(b))?,
                None => return None,
            };
        Some(EngineError::TypeNotLoaded {
            uri: uri.clone(),
            name: name.clone(),
            file: file.clone(),
            cause: alloc::boxed::Box::new(cause.clone()),
        })
    }

    /// The key of the library file the type `meta` is written in, for a
    /// type registered with [`Engine::register_file_type`].
    pub fn library_key_of(&self, meta: &MetaRef) -> Option<Atom> {
        let l = self.inner.loader.borrow();
        l.qml_types.keys.get(&meta_address(meta)).cloned()
    }

    /// Records that `meta` is the type the file `file` defines, when that
    /// file is a library's. Kept where the type is made, not where a module
    /// names it: a library file that names a sibling of its own directory
    /// (a style's ComboBox its TextField) reaches the sibling by its file,
    /// and the type is the library's all the same.
    pub(crate) fn note_library_type(&self, file: &Rc<LoadedFile>, meta: &MetaRef) {
        let mut l = self.inner.loader.borrow_mut();
        let types = &mut l.qml_types;
        if types
            .files
            .get(&file.key)
            .is_some_and(|f| Rc::ptr_eq(f, file))
        {
            types
                .keys
                .insert(meta_address(meta), Atom::intern(&file.key));
        }
    }

    fn qml_type_meta(&self, key: &str) -> Result<MetaRef, EngineError> {
        let Some(file) = self.library_file(key)? else {
            let failure = {
                let l = self.inner.loader.borrow();
                l.qml_types.sources.iter().find_map(|s| s.failure(key))
            };
            return Err(EngineError::Load(match failure {
                Some(why) => format!("{key}: {why}"),
                None => format!("{key}: no component library has it"),
            }));
        };
        let comp = file
            .find_component(None)
            .ok_or_else(|| EngineError::Load(format!("{}: no component", file.url)))?;
        self.object_meta(&file, comp, 0)
    }

    /// Whether the library file `key` says `pragma Singleton`, from what
    /// was noted when it was read; `None` for a file not read yet.
    pub(crate) fn library_file_is_singleton(&self, key: &str) -> Option<bool> {
        let l = self.inner.loader.borrow();
        l.qml_types.singleton_files.get(key).copied()
    }

    /// The names of the types of module `uri` that are written in QML and
    /// say `pragma Singleton`. A file not read yet is looked into and let
    /// go of: a module may have a hundred, of which none is one.
    pub(crate) fn qml_singletons_of(&self, uri: &str) -> Vec<String> {
        let types: Vec<(String, String)> = {
            let l = self.inner.loader.borrow();
            let types = l.qml_types.types.get(uri);
            types.map_or_else(Vec::new, |types| {
                let types = types.iter();
                types.map(|(n, key)| (n.clone(), key.clone())).collect()
            })
        };
        types
            .into_iter()
            .filter(|(_, key)| self.library_file_says_singleton(key))
            .map(|(name, _)| name)
            .collect()
    }

    fn library_file_says_singleton(&self, key: &str) -> bool {
        if let Some(noted) = self.library_file_is_singleton(key) {
            return noted;
        }
        let Some(ir) = self.library_compiled(key) else {
            return false;
        };
        let singleton = ir.pragmas.iter().any(|p| p.name == "Singleton");
        let mut l = self.inner.loader.borrow_mut();
        let noted = &mut l.qml_types.singleton_files;
        noted.insert(key.to_owned(), singleton);
        singleton
    }

    /// The library file behind the type `name` of `module`, if that type is
    /// written in QML.
    pub(crate) fn qml_type_key(&self, module: &str, name: &str) -> Option<String> {
        let l = self.inner.loader.borrow();
        let types = &l.qml_types.types;
        if types.is_empty() {
            return None;
        }
        types.get(module)?.get(name).cloned()
    }

    /// The compiled library file `key`, as the first library that has it
    /// gives it: what a build reads to follow what a type written in QML
    /// reaches.
    pub fn library_compiled(&self, key: &str) -> Option<alloc::sync::Arc<ljos_ir::CompiledFile>> {
        let sources = self.inner.loader.borrow().qml_types.sources.clone();
        sources.iter().find_map(|s| s.load(key))
    }

    /// Describes the type of the library file `key`, then lets go of the
    /// library files read for it that nothing else holds: a type dump reads
    /// every file of every module (each control of each style), and kept,
    /// those files were most of what a program that builds a type oracle
    /// held (#1456). Their types are kept, and a file read again later
    /// takes them back (`QmlTypes::released`).
    pub(crate) fn describe_and_release(&self, key: &str) {
        let before: crate::collections::FxHashSet<String> = {
            let l = self.inner.loader.borrow();
            l.qml_types.files.keys().cloned().collect()
        };
        self.describe_qml_type(key);
        let (sources, released) = {
            let mut l = self.inner.loader.borrow_mut();
            let types = &mut l.qml_types;
            let unheld: Vec<String> = types
                .files
                .iter()
                .filter(|(k, f)| !before.contains(*k) && Rc::strong_count(f) == 1)
                .map(|(k, _)| k.clone())
                .collect();
            let mut released = Vec::with_capacity(unheld.len());
            for k in unheld {
                if let Some(file) = types.files.remove(&k) {
                    let metas = core::mem::take(&mut *file.metas.borrow_mut());
                    types.released.insert(k.clone(), metas);
                    released.push((k, file));
                }
            }
            (types.sources.clone(), released)
        };
        // Dropped outside the borrow: a file's drop may reach the engine.
        for (k, file) in released {
            drop(file);
            for s in &sources {
                s.release(&k);
            }
        }
    }

    /// The library file `key`, loaded on first use; `None` when no library
    /// has it.
    pub(crate) fn library_file(&self, key: &str) -> Result<Option<Rc<LoadedFile>>, EngineError> {
        let sources = {
            let l = self.inner.loader.borrow();
            if let Some(f) = l.qml_types.files.get(key) {
                return Ok(Some(f.clone()));
            }
            l.qml_types.sources.clone()
        };
        let Some((source, ir)) = sources.iter().find_map(|s| Some((s, s.load(key)?))) else {
            return Ok(None);
        };
        let url = source.url(key);
        if ir.version != ljos_ir::IR_VERSION {
            return Err(EngineError::Load(format!(
                "{url}: compiled for IR version {}, this engine reads {}",
                ir.version,
                ljos_ir::IR_VERSION
            )));
        }
        let stood = self.check_imports(&url, &ir)?;
        let file = Rc::new(LoadedFile::new(
            key,
            url,
            ir,
            crate::loader::file_bytecode(&**source, key),
        ));
        if let Some(metas) = self
            .inner
            .loader
            .borrow_mut()
            .qml_types
            .released
            .remove(key)
        {
            *file.metas.borrow_mut() = metas;
        }
        if self.without_js() {
            self.refuse_scripts(&file)?;
        }
        // As for a source's file: what stands in goes on record only for a
        // file that loads.
        let tell = self.note_stood_in(&file.url, stood, true);
        {
            let mut l = self.inner.loader.borrow_mut();
            let types = &mut l.qml_types;
            let singleton = file.ir.pragmas.iter().any(|p| p.name == "Singleton");
            types.singleton_files.insert(key.to_owned(), singleton);
            types.files.insert(key.to_owned(), file.clone());
        }
        // On record before anyone hears of it: a listener may put another
        // source in.
        for message in tell {
            self.warn(message);
        }
        Ok(Some(file))
    }
}

fn meta_address(meta: &MetaRef) -> usize {
    core::ptr::from_ref(&**meta) as usize
}
