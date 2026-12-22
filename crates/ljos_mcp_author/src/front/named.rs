//! Which files a type reaches that nothing read describes: one the program
//! registers itself, of which only the name is known. Whatever the compiler
//! says of such a file may be of what the type has, which it cannot know.
//!
//! A file is reached where it names such a type, and where it names a
//! component that hands one on: is built on it, or has a property, a
//! function or an alias of it. A component that only holds one inside hands
//! nothing on, so one gauge deep in a program does not hold back what is
//! said of the rest of it.

use std::collections::{HashMap, HashSet};

use ljos_compiler::Project;
use ljos_front::{
    QtTypeOracle, TypeOracle,
    project::{FunctionShape, Shape, Source, Written, directory, join},
    types::{Kind, Types},
};
use ljos_ir::Dialect;

/// What a file names: a file of the project by its key, or, as `None`, a
/// type nothing describes.
type Named = Option<String>;

/// Every file and script of `project`, by key, that one of `types` (a module
/// and a name each) reaches which `project` has no file for.
pub(super) fn reached(
    types: &[(String, String)],
    project: &Project<QtTypeOracle>,
) -> HashSet<String> {
    let mut undescribed: HashMap<&str, HashSet<&str>> = HashMap::new();
    for (uri, name) in types {
        if project.front().module_type(uri, name).is_none() {
            undescribed.entry(uri).or_default().insert(name);
        }
    }
    if undescribed.is_empty() {
        return HashSet::new();
    }
    let mut on_disk: HashMap<String, String> = HashMap::new();
    for key in project.files() {
        let extension = match project.dialect(key) {
            Dialect::Ljos => "ljos",
            _ => "qml",
        };
        on_disk.insert(format!("{key}.{extension}"), key.to_owned());
    }
    for (key, _) in project.scripts() {
        on_disk.insert(key.to_owned(), key.to_owned());
    }
    let reader = Reader {
        project,
        undescribed,
        on_disk,
    };
    // Each file with what it names, and what of that it hands on.
    let components = project.files().map(|key| {
        let (names, hands_on) = reader.component(key);
        (key, names, hands_on)
    });
    let scripts = project.scripts().map(|(key, text)| {
        let names = reader.script(key, text);
        // What a script exports may be of any type it names.
        (key, names.clone(), names)
    });
    let files: Vec<(&str, HashSet<Named>, HashSet<Named>)> = components.chain(scripts).collect();

    let mut handing: HashSet<Named> = HashSet::from([None]);
    loop {
        let before = handing.len();
        for (key, _, hands_on) in &files {
            if !hands_on.is_disjoint(&handing) {
                handing.insert(Some((*key).to_owned()));
            }
        }
        if handing.len() == before {
            break;
        }
    }
    files
        .iter()
        .filter(|(_, names, _)| !names.is_disjoint(&handing))
        .map(|(key, ..)| (*key).to_owned())
        .collect()
}

struct Reader<'p> {
    project: &'p Project<QtTypeOracle>,
    /// The types nothing describes, by module.
    undescribed: HashMap<&'p str, HashSet<&'p str>>,
    /// The key of each file and script, by its path from its root.
    on_disk: HashMap<String, String>,
}

