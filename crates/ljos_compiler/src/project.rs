//! The files a compilation sees: their sources, what the front end makes of
//! them, and the runtime's types.

use std::{
    cell::{Cell, OnceCell, RefCell},
    collections::{BTreeMap, BTreeSet, HashMap, HashSet},
    path::{Path, PathBuf},
    sync::Arc,
};

use ljos_front::{
    AnyOracle,
    discover::{self, Module},
    listed::keyed,
    project::{self, ControlsStyle, is_script, is_shader, join},
};

use ljos_ir::files::{self as file_names, Dialect};

use crate::Error;
use crate::alias::{Aliases, Mount};
use crate::compile::JavaScript;
use crate::style::{controls_style, selectors};

/// The key of the file `key` is a variant of: `dir/+Material/App` of
/// `dir/App`. None for a file in no selector's directory. A selector's
/// directory counts just above the file, as only there is it one.
pub fn plain_of(key: &str) -> Option<String> {
    let (dirs, name) = key.rsplit_once('/')?;
    let mut parts: Vec<&str> = dirs.split('/').collect();
    let before = parts.len();
    while parts.last().is_some_and(|part| part.starts_with('+')) {
        parts.pop();
    }
    (parts.len() < before).then(|| {
        parts.push(name);
        parts.join("/")
    })
}

/// The variant of `dir/name` the selectors choose, the earliest first; a
/// directory of a later one may be inside it.
fn select(
    variants: &BTreeMap<String, String>,
    dir: &str,
    name: &str,
    selectors: &[&str],
) -> Option<String> {
    selectors.iter().enumerate().find_map(|(i, selector)| {
        let sub = join(dir, &format!("+{selector}"));
        select(variants, &sub, name, &selectors[i + 1..]).or_else(|| {
            let key = join(&sub, name);
            variants.contains_key(&key).then_some(key)
        })
    })
}

/// A project walk stops after this many directories, so a root that is not a
/// project (a home directory) cannot stall a build.
const MAX_DIRS: usize = 20_000;

/// The QML files of one project.
///
/// What [`Project::hold`] put aside of a file, for
/// [`Project::release`].
#[must_use]
pub(crate) enum Held {
    /// A variant in a selector's directory, and its text before.
    Variant { key: String, was: Option<String> },
    /// A file, as it was written before, or the variant chosen in its
    /// place.
    File {
        key: String,
        was: Option<String>,
        chosen: Option<String>,
    },
}

/// A file names others by type only (`Button {}` is `Button.qml` beside it,
/// or a type of a module the project describes), so a file is compiled
/// against every file of its project.
#[derive(Debug)]
pub struct Project {
    pub(crate) front: project::Project,
    sources: BTreeMap<String, String>,
    /// The files in `+selector` directories, by key ([`plain_of`]). None is
    /// a file of the project: one is only ever the text of its plain file.
    variants: BTreeMap<String, String>,
    /// Per plain file with a variant in its place, that variant's key.
    chosen: BTreeMap<String, String>,
    /// The text of each plain file a variant is in the place of.
    displaced: BTreeMap<String, String>,
    /// Where each file read from disk is ([`Self::load_roots`]).
    paths: BTreeMap<String, PathBuf>,
    /// The files under the roots that were not read, by key and where
    /// each is, with why ([`Self::left_out`]).
    left_out: BTreeMap<(String, PathBuf), String>,
    /// The keys of a component file that is there and cannot be read, with
    /// its extension and why ([`Self::unreadable`]).
    unreadable: BTreeMap<String, (Dialect, String)>,
    /// The scripts, shaders and declarations that are there and cannot be
    /// read, by key, with why ([`Self::unread_import`]).
    unread_imports: BTreeMap<String, String>,
    /// The keys whose file is `.ljos`, of Ljós's API whatever it imports
    /// (docs/DIALECT.md §4.23); every other file is `.qml`.
    ljos: BTreeSet<String>,
    /// The keys of a directory that has both `Name.qml` and `Name.ljos`
    /// (`file-clash`): the `.ljos` file is read, the `.qml` one left out.
    clashes: BTreeSet<String>,
    /// The JavaScript files, by their path from the root (`content/calc.js`).
    scripts: BTreeMap<String, String>,
    /// The declarations (`calc.d.ts`) beside JavaScript files, by their
    /// path from the root: what a file in Ljós's API reaches the
    /// JavaScript file through (docs/DIALECT.md §5.1, `ts-boundary`).
    declarations: BTreeMap<String, String>,
    /// The shader files (`ripple.wgsl`, `glow.frag`), by their path from
    /// the root: each is a type ([`crate::shader`]).
    shaders: BTreeMap<String, String>,
    pub(crate) oracle: AnyOracle,
    /// The modules told to the front end that are built with C++, with its
    /// files: where a name nothing here has may have been meant to come from.
    native: BTreeMap<String, Vec<String>>,
    /// Every module told to the front end, with QML types or none.
    described: BTreeSet<String>,
    /// The directories a `qmldir` (with a `module` line or not) or a
    /// `CMakeLists.txt` describes, by key: their types are what that says,
    /// not their files.
    module_dirs: BTreeSet<String>,
    /// Names only the context an instance is made in has at run time. Known
    /// once every file is in.
    dynamic: OnceCell<HashSet<String>>,
    /// Per file, the functions of its root object another file may call
    /// in place. Worked out when first asked for.
    callable: RefCell<HashMap<String, Arc<Vec<String>>>>,
    /// Per JavaScript file, what each file that reaches it looks for in it
    /// ([`Self::javascript`]). Read when first asked for.
    javascript: RefCell<HashMap<String, Arc<JavaScript>>>,
    /// The routes the files declare, read when a file is first checked
    /// against them.
    routes: OnceCell<crate::compile::routes::Known>,
    /// One of those is being worked out: it is not to ask for another.
    summarising: Cell<bool>,
    /// For a project [`open`](Self::open)ed: what is known of the tree
    /// before its files are read.
    tree: Option<Tree>,
    /// Where Qt's QML is lowered to Ljós's API as each file comes in
    /// ([`set_compat`](Self::set_compat)): each file as it is written, and
    /// what the pass made of it.
    compat: Option<qml_compat::Lowering>,
    /// The files are compiled to say what is wrong with them, not to run
    /// ([`set_only_checked`](Self::set_only_checked)).
    only_checked: bool,
}

/// A project's tree as a program loads it: the modules are known from the
/// start, a directory's files once something reaches them.
#[derive(Debug)]
struct Tree {
    root: PathBuf,
    /// What the `qmldir` and `CMakeLists.txt` files describe, with the key
    /// of the directory each is in.
    modules: Vec<(String, Module)>,
    /// The directories each of those has its types in.
    module_dirs: Vec<BTreeSet<String>>,
    /// The directories read, by key.
    read: HashSet<String>,
    /// Whether each of `modules` is one an import of its URI sees
    /// ([`counted`]).
    counted: Vec<bool>,
    /// The aliased directories outside the root, read under their keys.
    mounts: Vec<Mount>,
    /// The modules told to the front end, by their place in `modules`.
    told: HashSet<usize>,
    /// What [`resources`] finds, from the same reading.
    resources: Vec<(String, PathBuf)>,
    /// What [`resource_dirs`] finds, from the same reading.
    resource_dirs: Vec<(String, PathBuf)>,
}

/// The error of a link, which [`read_source`] does not follow.
#[derive(Debug, thiserror::Error)]
#[error("{}", file_names::LINK)]
struct NotFollowed;

/// The text of a project's file: the one way every reader of a project's
/// sources takes it, so that none reads what the compile refuses. A link is
/// a file that cannot be read: what it leads to may be outside the project's
/// directory.
///
/// # Errors
/// The file is not there, is a link, is not UTF-8, or the system refuses it
/// ([`why_unread`] says which).
pub fn read_source(path: &Path) -> std::io::Result<String> {
    if path.is_symlink() {
        return Err(std::io::Error::other(NotFollowed));
    }
    std::fs::read_to_string(path)
}

/// Why a project's file that is there was not read, by the error of
/// reading it.
#[must_use]
pub fn why_unread(e: &std::io::Error) -> String {
    if e.get_ref().is_some_and(|e| e.is::<NotFollowed>()) {
        file_names::LINK.to_owned()
    } else if e.kind() == std::io::ErrorKind::InvalidData {
        "not UTF-8".to_owned()
    } else {
        format!("cannot be read: {e}")
    }
}

impl Project {
    pub fn new(oracle: impl Into<AnyOracle>) -> Self {
        Self {
            front: project::Project::new(),
            sources: BTreeMap::new(),
            variants: BTreeMap::new(),
            chosen: BTreeMap::new(),
            displaced: BTreeMap::new(),
            paths: BTreeMap::new(),
            left_out: BTreeMap::new(),
            unreadable: BTreeMap::new(),
            unread_imports: BTreeMap::new(),
            ljos: BTreeSet::new(),
            clashes: BTreeSet::new(),
            scripts: BTreeMap::new(),
            declarations: BTreeMap::new(),
            shaders: BTreeMap::new(),
            oracle: oracle.into(),
            native: BTreeMap::new(),
            described: BTreeSet::new(),
            module_dirs: BTreeSet::new(),
            dynamic: OnceCell::new(),
            callable: RefCell::new(HashMap::new()),
            javascript: RefCell::new(HashMap::new()),
            routes: OnceCell::new(),
            summarising: Cell::new(false),
            tree: None,
            compat: None,
            only_checked: false,
        }
    }

    /// Whether the files are compiled to say what is wrong with them, as
    /// `ljos check` and an editor do, and not to run. A name only Ljós's own
    /// table says a value has not (`font.sparkle`) is then a warning, as Qt
    /// may have it; a program that runs has it not, and refuses the file.
    pub fn set_only_checked(&mut self, only_checked: bool) {
        self.only_checked = only_checked;
    }

    pub(crate) fn is_only_checked(&self) -> bool {
        self.only_checked
    }

    /// The functions of the root object of the file `key` that have a
    /// tier-1 program which writes nothing: what a program of another file
    /// may call in place, when the file is a singleton.
    ///
    /// A function that itself calls one of another file is left out, so
    /// that what this says of a file depends on that file alone and not on
    /// which file was compiled first.
    pub(crate) fn pure_functions(&self, key: &str) -> Arc<Vec<String>> {
        if self.summarising.get() {
            return Arc::default();
        }
        if let Some(known) = self.callable.borrow().get(key) {
            return known.clone();
        }
        self.summarising.set(true);
        let compiled = crate::compile::compile_file(self, key);
        self.summarising.set(false);
        let mut pure: BTreeMap<&str, bool> = BTreeMap::new();
        if let Ok(compiled) = &compiled
            && let Some(root) = compiled
                .file
                .components
                .first()
                .and_then(|component| component.objects.first())
        {
            // In order: the last of a name is the one the object has.
            for function in &root.functions {
                let program = compiled.file.expr(function.expr).tier1.as_ref();
                pure.insert(&function.name, program.is_some_and(|p| !p.writes()));
            }
        }
        let names: Vec<String> = pure
            .into_iter()
            .filter(|(_, pure)| *pure)
            .map(|(name, _)| name.to_string())
            .collect();
        let names = Arc::new(names);
        self.callable
            .borrow_mut()
            .insert(key.to_string(), names.clone());
        names
    }

    /// Adds the file `key` (its path from the root without `.qml`). A file
    /// with syntax errors is kept for what did parse; only one the parser
    /// gave up on is unknown to the others. What was wrong with it is
    /// [`front`](Self::front)`().diagnostics(key)`.
    pub fn add(&mut self, key: &str, source: impl Into<String>) {
        let source = source.into();
        if let Some(plain) = plain_of(key) {
            self.variants.insert(key.to_string(), source);
            self.settle(&plain);
        } else if self.chosen.contains_key(key) {
            self.displaced.insert(key.to_string(), source);
        } else {
            self.put(key, source);
        }
    }

