//! A file in Ljós's API as a TypeScript module, so that TypeScript can say
//! what it makes of the file's scripts (docs/DIALECT.md M4: TypeScript
//! accepts a file iff the checker does).
//!
//! Each object of the file is a constant of an interface that extends its
//! type's declaration with what the object declares. Each script is a
//! function whose locals are what its free names resolve to, as the
//! compiler resolves them: an id is the object, a property of the scope or
//! of the root is read off it (`const` when the script may not write it).
//! A binding returns the type of its property, a handler takes the
//! arguments of its signal, and a QML function stays the function it is.
//! The scripts are written as they are in the file, each line on a line of
//! its own, so that what TypeScript says of a line is said of the file's.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::fmt::Write as _;

use ljos_front::names::Names;
use ljos_front::{
    QtType, TypeOracle,
    imports::{self, Resolved},
    names::Target,
    scope::{Tree, handled, is_group},
    types::{Kind, Origin as FoundIn, Types},
};
use ljos_syntax::{
    Allocator, GetSpan,
    ast::{
        LjosBindingValue, LjosImportSource, LjosMember, LjosObject, LjosQualifiedName,
        LjosSignalDeclaration, LjosTypeName,
    },
    js::{Expression, Function},
};

use super::{
    components::{self, Components},
    dts::{self, Api, Written},
    names::{self, Mentioned},
};
use crate::{
    Project,
    js::{self, Form},
};

/// Where a line of the TypeScript module came from in the QML file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Origin {
    /// The file's line, from 1.
    pub line: u32,
    /// The file's column of the line's first character, from 1.
    pub column: u32,
    /// The line is the file's text, so a column on it is a column of the
    /// file; otherwise it was written for the file's sake and all of it is
    /// said of `column`.
    pub verbatim: bool,
}

/// A file as TypeScript, and where each line of it came from.
#[derive(Debug, Clone, Default)]
pub struct Extracted {
    pub text: String,
    /// One for each line of `text`, at the desugared file's lines and
    /// columns (docs/DIALECT.md §4.21): TypeScript reads `match` and `is`
    /// written away.
    pub origins: Vec<Option<Origin>>,
    /// The lines of `text`, from 0, that say what the project's components
    /// declare, with the key of the file each is of: what TypeScript says of
    /// those is that file's.
    pub others: HashMap<usize, String>,
    /// What the project calls the components those lines give the names
    /// `__M0`, `__C0` and `__K0` on.
    pub components: Vec<String>,
    /// From the desugared file back to the file as written, when the two
    /// differ.
    pub back: Option<Back>,
}

impl Extracted {
    /// The file's line and column of TypeScript's `line` and `column` (both
    /// from 1).
    pub fn position(&self, line: u32, column: u32) -> Option<(u32, u32)> {
        let origin = (*self.origins.get(line.checked_sub(1)? as usize)?)?;
        let at = if origin.verbatim {
            (origin.line, origin.column + column.saturating_sub(1))
        } else {
            (origin.line, origin.column)
        };
        Some(
            self.back
                .as_ref()
                .map_or(at, |back| back.position(at.0, at.1)),
        )
    }

    /// The file TypeScript's `line` (from 1) is of when it is one of
    /// [`others`](Self::others).
    pub fn other(&self, line: u32) -> Option<&str> {
        let line = (line as usize).checked_sub(1)?;
        self.others.get(&line).map(String::as_str)
    }

    /// `message` with the project's components called what the project calls
    /// them: their names here are of this module alone.
    pub fn said(&self, message: &str) -> String {
        let mut parts = message.split("__");
        let mut said = parts.next().unwrap_or_default().to_owned();
        for part in parts {
            let named = part.strip_prefix(['M', 'C', 'K']).and_then(|rest| {
                let end = rest.find(|c: char| !c.is_ascii_digit());
                let (number, rest) = rest.split_at(end.unwrap_or(rest.len()));
                Some((self.components.get(number.parse::<usize>().ok()?)?, rest))
            });
            match named {
                Some((name, rest)) => {
                    said.push_str(name);
                    said.push_str(rest);
                }
                None => {
                    said.push_str("__");
                    said.push_str(part);
                }
            }
        }
        said
    }

    fn line(&mut self, text: &str, origin: Option<Origin>) {
        self.text.push_str(text);
        self.text.push('\n');
        self.origins.push(origin);
    }

    /// Says the global names in the lines written for the file, those `at`
    /// is true of, as `globalThis`'s where the module hides them.
    fn qualify(&mut self, hidden: &HashSet<String>, at: impl Fn(usize) -> bool) {
        let mut text = String::with_capacity(self.text.len());
        for (i, (line, origin)) in self.text.lines().zip(&self.origins).enumerate() {
            if at(i) && !origin.is_some_and(|origin| origin.verbatim) {
                text.push_str(&names::qualified(line, hidden));
            } else {
                text.push_str(line);
            }
            text.push('\n');
        }
        self.text = text;
    }

    /// The file's text from `start`, each of its lines on one of these.
    fn verbatim(&mut self, text: &str, at: (u32, u32)) {
        for (i, line) in text.split('\n').enumerate() {
            let origin = Origin {
                line: at.0 + i as u32,
                column: if i == 0 { at.1 } else { 1 },
                verbatim: true,
            };
            self.line(line.trim_end_matches('\r'), Some(origin));
        }
    }
}

