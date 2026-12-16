//! The `Ljos.Packages` module: `Packages`, the installer an application
//! holds to take zipped packages (shells, plugins, whatever kinds it
//! names) while it runs.
//!
//! This is an opt-in module crate written against the public `ljos` facade
//! and `ljos_packages`. A host registers it like any native module; one
//! that links a compiler hands it in, so that a package's source is
//! compiled as it installs, and one that does not refuses packages that
//! carry source:
//!
//! ```ignore
//! let engine = ljos::engine();
//! ljos_packages_qml::register(&engine);
//! ```
//!
//! ```qml
//! import Ljos.Packages
//! Packages {
//!     id: packages
//!     app: "notes"
//!     kinds: ({ shell: ".ljshell", plugin: ".ljplug" })
//!     onSwitched: (kind, id, entry) => loader.source = entry
//! }
//! ```
//!
//! ## The surface
//!
//! - `app`: the application whose data directory holds the packages
//!   (`<data>/<app>/<kind>/<id>/<version>/`), or `folder`, a folder
//!   relative to the QML file, which wins when both are set.
//! - `kinds`: the kinds the application takes and the extension of each
//!   one's files, `{ shell: ".ljshell" }`; unset, every kind in a file of
//!   any extension.
//! - `maxBytes`, `maxEntries`: tighter limits than `ljos_packages`'s own;
//!   0 keeps those.
//! - `installed`: what is installed, one object a package: `kind`, `id`,
//!   `version`, `previous` (or `null`), `entry` (the file URL to load) and
//!   `permissions` (what it asks for and was granted, or `null` when the
//!   record of what was granted cannot be read).
//! - `switched(kind, id, entry)`: a package's current version changed, by
//!   an install, a rollback or a remove; `entry` is the file URL to load
//!   now, empty when it was removed. Loading it is the application's
//!   business: a `Loader`'s `source`, a window of its own.
//! - `inspect(file)`, `install(file, options)`, `rollback(kind, id)`,
//!   `remove(kind, id)`: each answers with a promise, and does its work on
//!   the compute pool, never on the UI thread. A change that was made is
//!   answered as made: when reading the store back after it fails, the
//!   promise still resolves, `switched` is still emitted, and the failure
//!   is logged.
//!
//! ## Consent
//!
//! `install` takes `{ consent, downgrade }`. A package that asks for
//! permissions it has not been granted is refused without `consent`, and
//! the refusal names them. An agent's call of a tool the application
//! offers is not its user's consent: the application shows `toGrant` from
//! `inspect` and passes `consent: true` only once its user agreed.
//!
//! ## Where packages come from
//!
//! Every way in ends in these methods: a `DropArea` that passes the file
//! it was given, the file the application was opened with
//! (`App.arguments`), an `McpTool` the application declares. A file is
//! named by a local path or `file:` URL, relative to the QML file; a
//! remote URL is refused, as downloading is the application's to decide.

use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use ljos::prelude::*;
use ljos_packages::{
    Install, Installed, Manifest, Package, Permissions, Policy, SourceCompiler, Store,
};
use serde_json::{Value as Json, json};

const CATEGORY: &str = "qml";

/// The compiler an application that compiles what it installs hands in.
pub type Compiler = Arc<dyn SourceCompiler + Send + Sync>;

/// Registers `Packages` (`Ljos.Packages`) on `engine`. A package that
/// carries source is refused: there is nothing to compile it with.
pub fn register(engine: &ljos::Engine) {
    engine.register_module(ljos::module!("Ljos.Packages" 1.0 => [Packages]));
}

/// [`register`], compiling the source a package carries with `compiler`
/// as it installs.
pub fn register_compiling(engine: &ljos::Engine, compiler: Compiler) {
    *State::of(engine).compiler.borrow_mut() = Some(compiler);
    register(engine);
}

/// One change to a store at a time in this process: two installs of one
/// package racing would each find the other's half-made folder.
static CHANGING: Mutex<()> = Mutex::new(());

/// Counts the reads of a store's list in this process. A read takes its
/// number while it holds [`CHANGING`], so a higher number saw every change
/// a lower one saw: the lists are ordered by when they were read, not by
/// when they were asked for or when their answer reached the UI thread.
static READS: AtomicU64 = AtomicU64::new(0);

fn next_read() -> u64 {
    READS.fetch_add(1, Ordering::Relaxed) + 1
}

