//! What a type name is in a file, and what an object of that type has.
//!
//! A name is looked up the way QML does: the file's inline components, then
//! its imports from the last to the first, then the files next to it, then the
//! modules the file is a type of. In a `.qml` file an import that has the type
//! itself comes before every import that only brings the module it is of
//! ([`TypeOracle::only_brings`]). A `.ljos` file has no such second round: it
//! looks in what it imports by name, then in its other imports from the last
//! to the first, and in its prelude after everything else (docs/DIALECT.md
//! §4.24). What the runtime's own types have comes from the [`TypeOracle`];
//! what a component has, from the file that declares it.

use std::collections::{BTreeSet, HashMap, HashSet};

use crate::{
    imports::{self, PRELUDE, Resolved},
    listed::Asked,
    oracle::{Property, Special, TypeOracle},
    paths::{Walk, is_plain},
    project::{
        BoundValue, ControlsStyle, Declaration, Held, Import, Key, Place, Project, Shape, Source,
        Summary, Within, directory, is_script, is_shader, join, relative,
    },
    scope::{names_type, split_attached},
};

/// The module whose types are the chosen style's.
const CONTROLS: &str = "QtQuick.Controls";

/// What a type name stands for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Kind<T> {
    /// A type the runtime provides.
    Builtin(T),
    /// A QML file, or an inline component of one.
    Component(Key),
}

/// Where a type comes from, which is where a back end imports it from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Origin {
    /// An export of a module, by the URI the file imports.
    Module(String),
    /// A QML file, by its key in the project.
    File(String),
    /// An inline component of the file itself.
    Inline,
    /// A member of what the file imports `as` something.
    Namespace,
    /// A name of a module the runtime does not have, by its URI: it stands
    /// in as an empty `Item` ([`TypeOracle::stands_in`]).
    StandIn(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found<T> {
    pub kind: Kind<T>,
    pub origin: Origin,
}

/// What a name is on an object.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Member<T> {
    Property(Property<T>),
    Signal,
    Method,
}

/// What looking a name up on a type can come to. A check that reports a name
/// as not there has to tell "the type does not have it" from "the type may
/// have it and the front end cannot see".
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Lookup<M> {
    Found(M),
    /// Every member of the type is known, and this is not one.
    Missing,
    /// The type may have it: it is a component the front end has only in
    /// part (its file did not parse whole) or not at all, a type the oracle
    /// does not list the members of, or the chain of types is not one.
    Undecided,
}

impl<M> Lookup<M> {
    /// The member, when there is one: what is not found and what cannot be
    /// decided are alike to a caller that only wants what is there.
    pub fn found(self) -> Option<M> {
        match self {
            Lookup::Found(member) => Some(member),
            Lookup::Missing | Lookup::Undecided => None,
        }
    }

    pub fn is_missing(&self) -> bool {
        matches!(self, Lookup::Missing)
    }
}

/// How many components one may be built on before it is taken to be built on
/// itself, by whatever detour.
pub(crate) const DEPTH: usize = 64;
/// How many aliases may lead to one another.
pub(crate) const ALIASES: usize = 16;

/// The types of one file.
#[derive(Debug)]
pub struct Types<'p, O> {
    pub project: &'p Project,
    pub oracle: &'p O,
    /// The file's key in the project.
    pub file: &'p str,
}

impl<O> Clone for Types<'_, O> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<O> Copy for Types<'_, O> {}

impl<'p, O: TypeOracle> Types<'p, O> {
    pub fn new(project: &'p Project, oracle: &'p O, file: &'p str) -> Self {
        Self {
            project,
            oracle,
            file,
        }
    }

    pub(crate) fn of(&self, file: &'p str) -> Self {
        Self { file, ..*self }
    }

    /// Of the dotted name `parts` that [`find`](Self::find) makes stand in
    /// for a type of `origin`, the module the runtime builds part of that
    /// it is told under, and whether that module is known to have it. None
    /// when the name may be of a module the runtime builds nothing of,
    /// whose import is told instead.
    ///
    /// `origin` is only the last such module the file imports: the name is
    /// the one whose table has it, and of several the runtime builds part
    /// of that none has it, it is filed under `origin`, unsure.
    pub fn stand_in_of(&self, parts: &[&str], origin: &str) -> Option<(String, bool)> {
        let summary = self.project.summary(self.file)?;
        let (qualifier, name) = match parts {
            [name] => (None, *name),
            [qualifier, name] => (Some(*qualifier), *name),
            _ => return None,
        };
        let modules: Vec<&str> = summary
            .imports
            .iter()
            .filter(|import| import.alias.as_deref() == qualifier)
            .filter_map(|import| match &import.source {
                Source::Module(uri)
                    if self.oracle.stands_in(uri) && !self.project.has_module(uri) =>
                {
                    Some(uri.as_str())
                }
                _ => None,
            })
            .collect();
        if let Some(uri) = modules
            .iter()
            .rev()
            .find(|uri| self.oracle.module_type(uri, name).is_some())
        {
            return self
                .oracle
                .builds_part_of(uri)
                .then(|| ((*uri).to_string(), true));
        }
        if modules.iter().any(|uri| !self.oracle.builds_part_of(uri)) {
            return None;
        }
        match modules.as_slice() {
            [] => None,
            [only] => Some(((*only).to_string(), true)),
            _ => Some((origin.to_string(), false)),
        }
    }

