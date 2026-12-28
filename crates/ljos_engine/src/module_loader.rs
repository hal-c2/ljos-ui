//! Loads a module library of the program's set the first time a file
//! imports one of its URIs (docs/research/15-runtime-modules.md §4).
//!
//! A program built against the shared runtime (`bundle --dylib`) finds
//! the runtime through its own `RPATH`, and the runtime finds its modules
//! beside itself: `lib/ljos/modules.json` names each library and the URIs
//! it registers. Nothing here runs until an import, or a type of an
//! imported module, is missing from the engine. Nothing scans or watches a directory, and a program that
//! imports only what it was linked with never reads the manifest (rule 6).
//!
//! A library may also add types to a module the runtime has itself
//! (`"types": ["Ljos.Models.JsonListModel"]`). Importing `Ljos.Models`
//! does not say which of its models a file uses, so such a library is
//! loaded when the first object of one of its types is made, or a script
//! first reads one, by its name or by a name it works out
//! ([`Engine::load_type`]).
//!
//! A library may also provide a capability rather than modules: the
//! compiler a user's directory needs (`"provides": ["compiler"]`), loaded
//! by [`Engine::load_capability`] when the user's first file comes, never
//! before.
//!
//! A library is opened once per process and never closed: its types'
//! `MetaObject`s are `'static`, objects and script closures point at them,
//! and a Rust `dylib`'s thread-local destructors are not run by
//! `dlclose`. Its `register` runs once per engine, since each engine has
//! its own type registry.
//!
//! A program linked statically has no `LJOS_RUNTIME` to compare a module
//! with, so it loads none: everything it has, it was linked with.

use alloc::borrow::ToOwned;
use alloc::format;
use alloc::string::String;
use alloc::string::ToString;
use alloc::vec::Vec;
use std::{
    cell::{OnceCell, RefCell},
    fmt::Write as _,
    path::{Path, PathBuf},
    rc::Rc,
    sync::OnceLock,
    time::{Duration, Instant},
};

use serde::Deserialize;

use crate::{
    Engine, EngineError, LogLevel,
    module_header::{HEADER_VERSION, MODULE_MAGIC, SetId, hex},
};

mod mapped;

pub use mapped::MappedSize;

/// The log category of the line each load writes.
pub const LOG_CATEGORY: &str = "ljos.modules";

/// The manifest's name, in `lib/ljos/` beside the runtime.
const MANIFEST: &str = "modules.json";

/// A module library this engine has loaded and registered
/// ([`Engine::loaded_modules`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LoadedModule {
    /// The manifest's name for it (`lottie`).
    pub name: String,
    /// The module URIs it registered, as its header names them.
    pub uris: Vec<String>,
    /// The capabilities its manifest entry says it provides
    /// (`compiler`), loaded by name rather than by an import.
    pub provides: Vec<String>,
    /// The library's path, as opened.
    pub path: PathBuf,
    /// The set id it was built for, which is the runtime's, in hex.
    pub set_id: String,
    /// Time spent opening the library, its dependencies' too.
    pub open: Duration,
    /// Time spent reading and checking its header.
    pub check: Duration,
    /// Time spent in its `register`.
    pub register: Duration,
}

impl LoadedModule {
    /// The time the load took, from open to registered.
    #[must_use]
    pub fn load_time(&self) -> Duration {
        self.open + self.check + self.register
    }

    /// The library's path as the log line shows it: from the set's root
    /// (`lib/ljos/libljos_lottie.so`), or whole when it is outside the
    /// set.
    #[must_use]
    pub fn shown_path(&self) -> String {
        runtime().map_or_else(|| self.path.display().to_string(), |r| r.shown(&self.path))
    }
}

/// A module library this engine could load and has not
/// ([`Engine::loadable_libraries`]), as its set's manifest has it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LoadableModule {
    /// The manifest's name for it (`lottie`).
    pub name: String,
    /// The module URIs it registers.
    pub uris: Vec<String>,
    /// The types it adds to modules it does not register whole
    /// (`Ljos.Models.JsonListModel`).
    pub types: Vec<String>,
    /// The capabilities it provides (`compiler`).
    pub provides: Vec<String>,
    /// Where the manifest says the library is; nothing opened it.
    pub path: PathBuf,
}

impl LoadableModule {
    /// The library's path from the set's root, as a loaded one's is shown.
    #[must_use]
    pub fn shown_path(&self) -> String {
        runtime().map_or_else(|| self.path.display().to_string(), |r| r.shown(&self.path))
    }
}

