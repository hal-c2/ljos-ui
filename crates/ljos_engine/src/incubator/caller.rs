//! The script that asks for an object, and the imports the names it gives
//! go by.
//!
//! `"Layout.fillWidth"` among the initial properties of an object means the
//! `Layout` of the file the *running function is written in*, whoever
//! called it and however late: from `Qt.callLater`, a promise, a timer, a
//! signal it was connected to. So the file is read off the script's stack
//! as the call is made, never off the binding or handler that happens to
//! run (Qt 6.11.2 and 6.12.1).

#[cfg(feature = "js")]
use alloc::rc::Rc;
#[cfg(feature = "js")]
use alloc::string::String;
use alloc::vec::Vec;

#[cfg(feature = "js")]
use ljos_ir::{CompiledFile, ImportSource, Script};
use ljos_ir::{Dialect, Import};

use super::Imports;
use crate::atom::Atom;
use crate::engine::Engine;
use crate::introspect::SourcePlace;
#[cfg(feature = "js")]
use crate::introspect::frame_place;
#[cfg(feature = "js")]
use crate::js::WrittenIn;
#[cfg(feature = "js")]
use crate::loader::{LoadedFile, join_url};
use crate::meta::MetaRef;

/// Where a script asks for an object, with what the names it gives go by.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Caller {
    pub(crate) at: SourcePlace,
    /// The first of these that has a name says what it is. None for a
    /// script that sees no file's imports.
    names: Vec<Names>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Names {
    /// What this file imports. It is kept by its address: a reload that
    /// makes the object again goes by what it imports by then.
    File(Atom),
    /// Imports of no loaded file: those of a text made into an object, or
    /// the `.import` lines of a script.
    Written(Vec<Import>, Dialect),
}

#[cfg(test)]
impl Caller {
    /// A call at `at`, in a script that sees no file's imports.
    pub(super) fn at(at: SourcePlace) -> Self {
        let names = Vec::new();
        Self { at, names }
    }
}

#[cfg(feature = "js")]
impl Names {
    fn of_text(ir: &CompiledFile) -> Self {
        Names::Written(ir.imports.to_vec(), ir.dialect)
    }

    /// By the imports of `file`. A text has the address it was given,
    /// which may be another file's, so it is not found by that.
    fn of(file: &LoadedFile) -> Self {
        match file.text.get() {
            0 => Names::File(file.url.clone()),
            _ => Names::of_text(&file.ir),
        }
    }
}

impl Engine {
    /// The type a path in a string begins with to the script `caller`, and
    /// the rest of the path ([`Engine::type_of_path`]).
    pub(super) fn path_from<'p>(
        &self,
        caller: &Caller,
        path: &'p str,
    ) -> Option<(MetaRef, &'p str)> {
        caller.names.iter().find_map(|names| match names {
            Names::File(url) => {
                let file = self.file_at(url)?;
                self.imported_path(Imports::of(&file.ir), path)
            }
            Names::Written(imports, dialect) => {
                let imports = Imports {
                    list: imports,
                    dialect: *dialect,
                };
                self.imported_path(imports, path)
            }
        })
    }
}

#[cfg(feature = "js")]
impl Engine {
    /// The script running now. `None` when none runs.
    pub(crate) fn caller(&self) -> Option<Caller> {
        let js = self.inner.js.borrow().clone()?;
        let stack = self.js_stack()?;
        let (at, written, outer) = {
            let lines = js.lines.borrow();
            let mut frames = stack.lines().filter_map(|frame| {
                let (module, line) = frame_place(frame)?;
                let (file, line) = lines.map(module, line)?;
                let column = 0;
                Some((module, SourcePlace { file, line, column }))
            });
            let (module, at) = frames.next()?;
            let written = lines.written_in(module);
            let outer = match &written {
                Some(WrittenIn::Script(..)) => frames
                    .filter_map(|(module, at)| Some((at.file, lines.written_in(module)?)))
                    .collect(),
                _ => Vec::new(),
            };
            (at, written, outer)
        };
        let names = match written {
            Some(WrittenIn::Script(url, source)) => self.names_of_script(&url, &source, &outer),
            Some(WrittenIn::Qml(ir)) => Vec::from([self.names_of_file(&at.file, &ir)]),
            Some(WrittenIn::Text(ir)) => Vec::from([Names::of_text(&ir)]),
            None => Vec::from([Names::File(Atom::new(&at.file))]),
        };
        Some(Caller { at, names })
    }