/// `Packages` (Ljos.Packages): installs, rolls back and removes the
/// application's packages, and lists them.
#[derive(Debug, LjosObject)]
#[ljos(module = "Ljos.Packages", name = "Packages", extends = QtObject)]
pub struct Packages {
    #[ljos(base)]
    pub object: QtObject,
    /// The application whose data directory holds the packages.
    #[ljos(notify)]
    pub app: Atom,
    /// The folder that holds the packages by kind, relative to the QML
    /// file; it wins over `app`.
    #[ljos(notify)]
    pub folder: Url,
    /// The kinds taken, each with the extension of its files.
    #[ljos(notify)]
    pub kinds: Value,
    /// The most bytes a package, and what it unpacks to, may have; 0 for
    /// the default.
    #[ljos(notify, rename = "maxBytes")]
    pub max_bytes: f64,
    /// The most entries a package may hold; 0 for the default.
    #[ljos(notify, rename = "maxEntries")]
    pub max_entries: i32,
    /// What is installed, one object a package.
    #[ljos(notify, readonly)]
    pub installed: Value,
    /// Which store `installed` is of and which read of it it shows.
    #[ljos(skip)]
    shown: Shown,
}

impl Default for Packages {
    fn default() -> Self {
        Packages {
            object: QtObject::default(),
            app: Atom::EMPTY,
            folder: Url::default(),
            kinds: Value::Undefined,
            max_bytes: 0.0,
            max_entries: 0,
            installed: Value::list(Vec::new()),
            shown: Shown::default(),
        }
    }
}

#[ljos_impl]
impl Packages {
    #[ljos(on_complete)]
    fn completed(cx: &Cx) -> Result<(), EngineError> {
        let (e, me) = (cx.engine, cx.this);
        e.watch(me, Packages::APP.index, move |e, _| list(e, me))?;
        e.watch(me, Packages::FOLDER.index, move |e, _| list(e, me))?;
        list(e, me);
        Ok(())
    }

    /// What the package in `file` is and asks for, without installing it:
    /// `kind`, `id`, `version`, `entry`, `ljos` (the versions it works
    /// with), `updateUrl`, `signed`, `permissions`, `asks` (them in words)
    /// and `toGrant` (in words, what the user has not granted yet).
    #[ljos(invokable)]
    fn inspect(cx: &Cx, file: Value) -> Promised {
        let (e, me) = (cx.engine, cx.this);
        let setup = (|| Ok::<_, String>((file_of(e, me, &file)?, policy(e, me)?, store(e, me)?)))();
        promise(
            e,
            me,
            "inspect a package",
            setup,
            |(file, policy, store)| {
                let package = Package::open(&file, &policy).map_err(say)?;
                let to_grant = store.to_grant(&package).map_err(say)?;
                let mut said = manifest(package.manifest());
                said["toGrant"] = json!(to_grant.describe());
                Ok(Done::Answer(said))
            },
        )
    }

    /// Installs the package in `file` and makes it current. `options`:
    /// `consent` (its user granted what it asks for) and `downgrade` (an
    /// older version may replace the current).
    #[ljos(invokable)]
    fn install(cx: &Cx, file: Value, options: Copied) -> Promised {
        let (e, me) = (cx.engine, cx.this);
        let consent = flag(&options.0, "consent");
        let allow_downgrade = flag(&options.0, "downgrade");
        let compiler = State::of(e).compiler.borrow().clone();
        let setup = (|| Ok::<_, String>((file_of(e, me, &file)?, policy(e, me)?, store(e, me)?)))();
        promise(
            e,
            me,
            "install a package",
            setup,
            move |(file, policy, store)| {
                let package = Package::open(&file, &policy).map_err(say)?;
                let _changing = CHANGING.lock().unwrap_or_else(PoisonError::into_inner);
                let how = Install {
                    consent,
                    allow_downgrade,
                    compiler: compiler.as_deref().map(|c| c as &dyn SourceCompiler),
                };
                let installed = store.install(&package, how).map_err(say)?;
                switched(&store, &installed)
            },
        )
    }

    /// Makes the version before the current one of a package current again.
    #[ljos(invokable)]
    fn rollback(cx: &Cx, kind: Value, id: Value) -> Promised {
        let (e, me) = (cx.engine, cx.this);
        let (kind, id) = (text(&kind), text(&id));
        promise(e, me, "roll a package back", store(e, me), move |store| {
            let _changing = CHANGING.lock().unwrap_or_else(PoisonError::into_inner);
            let installed = store.rollback(&kind, &id).map_err(say)?;
            switched(&store, &installed)
        })
    }