/// The shared runtime this program runs on ([`Engine::runtime_library`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RuntimeLibrary {
    /// The runtime library's path, with links resolved.
    pub path: PathBuf,
    /// Its set id, in hex.
    pub set_id: String,
}

impl RuntimeLibrary {
    /// The library's path from the set's root (`lib/libljos_dylib-….so`),
    /// as a module's is shown.
    #[must_use]
    pub fn shown_path(&self) -> String {
        shown_in_set(&self.path, &self.path)
    }
}

/// `lib/ljos/modules.json`, as `bundle --dylib` writes it.
#[derive(Debug, Deserialize)]
struct Manifest {
    /// The set id, in hex, of the runtime the modules were built with.
    set: String,
    #[serde(default)]
    modules: Vec<Entry>,
}

#[derive(Debug, Deserialize)]
struct Entry {
    name: String,
    /// The library's file name, in the manifest's directory.
    file: String,
    /// A library that only provides a capability registers no URI.
    #[serde(default)]
    uris: Vec<String>,
    /// The types it adds to modules it does not register whole, each by
    /// its module and its name (`Ljos.Models.JsonListModel`).
    #[serde(default)]
    types: Vec<String>,
    /// What it provides besides its modules, loaded by name
    /// ([`Engine::load_capability`]): `compiler`.
    #[serde(default)]
    provides: Vec<String>,
    /// Names of modules of the same manifest to load first.
    #[serde(default)]
    needs: Vec<String>,
}

impl Entry {
    /// Whether it registers the module `uri` whole.
    fn registers(&self, uri: &str) -> bool {
        self.uris.iter().any(|u| u == uri)
    }

    /// Whether it registers the type `name` of the module `uri`, which it
    /// has whole or adds the type to.
    fn has_type(&self, uri: &str, name: &str) -> bool {
        self.registers(uri) || self.adds_to(uri).any(|n| n == name)
    }

    /// The names of the types it adds to `uri`.
    fn adds_to<'a>(&'a self, uri: &'a str) -> impl Iterator<Item = &'a str> {
        self.types
            .iter()
            .filter_map(|ty| ty.rsplit_once('.'))
            .filter(move |(module, _)| *module == uri)
            .map(|(_, name)| name)
    }

    /// Every module it has types of.
    fn modules(&self) -> impl Iterator<Item = &str> {
        self.uris.iter().map(String::as_str).chain(
            self.types
                .iter()
                .filter_map(|ty| ty.rsplit_once('.').map(|(module, _)| module)),
        )
    }
}

/// A manifest read, and the directory it was read from.
#[derive(Debug)]
struct Found {
    dir: PathBuf,
    manifest: Manifest,
}

/// The manifests this engine may load from, read once, when an import is
/// first missing. What could not be read is kept to say so at an import
/// no manifest names: a broken manifest is why such a module is missing.
#[derive(Debug, Default)]
struct Manifests {
    found: Vec<Found>,
    problems: Vec<String>,
}

impl Manifests {
    /// Its libraries but those whose name `is_loaded`. A name two manifests
    /// have is the first's library, which is the one a load takes.
    fn without(&self, is_loaded: impl Fn(&str) -> bool) -> Vec<LoadableModule> {
        let mut seen = std::collections::HashSet::new();
        self.found
            .iter()
            .flat_map(|f| f.manifest.modules.iter().map(move |e| (f, e)))
            .filter(|(_, e)| seen.insert(e.name.as_str()) && !is_loaded(&e.name))
            .map(|(f, e)| LoadableModule {
                name: e.name.clone(),
                uris: e.uris.clone(),
                types: e.types.clone(),
                provides: e.provides.clone(),
                path: f.dir.join(&e.file),
            })
            .collect()
    }

    /// The first library `wanted` holds of, in the search order.
    fn entry(&self, wanted: impl Fn(&Entry) -> bool) -> Option<(&Found, &Entry)> {
        self.found.iter().find_map(|found| {
            found
                .manifest
                .modules
                .iter()
                .find(|entry| wanted(entry))
                .map(|entry| (found, entry))
        })
    }
}

/// The per-engine state ([`Engine::extension`]).
#[derive(Debug, Default)]
pub(crate) struct ModuleLoader {
    manifests: OnceCell<Rc<Manifests>>,
    loaded: RefCell<Vec<LoadedModule>>,
    /// Names being loaded, outermost first: a module whose `needs` lead
    /// back to itself is an error, not a stack overflow.
    loading: RefCell<Vec<String>>,
}