    /// The inline components `name` is based on itself through, in order:
    /// none where its base is its own name (`component Row: Row { }`).
    /// `None` where it is not based on itself. An inline component is what
    /// its name means before any import, as [`find`](Self::find) has it.
    pub fn inline_cycle(&self, name: &str) -> Option<Vec<&'p str>> {
        let summary = self.project.summary(self.file)?;
        let mut bases = HashMap::new();
        for shape in &summary.shapes {
            if let Some(inline) = shape.inline.as_deref() {
                // Of two of one name, the first is the one it names.
                bases.entry(inline).or_insert(shape.root.as_slice());
            }
        }
        let base = |name: &str| match bases.get(name)? {
            [base] => Some(base.as_str()),
            _ => None,
        };
        let mut through = Vec::new();
        let mut passed = HashSet::new();
        let mut at = base(name)?;
        while at != name {
            // A cycle further on, which `name` is based on and not part of.
            if !passed.insert(at) {
                return None;
            }
            let next = base(at)?;
            through.push(at);
            at = next;
        }
        Some(through)
    }

    /// What the dotted name `parts` is as a type: `Item`, `C.Button`.
    pub fn find(&self, parts: &[&str]) -> Option<Found<O::Type>> {
        let summary = self.project.summary(self.file)?;
        let (qualifier, name) = match parts {
            [name] => (None, *name),
            [qualifier, name] => (Some(*qualifier), *name),
            _ => return None,
        };
        // The root of a file of components holds them and is nothing else.
        if summary.rootless && parts == [""] {
            return self.holder();
        }
        if qualifier.is_none() {
            let key = Key {
                file: self.file.to_string(),
                inline: Some(name.to_string()),
            };
            if self.project.shape(&key).is_some() {
                return Some(Found {
                    kind: Kind::Component(key),
                    origin: Origin::Inline,
                });
            }
            // A name the file imports by name is what the import gives, or
            // nothing: never another of the name further down the order.
            if summary.named(name).is_some() {
                return self.named(summary, name);
            }
            // `import "ripple.wgsl" as Ripple`: the alias is the type the
            // shader is, made under the shader's key.
            for import in summary.imports.iter().rev() {
                if let Source::Path(path) = &import.source
                    && import.alias.as_deref() == Some(name)
                    && crate::project::is_shader(path)
                {
                    let shader = self.project.import_dir(self.file, path);
                    return self
                        .file_named(&shader, SHADER_TYPE)
                        .map(|file| file_found(&file));
                }
            }
        }
        // The last such module the file imports, if the name is nothing
        // else.
        let mut stand_in = None;
        // Qt 6.11: an import that has the type itself is found before one
        // that only brings it with another module (`QtQuick.Controls` any
        // control, `QtQuick` `QtQml`'s `Timer`), wherever the two are written
        // (measured on 6.12.1).
        let mut brought = None;
        for import in summary.imports.iter().rev() {
            if import.alias.as_deref() != qualifier {
                continue;
            }
            let Some(found) = self.imported(&import.source, qualifier, name, &mut stand_in) else {
                continue;
            };
            if summary.ljos || !self.only_brought(&import.source, name, &found) {
                return Some(found);
            }
            brought.get_or_insert(found);
        }
        if brought.is_some() {
            return brought;
        }
        if let Some(qualifier) = qualifier {
            return self
                .exported(summary, qualifier, name)
                .or_else(|| stand_in.and_then(|uri| self.standing_in(uri)));
        }
        // The file's own directory is imported before anything else, so
        // everything else comes first. A file of components is not a type.
        if let Some(file) = self.file_named(directory(self.file), name)
            && !self.is_rootless(&file)
        {
            return Some(file_found(&file));
        }
        // So is the module the file is a type of, wherever its files are.
        for uri in self.project.modules_of(self.file) {
            if let Some(file) = self.project.module_type(uri, name) {
                return Some(file_found(file));
            }
        }
        // A module written in QML has types that are not: a style of Qt
        // Quick Controls names `Overlay` and imports nothing for it.
        for uri in self.project.modules_of(self.file) {
            if let Some(ty) = self.oracle.module_type(uri, name) {
                return Some(Found {
                    kind: Kind::Builtin(ty),
                    origin: Origin::Module(uri.clone()),
                });
            }
        }
        if let Some(found) = self.prelude_type(summary, name) {
            return Some(found);
        }
        stand_in.and_then(|uri| self.standing_in(uri))
    }

    /// Every type the file has behind the import name `alias` (`import
    /// QtQuick as Q`, `import "kit" as Kit`, `import * as Kit from
    /// "./Kit.ljos"`), sorted by name: what [`find`](Self::find) gives for
    /// `alias.Name`, of every `Name` there is. A name of a module that only
    /// stands in is not known to be one of its types, so it is left out.
    pub fn types_behind(&self, alias: &str) -> Vec<(String, Found<O::Type>)> {
        let Some(summary) = self.project.summary(self.file) else {
            return Vec::new();
        };
        let mut names = BTreeSet::new();
        let imports = summary.imports.iter();
        for import in imports.filter(|import| import.alias.as_deref() == Some(alias)) {
            match &import.source {
                Source::Module(uri) => {
                    names.extend(self.oracle.type_names(uri));
                    if uri == CONTROLS
                        && let Some(style) = self.project.controls_style()
                    {
                        for style in std::iter::once(&style.name).chain(&style.fallback) {
                            let uri = ControlsStyle::builtin_module(style);
                            names.extend(self.oracle.type_names(&uri));
                        }
                    }
                }
                Source::Path(_) => {}
            }
        }
        names.extend(self.project_names(summary, Some(alias)));
        if let Some(file) = self.qualified_file(summary, alias) {
            names.extend(imports::exports(self.project, &file));
        }
        names
            .into_iter()
            .filter(|name| name.starts_with(|c: char| c.is_ascii_uppercase()))
            .filter_map(|name| {
                let found = self.find(&[alias, &name])?;
                (!matches!(found.origin, Origin::StandIn(_))).then_some((name, found))
            })
            .collect()
    }

    /// The names the file has for types of the project's: those behind the
    /// import name `alias`, or with none those written alone (its inline
    /// components, what it imports, its own directory and module). One may
    /// still be another type's, which comes first: [`find`](Self::find)
    /// says.
    pub fn project_type_names(&self, alias: Option<&str>) -> BTreeSet<String> {
        let Some(summary) = self.project.summary(self.file) else {
            return BTreeSet::new();
        };
        let mut names = self.project_names(summary, alias);
        names.retain(|name| name.starts_with(|c: char| c.is_ascii_uppercase()));
        names
    }

    fn project_names(&self, summary: &Summary, alias: Option<&str>) -> BTreeSet<String> {
        let mut names = BTreeSet::new();
        let imports = summary.imports.iter();
        for import in imports.filter(|import| import.alias.as_deref() == alias) {
            match &import.source {
                Source::Module(uri) => {
                    let own = self.project.module_type_names(uri);
                    names.extend(own.map(str::to_string));
                    if uri == CONTROLS
                        && let Some(style) = self.project.controls_style()
                    {
                        let own = self.project.module_type_names(&style.name);
                        names.extend(own.map(str::to_string));
                    }
                }
                Source::Path(path) => {
                    let dir = self.project.import_dir(self.file, path);
                    let files = self.project.directory_type_names(&dir);
                    names.extend(files.map(str::to_string));
                }
            }
        }
        if alias.is_none() {
            names.extend(summary.shapes.iter().filter_map(|s| s.inline.clone()));
            // `import "ripple.wgsl" as Ripple`: the alias is the type.
            names.extend(summary.imports.iter().filter_map(|import| {
                let is_type = matches!(&import.source, Source::Path(path) if is_shader(path));
                import.alias.clone().filter(|_| is_type)
            }));
            let files = self.project.directory_type_names(directory(self.file));
            names.extend(files.map(str::to_string));
            for uri in self.project.modules_of(self.file) {
                let own = self.project.module_type_names(uri);
                names.extend(own.map(str::to_string));
            }
        }
        names
    }

    /// The type `name` the import `source`, under the name `qualifier`,
    /// gives the file. A module the runtime does not have gives none, and is
    /// noted in `stand_in` when it is the first asked.
    fn imported(
        &self,
        source: &'p Source,
        qualifier: Option<&str>,
        name: &str,
        stand_in: &mut Option<&'p String>,
    ) -> Option<Found<O::Type>> {
        let builtin = |uri: &str, ty| Found {
            kind: Kind::Builtin(ty),
            origin: match qualifier {
                Some(_) => Origin::Namespace,
                None => Origin::Module(uri.to_string()),
            },
        };
        match source {
            Source::Module(uri) if self.oracle.stands_in(uri) && !self.project.has_module(uri) => {
                // Of a module the runtime has only part of, what it has is
                // itself.
                let built = self
                    .oracle
                    .module_type(uri, name)
                    .filter(|ty| self.oracle.is_built(*ty));
                if built.is_none() {
                    stand_in.get_or_insert(uri);
                }
                built.map(|ty| builtin(uri, ty))
            }
            Source::Module(uri) => {
                if uri == CONTROLS
                    && let Some(found) = self.styled_control(name, qualifier)
                {
                    return Some(found);
                }
                // A module of the project's own: its types are files.
                if let Some(file) = self.project.module_type(uri, name) {
                    let mut found = file_found(file);
                    if qualifier.is_some() {
                        found.origin = Origin::Namespace;
                    }
                    return Some(found);
                }
                self.oracle
                    .module_type(uri, name)
                    .map(|ty| builtin(uri, ty))
            }
            // A script's types are the Controllers a module exports, filed
            // under it (`breakpoint.ts/Breakpoint`).
            Source::Path(path) => {
                let file = self.file_named(&self.project.import_dir(self.file, path), name)?;
                Some(Found {
                    origin: match qualifier {
                        Some(_) => Origin::Namespace,
                        None => Origin::File(file.clone()),
                    },
                    kind: Kind::Component(Key { file, inline: None }),
                })
            }
        }
    }

    /// Whether the import `source`, which gives `found` for `name`, only
    /// brings the module the type is of. A control is its style's, whether
    /// the style is the runtime's or files of the project.
    fn only_brought(&self, source: &Source, name: &str, found: &Found<O::Type>) -> bool {
        match source {
            Source::Module(uri) if uri == CONTROLS => true,
            Source::Module(uri) => {
                matches!(found.kind, Kind::Builtin(_)) && self.oracle.only_brings(uri, name)
            }
            Source::Path(_) => false,
        }
    }

    /// The type of the prelude's named `name`, when the file has the prelude.
    fn prelude_type(&self, summary: &Summary, name: &str) -> Option<Found<O::Type>> {
        if !summary.prelude() {
            return None;
        }
        PRELUDE.iter().find_map(|uri| {
            let ty = self.oracle.module_type(uri, name)?;
            Some(Found {
                kind: Kind::Builtin(ty),
                origin: Origin::Module((*uri).to_string()),
            })
        })
    }

    /// What the root of a file of components is: an object that holds
    /// them, which nothing makes.
    fn holder(&self) -> Option<Found<O::Type>> {
        let (uri, ty) = [("Ljos.Core", "Object"), ("QtQml", "QtObject")]
            .into_iter()
            .find_map(|(uri, name)| Some((uri, self.oracle.module_type(uri, name)?)))?;
        Some(Found {
            kind: Kind::Builtin(ty),
            origin: Origin::Module(uri.to_string()),
        })
    }

    fn is_rootless(&self, file: &str) -> bool {
        self.project
            .summary(file)
            .is_some_and(|summary| summary.rootless)
    }

    /// `name`, as the file imports it by name (`import { Badge } from
    /// "./Kit.ljos"`): a component of a file, a file of a directory, or a
    /// type a script exports.
    pub(crate) fn named(&self, summary: &Summary, name: &str) -> Option<Found<O::Type>> {
        let (import, imported) = summary.named(name)?;
        let key = match imports::resolve(self.project, self.file, &import.specifier) {
            // A script's types are the Controllers it exports, filed under
            // it (`breakpoint.ts/Breakpoint`).
            Resolved::Script(script) => Key {
                file: self.file_named(&script, &imported.imported)?,
                inline: None,
            },
            Resolved::Directory(dir) => Key {
                file: self
                    .file_named(&dir, &imported.imported)
                    .filter(|file| !self.is_rootless(file))?,
                inline: None,
            },
            Resolved::File(file) => imports::export(self.project, &file, &imported.imported)?,
        };
        Some(Found {
            origin: Origin::File(key.file.clone()),
            kind: Kind::Component(key),
        })
    }

    /// `Kit.Badge`: a component the file `Kit` exports, where `Kit` is what
    /// the file imports `* as Kit` or a file beside it.
    fn exported(&self, summary: &Summary, qualifier: &str, name: &str) -> Option<Found<O::Type>> {
        let file = self.qualified_file(summary, qualifier)?;
        let key = imports::export(self.project, &file, name)?;
        Some(Found {
            kind: Kind::Component(key),
            origin: Origin::Namespace,
        })
    }

    /// The file `qualifier` names in `Kit.Badge`: what `import * as Kit from
    /// "./Kit.ljos"` imports, else the file a module the file imports names
    /// `Kit` (a `qmldir` line), `Kit` beside the file, or the file a module
    /// the file is in names `Kit`, in the order types are looked for.
    fn qualified_file(&self, summary: &Summary, qualifier: &str) -> Option<String> {
        let mut starred = summary
            .module_imports
            .iter()
            .filter(|import| import.namespace.as_deref() == Some(qualifier))
            .peekable();
        // `import * as Kit` says what `Kit` is, whatever it leads to: a
        // directory's `Kit.Badge` is its file, which `find` looks for.
        if starred.peek().is_some() {
            return starred.find_map(|import| {
                match imports::resolve(self.project, self.file, &import.specifier) {
                    Resolved::File(file) => Some(file),
                    Resolved::Script(_) | Resolved::Directory(_) => None,
                }
            });
        }
        let module_file = |uri: &str| self.project.module_type(uri, qualifier).map(str::to_string);
        summary
            .imports
            .iter()
            .rev()
            .filter(|import| import.alias.is_none())
            .find_map(|import| match &import.source {
                Source::Module(uri) => module_file(uri),
                Source::Path(_) => None,
            })
            .or_else(|| self.file_named(directory(self.file), qualifier))
            .or_else(|| {
                self.project
                    .modules_of(self.file)
                    .iter()
                    .find_map(|uri| module_file(uri))
            })
    }

    /// What an error says of the type name `parts` that [`find`](Self::find)
    /// does not find: that the component is one its file does not export,
    /// that a file of components is no type, or that nothing imported has
    /// the name.
    pub fn unknown_type(&self, parts: &[&str]) -> String {
        let written = parts.join(".");
        let summary = self.project.summary(self.file);
        let not_exported = match (parts, summary) {
            ([qualifier, _], Some(summary)) => self.qualified_file(summary, qualifier),
            ([name], Some(summary)) => summary.named(name).and_then(|(import, _)| {
                match imports::resolve(self.project, self.file, &import.specifier) {
                    Resolved::File(file) => Some(file),
                    Resolved::Script(_) | Resolved::Directory(_) => None,
                }
            }),
            _ => None,
        };
        if let Some(file) = not_exported
            && self.project.has(&file)
        {
            let exports = imports::exports(self.project, &file);
            return format!(
                "`{written}` is not exported by `{}`, which exports {}",
                imports::file_name(self.project, &file),
                imports::listed(&exports)
            );
        }
        if let [name] = parts
            && let Some(file) = self.file_named(directory(self.file), name)
            && self.is_rootless(&file)
        {
            return format!(
                "`{written}` is `{}`, a file of components and no type: it exports {}",
                imports::file_name(self.project, &file),
                imports::listed(&imports::exports(self.project, &file))
            );
        }
        let unknown = crate::oracle::unknown_type(self.oracle, &written);
        match self.module_to_import(parts) {
            Some(uri) => format!("{unknown}; `import {uri}` has it"),
            None => unknown,
        }
    }

    /// Where Qt has the unknown type `parts` when it is in a module of its
    /// own below the one the file imports it from: `QtQuick3D.AssetUtils`
    /// for the `RuntimeLoader` of a file that imports `QtQuick3D`.
    fn module_to_import(&self, parts: &[&str]) -> Option<&str> {
        let (name, alias) = match parts {
            [name] => (name, None),
            [alias, name] => (name, Some(*alias)),
            _ => return None,
        };
        let imports = self.project.summary(self.file)?.imports.iter();
        imports
            .filter(|import| import.alias.as_deref() == alias)
            .find_map(|import| match &import.source {
                Source::Module(uri) => self.oracle.has_below(uri, name),
                Source::Path(_) => None,
            })
    }

    /// The warning for an object of the type `parts` that is a file beside
    /// this one, found where the prelude has a type of the name too: the
    /// file wins without the file saying so (docs/DIALECT.md §4.24).
    pub fn prelude_shadow(&self, parts: &[&str], found: &Found<O::Type>) -> Option<String> {
        let [name] = parts else {
            return None;
        };
        let summary = self.project.summary(self.file)?;
        if !summary.prelude() || summary.named(name).is_some() {
            return None;
        }
        let Origin::File(file) = &found.origin else {
            return None;
        };
        if self.file_named(directory(self.file), name).as_ref() != Some(file) {
            return None;
        }
        if !PRELUDE
            .iter()
            .any(|uri| self.oracle.module_type(uri, name).is_some())
        {
            return None;
        }
        Some(format!(
            "`{name}` is `{}` beside this file, which hides the prelude's `{name}`; import it by name to say so",
            imports::file_name(self.project, file)
        ))
    }

    /// What a name of `uri`, a module the runtime does not have, is.
    fn standing_in(&self, uri: &str) -> Option<Found<O::Type>> {
        let item = self.oracle.module_type("QtQuick", "Item")?;
        Some(Found {
            kind: Kind::Builtin(item),
            origin: Origin::StandIn(uri.to_string()),
        })
    }

    /// The type `name` of `import QtQuick.Controls` under the style the
    /// project chose: a custom style's own file, else the type of the
    /// built-in style (or the custom style's fallback). `None` leaves the
    /// name to the module as the runtime has it.
    fn styled_control(&self, name: &str, qualifier: Option<&str>) -> Option<Found<O::Type>> {
        let style = self.project.controls_style()?;
        let builtin = if self.project.has_module(&style.name) {
            // A style's own files that import the controls mean the
            // fallback's, or a style's Button would be itself.
            let inside = self.project.modules_of(self.file).contains(&style.name);
            if !inside && let Some(file) = self.project.module_type(&style.name, name) {
                let mut found = file_found(file);
                if qualifier.is_some() {
                    found.origin = Origin::Namespace;
                }
                return Some(found);
            }
            style.fallback.as_deref().unwrap_or("Basic")
        } else {
            &style.name
        };
        let uri = ControlsStyle::builtin_module(builtin);
        let ty = self.oracle.module_type(&uri, name)?;
        let origin = match qualifier {
            Some(_) => Origin::Namespace,
            None => Origin::Module(uri),
        };
        Some(Found {
            kind: Kind::Builtin(ty),
            origin,
        })
    }

    /// The file in `directory` that is the type `name`: `Name.qml`, or the
    /// `Name.ui.qml` Qt Design Studio writes.
    fn file_named(&self, directory: &str, name: &str) -> Option<String> {
        let file = join(directory, name);
        if self.project.has(&file) {
            return Some(file);
        }
        let file = format!("{file}.ui");
        self.project.has(&file).then_some(file)
    }

    /// The type is one object, there before it is named.
    pub fn is_singleton(&self, kind: &Kind<O::Type>) -> bool {
        match kind {
            Kind::Builtin(ty) => self.oracle.is_singleton(*ty),
            Kind::Component(Key { file, inline: None }) => self
                .project
                .summary(file)
                .is_some_and(|summary| summary.is_singleton),
            Kind::Component(_) => false,
        }
    }

    /// The number of the enum key `Type.key`, or `Type.scope.key`: the one a
    /// component in the chain declares, in this file or another, or the one
    /// the builtin type the chain ends in has, if the oracle gives it.
    pub fn enum_value(&self, kind: &Kind<O::Type>, scope: Option<&str>, key: &str) -> Option<i64> {
        let mut kind = kind.clone();
        for _ in 0..DEPTH {
            let component = match kind {
                Kind::Builtin(ty) => return self.oracle.enum_value(ty, scope, key),
                Kind::Component(component) => component,
            };
            let shape = self.project.shape(&component)?;
            let declared = shape
                .enums
                .iter()
                .filter(|(name, _)| scope.is_none_or(|scope| scope == name.as_str()))
                .find_map(|(_, keys)| keys.iter().find(|known| known.name == key));
            if let Some(declared) = declared {
                return Some(declared.value);
            }
            kind = self.root(&component, shape)?;
        }
        None
    }

    /// What `member` is to the enums a component declares: `Some(true)` an
    /// enum (`Type.Theme`, of `Type.Theme.Dark`), `Some(false)` a key. The
    /// enums of what its root is are its own too.
    pub fn declared_enum(&self, kind: &Kind<O::Type>, member: &str) -> Option<bool> {
        let mut kind = kind.clone();
        for _ in 0..DEPTH {
            let key = match kind {
                Kind::Builtin(ty) => {
                    if self.oracle.has_enum_key(ty, None, member) {
                        return Some(false);
                    }
                    return self.oracle.has_enum(ty, member).then_some(true);
                }
                Kind::Component(key) => key,
            };
            let shape = self.project.shape(&key)?;
            if shape
                .enums
                .values()
                .any(|keys| keys.iter().any(|key| key.name == member))
            {
                return Some(false);
            }
            if shape.enums.contains_key(member) {
                return Some(true);
            }
            kind = self.root(&key, shape)?;
        }
        None
    }

    /// The keys of the enum `name` a component in the chain of `kind`
    /// declares, in the order it writes them. An enum of a builtin type
    /// has none here: its keys may be combined as flags.
    pub fn enum_keys(&self, kind: &Kind<O::Type>, name: &str) -> Option<Vec<String>> {
        let mut kind = kind.clone();
        for _ in 0..DEPTH {
            let Kind::Component(key) = kind else {
                return None;
            };
            let shape = self.project.shape(&key)?;
            if let Some(keys) = shape.enums.get(name) {
                return Some(keys.iter().map(|key| key.name.clone()).collect());
            }
            kind = self.root(&key, shape)?;
        }
        None
    }

    /// Whether `Type.key`, or `Type.scope.key`, is a key of an enum of the
    /// type: one a component in its chain declares, or one of the builtin
    /// type the chain ends in.
    pub fn is_key(&self, kind: &Kind<O::Type>, scope: Option<&str>, key: &str) -> bool {
        let mut kind = kind.clone();
        for _ in 0..DEPTH {
            let file = match kind {
                Kind::Builtin(ty) => return self.oracle.has_enum_key(ty, scope, key),
                Kind::Component(file) => file,
            };
            let Some(shape) = self.project.shape(&file) else {
                return false;
            };
            if shape.enums.iter().any(|(name, keys)| {
                scope.is_none_or(|scope| scope == name)
                    && keys.iter().any(|known| known.name == key)
            }) {
                return true;
            }
            let Some(root) = self.root(&file, shape) else {
                return false;
            };
            kind = root;
        }
        false
    }

    /// Whether the file imports the module `uri` itself, not `as` a name:
    /// also a module of the prelude of a `.ljos` file.
    pub fn imports(&self, uri: &str) -> bool {
        self.project
            .summary(self.file)
            .is_some_and(|summary| summary.sees(uri))
    }

    /// The script a `qmldir` lists as `name` that the file sees: by the bare
    /// name, or with `qualifier` through the name of an import (`S.Prices`
    /// of `import Shop as S`). What it gives is the key of the script's
    /// file.
    ///
    /// What the file imports by name comes first (`import { Prices } from
    /// "./kit/"`). By the bare name the `qmldir` beside the file comes next,
    /// then the imports in the order they are written; of several imports of
    /// one name the last comes first. A script the file only has from a
    /// module it is a type of comes after all that has the name, types too.
    /// A script listed under a name in lower case is reached only through an
    /// import: the bare name is an id or a property.
    ///
    /// Of several scripts a `qmldir` lists by the name, the version the
    /// import asks for says which it is ([`crate::listed`]).
    pub fn listed_script(&self, qualifier: Option<&str>, name: &str) -> Option<&'p str> {
        let summary = self.project.summary(self.file)?;
        if qualifier.is_some() {
            let mut imports = summary.imports.iter().rev();
            return imports.find_map(|import| self.script_of(import, qualifier, name));
        }
        if summary.named(name).is_some() {
            return self.imported_script(summary, name);
        }
        if !name.starts_with(|c: char| c.is_ascii_uppercase()) {
            return None;
        }
        // A file beside the `qmldir` asks for no version.
        let asked = Asked::Bare(None);
        self.project
            .directory_script(directory(self.file), name, asked)
            // Qt 6.12: a bare name is the first import's script, where a
            // type is the last import's.
            .or_else(|| {
                let mut imports = summary.imports.iter();
                imports.find_map(|import| self.script_of(import, None, name))
            })
            // Qt 6.11: a file sees nothing of a `qmldir` in another
            // directory that it does not import. Here it does, where that
            // takes the name from nothing Qt finds.
            .or_else(|| {
                let mut modules = self.project.modules_of(self.file).iter();
                modules
                    .find_map(|uri| self.project.module_script(uri, name, asked))
                    .filter(|_| !self.has_type(summary, name))
            })
    }

    /// Whether the file itself, an import or the file's directory has a type
    /// `name`.
    fn has_type(&self, summary: &'p Summary, name: &str) -> bool {
        let inline = Key {
            file: self.file.to_string(),
            inline: Some(name.to_string()),
        };
        let mut bare = summary.imports.iter().filter(|i| i.alias.is_none());
        self.project.shape(&inline).is_some()
            || bare.any(|import| {
                self.imported(&import.source, None, name, &mut None)
                    .is_some()
            })
            || self
                .file_named(directory(self.file), name)
                .is_some_and(|file| !self.is_rootless(&file))
    }

    /// The script `import` gives the file by the name `name`, bare or behind
    /// `qualifier`.
    fn script_of(
        &self,
        import: &'p Import,
        qualifier: Option<&str>,
        name: &str,
    ) -> Option<&'p str> {
        if import.alias.as_deref() != qualifier {
            return None;
        }
        let asked = match qualifier {
            Some(_) => Asked::Qualified(import.version),
            None => Asked::Bare(import.version),
        };
        match &import.source {
            Source::Module(uri) => self.project.module_script(uri, name, asked),
            Source::Path(path) if is_script(path) || is_shader(path) => None,
            Source::Path(path) => {
                let dir = self.project.import_dir(self.file, path);
                self.project.directory_script(&dir, name, asked)
            }
        }
    }

    /// The script the file imports by name as `name` from a directory whose
    /// `qmldir` lists it: `import { Prices } from "./kit/"`, or `import {
    /// Prices as Costs }`.
    fn imported_script(&self, summary: &Summary, name: &str) -> Option<&'p str> {
        let (import, imported) = summary.named(name)?;
        if imported.type_only {
            return None;
        }
        match imports::resolve(self.project, self.file, &import.specifier) {
            Resolved::Directory(dir) => {
                let asked = Asked::Bare(None);
                self.project
                    .directory_script(&dir, &imported.imported, asked)
            }
            Resolved::Script(_) | Resolved::File(_) => None,
        }
    }

    /// Every name the `qmldir` of what `import` imports lists a script by.
    fn names_listed(&self, import: &Import) -> Vec<&'p str> {
        match &import.source {
            Source::Module(uri) => self.project.module_script_names(uri).collect(),
            Source::Path(path) => {
                let dir = self.project.import_dir(self.file, path);
                self.project.directory_script_names(&dir).collect()
            }
        }
    }

    /// Every script the file has behind the import name `alias`, by the name
    /// its `qmldir` lists it under, in the names' order, and the key of its
    /// file: what [`listed_script`](Self::listed_script) gives for
    /// `alias.name`, of every `name` there is.
    pub fn scripts_behind(&self, alias: &str) -> Vec<(String, &'p str)> {
        let Some(summary) = self.project.summary(self.file) else {
            return Vec::new();
        };
        let names: BTreeSet<&str> = (summary.imports.iter())
            .filter(|import| import.alias.as_deref() == Some(alias))
            .flat_map(|import| self.names_listed(import))
            .collect();
        names
            .into_iter()
            .filter_map(|name| {
                let script = self.listed_script(Some(alias), name)?;
                Some((name.to_string(), script))
            })
            .collect()
    }

    /// The names the file has imports behind (`S` of `import Shop as S`),
    /// each once, in their order.
    pub fn qualifiers(&self) -> Vec<&'p str> {
        let summary = self.project.summary(self.file);
        let imports = summary.into_iter().flat_map(|summary| &summary.imports);
        let names: BTreeSet<&str> = imports
            .filter_map(|import| import.alias.as_deref())
            .collect();
        names.into_iter().collect()
    }

    /// Every script a `qmldir` lists that the file sees by its bare name:
    /// the name, and the key of its file, in the names' order.
    pub fn bare_scripts(&self) -> Vec<(String, &'p str)> {
        let Some(summary) = self.project.summary(self.file) else {
            return Vec::new();
        };
        let mut names: BTreeSet<&str> = BTreeSet::new();
        names.extend(self.project.directory_script_names(directory(self.file)));
        for uri in self.project.modules_of(self.file) {
            names.extend(self.project.module_script_names(uri));
        }
        for import in summary.imports.iter().filter(|i| i.alias.is_none()) {
            names.extend(self.names_listed(import));
        }
        for import in &summary.module_imports {
            names.extend(import.names.iter().map(|name| name.local.as_str()));
        }
        names
            .into_iter()
            .filter_map(|name| Some((name.to_string(), self.listed_script(None, name)?)))
            .collect()
    }

    /// Every script a `qmldir` lists that the file sees, by its bare name
    /// or through the name of an import: the name it is read by there and
    /// the key of its file, in their order.
    pub fn listed_scripts(&self) -> Vec<(String, &'p str)> {
        let behind = self.qualifiers().into_iter();
        let mut listed: BTreeSet<(String, &'p str)> = behind
            .flat_map(|alias| self.scripts_behind(alias))
            .collect();
        listed.extend(self.bare_scripts());
        listed.into_iter().collect()
    }

    /// What `name` reads members of in an expression that is no type: what
    /// the file imports `as` it, else the script a `qmldir` lists by it, as
    /// `import "prices.js" as Prices` would name it.
    pub fn source_named(&self, name: &str) -> Option<Source> {
        self.namespace(name).cloned().or_else(|| {
            let script = self.listed_script(None, name)?;
            Some(Source::Path(relative(self.file, script)))
        })
    }

    /// Whether the project has something of its own that the file sees as
    /// `name`: an import's name, a script a `qmldir` lists, a component or a
    /// type a program registers. Not a type of Ljós's own modules, nor one
    /// that only stands in for a module the runtime does not have: neither
    /// was named by the project.
    pub fn is_projects_own(&self, name: &str) -> bool {
        if self.namespace(name).is_some() || self.listed_script(None, name).is_some() {
            return true;
        }
        let Some(found) = self.find(&[name]) else {
            return false;
        };
        match found.kind {
            Kind::Component(_) => !matches!(found.origin, Origin::StandIn(_)),
            Kind::Builtin(_) => false,
        }
    }

    /// Whether `name`, which is also a global of QML's or JavaScript's
    /// (`Map`, `Date`), is what the project has by that name in the file's
    /// expressions.
    ///
    /// Qt 6.11: a type in scope comes before the global, so with a
    /// `Map.qml` beside the file `new Map()` is an error. A file of
    /// Ljós's own API keeps the global, since `new Map()` is to mean one
    /// thing there, and the compiler tells of the clash.
    pub fn shadows_global(&self, name: &str) -> bool {
        self.project
            .summary(self.file)
            .is_some_and(|summary| !summary.ljos)
            && self.is_projects_own(name)
    }

    /// Whether the file imports a value or a type to make by the name
    /// `name`, which is then what an expression reads by it, whatever
    /// global has the name too.
    pub fn imports_by_name(&self, name: &str) -> bool {
        self.project
            .summary(self.file)
            .and_then(|summary| summary.named(name))
            .is_some_and(|(_, imported)| !imported.type_only)
    }

    /// What the file imports `as` `name`, if anything.
    pub fn namespace(&self, name: &str) -> Option<&'p Source> {
        self.namespaces(name).next()
    }

    /// Everything the file imports `as` `name`, the last import first.
    pub fn namespaces(&self, name: &str) -> impl Iterator<Item = &'p Source> {
        let summary = self.project.summary(self.file);
        summary
            .into_iter()
            .flat_map(|summary| summary.imports.iter().rev())
            .filter(move |import| import.alias.as_deref() == Some(name))
            .map(|import| &import.source)
    }

    /// What `name` is an import of as a whole, and so what types are read
    /// off: `import … as name`, or `import * as name from "./Kit.ljos"`;
    /// else the script a `qmldir` lists by it.
    pub fn import_named(&self, name: &str) -> Option<Source> {
        self.namespace(name)
            .cloned()
            .or_else(|| {
                self.project
                    .summary(self.file)?
                    .module_imports
                    .iter()
                    .find(|import| import.namespace.as_deref() == Some(name))
                    .map(|import| Source::Path(import.specifier.clone()))
            })
            .or_else(|| self.source_named(name))
    }

    /// The script whose type the file writes as `name`, by its key, and the
    /// name the script exports it under: `Rows.Row`, or `Row` of `import
    /// { type Row } from "./rows.lts"`. None for a name that is no script's.
    pub fn script_type(&self, name: &str) -> Option<(String, String)> {
        let (path, exported) = match name.split_once('.') {
            Some((namespace, exported)) if !exported.contains('.') => {
                match self.import_named(namespace)? {
                    Source::Path(path) => (path, exported.to_owned()),
                    Source::Module(_) => return None,
                }
            }
            Some(_) => return None,
            None => {
                let (import, name) = self.project.summary(self.file)?.named(name)?;
                (import.specifier.clone(), name.imported.clone())
            }
        };
        crate::project::is_script(&path)
            .then(|| (self.project.import_dir(self.file, &path), exported))
    }

    /// The names of the type that attaches what `path` names, and what is
    /// named of it: `Layout` and `fillWidth`, `C.ScrollBar` and
    /// `vertical.policy`, `Kit.View` and `isCurrentItem` where the file
    /// `Kit` exports `View`. `None` for a path that starts with no type, but
    /// a property (`border.width`).
    pub fn attached_path<'s, 'n>(
        &self,
        path: &'s [&'n str],
    ) -> Option<(&'s [&'n str], &'s [&'n str])> {
        names_type(path.first()?).then(|| {
            // What is imported as a whole holds types and is none, so a name
            // it lacks is told as its own; a file that exports some may be
            // a type itself.
            split_attached(path, |holder, name| {
                self.import_named(holder).is_some() || self.find(&[holder, name]).is_some()
            })
        })
    }

    /// The builtin type a component's objects are, however many components
    /// down.
    pub fn base(&self, kind: &Kind<O::Type>) -> Option<O::Type> {
        let mut kind = kind.clone();
        for _ in 0..DEPTH {
            match kind {
                Kind::Builtin(ty) => return Some(ty),
                Kind::Component(key) => {
                    let shape = self.project.shape(&key)?;
                    kind = self.root(&key, shape)?;
                }
            }
        }
        None
    }

    /// What the components an object's type is built on bind on their
    /// roots, by name as written (`wrapMode`, `anchors.left`): what an
    /// object of the type has without writing it.
    pub fn bound_by_components(&self, kind: &Kind<O::Type>) -> HashSet<&'p str> {
        let mut bound = HashSet::new();
        let mut kind = kind.clone();
        for _ in 0..DEPTH {
            let Kind::Component(key) = kind else { break };
            let Some(shape) = self.project.shape(&key) else {
                break;
            };
            bound.extend(shape.bound.iter().map(String::as_str));
            let Some(next) = self.root(&key, shape) else {
                break;
            };
            kind = next;
        }
        bound
    }

    /// The types of the objects the components an object's type is built on
    /// hold in their roots, by the last name each is written with: a
    /// `ToolTip` or a `Shortcut` an object of the type has without writing it.
    pub fn children_by_components(&self, kind: &Kind<O::Type>) -> HashSet<&'p str> {
        let mut children = HashSet::new();
        let mut kind = kind.clone();
        for _ in 0..DEPTH {
            let Kind::Component(key) = kind else { break };
            let Some(shape) = self.project.shape(&key) else {
                break;
            };
            children.extend(shape.children.iter().map(String::as_str));
            let Some(next) = self.root(&key, shape) else {
                break;
            };
            kind = next;
        }
        children
    }

    /// What the nearest of the components an object's type is built on
    /// binds `name` to on its root (`duration`, `font.pixelSize`): the value
    /// an object of the type has without writing it. `None` when none of
    /// them binds it.
    pub fn written_by_components(
        &self,
        kind: &Kind<O::Type>,
        name: &str,
    ) -> Option<&'p BoundValue> {
        let mut kind = kind.clone();
        for _ in 0..DEPTH {
            let Kind::Component(key) = kind else { break };
            let shape = self.project.shape(&key)?;
            if let Some(written) = shape.written.get(name) {
                return Some(written);
            }
            kind = self.root(&key, shape)?;
        }
        None
    }

    /// The name of the type of a module the runtime does not have that a
    /// component's objects are, however many components down: the empty
    /// Item it stands in as ([`Origin::StandIn`]).
    pub fn stands_in(&self, kind: &Kind<O::Type>) -> Option<&'p str> {
        let mut kind = kind.clone();
        for _ in 0..DEPTH {
            let Kind::Component(key) = kind else {
                return None;
            };
            let shape = self.project.shape(&key)?;
            let parts: Vec<&str> = shape.root.iter().map(String::as_str).collect();
            match self.of(&key.file).find(&parts)? {
                Found {
                    origin: Origin::StandIn(_),
                    ..
                } => return parts.last().copied(),
                found => kind = found.kind,
            }
        }
        None
    }

    /// What the root object of a component is, in the file it is written in.
    pub(crate) fn root(&self, key: &Key, shape: &Shape) -> Option<Kind<O::Type>> {
        let parts: Vec<&str> = shape.root.iter().map(String::as_str).collect();
        self.of(&key.file).find(&parts).map(|found| found.kind)
    }

    /// What `name` is on an object of the type: something a component in its
    /// chain declares, or a member of the builtin type the chain ends in.
    pub fn member(&self, kind: &Kind<O::Type>, name: &str) -> Option<Member<O::Type>> {
        self.lookup(kind, name).found()
    }

    /// As [`member`](Self::member), but says whether a name that is not found
    /// is not there ([`Lookup::Missing`]) or may be ([`Lookup::Undecided`]).
    pub fn lookup(&self, kind: &Kind<O::Type>, name: &str) -> Lookup<Member<O::Type>> {
        self.member_through(kind, name, 0)
    }

    /// `aliases` is how many aliases led here: one may be of another, and
    /// what is written wrong may be of itself.
    fn member_through(
        &self,
        kind: &Kind<O::Type>,
        name: &str,
        aliases: usize,
    ) -> Lookup<Member<O::Type>> {
        let mut kind = kind.clone();
        for _ in 0..DEPTH {
            match kind {
                Kind::Builtin(ty) => {
                    return match builtin_member(self.oracle, ty, name) {
                        Some(member) => Lookup::Found(member),
                        None if self.oracle.members_known(ty) => Lookup::Missing,
                        None => Lookup::Undecided,
                    };
                }
                Kind::Component(key) => {
                    let Some(shape) = self.project.shape(&key) else {
                        return Lookup::Undecided;
                    };
                    if let Some(mut member) = shape_member(shape, name) {
                        let types = self.of(&key.file);
                        let Some(declaration) = shape.properties.get(name) else {
                            return Lookup::Found(member);
                        };
                        if !declaration.is_alias() {
                            if let Member::Property(property) = &mut member
                                && !declaration.is_list
                            {
                                property.value = types.value_type(&declaration.type_name);
                            }
                            return Lookup::Found(member);
                        }
                        // An alias is the property it is an alias of: a path
                        // given to `property alias source: image.source` is
                        // a path.
                        let aliased = types.alias(shape, declaration).and_then(|(held, path)| {
                            let (first, rest) = path.split_first()?;
                            // One the object declares itself hides its
                            // type's of the same name.
                            if aliases == ALIASES || held.properties.contains_key(first) {
                                return None;
                            }
                            let Lookup::Found(Member::Property(mut property)) = types
                                .member_through(&types.written(&held.typed)?, first, aliases + 1)
                            else {
                                return None;
                            };
                            for name in rest {
                                property = self.oracle.property(property.value?, name)?;
                            }
                            // Qt 6.11: no alias is final, whatever it reaches
                            // or says.
                            property.is_final = false;
                            Some(Member::Property(property))
                        });
                        let mut member = aliased.unwrap_or(member);
                        if let Member::Property(property) = &mut member {
                            // `readonly property alias` is read-only from
                            // outside whatever it reaches, and any other as
                            // what it leads to is.
                            property.is_readonly |= declaration.is_readonly
                                || Walk::of(types).is_shut(&key, declaration, aliases);
                        }
                        return Lookup::Found(member);
                    }
                    // What a declaration the parser dropped would have said
                    // is not known.
                    if self.project.is_partial(&key.file) {
                        return Lookup::Undecided;
                    }
                    let Some(root) = self.root(&key, shape) else {
                        return Lookup::Undecided;
                    };
                    kind = root;
                }
            }
        }
        Lookup::Undecided
    }

    /// The type a file writes as `parts`: of an object, or of a property.
    pub(crate) fn written(&self, parts: &[String]) -> Option<Kind<O::Type>> {
        let parts: Vec<&str> = parts.iter().map(String::as_str).collect();
        self.find(&parts).map(|found| found.kind)
    }

    /// The value type a property is declared with (`font`, `rect`), where a
    /// file may give the value's members one by one (`f.pixelSize: 3`). None
    /// for a number, a string or a `var`, which have none to give.
    pub fn value_type(&self, type_name: &str) -> Option<O::Type> {
        let parts: Vec<&str> = type_name.split('.').collect();
        if !parts.last()?.starts_with(char::is_lowercase)
            || type_name == "alias"
            || is_plain(type_name)
        {
            return None;
        }
        let ty = match self.find(&parts).map(|found| found.kind) {
            Some(Kind::Builtin(ty)) => ty,
            Some(Kind::Component(_)) => return None,
            // Every file has the value types of the language and of the
            // geometry, whatever it imports.
            None => ["QtQuick", "QtQml"]
                .iter()
                .find_map(|module| self.oracle.module_type(module, type_name))?,
        };
        self.oracle.is_value(ty).then_some(ty)
    }

    /// What `alias`, which a component of the file with this `shape`
    /// declares, leads to: an object of the component, and the path of the
    /// property there, empty where it is the object itself.
    ///
    /// A template has ids of its own, which an alias outside it does not
    /// see, so of two objects with the id it is the one in none.
    pub fn alias<'s, 'd>(
        &self,
        shape: &'s Shape,
        alias: &'d Declaration,
    ) -> Option<(&'s Held, &'d [String])> {
        let (id, path) = alias.alias.as_ref()?.split_first()?;
        let held = match shape.held.get(id)?.as_slice() {
            [only] => only,
            several => {
                let mut own = several
                    .iter()
                    .filter(|held| !held.within.iter().any(|within| self.is_templated(within)));
                // Two of its own are one too many, which is reported where
                // they are written.
                own.next().filter(|_| own.next().is_none())?
            }
        };
        Some((held, path))
    }

    /// Whether what is written in an object of the type is a template. Only
    /// `Component` itself is one: a type the runtime derives from it (a
    /// `DelegateChooser`) is a component where one is expected, but what
    /// is written in it are objects (its `DelegateChoice`s). An oracle
    /// without QtQml's `Component` is taken at its word for every type.
    pub(crate) fn is_template(&self, kind: &Kind<O::Type>) -> bool {
        if !self.is_component(kind) {
            return false;
        }
        let Kind::Builtin(ty) = kind else {
            return true;
        };
        self.oracle
            .module_type("QtQml", "Component")
            .is_none_or(|component| component == *ty)
    }

    fn is_component(&self, kind: &Kind<O::Type>) -> bool {
        self.base(kind)
            .is_some_and(|ty| self.oracle.special(ty) == Some(Special::Component))
    }

    /// Whether the inner object is one of the outer one's templates, or in
    /// the one the outer one is, as the file's types say. Where they are not
    /// known their names have to do.
    fn is_templated(&self, within: &Within) -> bool {
        let outer = self.written(&within.outer);
        if outer.as_ref().is_some_and(|kind| self.is_template(kind)) {
            return true;
        }
        let takes = match (&within.place, &outer) {
            (Place::Template, _) => true,
            (Place::Child, Some(kind)) => self.default_component(kind).is_some(),
            (Place::Child, None) => within.outer.last().is_some_and(|name| {
                matches!(
                    name.as_str(),
                    "Component" | "Instantiator" | "DelegateModel" | "DelegateChoice"
                ) || name.contains("Repeater")
            }),
            (Place::Given(path), kind) => {
                let property = kind.as_ref().and_then(|kind| {
                    let (first, rest) = path.split_first()?;
                    let Member::Property(mut property) = self.member(kind, first)? else {
                        return None;
                    };
                    for name in rest {
                        property = self.oracle.property(property.value?, name)?;
                    }
                    Some(property)
                });
                match (property, path.last()) {
                    (Some(property), _) => property.is_component,
                    (None, Some(name)) => crate::scope::takes_component(&[name.as_str()]),
                    (None, None) => false,
                }
            }
        };
        // Where a template goes, a `Component` is the one that makes it.
        takes
            && match self.written(&within.inner) {
                Some(kind) => !self.is_component(&kind),
                None => within.inner.last().is_none_or(|name| name != "Component"),
            }
    }

    /// The properties the components in the chain of `kind` declare,
    /// nearest first: none of the builtin type's it ends in. What a name
    /// written wrong may have meant, besides that type's.
    pub fn component_properties(&self, kind: &Kind<O::Type>) -> Vec<&'p str> {
        let mut names = Vec::new();
        let mut kind = kind.clone();
        for _ in 0..DEPTH {
            let Kind::Component(key) = kind else { break };
            let Some(shape) = self.project.shape(&key) else {
                break;
            };
            names.extend(shape.properties.keys().map(String::as_str));
            let Some(root) = self.root(&key, shape) else {
                break;
            };
            kind = root;
        }
        names
    }

    /// Whether the chain of components the type is built on goes through one
    /// whose file did not parse whole: what it declares may be more than the
    /// front end has.
    pub fn through_partial(&self, kind: &Kind<O::Type>) -> bool {
        let mut kind = kind.clone();
        for _ in 0..DEPTH {
            let Kind::Component(key) = kind else {
                return false;
            };
            if self.project.is_partial(&key.file) {
                return true;
            }
            let Some(shape) = self.project.shape(&key) else {
                return false;
            };
            let Some(root) = self.root(&key, shape) else {
                return false;
            };
            kind = root;
        }
        false
    }

    /// Whether a property `name` of a type in the chain is final. A function
    /// or signal of that name a component declares on the way does not hide
    /// it: Qt still refuses a declaration over the property beneath.
    pub fn final_property(&self, kind: &Kind<O::Type>, name: &str) -> bool {
        let mut kind = kind.clone();
        for _ in 0..DEPTH {
            match kind {
                Kind::Builtin(ty) => {
                    return matches!(
                        builtin_member(self.oracle, ty, name),
                        Some(Member::Property(property)) if property.is_final
                    );
                }
                Kind::Component(key) => {
                    let Some(shape) = self.project.shape(&key) else {
                        return false;
                    };
                    if let Some(declaration) = shape.properties.get(name) {
                        return declaration.is_final;
                    }
                    let Some(root) = self.root(&key, shape) else {
                        return false;
                    };
                    kind = root;
                }
            }
        }
        false
    }

    /// The file a path given to the property `name` of an object of the type
    /// is taken from, where that is not the file the object is written in:
    /// the one a component declares the property in, which is where it uses
    /// it, and for an alias the one that has the object it is an alias of.
    /// A builtin type takes it from the file that makes the object, and so
    /// does what stands in for one.
    pub fn home(&self, kind: &Kind<O::Type>, name: &str) -> Option<String> {
        self.home_through(kind, name, 0)
    }

    fn home_through(&self, kind: &Kind<O::Type>, name: &str, aliases: usize) -> Option<String> {
        let mut kind = kind.clone();
        for _ in 0..DEPTH {
            let Kind::Component(key) = kind else {
                return None;
            };
            let shape = self.project.shape(&key)?;
            if let Some(declaration) = shape.properties.get(name) {
                let types = self.of(&key.file);
                let Some((held, path)) = types.alias(shape, declaration) else {
                    return (!self.project.stands_in(&key.file)).then_some(key.file);
                };
                let first = path.first()?;
                if aliases == ALIASES {
                    return None;
                }
                let target = types.written(&held.typed)?;
                return types
                    .home_through(&target, first, aliases + 1)
                    .or(Some(key.file));
            }
            kind = self.root(&key, shape)?;
        }
        None
    }

    /// The type of the object the property `name` of an object of the type
    /// holds, as the type table or a declaration says: what a group written
    /// through it (`form.button.onClicked`) is a member of. An alias of an id
    /// is of the type that object is written as.
    pub fn property_kind(&self, kind: &Kind<O::Type>, name: &str) -> Option<Kind<O::Type>> {
        self.property_kind_through(kind, name, 0)
    }

    fn property_kind_through(
        &self,
        kind: &Kind<O::Type>,
        name: &str,
        aliases: usize,
    ) -> Option<Kind<O::Type>> {
        let mut kind = kind.clone();
        for _ in 0..DEPTH {
            match kind {
                Kind::Builtin(ty) => {
                    return self.oracle.property(ty, name)?.value.map(Kind::Builtin);
                }
                Kind::Component(key) => {
                    let shape = self.project.shape(&key)?;
                    if let Some(declaration) = shape.properties.get(name) {
                        if declaration.is_list {
                            return None;
                        }
                        let types = self.of(&key.file);
                        if !declaration.is_alias() {
                            let parts: Vec<&str> = declaration.type_name.split('.').collect();
                            return types.find(&parts).map(|found| found.kind);
                        }
                        if aliases == ALIASES {
                            return None;
                        }
                        let (held, path) = types.alias(shape, declaration)?;
                        let mut target = types.written(&held.typed)?;
                        for name in path {
                            target = types.property_kind_through(&target, name, aliases + 1)?;
                        }
                        return Some(target);
                    }
                    kind = self.root(&key, shape)?;
                }
            }
        }
        None
    }

    /// The names a handler of the signal `name` may call its arguments. A
    /// type may have a property of the same name: `pressed` of a MouseArea.
    pub fn signal(&self, kind: &Kind<O::Type>, name: &str) -> Option<Vec<String>> {
        self.lookup_signal(kind, name).found()
    }

    /// As [`signal`](Self::signal), but says whether a signal that is not
    /// found is not there or may be.
    pub fn lookup_signal(&self, kind: &Kind<O::Type>, name: &str) -> Lookup<Vec<String>> {
        let mut kind = kind.clone();
        for _ in 0..DEPTH {
            match kind {
                Kind::Builtin(ty) => {
                    return match self.oracle.signal(ty, name) {
                        Some(parameters) => Lookup::Found(parameters),
                        None if self.oracle.members_known(ty) => Lookup::Missing,
                        None => Lookup::Undecided,
                    };
                }
                Kind::Component(key) => {
                    let Some(shape) = self.project.shape(&key) else {
                        return Lookup::Undecided;
                    };
                    if let Some(parameters) = shape.signals.get(name) {
                        let names = parameters.iter().map(|param| param.name.clone());
                        return Lookup::Found(names.collect());
                    }
                    if let Some(property) = name.strip_suffix("Changed")
                        && shape.properties.contains_key(property)
                    {
                        return Lookup::Found(Vec::new());
                    }
                    if self.project.is_partial(&key.file) {
                        return Lookup::Undecided;
                    }
                    let Some(root) = self.root(&key, shape) else {
                        return Lookup::Undecided;
                    };
                    kind = root;
                }
            }
        }
        Lookup::Undecided
    }

    /// The property whose new value the signal `name` carries to its
    /// handlers, when it is a builtin type's: `text`, of the
    /// `textChanged(text)` of a Text. Most carry nothing, and the change of a
    /// property a component declares never does.
    pub fn carried<'n>(&self, kind: &Kind<O::Type>, name: &'n str) -> Option<&'n str> {
        let property = name.strip_suffix("Changed")?;
        let mut kind = kind.clone();
        for _ in 0..DEPTH {
            match kind {
                Kind::Builtin(ty) => {
                    let parameters = self.oracle.signal(ty, name)?;
                    let [parameter] = parameters.as_slice() else {
                        return None;
                    };
                    // Not the value, by the name it is given: by how much a
                    // handler moved (`scaleChanged(delta)`), the event
                    // (`mouseXChanged(mouse)`).
                    if matches!(parameter.as_str(), "delta" | "mouse") {
                        return None;
                    }
                    return self.oracle.property(ty, property).map(|_| property);
                }
                Kind::Component(key) => {
                    let shape = self.project.shape(&key)?;
                    if shape.signals.contains_key(name) || shape.properties.contains_key(property) {
                        return None;
                    }
                    kind = self.root(&key, shape)?;
                }
            }
        }
        None
    }

    /// The properties whoever makes an object of the type has to set: what
    /// the components in its chain require, and what the builtin type the
    /// chain ends in does.
    pub fn required(&self, kind: &Kind<O::Type>) -> Vec<String> {
        let mut required: Vec<String> = Vec::new();
        let mut add = |name: &str| {
            if !required.iter().any(|known| known == name) {
                required.push(name.to_string());
            }
        };
        let mut kind = kind.clone();
        for _ in 0..DEPTH {
            match kind {
                Kind::Builtin(ty) => {
                    self.oracle.required(ty).iter().for_each(|name| add(name));
                    break;
                }
                Kind::Component(key) => {
                    let Some(shape) = self.project.shape(&key) else {
                        break;
                    };
                    shape.required.iter().for_each(|name| add(name));
                    let Some(root) = self.root(&key, shape) else {
                        break;
                    };
                    kind = root;
                }
            }
        }
        required
    }

    /// The property objects written inside one of the type go to, when it is
    /// a template: a Repeater's `delegate`.
    pub fn default_component(&self, kind: &Kind<O::Type>) -> Option<String> {
        let mut kind = kind.clone();
        for _ in 0..DEPTH {
            match kind {
                Kind::Builtin(ty) => {
                    let name = self.oracle.default_property(ty)?;
                    let is_component = self
                        .oracle
                        .property(ty, name)
                        .is_some_and(|property| property.is_component);
                    return is_component.then(|| name.to_string());
                }
                Kind::Component(key) => {
                    let shape = self.project.shape(&key)?;
                    if shape.has_default {
                        return shape.default_component.clone();
                    }
                    kind = self.root(&key, shape)?;
                }
            }
        }
        None
    }

    /// Whether an object written inside one of the type is its child, so
    /// that object's `parent` is the one it is written in: the type's
    /// objects go to Item's `data`.
    ///
    /// DECISION: a type that may put them elsewhere is not one: a component
    /// that declares a `default property` of its own (an alias to an inner
    /// item's `data`), a Flickable and the views built on it (their content
    /// item), and a Window (its content item, in Qt).
    pub fn keeps_children(&self, kind: &Kind<O::Type>) -> bool {
        let mut kind = kind.clone();
        for _ in 0..DEPTH {
            match kind {
                Kind::Builtin(ty) => {
                    let oracle = self.oracle;
                    if oracle.default_property(ty) != Some("data") {
                        return false;
                    }
                    let Some(item) = oracle.module_type("QtQuick", "Item") else {
                        return false;
                    };
                    let elsewhere = [
                        oracle.module_type("QtQuick", "Flickable"),
                        oracle.module_type("QtQuick", "Window"),
                    ];
                    let mut at = Some(ty);
                    for _ in 0..DEPTH {
                        let Some(here) = at else {
                            return false;
                        };
                        if here == item {
                            return true;
                        }
                        if elsewhere.contains(&Some(here)) {
                            return false;
                        }
                        at = oracle.prototype(here);
                    }
                    return false;
                }
                Kind::Component(key) => {
                    let Some(shape) = self.project.shape(&key) else {
                        return false;
                    };
                    if shape.has_default {
                        return false;
                    }
                    let Some(root) = self.root(&key, shape) else {
                        return false;
                    };
                    kind = root;
                }
            }
        }
        false
    }
}

