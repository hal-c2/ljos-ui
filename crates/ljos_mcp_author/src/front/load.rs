//! Assembling the `ljos_front` project a check needs: the files asked for, the
//! files next to them and in the directories they import, and the modules the
//! project's own `qmldir` and `CMakeLists.txt` files describe.
//!
//! A file refers to others by name only (`Button {}` is `Button.qml` beside
//! it), so a check that sees one file would call every such type unknown.
//! Loading is therefore by need, in this order, each step parsing a file at
//! most once.

use std::{
    cell::OnceCell,
    collections::HashSet,
    path::{Path, PathBuf},
};

use ljos_design::{limits, theme};
use ljos_front::{
    QtTypeOracle, TypeOracle,
    discover::{self, Module, Type},
    listed::keyed,
    project::{Project, Source, Summary, join},
};

/// Whether the file at `path` is written in Ljós's API (`.ljos`).
pub(super) fn is_ljos(path: &Path) -> bool {
    matches!(
        ljos_ir::files::Dialect::of(&path.to_string_lossy()),
        Some(ljos_ir::files::Dialect::Ljos)
    )
}

/// How the scripts of the file at `path` are read, as its extension says.
pub(crate) fn scripts_of(path: &Path) -> ljos_syntax::Scripts {
    ljos_syntax::Scripts::of(is_ljos(path))
}

/// A project tree walk stops after this many directories, so a pathological
/// root (a home directory) cannot stall a tool call.
const MAX_DIRS: usize = 20_000;

pub(super) struct Loader<'r> {
    root: &'r Path,
    pub project: Project,
    /// Keys already parsed (or tried), so no file is read twice.
    added: HashSet<String>,
    dirs: HashSet<PathBuf>,
    /// The directories outside the project whose files are read with it
    /// ([`follow`](Self::follow)).
    followed: Vec<PathBuf>,
    /// URIs of the modules the project describes itself.
    pub modules: HashSet<String>,
    /// Those of them that may have types their description does not list
    /// ([`Module::open`]).
    open_modules: HashSet<String>,
    /// Type names of files that exist but did not parse. A type is not
    /// "unknown" because its file has a syntax error.
    pub broken: HashSet<String>,
    scan: OnceCell<Scan>,
    /// The directories of the modules read from outside the project, with
    /// their file names: where C++ that registers their types would be.
    outside: Vec<(PathBuf, Vec<String>)>,
    /// The capitalised words of the C++ files, the project's and those of
    /// `outside`, that register QML types; None when there were too many
    /// files to read.
    native: OnceCell<Option<HashSet<String>>>,
    spacing_unit: OnceCell<Option<f64>>,
}

impl<'r> Loader<'r> {
    pub fn new(root: &'r Path) -> Self {
        Self {
            root,
            project: Project::new(),
            added: HashSet::new(),
            dirs: HashSet::new(),
            followed: Vec::new(),
            modules: HashSet::new(),
            open_modules: HashSet::new(),
            broken: HashSet::new(),
            scan: OnceCell::new(),
            outside: Vec::new(),
            native: OnceCell::new(),
            spacing_unit: OnceCell::new(),
        }
    }

    /// The key a file has in the project: its path from the root without
    /// `.qml` or `.ljos`, with forward slashes. One outside the project that
    /// is read with it starts with the `..` an import by path reaches it by.
    pub fn key(&self, path: &Path) -> Option<String> {
        let text = match path.strip_prefix(self.root) {
            Ok(relative) => relative.to_string_lossy().replace('\\', "/"),
            Err(_) => self.key_outside(path)?,
        };
        Some(ljos_ir::files::stem(&text).to_owned())
    }

    fn key_outside(&self, path: &Path) -> Option<String> {
        if !self.is_followed(path) {
            return None;
        }
        let shared = self
            .root
            .components()
            .zip(path.components())
            .take_while(|(ours, theirs)| ours == theirs)
            .count();
        // Two disks have no path from one to the other.
        if shared == 0 {
            return None;
        }
        let up = self.root.components().count() - shared;
        let mut parts = vec!["..".to_owned(); up];
        parts.extend(
            path.components()
                .skip(shared)
                .map(|part| part.as_os_str().to_string_lossy().into_owned()),
        );
        Some(parts.join("/"))
    }

    fn is_followed(&self, path: &Path) -> bool {
        self.followed.iter().any(|root| path.starts_with(root))
    }