    /// Adds the `.ljos` file `key`: as [`add`](Self::add), in Ljós's API
    /// whatever it imports, and never lowered (docs/DIALECT.md §4.23).
    pub fn add_ljos(&mut self, key: &str, source: impl Into<String>) {
        self.ljos.insert(key.to_string());
        self.add(key, source);
    }

    /// Adds the file `key` with the extension `dialect` says, whatever
    /// extension it had before.
    pub fn add_as(&mut self, key: &str, dialect: Dialect, source: impl Into<String>) {
        match dialect {
            Dialect::Ljos => self.add_ljos(key, source),
            Dialect::Qml => {
                self.ljos.remove(key);
                self.add(key, source);
            }
        }
    }

    /// Adds the component file `name` (its path from the root, with its
    /// extension), as its extension says: its key, or none when `name` is
    /// not a `.qml` or `.ljos` file.
    pub fn add_file(&mut self, name: &str, source: impl Into<String>) -> Option<String> {
        let (key, dialect) = file_names::split(name)?;
        self.add_as(key, dialect, source);
        Some(key.to_string())
    }

    /// Which extension the file `key` has: `.ljos` for one
    /// [`add_ljos`](Self::add_ljos) or a read from disk gave, else `.qml`.
    #[must_use]
    pub fn dialect(&self, key: &str) -> Dialect {
        if self.ljos.contains(key) {
            Dialect::Ljos
        } else {
            Dialect::Qml
        }
    }

    /// The file `key`'s name as it is on disk, relative to its root:
    /// `parts/Gauge.ljos`.
    #[must_use]
    pub fn file_name(&self, key: &str) -> String {
        self.dialect(key).file_name(key)
    }

    /// The keys of the files that have a `.qml` and a `.ljos` file of one
    /// name in one directory (`file-clash`), in order.
    pub fn clashes(&self) -> impl Iterator<Item = &str> {
        self.clashes.iter().map(String::as_str)
    }

    /// Says whether `key` is one of [`clashes`](Self::clashes) now, for a
    /// project whose files change after they were read.
    pub(crate) fn set_clash(&mut self, key: &str, clashes: bool) {
        if clashes {
            self.clashes.insert(key.to_owned());
        } else {
            self.clashes.remove(key);
        }
    }

    /// The component file of `key` that is there and cannot be read: its
    /// extension, and why. It has the name all the same, so the file of the
    /// other extension beside it is not read; a later root's file of the
    /// key is.
    pub fn unreadable(&self, key: &str) -> Option<(Dialect, &str)> {
        self.unreadable
            .get(key)
            .map(|(dialect, why)| (*dialect, why.as_str()))
    }

    /// The keys that have an [`unreadable`](Self::unreadable) file, in order.
    pub(crate) fn unreadable_keys(&self) -> impl Iterator<Item = &str> {
        self.unreadable.keys().map(String::as_str)
    }

    /// Says what [`unreadable`](Self::unreadable) of `key` is now, for a
    /// project whose files change after they were read.
    pub(crate) fn set_unreadable(&mut self, key: &str, unreadable: Option<(Dialect, String)>) {
        match unreadable {
            Some(unreadable) => self.unreadable.insert(key.to_owned(), unreadable),
            None => self.unreadable.remove(key),
        };
    }

    /// Why the script, the shader or the declarations at `path` (from the
    /// root, with the suffix) are there and were not read. None once one is
    /// in, a later root's too.
    pub fn unread_import(&self, path: &str) -> Option<&str> {
        self.unread_imports.get(path).map(String::as_str)
    }

    /// Every [`unread_import`](Self::unread_import): the paths, in order,
    /// each with why.
    pub fn unread_imports(&self) -> impl Iterator<Item = (&str, &str)> {
        self.unread_imports
            .iter()
            .map(|(path, why)| (path.as_str(), why.as_str()))
    }

    /// Says what [`unread_import`](Self::unread_import) of `path` is now
    /// ([`why_unread`]), for a project whose files are read elsewhere or
    /// change after they were read.
    pub fn set_unread_import(&mut self, path: &str, why: Option<String>) {
        match why {
            Some(why) => self.unread_imports.insert(path.to_owned(), why),
            None => self.unread_imports.remove(path),
        };
    }

    /// Every [`unread_import`](Self::unread_import) as it is now, for
    /// [`put_unread_imports`](Self::put_unread_imports) once what is added
    /// for a moment is out again: adding one forgets why it was not read.
    pub(crate) fn keep_unread_imports(&self) -> BTreeMap<String, String> {
        self.unread_imports.clone()
    }

    /// Puts back what [`keep_unread_imports`](Self::keep_unread_imports)
    /// gave.
    pub(crate) fn put_unread_imports(&mut self, kept: BTreeMap<String, String>) {
        self.unread_imports = kept;
    }

    /// The file of `key`, a component file's or an import's, that is there
    /// and cannot be read: its name, and why.
    pub(crate) fn unread_file(&self, key: &str) -> Option<(String, &str)> {
        self.unreadable(key)
            .map(|(dialect, why)| (dialect.file_name(key), why))
            .or_else(|| self.unread_import(key).map(|why| (key.to_owned(), why)))
    }

    /// The text of the script, the shader or the declarations at `path`, to
    /// be added as `key`. One that is there and cannot be read is
    /// [`left_out`](Self::left_out), of the first root that has it.
    fn read_imported(&mut self, path: &Path, key: &str) -> Option<String> {
        match read_source(path) {
            Ok(text) => Some(text),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
            Err(_) if self.unread_imports.contains_key(key) => None,
            Err(e) => {
                let why = why_unread(&e);
                self.unread_imports.insert(key.to_owned(), why.clone());
                self.left_out.insert((key.to_owned(), path.to_owned()), why);
                None
            }
        }
    }

    /// Lowers each file written against Qt's API to Ljós's as it comes in,
    /// those already in too (docs/adr/0004-compat-lowering-before-the-ir.md).
    /// What the front end, the compiler and the IR see of such a file is
    /// its lowered text; [`written`](Self::written) is the file as it is.
    /// Files that name one another are lowered together or not at all
    /// ([`qml_compat::group`]). Set it once the files are in: each file
    /// put while it is on decides its group again.
    pub fn set_compat(&mut self, lower: bool) {
        if self.compat.is_some() == lower {
            return;
        }
        if !lower {
            let Some(lowering) = self.compat.take() else {
                return;
            };
            let (written, generated) = lowering.into_written();
            for (key, written) in written {
                self.put_text(&key, written);
            }
            for path in generated {
                self.drop_script(&path);
            }
            return;
        }
        let mut lowering = qml_compat::Lowering::new();
        // A `.ljos` file is Ljós's API already: the pass never sees it.
        for (key, text) in &self.sources {
            if !self.ljos.contains(key) {
                lowering.put(key, text.clone());
            }
        }
        self.compat = Some(lowering);
        self.settle_compat();
    }

    /// What the compat pass made of the file `key`, with the files it is
    /// lowered together with: none when it was not given the file
    /// ([`set_compat`](Self::set_compat)).
    pub fn lowering(&self, key: &str) -> Option<&qml_compat::Outcome> {
        self.compat.as_ref()?.lowering(key)
    }

    /// Whether the compat pass lowered the file `key` to Ljós's API: what
    /// the front end and the compiler see of it is the lowered text.
    #[must_use]
    pub fn lowered(&self, key: &str) -> bool {
        matches!(self.lowering(key), Some(qml_compat::Outcome::Lowered(_)))
    }

    /// Whether the file `key` is read in Ljós's API: a `.ljos` file, or a
    /// `.qml` one the compat pass lowered (docs/DIALECT.md §4.23, §6). What
    /// a file imports never makes it one: a `.qml` file that imports
    /// `Ljos.Ui` is Qt's QML with an error, `qml-ljos-syntax`.
    #[must_use]
    pub fn in_ljos_api(&self, key: &str) -> bool {
        self.dialect(key) == Dialect::Ljos || self.lowered(key)
    }

    /// How the scripts of the file `key` are read, but for what its `pragma
    /// Scripts` says, which the parser reads itself.
    pub(crate) fn scripts_read_as(&self, key: &str) -> ljos_syntax::Scripts {
        ljos_syntax::Scripts::of(self.in_ljos_api(key))
    }

    /// The file `key` as it is written, which [`source`](Self::source) is
    /// but for a file the compat pass lowered.
    pub fn written(&self, key: &str) -> Option<&str> {
        self.compat
            .as_ref()
            .and_then(|lowering| lowering.written(key))
            .or_else(|| self.source(key))
    }

    /// Whether the project has a file of the key `key`: a file of its own,
    /// a variant in a selector's directory, or a plain file a variant is in
    /// the place of.
    pub(crate) fn holds(&self, key: &str) -> bool {
        self.sources.contains_key(key)
            || self.variants.contains_key(key)
            || self.chosen.contains_key(key)
    }

    /// Puts `text` in the place of the file `key` until
    /// [`release`](Self::release) puts back what was there: the file as it
    /// was written, or the variant the selectors chose in its place, with
    /// the plain file that variant displaced left as it is.
    pub(crate) fn hold(&mut self, key: &str, text: &str) -> Held {
        let key = key.to_owned();
        if plain_of(&key).is_some() {
            let was = self.variants.get(&key).cloned();
            self.add(&key, text);
            return Held::Variant { key, was };
        }
        let chosen = self.chosen.remove(&key);
        let was = match chosen {
            Some(_) => None,
            None => self.written(&key).map(str::to_owned),
        };
        self.put(&key, text.to_owned());
        Held::File { key, was, chosen }
    }

    /// Puts back what [`hold`](Self::hold) put aside.
    pub(crate) fn release(&mut self, held: Held) {
        match held {
            Held::Variant {
                key,
                was: Some(was),
            } => self.add(&key, was),
            Held::Variant { key, was: None } => self.remove(&key),
            Held::File {
                key,
                chosen: Some(variant),
                ..
            } => {
                let text = self.variants[&variant].clone();
                self.chosen.insert(key.clone(), variant);
                self.put(&key, text);
            }
            Held::File {
                key,
                was: Some(was),
                chosen: None,
            } => self.put(&key, was),
            Held::File {
                key,
                was: None,
                chosen: None,
            } => self.forget(&key),
        }
    }

