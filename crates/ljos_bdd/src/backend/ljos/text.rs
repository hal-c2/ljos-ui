//! QML a scenario's script holds as text (`Qt.createQmlObject`): compiled
//! against the scenario's files, as a development build does.

use std::collections::BTreeMap;

use ljos_compiler::Project;
use ljos_engine::ComponentTextCompiler;

use super::{key_of, qmldir_of};

pub(super) fn compiler(files: &BTreeMap<String, String>) -> ComponentTextCompiler {
    let mut project = Project::new(super::oracle());
    // A scenario's files have the URLs of files at the root of the disk
    // (`file:///Main.qml`), so that is where a `file:` URL leads.
    project.add_place(std::path::Path::new("/"), "");
    for (name, source) in files {
        if qmldir_of(name).is_none() {
            // A `.ljos` file is Ljós's API whatever it imports.
            match ljos_ir::files::split(name) {
                Some((key, dialect)) => project.add_as(key, dialect, source.as_str()),
                None => project.add(key_of(name), source.as_str()),
            }
        }
    }
    // After the files, which are what a module's lines name.
    for (name, source) in files {
        if let Some(dir) = qmldir_of(name) {
            project.add_qmldir(dir, source);
        }
    }
    ljos_dev::text_compiler(project)
}
