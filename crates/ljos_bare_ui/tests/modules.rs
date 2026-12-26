//! A file finds each of the device's types by every import that gives it
//! the name. The compiler writes the module that has the type on the
//! desktop (`Layout` is `QtQuick.Layouts`', imported with `Ljos.Layout`),
//! and the engine looks nowhere but there and in what that module brings.

use ljos_engine::Engine;
use ljos_front::{QtTypeOracle, TypeOracle};

/// Whether `module`, or a module that comes with it, has `name`.
fn has(engine: &Engine, module: &str, name: &str) -> bool {
    let mut modules = vec![module.to_owned()];
    let mut next = 0;
    while let Some(module) = modules.get(next).cloned() {
        if engine.lookup_type(&module, name).is_some() {
            return true;
        }
        for brought in engine.imports_of(&module) {
            if !modules.contains(&brought) {
                modules.push(brought);
            }
        }
        next += 1;
    }
    false
}

#[test]
fn a_type_is_where_a_file_that_imports_it_looks() {
    let engine = Engine::new();
    ljos_bare_ui::register(&engine);
    let types = engine.registered_types();
    let mut modules: Vec<&str> = types.iter().map(|t| t.module.as_str()).collect();
    modules.sort_unstable();
    modules.dedup();
    let mut asked = 0;
    let mut missing = Vec::new();
    for import in modules {
        for ty in &types {
            // `Ljos.Ui`'s `Drag` is a handler. `QtQuick`'s is another type,
            // which a device does not have.
            if import == "QtQuick" && ty.name == "Drag" {
                continue;
            }
            let Some(found) = QtTypeOracle.module_type(import, &ty.name) else {
                continue;
            };
            asked += 1;
            let module = QtTypeOracle
                .module(found)
                .unwrap_or_else(|| import.to_owned());
            let name = QtTypeOracle.name(found);
            if !has(&engine, &module, name) {
                missing.push(format!("import {import}: {} is {module}.{name}", ty.name));
            }
        }
    }
    missing.sort();
    missing.dedup();
    assert!(asked > 100, "only {asked} names were looked up");
    assert!(missing.is_empty(), "{missing:#?}");
}
