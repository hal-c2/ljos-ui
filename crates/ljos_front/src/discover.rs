//! Where a project says what its modules are.
//!
//! `import Thermostat` names a module, and which files are its types is not
//! in any QML file: it is in the `qmldir` next to them, or in the
//! `CMakeLists.txt` that has the build write one. Both are read here for
//! that and nothing else.

use std::collections::{BTreeSet, HashMap};

use crate::{
    listed::{Script, Version},
    project::is_script,
};

/// A module, and the files that are its types.
#[derive(Debug, PartialEq, Eq)]
pub struct Module {
    pub uri: String,
    pub types: Vec<Type>,
    /// The names of `types` that only `internal` lines of its `qmldir`
    /// give: the module's own files have them, and what imports it does
    /// not.
    pub internal: BTreeSet<String>,
    /// The scripts its `qmldir` lists ([`qmldir_scripts`]), or the build
    /// has it list: a line for each version of one.
    pub scripts: Vec<Script>,
    /// The files the build keeps in the program with the module
    /// (`RESOURCES`), from the directory of what describes it.
    pub resources: Vec<String>,
    /// Where in the program it keeps them: under `qrc:/qt/qml`, unless the
    /// build says otherwise (`RESOURCE_PREFIX`).
    pub prefix: String,
    /// The C++ the build compiles into the module (`SOURCES`), which does
    /// not run here: what it provides has to come from elsewhere.
    pub native: Vec<String>,
    /// Its `qmldir` names what gives it types beside `types`: a `plugin`
    /// that registers them, a `typeinfo` file that lists those, or a module
    /// it brings along (`import`).
    pub open: bool,
}

impl Module {
    /// `qrc:/qt/qml/Thermostat/images/icon.png`: what the program names one
    /// of its `resources` by.
    pub fn address(&self, resource: &str) -> String {
        address(&[&self.prefix, &self.uri.replace('.', "/"), resource])
    }

    /// Leaves out of what a build says of the module the names a `qmldir`
    /// beside it, one of `described`, gives a file: a program reads the
    /// `qmldir`, not the build.
    pub fn yield_to<'m>(&mut self, described: impl IntoIterator<Item = &'m Self>) {
        for by in described {
            if by.uri != self.uri {
                continue;
            }
            (self.types).retain(|ty| !by.types.iter().any(|named| named.name == ty.name));
            (self.scripts)
                .retain(|script| !by.scripts.iter().any(|named| named.name == script.name));
        }
    }
}

/// A file the build keeps in the program by itself (`qt_add_resources`).
#[derive(Debug, PartialEq, Eq)]
pub struct Resource {
    /// What the program names it by: `qrc:/data/medals.csv`.
    pub address: String,
    /// Where it is, from the directory of what describes it.
    pub path: String,
}

/// `qrc:/` and the `parts` of a path, each with or without slashes around it.
fn address(parts: &[&str]) -> String {
    let parts = parts
        .iter()
        .map(|part| part.strip_prefix("./").unwrap_or(part).trim_matches('/'));
    format!(
        "qrc:/{}",
        parts
            .filter(|part| !part.is_empty())
            .collect::<Vec<_>>()
            .join("/")
    )
}

/// Where a build keeps a module when it does not say.
const PREFIX: &str = "/qt/qml";

#[derive(Debug, PartialEq, Eq)]
pub struct Type {
    pub name: String,
    /// The file, from the directory of what describes the module.
    pub path: String,
}

/// A type a `qmldir` lists, and what the line says of it.
#[derive(Debug, PartialEq, Eq)]
pub struct Listed {
    pub ty: Type,
    /// `internal`: only the files the `qmldir` is of have the name.
    pub internal: bool,
    /// `singleton`: the file is one object.
    pub singleton: bool,
}