/// The runtime as the process found it: once, since it cannot change.
#[derive(Debug)]
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
struct Runtime {
    path: PathBuf,
    set_id: SetId,
}

impl Runtime {
    /// The directory the runtime library is in, `<set>/lib`.
    fn lib_dir(&self) -> Option<&Path> {
        self.path.parent()
    }

    /// `path` as the log and errors show it: from the set's root
    /// (`lib/ljos/libljos_lottie.so`), which is where a person looks, or
    /// whole when it is outside the set (`LJOS_MODULE_PATH`).
    fn shown(&self, path: &Path) -> String {
        shown_in_set(&self.path, path)
    }
}

/// `path` from the root of the set whose runtime is at `runtime`
/// (`<set>/lib/libljos_dylib-….so`), or whole when it is outside it.
fn shown_in_set(runtime: &Path, path: &Path) -> String {
    runtime
        .parent()
        .and_then(Path::parent)
        .and_then(|root| path.strip_prefix(root).ok())
        .unwrap_or(path)
        .display()
        .to_string()
}

fn runtime() -> Option<&'static Runtime> {
    static RUNTIME: OnceLock<Option<Runtime>> = OnceLock::new();
    RUNTIME.get_or_init(platform::runtime).as_ref()
}

impl Engine {
    /// The module libraries this engine has loaded, first loaded first.
    /// The runtime itself is [`Engine::runtime_library`].
    #[must_use]
    pub fn loaded_modules(&self) -> Vec<LoadedModule> {
        self.extension::<ModuleLoader>().loaded.borrow().clone()
    }

    /// The shared runtime library the program runs on, or `None` for a
    /// program linked statically, which loads no modules.
    #[must_use]
    pub fn runtime_library(&self) -> Option<RuntimeLibrary> {
        runtime().map(|r| RuntimeLibrary {
            path: r.path.clone(),
            set_id: hex(&r.set_id),
        })
    }

    /// The URIs the program's set could load if a file imported them:
    /// those its manifests name, and the modules a library of theirs adds
    /// a type to. Reads the manifests, once, so it is for
    /// a compiler about to resolve imports, not for every frame.
    #[must_use]
    pub fn loadable_modules(&self) -> Vec<String> {
        let Some(runtime) = runtime() else {
            return Vec::new();
        };
        let manifests = self.extension::<ModuleLoader>().manifests(runtime);
        let mut uris: Vec<String> = manifests
            .found
            .iter()
            .flat_map(|f| f.manifest.modules.iter())
            .flat_map(|e| e.modules().map(str::to_owned))
            .collect();
        uris.sort_unstable();
        uris.dedup();
        uris
    }

    /// The libraries of the program's set it has not loaded, in the order
    /// the manifests have them. Of libraries that add types to one module
    /// each is listed until it is loaded itself, which
    /// [`Engine::loadable_modules`], by URI, cannot tell.
    #[must_use]
    pub fn loadable_libraries(&self) -> Vec<LoadableModule> {
        let Some(runtime) = runtime() else {
            return Vec::new();
        };
        let loader = self.extension::<ModuleLoader>();
        let manifests = loader.manifests(runtime);
        let loaded = loader.loaded.borrow();
        manifests.without(|name| loaded.iter().any(|m| m.name == name))
    }

    /// Loads the module library that registers `uri`, for the file at
    /// `url` that imports it. `Ok(true)` once the engine has `uri`,
    /// `Ok(false)` when no manifest names it (it is not installed, as
    /// before modules), and an error that says why when one does and it
    /// cannot be loaded. `Ok(true)` too, with nothing loaded, for a module
    /// the libraries only add types to: a program that registered none of
    /// its other types imports it for one of theirs, and
    /// [`Engine::load_type`] loads that type's library.
    pub(crate) fn load_module_for(&self, url: &str, uri: &str) -> Result<bool, EngineError> {
        let Some(runtime) = runtime() else {
            return Ok(false);
        };
        let loader = self.extension::<ModuleLoader>();
        let manifests = loader.manifests(runtime);
        let Some((found, entry)) = manifests.entry(|e| e.registers(uri)) else {
            if manifests
                .entry(|e| e.adds_to(uri).next().is_some())
                .is_some()
            {
                return Ok(true);
            }
            return match manifests.problems.first() {
                Some(problem) => Err(EngineError::Load(format!(
                    "{url}: module \"{uri}\" is not installed: {problem}"
                ))),
                None => Ok(false),
            };
        };
        self.load_entry(&loader, runtime, found, entry)
            .map_err(|why| EngineError::Load(format!("{url}: module \"{uri}\" {why}")))?;
        if self.has_module(uri) {
            Ok(true)
        } else {
            Err(EngineError::Load(format!(
                "{url}: module \"{uri}\" is not installed: its library {} does not register it",
                runtime.shown(&found.dir.join(&entry.file))
            )))
        }
    }