    /// The project as the compat pass reads it: a file's types are the
    /// files beside it, and those of the project's modules and directories
    /// it imports, as the front end finds them ([`crate::Roots`] too).
    pub(crate) fn around(&self) -> Around<'_> {
        Around {
            front: &self.front,
            sources: &self.sources,
            ljos: &self.ljos,
            paths: &self.paths,
            tree: self.tree.as_ref(),
            described: &self.described,
            native: &self.native,
            module_dirs: &self.module_dirs,
            scripts: &self.scripts,
            oracle: &self.oracle,
        }
    }

    /// The lowering, with the project as the compat pass reads it: what the
    /// lowering does not hold.
    fn compat_parts(&mut self) -> Option<(&mut qml_compat::Lowering, Around<'_>)> {
        let Self {
            compat,
            front,
            sources,
            ljos,
            paths,
            tree,
            described,
            native,
            module_dirs,
            scripts,
            oracle,
            ..
        } = self;
        let lowering = compat.as_mut()?;
        let around = Around {
            front,
            sources,
            ljos,
            paths,
            tree: tree.as_ref(),
            described,
            native,
            module_dirs,
            scripts,
            oracle,
        };
        Some((lowering, around))
    }

    /// Marks the files that read `what`; whether there was one, so that
    /// the groups are to settle.
    fn compat_changed(&mut self, what: qml_compat::Changed<'_>) -> bool {
        self.compat
            .as_mut()
            .is_some_and(|lowering| lowering.changed(what))
    }

    /// Lowers what changed, and gives the front end each file as its group
    /// is lowered, where that changed, and the project the rows modules
    /// the lowered files import.
    fn settle_compat(&mut self) {
        let Some((lowering, around)) = self.compat_parts() else {
            return;
        };
        for script in lowering.settle(&around) {
            match script {
                qml_compat::ScriptEdit::Put { path, text } => self.put_script(&path, text),
                qml_compat::ScriptEdit::Drop(path) => self.drop_script(&path),
            }
        }
        let Some(lowering) = &self.compat else {
            return;
        };
        let changed: Vec<(String, String)> = lowering
            .keys()
            .filter_map(|key| {
                let text = lowering.compiled(key)?;
                (self.sources.get(key).map(String::as_str) != Some(text))
                    .then(|| (key.to_string(), text.to_string()))
            })
            .collect();
        for (key, text) in changed {
            self.put_text(&key, text);
        }
    }

    fn put(&mut self, key: &str, source: String) {
        let lowered = self.compat.is_some() && !self.ljos.contains(key);
        let Some(lowering) = self.compat.as_mut().filter(|_| lowered) else {
            self.put_text(key, source);
            return;
        };
        lowering.put(key, source);
        self.settle_compat();
    }

    fn put_text(&mut self, key: &str, source: String) {
        // The front end keeps what it can; the errors are its to record.
        // A `.ljos` file has the prelude and its TC39 imports there.
        let _ = if self.ljos.contains(key) {
            self.front.add_ljos(key, &source)
        } else {
            self.front.add(key, &source)
        };
        self.sources.insert(key.to_string(), source);
        self.dynamic = OnceCell::new();
        self.routes = OnceCell::new();
        self.callable.get_mut().clear();
    }

    /// Puts in the place of the file `plain` what the running selectors
    /// choose: the file itself where they choose no variant.
    fn settle(&mut self, plain: &str) {
        let selectors = selectors(self.front.controls_style());
        let selectors: Vec<&str> = selectors.iter().map(String::as_str).collect();
        let (dir, name) = plain.rsplit_once('/').unwrap_or(("", plain));
        let variant = select(&self.variants, dir, name, &selectors);
        match variant {
            Some(variant) => {
                if !self.chosen.contains_key(plain)
                    && let Some(text) = self.sources.remove(plain)
                {
                    // As written: it is lowered again when it is put back.
                    let text = self
                        .compat
                        .as_ref()
                        .and_then(|lowering| lowering.written(plain))
                        .map_or(text, str::to_owned);
                    self.displaced.insert(plain.to_string(), text);
                }
                let text = self.variants[&variant].clone();
                self.chosen.insert(plain.to_string(), variant);
                self.put(plain, text);
            }
            None if self.chosen.remove(plain).is_some() => match self.displaced.remove(plain) {
                Some(text) => self.put(plain, text),
                None => self.forget(plain),
            },
            None => {}
        }
    }

    /// Adds the JavaScript file at `path` (from the root, with its suffix).
    /// A QML file that imports it by path is compiled with it.
    /// A script of the path of a lowered file's rows module takes that
    /// module's place, and the file's tables stay ListModels.
    pub fn add_script(&mut self, path: &str, source: impl Into<String>) {
        self.unread_imports.remove(path);
        self.disown(path);
        self.put_script(path, source.into());
        if self.compat_changed(qml_compat::Changed::Script(path)) {
            self.settle_compat();
        }
    }

    fn put_script(&mut self, path: &str, source: String) {
        let made = crate::controller::files(path, &source);
        self.scripts.insert(path.to_string(), source);
        self.javascript.get_mut().remove(path);
        self.callable.get_mut().clear();
        self.put_controllers(path, made);
    }

    /// Puts in the files of the Controllers the module at `path` exports
    /// ([`crate::controller`]), or the type the shader at `path` is
    /// ([`crate::shader`]), in the place of those it made before.
    fn put_controllers(&mut self, path: &str, made: Vec<(String, String)>) {
        let stale: Vec<String> = self
            .sources
            .keys()
            .filter(|key| key.rsplit_once('/').is_some_and(|(dir, _)| dir == path))
            .filter(|key| !made.iter().any(|(made, _)| made == *key))
            .cloned()
            .collect();
        for key in stale {
            self.forget(&key);
        }
        for (key, text) in made {
            if self.sources.get(&key) != Some(&text) {
                self.put_text(&key, text);
            }
        }
    }

    /// Adds the shader file at `path` (from the root, with its suffix): the
    /// type a file names by an import of it (`import "ripple.wgsl" as
    /// Ripple`), whose properties are its uniforms ([`crate::shader`]).
    pub fn add_shader(&mut self, path: &str, source: impl Into<String>) {
        self.unread_imports.remove(path);
        let source = source.into();
        let made = crate::shader::files(path, &source);
        self.shaders.insert(path.to_string(), source);
        // The type a shader file is is written in Ljós's API (`import
        // Ljos.Ui`), which a `.qml` file may not import.
        for (key, _) in &made {
            self.ljos.insert(key.clone());
        }
        self.put_controllers(path, made);
    }

    /// Forgets the shader file at `path`, and the type it is.
    pub fn remove_shader(&mut self, path: &str) {
        if self.shaders.remove(path).is_some() {
            self.put_controllers(path, Vec::new());
        }
    }

    /// The shader files: their paths from the root, and their text.
    pub fn shaders(&self) -> impl Iterator<Item = (&str, &str)> {
        self.shaders.iter().map(|(k, v)| (k.as_str(), v.as_str()))
    }

    /// The text of the shader file at `path`.
    pub fn shader(&self, path: &str) -> Option<&str> {
        self.shaders.get(path).map(String::as_str)
    }

    /// The keys of the shader files the files import and the project does
    /// not have.
    pub fn unread_shaders(&self) -> Vec<String> {
        self.front
            .imported_shaders()
            .into_iter()
            .filter(|key| !self.shaders.contains_key(key))
            .collect()
    }

    /// Adds the declarations at `path` (`calc.d.ts`) of the JavaScript
    /// file beside them.
    pub fn add_declarations(&mut self, path: &str, source: impl Into<String>) {
        self.unread_imports.remove(path);
        self.declarations.insert(path.to_string(), source.into());
    }

    /// The declarations beside JavaScript files: their paths from the
    /// root, and their text.
    pub fn declarations(&self) -> impl Iterator<Item = (&str, &str)> {
        self.declarations
            .iter()
            .map(|(k, v)| (k.as_str(), v.as_str()))
    }

    /// The text of the declarations at `path`.
    pub fn declaration(&self, path: &str) -> Option<&str> {
        self.declarations.get(path).map(String::as_str)
    }

    /// The JavaScript files: their paths from the root, and their text.
    pub fn scripts(&self) -> impl Iterator<Item = (&str, &str)> {
        self.scripts.iter().map(|(k, v)| (k.as_str(), v.as_str()))
    }

    /// The text of the JavaScript file at `path`.
    pub fn script(&self, path: &str) -> Option<&str> {
        self.scripts.get(path).map(String::as_str)
    }

    /// What there is to say of the JavaScript file at `path`, whose text is
    /// `source`: any number of files may reach it, and it is read once.
    pub(crate) fn javascript(&self, path: &str, source: &str) -> Arc<JavaScript> {
        self.javascript
            .borrow_mut()
            .entry(path.to_owned())
            .or_insert_with(|| Arc::new(crate::compile::read_javascript(path, source)))
            .clone()
    }

    /// [`scripts`](Self::scripts) without those the compat pass wrote
    /// beside the files it lowered: what the project was given.
    pub fn own_scripts(&self) -> impl Iterator<Item = (&str, &str)> {
        self.scripts().filter(|(path, _)| !self.wrote_script(path))
    }

    /// [`script`](Self::script), when the project was given it.
    pub fn own_script(&self, path: &str) -> Option<&str> {
        self.script(path).filter(|_| !self.wrote_script(path))
    }

    /// Whether the compat pass wrote the script at `path`.
    fn wrote_script(&self, path: &str) -> bool {
        self.compat.as_ref().is_some_and(|l| l.wrote(path))
    }

    /// The keys of the scripts that the files, the scripts and the
    /// declarations of the project name and it does not have: what they
    /// import, for its types alone too, as they are checked against it, and
    /// the modules their Workers run. Beside them, the paths of the
    /// declarations (`calc.d.ts`) it does not have of the JavaScript files
    /// named, read already or not: such a file need not have any, so one
    /// that is not there is no fault. What is added for either may name
    /// others, so this is asked again after they are added. Both at once, as
    /// each needs every import read.
    pub fn unread_scripts(&self) -> (Vec<String>, Vec<String>) {
        let named = self.named_scripts();
        let declarations = named
            .iter()
            .filter_map(|key| crate::script::module::declarations_of(key))
            .filter(|path| !self.declarations.contains_key(path))
            .collect();
        let scripts = named
            .into_iter()
            .filter(|key| !self.scripts.contains_key(key))
            .collect();
        (scripts, declarations)
    }

    /// The keys of the scripts the files, the scripts and the declarations
    /// name, each once.
    fn named_scripts(&self) -> BTreeSet<String> {
        let mut named: BTreeSet<String> = self.front.imported_scripts().into_iter().collect();
        for (key, source) in &self.sources {
            named.extend(
                crate::compile::worker_modules(source, self.scripts_read_as(key))
                    .iter()
                    .map(|path| self.front.import_dir(key, path)),
            );
        }
        for (key, text) in &self.scripts {
            named.extend(crate::script::written_imports(key, text));
        }
        for (key, text) in &self.declarations {
            named.extend(crate::script::module::written_imports(key, text));
        }
        named
    }

    /// Forgets the JavaScript file at `path`. A lowered file whose rows
    /// module is at that path is lowered again, and given it.
    pub fn remove_script(&mut self, path: &str) {
        self.unread_imports.remove(path);
        self.disown(path);
        self.drop_script(path);
        if self.compat_changed(qml_compat::Changed::Script(path)) {
            self.settle_compat();
        }
    }

    /// Forgets that the pass wrote the script at `path`.
    fn disown(&mut self, path: &str) {
        if let Some(lowering) = &mut self.compat {
            lowering.disown(path);
        }
    }

    fn drop_script(&mut self, path: &str) {
        if self.scripts.remove(path).is_some() {
            self.javascript.get_mut().remove(path);
            self.callable.get_mut().clear();
            self.put_controllers(path, Vec::new());
        }
    }

    /// Forgets the file `key`. What a module was said to have stays said.
    pub fn remove(&mut self, key: &str) {
        if let Some(plain) = plain_of(key) {
            self.variants.remove(key);
            self.paths.remove(key);
            self.settle(&plain);
            return;
        }
        if self.chosen.contains_key(key) {
            self.displaced.remove(key);
            self.paths.remove(key);
            return;
        }
        self.forget(key);
    }

    fn forget(&mut self, key: &str) {
        self.ljos.remove(key);
        self.clashes.remove(key);
        self.front.remove(key);
        self.sources.remove(key);
        self.paths.remove(key);
        if let Some(generated) = self.compat.as_mut().and_then(|l| l.forget(key)) {
            for path in generated {
                self.drop_script(&path);
            }
            self.settle_compat();
        }
        self.dynamic = OnceCell::new();
        self.routes = OnceCell::new();
        self.callable.get_mut().clear();
    }

    /// Says the module `uri` has the type `name`, which is the file `file`.
    pub fn add_type(&mut self, uri: &str, name: &str, file: &str) {
        self.callable.get_mut().clear();
        self.front.add_type(uri, name, file);
    }

    /// What the `qmldir` file of the directory `dir` (a key, empty for the
    /// root) says: the scripts it lists, and the types of the module it
    /// names. Add the files it names first.
    pub fn add_qmldir(&mut self, dir: &str, text: &str) {
        let listed = self.add_listed(dir, text);
        // A directory import needs no `module` line: a qmldir without one
        // still names the directory's types, beside those of its files.
        let described = (self.module_dirs.insert(dir.to_string()) || listed)
            && self.compat_changed(qml_compat::Changed::Dir(dir));
        let module = discover::qmldir(text).is_some_and(|module| self.add_module(dir, &module));
        if described || module {
            self.settle_compat();
        }
    }

    /// Says which scripts and types the `qmldir` in `dir` lists, whose text
    /// is `text`; whether its types differ from what was said before.
    fn add_listed(&mut self, dir: &str, text: &str) -> bool {
        let scripts = keyed(dir, discover::qmldir_scripts(text));
        self.front.set_directory_scripts(dir, scripts);
        self.callable.get_mut().clear();
        self.front
            .set_directory_types(dir, discover::qmldir_types(text))
    }

    /// What to add to the report of a name nothing here has, in a project
    /// with modules whose C++ does not run here.
    pub(crate) fn native_note(&self) -> Option<String> {
        let notes: Vec<String> = self
            .native
            .iter()
            .map(|(uri, files)| {
                format!(
                    "module {uri} is built with C++ that does not run here ({}): \
                     give it a stand-in with --alias {uri}=DIR, or a Rust module",
                    files.join(", ")
                )
            })
            .collect();
        (!notes.is_empty()).then(|| notes.join("; "))
    }

    /// Tells the front end the module `module` of the directory `dir`;
    /// whether a file lowered before imports it, so that it is to settle.
    /// It is marked, not lowered: the files are lowered as they settle,
    /// once, against every module told before then.
    fn add_module(&mut self, dir: &str, module: &Module) -> bool {
        if !module.native.is_empty() {
            self.native
                .insert(module.uri.clone(), module.native.clone());
        }
        self.described.insert(module.uri.clone());
        self.module_dirs.insert(dir.to_string());
        for ty in &module.types {
            let file = join(dir, &ty.path);
            let file = file_names::stem(&file);
            if !self.front.has(file) {
                continue;
            }
            if module.internal.contains(&ty.name) {
                self.callable.get_mut().clear();
                self.front.add_internal_type(&module.uri, &ty.name, file);
            } else {
                self.add_type(&module.uri, &ty.name, file);
            }
        }
        // Whether the script was read is asked where one is used: the
        // import that would tell of one that is not there is not written.
        let scripts = keyed(dir, module.scripts.clone());
        self.front.add_module_scripts(&module.uri, scripts);
        let importers = self.compat_changed(qml_compat::Changed::Module(&module.uri));
        // A file that imports the directory by path read its files as its
        // types, and may have brought in a name the module now has.
        self.compat_changed(qml_compat::Changed::Dir(dir)) | importers
    }

    /// Every `.qml` file under `root`, and the modules its `qmldir` and
    /// `CMakeLists.txt` files describe.
    pub fn load(root: &Path, oracle: impl Into<AnyOracle>) -> Result<Self, Error> {
        Self::load_roots(&[root], oracle)
    }

    /// Every file under each of `roots`, keyed by its path from its own
    /// root, as [`load`](Self::load) reads one: the import path of an
    /// application whose QML is in more than one tree. A file of one root
    /// may import a module another root's `qmldir` describes. Where two
    /// roots have a file of the same key the earlier root's is kept, as
    /// the first import path that has a module is the one used.
    pub fn load_roots(roots: &[&Path], oracle: impl Into<AnyOracle>) -> Result<Self, Error> {
        Self::load_roots_aliased(roots, &Aliases::new(), &[], oracle)
    }

    /// As [`load_roots`](Self::load_roots), with each module of `aliases`
    /// imported from its directory alone. `mounts` are the directories
    /// outside the roots an alias may name; the ones `aliases` names are
    /// read under their keys.
    pub fn load_roots_aliased(
        roots: &[&Path],
        aliases: &Aliases,
        mounts: &[Mount],
        oracle: impl Into<AnyOracle>,
    ) -> Result<Self, Error> {
        // A program chooses its style as it starts, as Qt's does; a
        // scenario or a tool that adds files itself chooses one or none.
        let style = controls_style(
            |name| std::env::var(name).ok(),
            |path| std::fs::read_to_string(path).ok(),
        );
        Self::load_roots_with(roots, aliases, mounts, style, oracle.into())
    }

    /// As [`load_roots`](Self::load_roots), with `style` behind
    /// `import QtQuick.Controls` in place of the one the program would
    /// choose as it starts: a build's, which also reads the program's own
    /// configuration file ([`crate::built_controls_style`]).
    pub fn load_roots_styled(
        roots: &[&Path],
        style: Option<ControlsStyle>,
        oracle: impl Into<AnyOracle>,
    ) -> Result<Self, Error> {
        Self::load_roots_with(roots, &Aliases::new(), &[], style, oracle.into())
    }

    fn load_roots_with(
        roots: &[&Path],
        aliases: &Aliases,
        mounts: &[Mount],
        style: Option<ControlsStyle>,
        oracle: AnyOracle,
    ) -> Result<Self, Error> {
        let mut project = Self::new(oracle);
        let mut found = Vec::new();
        for root in roots {
            project.load_root(root, "", &mut found)?;
        }
        for mount in active(mounts, aliases) {
            project.load_root(&mount.dir, &mount.prefix, &mut found)?;
        }
        // Every file is in first: a module of one root may name a file
        // another root has.
        for ((dir, _, module), counted) in found.iter().zip(counted(&found, aliases)) {
            // A module no import sees still describes its directory.
            project.module_dirs.insert(dir.clone());
            // Compat is off while a project loads, so nothing is lowered
            // again.
            if counted {
                project.add_module(dir, module);
            }
        }
        project.front.set_controls_style(style);
        project.settle_all();
        Ok(project)
    }

    /// The files of `texts` (paths from the application's root,
    /// `/`-separated, as [`crate::sources::PackSources`] carries them),
    /// read as [`load_roots`](Self::load_roots) reads a directory, with
    /// `style` behind `import QtQuick.Controls`. Nothing is read from
    /// the disk: for a program whose user changes it, whose files are
    /// the ones it was built from with its user's over them. Where a
    /// file has no URL of its own it is `file:///{key}.qml`
    /// ([`add_disk_root`](Self::add_disk_root)).
    pub fn load_texts(
        texts: &BTreeMap<String, String>,
        style: Option<ControlsStyle>,
        oracle: impl Into<AnyOracle>,
    ) -> Self {
        Self::load_texts_with(texts, style, oracle.into())
    }

    fn load_texts_with(
        texts: &BTreeMap<String, String>,
        style: Option<ControlsStyle>,
        oracle: AnyOracle,
    ) -> Self {
        let mut project = Self::new(oracle);
        project.add_disk_root();
        let mut by_dir: BTreeMap<&str, Vec<String>> = BTreeMap::new();
        for path in texts.keys() {
            let (dir, name) = path.rsplit_once('/').unwrap_or(("", path));
            by_dir.entry(dir).or_default().push(name.to_owned());
        }
        for (path, text) in texts {
            if let Some(read) = file_names::gives_way_to(path, |name| texts.contains_key(name)) {
                let key = file_names::stem(path).to_owned();
                project.clashes.insert(key.clone());
                project
                    .left_out
                    .insert((key, PathBuf::from(path)), file_names::read_in_place(&read));
            } else if file_names::is_component_file(path) {
                project.add_file(path, text.as_str());
            } else if is_script(path) {
                project.add_script(path, text.as_str());
            } else if is_shader(path) {
                project.add_shader(path, text.as_str());
            }
        }
        let mut found = Vec::new();
        for (dir, names) in &by_dir {
            let at = |name: &str| {
                if dir.is_empty() {
                    name.to_owned()
                } else {
                    format!("{dir}/{name}")
                }
            };
            for name in declared_beside(names, dir.is_empty()) {
                if let Some(text) = texts.get(&at(name)) {
                    project.add_declarations(&at(name), text.as_str());
                }
            }
            let qmldir = texts.get(&at("qmldir")).map(String::as_str);
            let cmake = texts.get(&at("CMakeLists.txt")).map(String::as_str);
            if let Some(text) = qmldir {
                project.module_dirs.insert((*dir).to_owned());
                project.add_listed(dir, text);
            }
            for module in described_by(Path::new(dir), qmldir, cmake).0 {
                found.push(((*dir).to_owned(), PathBuf::from(dir), module));
            }
        }
        for ((dir, _, module), counted) in found.iter().zip(counted(&found, &Aliases::new())) {
            project.module_dirs.insert(dir.clone());
            if counted {
                project.add_module(dir, module);
            }
        }
        project.front.set_controls_style(style);
        project.settle_all();
        project
    }

    /// Chooses the style behind `import QtQuick.Controls` for the files
    /// compiled from now on.
    pub fn set_controls_style(&mut self, style: Option<ControlsStyle>) {
        self.front.set_controls_style(style);
        // What `import QtQuick.Controls` lowers to depends on it.
        if self.compat_changed(qml_compat::Changed::Style) {
            self.settle_compat();
        }
        self.settle_all();
    }

    fn settle_all(&mut self) {
        let plain: BTreeSet<String> = self.variants.keys().filter_map(|k| plain_of(k)).collect();
        for plain in plain {
            self.settle(&plain);
        }
    }

    /// Says the files of the directory `dir` on disk are added under the
    /// key `prefix` (`""` for a root), so that an import naming it, or a
    /// directory below it, by its `file:` URL finds them. A root loaded or
    /// opened is said already.
    pub fn add_place(&mut self, dir: &Path, prefix: &str) {
        // The URL a file's own `Qt.resolvedUrl` makes has the absolute
        // path with `.` and `..` taken out, and a link left as it is;
        // the path with the links followed is the other way to write it.
        let absolute = std::path::absolute(dir).unwrap_or_else(|_| dir.to_owned());
        let mut clean = PathBuf::new();
        for part in absolute.components() {
            match part {
                std::path::Component::CurDir => {}
                std::path::Component::ParentDir => {
                    clean.pop();
                }
                part => clean.push(part),
            }
        }
        self.front.add_place(&clean.to_string_lossy(), prefix);
        if let Ok(real) = clean.canonicalize() {
            self.front.add_place(&real.to_string_lossy(), prefix);
        }
    }

    /// Says a `file:` URL under no other place names the key its path is
    /// (`file:///a/b` is `a/b`): where the engine puts a file it has no
    /// URL of its own for, `file:///{key}.qml`, as one read from a pack.
    /// Only for such a source: where files have their own URLs,
    /// `file:///a/b` is the directory `/a/b` on disk.
    pub fn add_disk_root(&mut self) {
        self.front.add_place("", "");
    }

    /// Reads the files under `root`, keyed below `prefix`, and adds the
    /// modules its directories describe to `found`.
    fn load_root(
        &mut self,
        root: &Path,
        prefix: &str,
        found: &mut Vec<(String, PathBuf, Module)>,
    ) -> Result<(), Error> {
        let dirs = scan(root).map_err(|source| Error::Io {
            path: root.to_owned(),
            source,
        })?;
        self.add_place(root, prefix);
        let key = |path: &Path| key_under(root, prefix, path);
        // What earlier roots gave; those keys are not replaced.
        let earlier: HashSet<String> = self
            .sources
            .keys()
            .chain(self.variants.keys())
            .cloned()
            .collect();
        let earlier_scripts: HashSet<String> = self.scripts.keys().cloned().collect();
        let mut left_out = Vec::new();
        // What this root gave, so a `.qml` file beside the `.ljos` one of
        // its name is told apart from one an earlier root has.
        // One that cannot be read has its name too: with why, for it.
        let mut read_here: HashMap<String, (PathBuf, Option<String>)> = HashMap::new();
        for (dir, names) in &dirs {
            // Of two files of one name, the first is the one read.
            let component_files = file_names::Dialect::READ_ORDER
                .into_iter()
                .flat_map(|dialect| {
                    names
                        .iter()
                        .filter(move |name| file_names::Dialect::of(name) == Some(dialect))
                });
            for name in component_files {
                let path = dir.join(name);
                let Some(key) = key(&path) else {
                    continue;
                };
                if let Some((first, unread)) = read_here.get(&key) {
                    let why = file_names::left_for(&first.to_string_lossy(), unread.as_deref());
                    left_out.push((key.clone(), path, why));
                    self.clashes.insert(key);
                    continue;
                }
                let text = match read_source(&path) {
                    Ok(text) => text,
                    Err(e) => {
                        let why = why_unread(&e);
                        if !earlier.contains(&key) {
                            let dialect = Dialect::of(name).unwrap_or_default();
                            self.unreadable
                                .entry(key.clone())
                                .or_insert((dialect, why.clone()));
                            read_here.insert(key.clone(), (path.clone(), Some(why.clone())));
                        }
                        left_out.push((key, path, why));
                        continue;
                    }
                };
                if !earlier.contains(&key) {
                    if name.ends_with(".ljos") {
                        self.add_ljos(&key, text);
                    } else {
                        self.add(&key, text);
                    }
                    read_here.insert(key.clone(), (path.clone(), None));
                    self.paths.insert(key, path);
                }
            }
            for name in names.iter().filter(|name| is_script(name)) {
                let path = dir.join(name);
                let Some(key) = key(&path) else {
                    continue;
                };
                if !earlier_scripts.contains(&key)
                    && let Some(text) = self.read_imported(&path, &key)
                {
                    self.add_script(&key, text);
                }
            }
            for name in names.iter().filter(|name| is_shader(name)) {
                let path = dir.join(name);
                let Some(key) = key(&path) else {
                    continue;
                };
                if !self.shaders.contains_key(&key)
                    && let Some(text) = self.read_imported(&path, &key)
                {
                    self.add_shader(&key, text);
                }
            }
            // Only a root keyed under no prefix is the project's root.
            let at_root = key(dir).is_some_and(|k| k.is_empty());
            for name in declared_beside(names, at_root) {
                let path = dir.join(name);
                let Some(key) = key(&path) else {
                    continue;
                };
                if !self.declarations.contains_key(&key)
                    && let Some(text) = self.read_imported(&path, &key)
                {
                    self.add_declarations(&key, text);
                }
            }
        }
        let earlier_left_out: HashSet<String> =
            self.left_out.keys().map(|(key, _)| key.clone()).collect();
        for (key, path, why) in left_out {
            if !earlier.contains(&key) && !earlier_left_out.contains(&key) {
                self.left_out.insert((key, path), why);
            }
        }
        for (dir, names) in &dirs {
            let Some(dir_key) = key(dir) else {
                continue;
            };
            // A qmldir names the directory's types, with a `module` line
            // or without one.
            if names.iter().any(|name| name == "qmldir") {
                self.module_dirs.insert(dir_key.clone());
            }
            let qmldir = read_beside(dir, names, "qmldir");
            if let Some(text) = &qmldir {
                self.add_listed(&dir_key, text);
            }
            for module in described(dir, names, qmldir.as_deref()).0 {
                found.push((dir_key.clone(), dir.clone(), module));
            }
        }
        Ok(())
    }

    /// The project under `root` as a program loads it: no QML file is
    /// read until something [`reach`](Self::reach)es it, so a file
    /// nothing reaches costs nothing. What the `qmldir` and
    /// `CMakeLists.txt` files describe is known from the start, as Qt
    /// knows the modules on its import path, and so are the JavaScript
    /// files, as a script may import one from anywhere.
    pub fn open(root: &Path, oracle: impl Into<AnyOracle>) -> Result<Self, Error> {
        Self::open_aliased(root, &Aliases::new(), &[], oracle)
    }

    /// As [`open`](Self::open), with each module of `aliases` imported
    /// from its directory alone. `mounts` are the directories outside the
    /// root an alias may name; the ones `aliases` names are read, as the
    /// root is, under their keys.
    pub fn open_aliased(
        root: &Path,
        aliases: &Aliases,
        mounts: &[Mount],
        oracle: impl Into<AnyOracle>,
    ) -> Result<Self, Error> {
        Self::open_with(root, aliases, mounts, oracle.into())
    }

    fn open_with(
        root: &Path,
        aliases: &Aliases,
        mounts: &[Mount],
        oracle: AnyOracle,
    ) -> Result<Self, Error> {
        let mounts: Vec<Mount> = active(mounts, aliases).cloned().collect();
        let mut project = Self::new(oracle);
        let mut found = Vec::new();
        let mut resources = Vec::new();
        let places = std::iter::once((root, ""))
            .chain(mounts.iter().map(|m| (m.dir.as_path(), m.prefix.as_str())));
        for (base, prefix) in places {
            let dirs = scan(base).map_err(|source| Error::Io {
                path: base.to_owned(),
                source,
            })?;
            project.add_place(base, prefix);
            for (dir, names) in &dirs {
                let Some(dir_key) = key_under(base, prefix, dir) else {
                    continue;
                };
                for name in names.iter().filter(|name| is_script(name)) {
                    let path = dir.join(name);
                    if let Some(key) = key_under(base, prefix, &path)
                        && let Some(text) = project.read_imported(&path, &key)
                    {
                        project.add_script(&key, text);
                    }
                }
                // A shader is small and is a type only by its import, so
                // each is read as scripts are, whether reached or not.
                for name in names.iter().filter(|name| is_shader(name)) {
                    let path = dir.join(name);
                    if let Some(key) = key_under(base, prefix, &path)
                        && let Some(text) = project.read_imported(&path, &key)
                    {
                        project.add_shader(&key, text);
                    }
                }
                for name in declared_beside(names, dir_key.is_empty()) {
                    let path = dir.join(name);
                    if let Some(key) = key_under(base, prefix, &path)
                        && let Some(text) = project.read_imported(&path, &key)
                    {
                        project.add_declarations(&key, text);
                    }
                }
                // A qmldir names the directory's types, with a `module`
                // line or without one, as `load_root` reads it.
                if names.iter().any(|name| name == "qmldir") {
                    project.module_dirs.insert(dir_key.clone());
                }
                let qmldir = read_beside(dir, names, "qmldir");
                if let Some(text) = &qmldir {
                    project.add_listed(&dir_key, text);
                }
                let (described, kept) = described(dir, names, qmldir.as_deref());
                resources.extend(
                    kept.into_iter()
                        .filter(|file| file.path.is_file())
                        .map(|file| file.after(found.len())),
                );
                found.extend(
                    described
                        .into_iter()
                        .map(|m| (dir_key.clone(), dir.clone(), m)),
                );
            }
        }
        let counted = counted(&found, aliases);
        let resource_dirs = addressed(&found, &counted);
        let resources = named(&resources, &building(&found, &counted, aliases));
        let modules: Vec<(String, Module)> = found
            .into_iter()
            .map(|(dir, _, module)| (dir, module))
            .collect();
        let module_dirs = modules
            .iter()
            .map(|(dir, module)| {
                let types = module.types.iter();
                // A file beside what describes the module sees its types.
                types
                    .map(|ty| project::directory(&join(dir, &ty.path)).to_owned())
                    .chain(std::iter::once(dir.clone()))
                    .collect()
            })
            .collect();
        project.tree = Some(Tree {
            root: root.to_owned(),
            modules,
            module_dirs,
            counted,
            mounts,
            read: HashSet::new(),
            told: HashSet::new(),
            resources,
            resource_dirs,
        });
        project.front.set_controls_style(controls_style(
            |name| std::env::var(name).ok(),
            |path| std::fs::read_to_string(path).ok(),
        ));
        project.settle_all();
        Ok(project)
    }

    /// Reads what the file `key` needs to be compiled, in a project
    /// [`open`](Self::open)ed: the files of its directory, which are its
    /// types, and what they import (directories, the project's modules,
    /// the style the controls are), until nothing new is needed. A module
    /// is read whole, as its files see each other. The file itself is
    /// followed again, as a save may have given it an import.
    ///
    /// The keys of the files read. A project read whole reads nothing.
    pub fn reach(&mut self, key: &str) -> Vec<String> {
        let Some(mut tree) = self.tree.take() else {
            return Vec::new();
        };
        let mut read = Vec::new();
        let mut dirs = vec![project::directory(key).to_owned()];
        let mut follow: Vec<String> = Vec::new();
        if self.front.has(key) {
            follow.push(key.to_owned());
        }
        let mut wanted: BTreeSet<usize> = BTreeSet::new();
        loop {
            if let Some(dir) = dirs.pop() {
                // A directory outside the tree is not the project's.
                if dir.starts_with("..") || dir.starts_with('/') || !tree.read.insert(dir.clone()) {
                    continue;
                }
                // Its `qmldir` may list a file of another directory.
                dirs.extend(self.front.listed_directories(&dir).map(str::to_owned));
                let new = self.read_dir(&tree.root, &tree.mounts, &dir);
                follow.extend(new.iter().cloned());
                read.extend(new);
                for (i, at) in tree.module_dirs.iter().enumerate() {
                    if at.contains(&dir) && wanted.insert(i) {
                        dirs.extend(at.iter().cloned());
                    }
                }
                continue;
            }
            let Some(file) = follow.pop() else {
                break;
            };
            let Some(summary) = self.front.summary(&file) else {
                continue;
            };
            // TC39's imports of a `.ljos` file: the directory a file of
            // components or a directory of them is in. A script is read by
            // the import it is lowered to.
            for import in &summary.module_imports {
                match ljos_front::imports::resolve(&self.front, &file, &import.specifier) {
                    ljos_front::imports::Resolved::Script(_) => {}
                    ljos_front::imports::Resolved::File(key) => {
                        dirs.push(project::directory(&key).to_owned());
                    }
                    ljos_front::imports::Resolved::Directory(key) => {
                        dirs.push(key.trim_end_matches('/').to_owned());
                    }
                }
            }
            // What the prelude gives a `.ljos` file is as if imported.
            let prelude: &[&str] = if summary.prelude() {
                ljos_front::imports::PRELUDE
            } else {
                &[]
            };
            let written = summary
                .imports
                .iter()
                .filter_map(|import| match &import.source {
                    project::Source::Module(uri) => Some(uri.as_str()),
                    project::Source::Path(_) => None,
                });
            for uri in prelude.iter().copied().chain(written) {
                // `import QtQuick.Controls` is the style's types first.
                let style = self.front.controls_style().map(|s| s.name.as_str());
                let style = style.filter(|_| uri == "QtQuick.Controls");
                for (i, (_, module)) in tree.modules.iter().enumerate() {
                    if (module.uri == uri || Some(module.uri.as_str()) == style) && wanted.insert(i)
                    {
                        dirs.extend(tree.module_dirs[i].iter().cloned());
                    }
                }
            }
            for import in &summary.imports {
                if let project::Source::Path(path) = &import.source
                    && !is_script(path)
                    && !is_shader(path)
                {
                    let dir = self.front.import_dir(&file, path);
                    // A lowered `import * as P from "./parts/"` keeps its `/`.
                    let dir = match dir.strip_suffix('/') {
                        Some(trimmed) if import.lowered && !trimmed.is_empty() => {
                            trimmed.to_owned()
                        }
                        _ => dir,
                    };
                    dirs.push(dir);
                }
            }
        }
        let mut to_settle = false;
        for i in wanted {
            // A module of the URI that an import does not see is read, as
            // its directory is, but its types are not the URI's.
            if tree.counted[i] && tree.told.insert(i) {
                let (dir, module) = &tree.modules[i];
                to_settle |= self.add_module(dir, module);
            }
        }
        self.tree = Some(tree);
        if to_settle {
            self.settle_compat();
        }
        read
    }

    /// The files the builds of an [`open`](Self::open)ed project keep
    /// inside the program, as [`resources`] finds them under its root;
    /// none for another project.
    pub fn resources(&self) -> &[(String, PathBuf)] {
        self.tree.as_ref().map_or(&[], |tree| &tree.resources)
    }

    /// Each module of an [`open`](Self::open)ed project by the address its
    /// files are under, with the directory they are in, as
    /// [`resource_dirs`] finds them.
    pub fn resource_dirs(&self) -> &[(String, PathBuf)] {
        self.tree.as_ref().map_or(&[], |tree| &tree.resource_dirs)
    }

    /// Whether the directory `dir` (a key) of an [`open`](Self::open)ed
    /// project was read. Every directory of one read whole was.
    pub fn has_read(&self, dir: &str) -> bool {
        self.tree
            .as_ref()
            .is_none_or(|tree| tree.read.contains(dir))
    }

    /// The QML files directly in the directory `dir` that are not in the
    /// project yet, added: their keys.
    fn read_dir(&mut self, root: &Path, mounts: &[Mount], dir: &str) -> Vec<String> {
        let mount = mounts.iter().find(|m| m.path_of(dir).is_some());
        let (base, prefix) = mount.map_or((root, ""), |m| (m.dir.as_path(), m.prefix.as_str()));
        let at = match mount {
            Some(m) => m.path_of(dir).unwrap_or_else(|| m.dir.clone()),
            None if dir.is_empty() => root.to_owned(),
            None => root.join(dir),
        };
        let Ok(entries) = std::fs::read_dir(&at) else {
            return Vec::new();
        };
        let mut paths: Vec<PathBuf> = entries
            .flatten()
            .filter(|e| e.file_type().is_ok_and(|t| t.is_file() || t.is_symlink()))
            .map(|e| e.path())
            .filter(|p| is_component_path(p))
            .collect();
        // Of two files of one name, the first is the one read.
        paths.sort_by_key(|p| {
            let dialect = file_names::Dialect::of(&p.to_string_lossy());
            let order = file_names::Dialect::READ_ORDER;
            (order.iter().position(|d| Some(*d) == dialect), p.clone())
        });
        let mut added = Vec::new();
        let mut unread: HashMap<String, (PathBuf, String)> = HashMap::new();
        for path in paths {
            let Some(key) = key_under(base, prefix, &path) else {
                continue;
            };
            if let Some((first, why)) = unread.get(&key) {
                let why = file_names::left_for(&first.to_string_lossy(), Some(why));
                self.clashes.insert(key.clone());
                self.left_out.insert((key, path), why);
                continue;
            }
            if self.sources.contains_key(&key) || self.variants.contains_key(&key) {
                if self
                    .paths
                    .get(&key)
                    .is_some_and(|read| read.parent() == path.parent())
                {
                    self.clashes.insert(key.clone());
                    let read = file_names::read_in_place(&self.file_name(&key));
                    self.left_out.insert((key, path), read);
                }
                continue;
            }
            let text = match read_source(&path) {
                Ok(text) => text,
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
                Err(e) => {
                    let why = why_unread(&e);
                    let dialect = Dialect::of(&path.to_string_lossy()).unwrap_or_default();
                    self.unreadable.insert(key.clone(), (dialect, why.clone()));
                    self.left_out
                        .insert((key.clone(), path.clone()), why.clone());
                    unread.insert(key, (path, why));
                    continue;
                }
            };
            if has_extension(&path, file_names::LJOS) {
                self.ljos.insert(key.clone());
            }
            self.add(&key, text);
            self.paths.insert(key.clone(), path);
            added.push(key);
        }
        // What is in a selector's directory is the place of a file here, so
        // it comes with them; `added` names the plain file, which is what
        // anything follows.
        let mut selected: Vec<PathBuf> = std::fs::read_dir(&at)
            .into_iter()
            .flatten()
            .flatten()
            .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
            .filter(|e| e.file_name().to_string_lossy().starts_with('+'))
            .map(|e| e.path())
            .collect();
        selected.sort();
        for sub in selected {
            let Some(sub_key) = key_under(base, prefix, &sub) else {
                continue;
            };
            let new = self.read_dir(root, mounts, &sub_key);
            added.extend(new.iter().filter_map(|key| plain_of(key)));
        }
        added
    }

    /// The files in `+selector` directories: their keys and their text.
    pub fn variants(&self) -> impl Iterator<Item = (&str, &str)> {
        self.variants.iter().map(|(k, v)| (k.as_str(), v.as_str()))
    }

    /// The files, by key, in order.
    pub fn files(&self) -> impl Iterator<Item = &str> {
        self.sources.keys().map(String::as_str)
    }

    /// The files under the roots [`load_roots`](Self::load_roots) did not
    /// read, in key order, each with where it is and why: one that is not
    /// UTF-8 or cannot be read, a link, which is not followed so that the
    /// project stays in its directory, and the component file of the other
    /// extension beside the one that has the name. A script, a shader and
    /// the declarations of a script are among them, by their paths from the
    /// root with the suffix.
    pub fn left_out(&self) -> impl Iterator<Item = (&str, &Path, &str)> {
        self.left_out
            .iter()
            .map(|((key, path), why)| (key.as_str(), path.as_path(), why.as_str()))
    }

    /// The path the file `key` was read from: none for a file
    /// [`add`](Self::add)ed as text.
    pub fn path(&self, key: &str) -> Option<&Path> {
        let key = self.chosen.get(key).map_or(key, String::as_str);
        self.paths.get(key).map(PathBuf::as_path)
    }

    /// The path the file `key` itself was read from, a variant chosen in
    /// its place or not: none for a file [`add`](Self::add)ed as text.
    pub(crate) fn own_path(&self, key: &str) -> Option<&Path> {
        self.paths.get(key).map(PathBuf::as_path)
    }

    pub fn source(&self, key: &str) -> Option<&str> {
        self.sources.get(key).map(String::as_str)
    }

    pub fn oracle(&self) -> &AnyOracle {
        &self.oracle
    }

    /// What the front end makes of the files.
    pub fn front(&self) -> &project::Project {
        &self.front
    }

    pub(crate) fn routes(&self) -> &crate::compile::routes::Known {
        self.routes
            .get_or_init(|| crate::compile::routes::known(self))
    }

    pub(crate) fn dynamic_names(&self) -> &HashSet<String> {
        self.dynamic
            .get_or_init(|| self.front.dynamic_names(&self.oracle))
    }
}