/// What a `qmldir` describes: None when it names no module, and its
/// directory is only ever imported by its path.
///
/// ```text
/// module Thermostat
/// singleton Constants 1.0 Constants.qml
/// RoomView 1.0 RoomView.qml
/// # block Player 1.0 Player.qml Media "Plays one source"
/// ```
///
/// A `# block` comment declares a functional block (ADR 0003; its grammar
/// and the rest of its words are `ljos_blocks`'). It is a comment so that
/// Qt, which fails an import on a line it does not know, reads past it;
/// here it also declares its type, once even when a plain line says so
/// too, which is what a qmldir shared with Qt writes (Qt sees only that).
pub fn qmldir(text: &str) -> Option<Module> {
    let lines = read(text);
    let internal = lines.types.iter().filter(|line| line.internal);
    let internal: BTreeSet<String> = internal
        .map(|line| &line.ty.name)
        .filter(|name| {
            let mut open = lines.types.iter().filter(|line| !line.internal);
            !open.any(|line| line.ty.name == **name)
        })
        .cloned()
        .collect();
    // An `internal` line of a name another line gives everybody is of no
    // type: the other's file is the one.
    let types = lines.types.into_iter();
    let types = types.filter(|line| !line.internal || internal.contains(&line.ty.name));
    // A `qmldir` says nothing of what is kept with the module.
    Some(Module {
        uri: lines.uri?,
        types: types.map(|line| line.ty).collect(),
        internal,
        scripts: qmldir_scripts(text),
        resources: Vec::new(),
        prefix: PREFIX.to_string(),
        native: Vec::new(),
        open: lines.open,
    })
}

/// The types a `qmldir` lists, whether or not it names a module: a
/// directory imported by its path has them by these names, beside the names
/// of its files.
pub fn qmldir_types(text: &str) -> Vec<Listed> {
    read(text).types
}

/// What the lines of a `qmldir` say, but for its scripts.
struct Lines {
    uri: Option<String>,
    types: Vec<Listed>,
    /// [`Module::open`].
    open: bool,
}

fn read(text: &str) -> Lines {
    let mut uri = None;
    let mut types: Vec<Listed> = Vec::new();
    let mut blocks: Vec<usize> = Vec::new();
    let mut open = false;
    for line in text.lines() {
        if let Some(block) = block_type(line) {
            if !types.iter().any(|listed| listed.ty == block) {
                blocks.push(types.len());
                types.push(Listed {
                    ty: block,
                    internal: false,
                    singleton: false,
                });
            }
            continue;
        }
        let line = line.split('#').next().unwrap_or(line);
        let mut words: Vec<&str> = line.split_whitespace().collect();
        if let ["module", name] = words.as_slice() {
            uri = Some((*name).to_string());
            continue;
        }
        let says = match words.first() {
            Some(&word @ ("singleton" | "internal")) => {
                words.remove(0);
                word
            }
            _ => "",
        };
        // `optional plugin gauges`, `default import Gauges.Basic auto`.
        let what = match words.as_slice() {
            ["optional" | "default", what, ..] | [what, ..] => *what,
            [] => continue,
        };
        open |= matches!(what, "plugin" | "typeinfo" | "import");
        // `Name File.qml`, or with a version between them.
        let (Some(name), Some(path)) = (words.first(), words.last()) else {
            continue;
        };
        let ty = Type {
            name: (*name).to_string(),
            path: (*path).to_string(),
        };
        if matches!(words.len(), 2 | 3) && is_type_name(name) && is_component_file(path) {
            let line = Listed {
                ty,
                internal: says == "internal",
                singleton: says == "singleton",
            };
            // The line of a block's type is the one Qt reads.
            match blocks.iter().find(|&&i| types[i].ty == line.ty) {
                Some(&block) => types[block] = line,
                None => types.push(line),
            }
        }
    }
    Lines { uri, types, open }
}

/// The scripts a `qmldir` lists, each by the name it gives it, whether or
/// not the `qmldir` names a module: a directory imported by its path has
/// them too.
///
/// ```text
/// Prices 1.0 prices.js
/// ```
///
/// A name may have several lines, one for each version of the module: all
/// are given, in the order they are written, and what an import asks for
/// says which one it reads ([`crate::listed`]).
pub fn qmldir_scripts(text: &str) -> Vec<Script> {
    let script = |line: &str| {
        let line = line.split('#').next().unwrap_or(line);
        let words: Vec<&str> = line.split_whitespace().collect();
        let (name, version, path) = match words.as_slice() {
            [name, path] => (*name, None, *path),
            [name, version, path] => (*name, Version::parse(version), *path),
            _ => return None,
        };
        let listed = !matches!(name, "module" | "singleton" | "internal") && is_script(path);
        listed.then(|| Script {
            name: name.to_string(),
            version,
            path: path.to_string(),
        })
    };
    text.lines().filter_map(script).collect()
}

