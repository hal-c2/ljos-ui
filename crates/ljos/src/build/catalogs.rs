//! An application's catalogues in its pack (docs/research/14-tree-shaking.md
//! S8): the `.po`, Qt Linguist `.ts` and `.ljl` files in the `i18n`
//! directory beside its QML, as `ljos run` installs them, written as one
//! `.ljl` file per language at `i18n/<language>.ljl`, which the program
//! installs when it starts. A build that shakes writes the messages its
//! QML reaches, and only the languages it is told to ship.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use ljos_engine::MapSource;
use ljos_i18n::{Catalog, Entry, Messages, Translation};

use super::BuildError;
use super::reach::Reach;

/// The directory beside the QML that holds the catalogues, and the one
/// in the pack its program installs them from.
pub const DIR: &str = "i18n";

/// What a pack carries of an application's catalogues
/// ([`Options::catalogues`](super::Options::catalogues)).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct Catalogues {
    /// By language, how many messages the pack carries of its catalogue,
    /// and how many the catalogue has.
    pub carried: BTreeMap<String, (usize, usize)>,
    /// The languages a build that ships only some locales
    /// ([`Options::with_locales`](super::Options::with_locales)) leaves
    /// out: the program says so when its UI language would use one.
    pub left_out: BTreeSet<String>,
}

impl Catalogues {
    /// The line a build's report says it in: `carries no catalogues`, or
    /// `carries catalogues de (12 of 40 messages), is (40 of 40
    /// messages), leaves out catalogues fr`.
    pub fn line(&self) -> String {
        let mut said = Vec::new();
        if !self.carried.is_empty() {
            let carried: Vec<String> = self
                .carried
                .iter()
                .map(|(language, (kept, all))| format!("{language} ({kept} of {all} messages)"))
                .collect();
            said.push(format!("carries catalogues {}", carried.join(", ")));
        }
        if !self.left_out.is_empty() {
            let left_out: Vec<&str> = self.left_out.iter().map(String::as_str).collect();
            if said.is_empty() {
                said.push("carries no catalogues".to_owned());
            }
            said.push(format!("leaves out catalogues {}", left_out.join(", ")));
        }
        if said.is_empty() {
            "carries no catalogues".to_owned()
        } else {
            said.join(", ")
        }
    }
}

/// What a build does to the catalogues it carries.
pub(super) struct Shaking<'a> {
    /// What the QML reaches, when the build keeps only its messages: a
    /// build that does not shake, or whose program translates a text the
    /// pass cannot name, keeps every one.
    pub reach: Option<&'a Reach>,
    /// The locales the program ships (`de`, `pt_BR`), when the build was
    /// told: the others are left out.
    pub locales: Option<&'a BTreeSet<String>>,
}

/// Puts the catalogues under `dirs` into `source` as `.ljl` files, as
/// `shaking` says, and says what it carried, with every character of the
/// translations carried: what a cut font keeps besides the QML's own.
pub(super) fn carry(
    source: &mut MapSource,
    dirs: &[&Path],
    shaking: &Shaking<'_>,
) -> Result<(Catalogues, BTreeSet<char>), BuildError> {
    let mut report = Catalogues::default();
    let mut characters = BTreeSet::new();
    for (language, catalogs) in read(dirs)? {
        // `read` keys a catalogue that names no language by its file's
        // name; it serves none, so no locale list leaves it out, and the
        // pack keeps it naming none, as `ljos run` installs it.
        let named = catalogs
            .iter()
            .map(Catalog::language)
            .find(|l| !l.is_empty())
            .unwrap_or("");
        if let Some(locales) = shaking.locales
            && !named.is_empty()
            && !ships(&language, locales)
        {
            source.insert_left_out_file(file_of(&language));
            report.left_out.insert(language);
            continue;
        }
        let mut all = Catalog::new(named);
        // The program installs one file of a language in name order, and
        // the one installed last wins a message both have: merged with
        // the first insert winning, the last file goes in first.
        for catalog in catalogs.iter().rev() {
            copy(&mut all, catalog, &|_| true);
        }
        let reached = match shaking.reach {
            Some(reach) if reach.translating.is_empty() => {
                let mut kept = Catalog::new(named);
                copy(&mut kept, &all, &|key| reached(reach, key));
                kept
            }
            _ => all.clone(),
        };
        let bytes = ljos_i18n::ljl::write(&reached).map_err(|error| BuildError::Catalogue {
            path: PathBuf::from(DIR).join(file_name(&language)),
            message: error.to_string(),
        })?;
        characters.extend(forms(&reached).flat_map(str::chars));
        report
            .carried
            .insert(language.clone(), (reached.len(), all.len()));
        source.insert_resource(file_of(&language), bytes);
    }
    Ok((report, characters))
}

/// The key of a language's catalogue in a pack: `i18n/de.ljl`.
fn file_of(language: &str) -> String {
    format!("{DIR}/{}", file_name(language))
}