/// From a line and column of a desugared text to the text as written: the
/// desugar keeps lines, so it is the column that moves, through the
/// [`ljos_syntax::SpanMap`]. What the desugar wrote is said where what it
/// stands for starts.
#[derive(Debug, Clone)]
pub struct Back {
    lowered: String,
    lowered_starts: Vec<u32>,
    source: String,
    source_starts: Vec<u32>,
    map: ljos_syntax::SpanMap,
}

impl Back {
    /// None when the desugar changed nothing.
    pub fn new(source: &str, lowered: &str, map: ljos_syntax::SpanMap) -> Option<Self> {
        (!map.is_identity()).then(|| Self {
            lowered_starts: line_starts(lowered),
            lowered: lowered.to_owned(),
            source_starts: line_starts(source),
            source: source.to_owned(),
            map,
        })
    }

    /// The written text's line and column (from 1, columns in characters)
    /// of the desugared text's.
    pub fn position(&self, line: u32, column: u32) -> (u32, u32) {
        let Some(start) = line
            .checked_sub(1)
            .and_then(|l| self.lowered_starts.get(l as usize))
        else {
            return (line, column);
        };
        let start = *start as usize;
        let offset = self.lowered[start..]
            .char_indices()
            .nth(column.saturating_sub(1) as usize)
            .map_or(self.lowered.len(), |(i, _)| start + i);
        let at = self.map.start(offset as u32) as usize;
        let at = at.min(self.source.len());
        let line = self.source_starts.partition_point(|s| *s as usize <= at);
        let begin = self.source_starts[line - 1] as usize;
        let mut end = at;
        while !self.source.is_char_boundary(end) {
            end -= 1;
        }
        (
            line as u32,
            self.source[begin..end].chars().count() as u32 + 1,
        )
    }
}