/// Whether `path` names a component file: `.qml`, or `.ljos`, Ljós's own
/// (docs/DIALECT.md §4.23).
fn is_component_file(path: &str) -> bool {
    path.ends_with(".qml") || path.ends_with(".ljos")
}

/// The type a `# block Name 1.0 File.qml ...` comment declares.
fn block_type(line: &str) -> Option<Type> {
    let rest = line.trim_start().strip_prefix('#')?.trim_start();
    let rest = rest.strip_prefix("block")?;
    if !rest.starts_with(char::is_whitespace) {
        return None;
    }
    let mut words = rest.split_whitespace();
    let (name, _version, path) = (words.next()?, words.next()?, words.next()?);
    (is_type_name(name) && is_component_file(path)).then(|| Type {
        name: name.to_string(),
        path: path.to_string(),
    })
}

/// The modules a `CMakeLists.txt` makes:
///
/// ```text
/// qt_add_qml_module(app URI Thermostat QML_FILES Main.qml views/RoomView.qml)
/// ```
///
/// A file is the type its name says, as it is to the build, and a script
/// one the module lists by that name, or by the one the build gives it
/// (`QT_QML_SOURCE_TYPENAME`). Only what is written there is read: a list in
/// a variable `set` in the same file is followed, anything computed is not.
pub fn cmake(text: &str) -> Vec<Module> {
    build(text).0
}

/// The files a `CMakeLists.txt` keeps in the program by themselves:
///
/// ```text
/// qt_add_resources(app "data" PREFIX "/data" BASE "data" FILES "data/medals.csv")
/// ```
///
/// Each is named by its path from `BASE` under `PREFIX`.
pub fn kept(text: &str) -> Vec<Resource> {
    build(text).1
}

fn build(text: &str) -> (Vec<Module>, Vec<Resource>) {
    let mut variables: HashMap<String, Vec<String>> = HashMap::new();
    for here in ["CMAKE_CURRENT_SOURCE_DIR", "CMAKE_CURRENT_LIST_DIR"] {
        variables.insert(here.to_string(), vec![".".to_string()]);
    }
    let mut modules = Vec::new();
    let mut kept = Vec::new();
    let mut files = HashMap::new();
    for (name, arguments) in commands(text) {
        let arguments = expand(&arguments, &variables);
        match name.to_ascii_lowercase().as_str() {
            "set" => {
                if let Some((name, values)) = arguments.split_first() {
                    variables.insert(name.clone(), values.to_vec());
                }
            }
            "list" => {
                if let [operation, name, values @ ..] = arguments.as_slice()
                    && operation == "APPEND"
                {
                    variables
                        .entry(name.clone())
                        .or_default()
                        .extend(values.iter().cloned());
                }
            }
            "set_source_files_properties" => {
                if let Some((paths, properties)) = split_at(&arguments, "PROPERTIES") {
                    for [property, value] in properties.as_chunks::<2>().0 {
                        say(&mut files, paths, property, std::slice::from_ref(value));
                    }
                }
            }
            "set_property" => {
                if let Some((of, [property, values @ ..])) = split_at(&arguments, "PROPERTY")
                    && let [what, paths @ ..] = of
                    && what == "SOURCE"
                {
                    say(&mut files, paths, property, values);
                }
            }
            "qt_add_qml_module" | "qt6_add_qml_module" => {
                modules.extend(module(&arguments, &files));
            }
            "qt_add_resources" | "qt6_add_resources" => kept.extend(resources(&arguments)),
            _ => {}
        }
    }
    (modules, kept)
}

fn resources(arguments: &[String]) -> Vec<Resource> {
    let mut prefix = "";
    let mut base = "";
    let mut files = Vec::new();
    let mut keyword = "";
    for argument in arguments.iter().skip(2) {
        if is_keyword(argument) {
            keyword = argument;
            continue;
        }
        match keyword {
            "PREFIX" => prefix = argument,
            "BASE" => {
                base = argument
                    .strip_prefix("./")
                    .unwrap_or(argument)
                    .trim_end_matches('/')
            }
            "FILES" => files.push(argument),
            _ => {}
        }
    }
    let named = |file: &String| {
        let path = file.strip_prefix("./").unwrap_or(file);
        let from = path
            .strip_prefix(base)
            .and_then(|rest| rest.strip_prefix('/'))
            .unwrap_or(path);
        Resource {
            address: address(&[prefix, from]),
            path: file.clone(),
        }
    };
    files.into_iter().map(named).collect()
}