/// A file a build keeps inside the program, as its `CMakeLists.txt` says.
struct Kept {
    address: String,
    path: PathBuf,
    /// The place of the module that lists it (`RESOURCES`) among the
    /// modules read with it; none for one kept by itself
    /// (`qt_add_resources`).
    module: Option<usize>,
}

impl Kept {
    /// This file, its module counted among `before` more read ahead of it.
    fn after(mut self, before: usize) -> Self {
        self.module = self.module.map(|i| i + before);
        self
    }
}

/// The files of `kept` the program names by an address: each kept by
/// itself, and each of a module whose build is the module's ([`building`]).
fn named(kept: &[Kept], building: &[bool]) -> Vec<(String, PathBuf)> {
    kept.iter()
        .filter(|file| file.module.is_none_or(|i| building[i]))
        .map(|file| (file.address.clone(), file.path.clone()))
        .collect()
}

/// What the builds under one of several roots keep inside the program
/// ([`root_files`]).
#[derive(Debug, Default)]
pub struct RootFiles {
    /// Every file they keep, whether or not it has an address: those of a
    /// module no import sees are still beside its QML.
    pub kept: Vec<PathBuf>,
    /// The files the program names by an address, as [`resources`] gives
    /// them.
    pub resources: Vec<(String, PathBuf)>,
    /// The modules by address, as [`resource_dirs`] gives them.
    pub resource_dirs: Vec<(String, PathBuf)>,
}