    /// Loads the module library that registers the type `name` of `uri`,
    /// which the engine lacks: `Ok(true)` when it is loaded, now or
    /// before, so the type is worth another look; `Ok(false)` when no
    /// manifest names it; and otherwise why it cannot be loaded, naming
    /// the library (`module "jsonmodel" is not installed: …`).
    pub(crate) fn load_type(&self, uri: &str, name: &str) -> Result<bool, String> {
        let Some(runtime) = runtime() else {
            return Ok(false);
        };
        let loader = self.extension::<ModuleLoader>();
        let manifests = loader.manifests(runtime);
        let Some((found, entry)) = manifests.entry(|e| e.has_type(uri, name)) else {
            return Ok(false);
        };
        self.load_entry(&loader, runtime, found, entry)
            .map_err(|why| format!("module \"{}\" {why}", entry.name))?;
        Ok(true)
    }

    /// Loads the library that provides `capability` (`compiler`), unless
    /// this engine has: `Ok(true)` once it is loaded and registered,
    /// `Ok(false)` when no manifest names it, which a program linked
    /// statically never does (it was built with what it has), and an
    /// error that says why when one does and it cannot be loaded. Reads
    /// the manifests, once.
    pub fn load_capability(&self, capability: &str) -> Result<bool, EngineError> {
        let Some(runtime) = runtime() else {
            return Ok(false);
        };
        let loader = self.extension::<ModuleLoader>();
        if loader
            .loaded
            .borrow()
            .iter()
            .any(|m| m.provides.iter().any(|p| p == capability))
        {
            return Ok(true);
        }
        let manifests = loader.manifests(runtime);
        let provides = |e: &Entry| e.provides.iter().any(|p| p == capability);
        let Some((found, entry)) = manifests.entry(provides) else {
            return match manifests.problems.first() {
                Some(problem) => Err(EngineError::Load(format!(
                    "module \"{capability}\" is not installed: {problem}"
                ))),
                None => Ok(false),
            };
        };
        self.load_entry(&loader, runtime, found, entry)
            .map_err(|why| EngineError::Load(format!("module \"{capability}\" {why}")))?;
        Ok(true)
    }

    /// Whether the program's set has a library that provides
    /// `capability`, without loading it: for a host that would rather say
    /// why it has none than try.
    #[must_use]
    pub fn has_capability(&self, capability: &str) -> bool {
        let Some(runtime) = runtime() else {
            return false;
        };
        self.extension::<ModuleLoader>()
            .manifests(runtime)
            .found
            .iter()
            .flat_map(|f| f.manifest.modules.iter())
            .any(|e| e.provides.iter().any(|p| p == capability))
    }

