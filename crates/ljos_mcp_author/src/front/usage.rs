//! The types and members a project's QML uses, as the table of types names
//! them: what `ljos check --port` weighs against what Ljós has.
//!
//! The walk is the checker's (`check.rs`): the same loader, the same
//! `ljos_front` tree, the same reading of groups, handlers and attached
//! properties. What differs is what it keeps. A name that resolves to a type
//! of a module Qt or Ljós provides is a *use* of `Module.Type` (the module
//! being the one the file imported it from) or of `Module.Type.member`. A
//! type or member the project provides itself (a QML file, a module of its
//! own `qmldir`, a property a component declares) is not a use of anything
//! but what it is built on: `MyButton { checked: true }` uses
//! `Button.checked`. So is one of a module on the program's import path
//! ([`LjosFrontEnd::with_import_path`]), whose files are read for what they
//! are built on and not for what they use. Nor is a type the program
//! registers from Rust ([`LjosFrontEnd::with_types`]): it is known by its
//! name alone, so what is written on it is not looked at.
//!
//! A type of a module Ljós does not build stands in as an empty `Item` when
//! the program runs. It is a use of the module that has it, never of `Item`:
//! what stands in is what the runtime makes of it and not what the file
//! wrote.
//!
//! A name no table and no file has is a use of the one module it can be of,
//! where the file imports only one that may have types nothing here lists
//! (`may_have_more`). Of several it is any one's, and is not placed.
//!
//! Members are attributed to the type the object is (or, for a component, the
//! builtin type its chain ends in), not to the base that declares them, so a
//! row says what a file wrote. The table lookups that decide whether Ljós has
//! one walk the base chain.
//!
//! Methods and property reads in scripts are found only as `id.name` and
//! `id.name(...)` where `id` is an object of the file: the front end does not
//! infer the type of any other expression, and a guess would only add noise.
//! A method every object has (`id.destroy()`), which no table lists, is a use
//! of the type's as well, so a ledger's row for it is asked.

use std::{
    collections::HashSet,
    path::{Path, PathBuf},
};

use ljos_front::{
    QtType, QtTypeOracle, TypeOracle,
    project::{Key, Shape as Declares, Source, is_script, is_shader, summarize},
    scope::{Declared, Object, Tree, handled, is_group},
    types::{Kind, Lookup, Origin, Types},
};
use ljos_syntax::{
    Allocator, GetSpan,
    ast::{LjosBindingValue, LjosMember, LjosObject},
    js::{CallExpression, Expression, StaticMemberExpression},
};
use oxc_ast_visit::{Visit, walk};
use oxc_syntax::scope::ScopeFlags;

use super::{
    LjosFrontEnd,
    check::{Shape, shape},
    last_part,
    load::Loader,
};
use crate::{
    MemberKind,
    api::{qt_kind, value_path_known},
};

/// Whether the front end could place a use in a table of types.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Resolution {
    /// The type or member is one the tables describe.
    Resolved,
    /// Nothing the file imports provides it; the text says what is known.
    Unresolved(String),
}

/// One place a file uses a type of a module, or a member of one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ApiUse {
    /// The file, from the project's root, as written on disk (`ui/Main.qml`).
    pub file: String,
    /// The module the type was imported from. For an unresolved type: the one
    /// module the file imports that may have it, when there is exactly one,
    /// else empty.
    pub module: String,
    /// The type as the file writes it (`Rectangle`, `C.Button`).
    pub type_name: String,
    /// None for a use of the type itself. A path for a member of a value
    /// (`font.pixelSize`), a handler by its name (`onClicked`).
    pub member: Option<String>,
    pub kind: MemberKind,
    pub resolution: Resolution,
}

/// Everything a project's QML uses.
#[derive(Clone, Debug, Default)]
pub struct Usage {
    /// Files read and analysed.
    pub files: usize,
    /// Files that did not parse whole: what they use is not in `uses`.
    pub unparsed: Vec<String>,
    pub uses: Vec<ApiUse>,
}

