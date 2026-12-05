//! What a project's `.po` catalogues lack. The id of a message is its
//! text, so a message the sources changed (a placeholder renamed, a word)
//! and nobody extracted since shows as written, in every language, and
//! nothing at run time says why. Finding that out reads every source, as
//! `ljos i18n extract` does, so it is the check's to do and not the run's:
//! a run loads its catalogues and reads nothing else.

use std::path::{Path, PathBuf};

use crate::render::CATALOGUES;

/// How many of the messages a catalogue lacks a finding names.
const SHOWN: usize = 3;

/// One warning line for each `.po` file in the project's `i18n` that lacks
/// messages the sources have, and one for a catalogue or a source that does
/// not read. A message the file has without a translation is not lacking:
/// a translator has it.
pub(super) fn project(dir: &Path, label: &str) -> Vec<String> {
    let Ok(entries) = std::fs::read_dir(dir.join(CATALOGUES)) else {
        return Vec::new();
    };
    let mut files: Vec<_> = entries
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| path.is_file() && path.extension().is_some_and(|e| e == "po"))
        .collect();
    if files.is_empty() {
        return Vec::new();
    }
    files.sort();
    let shown = |path: &Path| {
        let key = format!(
            "{CATALOGUES}/{}",
            path.file_name().unwrap_or_default().to_string_lossy()
        );
        super::shown_name(label, &key)
    };
    findings(&files, crate::i18n::message_keys(dir), shown)
}

/// The findings for the catalogues `files`, given the sources' messages or
/// why they did not read.
fn findings(
    files: &[PathBuf],
    sources: anyhow::Result<Vec<(Option<String>, String)>>,
    shown: impl Fn(&Path) -> String,
) -> Vec<String> {
    // Every catalogue is as unknown as the next, and a finding is where an
    // editor jumps to: one line for each, not one for the first.
    let sources = match sources {
        Ok(sources) => sources,
        Err(error) => {
            return files
                .iter()
                .map(|path| {
                    format!(
                        "{}:1:1: warning: the sources' messages do not read ({error:#}), so \
                         what this catalogue lacks is not known [catalogue-lacks]",
                        shown(path)
                    )
                })
                .collect();
        }
    };
    let mut lines = Vec::new();
    for path in files {
        let name = shown(path);
        let unknown = |line: u32, why: &dyn std::fmt::Display| {
            format!(
                "{name}:{line}:1: warning: the catalogue does not read ({why}), so what it \
                 lacks is not known [catalogue-lacks]"
            )
        };
        let po = match std::fs::read_to_string(path) {
            Err(error) => {
                lines.push(unknown(1, &error));
                continue;
            }
            Ok(text) => match ljos_i18n::po::PoFile::parse(&text) {
                Ok(po) => po,
                // At the line that does not read, so a translator's slip is
                // found where it is.
                Err(error) => {
                    lines.push(unknown(error.line.max(1), &error.reason));
                    continue;
                }
            },
        };
        let has: std::collections::HashSet<(Option<&str>, &str)> = po
            .entries
            .iter()
            .filter(|entry| !entry.obsolete)
            .map(|entry| (entry.context.as_deref(), entry.id.as_str()))
            .collect();
        let lacking: Vec<&str> = sources
            .iter()
            .filter(|(context, id)| !has.contains(&(context.as_deref(), id.as_str())))
            .map(|(_, id)| id.as_str())
            .collect();
        if lacking.is_empty() {
            continue;
        }
        let mut named: Vec<String> = lacking
            .iter()
            .take(SHOWN)
            .map(|id| format!("{id:?}"))
            .collect();
        if lacking.len() > SHOWN {
            named.push("…".to_owned());
        }
        lines.push(format!(
            "{name}:1:1: warning: lacks {} of the application's messages ({}); \
             `ljos i18n extract` adds them [catalogue-lacks]",
            lacking.len(),
            named.join(", ")
        ));
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shown(path: &Path) -> String {
        format!("i18n/{}", path.file_name().unwrap().to_string_lossy())
    }

    /// What every catalogue lacks is unknown when the sources do not read,
    /// so each one is named, not only the first.
    #[test]
    fn sources_that_do_not_read_name_every_catalogue() {
        let files = [PathBuf::from("i18n/de.po"), PathBuf::from("i18n/is.po")];
        let lines = findings(
            &files,
            Err(anyhow::anyhow!("reading Main.ljos: permission denied")),
            shown,
        );
        assert_eq!(
            lines,
            [
                "i18n/de.po:1:1: warning: the sources' messages do not read (reading Main.ljos: \
                 permission denied), so what this catalogue lacks is not known [catalogue-lacks]",
                "i18n/is.po:1:1: warning: the sources' messages do not read (reading Main.ljos: \
                 permission denied), so what this catalogue lacks is not known [catalogue-lacks]",
            ]
        );
    }
}