/// The file `key` as TypeScript, which reads its types from the declarations
/// at `declarations` and the project's TypeScript modules under `modules`
/// (paths relative to the module). None when the file is not in Ljós's API
/// or does not parse: the checker says why.
pub fn extract(
    project: &Project<ljos_front::QtTypeOracle>,
    api: &Api,
    key: &str,
    declarations: &str,
    modules: &str,
) -> Option<Extracted> {
    let written = project.source(key)?;
    let allocator = Allocator::default();
    // TypeScript reads the file with `match` and `is` written away, at the
    // desugared text's spans; what it says is moved back at the end.
    let lowered = ljos_syntax::parse_lowered_as(&allocator, written, project.scripts_read_as(key));
    let back = Back::new(written, lowered.text, lowered.map);
    let source = lowered.text;
    let mut parsed = lowered.parsed;
    // TypeScript's to check as the checker reads it: in Ljós's API, and not
    // marked as still Qt's JavaScript (`pragma Scripts: JavaScript`).
    if parsed.panicked
        || !project.in_ljos_api(key)
        || crate::compile::scripts_are_javascript(&parsed.document)
    {
        return None;
    }
    let types = Types::new(&project.front, &project.oracle, key);
    let mut tree = Tree::analyze(&parsed.document, types, &mut Vec::new());
    if !tree.named_templates.is_empty() {
        // Read as the compiler reads it: `component: Page` is a template.
        let named = std::mem::take(&mut tree.named_templates);
        drop(tree);
        crate::compile::name_templates_in(&allocator, &mut parsed.document, &named);
        tree = Tree::analyze(&parsed.document, types, &mut Vec::new());
    }
    let mut writer = Writer {
        api,
        source,
        starts: line_starts(source),
        tree: &tree,
        names: Names { tree: &tree, types },
        components: Components::new(project, api, modules),
        out: Extracted::default(),
        next: 0,
        objects: Vec::new(),
        signals: HashMap::new(),
        namespaces: Vec::new(),
        tasks: HashMap::new(),
        kept: crate::compile::parents::kept_children(&parsed.document.root, &tree, &types),
        ljos_file: project.dialect(key) == ljos_ir::files::Dialect::Ljos,
        mentioned: Mentioned::default(),
    };
    // A module the file imports is imported as it is named, so that its
    // values and its types are TypeScript's to check. The names are known
    // before any declaration's type is written.
    let mut imported = Vec::new();
    // What the module has by an import, whose name it is not to declare.
    let mut bound: HashSet<String> = HashSet::new();
    let mut named: Vec<(String, String, _)> = Vec::new();
    for import in &parsed.document.imports {
        if let LjosImportSource::Path(path) = &import.source
            && let Some(name) = &import.alias
        {
            let script = project.front.import_dir(key, path);
            if !ljos_front::project::is_script(&script) {
                // A directory: what is behind its name is declared with
                // the names the scripts say.
                continue;
            }
            let origin = writer.origin(import.span.start);
            named.push((name.name.to_string(), script, origin));
        }
    }
    // What a `qmldir` lists is in scope by its name with no import of it. A
    // global of the name is what this file reads instead, but where it
    // imports the script by that name.
    let summary = project.front.summary(key);
    let by_name = |name: &str| summary.is_some_and(|summary| summary.named(name).is_some());
    for (name, script) in types.bare_scripts() {
        if types.namespace(&name).is_none()
            && (ljos_front::names::global(&name).is_none() || by_name(&name))
            && source.contains(name.as_str())
        {
            named.push((name, script.to_owned(), None));
        }
    }
    for (name, script, origin) in named {
        if !components::is_script(&script) {
            continue;
        }
        // A JavaScript file is TypeScript's through its declarations.
        // DECISION: one without is `any` to TypeScript, as an untyped
        // import is where it is allowed; the subset refuses each use
        // (`ts-boundary`), so TypeScript need not.
        let typed = components::is_typed(project, &script);
        let line = if typed {
            format!("import * as {name} from \"{modules}/{script}\";")
        } else {
            format!("declare const {name}: any;")
        };
        imported.push((line, origin));
        bound.insert(name.clone());
        if typed {
            writer.namespaces.push(name);
        }
    }
    // `import { first } from "./rows.lts"`. A component imported by name is
    // declared with the rest of the names the scripts say.
    for import in &parsed.document.module_imports {
        let Resolved::Script(script) = imports::resolve(&project.front, key, import.specifier)
        else {
            continue;
        };
        if import.names.is_empty() || !components::is_script(&script) {
            continue;
        }
        let origin = writer.origin(import.span.start);
        let locals = import.names.iter().map(|name| name.local_name());
        bound.extend(locals.clone().map(str::to_string));
        if !components::is_typed(project, &script) {
            for name in locals {
                let line = format!("declare const {name}: any; type {name} = any;");
                imported.push((line, origin));
            }
            continue;
        }
        let names: Vec<String> = import
            .names
            .iter()
            .map(|name| {
                let only = if name.type_only && !import.type_only {
                    "type "
                } else {
                    ""
                };
                format!("{only}{} as {}", name.imported.name, name.local_name())
            })
            .collect();
        let only = if import.type_only { "type " } else { "" };
        let line = format!(
            "import {only}{{ {} }} from \"{modules}/{script}\";",
            names.join(", ")
        );
        imported.push((line, origin));
    }
    writer.collect_signals(&parsed.document.root);
    writer
        .out
        .line(&format!("/// <reference path=\"{declarations}\" />"), None);
    writer.out.line(
        &format!("// {key}.qml, for TypeScript: written by `ljos check --tsc`."),
        None,
    );
    writer.out.line("export {};", None);
    for (line, origin) in imported {
        writer.out.line(&line, origin);
    }
    let body = writer.out.origins.len();
    writer.object(&parsed.document.root);
    let objects = std::mem::take(&mut writer.objects);
    for object in objects {
        writer.declare(object);
    }
    let first = writer.out.origins.len();
    let (lines, declared) = names::declarations(
        &writer.mentioned,
        &bound,
        &writer.names,
        api,
        &writer.components,
    );
    for line in lines {
        writer.out.line(&line, None);
    }
    let said = first..writer.out.origins.len();
    for (file, line) in writer.components.interfaces() {
        writer.out.others.insert(writer.out.origins.len(), file);
        writer.out.line(&line, None);
    }
    writer.out.components = writer.components.called();
    bound.extend(declared);
    writer
        .out
        .qualify(&bound, |line| line >= body && !said.contains(&line));
    if back.is_some() {
        super::declare_sugar(&mut writer.out.text);
    } else {
        super::declare_matcher(&mut writer.out.text);
    }
    writer.out.back = back;
    Some(writer.out)
}

fn line_starts(source: &str) -> Vec<u32> {
    std::iter::once(0)
        .chain(
            source
                .bytes()
                .enumerate()
                .filter(|(_, b)| *b == b'\n')
                .map(|(i, _)| i as u32 + 1),
        )
        .collect()
}

/// What an object declares, for its interface.
#[derive(Default)]
struct Declared {
    index: usize,
    at: (u32, u32),
    /// Name, TypeScript type, readonly, where.
    properties: Vec<(String, String, bool, (u32, u32))>,
    /// Name, parameters, where.
    signals: Vec<(String, String, (u32, u32))>,
    /// Name, the constant that is the function.
    functions: Vec<(String, String)>,
}

struct Writer<'w, 'a, 'p> {
    api: &'w Api,
    source: &'a str,
    starts: Vec<u32>,
    tree: &'w Tree<'a, QtType>,
    names: Names<'w, 'a, 'p, ljos_front::QtTypeOracle>,
    /// The project's components the file reaches.
    components: Components<'w>,
    out: Extracted,
    next: usize,
    objects: Vec<Declared>,
    /// The parameters of each signal the file declares, by object and name.
    signals: HashMap<(usize, String), String>,
    /// The names the file imports TypeScript modules as.
    namespaces: Vec<String>,
    /// The constant each Task's `run` is, by object (docs/DIALECT.md
    /// §4.19): the Task is typed from it.
    tasks: HashMap<usize, String>,
    /// The objects written straight inside an item that keeps its
    /// children, with that item: what their `parent` reads as.
    kept: HashMap<usize, usize>,
    /// The file is a `.ljos` file, whose object properties declared with no
    /// value may hold none (`undefined`), as the checker types them.
    ljos_file: bool,
    /// The words the scripts written so far say that may name a type.
    mentioned: Mentioned<'a>,
}