/// What a build says of a file, beside that a module has it.
#[derive(Default)]
struct Said {
    /// `QT_QML_SOURCE_TYPENAME`: the name it is known by.
    name: Option<String>,
    /// `QT_QML_SOURCE_VERSIONS`: the versions of the module that have it.
    versions: Vec<Version>,
    /// `QT_QML_SKIP_QMLDIR_ENTRY`: it is in the module by no name.
    skipped: bool,
}

/// Takes down that `property` of the files at `paths` is `values`:
///
/// ```text
/// set_source_files_properties(prices.js PROPERTIES QT_QML_SOURCE_TYPENAME Prices)
/// set_property(SOURCE prices.js PROPERTY QT_QML_SOURCE_VERSIONS 1.1 2.0)
/// ```
fn say(files: &mut HashMap<String, Said>, paths: &[String], property: &str, values: &[String]) {
    for path in paths {
        let said = files.entry(beside(path).to_string()).or_default();
        match property {
            "QT_QML_SOURCE_TYPENAME" => said.name = values.first().cloned(),
            "QT_QML_SOURCE_VERSIONS" => {
                let versions = values.iter().flat_map(|value| value.split(';'));
                said.versions = versions.filter_map(Version::parse).collect();
            }
            "QT_QML_SKIP_QMLDIR_ENTRY" => {
                said.skipped = values.first().is_some_and(|value| is_true(value));
            }
            _ => {}
        }
    }
}

/// Whether CMake takes `value` for true.
fn is_true(value: &str) -> bool {
    ["TRUE", "ON", "YES", "Y", "1"]
        .iter()
        .any(|word| value.eq_ignore_ascii_case(word))
}

/// The arguments before the first that is `word`, and those after it.
fn split_at<'a>(arguments: &'a [String], word: &str) -> Option<(&'a [String], &'a [String])> {
    let at = arguments.iter().position(|argument| argument == word)?;
    Some((&arguments[..at], &arguments[at + 1..]))
}

/// `path` from the directory of the build, without what may name it.
fn beside(path: &str) -> &str {
    let path = path
        .strip_prefix("${CMAKE_CURRENT_SOURCE_DIR}/")
        .unwrap_or(path);
    path.strip_prefix("./").unwrap_or(path)
}

/// The lines of the `qmldir` a build writes for a script: one for each of the
/// `versions` it is said to be in, else for the module's own.
fn script_lines(name: &str, versions: &[Version], module: Version, path: &str) -> Vec<Script> {
    let own = [module];
    let versions = if versions.is_empty() {
        &own[..]
    } else {
        versions
    };
    let line = |version: &Version| Script {
        name: name.to_string(),
        version: Some(*version),
        path: path.to_string(),
    };
    versions.iter().map(line).collect()
}

/// The version a build gives a module that says none: one no import asks for
/// by number.
const NO_VERSION: Version = Version {
    major: 254,
    minor: Some(0),
};