    /// Loads `entry` and what it needs, unless this engine has already.
    /// The error is what follows `module "X"` in the message.
    fn load_entry(
        &self,
        loader: &ModuleLoader,
        runtime: &Runtime,
        found: &Found,
        entry: &Entry,
    ) -> Result<(), String> {
        if loader.loaded.borrow().iter().any(|m| m.name == entry.name) {
            return Ok(());
        }
        if loader.loading.borrow().contains(&entry.name) {
            return Err(format!(
                "is not installed: module \"{}\" needs itself, through {}",
                entry.name,
                loader.loading.borrow().join(" → ")
            ));
        }
        let path = found.dir.join(&entry.file);
        // The manifest's id is checked before anything is opened: opening
        // runs the library's initialisers, which are code of another build.
        if found.manifest.set != hex(&runtime.set_id) {
            return Err("was built for another runtime".to_owned());
        }
        if !path.is_file() {
            return Err(format!(
                "is not installed: its library {} is missing",
                runtime.shown(&path)
            ));
        }

        loader.loading.borrow_mut().push(entry.name.clone());
        let needed = entry.needs.iter().try_for_each(|need| {
            let Some(needed) = found.manifest.modules.iter().find(|e| &e.name == need) else {
                return Err(format!(
                    "is not installed: it needs module \"{need}\", which {} does not name",
                    runtime.shown(&found.dir.join(MANIFEST))
                ));
            };
            self.load_entry(loader, runtime, found, needed)
        });
        loader.loading.borrow_mut().pop();
        needed?;

        let started = Instant::now();
        let library = platform::open(&path).map_err(|why| opening_failed(runtime, &why))?;
        let opened = Instant::now();
        let header = platform::module_header(library)
            .ok_or_else(|| format!("is not a module: {} has no header", runtime.shown(&path)))?;
        // SAFETY: `header` is the address of the library's `LJOS_MODULE`,
        // which stays mapped for the life of the process (libraries are
        // never closed). Only the leading fields every header version
        // shares are read before the version is known, each after the one
        // before it said the next is there.
        let magic = unsafe { (&raw const (*header).magic).read() };
        if magic != MODULE_MAGIC {
            return Err(format!(
                "is not a module: {} has no header",
                runtime.shown(&path)
            ));
        }
        // SAFETY: as above; a header with the module magic has a version.
        let version = unsafe { (&raw const (*header).header_version).read() };
        if version != HEADER_VERSION {
            return Err("was built for another runtime".to_owned());
        }
        // SAFETY: as above; version 1 has the set id after the version.
        let set_id = unsafe { (&raw const (*header).set_id).read() };
        if set_id != runtime.set_id {
            return Err("was built for another runtime".to_owned());
        }
        // SAFETY: the header is of this set (its id is the runtime's), so
        // its layout is `ModuleHeader`'s and its pointers are the ones
        // `ModuleHeader::new` stored.
        let header = unsafe { &*header };
        // SAFETY: the set id matched just above.
        let uris: Vec<String> = unsafe { header.uris() }
            .into_iter()
            .map(str::to_owned)
            .collect();
        let checked = Instant::now();
        // SAFETY: the module was built in the runtime's own build (same
        // set id), so its Rust function is called with the Rust ABI and
        // the `Engine` layout it was compiled against. On the engine's
        // thread, as a statically linked `register` is.
        unsafe { (header.register)(self) };
        let registered = Instant::now();

        let module = LoadedModule {
            name: entry.name.clone(),
            uris,
            provides: entry.provides.clone(),
            path: path.clone(),
            set_id: hex(&set_id),
            open: opened - started,
            check: checked - opened,
            register: registered - checked,
        };
        let line = loaded_line(&module, &runtime.shown(&path));
        loader.loaded.borrow_mut().push(module);
        self.log(LogLevel::Info, LOG_CATEGORY, line);
        Ok(())
    }
}

/// The line a load writes to the log: the URIs the library registered,
/// or, for one that registers none, what it provides, so that a reader
/// of the log names it the same way either way (`module "compiler"
/// loaded from …`).
fn loaded_line(module: &LoadedModule, shown: &str) -> String {
    let named = if module.uris.is_empty() {
        &module.provides
    } else {
        &module.uris
    };
    let quoted: Vec<String> = named.iter().map(|u| format!("\"{u}\"")).collect();
    let noun = if quoted.len() == 1 {
        "module"
    } else {
        "modules"
    };
    let mut line = String::new();
    let _ = write!(
        line,
        "{noun} {} loaded from {shown} in {:.1} ms",
        quoted.join(", "),
        module.load_time().as_secs_f64() * 1e3
    );
    line
}

/// What follows `module "X"` when the dynamic linker refused the library.
/// A library that needs a runtime library of another name was built by
/// another build of the set, with other features: the linker finds no
/// such file, and that is the same mistake as a set id that differs.
fn opening_failed(runtime: &Runtime, dlerror: &str) -> String {
    let ours = runtime
        .path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    if dlerror.contains("libljos_dylib") && !dlerror.contains(&ours) {
        format!("was built for another runtime: {dlerror}")
    } else {
        format!("cannot be loaded: {dlerror}")
    }
}

impl ModuleLoader {
    fn manifests(&self, runtime: &Runtime) -> Rc<Manifests> {
        self.manifests
            .get_or_init(|| Rc::new(read_manifests(runtime)))
            .clone()
    }
}