impl Reader<'_> {
    /// What the component file `key` names, and what of that a file that
    /// uses it may be given.
    fn component(&self, key: &str) -> (HashSet<Named>, HashSet<Named>) {
        let front = self.project.front();
        let (Some(summary), Some(text)) = (front.summary(key), self.project.source(key)) else {
            return Default::default();
        };
        // The types of a module see each other without importing it.
        let mut modules: HashSet<&str> = front.modules_of(key).iter().map(String::as_str).collect();
        modules.extend(
            summary
                .imports
                .iter()
                .filter_map(|import| match &import.source {
                    Source::Module(uri) => Some(uri.as_str()),
                    Source::Path(_) => None,
                }),
        );
        let types = Types::new(front, self.project.oracle(), key);
        let find = |parts: &[&str], out: &mut HashSet<Named>| {
            if let Some(last) = parts.last()
                && self.is_undescribed(&modules, last)
            {
                out.insert(None);
            }
            if let Some(found) = types.find(parts)
                && let Kind::Component(component) = found.kind
            {
                out.insert(Some(component.file));
            }
        };

        // A script's types come with it, whatever they are called here.
        let scripts = self.imported(key, text);
        let mut names = scripts.clone();
        if modules.iter().any(|uri| self.is_unknown(uri)) {
            names.insert(None);
        }
        for word in words(text) {
            let parts: Vec<&str> = word.split('.').collect();
            // `Gauge.level`, and `Lib.Gauge.level` of a module with a name.
            for length in 1..=parts.len().min(2) {
                find(&parts[..length], &mut names);
            }
        }

        let mut hands_on = scripts;
        for shape in &summary.shapes {
            let unread = given(shape, &mut |parts| find(parts, &mut hands_on));
            if unread {
                hands_on.extend(names.iter().cloned());
            }
        }
        // An inline component is of the file itself.
        hands_on.remove(&Some(key.to_owned()));
        (names, hands_on)
    }

    /// What the script `key` names.
    fn script(&self, key: &str, text: &str) -> HashSet<Named> {
        let mut names = self.imported(key, text);
        let modules: HashSet<&str> = quoted(text).collect();
        if modules.iter().any(|uri| self.is_unknown(uri))
            || words(text).any(|word| {
                word.split('.')
                    .any(|name| self.is_undescribed(&modules, name))
            })
        {
            names.insert(None);
        }
        names
    }

    /// The files of the project `text`, the file `key`, imports by path.
    fn imported(&self, key: &str, text: &str) -> HashSet<Named> {
        quoted(text)
            .filter_map(|path| self.on_disk.get(&join(directory(key), path)))
            .map(|file| Some(file.clone()))
            .collect()
    }

    fn is_undescribed(&self, modules: &HashSet<&str>, name: &str) -> bool {
        modules.iter().any(|uri| {
            self.undescribed
                .get(uri)
                .is_some_and(|names| names.contains(name))
        })
    }

    /// Whether `uri` is a module of the program's that the compiler has not
    /// so much as heard of: importing it is what it would complain of.
    fn is_unknown(&self, uri: &str) -> bool {
        self.undescribed.contains_key(uri)
            && !self.project.front().has_module(uri)
            && !self.project.oracle().has_module(uri)
    }
}

/// Tells `found` each type an object of `shape` gives to whoever uses it:
/// the one it is built on, and those of its properties and functions.
/// Whether it has one that is written as no name.
fn given(shape: &Shape, found: &mut impl FnMut(&[&str])) -> bool {
    let mut unread = false;
    let mut named = |name: &str| {
        let parts: Vec<&str> = name.trim_end_matches("[]").split('.').collect();
        found(&parts);
    };
    named(&shape.root.join("."));
    for property in shape.properties.values() {
        match &property.alias {
            Some((of, _)) => named(&of.join(".")),
            None => named(&property.type_name),
        }
        if let Some((through, _)) = &property.alias_through {
            named(through);
        }
    }
    for written in shape.functions.values().flat_map(signature) {
        match written {
            Written::Name(name) => named(name),
            Written::Other => unread = true,
            Written::Missing => {}
        }
    }
    unread
}

fn signature(function: &FunctionShape) -> impl Iterator<Item = &Written> {
    function
        .params
        .iter()
        .map(|param| &param.written)
        .chain(&function.rest)
        .chain(std::iter::once(&function.returns))
}

/// Each name of `text` that may be a type's, with the members written after
/// it (`Gauge.level`).
fn words(text: &str) -> impl Iterator<Item = &str> {
    text.split(|c: char| !(c.is_alphanumeric() || matches!(c, '_' | '$' | '.')))
        .map(|word| word.trim_matches('.'))
        .filter(|word| word.starts_with(char::is_uppercase))
}

/// What `text` has between quotes of either kind: more than its strings, as
/// a quote may be in a comment, but every string of one line among them.
fn quoted(text: &str) -> impl Iterator<Item = &str> {
    text.lines().flat_map(|line| line.split(['"', '\'']))
}