/// What the builds under each of `roots` keep inside the program, for a
/// program of all of them: which directory is a module's is chosen over
/// the roots together, as [`Project::load_roots`] chooses it.
///
/// # Errors
/// One of `roots` cannot be read, with its path.
pub fn root_files(roots: &[&Path]) -> Result<Vec<RootFiles>, (PathBuf, std::io::Error)> {
    let mut found = Vec::new();
    let mut read = Vec::new();
    for &root in roots {
        let first = found.len();
        let mut kept = Vec::new();
        for (dir, names) in scan(root).map_err(|e| (root.to_owned(), e))? {
            let Some(dir_key) = key_under(root, "", &dir) else {
                continue;
            };
            let qmldir = read_beside(&dir, &names, "qmldir");
            let (modules, files) = described(&dir, &names, qmldir.as_deref());
            kept.extend(
                files
                    .into_iter()
                    .filter(|file| file.path.is_file())
                    .map(|file| file.after(found.len())),
            );
            found.extend(
                modules
                    .into_iter()
                    .map(|m| (dir_key.clone(), dir.clone(), m)),
            );
        }
        read.push((first..found.len(), kept));
    }
    let aliases = Aliases::new();
    let counted = counted(&found, &aliases);
    let building = building(&found, &counted, &aliases);
    Ok(read
        .into_iter()
        .map(|(modules, kept)| RootFiles {
            resources: named(&kept, &building),
            resource_dirs: addressed(&found[modules.clone()], &counted[modules]),
            kept: kept.into_iter().map(|file| file.path).collect(),
        })
        .collect())
}