/// The manifests in the search order (§4.1): `lib/ljos/` beside the
/// runtime, then, in a debug build only, each directory of
/// `LJOS_MODULE_PATH`. A shipped program loads only what shipped with it.
/// No other directory, and never the current one.
fn read_manifests(runtime: &Runtime) -> Manifests {
    let mut dirs = Vec::new();
    if let Some(lib) = runtime.lib_dir() {
        dirs.push(lib.join("ljos"));
    }
    if cfg!(debug_assertions)
        && let Some(paths) = std::env::var_os("LJOS_MODULE_PATH")
    {
        dirs.extend(std::env::split_paths(&paths).filter(|d| d.is_absolute()));
    }
    let mut out = Manifests::default();
    for dir in dirs {
        let file = dir.join(MANIFEST);
        let text = match std::fs::read_to_string(&file) {
            Ok(text) => text,
            // A set with no modules has no manifest.
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
            Err(e) => {
                out.problems
                    .push(format!("cannot read {}: {e}", runtime.shown(&file)));
                continue;
            }
        };
        match serde_json::from_str::<Manifest>(&text) {
            Ok(manifest) => out.found.push(Found { dir, manifest }),
            Err(e) => out
                .problems
                .push(format!("cannot read {}: {e}", runtime.shown(&file))),
        }
    }
    out
}

#[cfg(target_os = "linux")]
mod platform {
    use std::{
        collections::HashMap,
        ffi::{CStr, CString, c_void},
        os::unix::ffi::OsStrExt,
        path::{Path, PathBuf},
        sync::Mutex,
    };

    use super::Runtime;
    use crate::module_header::{
        HEADER_VERSION, MODULE_SYMBOL, ModuleHeader, RUNTIME_MAGIC, RUNTIME_SYMBOL, RuntimeHeader,
    };

    /// A library opened for good. The handle is kept as an address so the
    /// table of them can be shared between threads; it is never closed.
    #[derive(Clone, Copy, Debug)]
    pub(super) struct Library(usize);

    /// The runtime library this code is part of, and its set id: `None`
    /// when this code was linked into the program itself, which has no
    /// `LJOS_RUNTIME`.
    pub(super) fn runtime() -> Option<Runtime> {
        // SAFETY: a zeroed `Dl_info` is a valid value (null pointers);
        // `dladdr` only fills it.
        let mut info: libc::Dl_info = unsafe { core::mem::zeroed() };
        let here = runtime as fn() -> Option<Runtime> as *const c_void;
        // SAFETY: `here` is an address of this library's code; `dladdr`
        // reads the loader's tables and writes `info`.
        if unsafe { libc::dladdr(here, &mut info) } == 0 || info.dli_fname.is_null() {
            return None;
        }
        // SAFETY: `dli_fname` is a NUL-terminated string the dynamic
        // linker owns for as long as the object is loaded, and the object
        // holding this code is.
        let name = unsafe { CStr::from_ptr(info.dli_fname) }.to_owned();
        // SAFETY: `RTLD_NOLOAD` opens nothing: it gives back the object
        // already loaded under that name, or null. It also takes a
        // reference that is never dropped, which keeps the runtime, which
        // stays anyway.
        let handle = unsafe { libc::dlopen(name.as_ptr(), libc::RTLD_NOW | libc::RTLD_NOLOAD) };
        if handle.is_null() {
            return None;
        }
        let symbol = CString::new(RUNTIME_SYMBOL).ok()?;
        // SAFETY: `handle` is live (just above) and `symbol` NUL-terminated.
        let found = unsafe { libc::dlsym(handle, symbol.as_ptr()) };
        if found.is_null() {
            return None;
        }
        let header = found.cast::<RuntimeHeader>().cast_const();
        // SAFETY: `LJOS_RUNTIME` in the runtime this code is part of is
        // `ljos_dylib`'s `RuntimeHeader`, a static of this very library;
        // its fields are read in order, each only once the one before it
        // says the layout is the one this code knows.
        let magic = unsafe { (&raw const (*header).magic).read() };
        if magic != RUNTIME_MAGIC {
            return None;
        }
        // SAFETY: as above.
        let version = unsafe { (&raw const (*header).header_version).read() };
        if version != HEADER_VERSION {
            return None;
        }
        // SAFETY: as above.
        let set_id = unsafe { (&raw const (*header).set_id).read() };
        let path = PathBuf::from(std::ffi::OsStr::from_bytes(name.as_bytes()));
        // `$ORIGIN/../lib` leaves `bin/../lib` in the name; the set's root
        // is found from the real directory.
        let path = std::fs::canonicalize(&path).unwrap_or(path);
        Some(Runtime { path, set_id })
    }

