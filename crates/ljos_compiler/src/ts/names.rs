//! The names of types a file's scripts say, as TypeScript finds them.
//!
//! The declarations of the API are global, and have a type under the name of
//! the module that brings it. What else a script may name is declared in the
//! file's own module: a component of the project (`Dial.Kind.Flat`, a
//! singleton's `Look.gap`), a type or a script a `qmldir` lists read through
//! the name of an import (`T.Popup`, `Kit.Prices`), and one the file means
//! where another module has the name.
//!
//! A name so declared hides the global one from what is generated around the
//! scripts too, where the global one is meant: an `interface __M3 extends
//! Button` beside a `Button.ljos`. [`qualified`] says it as `globalThis`'s.

use std::{
    collections::{BTreeMap, BTreeSet, HashSet},
    ops::Range,
};

use ljos_front::{
    QtType, QtTypeOracle,
    names::{CORE, CORE_GLOBALS, Names, Target},
    project::Source,
    types::{Found, Kind, Origin},
};

use super::{
    components::{self, Components},
    dts::Api,
};

/// The words scripts say that may name a type, and the word each is asked
/// for: `Kit` and `Knob` of `Kit.Knob`. One in a comment is one too many and
/// does no harm.
#[derive(Debug, Default)]
pub(super) struct Mentioned<'a>(BTreeMap<&'a str, BTreeSet<&'a str>>);

impl<'a> Mentioned<'a> {
    pub(super) fn read(&mut self, script: &'a str) {
        for word in words(script) {
            if is_member(&script[..word.start]) {
                continue;
            }
            let members = self.0.entry(&script[word.clone()]).or_default();
            let after = script[word.end..].trim_start();
            if let Some(after) = after.strip_prefix('.').map(str::trim_start)
                && let Some(member) = words(after).next().filter(|member| member.start == 0)
            {
                members.insert(&after[member]);
            }
        }
    }
}

/// Where each word of `text` is.
fn words(text: &str) -> impl Iterator<Item = Range<usize>> {
    let is_part = |c: char| c.is_alphanumeric() || matches!(c, '_' | '$');
    let mut at = 0;
    std::iter::from_fn(move || {
        loop {
            let start = at + text[at..].find(is_part)?;
            let length = text[start..].find(|c: char| !is_part(c));
            at = length.map_or(text.len(), |length| start + length);
            if !text[start..].starts_with(|c: char| c.is_numeric()) {
                return Some(start..at);
            }
        }
    })
}

/// Whether what comes after `before` is a member of it: not what `...`
/// spreads.
fn is_member(before: &str) -> bool {
    let before = before.trim_end();
    before.ends_with('.') && !before.ends_with("...")
}

/// What the file `names` is of declares for the names `mentioned`, one
/// declaration on a line, and the names it declares. Those in `bound` are the
/// module's already.
pub(super) fn declarations(
    mentioned: &Mentioned<'_>,
    bound: &HashSet<String>,
    names: &Names<'_, '_, '_, QtTypeOracle>,
    api: &Api,
    components: &Components<'_>,
) -> (Vec<String>, HashSet<String>) {
    let writer = Writer { api, components };
    let mut lines = Vec::new();
    let mut declared = HashSet::new();
    let mut imported = 0;
    for (name, said) in &mentioned.0 {
        if bound.contains(*name) {
            continue;
        }
        let own = if name.starts_with(|c: char| c.is_ascii_uppercase()) {
            match names.lookup(name, 0).and_then(|found| found.target) {
                Some(Target::Type(found)) => Some(found),
                Some(Target::Namespace(_)) | None => None,
                Some(_) => continue,
            }
        } else {
            None
        };
        let members: Vec<(&str, Found<QtType>)> = said
            .iter()
            .filter_map(|member| Some((*member, names.types.find(&[*name, *member])?)))
            .collect();
        let before = lines.len();
        match own {
            Some(found) => writer.own(name, &found, &members, &mut lines),
            None => {
                let mut scripts = names.types.scripts_behind(name);
                scripts.retain(|(_, script)| components::is_script(script));
                // An expression reads the script of a name that is a type's
                // too.
                let mut body: Vec<String> = members
                    .iter()
                    .filter(|(member, _)| !scripts.iter().any(|(script, _)| script == member))
                    .flat_map(|(member, found)| writer.exported(member, found))
                    .collect();
                // All of them, as `Kit["Prices"]` says none by its name.
                for (listed, script) in scripts {
                    body.push(match components.module(script) {
                        Some(module) => {
                            imported += 1;
                            lines
                                .push(format!("import * as __script{imported} from \"{module}\";"));
                            format!("export import {listed} = __script{imported};")
                        }
                        None => format!("export const {listed}: any;"),
                    });
                }
                // `Core.rgba(…)`: what the module gives as a global.
                let is_core =
                    |source: &Source| matches!(source, Source::Module(uri) if uri == CORE);
                if names.types.namespaces(name).any(is_core) {
                    let globals = said
                        .iter()
                        .filter(|member| CORE_GLOBALS.contains(member))
                        .filter(|member| !members.iter().any(|(found, _)| found == *member));
                    body.extend(globals.map(|member| {
                        format!("export const {member}: typeof globalThis.{member};")
                    }));
                }
                if !body.is_empty() {
                    lines.push(format!("declare namespace {name} {{ {} }}", body.join(" ")));
                }
            }
        }
        if lines.len() > before {
            declared.insert((*name).to_owned());
        }
    }
    (lines, declared)
}