fn files_of(root: &Path) -> std::io::Result<RootFiles> {
    let mut files = root_files(&[root]).map_err(|(_, e)| e)?;
    Ok(files.pop().unwrap_or_default())
}

/// The files a project's builds keep inside the program (`RESOURCES` of a
/// module, `qt_add_resources`), by the address the program names each by
/// (`qrc:/qt/qml/Thermostat/icons/close.svg`) and where each is on disk. A
/// file the build names that is not there is left out, as is one of a
/// stand-in for a module: a build that is neither in the directory an
/// import sees ([`resource_dirs`]) nor in one above it.
pub fn resources(root: &Path) -> std::io::Result<Vec<(String, PathBuf)>> {
    files_of(root).map(|files| files.resources)
}

/// Each module under `root` by the address a program names its files under
/// (`qrc:/qt/qml/<uri as a path>`, or the build's `RESOURCE_PREFIX`), with
/// the directory that describes it: a file there is at that address whether
/// or not the build lists it.
///
/// Where two directories describe one module, the one an import of it sees
/// is the module's: the other's files are not at its address.
pub fn resource_dirs(root: &Path) -> std::io::Result<Vec<(String, PathBuf)>> {
    files_of(root).map(|files| files.resource_dirs)
}

/// Which of the modules of `found` have a build whose `RESOURCES` are at
/// the module's address: each an import sees, and one described above the
/// directory an import sees, as the top `CMakeLists.txt` of a project
/// describes the module in `App/`. That build is no stand-in: the files it
/// lists are where it is, and no other directory has them.
fn building(found: &[(String, PathBuf, Module)], counted: &[bool], aliases: &Aliases) -> Vec<bool> {
    found
        .iter()
        .zip(counted)
        .map(|((dir_key, dir, m), seen)| {
            *seen
                || match aliases.get(&m.uri) {
                    Some(target) => {
                        std::fs::canonicalize(dir).is_ok_and(|real| target.starts_with(real))
                    }
                    None => {
                        dir_key.is_empty()
                            || m.uri.replace('.', "/").starts_with(&format!("{dir_key}/"))
                    }
                }
        })
        .collect()
}

