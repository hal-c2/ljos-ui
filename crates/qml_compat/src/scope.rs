//! What a name means where a file names it: its imports, in the order
//! written, the files of the project and the program's own types they
//! bring, and its ids and inline components.
//!
//! A type name a file writes is looked up here and nowhere else, so the
//! rules ([`crate::rules`]) ask the same question and get the same answer:
//! [`Scope::ty`] says which type a name is, and why the file is kept when
//! the lowered file would find another. A name a script reads is the
//! script's own before it is anything here: the script visitor asks that,
//! and then the qualifiers, types and ids here, in one place
//! (`Script::meaning`), for a rename and a member's type alike.

use std::{cell::RefCell, collections::HashMap};

use ljos_syntax::ast::{LjosImport, LjosImportSource};
use oxc_span::Span;
use qt_types::Type;

use crate::handlers::{Elsewhere, signal_of};
use crate::modules::{self, Ljos, Modules, Qt};
use crate::{
    CONTROLS_STYLE, Cause, Hider, Holds, Imported, Kept, Locals, Native, Natives, Owner,
    ProjectModule, Root, Taker, Ty, group, member_ty, not_in, renames_of, renames_on, rules,
    unnamed,
};

/// An import of the file, in the order written, that decides what a type
/// name is.
#[derive(Clone, Debug)]
enum Import {
    /// A module of Qt's the pass lowers ([`modules::ROWS`]).
    Qt(&'static modules::Row),
    /// A module of the program's own types ([`Natives`]).
    Native(String),
    /// A module a style is built from, whose import stays as written
    /// ([`modules::as_written`]).
    AsWritten(&'static qt_types::Module),
    Module(String),
    Dir(String),
    /// An import the pass could not read, read past only where it is asked
    /// for every reason the file is kept ([`crate::reasons`]): its
    /// description, where the table has one. A name it may have is not
    /// known, rather than a reason of its own (#1373).
    Unread(Option<&'static qt_types::Module>),
}

impl Import {
    fn imported(&self) -> Option<Imported<'_>> {
        match self {
            Import::Qt(_) | Import::Native(_) | Import::AsWritten(_) | Import::Unread(_) => None,
            Import::Module(uri) => Some(Imported::Module(uri)),
            Import::Dir(path) => Some(Imported::Dir(path)),
        }
    }
}

/// Where a name is found among the file's imports: of two that have it, Qt
/// finds the greater, and a lowered file the one on the later line.
// Qt 6.11: an import that has the type itself is found before one that only
// brings it with another module (`QtQuick.Controls` any control, `QtQuick`
// `QtQml`'s `Timer`), wherever the two are written, and of two alike the last
// is (measured on 6.12.1).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Place {
    /// Whether the import has the type itself.
    own: bool,
    /// Which of [`Scope::imports`] it is.
    line: usize,
}

impl Place {
    /// That of an import whose types are all its own: the project's files
    /// and the program's own types.
    fn own(line: usize) -> Place {
        Place { own: true, line }
    }

    /// That of `name` in the import `line` of the module `module`.
    fn of(module: &qt_types::Module, name: &str, line: usize) -> Place {
        Place {
            own: !module.only_brings(name),
            line,
        }
    }
}

/// Where a file of the project is, as this one finds it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Home {
    /// This file: an inline component.
    Here,
    /// The directory this file is in.
    Beside,
    /// A module of the project.
    Module(String),
    /// A directory this file imports, as written.
    Dir(String),
}

pub(crate) struct Scope<'s> {
    /// The modules the file imports, Qt's and the Ljós modules they lower
    /// to, and which line of [`imports`](Self::imports) each Ljós module
    /// takes.
    pub(crate) modules: Modules,
    pub(crate) locals: &'s dyn Locals,
    /// The imports that name types, in the order written ([`Place`]).
    imports: Vec<Import>,
    /// What [`imported_root`](Self::imported_root) found, by name.
    imported: RefCell<HashMap<String, Option<(usize, Root)>>>,
    pub(crate) natives: Option<&'s dyn Natives>,
    /// The modules of the program's own types the file imports.
    native_modules: Vec<String>,
    /// Each import of a Ljós module the pass writes, where, and whether
    /// under a name.
    writes: Vec<(String, usize, bool)>,
    pub(crate) ids: Vec<(String, Ty)>,
    pub(crate) inline: Vec<(String, Root)>,
    /// The names the file imports under (`import "box.js" as Box`), which
    /// Qt and Ljós find before a type of an import.
    pub(crate) qualifiers: Vec<String>,
    /// The modules imported under a name whose types the pass knows
    /// through it (`T.Button`): one whose import stays as written, or of
    /// the program's own types. A name also given to another import is not
    /// here.
    under: Vec<(String, Under)>,
    /// What the roots of the files beside it that the file's types are
    /// built on declare, as far as [`ty`](Self::ty) has followed them.
    beside: RefCell<Vec<String>>,
    /// The names, and where each was read, that only `Ljos.Core` has
    /// among Ljós's modules, read before the lowered file was known to
    /// import it: once it is, each is looked up again.
    core_waits: RefCell<Vec<(String, usize)>>,
    /// The Ljós module `QtQuick.Controls`'s types lower to: Basic's, or
    /// Material's where [`styled_as`] made its import Material's.
    controls: Ljos,
}

fn no(cause: impl Into<Cause>, at: usize) -> Kept {
    Kept {
        cause: cause.into(),
        at,
    }
}

/// What `import QtQuick.Controls` is where its style is not Basic, when
/// the pass still knows its types: Material's, where the program starts
/// with Material or where the file imports `QtQuick.Controls.Material`
/// after it, whose controls then stand for every one it names (#1292).
fn styled_as(
    imports: &[LjosImport<'_>],
    controls: &LjosImport<'_>,
    style: Option<&str>,
) -> Option<&'static modules::Row> {
    let material_after = imports
        .iter()
        .skip_while(|import| !std::ptr::eq(*import, controls))
        .skip(1)
        .any(|import| {
            import.alias.is_none()
                && matches!(&import.source, LjosImportSource::Module(name) if name.to_string() == crate::QT_MATERIAL)
        });
    (material_after || style == Some("Material")).then_some(&modules::CONTROLS_AS_MATERIAL)
}