    /// Where the file or directory of `key` is on disk. None for one that is
    /// not ours to read: outside the project and outside what is followed.
    fn place(&self, key: &str) -> Option<PathBuf> {
        if key.is_empty() {
            return Some(self.root.to_owned());
        }
        if key.starts_with('/') {
            return None;
        }
        let up = key.split('/').take_while(|part| *part == "..").count();
        if up == 0 {
            return Some(self.root.join(key));
        }
        let mut path = self.root.ancestors().nth(up)?.to_owned();
        path.extend(key.split('/').skip(up));
        // Out of the project and back in: its files have keys without `..`.
        let ours = path.starts_with(self.root);
        (self.is_followed(&path) && !ours).then_some(path)
    }

    /// Whether the directory an import of `file` names by `path` is one
    /// that is read: what is in another cannot be said.
    pub fn reads(&self, file: &str, path: &str) -> bool {
        self.place(&self.project.import_dir(file, path)).is_some()
    }

    /// Whether the module `uri` may have types beside those its description
    /// lists.
    pub fn is_open(&self, uri: &str) -> bool {
        self.open_modules.contains(uri)
    }

    /// Records the file `key`, which the caller already parsed.
    pub fn insert(&mut self, key: &str, summary: Option<Summary>) {
        if !self.added.insert(key.to_owned()) {
            return;
        }
        match summary {
            Some(summary) => self.project.insert(key, summary),
            None => self.mark_broken(key),
        }
    }

    /// Records a file that did not parse whole. What did parse stays in the
    /// project, so a component built on it still resolves; only a file with
    /// no root type at all is left out, and then it is `broken`.
    pub fn insert_partial(&mut self, key: &str, path: &Path, text: &str) {
        if !self.added.insert(key.to_owned()) {
            return;
        }
        self.keep(key, path, text);
    }

    fn keep(&mut self, key: &str, path: &Path, text: &str) {
        // The errors are reported for the file asked for, by its own parse.
        let _ = if is_ljos(path) {
            self.project.add_ljos(key, text)
        } else {
            self.project.add(key, text)
        };
        if !self.project.has(key) {
            self.mark_broken(key);
        }
    }

    fn mark_broken(&mut self, key: &str) {
        self.broken
            .insert(ljos_ir::files::component_name(key).to_owned());
    }

    fn add_file(&mut self, path: &Path) {
        let Some(key) = self.key(path) else { return };
        if !self.added.insert(key.clone()) {
            return;
        }
        let Ok(text) = std::fs::read_to_string(path) else {
            self.mark_broken(&key);
            return;
        };
        self.keep(&key, path, &text);
    }

    /// Every `.qml` and `.ljos` file directly in `dir`: they are the types of its
    /// neighbours.
    pub fn add_dir(&mut self, dir: &Path) {
        if !self.dirs.insert(dir.to_owned()) {
            return;
        }
        let Ok(read) = std::fs::read_dir(dir) else {
            return;
        };
        let mut files: Vec<PathBuf> = read
            .flatten()
            .filter(|e| e.file_type().is_ok_and(|t| t.is_file()))
            .map(|e| e.path())
            .filter(|p| {
                p.extension()
                    .and_then(|e| e.to_str())
                    .is_some_and(ljos_ir::files::is_component_extension)
            })
            .collect();
        files.sort();
        for file in files {
            self.add_file(&file);
        }
    }

    /// Follows `import "dir"` into the directories the loaded files import,
    /// and `import "ripple.wgsl" as Ripple` into the shaders they import,
    /// until no new one turns up.
    pub fn settle(&mut self) {
        loop {
            let before = self.dirs.len() + self.added.len();
            self.add_shaders();
            for dir in self.project.directories() {
                if let Some(path) = self.place(&join("", &dir)) {
                    self.add_dir(&path);
                }
            }
            if self.dirs.len() + self.added.len() == before {
                return;
            }
        }
    }

    /// Makes the type each imported shader is (DIALECT.md §4.14): the
    /// compiler writes it as a file under the shader's key, whose
    /// properties are the shader's uniforms, so a check knows them as it
    /// knows any type's.
    fn add_shaders(&mut self) {
        for shader in self.project.imported_shaders() {
            let Some(path) = self.place(&shader) else {
                continue;
            };
            if !self.added.insert(shader.clone()) {
                continue;
            }
            let Ok(source) = ljos_compiler::read_source(&path) else {
                continue;
            };
            for (key, text) in ljos_compiler::shader_type_files(&shader, &source) {
                if self.added.insert(key.clone()) {
                    // The type is in Ljós's API (`import Ljos.Ui`).
                    let _ = self.project.add_ljos(&key, &text);
                }
            }
        }
    }

