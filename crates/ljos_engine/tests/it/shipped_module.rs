//! A module a file shipped for a thread of its own ([`Engine::shipped_module`]),
//! with the modules it imports, each named as the component source names
//! what its file reaches.

use crate::support;

use std::sync::Arc;

use ljos_compiler::{Project, compile_file};
use ljos_engine::{ComponentSource, MapSource};
use ljos_front::QtTypeOracle;
use ljos_ir::{CompiledFile, Script, ScriptImport};
use support::engine;

/// A source whose files may not reach above where they are: a step up is
/// named as refused.
struct Confined(MapSource);

impl ComponentSource for Confined {
    fn load(&self, key: &str) -> Option<Arc<CompiledFile>> {
        self.0.load(key)
    }

    fn url(&self, key: &str) -> String {
        self.0.url(key)
    }

    fn key(&self, url: &str) -> String {
        self.0.key(url)
    }

    fn refuse_step_up(&self, base: &str, rel: &str) -> Option<String> {
        Some(format!("refused:{rel} from {base}"))
    }
}

fn script(path: &str, key: &str, imports: &[(&str, &str)]) -> Script {
    Script {
        path: path.to_owned(),
        key: key.to_owned(),
        library: false,
        source: String::new(),
        imports: imports
            .iter()
            .map(|(path, key)| ScriptImport {
                path: (*path).to_owned(),
                key: (*key).to_owned(),
            })
            .collect(),
        names: Vec::new(),
    }
}

#[test]
fn an_imported_modules_step_up_is_named_as_the_source_refuses_it() {
    let h = engine();
    let mut project = Project::new(QtTypeOracle);
    project.add("Main", "import QtQuick\nItem {}\n");
    let mut file = compile_file(&project, "Main").expect("Main compiles").file;
    file.scripts.push(script(
        "work/work.lts",
        "work/work",
        &[("../helper.lts", "helper")],
    ));
    file.scripts.push(script("", "helper", &[]));
    let mut files = MapSource::new().with_base_url("file:///app");
    files.insert("Main", file);
    h.engine.set_component_source(Confined(files));
    let root = h
        .engine
        .create_from_url("Main", None, Vec::new())
        .expect("Main creates");

    let shipped = h
        .engine
        .shipped_module(root, "work/work.lts")
        .expect("the module was shipped");
    let names: Vec<&str> = shipped.iter().map(|(name, _)| name.as_str()).collect();
    assert_eq!(names.len(), 2, "{names:?}");
    // The entry and what it imports are both named by the source's rule:
    // the import's step up is not resolved past it.
    assert_eq!(
        names[1],
        format!("refused:../helper.lts from {}", names[0]),
        "{names:?}"
    );
}

#[test]
fn a_module_imported_twice_or_back_to_the_entry_is_shipped_once() {
    let h = engine();
    let mut project = Project::new(QtTypeOracle);
    project.add("Main", "import QtQuick\nItem {}\n");
    let mut file = compile_file(&project, "Main").expect("Main compiles").file;
    // Left and right both import base, and base imports the entry: each
    // is shipped once, the nearest first.
    file.scripts.push(script(
        "work/work.lts",
        "work/work",
        &[("left.lts", "work/left"), ("right.lts", "work/right")],
    ));
    file.scripts
        .push(script("", "work/left", &[("base.lts", "work/base")]));
    file.scripts
        .push(script("", "work/right", &[("./base.lts", "work/base")]));
    file.scripts
        .push(script("", "work/base", &[("work.lts", "work/work")]));
    let mut files = MapSource::new().with_base_url("file:///app");
    files.insert("Main", file);
    h.engine.set_component_source(files);
    let root = h
        .engine
        .create_from_url("Main", None, Vec::new())
        .expect("Main creates");

    let shipped = h
        .engine
        .shipped_module(root, "work/work.lts")
        .expect("the module was shipped");
    let keys: Vec<&str> = shipped.iter().map(|(_, s)| s.key.as_str()).collect();
    assert_eq!(
        keys,
        ["work/work", "work/left", "work/right", "work/base"],
        "{shipped:?}"
    );
    let names: Vec<&str> = shipped.iter().map(|(name, _)| name.as_str()).collect();
    assert_eq!(
        names,
        [
            "file:///app/work/work.lts",
            "file:///app/work/left.lts",
            "file:///app/work/right.lts",
            "file:///app/work/base.lts",
        ]
    );
}