impl<'s> Scope<'s> {
    pub(crate) fn new(modules: Modules, locals: &'s dyn Locals) -> Scope<'s> {
        Scope {
            modules,
            locals,
            imports: Vec::new(),
            imported: RefCell::default(),
            // Where the program's types are not described, Ljós's own
            // modules still are: they are in the table the pass reads.
            natives: Some(locals.natives().unwrap_or(&crate::own::Own)),
            native_modules: Vec::new(),
            writes: Vec::new(),
            ids: Vec::new(),
            inline: Vec::new(),
            qualifiers: Vec::new(),
            under: Vec::new(),
            beside: RefCell::default(),
            core_waits: RefCell::default(),
            controls: Qt::Controls.lowers_to(),
        }
    }

    /// Reads the file's imports, and gives those of Qt's modules the pass
    /// lowers, in the order written. What a name means is known from then
    /// on, but for the ids and inline components the pass collects.
    ///
    /// An import that keeps the file is its reason; asked for `every`
    /// reason, it is noted there and the next import is read, so that what
    /// does not depend on it is still looked at.
    pub(crate) fn read(
        &mut self,
        imports: &[LjosImport<'_>],
        mut every: Option<&mut Vec<Kept>>,
    ) -> Result<Vec<(&'static modules::Row, Span)>, Kept> {
        // Keeps the file for `$kept`; asked for every reason, notes it and
        // reads on with `$import`'s names not known (`$unread`).
        macro_rules! unread {
            ($import:expr, $kept:expr, $unread:expr) => {{
                let kept = $kept;
                match every.as_mut() {
                    Some(every) => {
                        every.push(kept);
                        match &$import.alias {
                            None => self.imports.push(Import::Unread($unread)),
                            Some(alias) => self.under.push((alias.name.to_string(), Under::Other)),
                        }
                        continue;
                    }
                    None => return Err(kept),
                }
            }};
        }
        // The imports of Qt's modules the pass lowers, in the order written.
        let mut qt_imports: Vec<(&'static modules::Row, Span)> = Vec::new();
        self.qualifiers = imports
            .iter()
            .filter_map(|import| import.alias.as_ref().map(|alias| alias.name.to_string()))
            .collect();
        // A module of Qt's Ljós's API has nothing of (QtLocation), first
        // met: it keeps the file only where there is something to lower
        // beside it. A file in Ljós's API that imports it too compiles as a
        // `.ljos` file with the import as written (`ljos-qt-import`), so it
        // is renamed, not kept (#1006).
        let mut no_api: Option<Kept> = None;
        let mut imports_ljos = false;
        let mut controls: Option<Ljos> = None;
        for import in imports {
            let at = import.span.start as usize;
            let name = match &import.source {
                LjosImportSource::Module(name) => name,
                // A directory's types are files of the project; one
                // imported under a name is only ever named through it.
                LjosImportSource::Path(path) => {
                    match &import.alias {
                        None if !group::is_script(path) => {
                            self.imports.push(Import::Dir((*path).to_string()));
                        }
                        None => {}
                        Some(alias) => self.under.push((alias.name.to_string(), Under::Other)),
                    }
                    continue;
                }
            };
            let uri = name.to_string();
            imports_ljos |= uri == "Ljos" || uri.starts_with("Ljos.");
            let row = modules::row(&uri).filter(|row| {
                import.alias.is_none() || row.under_name == modules::UnderName::Drops
            });
            if let Some(row) = row {
                // Taken away before the pass where this build describes
                // the module (`crate::unalias`).
                if import.alias.is_some() {
                    unread!(
                        import,
                        no(Cause::ImportedUnderName { uri }, at),
                        qt_types::module(row.uri)
                    );
                }
                let row = if row.styled && self.locals.controls_style() != Some(CONTROLS_STYLE) {
                    match styled_as(imports, import, self.locals.controls_style()) {
                        Some(row) => row,
                        None => {
                            let style = self.locals.controls_style().map(str::to_owned);
                            unread!(
                                import,
                                no(Cause::ControlsStyle { style }, at),
                                qt_types::module(row.uri)
                            );
                        }
                    }
                } else {
                    row
                };
                if let Err(cause) = self.modules.read(row) {
                    unread!(import, no(cause, at), qt_types::module(row.uri));
                }
                // A name of the plain import's is looked up in the module
                // its import lowers to, not in Basic's (#1292). Basic's
                // controls beside Material's under one Qt module would be
                // two Ljós modules for one name: the file is kept.
                if row.qt == Qt::Controls {
                    match controls {
                        Some(earlier) if earlier != row.lowers_to => {
                            let style = self.locals.controls_style().map(str::to_owned);
                            unread!(
                                import,
                                no(Cause::ControlsStyle { style }, at),
                                qt_types::module(row.uri)
                            );
                        }
                        _ => controls = Some(row.lowers_to),
                    }
                    self.controls = row.lowers_to;
                }
                qt_imports.push((row, import.span));
                if row.takes_the_line {
                    self.modules.imported(row.lowers_to, self.imports.len());
                }
                self.imports.push(Import::Qt(row));
                continue;
            }
            match uri.as_str() {
                // The program's own types are what it registers, in Qt's
                // API and in Ljós's: the import stays as it is written.
                other if self.natives.is_some_and(|n| n.has_module(other)) => {
                    if modules::written(other) {
                        self.writes
                            .push((other.to_owned(), at, import.alias.is_some()));
                    }
                    match &import.alias {
                        None => {
                            self.native_modules.push(other.to_owned());
                            self.imports.push(Import::Native(other.to_owned()));
                        }
                        Some(alias) => self
                            .under
                            .push((alias.name.to_string(), Under::Native(other.to_owned()))),
                    }
                }
                other => match self.locals.module(other) {
                    // Files of the project, lowered with this one
                    // ([`group`]); the line stays as it is.
                    Some(ProjectModule::Files) if import.alias.is_none() => {
                        // Its types are in sight as a directory's are, and
                        // which it has may change after the file is lowered.
                        self.imports.push(Import::Module(uri));
                    }
                    Some(ProjectModule::Files) => {
                        unread!(
                            import,
                            no(
                                Cause::ImportedUnderName {
                                    uri: other.to_owned(),
                                },
                                at,
                            ),
                            None
                        );
                    }
                    Some(ProjectModule::Native) => {
                        unread!(
                            import,
                            no(
                                Cause::NativeModule {
                                    uri: other.to_owned(),
                                },
                                at,
                            ),
                            None
                        );
                    }
                    None => {
                        // A module a style is built from stays as written,
                        // and its types keep Qt's names (docs/DIALECT.md
                        // §4.14, §4.23).
                        if let Some(module) = modules::as_written(other) {
                            match &import.alias {
                                None => self.imports.push(Import::AsWritten(module)),
                                Some(alias) => self
                                    .under
                                    .push((alias.name.to_string(), Under::AsWritten(module))),
                            }
                            continue;
                        }
                        // A module that builds on QtQuick names its types,
                        // and those are Qt's until Ljós has its own
                        // (docs/DIALECT.md).
                        let uri = other.to_owned();
                        let cause = match modules::missing(other) {
                            Some(missing) => {
                                no_api.get_or_insert(no(Cause::NoLjosApi { uri, missing }, at));
                                // Its names are none the pass knows: asked
                                // for every reason, they are read on as not
                                // known, like any import that keeps the
                                // file. Lowering plainly, a file in Ljós's
                                // API alone reads them as it did before.
                                if every.is_some() && import.alias.is_none() {
                                    self.imports.push(Import::Unread(qt_types::module(other)));
                                }
                                continue;
                            }
                            // A test is kept by design: `ljos test` runs
                            // `.qml` tests as they are written.
                            None if other == "QtTest" => Cause::TestStaysQml,
                            None if modules::is_toolkit_s(other) => {
                                match unnamed::why_module(other) {
                                    Some(why) => Cause::ModuleUnnamed { uri, why },
                                    None => Cause::ModuleNotLowered { uri },
                                }
                            }
                            // Its names may be any type's, a Qt type's
                            // among them, so the file waits for what
                            // describes them rather than guess.
                            None => Cause::ProgramModule { uri },
                        };
                        unread!(import, no(cause, at), qt_types::module(other));
                    }
                },
            }
        }
        if let Some(kept) = no_api
            && (!qt_imports.is_empty() || !imports_ljos)
        {
            match every {
                Some(every) => every.push(kept),
                None => return Err(kept),
            }
        }
        self.modules.share_lines();
        Ok(qt_imports)
    }

    /// Keeps a file that imports, beside the Qt modules the pass lowers,
    /// a Ljós module the pass writes for them that has a type of its own
    /// under a name of Qt's (`Ljos.Ui`'s `Rectangle`): Ljós's type would
    /// stand for Qt's, whose members are then not renamed. One whose types
    /// are Qt's where they share a name (`Ljos.Core`, whose `Timer` is
    /// QtQml's) is the import the lowered file has, once
    /// ([`imports_ljos`](Self::imports_ljos)).
    pub(crate) fn beside_what_it_lowers_to(&self) -> Result<(), Kept> {
        match self
            .writes
            .iter()
            .find(|(uri, _, aliased)| *aliased || self.names_qt_s_types_otherwise(uri))
        {
            Some((uri, at, _)) => Err(no(Cause::ImportsWhatItLowersTo { uri: uri.clone() }, *at)),
            None => Ok(()),
        }
    }

    /// Whether the Ljós module `uri` has a type of its own whose name is
    /// another type in a Qt module the pass has read.
    fn names_qt_s_types_otherwise(&self, uri: &str) -> bool {
        let Some(ljos) = qt_types::module(uri) else {
            return true;
        };
        let own = qt_types::native_types(uri)
            .into_iter()
            .chain(qt_types::written_types(uri))
            .flatten();
        own.into_iter().any(|name| {
            ljos.type_named(name).is_some_and(|ty| {
                self.modules
                    .read_qt()
                    .any(|qt| qt.type_named(name).is_some_and(|q| !std::ptr::eq(q, ty)))
            })
        })
    }

    /// The Ljós module `QtQuick.Controls`'s types lower to in this file.
    pub(crate) fn controls(&self) -> Ljos {
        self.controls
    }

    /// Whether the file imports `ljos` itself, without a name, beside the
    /// Qt modules that lower to it: the lowered file imports it there.
    pub(crate) fn imports_ljos(&self, ljos: Ljos) -> bool {
        self.writes
            .iter()
            .any(|(uri, _, aliased)| !aliased && uri == ljos.uri())
    }

    /// The import the lowered file finds `ljos`'s types by: the file's own
    /// import of it, which the lowered file keeps in its place, else the
    /// line of Qt's import that `ljos` takes.
    fn ljos_line(&self, ljos: Ljos) -> Option<usize> {
        self.imports_ljos(ljos)
            .then(|| {
                self.imports
                    .iter()
                    .rposition(|import| matches!(import, Import::Native(uri) if uri == ljos.uri()))
            })
            .flatten()
            .or_else(|| self.modules.line(ljos))
    }

    /// Whether `name`, read in a script, is JavaScript's global of the name
    /// in Qt's file and in the lowered one alike: no type of the project,
    /// of the program's own or of an inline component has it. Lowered, a
    /// script reads its globals before the types the file imports, so a
    /// type of Ljós's of the name (Ljos.Core's `Object`) is not found.
    pub(crate) fn is_script_global(&self, name: &str) -> bool {
        ljos_syntax::JS_GLOBALS.contains(&name)
            && !self.inline.iter().any(|(n, _)| n == name)
            && self.native_type(name).is_none()
            && self.may_be_beside(name).is_none()
    }

    /// What may take `name`, which lowering a member of `Qt` would bring
    /// into the file, beside it: a type of a directory or a module of the
    /// project it imports not under a name, a file beside it, or what the
    /// root of one its types are built on declares.
    pub(crate) fn may_be_beside(&self, name: &str) -> Option<Hider> {
        // Only a capitalised name is a type. A directory or module whose
        // types the project knows takes the name only if it has it; one
        // whose types it does not know may.
        let imported = name.starts_with(|c: char| c.is_ascii_uppercase())
            && self.imports.iter().any(|import| {
                import
                    .imported()
                    .is_some_and(|from| self.locals.imports_type(from, name) != Some(false))
            });
        if imported {
            Some(Hider::Directory)
        } else if self.locals.root(name).is_some() || self.beside.borrow().iter().any(|d| d == name)
        {
            Some(Hider::Beside)
        } else {
            None
        }
    }

    /// Whether `name` is QtQuick.Layouts' type here, not the type of an
    /// import after it that has the name too (see [`Self::ty`]).
    /// Such an import's type, built on one the pass cannot lower yet,
    /// keeps the file.
    pub(crate) fn of_layouts(&self, name: &str, at: usize) -> Result<bool, Kept> {
        if self.modules.qt_type(&[Qt::Layouts], name).is_none() {
            return Ok(false);
        }
        match self.ty(name, at, 0) {
            Ok(Ty::Exact(t)) => Ok(t.module == "QtQuick.Layouts"),
            Ok(_) => Ok(false),
            Err(kept)
                if self.shadows(
                    self.imported_root(name).map(|(at, _)| at),
                    &[Qt::Layouts],
                    name,
                ) =>
            {
                Err(kept)
            }
            // Qt's, of a type Ljos.Layout has not yet.
            Err(_) => Ok(true),
        }
    }

    /// Whether the import at `own`, of the project's files or the program's
    /// own types, is where Qt finds the type `name` it has, rather than in
    /// a module of `group` ([`modules::LOOKED_UP`]).
    fn shadows(&self, own: Option<usize>, group: &[Qt], name: &str) -> bool {
        let qt = self.qt_found(group, name).and_then(|(_, _, place)| place);
        own.is_some_and(|line| Some(Place::own(line)) > qt)
    }

    /// What Ljos.Layout calls `name`, a type of QtQuick.Layouts that
    /// attaches an object, where it calls it otherwise: `StackLayout` is
    /// `Pages`. Keeps a file that names another type of that module so:
    /// only `Layout` and `StackLayout` attach one.
    pub(crate) fn attached_layout(
        &self,
        name: &str,
        at: usize,
    ) -> Result<Option<&'static str>, Kept> {
        if name == "Layout" || !self.of_layouts(name, at)? {
            return Ok(None);
        }
        if name == "StackLayout" {
            return Ok(rules::layout::new_name(name));
        }
        Err(no(
            Cause::AttachedNotInLayout {
                name: name.to_owned(),
            },
            at,
        ))
    }

    pub(crate) fn id(&self, name: &str) -> Option<Ty> {
        self.ids
            .iter()
            .find(|(id, _)| id == name)
            .map(|(_, ty)| *ty)
    }

    /// The type `name` is in this file: Qt's (and then one Ljos.Ui has),
    /// an inline component, or a file of the project.
    pub(crate) fn ty(&self, name: &str, at: usize, depth: usize) -> Result<Ty, Kept> {
        // An inline component is what its name means before any import. Its
        // root is written with this file's names.
        if let Some((_, root)) = self.inline.iter().find(|(n, _)| n == name) {
            self.beside
                .borrow_mut()
                .extend(root.declares.iter().cloned());
            // One based on itself is of no type, and the compiler says so.
            if depth > 16 || root.type_name == name {
                return Ok(Ty::Unknown);
            }
            return Ok(built_on(self.ty(&root.type_name, at, depth + 1)?));
        }
        if self.of_an_unread_import(name) {
            return Ok(Ty::Unknown);
        }
        // Of an import Qt finds before its own that has the name too, the
        // project's files' or the program's own types', the type is that
        // import's.
        let imported = self.imported_root(name);
        let native = self.native_type(name);
        let project = imported
            .as_ref()
            .map(|(at, _)| *at)
            .max(native.map(|(at, _)| at));
        let shadowed_native =
            matches!((&imported, native), (Some((at, _)), Some((n, _))) if *at > n);
        // A type of a module whose import stays as written, found there
        // before every other import that has the name.
        let written = self.as_written_type(name);
        if let Some((place, module, ty)) = written
            && project.map(Place::own) < Some(place)
            && modules::LOOKED_UP.iter().all(|group| {
                self.qt_found(group, name)
                    .is_none_or(|(_, _, qt)| qt < Some(place))
            })
        {
            // The lowered file's own imports are all alike, so one on a
            // later line is found first there.
            let later = Ljos::ALL.into_iter().find(|ljos| {
                self.ljos_line(*ljos).is_some_and(|at| at > place.line)
                    && self
                        .modules
                        .ljos(*ljos)
                        .is_some_and(|module| module.type_named(name).is_some())
            });
            return match later {
                Some(later) => Err(no(
                    Cause::AnotherIsLater {
                        name: name.to_owned(),
                        qt: module.uri,
                        module: later.uri(),
                    },
                    at,
                )),
                None => Ok(Ty::AsWritten(ty)),
            };
        }
        for group in modules::LOOKED_UP {
            let Some((qt, ty, place)) = self.qt_found(group, name) else {
                continue;
            };
            // `QtQuick`'s types are known to a file that does not import it,
            // which finds the file beside it.
            if place.is_none() && !self.imports.is_empty() && self.locals.root(name).is_some() {
                continue;
            }
            let (ljos, has) = self.lowered(qt, name);
            if self.project_first(name, project, place, (ljos.uri(), self.ljos_line(ljos)), at)? {
                continue;
            }
            if !has {
                return Err(no(not_in(name, ty, ljos.uri()), at));
            }
            let later = self
                .another_is_later(ljos, name)
                .map(Ljos::uri)
                .or_else(|| {
                    let (place, module, _) = written?;
                    (self.ljos_line(ljos)? < place.line).then_some(module.uri)
                });
            if let Some(module) = later {
                // The import as written: a style's module and the plain
                // controls are one `Qt`.
                let import = place.and_then(|place| self.imports.get(place.line));
                return Err(no(
                    Cause::AnotherIsLater {
                        name: name.to_owned(),
                        qt: match import {
                            Some(Import::Qt(row)) => row.uri,
                            _ => qt.uri(),
                        },
                        module,
                    },
                    at,
                ));
            }
            // `Qt` is a global of every file, as it is in Qt's QML: naming
            // it imports nothing.
            if name != "Qt" {
                self.modules.names(ljos);
            }
            return Ok(Ty::Exact(ty));
        }
        if let Some((native_at, ty)) = native.filter(|_| !shadowed_native) {
            // A Ljós module whose line comes after the program's import
            // is found first in the lowered file; the line may be that
            // import, the file's own of the Ljós module.
            if let Some((module, line)) = self.ljos_module_with(name, at)
                && !matches!(line, Some(line) if native_at >= line)
            {
                return Err(no(
                    Cause::FoundFirst {
                        name: name.to_owned(),
                        is: Some(Owner::Program),
                        module,
                    },
                    at,
                ));
            }
            return Ok(Ty::Native(ty, true));
        }
        if depth > 16 {
            return Ok(Ty::Unknown);
        }
        // Past the first step the name is another file's, found among its
        // own imports, which this file's do not say. An import of the
        // project after the line the Ljós module takes is found before it.
        if depth == 0
            && let Some((module, line)) = self.ljos_module_with(name, at)
            && !matches!((&imported, line), (Some((at, _)), Some(line)) if *at > line)
        {
            let is =
                (imported.is_some() || self.locals.root(name).is_some()).then_some(Owner::Project);
            return Err(no(
                Cause::FoundFirst {
                    name: name.to_owned(),
                    is,
                    module,
                },
                at,
            ));
        }
        let root = self.local_root_home(name);
        if let Some((root, _)) = &root {
            self.beside
                .borrow_mut()
                .extend(root.declares.iter().cloned());
            if root.kept {
                return Ok(Ty::Kept);
            }
        }
        match root {
            // Its root is written with that file's own names.
            Some((root, home)) if root.type_name != name => {
                Ok(built_on(self.base_in(&home, &root, at, depth + 1)?))
            }
            Some(_) => Ok(Ty::Unknown),
            // The file names the program's types, and this is not one the
            // program describes: what it is in the file is not known.
            None if !self.native_modules.is_empty() => Err(no(
                Cause::NotBesideNorNative {
                    name: name.to_owned(),
                    modules: self.native_modules.clone(),
                },
                at,
            )),
            None => Ok(Ty::Unknown),
        }
    }

    /// The type `root`, the root of the file of the project at `home`, is
    /// built on: what its base is where that file writes it
    /// ([`Self::step_in`]), not here.
    fn base_in(&self, home: &Home, root: &Root, at: usize, depth: usize) -> Result<Ty, Kept> {
        if depth > 16 {
            return Ok(Ty::Unknown);
        }
        let name = &root.type_name;
        match self.step_in(home, root, name) {
            // That file is lowered on its own, with its own imports, or
            // kept. A type a Ljós module this file reads too has not is
            // not one that file lowers, whatever the project says of it.
            Base::Qt(qt, ty) => match self.lowered(qt, name) {
                (ljos, false) if self.modules.ljos(ljos).is_some() => {
                    Err(no(not_in(name, ty, ljos.uri()), at))
                }
                _ => Ok(Ty::Exact(ty)),
            },
            Base::Native(ty) => Ok(Ty::Native(ty, true)),
            Base::AsWritten(ty) => Ok(Ty::AsWritten(ty)),
            Base::File(next, home) => {
                self.beside
                    .borrow_mut()
                    .extend(next.declares.iter().cloned());
                if next.kept {
                    return Ok(Ty::Kept);
                }
                if next.type_name == *name {
                    return Ok(Ty::Unknown);
                }
                Ok(built_on(self.base_in(&home, &next, at, depth + 1)?))
            }
            Base::Stop => Ok(Ty::Unknown),
        }
    }

    /// Whether `name` may be a type of an import the pass read past
    /// ([`Import::Unread`]) that Qt finds before every other that has it:
    /// what it is is not known then. An inline component's name is the
    /// file's own. An import nothing describes is taken to have none of the
    /// names of Qt's modules the pass did read: reading `Item` as not known
    /// there would hide every reason past it.
    fn of_an_unread_import(&self, name: &str) -> bool {
        if !name.starts_with(|c: char| c.is_ascii_uppercase())
            || self.inline.iter().any(|(n, _)| n == name)
        {
            return false;
        }
        self.imports.iter().enumerate().any(|(line, import)| {
            let (place, described) = match import {
                Import::Unread(Some(module)) if module.type_named(name).is_some() => {
                    (Place::of(module, name, line), true)
                }
                Import::Unread(None) => (Place::own(line), false),
                _ => return false,
            };
            let first = |at: Option<Place>| at > Some(place);
            let another = modules::LOOKED_UP.iter().any(|group| {
                self.qt_found(group, name)
                    .is_some_and(|(_, _, at)| !described || first(at))
            }) || first(self.imported_root(name).map(|(at, _)| Place::own(at)))
                || first(self.native_type(name).map(|(at, _)| Place::own(at)))
                || first(self.as_written_type(name).map(|(at, _, _)| at));
            !another
        })
    }

    /// The type `name` of a module whose import stays as written, of the
    /// one Qt finds it in among such the file imports, with where that is
    /// and the module.
    fn as_written_type(
        &self,
        name: &str,
    ) -> Option<(Place, &'static qt_types::Module, &'static Type)> {
        self.imports
            .iter()
            .enumerate()
            .filter_map(|(line, import)| match import {
                Import::AsWritten(module) => module
                    .type_named(name)
                    .map(|ty| (Place::of(module, name, line), *module, ty)),
                _ => None,
            })
            .max_by_key(|(place, _, _)| *place)
    }

    /// The type `qualifier.name` is (`T.Button`), where the pass knows
    /// what `qualifier` names: modules whose imports stay as written, or
    /// of the program's own types. None where it does not.
    pub(crate) fn qualified_type(&self, qualifier: &str, name: &str) -> Option<Ty> {
        let under: Vec<&Under> = self
            .under
            .iter()
            .filter(|(alias, _)| alias == qualifier)
            .map(|(_, under)| under)
            .collect();
        if under.is_empty() || under.iter().any(|u| matches!(u, Under::Other)) {
            return None;
        }
        // Of the imports under the name, the one Qt finds it in.
        under
            .into_iter()
            .enumerate()
            .filter_map(|(line, under)| match under {
                Under::AsWritten(module) => module.type_named(name).map(|ty| {
                    let place = Place::of(module, name, line);
                    (place, Ty::AsWritten(ty))
                }),
                Under::Native(uri) => self
                    .natives?
                    .module_type(uri, name)
                    .map(|ty| (Place::own(line), Ty::Native(ty, true))),
                Under::Other => None,
            })
            .max_by_key(|(place, _)| *place)
            .map(|(_, ty)| ty)
    }

    /// The program's own type `name`, of the last module the file imports
    /// that has it, with where that import is among [`imports`](Self::imports).
    pub(crate) fn native_type(&self, name: &str) -> Option<(usize, Native)> {
        let natives = self.natives?;
        self.imports
            .iter()
            .enumerate()
            .rev()
            .find_map(|(at, import)| match import {
                Import::Native(uri) => natives.module_type(uri, name).map(|ty| (at, ty)),
                _ => None,
            })
    }

    /// The module of the program's own the file takes the type `name`
    /// from, the last import that has it, with that type.
    pub(crate) fn native_module(&self, name: &str) -> Option<(&str, Native)> {
        let (at, ty) = self.native_type(name)?;
        match &self.imports[at] {
            Import::Native(uri) => Some((uri, ty)),
            _ => None,
        }
    }

    /// What Ljós calls the type `name`, where that is Qt's and Ljós calls
    /// it otherwise: an inline component of the name, or a type of an import
    /// Qt finds first, is not Qt's, and keeps its name.
    pub(crate) fn renamed_type(&self, name: &str) -> Option<&'static str> {
        let new = rules::new_name(name)?;
        if self.inline.iter().any(|(n, _)| n == name) {
            return None;
        }
        let own_at = self
            .imported_root(name)
            .map(|(at, _)| at)
            .max(self.native_type(name).map(|(at, _)| at));
        (!self.shadows(own_at, &[Qt::Quick], name)).then_some(new)
    }

    /// What the lowered file would find for `new`, the name of a type of
    /// Ljós's that the pass writes, before that type.
    pub(crate) fn taken(&self, new: &str, at: usize) -> Option<Taker> {
        if self.inline.iter().any(|(n, _)| n == new) {
            return Some(Taker::Component);
        }
        if self.qualifiers.iter().any(|q| q == new) {
            return Some(Taker::Qualifier);
        }
        // The lowered file has no second round for an import that only
        // brings a type (`Place`): the last line that has the name is it.
        let as_written = self.imports.iter().rposition(|import| {
            matches!(import, Import::AsWritten(module) if module.type_named(new).is_some())
        });
        let own_at = self
            .imported_root(new)
            .map(|(at, _)| at)
            .max(self.native_type(new).map(|(at, _)| at))
            .max(as_written)?;
        let line = self.ljos_module_with(new, at).and_then(|(_, line)| line);
        line.is_none_or(|line| own_at > line)
            .then_some(Taker::Import)
    }

    /// QtQuick's type `name`, where the file names it: no inline component,
    /// file of the project or import Qt finds before QtQuick has the name.
    pub(crate) fn quick_type(&self, name: &str) -> Option<&'static Type> {
        if self.inline.iter().any(|(n, _)| n == name) || self.locals.root(name).is_some() {
            return None;
        }
        let own_at = self
            .imported_root(name)
            .map(|(at, _)| at)
            .max(self.native_type(name).map(|(at, _)| at));
        if self.shadows(own_at, &[Qt::Quick], name) {
            return None;
        }
        self.modules.quick().type_named(name)
    }