fn file_name(language: &str) -> String {
    // A language is a name, never a path: one written oddly in a header
    // stays inside the directory.
    let name: String = language
        .chars()
        .map(|c| if c == '/' || c == '\\' { '_' } else { c })
        .collect();
    format!("{name}.ljl")
}

/// Whether a catalogue of `language` ships with a program built for
/// `locales`: it is one of them, or the language of one (`de` for
/// `de_AT`), or one of them is its language (`de_AT` for `de`). Case and
/// `-` against `_` do not count.
fn ships(language: &str, locales: &BTreeSet<String>) -> bool {
    let norm = |name: &str| name.to_ascii_lowercase().replace('-', "_");
    let base = |name: &str| name.split('_').next().unwrap_or(name).to_owned();
    let language = norm(language);
    locales
        .iter()
        .map(|locale| norm(locale))
        .any(|locale| locale == language || base(&locale) == language || base(&language) == locale)
}

/// The catalogues under `dirs` by language, each language's files in name
/// order: the first directory's file of a name wins, as a file of the
/// QML's does. A directory with no `i18n` has none. Prints nothing for
/// Cargo: a build script already runs again when anything under its
/// directories changes.
fn read(dirs: &[&Path]) -> Result<BTreeMap<String, Vec<Catalog>>, BuildError> {
    let mut files: BTreeMap<String, PathBuf> = BTreeMap::new();
    for dir in dirs {
        let at = dir.join(DIR);
        let entries = match std::fs::read_dir(&at) {
            Ok(entries) => entries,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
            Err(source) => return Err(BuildError::Read { path: at, source }),
        };
        for entry in entries {
            let entry = entry.map_err(|source| BuildError::Read {
                path: at.clone(),
                source,
            })?;
            let path = entry.path();
            let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
                continue;
            };
            if name.starts_with('.') || !path.is_file() {
                continue;
            }
            files.entry(name.to_owned()).or_insert(path);
        }
    }
    let mut out: BTreeMap<String, Vec<Catalog>> = BTreeMap::new();
    for (name, path) in files {
        let Some(catalog) = catalogue(&path, &name)? else {
            continue;
        };
        // A catalogue that names no language serves none, as `ljos run`
        // installs it; it is carried under its file's name.
        let language = match catalog.language() {
            "" => name
                .rsplit_once('.')
                .map_or(name.as_str(), |(stem, _)| stem)
                .to_owned(),
            language => language.to_owned(),
        };
        out.entry(language).or_default().push(catalog);
    }
    Ok(out)
}

/// The catalogue in `path` (`name` in the directory), or none for a file
/// of another kind: a `.ts` file is as often a TypeScript module kept
/// beside the catalogues as a Qt Linguist one.
fn catalogue(path: &Path, name: &str) -> Result<Option<Catalog>, BuildError> {
    let unread = |source| BuildError::Read {
        path: path.to_path_buf(),
        source,
    };
    let unreadable = |error: &dyn std::fmt::Display| BuildError::Catalogue {
        path: path.to_path_buf(),
        message: error.to_string(),
    };
    let extension = path.extension().and_then(|e| e.to_str()).unwrap_or("");
    let catalog = match extension {
        "po" => {
            let text = std::fs::read_to_string(path).map_err(unread)?;
            ljos_i18n::po::PoFile::parse(&text)
                .map_err(|e| unreadable(&e))?
                .catalog(name)
        }
        "ts" => {
            let text = std::fs::read_to_string(path).map_err(unread)?;
            if !ljos_i18n::ts::is_catalogue(&text) {
                return Ok(None);
            }
            ljos_i18n::ts::TsFile::read(&text)
                .map_err(|e| unreadable(&e))?
                .catalog()
        }
        "ljl" => {
            let bytes = std::fs::read(path).map_err(unread)?;
            ljos_i18n::Ljl::open(bytes)
                .map_err(|e| unreadable(&e))?
                .catalog()
        }
        _ => return Ok(None),
    };
    Ok(Some(catalog))
}

/// One message of a catalogue, by how the program looks it up.
enum Key<'a> {
    /// `qsTr` and its family: by context and source text.
    Text { context: &'a str, source: &'a str },
    /// `qsTrId`: by id.
    Id(&'a str),
    /// Ljós's messages (`` t`…` ``): by context and source or id.
    Message { context: &'a str, key: &'a str },
}

/// Whether `reach` reaches the message `key`. A text id is looked for
/// under any context, as the pass files it under the context it is
/// written in and the program looks for it under none.
fn reached(reach: &Reach, key: Key<'_>) -> bool {
    match key {
        Key::Text { context, source } => reach
            .strings
            .get(context)
            .is_some_and(|texts| texts.contains(source)),
        Key::Id(id) => reach.strings.values().any(|texts| texts.contains(id)),
        Key::Message { context, key } => reach
            .strings
            .get(context)
            .is_some_and(|texts| texts.contains(key)),
    }
}