/// Directories are walked without following links, and without the places
/// tools keep their output.
fn qml_files(root: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let mut stack = vec![root.to_owned()];
    while let Some(dir) = stack.pop() {
        let Ok(read) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in read.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            match entry.file_type() {
                Ok(t) if t.is_dir() && !crate::tools::skipped_dir(&name) => {
                    stack.push(entry.path())
                }
                Ok(t) if t.is_file() && ljos_ir::files::split(&name).is_some() => {
                    found.push(entry.path())
                }
                _ => {}
            }
        }
    }
    found.sort();
    found
}

pub(super) fn collect(front: &LjosFrontEnd) -> Usage {
    let root = front.root.as_path();
    let mut loader = Loader::new(root);
    let mut usage = Usage::default();
    let mut parsed_ok: Vec<(String, String, String)> = Vec::new();
    for path in qml_files(root) {
        let Some(key) = loader.key(&path) else {
            continue;
        };
        // The file as it is named, `.qml` or `.ljos`.
        let shown = path
            .strip_prefix(root)
            .map_or_else(|_| path.to_string_lossy(), |p| p.to_string_lossy())
            .replace('\\', "/");
        let Ok(text) = std::fs::read_to_string(&path) else {
            loader.insert(&key, &path, None);
            usage.unparsed.push(shown);
            continue;
        };
        let allocator = Allocator::default();
        let parsed = ljos_syntax::parse(&allocator, &text);
        if parsed.is_ok() {
            loader.insert(&key, &path, Some(summarize(&parsed.document)));
            parsed_ok.push((key, shown, text));
        } else {
            // What did parse still tells others what this file's type has.
            loader.insert_partial(&key, &path, &text);
            usage.unparsed.push(shown);
        }
    }
    loader.settle();
    loader.discover_modules();
    loader.name_types(&front.types, &[]);
    loader.follow(&front.import_path);
    loader.settle();

    usage.files = parsed_ok.len();
    for (key, shown, text) in &parsed_ok {
        file(&loader, key, shown, text, &mut usage.uses);
    }
    usage
}

fn file(loader: &Loader<'_>, key: &str, shown: &str, source: &str, out: &mut Vec<ApiUse>) {
    let allocator = Allocator::default();
    let mut parsed = ljos_syntax::parse(&allocator, source);
    if !parsed.is_ok() {
        return;
    }
    let oracle = QtTypeOracle;
    let types = Types::new(&loader.project, &oracle, key);
    let mut errors = Vec::new();
    let mut tree = Tree::analyze(&parsed.document, types, &mut errors);
    if !tree.named_templates.is_empty()
        && ljos_ir::Dialect::of(shown) == Some(ljos_ir::Dialect::Ljos)
    {
        // Read as the compiler reads it: `component: Page` is a `Page`.
        let named = std::mem::take(&mut tree.named_templates);
        drop(tree);
        ljos_compiler::name_templates_in(&allocator, &mut parsed.document, &named);
        tree = Tree::analyze(&parsed.document, types, &mut Vec::new());
    }

    let name = shown.to_owned();
    let mut walk = Walk {
        loader,
        tree: &tree,
        types,
        file: &name,
        bases: Vec::new(),
        out,
    };
    for object in &tree.objects {
        let base = walk.base_of(object);
        walk.bases.push(base);
    }
    for object in &tree.objects {
        walk.type_use(&object.name);
    }
    walk.child(&parsed.document.root);
}

/// What an object is as far as its members go: the builtin type its chain of
/// components ends in, with the module and name a file writes it by.
struct Base {
    module: String,
    name: String,
    ty: QtType,
    /// What the object and those components declare themselves.
    own: Names,
}

/// Names declared in QML, which are the declaration's wherever the object is
/// used, whatever the type below them has by the same name.
#[derive(Default)]
struct Names {
    members: HashSet<String>,
    /// Those of them a handler can be written for.
    signals: HashSet<String>,
}