    /// Removes every version of a package.
    #[ljos(invokable)]
    fn remove(cx: &Cx, kind: Value, id: Value) -> Promised {
        let (e, me) = (cx.engine, cx.this);
        let (kind, id) = (text(&kind), text(&id));
        promise(e, me, "remove a package", store(e, me), move |store| {
            let _changing = CHANGING.lock().unwrap_or_else(PoisonError::into_inner);
            let removed = store.remove(&kind, &id).map_err(say)?;
            let mut troubles = Vec::new();
            if let Some(why) = removed.leftover {
                troubles.push(format!("what was {id} is left in the store: {why}"));
            }
            let list = listed(&store, &mut troubles);
            Ok(Done::Switched {
                kind,
                id,
                entry: String::new(),
                answer: Json::Null,
                list,
                troubles,
            })
        })
    }

    /// A package's current version changed: `entry` is the file URL to
    /// load now, empty when the package was removed.
    #[ljos(signal)]
    fn switched(kind: String, id: String, entry: String);
}

/// What a piece of work found, for the Engine thread to say.
enum Done {
    /// Only an answer for the promise.
    Answer(Json),
    /// A package's current version changed: the list is read again after
    /// the change, `switched` is emitted, and then the promise is answered.
    /// The change is made by then, so what could not be read back after it
    /// is in `troubles`, to be logged, and `list` is `None` when the list
    /// could not be read at all.
    Switched {
        kind: String,
        id: String,
        entry: String,
        answer: Json,
        list: Option<Read>,
        troubles: Vec<String>,
    },
}

/// A store's list, as read once.
struct Read {
    root: PathBuf,
    /// From [`next_read`].
    number: u64,
    list: Vec<Json>,
}

/// Which list `installed` shows. A read is shown only when it is of the
/// store `folder` and `app` name now and was read after the one shown:
/// two changes' answers, or a change's and a plain read's, reach the UI
/// thread in any order, and the later read is the one that saw both.
#[derive(Debug, Default)]
struct Shown {
    /// The store named now; `None` when nothing names one.
    root: Option<PathBuf>,
    /// The number of the read shown.
    number: u64,
}

impl Shown {
    /// `folder` or `app` named `root`: a read of any other store is
    /// dropped from now on.
    fn name(&mut self, root: Option<PathBuf>) {
        self.root = root;
    }

    /// Whether to show the read numbered `number` of the store at `root`,
    /// noting it as shown when so.
    fn take(&mut self, root: Option<&Path>, number: u64) -> bool {
        if self.root.as_deref() != root || number <= self.number {
            return false;
        }
        self.number = number;
        true
    }
}

fn switched(store: &Store, installed: &Installed) -> Result<Done, String> {
    let m = &installed.manifest;
    let mut troubles = Vec::new();
    let answer = described(store, installed, &mut troubles);
    let list = listed(store, &mut troubles);
    Ok(Done::Switched {
        kind: m.kind.clone(),
        id: m.id.clone(),
        entry: file_url(&installed.entry()),
        answer,
        list,
        troubles,
    })
}

/// Reads the list on the compute pool and shows it.
fn list(e: &Engine, me: ObjectId) {
    let store = store(e, me).ok();
    let root = store.as_ref().map(|s| s.root().to_path_buf());
    if e.with_mut(me, |p: &mut Packages| p.shown.name(root))
        .is_err()
    {
        return;
    }
    let Some(store) = store else {
        // Nothing named yet: nothing is installed.
        show(e, me, None, next_read(), Vec::new());
        return;
    };
    let queued = ljos::task::spawn_for(
        e,
        "list the packages",
        Some(me),
        move || {
            let _changing = CHANGING.lock().unwrap_or_else(PoisonError::into_inner);
            let mut troubles = Vec::new();
            let list = listed(&store, &mut troubles);
            (list, troubles)
        },
        move |e, got| match got {
            Ok((list, troubles)) => {
                for why in &troubles {
                    warn(e, why);
                }
                if let Some(read) = list {
                    show(e, me, Some(&read.root), read.number, read.list);
                }
            }
            Err(panic) => warn(e, &panic.to_string()),
        },
    );
    if let Err(full) = queued {
        warn(e, &format!("no worker to list the packages with: {full}"));
    }
}