    /// Opens the library at `path`, once per process: a second engine
    /// asks again and gets the same handle. The error is `dlerror`'s.
    pub(super) fn open(path: &Path) -> Result<Library, String> {
        static OPENED: Mutex<Option<HashMap<PathBuf, Library>>> = Mutex::new(None);
        let mut opened = OPENED.lock().unwrap_or_else(|e| e.into_inner());
        let opened = opened.get_or_insert_with(HashMap::new);
        if let Some(library) = opened.get(path) {
            return Ok(*library);
        }
        let name = CString::new(path.as_os_str().as_bytes())
            .map_err(|_| format!("{} has a NUL in its name", path.display()))?;
        // SAFETY: `name` is NUL-terminated. `RTLD_NOW` resolves every
        // symbol now, so a missing one is this error and not a crash in a
        // frame later; `RTLD_LOCAL` keeps the module's symbols out of the
        // global scope, where they could bind another library's. The
        // library's initialisers run here; a Rust `dylib` has none of its
        // own, and the header is checked before any of its Rust is called.
        let handle = unsafe { libc::dlopen(name.as_ptr(), libc::RTLD_NOW | libc::RTLD_LOCAL) };
        if handle.is_null() {
            return Err(dlerror());
        }
        let library = Library(handle as usize);
        opened.insert(path.to_owned(), library);
        Ok(library)
    }

    /// The address of the library's `LJOS_MODULE`, not yet known to be a
    /// header of this layout.
    pub(super) fn module_header(library: Library) -> Option<*const ModuleHeader> {
        let symbol = CString::new(MODULE_SYMBOL).ok()?;
        // SAFETY: the handle came from `dlopen` and is never closed.
        let found = unsafe { libc::dlsym(library.0 as *mut c_void, symbol.as_ptr()) };
        (!found.is_null()).then(|| found.cast::<ModuleHeader>().cast_const())
    }

    fn dlerror() -> String {
        // SAFETY: `dlerror` gives the calling thread's last error, or null,
        // as a string valid until the next `dl*` call on this thread; it is
        // copied before that.
        let text = unsafe { libc::dlerror() };
        if text.is_null() {
            return "the dynamic linker gave no reason".to_owned();
        }
        // SAFETY: non-null, NUL-terminated, per the above.
        unsafe { CStr::from_ptr(text) }
            .to_string_lossy()
            .into_owned()
    }
}

/// Only Linux loads modules for now (macOS and Windows are D9): elsewhere
/// the runtime is never found, so no manifest is read and nothing opened.
#[cfg(not(target_os = "linux"))]
mod platform {
    use std::path::Path;

    use super::Runtime;
    use crate::module_header::ModuleHeader;

    #[derive(Clone, Copy, Debug)]
    pub(super) struct Library;

    pub(super) fn runtime() -> Option<Runtime> {
        None
    }

    pub(super) fn open(path: &Path) -> Result<Library, String> {
        Err(format!(
            "{}: module libraries are loaded only on Linux until step D9",
            path.display()
        ))
    }