impl Names {
    fn property(&mut self, name: &str) {
        self.members.insert(name.to_owned());
        self.signal(&format!("{name}Changed"));
    }

    fn signal(&mut self, name: &str) {
        self.members.insert(name.to_owned());
        self.signals.insert(name.to_owned());
    }

    fn component(&mut self, shape: &Declares) {
        for name in shape.properties.keys() {
            self.property(name);
        }
        for name in shape.signals.keys() {
            self.signal(name);
        }
        self.members.extend(shape.functions.keys().cloned());
    }

    fn object(&mut self, object: &Object<'_, QtType>) {
        for (name, declared) in &object.declared {
            match declared {
                Declared::Property { .. } => self.property(name),
                Declared::Signal(_) => self.signal(name),
                Declared::Function => {
                    self.members.insert((*name).to_owned());
                }
            }
        }
    }

    /// Whether `name`, a member or a handler, is one of them.
    fn has(&self, name: &str) -> bool {
        self.members.contains(name)
            || handled(name).is_some_and(|signal| self.signals.contains(&signal))
    }
}

struct Walk<'w, 'a> {
    loader: &'w Loader<'w>,
    tree: &'w Tree<'a, QtType>,
    types: Types<'w, QtTypeOracle>,
    file: &'w str,
    /// One per object of the tree. None where the members cannot be told: the
    /// type is unknown, its body is read by the type itself (`Connections`),
    /// or its chain is not known in full.
    bases: Vec<Option<Base>>,
    out: &'w mut Vec<ApiUse>,
}

/// What a name written for a type is a use of.
enum Named {
    /// Nothing itself: a component of the project's, or a type of the
    /// program's, whose component has a root of no name.
    Component(Key),
    /// A type a table describes, of the module the file has the name from.
    Type { ty: QtType, module: String },
    /// Something no table has.
    Unknown,
}

fn named(types: &Types<'_, QtTypeOracle>, parts: &[&str]) -> Named {
    let Some(found) = types.find(parts) else {
        return Named::Unknown;
    };
    match found.kind {
        Kind::Component(key) => Named::Component(key),
        // The type found is the `Item` that stands in, for any name.
        Kind::Builtin(_) if matches!(found.origin, Origin::StandIn(_)) => {
            match stood_in_for(types, parts) {
                Some((ty, module)) => Named::Type { ty, module },
                None => Named::Unknown,
            }
        }
        Kind::Builtin(ty) => Named::Type {
            ty,
            module: module_of(types, parts, ty),
        },
    }
}

/// Whose a type is that no table and no file has.
enum Home {
    /// The one module of Qt's it can be of: Ljós lacks it.
    Module(String),
    /// Not known. `module` is the one that may have it, or empty.
    Unsure { module: String, why: String },
}

/// Whether some module a table describes, or one Ljós does not build, has a
/// type called `name`: a file that does not get it lacks an import.
fn is_elsewhere(name: &str) -> bool {
    qt_types::stands_in_as_item(name)
        || qt_types::modules()
            .into_iter()
            .filter_map(qt_types::module)
            .any(|module| module.type_named(name).is_some())
}

/// Whether `uri` is a module of Ljós's API, which its own table lists whole.
fn is_ljos_module(uri: &str) -> bool {
    uri == "Ljos" || uri.starts_with("Ljos.")
}

/// The module the file has the type `parts` from, of those it imports for
/// which `has` says what the name is there, with what it said. Where more
/// than one has it, the front end's rule picks ([`Types::find`]): the last
/// that has the type itself, else the last that brings it with another
/// module; in a `.ljos` file the last.
fn imported_from<T>(
    types: &Types<'_, QtTypeOracle>,
    parts: &[&str],
    has: impl Fn(&str, &str) -> Option<T>,
) -> Option<(T, String)> {
    let (qualifier, name) = match parts {
        [name] => (None, *name),
        [qualifier, name] => (Some(*qualifier), *name),
        _ => return None,
    };
    let summary = types.project.summary(types.file)?;
    let mut brought = None;
    for import in summary.imports.iter().rev() {
        if import.alias.as_deref() != qualifier {
            continue;
        }
        let Source::Module(uri) = &import.source else {
            continue;
        };
        let Some(it) = has(uri, name) else {
            continue;
        };
        if summary.ljos || !types.oracle.only_brings(uri, name) {
            return Some((it, uri.clone()));
        }
        brought.get_or_insert_with(|| (it, uri.clone()));
    }
    brought
}

