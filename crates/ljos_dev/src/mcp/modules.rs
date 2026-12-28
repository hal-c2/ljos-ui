//! `app_modules`: the module libraries a program built against the shared
//! runtime has loaded, and the runtime itself
//! (docs/research/15-runtime-modules.md §4.5).
//!
//! The sizes are read from the process when the tool is called, never
//! sampled in between (rule 6).

use std::time::Duration;

use ljos_engine::{Engine, LoadableModule, LoadedModule, MappedSize, RuntimeLibrary};
use ljos_mcp_core::ToolReply;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value, json};

pub const MODULES: &str = "\
The module libraries the program has loaded, first loaded first: name, URIs, path from the set's \
root, set id, load time in ms and mapped memory (Rss, Pss; Linux only). Also the shared runtime \
(null when linked statically) and the libraries it could still load, by URIs, types and \
capabilities.";

#[derive(Clone, Debug, Default, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ModulesArgs {}

pub(crate) fn modules(engine: &Engine) -> ToolReply {
    let runtime = engine.runtime_library();
    let loaded = engine.loaded_modules();
    let loadable = engine.loadable_libraries();
    // smaps is read once for every library, so the text and the JSON tell
    // the same figures and a process with many mappings is read once.
    let paths: Vec<&std::path::Path> = runtime
        .iter()
        .map(|r| r.path.as_path())
        .chain(loaded.iter().map(|m| m.path.as_path()))
        .collect();
    let mut sizes = MappedSize::of_all(&paths).into_iter();
    let runtime = runtime.map(|r| {
        let mapped = sizes.next().flatten();
        (r, mapped)
    });
    let loaded: Vec<_> = loaded.iter().map(|m| (m, sizes.next().flatten())).collect();
    let mut lines = Vec::new();
    match &runtime {
        Some((r, mapped)) => lines.push(format!(
            "runtime {} (set {}){}",
            r.shown_path(),
            r.set_id,
            mapped_text(*mapped)
        )),
        None => lines.push(
            "The program is linked statically: everything it has, it was linked with.".to_owned(),
        ),
    }
    for (m, mapped) in &loaded {
        lines.push(format!(
            "{} ({}) from {} in {:.1} ms{}",
            m.name,
            m.uris.join(", "),
            m.shown_path(),
            ms(m.load_time()),
            mapped_text(*mapped)
        ));
    }
    if !loadable.is_empty() {
        let each: Vec<String> = loadable.iter().map(loadable_text).collect();
        lines.push(format!("can load: {}", each.join(", ")));
    }
    let value = json!({
        "runtime": runtime.as_ref().map(|(r, mapped)| runtime_json(r, *mapped)),
        "modules": loaded.iter().map(|(m, mapped)| module_json(m, *mapped)).collect::<Vec<_>>(),
        "loadable": loadable.iter().map(loadable_json).collect::<Vec<_>>(),
    });
    ToolReply::from(value).with_text(lines.join("\n"))
}

fn runtime_json(r: &RuntimeLibrary, mapped: Option<MappedSize>) -> Value {
    json!({
        "path": r.shown_path(),
        "set_id": r.set_id,
        "mapped": mapped.map(mapped_json),
    })
}

fn module_json(m: &LoadedModule, mapped: Option<MappedSize>) -> Value {
    json!({
        "name": m.name,
        "uris": m.uris,
        "path": m.shown_path(),
        "set_id": m.set_id,
        "load_ms": ms(m.load_time()),
        "open_ms": ms(m.open),
        "check_ms": ms(m.check),
        "register_ms": ms(m.register),
        "mapped": mapped.map(mapped_json),
    })
}

fn loadable_json(m: &LoadableModule) -> Value {
    json!({
        "name": m.name,
        "uris": m.uris,
        "types": m.types,
        "provides": m.provides,
        "path": m.shown_path(),
    })
}

/// A library that could be loaded, by what loads it: the modules it
/// registers, the types it adds to others, and what it provides by name,
/// which is left out when it is the library's own.
fn loadable_text(m: &LoadableModule) -> String {
    let of: Vec<&str> = [&m.uris, &m.types, &m.provides]
        .into_iter()
        .flatten()
        .map(String::as_str)
        .filter(|name| *name != m.name)
        .collect();
    if of.is_empty() {
        m.name.clone()
    } else {
        format!("{} ({})", m.name, of.join(", "))
    }
}

/// Milliseconds to the microsecond: a load is a few milliseconds, and a
/// nanosecond's digits would only be noise.
fn ms(d: Duration) -> f64 {
    d.as_micros() as f64 / 1000.0
}

fn mapped_json(size: MappedSize) -> Value {
    json!({ "rss_kib": size.rss_kib, "pss_kib": size.pss_kib })
}

fn mapped_text(size: Option<MappedSize>) -> String {
    size.map_or_else(String::new, |s| {
        format!(
            ", {} KiB resident, {} KiB proportional",
            s.rss_kib, s.pss_kib
        )
    })
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use ljos_engine::LoadableModule;

    use super::{loadable_text, ms};

    #[test]
    fn a_library_to_load_is_told_with_what_loads_it() {
        let names = |of: &[&str]| of.iter().map(|n| (*n).to_owned()).collect::<Vec<_>>();
        let library = |name: &str, uris: &[&str], types: &[&str], provides: &[&str]| {
            loadable_text(&LoadableModule {
                name: name.to_owned(),
                uris: names(uris),
                types: names(types),
                provides: names(provides),
                path: std::path::PathBuf::new(),
            })
        };
        assert_eq!(
            library(
                "xml",
                &["QtQml.XmlListModel"],
                &["Ljos.Models.XmlListModel"],
                &[]
            ),
            "xml (QtQml.XmlListModel, Ljos.Models.XmlListModel)"
        );
        assert_eq!(library("compiler", &[], &[], &["compiler"]), "compiler");
    }

    #[test]
    fn a_load_time_is_told_to_the_microsecond() {
        assert!((ms(Duration::from_nanos(3_217_654)) - 3.217).abs() < 1e-9);
    }
}