    /// Reads every `qmldir` and `CMakeLists.txt` in the project and makes the
    /// modules they describe known.
    pub fn discover_modules(&mut self) {
        for (dir, module) in described(self.scan()) {
            self.module(&dir, &module);
        }
        for (dir, text) in qmldirs(self.scan()) {
            self.listed(&dir, &text);
        }
    }

    /// Makes known what the `qmldir` in `dir`, whose text is `text`, lists,
    /// whether or not it names a module.
    fn listed(&mut self, dir: &Path, text: &str) {
        let Some(dir) = self.key(dir) else {
            return;
        };
        let scripts = keyed(&dir, discover::qmldir_scripts(text));
        self.project.set_directory_scripts(&dir, scripts);
        self.project
            .set_directory_types(&dir, discover::qmldir_types(text));
    }

    /// Makes known, by name alone, the types files import that no file of
    /// the project is: `types`, a module and a name each, which the program
    /// registers, and those of the modules below each root of
    /// `import_path`. For after [`discover_modules`](Self::discover_modules),
    /// as a type of the project's own is known for more than its name.
    pub fn name_types(&mut self, types: &[(String, String)], import_path: &[PathBuf]) {
        for (uri, name) in types {
            self.modules.insert(uri.clone());
            self.project.add_named_type(uri, name);
        }
        for module in modules_below(import_path) {
            self.name_module(&module);
        }
    }

    fn name_module(&mut self, module: &Module) {
        for ty in &module.types {
            // One only the module's files have is no name of an import's.
            if !module.internal.contains(&ty.name) {
                self.project.add_named_type(&module.uri, &ty.name);
            }
        }
        self.know(module);
    }

    /// Reads the files behind the modules of `import_path` that the project
    /// uses, so that a type of one is known for what it is built on and not
    /// by its name alone. Only what an import reaches is read, through the
    /// files read for it too: the import path may be as large as Qt's own.
    /// A type whose file cannot be read is known by its name, and one that
    /// is known already stays what it is. A module of Qt's is what the table
    /// says, not the files Qt has there. For after
    /// [`name_types`](Self::name_types), whose types the program registers.
    pub fn follow(&mut self, import_path: &[PathBuf]) {
        // As the root is: a key is the way from one to the other.
        self.followed = import_path
            .iter()
            .filter_map(|dir| dir.canonicalize().ok())
            .collect();
        if self.followed.is_empty() {
            return;
        }
        // `import "../shared"` led nowhere until now.
        self.settle();
        let scans: Vec<Scan> = self.followed.iter().map(|root| scan(root)).collect();
        let mut waiting: Vec<(PathBuf, Module)> = scans
            .iter()
            .flat_map(described)
            .filter(|(_, module)| {
                !QtTypeOracle.has_module(&module.uri) && !QtTypeOracle.stands_in(&module.uri)
            })
            .collect();
        loop {
            let imported = self.imported_modules();
            let (used, rest): (Vec<_>, Vec<_>) = waiting.into_iter().partition(|(dir, module)| {
                imported.contains(&module.uri) || self.dirs.contains(dir)
            });
            waiting = rest;
            if used.is_empty() {
                break;
            }
            for (dir, mut module) in used {
                self.outside.extend(
                    scans
                        .iter()
                        .flat_map(|scan| &scan.dirs)
                        .filter(|(below, _)| below.starts_with(&dir))
                        .cloned(),
                );
                // The project's own first, then the first of the path.
                module
                    .types
                    .retain(|ty| self.project.module_type(&module.uri, &ty.name).is_none());
                module
                    .scripts
                    .retain(|s| !self.project.module_lists(&module.uri, &s.name));
                self.module(&dir, &module);
                // The files beside a type are types to it, listed or not.
                for ty in &module.types {
                    if let Some((_, path)) = self.type_file(&dir, ty)
                        && let Some(beside) = path.parent()
                    {
                        self.add_dir(beside);
                    }
                }
                self.name_module(&module);
            }
            self.settle();
        }
    }

    /// The modules the files read so far import.
    fn imported_modules(&self) -> HashSet<String> {
        self.added
            .iter()
            .filter_map(|key| self.project.summary(key))
            .flat_map(|summary| &summary.imports)
            .filter_map(|import| match &import.source {
                Source::Module(uri) => Some(uri.clone()),
                Source::Path(_) => None,
            })
            .collect()
    }