/// The type `parts` is in the table of a module Ljós does not build, and
/// that module, where the file has the name from no other. None when no such
/// table has it, or this build has none.
fn stood_in_for(types: &Types<'_, QtTypeOracle>, parts: &[&str]) -> Option<(QtType, String)> {
    let oracle = types.oracle;
    imported_from(types, parts, |uri, name| {
        (oracle.stands_in(uri) && !types.project.has_module(uri))
            .then(|| oracle.module_type(uri, name))?
    })
}

/// The builtin type `parts` ends in, however many components down, with the
/// module and name it is written by where it stops being a component, and in
/// `own` what those components declare. None where that is a type no table
/// describes, the program's among them.
fn resolve(
    types: &Types<'_, QtTypeOracle>,
    parts: &[&str],
    own: &mut Names,
    depth: usize,
) -> Option<(QtType, String, String)> {
    if depth > 64 {
        return None;
    }
    match named(types, parts) {
        Named::Unknown => None,
        Named::Type { ty, module } => Some((ty, module, (*parts.last()?).to_owned())),
        Named::Component(key) => {
            let shape = types.project.shape(&key)?;
            own.component(shape);
            let root: Vec<&str> = shape.root.iter().map(String::as_str).collect();
            let there = Types::new(types.project, types.oracle, &key.file);
            resolve(&there, &root, own, depth + 1)
        }
    }
}

/// The module `ty` is imported from where the file writes `parts`: the import
/// that gives the name, not the module the table happens to file the type in
/// (Controls' `Button` is described under `QtQuick.Controls.Basic`) nor the
/// one Ljós builds it in (`RuntimeLoader` of `QtQuick3D.AssetUtils`).
fn module_of(types: &Types<'_, QtTypeOracle>, parts: &[&str], ty: QtType) -> String {
    let oracle = types.oracle;
    imported_from(types, parts, |uri, name| {
        let gives = oracle.module_type(uri, name) == Some(ty)
            || oracle
                .built_in(uri, name)
                .is_some_and(|home| oracle.module_type(home, name) == Some(ty));
        gives.then_some(())
    })
    .map_or_else(|| ty.0.module.to_owned(), |((), uri)| uri)
}

/// What sits between `a.b` and a member: `id.name` accessed in a script, and
/// which of those are called.
#[derive(Default)]
struct Accesses<'a> {
    members: Vec<(&'a str, &'a str, u32)>,
    calls: HashSet<u32>,
}

impl<'a> Visit<'a> for Accesses<'a> {
    fn visit_call_expression(&mut self, it: &CallExpression<'a>) {
        if matches!(it.callee, Expression::StaticMemberExpression(_)) {
            self.calls.insert(it.callee.span().start);
        }
        walk::walk_call_expression(self, it);
    }

    fn visit_static_member_expression(&mut self, it: &StaticMemberExpression<'a>) {
        if let Expression::Identifier(object) = &it.object {
            self.members.push((
                object.name.as_str(),
                it.property.name.as_str(),
                it.span.start,
            ));
        }
        walk::walk_static_member_expression(self, it);
    }
}