/// Shows `list`, the read numbered `number` of the store at `root`, unless
/// [`Shown`] says it is stale.
fn show(e: &Engine, me: ObjectId, root: Option<&Path>, number: u64, list: Vec<Json>) {
    let newest = e.is_alive(me)
        && e.with_mut(me, |p: &mut Packages| p.shown.take(root, number))
            .unwrap_or(false);
    if newest {
        let list = Value::list(list.iter().map(LjosValue::to_value).collect());
        let _ = Cx::new(e, me).set(Packages::INSTALLED, list);
    }
}

/// Every package installed, each as [`described`] says it; `None`, with
/// why in `troubles`, when the store's folders cannot be read. Called with
/// [`CHANGING`] held, so that the read's number orders it.
fn listed(store: &Store, troubles: &mut Vec<String>) -> Option<Read> {
    match store.list() {
        Ok(all) => Some(Read {
            root: store.root().to_path_buf(),
            number: next_read(),
            list: all.iter().map(|p| described(store, p, troubles)).collect(),
        }),
        Err(why) => {
            troubles.push(format!("the packages cannot be listed: {why}"));
            None
        }
    }
}

/// One package as a script reads it. A package whose record of what was
/// granted cannot be read is still described, with `permissions` `null`
/// and why in `troubles`: one damaged record does not hide the rest.
fn described(store: &Store, installed: &Installed, troubles: &mut Vec<String>) -> Json {
    let m = &installed.manifest;
    let allowed = match store.allowed(&m.kind, &m.id) {
        Ok(allowed) => permissions(&allowed),
        Err(why) => {
            troubles.push(format!("what {} may reach is unknown: {why}", m.id));
            Json::Null
        }
    };
    json!({
        "kind": m.kind,
        "id": m.id,
        "version": m.version.to_string(),
        "previous": installed.previous.as_ref().map(ToString::to_string),
        "entry": file_url(&installed.entry()),
        "permissions": allowed,
    })
}

fn manifest(m: &Manifest) -> Json {
    json!({
        "kind": m.kind,
        "id": m.id,
        "version": m.version.to_string(),
        "entry": m.entry,
        "ljos": m.ljos.to_string(),
        "updateUrl": m.update_url,
        "signed": m.signature.is_some(),
        "permissions": permissions(&m.permissions),
        "asks": m.permissions.describe(),
    })
}

/// Every field, an empty one too, so that a script reads `network.length`
/// without asking first whether it is there.
fn permissions(p: &Permissions) -> Json {
    let files = serde_json::to_value(&p.files).unwrap_or_else(|_| json!({}));
    json!({ "files": files, "network": p.network, "mcp": p.mcp })
}

fn say(error: impl std::fmt::Display) -> String {
    error.to_string()
}

/// A promise of `work`'s answer, done on the compute pool. `setup` is what
/// was read on the Engine thread for it; when that failed, the promise is
/// refused with why.
fn promise<S: Send + 'static>(
    e: &Engine,
    me: ObjectId,
    what: &'static str,
    setup: Result<S, String>,
    work: impl FnOnce(S) -> Result<Done, String> + Send + 'static,
) -> Promised {
    let state = State::of(e);
    let driver = match state.driver(e) {
        Ok(driver) => driver,
        Err(why) => {
            warn(e, &format!("{what}: no promise can be made here: {why}"));
            return Promised(Value::Undefined);
        }
    };
    let n = state.number();
    let promise = match e.try_call_js(&driver.begin, &[Value::Int(n)]) {
        Ok(promise) => promise,
        Err(why) => {
            warn(e, &format!("{what}: no promise can be made here: {why}"));
            return Promised(Value::Undefined);
        }
    };
    let setup = match setup {
        Ok(setup) => setup,
        Err(why) => {
            settle(e, n, Err(why));
            return Promised(promise);
        }
    };
    let queued = ljos::task::spawn_for(
        e,
        what,
        Some(me),
        move || work(setup),
        move |e, got| {
            let got = got.unwrap_or_else(|panic| Err(panic.to_string()));
            let answer = got.map(|done| match done {
                Done::Answer(answer) => answer.to_value(),
                Done::Switched {
                    kind,
                    id,
                    entry,
                    answer,
                    list,
                    troubles,
                } => {
                    for why in &troubles {
                        warn(e, why);
                    }
                    if e.is_alive(me) {
                        if let Some(read) = list {
                            show(e, me, Some(&read.root), read.number, read.list);
                        }
                        let args = [
                            Value::from(kind.as_str()),
                            Value::from(id.as_str()),
                            Value::from(entry.as_str()),
                        ];
                        if let Err(why) = e.emit_by_name(me, "switched", &args) {
                            warn(e, &format!("switched: {why}"));
                        }
                    }
                    answer.to_value()
                }
            });
            settle(e, n, answer);
        },
    );
    if let Err(full) = queued {
        settle(e, n, Err(format!("no worker to {what} with: {full}")));
    }
    Promised(promise)
}

