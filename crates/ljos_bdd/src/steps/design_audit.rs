//! Design audit steps that name a finding by the line of the QML it is
//! about, for what has no accessibility node to name it by (an item left
//! out of the tree, a text the audit reads as a label).

use cucumber::then;
use serde_json::Value;

use crate::backend::BackendError;
use crate::world::LjosWorld;

use super::StepResult;

fn findings(report: &Value) -> impl Iterator<Item = &Value> {
    report["findings"].as_array().into_iter().flatten()
}

/// The line of a `source` like `file:///Main.qml:8:5`.
fn line_of(source: &str) -> Option<u32> {
    source.rsplit(':').nth(1)?.parse().ok()
}

/// Whether `source` is on `line` of `file`: its name, or as much of the
/// end of its path as tells it from another of that name.
fn is_at(source: &str, file: &str, line: u32) -> bool {
    ljos_audit::names_place(&format!("{file}:{line}"), source)
}

/// The places a finding's component is used at, the nearest first.
fn used_at(finding: &Value) -> impl Iterator<Item = &str> {
    finding["usedAt"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
}

fn listed(report: &Value) -> String {
    let lines: Vec<String> = findings(report)
        .map(|f| {
            let used: Vec<&str> = used_at(f).collect();
            format!(
                "{}{}{} [{}] {}",
                f["source"].as_str().unwrap_or(""),
                if used.is_empty() { "" } else { ", used at " },
                used.join(", "),
                f["code"].as_str().unwrap_or(""),
                f["message"].as_str().unwrap_or("")
            )
        })
        .collect();
    if lines.is_empty() {
        "nothing".to_owned()
    } else {
        lines.join("\n  ")
    }
}

#[then(regex = r#"^the design audit reports "([a-z0-9-]+)" at line ([0-9]+)$"#)]
fn design_audit_reports_at(w: &mut LjosWorld, code: String, line: u32) -> StepResult {
    w.each(|b| {
        let report = b.probes()?.design_audit(None)?;
        let hit = findings(&report).any(|f| {
            f["code"] == code.as_str() && f["source"].as_str().and_then(line_of) == Some(line)
        });
        if hit {
            return Ok(());
        }
        Err(BackendError::Failed(format!(
            "no {code:?} at line {line}; the design audit found:\n  {}",
            listed(&report)
        )))
    })
}

/// A finding in a component, told apart from the component's other uses
/// by the line that uses it.
#[then(
    regex = r#"^the design audit reports "([a-z0-9-]+)" at line ([0-9]+) of "([^"]+)", used at line ([0-9]+) of "([^"]+)"$"#
)]
fn design_audit_reports_used_at(
    w: &mut LjosWorld,
    code: String,
    line: u32,
    file: String,
    used_line: u32,
    used_file: String,
) -> StepResult {
    w.each(|b| {
        let report = b.probes()?.design_audit(None)?;
        let hit = findings(&report).any(|f| {
            f["code"] == code.as_str()
                && f["source"].as_str().is_some_and(|s| is_at(s, &file, line))
                && used_at(f).any(|s| is_at(s, &used_file, used_line))
        });
        if hit {
            return Ok(());
        }
        Err(BackendError::Failed(format!(
            "no {code:?} at line {line} of {file}, used at line {used_line} of {used_file}; the \
             design audit found:\n  {}",
            listed(&report)
        )))
    })
}

#[then(
    regex = r#"^the design audit does not report "([a-z0-9-]+)" used at line ([0-9]+) of "([^"]+)"$"#
)]
fn design_audit_does_not_report_used_at(
    w: &mut LjosWorld,
    code: String,
    line: u32,
    file: String,
) -> StepResult {
    w.each(|b| {
        let report = b.probes()?.design_audit(None)?;
        let hit = findings(&report)
            .any(|f| f["code"] == code.as_str() && used_at(f).any(|s| is_at(s, &file, line)));
        if !hit {
            return Ok(());
        }
        Err(BackendError::Failed(format!(
            "{code:?} is reported for what line {line} of {file} uses:\n  {}",
            listed(&report)
        )))
    })
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_source_is_at_a_line_of_a_file() {
        assert!(super::is_at("file:///a/Main.qml:8:5", "Main.qml", 8));
        assert!(!super::is_at("file:///a/Main.qml:8:5", "Main.qml", 5));
        assert!(!super::is_at("file:///a/NotMain.qml:8:5", "Main.qml", 8));
        assert!(super::is_at("file:///a/Main.qml:8:5", "a/Main.qml", 8));
        assert!(!super::is_at("file:///a/Main.qml:8:5", "b/Main.qml", 8));
    }

    #[test]
    fn a_source_has_its_line() {
        assert_eq!(super::line_of("file:///Main.qml:8:5"), Some(8));
        assert_eq!(super::line_of("nowhere"), None);
    }
}