    /// The key and the path of the file `ty` is, of a module described in
    /// `dir`.
    fn type_file(&self, dir: &Path, ty: &Type) -> Option<(String, PathBuf)> {
        let file = join(&self.key(dir)?, &ty.path);
        let path = self.place(&file)?;
        Some((ljos_ir::files::stem(&file).to_owned(), path))
    }

    fn know(&mut self, module: &Module) {
        self.modules.insert(module.uri.clone());
        if module.open {
            self.open_modules.insert(module.uri.clone());
        }
    }

    fn module(&mut self, dir: &Path, module: &Module) {
        self.know(module);
        for ty in &module.types {
            let Some((key, path)) = self.type_file(dir, ty) else {
                continue;
            };
            self.add_file(&path);
            if !self.project.has(&key) {
                continue;
            }
            if module.internal.contains(&ty.name) {
                self.project.add_internal_type(&module.uri, &ty.name, &key);
            } else {
                self.project.add_type(&module.uri, &ty.name, &key);
            }
        }
        if let Some(dir) = self.key(dir) {
            let scripts = keyed(&dir, module.scripts.clone());
            self.project.add_module_scripts(&module.uri, scripts);
        }
    }

    /// Loads every `.qml` file of the project. A name that is unresolved in
    /// one component may be what another one provides to it at run time, and
    /// that is only knowable with all of them.
    pub fn add_everything(&mut self) {
        let dirs: Vec<PathBuf> = self.scan().dirs.iter().map(|(d, _)| d.clone()).collect();
        for dir in dirs {
            self.add_dir(&dir);
        }
    }

    /// Whether a C++ file of the project, or of a module read with it, may
    /// register a QML type called `name` (`QML_ELEMENT`, `qmlRegisterType`).
    /// Such a type is invisible to a check, which must then not call the name
    /// unknown, nor trust a QML file of the same name to be what is meant.
    pub fn native(&self, name: &str) -> bool {
        self.native
            .get_or_init(|| native_words(self.scan().dirs.iter().chain(&self.outside)))
            .as_ref()
            .is_none_or(|words| words.contains(name))
    }

    /// The pixels the project's spacing steps count in, or None where
    /// that cannot be known.
    pub fn spacing_unit(&self) -> Option<f64> {
        *self
            .spacing_unit
            .get_or_init(|| spacing_unit(self.root, self.scan()))
    }

    fn scan(&self) -> &Scan {
        self.scan.get_or_init(|| scan(self.root))
    }
}

/// `types` with those of the modules below each root of `import_path`: the
/// types [`Loader::name_types`] makes known by name.
pub(super) fn named_types(
    types: &[(String, String)],
    import_path: &[PathBuf],
) -> Vec<(String, String)> {
    let mut named = types.to_vec();
    for module in modules_below(import_path) {
        named.extend(
            module
                .types
                .into_iter()
                .map(|ty| (module.uri.clone(), ty.name)),
        );
    }
    named
}

fn modules_below(import_path: &[PathBuf]) -> impl Iterator<Item = Module> {
    import_path
        .iter()
        .flat_map(|root| described(&scan(root)))
        .map(|(_, module)| module)
}

/// The modules the `qmldir` and `CMakeLists.txt` files of a tree describe,
/// each with the directory it is described in.
fn described(scan: &Scan) -> Vec<(PathBuf, Module)> {
    let mut found: Vec<(PathBuf, Module)> = Vec::new();
    for (dir, names) in &scan.dirs {
        if names.iter().any(|n| n == "qmldir")
            && let Ok(text) = std::fs::read_to_string(dir.join("qmldir"))
            && let Some(module) = discover::qmldir(&text)
        {
            found.push((dir.clone(), module));
        }
        if names.iter().any(|n| n == "CMakeLists.txt")
            && let Ok(text) = std::fs::read_to_string(dir.join("CMakeLists.txt"))
        {
            let mut built = discover::cmake(&text);
            for module in &mut built {
                let beside = found.iter().filter(|(at, _)| at == dir);
                module.yield_to(beside.map(|(_, by)| by));
            }
            found.extend(built.into_iter().map(|m| (dir.clone(), m)));
        }
    }
    found
}

/// The text of each `qmldir` of a tree, by the directory it is in.
fn qmldirs(scan: &Scan) -> Vec<(PathBuf, String)> {
    scan.dirs
        .iter()
        .filter(|(_, names)| names.iter().any(|n| n == "qmldir"))
        .filter_map(|(dir, _)| {
            let text = std::fs::read_to_string(dir.join("qmldir")).ok()?;
            Some((dir.clone(), text))
        })
        .collect()
}