impl<'a> Writer<'_, 'a, '_> {
    /// The line and column of a byte offset of the file.
    fn at(&self, offset: u32) -> (u32, u32) {
        let line = self.starts.partition_point(|s| *s <= offset);
        let start = self.starts[line - 1] as usize;
        let mut end = (offset as usize).min(self.source.len());
        while !self.source.is_char_boundary(end) {
            end -= 1;
        }
        let column = self.source[start..end].chars().count() + 1;
        (line as u32, column as u32)
    }

    fn origin(&self, offset: u32) -> Option<Origin> {
        let (line, column) = self.at(offset);
        Some(Origin {
            line,
            column,
            verbatim: false,
        })
    }

    fn fresh(&mut self, prefix: &str) -> String {
        self.next += 1;
        format!("__{prefix}{}", self.next)
    }

    /// The type of what the object is made of, as TypeScript names it; None
    /// when the declarations have no such type.
    fn made_of(&self, index: usize) -> Option<String> {
        match self.tree.objects[index].kind.as_ref()? {
            Kind::Builtin(ty) => self.api.name_of(ty.0).map(str::to_string),
            Kind::Component(key) => Some(self.components.members(key)),
        }
    }

    /// Whether the object `index` is made of Ljos.Core's `Task`.
    fn is_task(&self, index: usize) -> bool {
        self.native_type(index).is_some_and(|ty| {
            ty.name == "Task" && qt_types::module("Ljos.Core").is_some_and(|core| core.has(ty))
        })
    }

