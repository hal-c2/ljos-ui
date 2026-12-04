//! What a project's `.po` catalogues lack. The id of a message is its
//! text, so a message the sources changed (a placeholder renamed, a word)
//! and nobody extracted since shows as written, in every language, and
//! nothing at run time says why. Finding that out reads every source, as
//! `ljos i18n extract` does, so it is the check's to do and not the run's:
//! a run loads its catalogues and reads nothing else.

use std::path::Path;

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
    let sources = match crate::i18n::message_keys(dir) {
        Ok(sources) => sources,
        Err(error) => {
            return vec![format!(
                "{}:1:1: warning: the sources' messages do not read ({error:#}), so what \
                 the catalogues lack is not known [catalogue-lacks]",
                shown(&files[0])
            )];
        }
    };
    let mut lines = Vec::new();
    for path in &files {
        let name = shown(path);
        let po = match std::fs::read_to_string(path)
            .map_err(anyhow::Error::from)
            .and_then(|text| Ok(ljos_i18n::po::PoFile::parse(&text)?))
        {
            Ok(po) => po,
            Err(error) => {
                lines.push(format!(
                    "{name}:1:1: warning: the catalogue does not read ({error:#}) [catalogue-lacks]"
                ));
                continue;
            }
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