    pub(super) fn module_header(_: Library) -> Option<*const ModuleHeader> {
        None
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use core::time::Duration;

    use super::{
        Found, LoadedModule, Manifest, Manifests, Runtime, RuntimeLibrary, loaded_line,
        opening_failed,
    };

    fn runtime() -> Runtime {
        Runtime {
            path: PathBuf::from("/set/lib/libljos_dylib-0123.so"),
            set_id: [1; 32],
        }
    }

    #[test]
    fn a_path_in_the_set_is_shown_from_the_set_root() {
        let r = runtime();
        assert_eq!(
            r.shown(&PathBuf::from("/set/lib/ljos/libljos_lottie.so")),
            "lib/ljos/libljos_lottie.so"
        );
        assert_eq!(
            r.shown(&PathBuf::from("/elsewhere/libx.so")),
            "/elsewhere/libx.so"
        );
    }

    #[test]
    fn the_runtime_is_shown_from_the_set_root() {
        let r = RuntimeLibrary {
            path: PathBuf::from("/set/lib/libljos_dylib-0123.so"),
            set_id: "01".to_owned(),
        };
        assert_eq!(r.shown_path(), "lib/libljos_dylib-0123.so");
    }

    #[test]
    fn a_library_that_needs_another_runtime_was_built_for_another_runtime() {
        let r = runtime();
        let other =
            "libljos_dylib-9999.so: cannot open shared object file: No such file or directory";
        assert!(opening_failed(&r, other).starts_with("was built for another runtime: "));
        let ours = "libljos_dylib-0123.so: undefined symbol: x";
        assert!(opening_failed(&r, ours).starts_with("cannot be loaded: "));
        assert!(opening_failed(&r, "libfoo.so: missing").starts_with("cannot be loaded: "));
    }

    #[test]
    fn the_manifest_reads_as_the_bundle_writes_it() {
        let text = r#"{ "set": "ab", "modules": [
            { "name": "lottie", "file": "libljos_lottie.so", "uris": ["Qt.labs.lottieqt"] } ] }"#;
        let m: Manifest = serde_json::from_str(text).expect("a manifest");
        assert_eq!(m.set, "ab");
        assert_eq!(m.modules[0].file, "libljos_lottie.so");
        assert!(m.modules[0].needs.is_empty());
        assert!(m.modules[0].provides.is_empty());
        assert!(m.modules[0].types.is_empty());
    }

    #[test]
    fn a_library_has_the_types_of_its_modules_and_those_it_adds() {
        let text = r#"{ "set": "ab", "modules": [
            { "name": "jsonmodel", "file": "libljos_jsonmodel.so",
              "types": ["Ljos.Models.JsonListModel"] },
            { "name": "xml", "file": "libljos_xml.so", "uris": ["QtQml.XmlListModel"],
              "types": ["Ljos.Models.XmlListModel", "Ljos.Models.XmlListModelRole"] } ] }"#;
        let manifests = Manifests {
            found: vec![Found {
                dir: PathBuf::from("/set/lib/ljos"),
                manifest: serde_json::from_str(text).expect("a manifest"),
            }],
            problems: Vec::new(),
        };
        let has = |uri: &str, name: &str| {
            manifests
                .entry(|e| e.has_type(uri, name))
                .map(|(_, e)| e.name.as_str())
        };
        assert_eq!(has("Ljos.Models", "JsonListModel"), Some("jsonmodel"));
        assert_eq!(has("Ljos.Models", "XmlListModelRole"), Some("xml"));
        assert_eq!(has("QtQml.XmlListModel", "XmlListModel"), Some("xml"));
        // The runtime's own, which no library adds.
        assert_eq!(has("Ljos.Models", "ListModel"), None);
        assert_eq!(has("Ljos", "Models"), None);
        // No library registers the module they add types to.
        assert!(manifests.entry(|e| e.registers("Ljos.Models")).is_none());
        let modules: Vec<&str> = manifests.found[0].manifest.modules[1].modules().collect();
        assert_eq!(
            modules,
            ["QtQml.XmlListModel", "Ljos.Models", "Ljos.Models"]
        );
        // One loaded library leaves the other to load, though both add to
        // the same module.
        let left = manifests.without(|name| name == "xml");
        let names: Vec<&str> = left.iter().map(|l| l.name.as_str()).collect();
        assert_eq!(names, ["jsonmodel"]);
        assert_eq!(left[0].types, ["Ljos.Models.JsonListModel"]);
        assert_eq!(
            left[0].path,
            PathBuf::from("/set/lib/ljos/libljos_jsonmodel.so")
        );
    }

    #[test]
    fn a_library_that_provides_a_capability_names_no_uri() {
        let text = r#"{ "set": "ab", "modules": [
            { "name": "compiler", "file": "libljos_compiler.so", "provides": ["compiler"] } ] }"#;
        let m: Manifest = serde_json::from_str(text).expect("a manifest");
        assert!(m.modules[0].uris.is_empty());
        assert_eq!(m.modules[0].provides, ["compiler"]);
    }

    #[test]
    fn the_log_names_a_capability_as_it_names_a_module() {
        let module = |uris: &[&str], provides: &[&str]| LoadedModule {
            name: "x".to_owned(),
            uris: uris.iter().map(|u| (*u).to_owned()).collect(),
            provides: provides.iter().map(|p| (*p).to_owned()).collect(),
            path: PathBuf::from("/set/lib/ljos/libx.so"),
            set_id: "ab".to_owned(),
            open: Duration::from_millis(2),
            check: Duration::ZERO,
            register: Duration::ZERO,
        };
        assert_eq!(
            loaded_line(&module(&[], &["compiler"]), "lib/ljos/libx.so"),
            "module \"compiler\" loaded from lib/ljos/libx.so in 2.0 ms"
        );
        assert_eq!(
            loaded_line(&module(&["A", "B"], &[]), "lib/ljos/libx.so"),
            "modules \"A\", \"B\" loaded from lib/ljos/libx.so in 2.0 ms"
        );
    }
}