/// The module `qt_add_qml_module` makes of its `arguments`. `said` is what
/// the build says of its files above it; what it says below comes too late
/// to count.
fn module(arguments: &[String], said: &HashMap<String, Said>) -> Option<Module> {
    let mut uri = None;
    let mut version = NO_VERSION;
    let mut types = Vec::new();
    let mut scripts = Vec::new();
    let mut resources = Vec::new();
    let mut prefix = PREFIX.to_string();
    let mut native = Vec::new();
    let mut keyword = "";
    for argument in arguments.iter().skip(1) {
        if is_keyword(argument) {
            keyword = argument;
            continue;
        }
        match keyword {
            "URI" => uri = Some(argument.clone()),
            // The lines of the `qmldir` a build writes have the module's
            // major version, and no minor one.
            "VERSION" => {
                if let Some(Version { major, .. }) = Version::parse(argument) {
                    version = Version {
                        major,
                        minor: Some(0),
                    };
                }
            }
            "QML_FILES" => {
                let file = argument.rsplit('/').next().unwrap_or(argument);
                let stem = file.split('.').next().unwrap_or(file);
                let said = said.get(beside(argument));
                let name = said.and_then(|said| said.name.as_deref()).unwrap_or(stem);
                if !is_type_name(name) || said.is_some_and(|said| said.skipped) {
                    continue;
                }
                if is_component_file(file) {
                    types.push(Type {
                        name: name.to_string(),
                        path: argument.clone(),
                    });
                } else if is_script(file) {
                    let versions = said.map_or_else(Vec::new, |said| said.versions.clone());
                    scripts.push((name.to_string(), versions, beside(argument).to_string()));
                }
            }
            "RESOURCES" => resources.push(argument.clone()),
            "RESOURCE_PREFIX" => prefix = argument.clone(),
            "SOURCES" => native.push(argument.clone()),
            _ => {}
        }
    }
    Some(Module {
        uri: uri?,
        types,
        internal: BTreeSet::new(),
        scripts: scripts
            .into_iter()
            .flat_map(|(name, versions, path)| script_lines(&name, &versions, version, &path))
            .collect(),
        resources,
        prefix,
        native,
        open: false,
    })
}

/// `QML_FILES`, `NO_PLUGIN`: what says what the arguments after it are.
fn is_keyword(argument: &str) -> bool {
    argument.starts_with(|c: char| c.is_ascii_uppercase())
        && argument
            .chars()
            .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_')
}

/// A file is a type when its name starts with a capital: `main.qml` is not.
fn is_type_name(name: &str) -> bool {
    name.starts_with(|c: char| c.is_ascii_uppercase())
}

/// `${NAME}` by itself is the list the variable holds; inside an argument it
/// is its value. One nothing here set is left as it is written.
fn expand(arguments: &[String], variables: &HashMap<String, Vec<String>>) -> Vec<String> {
    let mut expanded = Vec::new();
    for argument in arguments {
        if let Some(name) = argument
            .strip_prefix("${")
            .and_then(|rest| rest.strip_suffix('}'))
            && let Some(values) = variables.get(name)
        {
            expanded.extend(values.iter().cloned());
            continue;
        }
        let mut value = argument.clone();
        for (name, values) in variables {
            let reference = format!("${{{name}}}");
            if value.contains(&reference) {
                value = value.replace(&reference, &values.join(";"));
            }
        }
        expanded.push(value);
    }
    expanded
}

/// The commands of a CMake file, each with its arguments as they are
/// written.
fn commands(text: &str) -> Vec<(String, Vec<String>)> {
    let mut commands = Vec::new();
    let mut chars = text.chars().peekable();
    let mut word = String::new();
    // `if (` is `if(`: a space ends the word, and only another word drops it.
    let mut ended = false;
    while let Some(c) = chars.next() {
        match c {
            '#' => {
                for c in chars.by_ref() {
                    if c == '\n' {
                        break;
                    }
                }
            }
            '(' => {
                let name = std::mem::take(&mut word);
                let mut arguments = Vec::new();
                let mut argument = String::new();
                let mut depth = 1;
                while let Some(c) = chars.next() {
                    match c {
                        '#' => {
                            for c in chars.by_ref() {
                                if c == '\n' {
                                    break;
                                }
                            }
                        }
                        '"' => {
                            while let Some(c) = chars.next() {
                                match c {
                                    '"' => break,
                                    '\\' => argument.extend(chars.next()),
                                    c => argument.push(c),
                                }
                            }
                            arguments.push(std::mem::take(&mut argument));
                        }
                        '(' => depth += 1,
                        ')' => {
                            depth -= 1;
                            if depth == 0 {
                                break;
                            }
                        }
                        c if c.is_whitespace() => {
                            if !argument.is_empty() {
                                arguments.push(std::mem::take(&mut argument));
                            }
                        }
                        c => argument.push(c),
                    }
                }
                if !argument.is_empty() {
                    arguments.push(argument);
                }
                commands.push((name, arguments));
            }
            c if c.is_alphanumeric() || c == '_' => {
                if std::mem::take(&mut ended) {
                    word.clear();
                }
                word.push(c);
            }
            c if c.is_whitespace() => ended = true,
            _ => word.clear(),
        }
    }
    commands
}