/// The walk of the project tree, and what it knows it did not read.
struct Scan {
    /// Every directory below the root worth reading, with its file names.
    dirs: Vec<(PathBuf, Vec<String>)>,
    /// The walk stopped at [`MAX_DIRS`] with directories left.
    truncated: bool,
    /// A theme file is a link, which the walk does not follow.
    linked_theme: bool,
    /// A directory, an entry of one or an entry's type could not be read,
    /// so what it held is unknown.
    unreadable: bool,
}

fn scan(root: &Path) -> Scan {
    let mut out = Vec::new();
    let mut truncated = false;
    let mut linked_theme = false;
    let mut unreadable = false;
    let mut stack = vec![root.to_owned()];
    while let Some(dir) = stack.pop() {
        if out.len() >= MAX_DIRS {
            truncated = true;
            break;
        }
        let Ok(read) = std::fs::read_dir(&dir) else {
            unreadable = true;
            continue;
        };
        let mut names = Vec::new();
        for entry in read {
            let Ok(entry) = entry else {
                unreadable = true;
                continue;
            };
            let name = entry.file_name().to_string_lossy().into_owned();
            // `file_type` does not follow links, so a link cannot lead the
            // walk out of the project.
            match entry.file_type() {
                Ok(t) if t.is_dir() && !crate::tools::skipped_dir(&name) => {
                    stack.push(entry.path())
                }
                Ok(t) if t.is_file() => names.push(name),
                Ok(t) if t.is_symlink() && name == theme::FILE => linked_theme = true,
                Ok(_) => {}
                Err(_) => unreadable = true,
            }
        }
        out.push((dir, names));
    }
    out.sort();
    Scan {
        dirs: out,
        truncated,
        linked_theme,
        unreadable,
    }
}

/// The one unit every theme of the project gives (docs/theme.md). Which
/// entries use a component is not in the source, so any of the themes may be
/// the one it runs under, and so may none when the root has none. None when
/// those differ, when the unit is 0, when any theme would be refused, or
/// when the walk may have missed one: it stopped at its limit, a theme is a
/// link, or something it met could not be read.
fn spacing_unit(root: &Path, scan: &Scan) -> Option<f64> {
    if scan.truncated || scan.linked_theme || scan.unreadable {
        return None;
    }
    let default = f64::from(limits::SPACING_UNIT_PX);
    let mut units = Vec::new();
    let mut root_has_theme = false;
    for (dir, names) in &scan.dirs {
        if !names.iter().any(|name| name == theme::FILE) {
            continue;
        }
        root_has_theme |= dir == root;
        let file = dir.join(theme::FILE);
        let text = std::fs::read_to_string(&file).ok()?;
        // A running application keeps the theme before a refused one, and
        // that may have had any unit, whether this one names a unit or not.
        let theme = theme::parse(theme::FILE, &text).ok()?;
        theme.check_contrast(None).ok()?;
        units.push(theme.spacing_unit().map_or(default, f64::from));
    }
    if !root_has_theme {
        units.push(default);
    }
    let &unit = units.first()?;
    (unit > 0.0 && units.iter().all(|&other| other == unit)).then_some(unit)
}

/// Bounds for reading C++: a root that is mostly C++ is not ours to slurp.
const MAX_CPP_FILES: usize = 20_000;
const MAX_CPP_BYTES: u64 = 512 * 1024;

fn native_words<'d>(
    dirs: impl Iterator<Item = &'d (PathBuf, Vec<String>)>,
) -> Option<HashSet<String>> {
    let mut words = HashSet::new();
    let mut count = 0;
    for (dir, names) in dirs {
        for name in names {
            let is_cpp = name
                .rsplit_once('.')
                .is_some_and(|(_, ext)| matches!(ext, "h" | "hpp" | "hh" | "cpp" | "cc" | "cxx"));
            if !is_cpp {
                continue;
            }
            count += 1;
            if count > MAX_CPP_FILES {
                return None;
            }
            let path = dir.join(name);
            if std::fs::metadata(&path).is_ok_and(|m| m.len() > MAX_CPP_BYTES) {
                continue;
            }
            let Ok(text) = std::fs::read_to_string(&path) else {
                continue;
            };
            if !(text.contains("QML_") || text.contains("qmlRegister")) {
                continue;
            }
            words.extend(
                text.split(|c: char| !(c.is_alphanumeric() || c == '_'))
                    .filter(|w| w.starts_with(|c: char| c.is_ascii_uppercase()))
                    .map(str::to_owned),
            );
        }
    }
    Some(words)
}