/// Each module of `found` an import sees by its address, with its
/// directory.
fn addressed(found: &[(String, PathBuf, Module)], counted: &[bool]) -> Vec<(String, PathBuf)> {
    found
        .iter()
        .zip(counted)
        .filter(|(_, seen)| **seen)
        .map(|((_, dir, m), _)| (m.address(""), dir.clone()))
        .collect()
}

/// The text of the file `name` of `dir`, whose files are `names`.
fn read_beside(dir: &Path, names: &[String], name: &str) -> Option<String> {
    let is_there = names.iter().any(|n| n == name);
    is_there
        .then(|| std::fs::read_to_string(dir.join(name)).ok())
        .flatten()
}

/// The modules the `qmldir` of `dir`, whose text is `qmldir`, and its
/// `CMakeLists.txt` describe, and the files the latter keeps inside the
/// program.
fn described(dir: &Path, names: &[String], qmldir: Option<&str>) -> (Vec<Module>, Vec<Kept>) {
    let cmake = read_beside(dir, names, "CMakeLists.txt");
    described_by(dir, qmldir, cmake.as_deref())
}

/// The modules a directory's `qmldir` and `CMakeLists.txt` texts
/// describe, and the files the latter keeps inside the program (under
/// `dir`).
fn described_by(dir: &Path, qmldir: Option<&str>, cmake: Option<&str>) -> (Vec<Module>, Vec<Kept>) {
    let mut modules: Vec<Module> = Vec::new();
    let mut resources = Vec::new();
    if let Some(text) = qmldir {
        modules.extend(discover::qmldir(text));
    }
    if let Some(text) = cmake {
        let at = |path: &str| dir.join(path.strip_prefix("./").unwrap_or(path));
        let mut built = discover::cmake(text);
        for module in &mut built {
            module.yield_to(&modules);
        }
        for (i, module) in built.iter().enumerate() {
            for file in &module.resources {
                resources.push(Kept {
                    address: module.address(file),
                    path: at(file),
                    module: Some(modules.len() + i),
                });
            }
        }
        for kept in discover::kept(text) {
            resources.push(Kept {
                address: kept.address,
                path: at(&kept.path),
                module: None,
            });
        }
        modules.extend(built);
    }
    (modules, resources)
}

/// The modules the `qmldir` and `CMakeLists.txt` of `dir` describe.
pub fn described_in(dir: &Path) -> Vec<Module> {
    let names: Vec<String> = std::fs::read_dir(dir)
        .map(|read| {
            read.flatten()
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .collect()
        })
        .unwrap_or_default();
    let qmldir = read_beside(dir, &names, "qmldir");
    described(dir, &names, qmldir.as_deref()).0
}

/// The mounts of `mounts` an alias of `aliases` names.
fn active<'a>(mounts: &'a [Mount], aliases: &'a Aliases) -> impl Iterator<Item = &'a Mount> {
    mounts
        .iter()
        .filter(|m| aliases.iter().any(|(_, dir)| dir == m.dir))
}

/// What the compat pass reads of a project: all of it but the lowering,
/// so that the lowering settles against it.
#[derive(Clone, Copy)]
pub(crate) struct Around<'p> {
    front: &'p project::Project,
    sources: &'p BTreeMap<String, String>,
    ljos: &'p BTreeSet<String>,
    paths: &'p BTreeMap<String, PathBuf>,
    tree: Option<&'p Tree>,
    described: &'p BTreeSet<String>,
    native: &'p BTreeMap<String, Vec<String>>,
    module_dirs: &'p BTreeSet<String>,
    scripts: &'p BTreeMap<String, String>,
    oracle: &'p AnyOracle,
}

impl<'p> Around<'p> {
    pub(crate) fn locals_of(
        self,
        key: &'p str,
        held: Box<dyn qml_compat::Held + 'p>,
    ) -> Locals<'p> {
        Locals {
            around: self,
            key,
            held,
            // The program's own types, as the checker has them.
            natives: crate::OracleNatives::new(self.oracle),
        }
    }

    /// The root object of the file `key` from its text, None where that is
    /// not in.
    fn root_in(&self, key: &str) -> Option<Option<qml_compat::Root>> {
        let text = self.sources.get(key)?;
        let scripts = ljos_syntax::Scripts::of(self.ljos.contains(key));
        Some(qml_compat::root(text, scripts))
    }

    /// The root object of the file `file` (a key): held, else from its
    /// text if it is in, else from the disk.
    fn root_of(&self, held: &dyn qml_compat::Held, file: &str) -> Option<qml_compat::Root> {
        if let Some(root) = held.root(file) {
            return root;
        }
        if let Some(root) = self.root_in(file) {
            return root;
        }
        let path = match (self.paths.get(file), self.tree) {
            (Some(path), _) => path.clone(),
            (None, Some(tree)) => on_disk(&tree.root.join(file))?,
            (None, None) => return None,
        };
        root_at(&path)
    }

    /// The root object of the type `name` beside the file `key`, which is
    /// the file the `qmldir` there lists by the name or the file of the
    /// name: held, else from its text if it is in, else from the disk, as
    /// the pass lowers one file of a directory before it has the others.
    fn root_beside(
        &self,
        held: &dyn qml_compat::Held,
        key: &str,
        name: &str,
    ) -> Option<qml_compat::Root> {
        let dir = project::directory(key);
        if let project::Listing::File(file) = self.front.listing(key, dir, name)
            && let Some(root) = self.root_of(held, file)
        {
            return Some(root);
        }
        let sibling = join(dir, name);
        if let Some(root) = held.root(&sibling) {
            return root;
        }
        if let Some(root) = self.root_in(&sibling) {
            return root;
        }
        let path = match (self.paths.get(key), self.tree) {
            (Some(path), _) => on_disk(&path.parent()?.join(name))?,
            (None, Some(tree)) => on_disk(&tree.root.join(&sibling))?,
            (None, None) => return None,
        };
        root_at(&path)
    }

    /// The name, with its extension, of the file that is the type `name` of
    /// the directory `dir`, which the file `key` finds: `Map.qml`, or the
    /// `Map.ui.qml` Qt Design Studio writes.
    fn type_file(&self, key: &str, dir: &str, name: &str) -> Option<String> {
        self.component_file(key, dir, name)
            .or_else(|| self.component_file(key, dir, &format!("{name}.ui")))
    }

    /// The path, with its extension, from the directory `dir` to the file
    /// `file` its `qmldir` lists for a type, as [`type_file`](Self::type_file)
    /// finds the file for the file `key`.
    fn listed_file(&self, key: &str, dir: &str, file: &str) -> Option<String> {
        let (of, name) = file.rsplit_once('/').unwrap_or(("", file));
        let file = join(of, &self.component_file(key, of, name)?);
        let path = project::relative(&join(dir, "qmldir"), &file);
        Some(path.strip_prefix("./").unwrap_or(&path).to_owned())
    }

    /// [`type_file`](Self::type_file) of the file whose name without its
    /// extension is `name`: as the project has it, else from the disk, as
    /// [`root_beside`](Self::root_beside) reads.
    fn component_file(&self, key: &str, dir: &str, name: &str) -> Option<String> {
        let file = join(dir, name);
        if self.front.stands_in(&file) {
            return None;
        }
        let named = |path: &Path| Some(path.file_name()?.to_string_lossy().into_owned());
        if let Some(path) = self.paths.get(&file) {
            return named(path);
        }
        if self.front.has(&file) || self.sources.contains_key(&file) {
            let ljos = self
                .front
                .summary(&file)
                .is_some_and(|summary| summary.ljos);
            let dialect = if ljos { Dialect::Ljos } else { Dialect::Qml };
            return Some(dialect.file_name(name));
        }
        let path = match (self.paths.get(key), self.tree) {
            (Some(path), _) if dir == project::directory(key) => {
                on_disk(&path.parent()?.join(name))?
            }
            (_, Some(tree)) => on_disk(&tree.root.join(&file))?,
            (_, None) => return None,
        };
        path.is_file().then(|| named(&path)).flatten()
    }
}

impl qml_compat::Project for Around<'_> {
    fn locals<'a>(
        &'a self,
        key: &'a str,
        held: &'a dyn qml_compat::Held,
    ) -> Box<dyn qml_compat::Locals + 'a> {
        Box::new(self.locals_of(key, Box::new(held)))
    }

    fn module_files(&self, _: &str, uri: &str) -> Vec<String> {
        self.front.module_files(uri).map(str::to_owned).collect()
    }

    fn described(&self, key: &str) -> bool {
        let dir = key.rsplit_once('/').map_or("", |(dir, _)| dir);
        self.module_dirs.contains(dir)
            || self
                .tree
                .is_some_and(|tree| tree.modules.iter().any(|(at, _)| at == dir))
    }

    fn script(&self, _: &str, path: &str) -> Option<qml_compat::ProjectScript<'_>> {
        self.scripts
            .get_key_value(path)
            .map(|(path, text)| qml_compat::ProjectScript {
                path: path.clone(),
                text,
            })
    }
}

/// What the compat pass is told of the project around the file `key`.
pub(crate) struct Locals<'p> {
    around: Around<'p>,
    key: &'p str,
    held: Box<dyn qml_compat::Held + 'p>,
    natives: crate::OracleNatives<'p>,
}

