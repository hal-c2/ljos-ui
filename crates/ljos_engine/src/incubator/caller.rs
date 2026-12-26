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
    names: Names,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Names {
    /// What the first of these files that has the name imports. They are
    /// kept by their addresses: a reload that makes the object again goes
    /// by what they import by then. None for a script that sees no file's
    /// imports.
    Files(Vec<Atom>),
    /// Imports of no loaded file: those of a text made into an object, or
    /// the `.import` lines of a script.
    Written(Vec<Import>, Dialect),
}

#[cfg(test)]
impl Caller {
    /// A call at `at`, in a script that sees no file's imports.
    pub(super) fn at(at: SourcePlace) -> Self {
        let names = Names::Files(Vec::new());
        Self { at, names }
    }
}

#[cfg(feature = "js")]
impl Names {
    fn of_text(ir: &CompiledFile) -> Self {
        Names::Written(ir.imports.to_vec(), ir.dialect)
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
        match &caller.names {
            Names::Files(urls) => urls.iter().find_map(|url| {
                let file = self.file_at(url)?;
                self.imported_path(Imports::of(&file.ir), path)
            }),
            Names::Written(imports, dialect) => {
                let imports = Imports {
                    list: imports,
                    dialect: *dialect,
                };
                self.imported_path(imports, path)
            }
        }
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
            Some(WrittenIn::Qml(ir)) => self.names_of_file(&at.file, &ir),
            Some(WrittenIn::Text(ir)) => Names::of_text(&ir),
            None => Names::Files(Vec::from([Atom::new(&at.file)])),
        };
        Some(Caller { at, names })
    }

    /// What the names in the file `url`, compiled as `ir`, go by.
    fn names_of_file(&self, url: &str, ir: &CompiledFile) -> Names {
        match self.file_at(url) {
            Some(file) => Names::Files(Vec::from([file.url.clone()])),
            None => Names::of_text(ir),
        }
    }

    /// What the names in the script `url` go by. An `.import Module as M`
    /// of its own gives it `M.Type`, and no file's imports then. Without
    /// one it has those of the file that imports it, whose copy of the
    /// script runs: the nearest of the files on the stack, `outer`. A call
    /// made later has none there, and any of the script's importers may be
    /// the one.
    fn names_of_script(&self, url: &str, source: &str, outer: &[(String, WrittenIn)]) -> Names {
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
            return Names::Written(own, Dialect::Qml);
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
        running.unwrap_or_else(|| {
            let importers = self.importers_of(url, sees);
            Names::Files(importers.iter().map(|file| file.url.clone()).collect())
        })
    }

    /// The loaded files that import the script `url` by its path, as one
    /// that `sees` what they import, by their addresses: which of two is
    /// asked first is the same in every run.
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