    fn native_type(&self, index: usize) -> Option<&'static qt_types::Type> {
        match self.tree.objects[index].kind.as_ref()? {
            Kind::Builtin(ty) => Some(ty.0),
            Kind::Component(_) => None,
        }
    }

    /// A QML type name of a declaration, as TypeScript's.
    fn declared_type(&self, ty: Option<&LjosTypeName<'_>>) -> String {
        let Some(ty) = ty else {
            return "unknown".to_string();
        };
        let name = ty.name.to_string();
        let module_typed = matches!(&ty.name.parts[..], [namespace, _] if self.namespaces.iter().any(|n| n == namespace));
        let mapped = if module_typed {
            format!("{}{name}", names::OWN)
        } else if name == "alias" {
            "unknown".to_string()
        } else if let Some(found) = self.components.named(&self.names.types, &name) {
            found
        } else {
            // What the file finds by the name comes before what the
            // declarations have under it.
            self.found_type(&ty.name).unwrap_or_else(|| {
                match self.api.written_type(&name) {
                    // An unnamed one is what a script the file imports
                    // calls so, or nothing: TypeScript finds which.
                    Some(Written::Declared(ts)) => ts,
                    Some(Written::Unnamed(ts)) => format!("{}{ts}", names::OWN),
                    None => "never".to_string(),
                }
            })
        };
        if ty.is_list {
            format!("readonly {mapped}[]")
        } else {
            mapped
        }
    }

    /// The type of the table the file finds as `name`, as TypeScript's: one
    /// read through the name of an import (`T.Popup`) too. None for a
    /// primitive and a date, which are no type of a module.
    fn found_type(&self, name: &LjosQualifiedName<'_>) -> Option<String> {
        let written = name.to_string();
        if dts::primitive(&written).is_some() || dts::is_date(&written) {
            return None;
        }
        let found = self.names.types.find(&name.parts)?;
        let Kind::Builtin(ty) = found.kind else {
            return None;
        };
        // Of a type that stands in for a module's the runtime lacks nothing
        // is known, and the checker lets by what is read from it.
        if matches!(found.origin, FoundIn::StandIn(_)) {
            return Some("any".to_string());
        }
        let known = self.api.object_type(ty.0);
        Some(known.unwrap_or_else(|| "unknown".to_string()))
    }

    /// The signals the file declares, which a handler written before its
    /// declaration handles too.
    fn collect_signals(&mut self, object: &LjosObject<'a>) {
        let index = self.tree.index_of(object);
        for member in &object.members {
            match member {
                LjosMember::Signal(signal) => {
                    if let Some(index) = index {
                        let params = self.signal_params(signal);
                        self.signals
                            .insert((index, signal.name.name.to_string()), params);
                    }
                }
                LjosMember::Object(child) => self.collect_signals(child),
                LjosMember::InlineComponent(inline) => self.collect_signals(&inline.object),
                LjosMember::Binding(binding) => match &binding.value {
                    LjosBindingValue::Object(child) => self.collect_signals(child),
                    LjosBindingValue::Objects(children) => {
                        for child in children {
                            self.collect_signals(child);
                        }
                    }
                    _ => {}
                },
                LjosMember::Property(property) => match &property.value {
                    Some(LjosBindingValue::Object(child)) => self.collect_signals(child),
                    Some(LjosBindingValue::Objects(children)) => {
                        for child in children {
                            self.collect_signals(child);
                        }
                    }
                    _ => {}
                },
                _ => {}
            }
        }
    }

    fn signal_params(&self, signal: &LjosSignalDeclaration<'_>) -> String {
        let names = dts::param_names(signal.params.iter().map(|p| p.name.name.as_str()));
        names
            .iter()
            .zip(signal.params.iter())
            .map(|(name, param)| {
                format!("{name}: {}", self.declared_type(param.type_name.as_ref()))
            })
            .collect::<Vec<_>>()
            .join(", ")
    }

    fn object(&mut self, object: &LjosObject<'a>) {
        let Some(index) = self.tree.index_of(object) else {
            return;
        };
        let mut declared = Declared {
            index,
            at: self.at(object.span.start),
            ..Declared::default()
        };
        // Named before the members are written: a handler of `done` written
        // before `run` takes what the run gives.
        if self.is_task(index) && task_run(object).is_some() {
            let constant = self.fresh("r");
            self.tasks.insert(index, constant);
        }
        self.members(index, object, &[], &mut declared);
        self.objects.push(declared);
    }

    fn members(
        &mut self,
        owner: usize,
        object: &LjosObject<'a>,
        group: &[&'a str],
        declared: &mut Declared,
    ) {
        for member in &object.members {
            match member {
                LjosMember::Object(child) if is_group(child) => {
                    let mut path = group.to_vec();
                    path.extend(child.type_name.parts.iter().copied());
                    self.members(owner, child, &path, declared);
                }
                LjosMember::Object(child) => self.object(child),
                LjosMember::Binding(binding) => {
                    let mut path = group.to_vec();
                    path.extend(binding.name.parts.iter().copied());
                    if path == ["id"] {
                        continue;
                    }
                    self.value(owner, &path, &binding.value, declared);
                }
                LjosMember::Property(property) => {
                    let name = property.name.name.to_string();
                    let mut ty = self.declared_type(property.type_name.as_ref());
                    if self.ljos_file
                        && property.value.is_none()
                        && !property.is_required
                        && property.type_name.as_ref().is_some_and(|written| {
                            !written.is_list && self.names_object(&written.name)
                        })
                    {
                        ty.push_str(" | undefined");
                    }
                    let at = self.at(property.span.start);
                    declared
                        .properties
                        .push((name.clone(), ty, property.is_readonly, at));
                    if let Some(value) = &property.value {
                        self.value(owner, &[property.name.name.as_str()], value, declared);
                    }
                }
                LjosMember::Signal(signal) => {
                    let params = self.signal_params(signal);
                    let at = self.at(signal.span.start);
                    declared
                        .signals
                        .push((signal.name.name.to_string(), params, at));
                }
                LjosMember::Function(function) => self.function(owner, function, declared),
                LjosMember::InlineComponent(inline) => self.object(&inline.object),
                LjosMember::Enum(_) => {}
            }
        }
    }

    /// The locals a script starting at byte `start` has for its free names.
    fn locals(&mut self, free: &[js::Free], start: u32, given: &[String]) {
        let mut seen: BTreeSet<&str> = BTreeSet::new();
        let written: BTreeSet<&str> = free
            .iter()
            .filter(|f| f.written)
            .map(|f| f.name.as_str())
            .collect();
        for name in free {
            let name_str = name.name.as_str();
            if given.iter().any(|g| g == name_str) || !seen.insert(name_str) {
                continue;
            }
            let offset = start + name.span.start;
            let origin = self.origin(offset);
            let Some(resolution) = self.names.lookup(name_str, offset) else {
                continue;
            };
            let line = match &resolution.target {
                Some(Target::Id(object)) => format!("const {name_str} = __o{object};"),
                Some(Target::Property {
                    object,
                    name: member,
                }) => {
                    let assignable = self.assignable(*object, member);
                    let binding = if assignable && written.contains(name_str) {
                        "let"
                    } else {
                        "const"
                    };
                    format!("{binding} {name_str} = __o{object}.{member};")
                }
                Some(Target::Context { name: role, .. }) => {
                    let ty = match self.given(role, free, start) {
                        Given::Role(ty) => ty,
                        Given::Module => continue,
                    };
                    format!("const {name_str} = undefined as unknown as {ty};")
                }
                Some(
                    Target::Type(_)
                    | Target::Namespace(_)
                    | Target::Imported { .. }
                    | Target::Global(_),
                )
                | None => {
                    continue;
                }
            };
            self.out.line(&format!("    {line}"), origin);
        }
    }

    /// What the script at `start`, whose free names are `free`, reads as
    /// `name`, which no object in sight has and the model of a delegate may.
    fn given(&self, name: &str, free: &[js::Free], start: u32) -> Given {
        if name == "index" {
            return Given::Role("number");
        }
        if ljos_front::names::global(name).is_some() {
            return Given::Module;
        }
        let types = &self.names.types;
        let is_modules = types.namespace(name).is_some()
            || types
                .project
                .summary(types.file)
                .is_some_and(|summary| summary.named(name).is_some())
            || (ljos_front::names::CORE_GLOBALS.contains(&name)
                && types.imports(ljos_front::names::CORE));
        if !is_modules {
            return Given::Role("unknown");
        }
        // Called, or asked for a member, it is what the module has: a role
        // is read for its value. Read so, it may be either, and the checker
        // lets it by.
        let is_used = |free: &js::Free| {
            let after = &self.source[(start + free.span.end) as usize..];
            let after = after.trim_start();
            !free.shorthand && (after.starts_with(['(', '`', '.']) || after.starts_with("?."))
        };
        if free.iter().filter(|free| free.name == name).all(is_used) {
            Given::Module
        } else {
            Given::Role("any")
        }
    }

    /// Whether a script may write the member `name` of the object: a
    /// property that is not readonly.
    fn assignable(&self, object: usize, name: &str) -> bool {
        // What the file declares is found in its text; a type's in the table.
        let declared = &self.tree.objects[object].declared;
        if let Some(found) = declared.get(name) {
            return matches!(
                found,
                ljos_front::scope::Declared::Property { property, .. } if !property.is_readonly
            );
        }
        self.tree.objects[object]
            .kind
            .as_ref()
            .and_then(|kind| self.components.is_readonly(kind, name))
            .is_some_and(|readonly| !readonly)
    }

    /// The TypeScript type of the property a binding names, as an indexed
    /// access on the object's interface.
    fn binding_type(&self, owner: usize, path: &[&str]) -> Option<String> {
        if path.first()?.starts_with(|c: char| c.is_ascii_uppercase()) {
            // An attached type's: `Layout.fillWidth`.
            return None;
        }
        let mut ty = format!("__O{owner}");
        for part in path {
            let _ = write!(ty, "[{part:?}]");
        }
        Some(ty)
    }

    /// The parameters of the signal a handler on `path` handles, as
    /// TypeScript writes them; None when the signal is not known.
    fn handler_params(&self, owner: usize, path: &[&str], signal: &str) -> Option<String> {
        let (_, group) = path.split_last()?;
        if group == ["Component"] && matches!(signal, "completed" | "destruction") {
            return Some(String::new());
        }
        let (object, kind) = if group.is_empty() && self.is_connections(owner) {
            let (object, held) = self.names.connected(owner)?;
            self.held(object, &held, 0)?
        } else {
            self.held(owner, group, 0)?
        };
        if let Some(object) = object {
            // What the file declares: its signals, and its properties' changes.
            if let Some(found) = self.objects_signal(object, signal) {
                return Some(found);
            }
            if let Some(property) = signal.strip_suffix("Changed")
                && self.tree.objects[object].declared.contains_key(property)
            {
                return Some(String::new());
            }
            if signal == "done"
                && let Some(run) = self.tasks.get(&object)
            {
                return Some(format!("value: __TaskValue<typeof {run}>"));
            }
        }
        self.components.signal(&kind?, signal)
    }

    fn is_connections(&self, object: usize) -> bool {
        self.native_type(object)
            .is_some_and(|ty| ty.name == "Connections")
    }

    fn object_and_kind(&self, object: usize) -> Option<Held> {
        Some((Some(object), self.tree.objects[object].kind.clone()))
    }

    /// What `group`, written on the object `owner`, is: what the type it
    /// names attaches (`Keys`), or what the property it names holds
    /// (`dial.area`), through an alias the object the alias leads to.
    fn held(&self, owner: usize, group: &[&str], aliases: usize) -> Option<Held> {
        let Some((first, mut rest)) = group.split_first() else {
            return self.object_and_kind(owner);
        };
        let mut kind = match self.tree.objects[owner].declared.get(*first) {
            Some(ljos_front::scope::Declared::Property { type_name, .. })
                if type_name == "alias" =>
            {
                // One that leads back to itself is reported as such.
                if aliases == ALIASES {
                    return None;
                }
                let (target, mut path) = self.tree.alias(owner, first)?;
                path.extend(rest);
                return self.held(target, &path, aliases + 1);
            }
            Some(ljos_front::scope::Declared::Property {
                type_name,
                property,
                ..
            }) if !property.is_list => {
                let parts: Vec<&str> = type_name.split('.').collect();
                self.names.types.find(&parts)?.kind
            }
            Some(_) => return None,
            None if is_type(first) => {
                let (attaching, member) = self.names.types.attached_path(group)?;
                rest = member;
                self.attached(attaching)?
            }
            None => {
                let kind = self.tree.objects[owner].kind.as_ref()?;
                self.names.types.property_kind(kind, first)?
            }
        };
        while let Some((name, after)) = rest.split_first() {
            kind = if is_type(name) {
                self.attached(&[*name])?
            } else {
                self.names.types.property_kind(&kind, name)?
            };
            rest = after;
        }
        Some((None, Some(kind)))
    }

    /// What the type the file writes as `name` attaches.
    fn attached(&self, name: &[&str]) -> Option<Kind<QtType>> {
        let types = &self.names.types;
        let ty = types.base(&types.find(name)?.kind)?;
        types.oracle.attached(ty).map(Kind::Builtin)
    }

    /// Whether a property of the type `name` holds a reference to an object.
    fn names_object(&self, name: &LjosQualifiedName<'_>) -> bool {
        let found = self.names.types.find(&name.parts);
        found.is_some_and(|found| match found.kind {
            Kind::Builtin(ty) => !ty.0.is_value && dts::primitive(&name.to_string()).is_none(),
            Kind::Component(_) => true,
        })
    }

    /// Writes the script `text`, which is at `at` in the file.
    fn script(&mut self, text: &'a str, at: (u32, u32)) {
        self.mentioned.read(text);
        self.out.verbatim(text, at);
    }

    fn objects_signal(&self, object: usize, signal: &str) -> Option<String> {
        self.signals.get(&(object, signal.to_string())).cloned()
    }

    fn value(
        &mut self,
        owner: usize,
        path: &[&str],
        value: &LjosBindingValue<'a>,
        declared: &mut Declared,
    ) {
        let _ = declared;
        let (form, span) = match value {
            LjosBindingValue::Expression(e) => (Form::Expression, e.span()),
            LjosBindingValue::Statement(s) => (Form::Statement, s.span()),
            LjosBindingValue::Object(object) => {
                self.object(object);
                return;
            }
            LjosBindingValue::Objects(objects) => {
                for object in objects {
                    self.object(object);
                }
                return;
            }
        };
        let last = path.last().copied().unwrap_or_default();
        let signal = handled(last);
        let text = ljos_syntax::text(self.source, span);
        let at = self.at(span.start);
        let name_at = self.origin(span.start);
        match signal {
            Some(signal) => {
                let params = self.handler_params(owner, path, &signal);
                let names: Vec<String> = params
                    .as_deref()
                    .map(|p| {
                        p.split(", ")
                            .filter(|p| !p.is_empty())
                            .filter_map(|p| p.split(':').next())
                            .map(str::to_string)
                            .collect()
                    })
                    .unwrap_or_default();
                let is_function = matches!(
                    value,
                    LjosBindingValue::Expression(
                        Expression::ArrowFunctionExpression(_) | Expression::FunctionExpression(_)
                    )
                );
                // A function names its own parameters: the signal's name is
                // then one the file reads, a property's perhaps.
                let given: &[String] = if is_function { &[] } else { &names };
                let Ok(analysis) = js::analyze(text, form, given) else {
                    return;
                };
                let function = self.fresh("h");
                // A function on a signal nothing here knows is given no type,
                // so that a parameter that says its own keeps it and one
                // that does not is told, as the checker tells it.
                let ty = params
                    .as_ref()
                    .map(|params| format!(": ({params}) => void"))
                    .unwrap_or_default();
                let signature = params.unwrap_or_else(|| "...args: readonly unknown[]".into());
                if is_function {
                    self.out
                        .line(&format!("function {function}(): void {{"), name_at);
                    self.locals(&analysis.free, span.start, &[]);
                    self.out
                        .line(&format!("    const handler{ty} = ("), name_at);
                    self.script(text, at);
                    self.out.line(");", name_at);
                    self.out.line("    void handler;", name_at);
                } else {
                    self.out.line(
                        &format!("function {function}(this: void, {signature}): void {{"),
                        name_at,
                    );
                    self.locals(&analysis.free, span.start, &names);
                    if form == Form::Expression {
                        self.out.line("    void (", name_at);
                        self.script(text, at);
                        self.out.line(");", name_at);
                    } else {
                        self.script(text, at);
                    }
                }
                self.out.line("}", name_at);
            }
            None if path == ["run"] && self.tasks.contains_key(&owner) => {
                // A Task's run is a constant, as a QML function is, so that
                // the Task's interface can be typed from it.
                let Ok(analysis) = js::analyze(text, form, &[]) else {
                    return;
                };
                let constant = self.tasks[&owner].clone();
                self.out
                    .line(&format!("const {constant} = (() => {{"), name_at);
                self.locals(&analysis.free, span.start, &[]);
                self.out.line("    return (", name_at);
                self.script(text, at);
                self.out.line(");", name_at);
                self.out.line("})();", name_at);
            }
            None => {
                let Ok(analysis) = js::analyze(text, form, &[]) else {
                    return;
                };
                let function = self.fresh("b");
                let ty = self
                    .binding_type(owner, path)
                    .map(|ty| format!(": {ty}"))
                    .unwrap_or_default();
                self.out
                    .line(&format!("function {function}(this: void){ty} {{"), name_at);
                self.locals(&analysis.free, span.start, &[]);
                if form == Form::Expression {
                    self.out.line("    return (", name_at);
                    self.script(text, at);
                    self.out.line(");", name_at);
                } else {
                    self.script(text, at);
                }
                self.out.line("}", name_at);
            }
        }
    }

    fn function(&mut self, owner: usize, function: &Function<'a>, declared: &mut Declared) {
        let Some(id) = &function.id else {
            return;
        };
        let text = ljos_syntax::text(self.source, function.span);
        let Ok(analysis) = js::analyze(text, Form::Function, &[]) else {
            return;
        };
        // A function of a Connections is held to the signal it handles, which
        // types the parameters that say no type, as a handler is. It stays a
        // function of its own type: a script may call it for what it returns.
        let name = id.name.as_str();
        let held = handled(name)
            .filter(|_| self.is_connections(owner))
            .and_then(|signal| self.handler_params(owner, &[name], &signal))
            .map(|params| format!(" satisfies ({params}) => void"))
            .unwrap_or_default();
        let constant = self.fresh("f");
        let at = self.at(function.span.start);
        let origin = self.origin(function.span.start);
        self.out
            .line(&format!("const {constant} = (() => {{"), origin);
        self.locals(&analysis.free, function.span.start, &[]);
        self.out.line("    return (", origin);
        self.script(text, at);
        self.out.line(&format!("){held};"), origin);
        self.out.line("})();", origin);
        declared.functions.push((id.name.to_string(), constant));
    }

    /// The object's interface and constant.
    fn declare(&mut self, declared: Declared) {
        let index = declared.index;
        let origin = Some(Origin {
            line: declared.at.0,
            column: declared.at.1,
            verbatim: false,
        });
        let kind = self.tree.objects[index].kind.as_ref();
        let extends = match (self.made_of(index), self.tasks.get(&index)) {
            (Some(_), Some(run)) => {
                format!("__TaskOf<__TaskArgs<typeof {run}>, __TaskValue<typeof {run}>>")
            }
            (Some(made_of), None) => made_of,
            (None, _) => "QtObject".to_string(),
        };
        // A type nothing finds, or one of the project's, which may have more
        // than its interface says.
        let open = self.made_of(index).is_none() || matches!(kind, Some(Kind::Component(_)));
        // A member the object declares again shadows the one its type has,
        // whatever that one holds (`property Card top` beside Qt's table,
        // whose `Item.top` is an anchor line): its type is the object's.
        let mut shadowed: Vec<String> = match (self.made_of(index), kind) {
            (Some(_), Some(kind)) => declared
                .properties
                .iter()
                .map(|(name, ..)| name)
                .chain(declared.signals.iter().map(|(name, ..)| name))
                .chain(declared.functions.iter().map(|(name, _)| name))
                .filter(|name| self.components.has_member(kind, name))
                .map(|name| format!("{name:?}"))
                .collect(),
            _ => Vec::new(),
        };
        // An object written in an item that keeps its children reads that one
        // as its `parent`, and a script still sets any Item there, as the
        // checker reads it: TypeScript's accessors may differ in type.
        // The getter is that object and an Item too: an object of a type
        // nothing finds is open, every member but its own `unknown`, and is
        // still an Item there.
        let parent = match (self.kept.get(&index), self.made_of(index)) {
            (Some(parent), Some(made_of))
                if !declared
                    .properties
                    .iter()
                    .any(|(name, ..)| name == "parent")
                    // A component may be built on a type nothing finds.
                    && kind.is_none_or(|kind| self.components.has_member(kind, "parent")) =>
            {
                shadowed.push(format!("{:?}", "parent"));
                // A Timer's is where it was put for good.
                let readonly = kind
                    .and_then(|kind| self.components.is_readonly(kind, "parent"))
                    .unwrap_or(false);
                Some((*parent, format!("{made_of}[\"parent\"]"), readonly))
            }
            _ => None,
        };
        let extends = components::omitting(&extends, &shadowed);
        // `row.ListView`: what a type attaches to the object, read off it.
        let extends = format!("{extends}, {}", super::dts::ATTACHING);
        self.out.line(
            &format!("interface __O{index} extends {extends} {{"),
            origin,
        );
        if open {
            self.out.line("    [member: string]: unknown;", origin);
        }
        if let Some((parent, set, readonly)) = parent {
            self.out
                .line(&format!("    get parent(): __O{parent} & {set};"), origin);
            if !readonly {
                self.out
                    .line(&format!("    set parent(value: {set});"), origin);
            }
        }
        for (name, ty, readonly, at) in &declared.properties {
            let readonly = if *readonly { "readonly " } else { "" };
            let origin = Some(Origin {
                line: at.0,
                column: at.1,
                verbatim: false,
            });
            self.out
                .line(&format!("    {readonly}{name}: {ty};"), origin);
        }
        for (name, params, at) in &declared.signals {
            let origin = Some(Origin {
                line: at.0,
                column: at.1,
                verbatim: false,
            });
            self.out
                .line(&format!("    {name}({params}): void;"), origin);
        }
        for (name, constant) in &declared.functions {
            self.out
                .line(&format!("    readonly {name}: typeof {constant};"), origin);
        }
        self.out.line("}", origin);
        self.out
            .line(&format!("declare const __o{index}: __O{index};"), origin);
    }
}