    /// The toolkit type of Qt's table the native type `ty` is built on.
    pub(crate) fn toolkit_base(&self, ty: Native) -> Option<&'static Type> {
        let (module, name) = self.natives?.toolkit_base(ty)?;
        qt_types::module(&module)?.type_named(&name)
    }

    /// The renames of the type of `on`, or of the toolkit type it is
    /// built on.
    pub(crate) fn renames_on(&self, on: Ty) -> Option<&'static [(&'static str, &'static str)]> {
        match on {
            Ty::Native(ty, _) => renames_of(self.toolkit_base(ty)?),
            other => renames_on(other),
        }
    }

    /// The root of the type `name` a file of the project is: an inline
    /// component, a type an import of the project brings, or a file beside
    /// this one, in the order the loader looks (`imported` is what
    /// [`imported_root`](Self::imported_root) found).
    pub(crate) fn local_root(&self, name: &str, imported: Option<(usize, Root)>) -> Option<Root> {
        self.inline
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, root)| root.clone())
            .or(imported.map(|(_, root)| root))
            .or_else(|| self.locals.root(name))
    }

    /// The last import of the project that has the type `name`, and what
    /// its root is.
    pub(crate) fn imported_root(&self, name: &str) -> Option<(usize, Root)> {
        if let Some(known) = self.imported.borrow().get(name) {
            return known.clone();
        }
        // Each is a file the project reads; a file names a type many times.
        let found = self
            .imports
            .iter()
            .enumerate()
            .rev()
            .find_map(|(at, import)| {
                let from = import.imported()?;
                self.locals.imported(from, name).map(|root| (at, root))
            });
        self.imported
            .borrow_mut()
            .insert(name.to_string(), found.clone());
        found
    }

    /// What the files of the project the type `name` is declare, and those
    /// of the files it is built on: a name of them set on an object of the
    /// type is that member, whatever the type of Qt's under them has
    /// (`property color color` on an `Item`, which is not a `Rectangle`'s).
    /// Empty where `name` is no file of the project's.
    pub(crate) fn declared_by(&self, name: &str) -> Vec<String> {
        let mut names = Vec::new();
        let mut found = self.local_root_home(name);
        for _ in 0..16 {
            let Some((root, home)) = found else {
                break;
            };
            names.extend(root.declares.iter().cloned());
            found = match home {
                // An inline component's root is written with this file's
                // names.
                Home::Here if root.type_name != name => self.local_root_home(&root.type_name),
                Home::Here => None,
                home => match self.step_in(&home, &root, &root.type_name) {
                    Base::File(next, home) => Some((*next, home)),
                    _ => None,
                },
            };
        }
        names
    }

    /// The type of Qt's the type `name` of a file of the project is built
    /// on, followed through files kept in Qt's QML as through lowered
    /// ones: the toolkit type a program's type at the end is built on.
    /// `None` where the pass cannot follow it.
    pub(crate) fn kept_base(&self, name: &str) -> Option<&'static Type> {
        let (mut root, mut home) = self.local_root_home(name)?;
        let mut name = name.to_owned();
        for depth in 1..16 {
            if root.type_name == name {
                return None;
            }
            let base = match home {
                // An inline component's root is written with this file's
                // names.
                Home::Here => match self.ty(&root.type_name, 0, depth).ok()? {
                    Ty::Exact(ty) | Ty::Derived(ty) => return Some(ty),
                    Ty::Native(ty, _) => return self.toolkit_base(ty),
                    Ty::Kept => {
                        let (next, next_home) = self.local_root_home(&root.type_name)?;
                        Base::File(Box::new(next), next_home)
                    }
                    _ => return None,
                },
                ref home => self.step_in(home, &root, &root.type_name),
            };
            match base {
                Base::Qt(_, ty) => return Some(ty),
                Base::Native(ty) => return self.toolkit_base(ty),
                Base::File(next, next_home) => {
                    name = std::mem::replace(&mut root, *next).type_name;
                    home = next_home;
                }
                Base::AsWritten(_) | Base::Stop => return None,
            }
        }
        None
    }

    /// The names the script of a handler has from the signal `handled`
    /// says, which its file does not declare: as Qt, the program's types or
    /// the project's files declare it. None where what declares it is not
    /// known. A signal its type has not, which nothing handles, gives none.
    pub(crate) fn signal_parameters(&self, handled: &Elsewhere) -> Option<Vec<String>> {
        // Looking the type up does not say the file names it.
        let named = self.modules.named_so_far();
        let waits = self.core_waits.borrow().len();
        let found = self.parameters_of(handled);
        self.core_waits.borrow_mut().truncate(waits);
        self.modules.restore(named);
        found
    }

    fn parameters_of(&self, handled: &Elsewhere) -> Option<Vec<String>> {
        let mut name = handled.type_name.clone();
        // As deep as `ty` follows files.
        let mut steps = 0..16;
        while steps.next().is_some() {
            if let Some((qualifier, name)) = name.split_once('.') {
                return self.parameters_on(self.qualified_type(qualifier, name)?, handled);
            }
            let ty = self.ty(&name, 0, 0).ok();
            // A file's type is built on Qt's; the name is Qt's own where the
            // file finds that first.
            let is_file = !matches!(ty, Some(Ty::Exact(_) | Ty::Native(_, true)));
            let Some((mut root, mut home)) = self.local_root_home(&name).filter(|_| is_file) else {
                return self.parameters_on(ty?, handled);
            };
            if handled.attached {
                return None;
            }
            // Through the files it is built on, to one written with this
            // file's names or to a type of no file.
            while steps.next().is_some() {
                match declared_parameters(&root, handled) {
                    Declares::Names(names) => return Some(names),
                    Declares::Unseen => return None,
                    Declares::Not => {}
                }
                if matches!(home, Home::Here) {
                    break;
                }
                match self.step_in(&home, &root, &root.type_name) {
                    Base::Qt(_, ty) => return self.parameters_on(Ty::Exact(ty), handled),
                    Base::AsWritten(ty) => return self.parameters_on(Ty::AsWritten(ty), handled),
                    Base::Native(ty) => return self.parameters_on(Ty::Native(ty, true), handled),
                    Base::File(next, next_home) => {
                        root = *next;
                        home = next_home;
                    }
                    Base::Stop => return None,
                }
            }
            name = root.type_name;
        }
        None
    }

    /// The names of the signal on what `handled` leads to from an object of
    /// type `ty`.
    fn parameters_on(&self, ty: Ty, handled: &Elsewhere) -> Option<Vec<String>> {
        let ty = match ty {
            _ if !handled.attached => ty,
            Ty::Exact(ty) | Ty::Derived(ty) | Ty::AsWritten(ty) => Ty::Exact(ty.attached()?),
            _ => return None,
        };
        let mut on = ty;
        for part in &handled.path {
            on = match on {
                Ty::Native(ty, _) => self.native_member_ty(ty, part),
                // What it holds has Qt's names too, and those are asked.
                Ty::AsWritten(ty) => member_ty(Ty::Exact(ty), part),
                on => member_ty(on, part),
            };
        }
        let signal = handled.signal.as_str();
        let names = match on {
            Ty::Exact(ty) | Ty::Derived(ty) | Ty::AsWritten(ty) => qt_parameters(ty, signal),
            Ty::Native(ty, _) => {
                let natives = self.natives?;
                let of_base = || qt_parameters(self.toolkit_base(ty)?, signal);
                let names = natives.signal_parameters(ty, signal).or_else(of_base);
                if names.is_none() && natives.has_member(ty, signal) {
                    return None;
                }
                names
            }
            Ty::Plain | Ty::Font => None,
            Ty::Unknown | Ty::Kept => return None,
        };
        let mut names = match names {
            Some(names) => names,
            // What a property holds may be of a type built on the one it is
            // declared as, whose signal it is.
            None if matches!(on, Ty::Derived(_) | Ty::Native(_, false))
                && !signal.ends_with("Changed") =>
            {
                return None;
            }
            None => Vec::new(),
        };
        // Qt 6.11: `onTextFormatChanged` of a `Text` is given `textFormat`,
        // the value the property of the name has then. On the object itself
        // the name is read as that property, which the lowered file has.
        if handled.on_itself {
            names.retain(|name| signal.strip_suffix("Changed") != Some(name.as_str()));
        }
        Some(names)
    }

    /// The type of the member `name` of something of the program's type
    /// `ty`: its toolkit base's, as Qt types it, else what the description
    /// says it holds.
    pub(crate) fn native_member_ty(&self, ty: Native, name: &str) -> Ty {
        let Some(natives) = self.natives else {
            return Ty::Unknown;
        };
        if let Some(base) = self.toolkit_base(ty)
            && base.property(name).is_some()
        {
            return member_ty(Ty::Derived(base), name);
        }
        match natives.property(ty, name) {
            Some(Holds::Native(held)) => Ty::Native(held, false),
            Some(Holds::Toolkit { module, name }) => qt_types::module(&module)
                .and_then(|m| m.type_named(&name))
                .map_or(Ty::Unknown, |held| {
                    if held.is_value && held.name == "font" {
                        Ty::Font
                    } else if held.is_value {
                        Ty::Plain
                    } else {
                        Ty::Derived(held)
                    }
                }),
            Some(Holds::Value) => Ty::Plain,
            None => Ty::Unknown,
        }
    }

    /// What [`local_root`](Self::local_root) finds, with where its file
    /// is: the names its root is written with are that file's.
    pub(crate) fn local_root_home(&self, name: &str) -> Option<(Root, Home)> {
        if let Some((_, root)) = self.inline.iter().find(|(n, _)| n == name) {
            return Some((root.clone(), Home::Here));
        }
        if let Some((at, root)) = self.imported_root(name) {
            let home = match self.imports[at].imported()? {
                Imported::Module(uri) => Home::Module(uri.to_owned()),
                Imported::Dir(path) => Home::Dir(path.to_owned()),
            };
            return Some((root, home));
        }
        self.locals.root(name).map(|root| (root, Home::Beside))
    }

    /// The Qt type `name` is of one of the modules of `group`
    /// ([`modules::LOOKED_UP`]), with which module's type it is and where
    /// Qt finds it: none for one of `QtQuick`'s types, which are known
    /// whether it is imported or not, in a file with no import of it.
    fn qt_found(&self, group: &[Qt], name: &str) -> Option<(Qt, &'static Type, Option<Place>)> {
        let imported = self
            .imports
            .iter()
            .enumerate()
            .filter_map(|(line, import)| match import {
                Import::Qt(row) => Some((line, *row)),
                _ => None,
            });
        if group == [Qt::Quick] {
            let ty = self.modules.quick().type_named(name)?;
            let qt = if self.modules.qml().has(ty) {
                Qt::Qml
            } else {
                Qt::Quick
            };
            let place = imported.filter_map(|(line, row)| match row.qt {
                // `QtQuick.Window` has nothing of its own.
                Qt::Window => Some(Place { own: false, line }),
                Qt::Quick | Qt::Qml | Qt::Models => {
                    let module = qt_types::module(row.uri)?;
                    module.has(ty).then(|| Place::of(module, name, line))
                }
                _ => None,
            });
            return Some((qt, ty, place.max()));
        }
        imported
            .filter(|(_, row)| group.contains(&row.qt))
            .filter_map(|(line, row)| {
                let ty = self.modules.qt(row.qt)?.type_named(name)?;
                let module = qt_types::module(row.uri)?;
                Some((row.qt, ty, Some(Place::of(module, name, line))))
            })
            .max_by_key(|(_, _, place)| *place)
    }

    /// The Ljós module on a later line of the lowered file than `ljos`'s
    /// that has another type `name`, which the lowered file would find in
    /// place of `ljos`'s. Two Qt imports may lower to one Ljós module, which
    /// has one line, so the order of Qt's imports is not always the lowered
    /// file's.
    fn another_is_later(&self, ljos: Ljos, name: &str) -> Option<Ljos> {
        let ty = self.modules.ljos(ljos)?.type_named(name)?;
        let line = self.ljos_line(ljos)?;
        Ljos::ALL.into_iter().find(|other| {
            self.ljos_line(*other).is_some_and(|at| at > line)
                && self
                    .modules
                    .ljos(*other)
                    .and_then(|module| module.type_named(name))
                    .is_some_and(|another| !std::ptr::eq(another, ty))
        })
    }

    /// The Ljós module the type `name` of `qt`'s lowers to, and whether
    /// that module has it.
    fn lowered(&self, qt: Qt, name: &str) -> (Ljos, bool) {
        modules::lowered(qt, name, self.controls, |ljos| self.modules.ljos(ljos))
    }

    /// The Ljós module the lowered file imports that has `name`, for a name
    /// no Qt module the file imports has, and the place among the file's
    /// imports of the line it takes. A Qt file finds such a name among the
    /// files beside it, but an import is found before those, so the lowered
    /// file would make Ljós's type instead.
    pub(crate) fn ljos_module_with(
        &self,
        name: &str,
        at: usize,
    ) -> Option<(&'static str, Option<usize>)> {
        let (ljos, waits) = self.modules.ljos_with(name, |ljos| self.imports_ljos(ljos));
        if waits {
            let mut waiting = self.core_waits.borrow_mut();
            if !waiting.iter().any(|(n, a)| n == name && *a == at) {
                waiting.push((name.to_owned(), at));
            }
        }
        let ljos = ljos?;
        Some((ljos.uri(), self.ljos_line(ljos)))
    }

    /// Looks again, once the file is all read, at each name read before it
    /// was known that the lowered file imports `Ljos.Core`, which alone of
    /// Ljós's modules has it: `Clock { }` read before a `Timer { }`, or in
    /// a file whose `Qt.darker(…)` brings Core in as it settles.
    pub(crate) fn core_waits(&self) -> Result<(), Kept> {
        if !self.modules.imports_core(|ljos| self.imports_ljos(ljos)) {
            return Ok(());
        }
        let waiting = self.core_waits.take();
        // A second look says the file names what it finds, which it does
        // already.
        let named = self.modules.named_so_far();
        let found = waiting
            .iter()
            .try_for_each(|(name, at)| self.ty(name, *at, 0).map(|_| ()));
        self.modules.restore(named);
        found
    }

    /// Whether the type `name` is the project's, imported as the
    /// `project`th import, rather than Qt's, found at `qt`; the lowered
    /// file finds `module`'s instead, on the `line`th, where that is after
    /// the project's. Where the two files would find different types, the
    /// file is kept.
    fn project_first(
        &self,
        name: &str,
        project: Option<usize>,
        qt: Option<Place>,
        (module, line): (&'static str, Option<usize>),
        at: usize,
    ) -> Result<bool, Kept> {
        let Some(own) = project else {
            return Ok(false);
        };
        let in_qt = Some(Place::own(own)) > qt;
        // The lowered file's line may be the file's own import of `module`
        // (`import Ljos.Core`), which it keeps. Where that is the import
        // the name is found in, both files find `module`'s type there or
        // Qt's import after it, which is `module`'s once lowered.
        if project == line {
            return Ok(qt.is_some() && in_qt);
        }
        let in_lowered = Some(own) > line;
        // The import is of the program's own types or of the project's
        // files.
        let native = matches!(self.imports.get(own), Some(Import::Native(_)));
        let owner = if native {
            Owner::Program
        } else {
            Owner::Project
        };
        match (in_qt, in_lowered) {
            (true, false) => Err(no(
                Cause::FoundFirst {
                    name: name.to_owned(),
                    is: Some(owner),
                    module,
                },
                at,
            )),
            (false, true) => Err(no(
                Cause::ShadowedInLowered {
                    name: name.to_owned(),
                    by: owner,
                    module,
                },
                at,
            )),
            (in_qt, _) => Ok(in_qt),
        }
    }
}