impl<'a> Walk<'_, 'a> {
    fn base_of(&self, object: &Object<'a, QtType>) -> Option<Base> {
        let kind = object.kind.as_ref()?;
        // Complete: every member of the chain is known, and the body is the
        // type's own to read (`Connections` and `ListElement` are not).
        let Shape::Complete(_) = shape(&self.types, Some(kind)) else {
            return None;
        };
        // A QML file that shares its name with a type some C++ registers may
        // not be the type that is meant.
        if matches!(kind, Kind::Component(_)) && self.loader.native(last_part(&object.name)) {
            return None;
        }
        let parts: Vec<&str> = object.name.split('.').collect();
        let mut own = Names::default();
        own.object(object);
        let (found, module, name) = resolve(&self.types, &parts, &mut own, 0)?;
        // Asked again of the type the chain ends in, which is another than
        // the object's own where that one stands in for it.
        let Shape::Complete(ty) = shape(&self.types, Some(&Kind::Builtin(found))) else {
            return None;
        };
        Some(Base {
            module,
            name,
            ty,
            own,
        })
    }

    fn push(
        &mut self,
        module: &str,
        type_name: &str,
        member: Option<String>,
        kind: MemberKind,
        resolution: Resolution,
    ) {
        self.out.push(ApiUse {
            file: self.file.to_owned(),
            module: module.to_owned(),
            type_name: type_name.to_owned(),
            member,
            kind,
            resolution,
        });
    }

    /// What a name no table has is, by what the build can tell: with Qt's
    /// table it is nothing either has, without it a name Qt might have and
    /// Ljós has not.
    fn absent() -> Resolution {
        if qt_types::has_qt_table() {
            Resolution::Unresolved("not a member of the type in any table of types".to_owned())
        } else {
            Resolution::Resolved
        }
    }

    fn type_use(&mut self, name: &str) {
        let parts: Vec<&str> = name.split('.').collect();
        match named(&self.types, &parts) {
            Named::Component(_) => {}
            Named::Type { module, .. } => self.push(
                &module,
                last_part(name),
                None,
                MemberKind::Type,
                Resolution::Resolved,
            ),
            Named::Unknown => self.unresolved_type(name),
        }
    }

    fn unresolved_type(&mut self, name: &str) {
        let last = last_part(name);
        // The file exists and did not parse, or some C++ registers the type.
        if self.loader.broken.contains(last) || self.loader.native(last) {
            return;
        }
        let (module, resolution) = match self.home_of(name) {
            Home::Module(module) => (module, Resolution::Resolved),
            Home::Unsure { module, why } => (module, Resolution::Unresolved(why)),
        };
        // The module's own name for it, or what the file wrote.
        let written = if resolution == Resolution::Resolved {
            last
        } else {
            name
        };
        self.push(&module, written, None, MemberKind::Type, resolution);
    }

    /// Whose the type `name` is, that nothing here has.
    fn home_of(&self, name: &str) -> Home {
        let unsure = |module: &str, why: String| Home::Unsure {
            module: module.to_owned(),
            why,
        };
        let (qualifier, last) = match name.split_once('.') {
            Some((qualifier, last)) => (Some(qualifier), last),
            None => (None, name),
        };
        let nowhere = "not provided by any module the file imports";
        let Some(summary) = self.loader.project.summary(self.types.file) else {
            return unsure("", nowhere.to_owned());
        };
        if qualifier.is_none()
            && let Some((import, _)) = summary.named(last)
        {
            return unsure("", format!("not known to be in `{}`", import.specifier));
        }

        let mut homes: Vec<&str> = Vec::new();
        for import in &summary.imports {
            if import.alias.as_deref() != qualifier {
                continue;
            }
            match &import.source {
                Source::Module(uri) => {
                    if self.may_have_more(uri) && !homes.contains(&uri.as_str()) {
                        homes.push(uri);
                    }
                }
                Source::Path(path) => {
                    let types = !is_script(path) && !is_shader(path);
                    if types && !self.loader.reads(self.types.file, path) {
                        return unsure(
                            "",
                            format!(
                                "may be in `{path}`, which is outside the project and its \
                                 import path and was not read"
                            ),
                        );
                    }
                }
            }
        }
        if qualifier.is_none() {
            // A file sees the module it is in without importing it.
            for uri in self.loader.project.modules_of(self.types.file) {
                if self.loader.is_open(uri) && !homes.contains(&uri.as_str()) {
                    homes.push(uri);
                }
            }
        }

        let stands_in = |uri: &&&str| self.types.oracle.stands_in(uri);
        // `WebEngineView` is known to be of a module Ljós does not build.
        if self.types.oracle.stands_in_as_item(last)
            && let [module] = homes.iter().filter(stands_in).collect::<Vec<_>>()[..]
        {
            return Home::Module((*module).to_owned());
        }
        match homes[..] {
            [] => unsure("", nowhere.to_owned()),
            // Whatever it is, it is of a module Ljós does not build.
            [module] if self.types.oracle.stands_in(module) => Home::Module(module.to_owned()),
            [module] if qt_types::module(module).is_some() => {
                // `Button` in a file that imports `QtQuick` alone.
                if is_elsewhere(last) {
                    unsure("", nowhere.to_owned())
                } else {
                    Home::Module(module.to_owned())
                }
            }
            [module] => unsure(
                module,
                format!("not in what is known of `{module}`, which may have more types"),
            ),
            _ => {
                let homes: Vec<String> = homes.iter().map(|uri| format!("`{uri}`")).collect();
                unsure(
                    "",
                    format!(
                        "of one of {}, any of which may have types not known here",
                        homes.join(", ")
                    ),
                )
            }
        }
    }

    /// Whether the module `uri` may have types nothing here says it has. The
    /// project's own and those of its import path have what their description
    /// lists, unless it says there is more. Of the others only Qt's table
    /// lists all: what Ljós builds of a module of Qt's need not be all it
    /// has.
    fn may_have_more(&self, uri: &str) -> bool {
        if self.loader.project.has_module(uri) {
            return self.loader.is_open(uri);
        }
        match qt_types::module(uri) {
            Some(module) => module.is_own && !is_ljos_module(uri),
            None => true,
        }
    }

    fn child(&mut self, object: &LjosObject<'a>) {
        if let Some(index) = self.tree.index_of(object) {
            self.members(object, index, &[]);
        }
    }

    /// `group` is the names that lead from the owner to `object` when it is a
    /// group (`font { }`).
    fn members(&mut self, object: &LjosObject<'a>, owner: usize, group: &[&'a str]) {
        for member in &object.members {
            match member {
                LjosMember::Object(child) if is_group(child) => {
                    let mut path = group.to_vec();
                    path.extend(child.type_name.parts.iter().copied());
                    self.members(child, owner, &path);
                }
                LjosMember::Object(child) => self.child(child),
                LjosMember::Binding(binding) => {
                    let mut path = group.to_vec();
                    path.extend(binding.name.parts.iter().copied());
                    self.binding(owner, &path);
                    self.value(&binding.value, owner);
                }
                LjosMember::Property(declaration) => {
                    if let Some(value) = &declaration.value {
                        self.value(value, owner);
                    }
                }
                LjosMember::Function(function) => {
                    let mut accesses = Accesses::default();
                    accesses.visit_function(function, ScopeFlags::Function);
                    self.script(owner, &accesses);
                }
                LjosMember::InlineComponent(inline) => self.child(&inline.object),
                LjosMember::Signal(_) | LjosMember::Enum(_) => {}
            }
        }
    }

    fn value(&mut self, value: &LjosBindingValue<'a>, owner: usize) {
        let mut accesses = Accesses::default();
        match value {
            LjosBindingValue::Expression(e) => accesses.visit_expression(e),
            LjosBindingValue::Statement(s) => accesses.visit_statement(s),
            LjosBindingValue::Object(o) => return self.child(o),
            LjosBindingValue::Objects(os) => {
                for o in os {
                    self.child(o);
                }
                return;
            }
        }
        self.script(owner, &accesses);
    }

    /// `id.name` and `id.name()` where `id` is an object of the file and the
    /// table knows the name on its type.
    fn script(&mut self, owner: usize, accesses: &Accesses<'a>) {
        for (id, name, offset) in &accesses.members {
            let mut context = Some(self.tree.objects[owner].context);
            let mut target = None;
            while let Some(at) = context {
                target = target.or_else(|| self.tree.id_in(at, id));
                context = self.tree.contexts[at].outer;
            }
            let Some(target) = target else { continue };
            let Some(base) = &self.bases[target] else {
                continue;
            };
            if base.own.has(name) {
                continue;
            }
            let Some(mut kind) = qt_kind(base.ty.0, name) else {
                continue;
            };
            if accesses.calls.contains(offset) && kind == MemberKind::Property {
                kind = MemberKind::Method;
            }
            let (module, type_name) = (base.module.clone(), base.name.clone());
            self.push(
                &module,
                &type_name,
                Some((*name).to_owned()),
                kind,
                Resolution::Resolved,
            );
        }
    }

    fn binding(&mut self, owner: usize, path: &[&'a str]) {
        if path == ["id"] {
            return;
        }
        let first = path[0];
        if first.starts_with(|c: char| c.is_ascii_uppercase()) {
            return self.attached(path);
        }
        // `rect.width: 3` in a state's changes names another object's member.
        if path.len() > 1 && self.tree.objects.iter().any(|o| o.id == Some(first)) {
            return;
        }
        let Some(base) = &self.bases[owner] else {
            return;
        };
        if base.own.has(first) {
            return;
        }
        let (module, type_name, ty) = (base.module.clone(), base.name.clone(), base.ty.0);
        let member = path.join(".");
        match qt_kind(ty, first) {
            Some(kind) => {
                // `font.pixelSize`: the rest are members of the value.
                let resolution = if path.len() > 1 && !value_path_known(ty, path) {
                    Self::absent()
                } else {
                    Resolution::Resolved
                };
                self.push(&module, &type_name, Some(member), kind, resolution);
            }
            None => {
                // A component of the file may declare it; only a name the
                // chain definitely lacks is not the file's own.
                let missing = self.tree.lookup(self.types, owner, first) == Lookup::Missing
                    && handled(first).is_none_or(|s| {
                        self.tree.lookup_signal(self.types, owner, &s) == Lookup::Missing
                    });
                if missing {
                    let kind = if handled(first).is_some() {
                        MemberKind::Signal
                    } else {
                        MemberKind::Property
                    };
                    self.push(&module, &type_name, Some(member), kind, Self::absent());
                }
            }
        }
    }

    /// `Layout.fillWidth`, `Keys.onPressed`: a use of the type that attaches
    /// and of its attached member.
    fn attached(&mut self, path: &[&'a str]) {
        // `C.Layout.fillWidth` has a qualified type; `Layout.fillWidth` not,
        // nor `Drag.hotSpot.x`, whose third name is a member of a value.
        let qualified = path.len() >= 3 && path[1].starts_with(|c: char| c.is_ascii_uppercase());
        let (type_parts, rest) = if qualified {
            (&path[..2], &path[2..])
        } else {
            (&path[..1], &path[1..])
        };
        let written = type_parts.join(".");
        let (ty, module) = match named(&self.types, type_parts) {
            Named::Component(_) => return,
            Named::Unknown => return self.unresolved_type(&written),
            Named::Type { ty, module } => (ty, module),
        };
        let type_name = last_part(&written).to_owned();
        self.push(
            &module,
            &type_name,
            None,
            MemberKind::Type,
            Resolution::Resolved,
        );
        let Some(first) = rest.first() else { return };
        if ty.0.attached().is_none() {
            return;
        }
        let (kind, resolution) = match qt_kind(ty.0, first) {
            Some(kind) if value_path_known(ty.0, rest) => (kind, Resolution::Resolved),
            Some(kind) => (kind, Self::absent()),
            None => (
                if handled(first).is_some() {
                    MemberKind::Signal
                } else {
                    MemberKind::Property
                },
                Self::absent(),
            ),
        };
        self.push(&module, &type_name, Some(rest.join(".")), kind, resolution);
    }
}