struct Writer<'w, 'p> {
    api: &'w Api,
    components: &'w Components<'p>,
}

impl Writer<'_, '_> {
    /// The type `found` the file calls `name`, with the types it reads
    /// through that name (`Kit.Knob` of a `Kit.ljos` that exports `Knob`).
    fn own(
        &self,
        name: &str,
        found: &Found<QtType>,
        members: &[(&str, Found<QtType>)],
        lines: &mut Vec<String>,
    ) {
        let key = match &found.kind {
            Kind::Component(key) => key,
            Kind::Builtin(ty) => {
                let is_global = self
                    .api
                    .named(name)
                    .is_some_and(|ours| ours.class == ty.0.class);
                if matches!(found.origin, Origin::StandIn(_)) {
                    lines.push(format!("type {name} = any; declare const {name}: any;"));
                } else if !is_global && let Some(global) = self.api.name_of(ty.0) {
                    lines.push(if self.api.has_namespace(ty.0) {
                        format!("import {name} = globalThis.{global};")
                    } else {
                        format!("type {name} = globalThis.{global};")
                    });
                }
                return;
            }
        };
        let mut value = self.components.value(key);
        let mut types = self.enums(key);
        for (member, found) in members {
            if let Kind::Component(key) = &found.kind {
                value += &format!(" & {{ readonly {member}: {} }}", self.components.value(key));
                types.push(format!(
                    "export type {member} = {};",
                    self.components.object(key)
                ));
                types.extend(self.nested(member, key));
            }
        }
        let mut line = format!(
            "type {name} = {}; declare const {name}: {value};",
            self.components.object(key)
        );
        if !types.is_empty() {
            line += &format!(" declare namespace {name} {{ {} }}", types.join(" "));
        }
        lines.push(line);
    }

    /// The type `found`, called `name`, as a namespace has it.
    fn exported(&self, name: &str, found: &Found<QtType>) -> Vec<String> {
        match &found.kind {
            Kind::Component(key) => {
                let mut lines = vec![
                    format!("export type {name} = {};", self.components.object(key)),
                    format!("export const {name}: {};", self.components.value(key)),
                ];
                lines.extend(self.nested(name, key));
                lines
            }
            Kind::Builtin(_) if matches!(found.origin, Origin::StandIn(_)) => vec![
                format!("export type {name} = any;"),
                format!("export const {name}: any;"),
            ],
            Kind::Builtin(ty) => match self.api.name_of(ty.0) {
                Some(global) if self.api.has_namespace(ty.0) => {
                    vec![format!("export import {name} = globalThis.{global};")]
                }
                Some(global) => vec![format!("export type {name} = globalThis.{global};")],
                None => Vec::new(),
            },
        }
    }