#[cfg(test)]
mod tests;

/// What a root says of the signal a handler handles.
enum Declares {
    /// It declares it, with these names.
    Names(Vec<String>),
    /// It declares the property that leads to the object whose signal it
    /// is, which may be of any type built on the one written.
    Unseen,
    Not,
}

fn declared_parameters(root: &Root, handled: &Elsewhere) -> Declares {
    let signal = handled.signal.as_str();
    let is = |name: &String, wanted: &str| signal_of(name) == signal_of(wanted);
    if let Some(first) = handled.path.first() {
        return if root.properties.contains(first) {
            Declares::Unseen
        } else {
            Declares::Not
        };
    }
    if let Some((_, names)) = root.signals.iter().find(|(name, _)| is(name, signal)) {
        return Declares::Names(names.clone());
    }
    let changed = signal.strip_suffix("Changed");
    if changed.is_some_and(|property| root.properties.iter().any(|p| is(p, property))) {
        return Declares::Names(Vec::new());
    }
    Declares::Not
}

/// The names of `ty`'s signal `name`'s parameters, but those Qt gives none.
fn qt_parameters(ty: &'static Type, name: &str) -> Option<Vec<String>> {
    let names = ty.signal(name)?.parameters.iter();
    let named = names.filter(|name| !name.is_empty());
    Some(named.map(ToString::to_string).collect())
}

