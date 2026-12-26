//! QML a scenario's script holds as text (`Qt.createQmlObject`): compiled
//! against the scenario's files, as a development build does.

use std::collections::BTreeMap;

use ljos_engine::ComponentTextCompiler;

pub(super) fn compiler(files: &BTreeMap<String, String>) -> ComponentTextCompiler {
    ljos_dev::text_compiler(super::project_of(files, None, false))
}