/// An object: which of the file's it is, where the file says, and what it is
/// made of.
type Held = (Option<usize>, Option<Kind<QtType>>);

/// What a name is that the model of a delegate may have a role by.
enum Given {
    /// The role, of the type written.
    Role(&'static str),
    /// What the module has by the name.
    Module,
}

/// How many aliases of aliases a group is followed through.
const ALIASES: usize = 16;

/// Whether `name` is written as a type's: `Keys`, not `area`.
fn is_type(name: &str) -> bool {
    name.starts_with(|c: char| c.is_ascii_uppercase())
}

/// The `run` a Task is written with, when it is a script.
fn task_run<'o, 'a>(object: &'o LjosObject<'a>) -> Option<&'o Expression<'a>> {
    object.members.iter().find_map(|member| match member {
        LjosMember::Binding(binding) if binding.name.as_simple() == Some("run") => {
            match &binding.value {
                LjosBindingValue::Expression(expression) => Some(expression),
                _ => None,
            }
        }
        _ => None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_message_calls_a_component_what_the_project_does() {
        let extracted = Extracted {
            components: vec!["Dial".to_owned(), "Knob".to_owned()],
            ..Extracted::default()
        };
        assert_eq!(
            extracted.said("Interface '__M1' extends '__C0', not '__M7', '__o1' or 'a__Mb'."),
            "Interface 'Knob' extends 'Dial', not '__M7', '__o1' or 'a__Mb'."
        );
    }
}