/// What a name a root is built on is, as `file_root` follows it.
pub(crate) enum Base {
    /// A type of Qt's, of the module given.
    Qt(Qt, &'static Type),
    /// One of the program's own types.
    Native(Native),
    /// A type of a module whose import stays as written.
    AsWritten(&'static Type),
    File(Box<Root>, Home),
    /// Nothing the pass can tell.
    Stop,
}

/// The modules of Qt's whose types say how an object is placed and sized,
/// in the order a name is looked up in them.
/// The styles by name come before the controls': a file that imports both
/// imports the style it names after the module that chooses one.
pub(crate) const PLACED: [Qt; 12] = [
    Qt::Quick,
    Qt::Layouts,
    Qt::Material,
    Qt::Universal,
    Qt::Fusion,
    Qt::MacOs,
    Qt::Ios,
    Qt::Windows,
    Qt::FluentWinUI3,
    Qt::Controls,
    Qt::Shapes,
    Qt::Dialogs,
];

impl Scope<'_> {
    /// The type of Qt's `name` names in a file of the project that imports
    /// `imports`: a file a root is in need not import what this one does
    /// (a `Button` at the root of a file of the controls, used in one that
    /// imports only `QtQuick`).
    fn qt_type_in(&self, imports: &[String], name: &str) -> Option<(Qt, &'static Type)> {
        PLACED.iter().find_map(|&qt| {
            if qt == Qt::Quick {
                let ty = self.modules.quick().type_named(name)?;
                let qml = self.modules.qml().has(ty);
                // Qt 6.11: `QtQuick.Window` brings QtQuick's types, as
                // `QtQuick` brings QtQml's; a module of the controls or
                // the layouts brings neither.
                let brought = imports
                    .iter()
                    .filter_map(|uri| modules::row(uri))
                    .any(|row| {
                        matches!(row.qt, Qt::Quick | Qt::Window) || (qml && row.qt == Qt::Qml)
                    });
                if !brought {
                    return None;
                }
                return Some((if qml { Qt::Qml } else { Qt::Quick }, ty));
            }
            let ty = imports
                .iter()
                .filter_map(|uri| modules::row(uri))
                .find(|row| row.qt == qt)
                .and_then(|row| qt_types::module(row.uri))?
                .type_named(name)?;
            Some((qt, ty))
        })
    }

    /// What `name` is where `root`'s file, at `home`, writes it: of the
    /// Qt types that file's imports bring and the files of the modules it
    /// imports, the one that has the name, else the file of its own
    /// directory that does. One that two imports have, or that what the
    /// pass cannot see may have, is not followed.
    pub(crate) fn step_in(&self, home: &Home, root: &Root, name: &str) -> Base {
        let locals = self.locals;
        // `T.Button`: of what that file imports under `T`, the last that
        // has `Button`.
        if let Some((_, name)) = name.split_once('.') {
            return self.step_under(root, name);
        }
        if root.imports_a_dir {
            return Base::Stop;
        }
        let qt = self.qt_type_in(&root.imports, name);
        let mut native = None;
        let mut written = None;
        let mut files = Vec::new();
        for uri in &root.imports {
            if let Some(module) = modules::as_written(uri) {
                if let Some(ty) = module.type_named(name)
                    && written.replace(ty).is_some()
                {
                    return Base::Stop;
                }
                continue;
            }
            if let Some(row) = modules::row(uri) {
                let theirs = || qt_types::module(row.uri)?.type_named(name);
                // `Qt.labs.platform`'s `Menu` beside the controls'.
                let another =
                    |ty: &'static Type| qt.is_none_or(|(_, found)| !std::ptr::eq(found, ty));
                if !PLACED.contains(&row.qt) && theirs().is_some_and(another) {
                    return Base::Stop;
                }
                continue;
            }
            if let Some(natives) = self.natives.filter(|n| n.has_module(uri)) {
                if let Some(ty) = natives.module_type(uri, name)
                    && native.replace(ty).is_some()
                {
                    return Base::Stop;
                }
                continue;
            }
            let from = Imported::Module(uri);
            match locals.module(uri) {
                Some(ProjectModule::Files) => match locals.imported(from, name) {
                    Some(root) => files.push((root, Home::Module(uri.clone()))),
                    // One whose types the project does not know may have it.
                    None if locals.imports_type(from, name) != Some(false) => return Base::Stop,
                    None => {}
                },
                Some(ProjectModule::Native) | None => return Base::Stop,
            }
        }
        // Qt 6.11: what a file imports comes before its own directory; a
        // file there, listed by its module or not, has the name only when
        // no import does.
        match (qt, native, written, files.len()) {
            (Some((qt, ty)), None, None, 0) => return Base::Qt(qt, ty),
            (None, Some(ty), None, 0) => return Base::Native(ty),
            (None, None, Some(ty), 0) => return Base::AsWritten(ty),
            (None, None, None, 1) => {
                let (root, home) = files.remove(0);
                return Base::File(Box::new(root), home);
            }
            (None, None, None, 0) => {}
            _ => return Base::Stop,
        }
        let beside = match home {
            Home::Here | Home::Beside => locals.root(name),
            // A file of a module finds the files of its directory the
            // module does not list too, after those it does.
            Home::Module(uri) => match locals.imported(Imported::Module(uri), name) {
                Some(root) => Some(root),
                None => match locals.unlisted(uri, name) {
                    Some(found) => found,
                    None => return Base::Stop,
                },
            },
            Home::Dir(path) => locals.imported(Imported::Dir(path), name),
        };
        beside.map_or(Base::Stop, |root| Base::File(Box::new(root), home.clone()))
    }
}

impl Scope<'_> {
    /// The type `name` of the modules the file of `root` imports under the
    /// name its type is qualified with ([`Root::under`]): of those, the
    /// last that has it.
    fn step_under(&self, root: &Root, name: &str) -> Base {
        for uri in root.under.iter().rev() {
            if let Some(module) = modules::as_written(uri) {
                if let Some(ty) = module.type_named(name) {
                    return Base::AsWritten(ty);
                }
                continue;
            }
            if let Some(natives) = self.natives.filter(|n| n.has_module(uri)) {
                if let Some(ty) = natives.module_type(uri, name) {
                    return Base::Native(ty);
                }
                continue;
            }
            let from = Imported::Module(uri);
            match self.locals.module(uri) {
                Some(ProjectModule::Files) => match self.locals.imported(from, name) {
                    Some(found) => return Base::File(Box::new(found), Home::Module(uri.clone())),
                    None if self.locals.imports_type(from, name) != Some(false) => {
                        return Base::Stop;
                    }
                    None => {}
                },
                Some(ProjectModule::Native) | None => return Base::Stop,
            }
        }
        Base::Stop
    }
}

/// What a module imported under a name is to the pass ([`Scope::under`]).
#[derive(Debug)]
enum Under {
    AsWritten(&'static qt_types::Module),
    /// A module of the program's own types, by its URI.
    Native(String),
    /// Anything else: a directory, a script, a module the pass does not
    /// know the types of through the name.
    Other,
}

/// What an object of a file built on `base` is: what the file declares is
/// not in the table, so its members are known by the type it is built on,
/// as far as that goes.
fn built_on(base: Ty) -> Ty {
    match base {
        Ty::Exact(ty) => Ty::Derived(ty),
        Ty::Native(ty, _) => Ty::Native(ty, false),
        other => other,
    }
}