/// Copies into `into` the messages of `from` that `keep` keeps; the first
/// of a message `into` is given wins.
fn copy(into: &mut Catalog, from: &Catalog, keep: &dyn Fn(Key<'_>) -> bool) {
    for (key, entry) in from.texts() {
        if keep(Key::Text {
            context: key.context,
            source: key.source,
        }) {
            into.insert(
                key.context,
                key.source,
                key.comment,
                translation(from, entry),
            );
        }
    }
    for (id, entry) in from.ids() {
        if keep(Key::Id(id)) {
            into.insert_id(id, translation(from, entry));
        }
    }
    for (context, key, entry) in from.messages() {
        if keep(Key::Message { context, key }) {
            let text = from.form(entry, 0).unwrap_or_default();
            into.insert_message(context, key, text);
        }
    }
}

/// The translation `entry` of `catalog` holds, every form of it.
fn translation(catalog: &Catalog, entry: Entry) -> Translation {
    let forms = (0..entry.forms()).filter_map(|i| catalog.form(entry, i).map(str::to_owned));
    if entry.numerus {
        Translation::Numerus(forms.collect())
    } else {
        Translation::Text(forms.into_iter().next().unwrap_or_default())
    }
}

/// Every form of every message of `catalog`.
fn forms(catalog: &Catalog) -> impl Iterator<Item = &str> {
    let entries = catalog
        .texts()
        .into_iter()
        .map(|(_, entry)| entry)
        .chain(catalog.ids().into_iter().map(|(_, entry)| entry))
        .chain(catalog.messages().into_iter().map(|(_, _, entry)| entry))
        .collect::<Vec<_>>();
    entries
        .into_iter()
        .flat_map(move |entry| (0..entry.forms()).filter_map(move |i| catalog.form(entry, i)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn catalog(language: &str) -> Catalog {
        let mut catalog = Catalog::new(language);
        catalog.insert("Main", "Open", "", Translation::Text("Opna".into()));
        catalog.insert("Main", "Unused", "", Translation::Text("Ónotað".into()));
        catalog.insert_id("app-quit", Translation::Text("Hætta".into()));
        catalog.insert_id("app-gone", Translation::Text("Farið".into()));
        catalog.insert_message("", "Hello {name}", "Halló {name}");
        catalog.insert_message("", "Bye", "Bless");
        catalog
    }

    fn reach() -> Reach {
        let mut reach = Reach::default();
        reach
            .strings
            .entry("Main".into())
            .or_default()
            .insert("Open".into());
        reach
            .strings
            .entry("Main".into())
            .or_default()
            .insert("app-quit".into());
        reach
            .strings
            .entry(String::new())
            .or_default()
            .insert("Hello {name}".into());
        reach
    }

    #[test]
    fn a_catalogue_keeps_the_messages_the_program_reaches() {
        let reach = reach();
        let mut kept = Catalog::new("is");
        copy(&mut kept, &catalog("is"), &|key| reached(&reach, key));
        assert_eq!(kept.len(), 3);
        assert!(kept.text("Main", "Open", "").is_some());
        assert!(kept.text("Main", "Unused", "").is_none());
        assert!(kept.id("app-quit").is_some());
        assert!(kept.id("app-gone").is_none());
        assert!(kept.message("", "Hello {name}").is_some());
        assert!(kept.message("", "Bye").is_none());
    }

    #[test]
    fn a_locale_ships_its_language_and_a_language_its_locales() {
        let locales = |names: &[&str]| names.iter().map(|&n| n.to_owned()).collect();
        assert!(ships("de", &locales(&["de"])));
        assert!(ships("de_AT", &locales(&["de"])));
        assert!(ships("de", &locales(&["de-AT"])));
        assert!(ships("pt_BR", &locales(&["PT-br"])));
        assert!(!ships("de_CH", &locales(&["de_AT"])));
        assert!(!ships("fr", &locales(&["de", "is"])));
    }

    #[test]
    fn a_numerus_message_keeps_every_form() {
        let mut from = Catalog::new("is");
        let forms = vec!["%n skrá".to_owned(), "%n skrár".to_owned()];
        from.insert(
            "Main",
            "%n file(s)",
            "",
            Translation::Numerus(forms.clone()),
        );
        let mut into = Catalog::new("is");
        copy(&mut into, &from, &|_| true);
        let entry = into.text("Main", "%n file(s)", "").expect("copied");
        assert!(entry.numerus);
        assert_eq!(translation(&into, entry), Translation::Numerus(forms));
    }

    #[test]
    fn a_report_says_what_was_carried_and_left_out() {
        assert_eq!(Catalogues::default().line(), "carries no catalogues");
        let report = Catalogues {
            carried: BTreeMap::from([("is".to_owned(), (3, 6))]),
            left_out: BTreeSet::from(["fr".to_owned()]),
        };
        assert_eq!(
            report.line(),
            "carries catalogues is (3 of 6 messages), leaves out catalogues fr"
        );
        let report = Catalogues {
            carried: BTreeMap::new(),
            left_out: BTreeSet::from(["fr".to_owned()]),
        };
        assert_eq!(
            report.line(),
            "carries no catalogues, leaves out catalogues fr"
        );
    }
}