fn file_found<T>(file: &str) -> Found<T> {
    Found {
        kind: Kind::Component(Key {
            file: file.to_string(),
            inline: None,
        }),
        origin: Origin::File(file.to_string()),
    }
}

/// The name of the file the type a shader is has under the shader's key
/// (`ripple.wgsl/Shader`), which the compiler makes of the shader.
pub const SHADER_TYPE: &str = "Shader";

/// `Badge` of `ui/Badge.qml` and of the `ui/Badge.ui.qml` Qt Design Studio
/// writes: the name a file's component is used by. `ljos_ir::files` has the
/// same for what links no parser, and this crate builds without that one: a
/// test of `ljos_compiler`, which has both, holds them together.
pub fn component_name(file: &str) -> &str {
    let name = file.rsplit(['/', '\\']).next().unwrap_or(file);
    let name = name
        .strip_suffix(".qml")
        .or_else(|| name.strip_suffix(".ljos"))
        .filter(|name| !name.is_empty())
        .unwrap_or(name);
    name.strip_suffix(".ui")
        .filter(|name| !name.is_empty())
        .unwrap_or(name)
}

/// What `name` is on a builtin type.
pub fn builtin_member<O: TypeOracle>(
    oracle: &O,
    ty: O::Type,
    name: &str,
) -> Option<Member<O::Type>> {
    if let Some(property) = oracle.property(ty, name) {
        return Some(Member::Property(property));
    }
    if oracle.signal(ty, name).is_some() {
        return Some(Member::Signal);
    }
    oracle.has_method(ty, name).then_some(Member::Method)
}

pub(crate) fn shape_member<T>(shape: &Shape, name: &str) -> Option<Member<T>> {
    if let Some(declaration) = shape.properties.get(name) {
        return Some(Member::Property(Property {
            is_final: declaration.is_final,
            ..Property::declared(
                &declaration.type_name,
                declaration.is_list,
                declaration.is_readonly,
            )
        }));
    }
    if shape.signals.contains_key(name) {
        return Some(Member::Signal);
    }
    if shape.functions.contains_key(name) {
        return Some(Member::Method);
    }
    // A property comes with the signal that says it changed.
    let property = name.strip_suffix("Changed")?;
    shape
        .properties
        .contains_key(property)
        .then_some(Member::Signal)
}