    /// The enums of the component at `key` as types, whose keys are numbers.
    fn enums(&self, key: &ljos_front::project::Key) -> Vec<String> {
        self.components
            .enums(key)
            .into_iter()
            .map(|name| format!("export type {name} = number;"))
            .collect()
    }

    fn nested(&self, name: &str, key: &ljos_front::project::Key) -> Option<String> {
        let enums = self.enums(key);
        (!enums.is_empty()).then(|| format!("export namespace {name} {{ {} }}", enums.join(" ")))
    }
}

/// Before a name in a generated line that is the file's own, as it wrote it:
/// `M.Box` of an `import "rows.ts" as M`. [`qualified`] takes it out.
pub(super) const OWN: char = '\u{1}';

/// The generated `line`, whose names are those of the declarations but the
/// ones after [`OWN`], where the module has something else by the names in
/// `hidden`.
pub(super) fn qualified(line: &str, hidden: &HashSet<String>) -> String {
    let mut out = String::with_capacity(line.len());
    let mut written = 0;
    let quoted = strings(line);
    for word in words(line) {
        let after = line[word.end..].trim_start();
        if hidden.contains(&line[word.clone()])
            && !is_member(&line[..word.start])
            && !line[..word.start].ends_with(OWN)
            && !after.starts_with(':')
            && !quoted.iter().any(|quoted| quoted.contains(&word.start))
        {
            out.push_str(&line[written..word.start]);
            out.push_str("globalThis.");
            written = word.start;
        }
    }
    out.push_str(&line[written..]);
    out.retain(|c| c != OWN);
    out
}

/// Where the strings of a generated line are, all in double quotes.
fn strings(line: &str) -> Vec<Range<usize>> {
    let mut found = Vec::new();
    let mut open = None;
    let mut escaped = false;
    for (i, c) in line.char_indices() {
        match (c, open) {
            _ if escaped => escaped = false,
            ('\\', Some(_)) => escaped = true,
            ('"', Some(start)) => {
                found.push(start..i);
                open = None;
            }
            ('"', None) => open = Some(i),
            _ => {}
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(script: &str) -> Vec<(&str, Vec<&str>)> {
        let mut mentioned = Mentioned::default();
        mentioned.read(script);
        let said = mentioned.0.into_iter();
        said.map(|(name, members)| (name, members.into_iter().collect()))
            .collect()
    }

    #[test]
    fn the_words_a_script_starts_a_path_with_are_mentioned() {
        assert_eq!(
            read("d.level + Dial.Kind.Flat"),
            [("Dial", vec!["Kind"]), ("d", vec!["level"])]
        );
        assert_eq!(
            read("(k: Kit\n  .Knob, 2.5e3, ...Rest) => k"),
            [("Kit", vec!["Knob"]), ("Rest", vec![]), ("k", vec![])]
        );
        assert_eq!(read("größe.Å"), [("größe", vec!["Å"])]);
        assert_eq!(read("a?.B"), [("a", vec![])]);
    }

    #[test]
    fn a_hidden_global_is_said_as_one() {
        let hidden = HashSet::from(["Button".to_owned()]);
        for (line, expected) in [
            (
                "interface __M3 extends Button {",
                "interface __M3 extends globalThis.Button {",
            ),
            (
                "interface __M3 extends Omit<Button, \"Button\"> {",
                "interface __M3 extends Omit<globalThis.Button, \"Button\"> {",
            ),
            ("    a: Kit.Button;", "    a: Kit.Button;"),
            ("    a: ButtonGroup;", "    a: ButtonGroup;"),
            ("    Button: Button;", "    Button: globalThis.Button;"),
            (
                "    a: import(\"./modules/Button.ts\").Button;",
                "    a: import(\"./modules/Button.ts\").Button;",
            ),
            (
                "    a: readonly Button[];",
                "    a: readonly globalThis.Button[];",
            ),
            (
                "    a: readonly \u{1}Button.Row[]; b: Button;",
                "    a: readonly Button.Row[]; b: globalThis.Button;",
            ),
        ] {
            assert_eq!(qualified(line, &hidden), expected);
        }
    }
}