fn settle(e: &Engine, n: i32, answer: Result<Value, String>) {
    let Ok(driver) = State::of(e).driver(e) else {
        return;
    };
    let (ok, value) = match answer {
        Ok(value) => (true, value),
        Err(why) => (false, Value::from(why.as_str())),
    };
    if let Err(why) = e.try_call_js(&driver.settle, &[Value::Int(n), Value::Bool(ok), value]) {
        warn(
            e,
            &format!("a package's promise could not be answered: {why}"),
        );
    }
    e.request_wake();
}

/// The engine's promises of packages, and the compiler handed in.
#[derive(Default)]
struct State {
    compiler: RefCell<Option<Compiler>>,
    driver: RefCell<Option<Rc<Driver>>>,
    next: Cell<i32>,
}

struct Driver {
    begin: Value,
    settle: Value,
}

/// Keeps each promise's resolve and reject by number until the work it
/// stands for is done.
const DRIVER: &str = r#"(() => {
  const waiting = new Map();
  const begin = (number) => new Promise((resolve, reject) => {
    waiting.set(number, { resolve, reject });
  });
  const settle = (number, ok, value) => {
    const promised = waiting.get(number);
    if (promised === undefined) return;
    waiting.delete(number);
    if (ok) promised.resolve(value);
    else promised.reject(new Error(value));
  };
  return { begin, settle };
})()"#;

impl State {
    fn of(e: &Engine) -> Rc<Self> {
        e.extension::<Self>()
    }

    fn number(&self) -> i32 {
        let n = self.next.get().wrapping_add(1);
        self.next.set(n);
        n
    }

    fn driver(&self, e: &Engine) -> Result<Rc<Driver>, String> {
        if let Some(d) = self.driver.borrow().as_ref() {
            return Ok(Rc::clone(d));
        }
        let made = e.eval_js(DRIVER).map_err(say)?;
        let member = |name| {
            e.js_member(&made, name)
                .ok_or_else(|| format!("the driver of Ljos.Packages has no `{name}`"))
        };
        let driver = Rc::new(Driver {
            begin: member("begin")?,
            settle: member("settle")?,
        });
        *self.driver.borrow_mut() = Some(Rc::clone(&driver));
        Ok(driver)
    }
}

fn text(v: &Value) -> String {
    match v {
        Value::String(s) | Value::Url(s) => s.to_string(),
        Value::Undefined | Value::Null => String::new(),
        other => other.to_js_string().to_string(),
    }
}

fn flag(options: &Value, name: &str) -> bool {
    match options {
        Value::Map(fields) => fields
            .iter()
            .any(|(k, v)| k.as_str() == name && matches!(v, Value::Bool(true))),
        _ => false,
    }
}

/// The local file a package is named by: a path or `file:` URL, relative
/// to the QML file.
fn file_of(e: &Engine, me: ObjectId, file: &Value) -> Result<PathBuf, String> {
    let given = text(file);
    if given.is_empty() {
        return Err("name the package's file".into());
    }
    let url = drive_url(&given).unwrap_or_else(|| e.resolve_url(me, &given));
    let local = !is_remote(&url);
    local
        .then(|| Platform::of(e).file_of(&url))
        .flatten()
        .ok_or_else(|| format!("{given} is not a file on this device"))
}

/// The `file:` URL of a Windows drive path (`C:\a\b` or `C:/a/b`): a URL
/// would read it as a path below the document's folder. Its `%` is escaped,
/// as [`ljos_engine::url_path`] reads escapes back.
fn drive_url(given: &str) -> Option<String> {
    let [drive, b':', b'\\' | b'/', ..] = given.as_bytes() else {
        return None;
    };
    drive.is_ascii_alphabetic().then(|| {
        let path = given.replace('%', "%25").replace('\\', "/");
        format!("file:///{path}")
    })
}