impl qml_compat::Locals for Locals<'_> {
    fn natives(&self) -> Option<&dyn qml_compat::Natives> {
        Some(&self.natives)
    }

    fn controls_style(&self) -> Option<&str> {
        // No style chosen is Basic, as in Qt 6.
        Some(
            self.around
                .front
                .controls_style()
                .map_or(qml_compat::CONTROLS_STYLE, |style| style.name.as_str()),
        )
    }

    fn root(&self, name: &str) -> Option<qml_compat::Root> {
        let held = &*self.held;
        self.around.root_beside(held, self.key, name).or_else(|| {
            // A type of a module the file is a type of, wherever the
            // module's files are, as the front end sees it.
            let front = self.around.front;
            front
                .modules_of(self.key)
                .iter()
                .find_map(|uri| front.imported_type(self.key, uri, name))
                .and_then(|file| self.around.root_of(held, file))
        })
    }

    fn module(&self, uri: &str) -> Option<qml_compat::ProjectModule> {
        if self.around.front.has_module(uri) {
            Some(qml_compat::ProjectModule::Files)
        } else if self.around.described.contains(uri) {
            Some(qml_compat::ProjectModule::Native)
        } else {
            None
        }
    }

    fn imported(&self, from: qml_compat::Imported<'_>, name: &str) -> Option<qml_compat::Root> {
        let front = self.around.front;
        let file = match from {
            qml_compat::Imported::Module(uri) => {
                front.imported_type(self.key, uri, name)?.to_owned()
            }
            qml_compat::Imported::Dir(path) => {
                let dir = front.import_dir(self.key, path);
                match front.listing(self.key, &dir, name) {
                    project::Listing::File(file) => {
                        if let Some(root) = self.around.root_of(&*self.held, file) {
                            return Some(root);
                        }
                    }
                    project::Listing::Hidden => return None,
                    project::Listing::Unlisted => {}
                }
                // A line whose file is not there is no more than a name.
                join(&dir, name)
            }
        };
        self.around.root_of(&*self.held, &file)
    }

    fn project_name(
        &self,
        from: Option<qml_compat::Imported<'_>>,
        name: &str,
    ) -> Option<qml_compat::ProjectName> {
        use qml_compat::{Imported, ProjectName};

        let front = self.around.front;
        let of_module = |uri: &str| {
            if front.module_lists(uri, name) {
                return Some(ProjectName::Script);
            }
            let file = front.imported_type(self.key, uri, name)?;
            (!front.stands_in(file)).then(|| ProjectName::Module(uri.to_owned()))
        };
        let dir = match from {
            Some(Imported::Module(uri)) => return of_module(uri),
            Some(Imported::Dir(path)) => front.import_dir(self.key, path),
            None => project::directory(self.key).to_owned(),
        };
        if front.directory_lists(&dir, name) {
            return Some(ProjectName::Script);
        }
        let listing = front.listing(self.key, &dir, name);
        if let project::Listing::File(file) = listing
            && let Some(path) = self.around.listed_file(self.key, &dir, file)
        {
            return Some(ProjectName::File(path));
        }
        let is_hidden = matches!(listing, project::Listing::Hidden);
        if !is_hidden && let Some(file) = self.around.type_file(self.key, &dir, name) {
            return Some(ProjectName::File(file));
        }
        if from.is_some() {
            return None;
        }
        let modules = front.modules_of(self.key);
        modules.iter().find_map(|uri| of_module(uri))
    }

    fn unlisted(&self, uri: &str, name: &str) -> Option<Option<qml_compat::Root>> {
        let held = &*self.held;
        let mut dirs = Vec::new();
        let mut found = None;
        for key in self.around.front.module_files(uri) {
            let dir = key.rsplit_once('/').map_or("", |(dir, _)| dir);
            if dirs.contains(&dir) {
                continue;
            }
            dirs.push(dir);
            // Which directory's file a file of the module finds is its
            // own's, and the pass is not told which file asks.
            if let Some(root) = self.around.root_beside(held, key, name)
                && found.replace(root).is_some()
            {
                return None;
            }
        }
        Some(found)
    }

    fn imports_type(&self, from: qml_compat::Imported<'_>, name: &str) -> Option<bool> {
        let front = self.around.front;
        let tree = self.around.tree;
        match from {
            qml_compat::Imported::Module(uri) => {
                // C++ the build compiles into the module may register types
                // no file of it is. A project opened has read it into the
                // tree, perhaps before telling the front end.
                let native = self.around.native.contains_key(uri)
                    || tree.is_some_and(|tree| {
                        (tree.modules.iter()).any(|(_, m)| m.uri == uri && !m.native.is_empty())
                    });
                (front.has_module(uri) && !native).then(|| {
                    // A script the module lists is what an expression reads
                    // by the name, before any type.
                    front.imported_type(self.key, uri, name).is_some()
                        || front.module_lists(uri, name)
                })
            }
            qml_compat::Imported::Dir(path) => {
                let dir = front.import_dir(self.key, path);
                // A directory outside the project, or not read yet, may have
                // any type; one a `qmldir` describes names its types there,
                // not by its files.
                let outside = dir.starts_with("..") || dir.starts_with('/');
                let described = self.around.module_dirs.contains(&dir)
                    || tree.is_some_and(|tree| tree.modules.iter().any(|(at, _)| *at == dir));
                let read = tree.is_none_or(|tree| tree.read.contains(&dir));
                let known = read && !described;
                (!outside && known).then(|| {
                    let file = join(&dir, name);
                    front.has(&file)
                        || self.around.sources.contains_key(&file)
                        || self.around.paths.contains_key(&file)
                })
            }
        }
    }
}

/// Which of the modules `found` describes (each with the key and the path
/// of its directory, in the order the roots are read) an import of its URI
/// sees.
///
/// An aliased URI is the module of its directory alone. Otherwise, where
/// a directory is at the URI's own path from a root (`App/Media` for
/// `App.Media`), that is where an import path finds the module, and
/// another directory that names the same URI (a stand-in kept beside the
/// real one) is not seen. A directory there that describes no QML type or
/// script (a module of native code, whose build names only its sources)
/// has nothing for an import to find, and hides nothing. With no such
/// directory every description counts.
fn counted(found: &[(String, PathBuf, Module)], aliases: &Aliases) -> Vec<bool> {
    let home = |uri: &str| uri.replace('.', "/");
    let at_home: HashSet<&str> = found
        .iter()
        .filter(|(dir, _, m)| *dir == home(&m.uri) && !(m.types.is_empty() && m.scripts.is_empty()))
        .map(|(_, _, m)| m.uri.as_str())
        .collect();
    let mut real: HashMap<&Path, Option<PathBuf>> = HashMap::new();
    found
        .iter()
        .map(|(dir_key, dir, m)| match aliases.get(&m.uri) {
            Some(target) => {
                real.entry(dir.as_path())
                    .or_insert_with(|| std::fs::canonicalize(dir).ok())
                    .as_deref()
                    == Some(target)
            }
            None if at_home.contains(m.uri.as_str()) => *dir_key == home(&m.uri),
            None => true,
        })
        .collect()
}

/// A file's key: its path from `root` without `.qml` or `.ljos`, with
/// forward slashes, below `prefix` (`""` for a root of the import path).
fn key_under(root: &Path, prefix: &str, path: &Path) -> Option<String> {
    let relative = path.strip_prefix(root).ok()?;
    let text = relative.to_string_lossy().replace('\\', "/");
    let text = file_names::stem(&text);
    Some(match (prefix, text) {
        ("", _) => text.to_owned(),
        (_, "") => prefix.to_owned(),
        _ => format!("{prefix}/{text}"),
    })
}

/// Directories a walk of a project does not enter: what tools keep for
/// themselves (a name that starts with a dot) and build output, which
/// holds copies of the sources. Every walk of a project's files (the
/// compiler's, the watcher's, the command line's, the authoring
/// server's) takes this one, so they all see one set of files.
#[must_use]
pub fn skipped_dir(name: &str) -> bool {
    name.starts_with('.')
        || matches!(name, "target" | "node_modules" | "build")
        || name.starts_with("build-")
        || name.starts_with("cmake-build")
}

/// Every file below `dir` that `wanted` takes, in the order of their
/// names, outside the directories a walk skips ([`skipped_dir`]). Links to
/// directories are not entered: they can loop. The one walk of a tree of
/// files that every command and tool takes, so `ljos fmt .`, `ljos check
/// .`, the authoring tools and the language server see one set of files.
///
/// # Errors
/// A directory below `dir`, or `dir`, cannot be read.
pub fn files_below(
    dir: &Path,
    wanted: fn(&Path) -> bool,
    out: &mut Vec<PathBuf>,
) -> std::io::Result<()> {
    files_below_naming(dir, wanted, out).map_err(|(_, e)| e)
}

/// [`files_below`], with the place that could not be read: the directory
/// that could not be listed, or the entry whose kind could not be told.
///
/// # Errors
/// A directory below `dir`, or `dir`, cannot be read, with its path.
pub fn files_below_naming(
    dir: &Path,
    wanted: fn(&Path) -> bool,
    out: &mut Vec<PathBuf>,
) -> Result<(), (PathBuf, std::io::Error)> {
    fn at(path: &Path) -> impl FnOnce(std::io::Error) -> (PathBuf, std::io::Error) {
        let path = path.to_owned();
        move |e| (path, e)
    }
    let mut entries: Vec<_> = std::fs::read_dir(dir)
        .and_then(|read| read.collect::<Result<_, _>>())
        .map_err(at(dir))?;
    entries.sort_by_key(std::fs::DirEntry::file_name);
    for entry in entries {
        let path = entry.path();
        let kind = entry.file_type().map_err(at(&path))?;
        if kind.is_dir() {
            if !skipped_dir(&entry.file_name().to_string_lossy()) {
                files_below_naming(&path, wanted, out)?;
            }
        } else if wanted(&path) && path.is_file() {
            out.push(path);
        }
    }
    Ok(())
}

fn has_extension(path: &Path, extension: &str) -> bool {
    path.extension().is_some_and(|x| x == extension)
}

/// Whether `path` is a component file, `.qml` or `.ljos`.
#[must_use]
pub fn is_component_path(path: &Path) -> bool {
    path.file_name()
        .is_some_and(|name| file_names::is_component_file(&name.to_string_lossy()))
}

/// The component file of the key path `stem` (a path without the
/// extension) on disk: the `.ljos` one where there is one, as a run reads
/// it, else the `.qml` one.
fn on_disk(stem: &Path) -> Option<PathBuf> {
    let name = stem.file_name()?.to_string_lossy().into_owned();
    let ljos = stem.with_file_name(Dialect::Ljos.file_name(&name));
    if ljos.is_file() || ljos.is_symlink() {
        return Some(ljos);
    }
    Some(stem.with_file_name(Dialect::Qml.file_name(&name)))
}

/// The root object of the component file at `path`, its scripts read as its
/// extension says.
fn root_at(path: &Path) -> Option<qml_compat::Root> {
    let ljos = Dialect::of(&path.to_string_lossy()) == Some(Dialect::Ljos);
    qml_compat::root(&read_source(path).ok()?, ljos_syntax::Scripts::of(ljos))
}

/// Whether the compile reads `name` as a source: a component file, a
/// script, a shader or declarations.
fn is_source(name: &str) -> bool {
    file_names::is_component_file(name)
        || is_script(name)
        || is_shader(name)
        || name.ends_with(".d.ts")
        || name.ends_with(".d.mts")
}

/// Every directory under the root worth reading, with its file names, in
/// order. A source that is a link is among them, for [`read_source`] to say
/// that it is not followed; no other link is.
fn scan(root: &Path) -> std::io::Result<Vec<(PathBuf, Vec<String>)>> {
    // The root itself has to be there; what is below is read as it can be.
    std::fs::read_dir(root)?;
    let mut out = Vec::new();
    let mut stack = vec![root.to_owned()];
    while let Some(dir) = stack.pop() {
        if out.len() >= MAX_DIRS {
            break;
        }
        let Ok(read) = std::fs::read_dir(&dir) else {
            continue;
        };
        let mut names = Vec::new();
        for entry in read.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            // `file_type` does not follow links, so a link cannot lead the
            // walk out of the project.
            match entry.file_type() {
                Ok(kind) if kind.is_dir() && !skipped_dir(&name) => stack.push(entry.path()),
                Ok(kind) if kind.is_file() => names.push(name),
                Ok(kind) if kind.is_symlink() && is_source(&name) => names.push(name),
                _ => {}
            }
        }
        names.sort();
        out.push((dir, names));
    }
    out.sort();
    Ok(out)
}

/// The file a project declares what its program puts in the root context
/// in (`App::context_property`): ambient declarations,
/// `declare const titlesModel: readonly string[];`, that every file of
/// Ljós's API reads as names in scope (docs/DIALECT.md §5.1). Only the one
/// at the project's root is read.
pub const CONTEXT_DECLARATIONS: &str = "context.d.ts";

/// The declarations among `names`, one directory's files (or paths from the
/// project's root, each matched to the JavaScript file at its own path),
/// that are beside a JavaScript file of theirs: `calc.d.ts` beside
/// `calc.js`, `calc.d.mts` beside `calc.mjs`; and, where `at_root` says
/// `names` are the root's, the context's, [`CONTEXT_DECLARATIONS`]. Every
/// loader reads a directory's declarations through this, so any other lone
/// `.d.ts` (`ljos.d.ts`, `parts/context.d.ts`) is read by none of them.
pub fn declared_beside(names: &[String], at_root: bool) -> impl Iterator<Item = &String> {
    names.iter().filter(move |name| {
        (at_root && name.as_str() == CONTEXT_DECLARATIONS)
            || names.iter().any(|script| {
                crate::script::module::declarations_of(script).is_some_and(|d| d == **name)
            })
    })
}
