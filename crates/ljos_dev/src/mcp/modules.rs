//! `app_modules`: the module libraries a program built against the shared
//! runtime has loaded, and the runtime itself
//! (docs/research/15-runtime-modules.md §4.5).
//!
//! The sizes are read from the process when the tool is called, never
//! sampled in between (rule 6).

use std::time::Duration;

use ljos_engine::{Engine, LoadedModule, MappedSize, RuntimeLibrary};
use ljos_mcp_core::ToolReply;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value, json};

pub const MODULES: &str = "\
The module libraries the program has loaded, first loaded first: name, URIs, path from the set's \
root, set id, load time in ms and the memory each maps (Rss, Pss; Linux only). Also the shared \
runtime (null when linked statically) and the URIs not loaded yet that it could load.";

#[derive(Clone, Debug, Default, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ModulesArgs {}

pub(crate) fn modules(engine: &Engine) -> ToolReply {
    let runtime = engine.runtime_library();
    let loaded = engine.loaded_modules();
    let loadable: Vec<String> = engine
        .loadable_modules()
        .into_iter()
        .filter(|uri| !loaded.iter().any(|m| m.uris.contains(uri)))
        .collect();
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
        lines.push(format!("can load: {}", loadable.join(", ")));
    }
    let value = json!({
        "runtime": runtime.as_ref().map(|(r, mapped)| runtime_json(r, *mapped)),
        "modules": loaded.iter().map(|(m, mapped)| module_json(m, *mapped)).collect::<Vec<_>>(),
        "loadable": loadable,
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

    use super::ms;

    #[test]
    fn a_load_time_is_told_to_the_microsecond() {
        assert!((ms(Duration::from_nanos(3_217_654)) - 3.217).abs() < 1e-9);
    }
}
