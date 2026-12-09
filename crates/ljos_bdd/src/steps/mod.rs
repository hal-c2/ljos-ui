//! The step catalogue, a file for each domain. Every phrasing here is
//! documented in `features/README.md`; add a step in both places or
//! `features:lint` will not know it.

use gherkin::Step;
use serde_json::Value;

use crate::backend::BackendError;
use crate::world::LjosWorld;

type StepResult = Result<(), String>;

/// The doc string, without the language label (`"""qml`) that gherkin keeps as its first line.
fn docstring(step: &Step) -> Result<String, String> {
    let text = step
        .docstring
        .as_deref()
        .ok_or_else(|| "this step needs a doc string".to_owned())?;
    Ok(strip_label(text).to_owned())
}

/// Whether the doc string is labelled `"""ljos`: a file in Ljós's API.
fn is_ljos(step: &Step) -> bool {
    step.docstring
        .as_deref()
        .and_then(|text| text.split_once('\n'))
        .is_some_and(|(first, _)| first.trim() == "ljos")
}

fn strip_label(text: &str) -> &str {
    match text.split_once('\n') {
        Some((first, rest))
            if matches!(
                first.trim(),
                "qml" | "ljos" | "xml" | "js" | "ts" | "json" | "po"
            ) =>
        {
            rest
        }
        _ => text,
    }
}

/// A `Then` that compares a read value; `check` returns the failure text.
fn expect_value(
    w: &mut LjosWorld,
    object: &str,
    property: &str,
    check: impl Fn(&Value) -> Result<(), String>,
) -> StepResult {
    w.each(|b| {
        let actual = b.get(object, property)?;
        check(&actual).map_err(|why| {
            BackendError::Failed(format!("property {property:?} of {object:?}: {why}"))
        })
    })
}

mod a11y;
mod application;
mod authoring;
mod design_audit;
mod device;
mod environment;
mod files;
mod input;
mod inspector;
mod lsp;
mod packages;
mod pixels;
mod platform;
mod probes;
mod qttest;
mod reload;
mod scene;
mod streams;
mod user_qml;

/// The text of every file of steps, in the order they are read: what the
/// catalogue and `features:lint` read the step patterns from.
pub const SOURCES: [&str; 19] = [
    include_str!("files.rs"),
    include_str!("scene.rs"),
    include_str!("input.rs"),
    include_str!("a11y.rs"),
    include_str!("environment.rs"),
    include_str!("platform.rs"),
    include_str!("application.rs"),
    include_str!("reload.rs"),
    include_str!("user_qml.rs"),
    include_str!("pixels.rs"),
    include_str!("probes.rs"),
    include_str!("qttest.rs"),
    include_str!("inspector.rs"),
    include_str!("authoring.rs"),
    include_str!("design_audit.rs"),
    include_str!("lsp.rs"),
    include_str!("packages.rs"),
    include_str!("streams.rs"),
    include_str!("device.rs"),
];

/// Every file of steps, one after the other.
#[must_use]
pub fn source() -> String {
    SOURCES.concat()
}

#[cfg(test)]
mod tests {
    use super::{SOURCES, strip_label};

    /// A file of steps left out of `SOURCES` runs, but `features:lint`
    /// says every step of it has no definition; one read twice in its
    /// place hides that. Each module is read once, by its name.
    #[test]
    fn every_file_of_steps_is_read_for_its_patterns_once() {
        let text = include_str!("mod.rs");
        let mut mods: Vec<&str> = text
            .lines()
            .filter_map(|line| line.strip_prefix("mod ")?.strip_suffix(';'))
            .collect();
        let sources = &text[text.find("pub const SOURCES").expect("SOURCES is here")..];
        let mut read: Vec<&str> = sources
            .split("include_str!(\"")
            .skip(1)
            .take(SOURCES.len())
            .map(|rest| rest.split_once(".rs\")").expect("a file of steps").0)
            .collect();
        mods.sort_unstable();
        read.sort_unstable();
        let mut once = read.clone();
        once.dedup();
        assert_eq!(read, once, "a file of steps is read twice");
        assert_eq!(read, mods, "each module of steps is read, and only those");
    }

    #[test]
    fn language_label_is_removed() {
        assert_eq!(
            strip_label("qml\nimport QtQuick\nItem {}"),
            "import QtQuick\nItem {}"
        );
        assert_eq!(strip_label("import QtQuick"), "import QtQuick");
    }
}