/// The store `folder` or `app` names.
fn store(e: &Engine, me: ObjectId) -> Result<Store, String> {
    let folder = e.untrack(|| e.read(me, Packages::FOLDER.index).to_js_string());
    if !folder.is_empty() {
        let url = drive_url(&folder).unwrap_or_else(|| e.resolve_url(me, &folder));
        return Platform::of(e)
            .file_of(&url)
            .filter(|_| !is_remote(&url))
            .map(Store::new)
            .ok_or_else(|| format!("the folder {folder} is not on this device"));
    }
    let app = e.untrack(|| e.read(me, Packages::APP.index).to_js_string());
    if app.is_empty() {
        return Err("name the folder or the app the packages are kept for".into());
    }
    let app = app.as_str();
    if !ljos_packages::is_app_name(app) {
        return Err(format!("the app {app:?} is not a folder's name"));
    }
    Store::for_app(app).ok_or_else(|| "this system has no data directory for applications".into())
}

/// What the application takes, from `kinds`, `maxBytes` and `maxEntries`.
fn policy(e: &Engine, me: ObjectId) -> Result<Policy, String> {
    let (kinds, bytes, entries) = e.untrack(|| {
        (
            e.deep_copy(&e.read(me, Packages::KINDS.index)),
            e.read(me, Packages::MAX_BYTES.index)
                .as_number()
                .unwrap_or(0.0),
            e.read(me, Packages::MAX_ENTRIES.index)
                .as_number()
                .unwrap_or(0.0),
        )
    });
    let mut policy = Policy::new();
    match &kinds {
        Value::Undefined | Value::Null => {}
        Value::Map(fields) => {
            for (kind, extension) in fields.iter() {
                let Value::String(extension) = extension else {
                    return Err(format!("kinds: the extension of {kind} is not text"));
                };
                policy = policy.kind(kind.as_str(), extension.as_str());
            }
        }
        _ => return Err("kinds is not an object of kinds and extensions".into()),
    }
    if bytes >= 1.0 {
        policy = policy.max_bytes(bytes as u64);
    }
    if entries >= 1.0 {
        policy = policy.max_entries(entries as usize);
    }
    Ok(policy)
}

fn warn(e: &Engine, what: &str) {
    e.log(LogLevel::Warning, CATEGORY, format!("QML Packages: {what}"));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn named(root: &str) -> Shown {
        let mut shown = Shown::default();
        shown.name(Some(PathBuf::from(root)));
        shown
    }

    #[test]
    fn a_drive_path_is_a_file_url_and_anything_else_is_resolved() {
        assert_eq!(
            drive_url(r"C:\Users\a\100%.ljplug").as_deref(),
            Some("file:///C:/Users/a/100%25.ljplug")
        );
        assert_eq!(
            drive_url("d:/p.ljplug").as_deref(),
            Some("file:///d:/p.ljplug")
        );
        for not in ["p.ljplug", "/p.ljplug", "file:///C:/p", "C:p", "1:/p", ""] {
            assert_eq!(drive_url(not), None, "{not}");
        }
        assert_eq!(
            url_path(&drive_url(r"C:\a b\x.ljplug").unwrap()),
            Some(PathBuf::from("C:/a b/x.ljplug"))
        );
    }

    #[test]
    fn a_read_that_reaches_the_ui_late_does_not_hide_a_later_one() {
        let mut shown = named("/store");
        // Two changes read the list as 1 and then 2; 2's answer arrives first.
        assert!(shown.take(Some(Path::new("/store")), 2));
        assert!(!shown.take(Some(Path::new("/store")), 1));
        assert!(shown.take(Some(Path::new("/store")), 3));
    }

    #[test]
    fn a_read_asked_for_first_is_shown_when_it_was_read_last() {
        // A plain read asked for before a change, but which waited for the
        // change and so saw it, wins over the change's own earlier read.
        let mut shown = named("/store");
        assert!(shown.take(Some(Path::new("/store")), 4));
        assert!(shown.take(Some(Path::new("/store")), 5));
        assert_eq!(shown.number, 5);
    }

    #[test]
    fn a_read_of_a_store_no_longer_named_is_dropped() {
        let mut shown = named("/old");
        shown.name(Some(PathBuf::from("/new")));
        assert!(!shown.take(Some(Path::new("/old")), 7));
        assert!(!shown.take(None, 8));
        assert!(shown.take(Some(Path::new("/new")), 6));
        shown.name(None);
        assert!(!shown.take(Some(Path::new("/new")), 9));
        assert!(shown.take(None, 10));
    }
}