    /// What the names in the file `url`, compiled as `ir`, go by.
    fn names_of_file(&self, url: &str, ir: &CompiledFile) -> Names {
        match self.file_at(url) {
            Some(file) => Names::File(file.url.clone()),
            None => Names::of_text(ir),
        }
    }

    /// What the names in the script `url` go by. An `.import Module as M`
    /// of its own gives it `M.Type`, and no file's imports then. Without
    /// one it has those of the file that imports it, whose copy of the
    /// script runs: the nearest of the files on the stack, `outer`. A call
    /// made later has none there, and any of the script's importers may be
    /// the one.
    fn names_of_script(
        &self,
        url: &str,
        source: &str,
        outer: &[(String, WrittenIn)],
    ) -> Vec<Names> {
        let own: Vec<_> = Script::modules_in(source)
            .map(|(alias, module)| Import {
                source: ImportSource::Module(module.into()),
                version: None,
                alias: Some(alias.into()),
                in_project: false,
                stands_in: false,
                stood_in: None,
                implicit: false,
            })
            .collect();
        if !own.is_empty() {
            return Vec::from([Names::Written(own, Dialect::Qml)]);
        }
        // A TypeScript module, which Qt has not, has no line to import a
        // type by, so it goes by the files that import it, though one copy
        // of it serves them all.
        let sees = |script: &Script| script.sees_its_importer() || script.is_typescript();
        let running = outer.iter().find_map(|(at, written)| match written {
            WrittenIn::Qml(ir) if imports_script(at, ir, url, sees) => {
                Some(self.names_of_file(at, ir))
            }
            WrittenIn::Text(ir) if imports_script(at, ir, url, sees) => Some(Names::of_text(ir)),
            _ => None,
        });
        match running {
            Some(names) => Vec::from([names]),
            None => {
                let importers = self.importers_of(url, sees);
                importers.iter().map(|file| Names::of(file)).collect()
            }
        }
    }

    /// The loaded files that import the script `url` by its path, as one
    /// that `sees` what they import, by their addresses, and then the texts
    /// that do, as they were made: which of two is asked first is the same
    /// in every run.
    pub(super) fn importers_of(
        &self,
        url: &str,
        sees: impl Fn(&Script) -> bool,
    ) -> Vec<Rc<LoadedFile>> {
        let loader = self.inner.loader.borrow();
        let mut files: Vec<Rc<LoadedFile>> = loader
            .files
            .values()
            .chain(loader.qml_types.loaded())
            .filter(|file| imports_script(&file.url, &file.ir, url, &sees))
            .cloned()
            .collect();
        files.sort_by(|a, b| a.url.cmp(&b.url));
        // The loader has no text: what was made of one holds it.
        let texts = self.texts_with_scripts().into_iter();
        files.extend(texts.filter(|text| imports_script(&text.url, &text.ir, url, &sees)));
        files
    }
}

/// Whether the file `ir`, at the address `at`, imports the script `url` by
/// its path, as one that `sees` what it imports.
#[cfg(feature = "js")]
fn imports_script(at: &str, ir: &CompiledFile, url: &str, sees: impl Fn(&Script) -> bool) -> bool {
    ir.scripts
        .iter()
        .any(|script| !script.path.is_empty() && sees(script) && join_url(at, &script.path) == url)
}
