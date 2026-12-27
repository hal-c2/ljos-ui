//! The compiler's scripts: an expression or a function body becomes a
//! function of the file's module, with its free names resolved.

use std::collections::{BTreeMap, HashMap, HashSet};

use ljos_front::{
    AnyOracle, AnyType, Special, TypeOracle,
    names::{Global, Resolution, Target},
    project::{ParamShape, Source, Written},
    scope::Declared,
    types::{Found, Kind, Origin, Types},
};
use ljos_ir::*;
use ljos_syntax::Span;

use super::{
    Compiler, HELD, Plan, SINGLETON, Slot, VALUE_AT, VALUE_HELD, VALUE_IN, VALUE_TYPES,
    VALUE_TYPES_ASSERTED, block, held, import_source, is_key_name, is_script_source, or_throw,
    read_or_throw, scripts_given, the_type, type_name, value_in,
};
use crate::{
    Code, Diagnostic,
    attached::{Attached, YIELDS_IN_CHAIN, attached_edits},
    js::{self, Form},
    oracle::Held,
};

/// How many aliases, and components built on one another, are followed
/// before a file that goes in a circle is given up on.
const ALIASES: usize = 8;
const COMPONENTS: usize = 64;

/// The type `written` in the file of `types`, where a value of it is an
/// object: none of `var`, `int`, `list<Item>` and `font`.
fn object_type(types: &Types<'_, AnyOracle>, written: &str) -> Option<Kind<AnyType>> {
    let parts: Vec<&str> = written.split('.').collect();
    if !parts.last()?.starts_with(char::is_uppercase) {
        return None;
    }
    match types.find(&parts)?.kind {
        Kind::Builtin(ty) if types.oracle.is_value(ty) => None,
        kind => Some(kind),
    }
}

/// Which of a signal's parameters, in the file of `types`, are written with
/// an object's type.
fn objects_among(types: &Types<'_, AnyOracle>, params: &[ParamShape]) -> Vec<bool> {
    let given = params.iter().map(|param| match &param.written {
        Written::Name(name) => object_type(types, name).is_some(),
        Written::Missing | Written::Other => false,
    });
    given.collect()
}

impl<'t, 'a, 'p> Compiler<'t, 'a, 'p> {
    /// Compiles a script to a function of the module. `args` are the
    /// signal's parameters; None when the signal is not known. `objects`
    /// says which of them are objects.
    pub(super) fn expr(
        &mut self,
        kind: BindingKind,
        form: Form,
        span: Span,
        args: Option<Vec<String>>,
        objects: &[bool],
        target: &str,
    ) -> ExprId {
        let id = ExprId(self.exprs.len() as u32);
        let js_fn = FnIndex(self.functions.len() as u32);
        let export = format!("f{}", js_fn.0);
        let text = ljos_syntax::text(self.source, span);
        let scope_index = self.tree.scope_at(span.start);
        let scope = self.place[scope_index];
        let source_span = self.span(span);
        let hash = u64::from_le_bytes(
            blake3::hash(text.as_bytes()).as_bytes()[..8]
                .try_into()
                .unwrap_or_default(),
        );
        let known = args.clone().unwrap_or_default();
        let header = format!(
            "// {}.qml:{}:{} {target}\n",
            self.key, source_span.line, source_span.column
        );
        // A handler that is a function declares its own parameters: a name
        // of the signal's it does not declare is the document's, as Qt has it.
        let shadowed = self.shadowed_macros(text, span.start);
        let casts = self.casts;
        let analysis =
            js::analyze_with(text, form, &known, &shadowed, casts).and_then(|analysis| {
                if kind == BindingKind::Handler && analysis.is_function_value && !known.is_empty() {
                    js::analyze_with(text, form, &[], &shadowed, casts)
                } else {
                    Ok(analysis)
                }
            });
        let (params, refs, body_args, code) = match analysis {
            Ok(analysis) => self.function(
                &export,
                text,
                span,
                form,
                kind,
                scope_index,
                &args,
                objects,
                analysis,
            ),
            Err(message) => {
                self.diagnostics.push(Diagnostic::error(
                    Code::ScriptSyntax,
                    format!("the script does not parse as JavaScript: {message}"),
                    source_span,
                ));
                let quoted = format!("{message:?}");
                let code = format!(
                    "export function {export}() {{\n  throw new SyntaxError({quoted});\n}}\n"
                );
                (Vec::new(), Vec::new(), Vec::new(), code)
            }
        };
        self.functions
            .push((JsFunction { export, expr: id }, format!("{header}{code}")));
        self.exprs.push(Binding {
            kind,
            scope,
            js_fn,
            params,
            args: body_args,
            refs,
            span: source_span,
            hash,
            tier1: None,
        });
        id
    }

    /// `Qt` in a file of Ljós's API, which has none: an error that says
    /// where `Qt.member` is now (docs/DIALECT.md §4.3.1, §5.1).
    fn qt_global(&mut self, member: Option<&str>, offset: u32) {
        let span = self.lines.span(self.source, Span::new(offset, offset + 2));
        let message = match member {
            None => {
                "`Qt` is not in a Ljós file: each of its members has a home in Ljos.Core or Ljos.Ui"
                    .to_owned()
            }
            Some(member) => match qml_compat::where_is(member) {
                qml_compat::Where::Home { text, module } => {
                    format!("`Qt.{member}` is not in a Ljós file: use `{text}` ({module})")
                }
                qml_compat::Where::Colour { text } => format!(
                    "`Qt.{member}` is not in a Ljós file: use `{text}` where it goes to a `color`"
                ),
                _ => format!(
                    "`Qt.{member}` is not in a Ljós file, and Ljós's API has no home for it yet: write the file in Qt's QML"
                ),
            },
        };
        self.diagnostics
            .push(Diagnostic::error(Code::QtGlobal, message, span));
    }

    /// The plan of a name that is a value type to the script: `Q.int` where
    /// `Q` is a module of Qt's that has it, in any file of Qt's QML, and
    /// `int` in one whose `pragma ValueTypeBehavior` says so.
    fn value_type(&self, free: &js::Free) -> Option<Plan> {
        if self.casts == js::As::Assertion {
            return None;
        }
        let types = self.value_types();
        // Several imports may share the one name.
        let through = free.chain.first().filter(|name| {
            self.types.namespaces(&free.name).any(
                |source| matches!(source, Source::Module(module) if qt_types::has_value_type(module, name)),
            )
        });
        let (name, members) = match through {
            Some(name) => (name, 1),
            // Qt 6.11: the name is the type wherever it is read, over an id
            // or a property of the name, and the property where it is
            // written.
            None if !free.written && self.is_value_type(&free.name) => (&free.name, 0),
            None => return None,
        };
        Some(Plan {
            resolved: Resolved::Global { is_qml: true },
            param: None,
            rewrite: None,
            replace: Some((format!("{types}.{name}"), members)),
        })
    }

    /// Whether `free`, taken for `resolved`, is the name of an import whose
    /// first member is the type: `L` of `L.Layout.row`.
    fn is_qualified(&self, free: &js::Free, resolved: &Resolved) -> bool {
        let ty = match resolved {
            Resolved::ContextProp {
                fallback: Some(fallback),
                ..
            } => return self.is_qualified(free, fallback),
            Resolved::Type(ty) | Resolved::Singleton(ty) | Resolved::Attached { ty, .. } => ty,
            Resolved::Enum(of) => &of.ty,
            _ => return false,
        };
        let Some(member) = free.chain.first() else {
            return false;
        };
        self.types
            .find(&[&free.name, member])
            .is_some_and(|found| self.type_ref(&found, Some(&free.name)) == *ty)
    }

    /// Whether the file's `pragma ValueTypeBehavior` makes `name`, read on
    /// its own, a value type.
    fn is_value_type(&self, name: &str) -> bool {
        self.addressable
            && self.casts != js::As::Assertion
            && ["QtQml", "QtQuick", "QtQuick.Window"]
                .iter()
                .any(|module| qt_types::has_value_type(module, name) && self.types.imports(module))
    }

    /// What a member is known to be written on: `area.border` of
    /// `area.border.width = 1`. None where it may be a value, a record of a
    /// `var` or a `rect`'s member among them, and where what it is shows only
    /// as the program runs. `free` are the script's names, which starts at
    /// `starts` in the file, and `given` the signal's parameters.
    ///
    /// In a delegate a model's role of the name comes before an id of the
    /// file's. For the write itself (`writes`) the id is taken all the same:
    /// a delegate that writes `root.current` is common, and a role named
    /// like an id, with a value whose member is written, is not. The engine
    /// still asks the model first. A variable given the id keeps its place.
    fn written_on(
        &self,
        source: &js::ValueSource,
        free: &[js::Free],
        given: &[String],
        starts: u32,
        writes: bool,
    ) -> Option<js::On> {
        let (object, member) = match source {
            js::ValueSource::Free(start) => (Span::new(*start, *start), None),
            js::ValueSource::Member { object, name, .. } => (*object, Some(name.as_str())),
            js::ValueSource::Element { .. } | js::ValueSource::Local { .. } => return None,
        };
        let base = free.iter().find(|free| free.span.start == object.start)?;
        if given.contains(&base.name) {
            return None;
        }
        let mut path: Vec<&str> = Vec::new();
        if member.is_some() && object.end != base.span.end {
            let last = base.chain_ends.iter().position(|end| *end == object.end)?;
            path.extend(base.chain.get(..=last)?.iter().map(String::as_str));
        }
        path.extend(member);
        // What the running program may have under the name comes before what
        // the file has.
        let Resolution {
            target: Some(target),
            roles,
            aimed: None,
            made_in: false,
        } = self.lookup(&base.name, starts + object.start)?
        else {
            return None;
        };
        if !(roles.is_empty() || (writes && matches!(target, Target::Id(_)))) {
            return None;
        }
        match &target {
            Target::Id(object) => self.object_at(*object, &path, 0),
            Target::Property { object, name } => {
                path.insert(0, name);
                self.object_at(*object, &path, 0)
            }
            Target::Type(found) => self.object_of_type(&found.kind, &path),
            Target::Namespace(_) => {
                let (name, rest) = path.split_first()?;
                let found = self.types.find(&[base.name.as_str(), name])?;
                self.object_of_type(&found.kind, rest)
            }
            _ => None,
        }
    }

    /// [`written_on`](Self::written_on) of `path` on what a type's name is
    /// in a script: the singleton, or what the type attaches.
    fn object_of_type(&self, kind: &Kind<AnyType>, path: &[&str]) -> Option<js::On> {
        if self.types.is_singleton(kind) {
            return self.object_in(kind, path);
        }
        let attached = self.types.oracle.attached(self.types.base(kind)?)?;
        self.object_in(&Kind::Builtin(attached), path)
    }

    /// [`written_on`](Self::written_on) of `path` on an object of the file's.
    /// `aliases` is how many were followed to it.
    fn object_at(&self, owner: usize, path: &[&str], aliases: usize) -> Option<js::On> {
        let Some((first, rest)) = path.split_first() else {
            return Some(js::On::Object);
        };
        // These take the names of another object's members.
        if self.gives_through_ids(owner) || self.tree.target(owner).is_some() {
            return None;
        }
        if let Some((to, mut through)) = self.tree.alias(owner, first) {
            through.extend(rest);
            return (aliases < ALIASES)
                .then(|| self.object_at(to, &through, aliases + 1))
                .flatten();
        }
        let object = &self.tree.objects[owner];
        match object.declared.get(*first) {
            Some(Declared::Property {
                property,
                type_name,
                ..
            }) => {
                let kind = (!property.is_list)
                    .then(|| object_type(&self.types, type_name))
                    .flatten()?;
                self.object_in(&kind, rest)
            }
            Some(_) => None,
            None => self.object_in(object.kind.as_ref()?, path),
        }
    }

    /// [`written_on`](Self::written_on) of `path` on an object of a type.
    fn object_in(&self, kind: &Kind<AnyType>, path: &[&str]) -> Option<js::On> {
        let Some((last, through)) = path.split_last() else {
            return Some(js::On::Object);
        };
        let mut kind = kind.clone();
        for name in through {
            self.member_object(&kind, name)?;
            kind = self.types.property_kind(&kind, name)?;
        }
        self.member_object(&kind, last)
    }

    /// What the property `name` of an object of `kind` holds.
    fn member_object(&self, kind: &Kind<AnyType>, name: &str) -> Option<js::On> {
        let mut at = kind.clone();
        for _ in 0..COMPONENTS {
            let key = match at {
                Kind::Builtin(ty) => return self.builtin_object(ty, name),
                Kind::Component(key) => key,
            };
            let shape = self.project.front.shape(&key)?;
            let types = Types::new(&self.project.front, self.types.oracle, &key.file);
            if let Some(declaration) = shape.properties.get(name) {
                if declaration.is_list {
                    return None;
                }
                if !declaration.is_alias() {
                    return object_type(&types, &declaration.type_name).map(|_| js::On::Object);
                }
                return match self.types.property_kind(kind, name)? {
                    Kind::Component(_) => Some(js::On::Object),
                    // It may lead to a group, which the alias does not say.
                    Kind::Builtin(ty) => (!self.types.oracle.is_value(ty)).then(|| {
                        if self.is_visual(ty) {
                            js::On::Object
                        } else {
                            js::On::Group
                        }
                    }),
                };
            }
            let root: Vec<&str> = shape.root.iter().map(String::as_str).collect();
            at = types.find(&root)?.kind;
        }
        None
    }

    fn builtin_object(&self, ty: AnyType, name: &str) -> Option<js::On> {
        let oracle = self.types.oracle;
        let property = oracle.property(ty, name)?;
        let value = property.value.filter(|&value| !oracle.is_value(value))?;
        if property.is_list || !oracle.holds_object(ty, name) {
            return None;
        }
        // The type table has a group as an object nothing else can be given
        // for.
        Some(if property.is_readonly && !self.is_visual(value) {
            js::On::Group
        } else {
            js::On::Object
        })
    }

    fn is_visual(&self, ty: AnyType) -> bool {
        let oracle = self.types.oracle;
        std::iter::successors(Some(ty), |ty| oracle.prototype(*ty))
            .any(|ty| matches!(oracle.name(ty), "Item" | "Window"))
    }

    /// Which of the arguments of the signal a handler handles are objects,
    /// as far as the types say; none where they do not.
    pub(super) fn signal_objects(&self, owner: usize, slot: &Slot, signal: &str) -> Vec<bool> {
        let types = &self.types;
        let kind = match slot {
            Slot::Own => {
                let object = if self.special(owner) == Some(Special::Connections) {
                    self.tree.target(owner)
                } else {
                    Some(owner)
                };
                let object = object.map(|object| &self.tree.objects[object]);
                match object.and_then(|object| object.declared.get(signal)) {
                    Some(Declared::Signal(params)) => return objects_among(types, params),
                    Some(_) => None,
                    None => object.and_then(|object| object.kind.clone()),
                }
            }
            Slot::Attached(parts) => {
                let parts: Vec<&str> = parts.iter().map(String::as_str).collect();
                types
                    .find(&parts)
                    .and_then(|found| types.oracle.attached(types.base(&found.kind)?))
                    .map(Kind::Builtin)
            }
            Slot::Group(path) => {
                let path: Vec<&str> = path.iter().map(String::as_str).collect();
                self.group_kind(owner, &path)
            }
        };
        kind.and_then(|kind| self.objects_given(kind, signal))
            .unwrap_or_default()
    }

    fn objects_given(&self, mut kind: Kind<AnyType>, signal: &str) -> Option<Vec<bool>> {
        for _ in 0..COMPONENTS {
            let key = match kind {
                Kind::Builtin(ty) => {
                    let written = self.types.oracle.signal_types(ty, signal)?;
                    let given = written.iter().map(|name| self.is_native_object(name, ty));
                    return Some(given.collect());
                }
                Kind::Component(key) => key,
            };
            let shape = self.project.front.shape(&key)?;
            let types = Types::new(&self.project.front, self.types.oracle, &key.file);
            if let Some(params) = shape.signals.get(signal) {
                return Some(objects_among(&types, params));
            }
            let root: Vec<&str> = shape.root.iter().map(String::as_str).collect();
            kind = types.find(&root)?.kind;
        }
        None
    }

    /// Whether what a member of the native type `from` is written with is an
    /// object: a type of its module, or a class of the table.
    fn is_native_object(&self, written: &str, from: AnyType) -> bool {
        let oracle = self.types.oracle;
        let written = written.trim_end_matches('*');
        let home = oracle.module(from);
        let mut modules = home.iter().map(String::as_str).chain(["QtQuick", "QtQml"]);
        modules
            .find_map(|module| oracle.module_type(module, written))
            .or_else(|| oracle.type_of_class(written))
            .is_some_and(|ty| {
                !oracle.is_value(ty) && oracle.name(ty).starts_with(char::is_uppercase)
            })
    }

    /// What has the value types for a script of the file.
    fn value_types(&self) -> &'static str {
        if self.assertable {
            VALUE_TYPES_ASSERTED
        } else {
            VALUE_TYPES
        }
    }

    /// The names of `Ljos.Core`'s macros that the script names where the
    /// document binds them itself: a call of one, outer or nested, is the
    /// document's, not a message or a form of the message around it, so
    /// what is inside it is read on its own.
    fn shadowed_macros(&self, text: &str, at: u32) -> Vec<&'static str> {
        if !self.types.imports(ljos_front::names::CORE) {
            return Vec::new();
        }
        crate::i18n::message::MACROS
            .iter()
            .copied()
            .filter(|name| text.contains(name))
            // Only what the document declares binds the name: a delegate's
            // model role is any name the file has not, so the macro too.
            .filter(|name| {
                matches!(
                    self.lookup(name, at),
                    Some(Resolution {
                        target: Some(
                            Target::Id(_)
                                | Target::Property { .. }
                                | Target::Type(_)
                                | Target::Namespace(_)
                                | Target::Imported { .. }
                        ),
                        ..
                    })
                )
            })
            .collect()
    }

    /// Resolves the script's free names and writes its function.
    #[allow(clippy::too_many_arguments)]
    fn function(
        &mut self,
        export: &str,
        text: &str,
        span: Span,
        form: Form,
        kind: BindingKind,
        scope: usize,
        args: &Option<Vec<String>>,
        given_objects: &[bool],
        mut analysis: js::Analysis,
    ) -> (Vec<Param>, Vec<Ref>, Vec<String>, String) {
        // A handler that is a function has the parameters it declares, which
        // are not among its free names, and none of the signal's.
        let given = args
            .as_deref()
            .filter(|_| kind != BindingKind::Handler || !analysis.is_function_value)
            .unwrap_or_default();
        let mut spelled = std::mem::take(&mut analysis.spelled);
        let keyed = std::mem::take(&mut spelled.keyed);
        spelled.objects |= !self.ljos_ui
            && keyed.iter().any(|(name, at)| {
                // A signal's parameter is a name of the script's own.
                !given.contains(name) && self.is_object(name, span.start + at)
            });
        self.spelled.extend(spelled);
        let mut params: Vec<Param> = Vec::new();
        let mut refs: Vec<Ref> = Vec::new();
        let mut edits = analysis.edits.clone();
        let (returns, returned) = if form == Form::Statement && kind == BindingKind::Property {
            js::completion_returns(text)
        } else {
            Default::default()
        };
        // A cast that is all of what is returned is inside the `return`, and
        // what else is written where a cast starts or ends is inside it.
        edits.extend(returns);
        edits.extend(analysis.casts.iter().flat_map(|cast| cast.edits(text)));
        edits.extend(returned);
        // A macro's name is two things in a delegate: a message written out
        // is the macro's, any other read the model's role first.
        let messages: HashSet<u32> = analysis
            .free
            .iter()
            .filter(|free| {
                crate::i18n::message::MACROS.contains(&free.name.as_str())
                    && self.is_written(&free.name, span.start + free.span.start)
            })
            .map(|free| free.span.start)
            .collect();
        // All that a plan is made of and one place of the script can have
        // otherwise than the next: a name is one thing where it is read and
        // may be another where it is written.
        let key = |free: &js::Free| {
            (
                free.name.clone(),
                free.chain.clone(),
                [
                    free.first_is_key,
                    free.instance_type,
                    free.written,
                    messages.contains(&free.span.start),
                ],
            )
        };
        let mut plans: HashMap<(String, Vec<String>, [bool; 4]), Plan> = HashMap::new();
        let taken =
            |made: &str| text.contains(made) || args.iter().flatten().any(|arg| arg.contains(made));
        let mut core_names: HashSet<String> = HashSet::new();
        let written: HashSet<&str> = analysis
            .free
            .iter()
            .filter(|free| free.written)
            .map(|free| free.name.as_str())
            .collect();
        // Names whose members the script writes: a value type read through
        // one has to be written back through it.
        let value_bases: HashSet<u32> = analysis
            .member_writes
            .iter()
            .filter_map(|write| match write {
                js::ValueSource::Free(start) => Some(*start),
                _ => None,
            })
            .collect();
        for free in &analysis.free {
            let offset = span.start + free.span.start;
            // A signal's parameter is a name of the script's own.
            let own = given.contains(&free.name);
            let plan = plans
                .entry(key(free))
                .or_insert_with(|| {
                    if !own && let Some(plan) = self.value_type(free) {
                        return plan;
                    }
                    let is_written = written.contains(free.name.as_str());
                    let read = Read {
                        name: &free.name,
                        offset,
                        chain: &free.chain,
                        first_ends: free.chain_ends.first().map(|end| span.start + end),
                        first_is_key: free.first_is_key,
                        is_written,
                    };
                    let plan = self.resolve(read, scope, &taken);
                    let plan = if free.instance_type {
                        the_type(plan)
                    } else {
                        plan
                    };
                    if is_written { held(plan) } else { plan }
                })
                .clone();
            if let Some(param) = &plan.param
                && !params.iter().any(|p| p.name == param.name)
            {
                for path in scripts_given(&param.arg) {
                    if !self.listed.iter().any(|(known, _)| known == path) {
                        let at = Span::new(offset, offset + free.name.len() as u32);
                        self.listed.push((path.to_owned(), at));
                    }
                }
                params.push(param.clone());
            }
            let r = Ref {
                name: free.name.clone(),
                resolved: plan.resolved.clone(),
            };
            // `typeof name` asks whether there is such a name: a file that
            // asks does without it.
            if !own && !free.asked {
                let qualified = usize::from(self.is_qualified(free, &plan.resolved));
                self.reads.push(crate::NameRead {
                    name: free.name.clone(),
                    chain: free.chain.iter().skip(qualified).take(2).cloned().collect(),
                    resolved: plan.resolved.clone(),
                    scope: self.place[scope],
                    span: self.span(Span::new(offset, offset + free.name.len() as u32)),
                });
            }
            if free.name == "qsTr" && matches!(r.resolved, Resolved::Global { .. }) {
                self.translates = true;
            }
            // `Qt.AlignLeft` resolves to the key's value, `Qt.platform` to
            // the global: neither is in a file of Ljós's API.
            if self.ljos_ui
                && free.name == "Qt"
                && matches!(r.resolved, Resolved::Global { .. } | Resolved::Enum(_))
            {
                self.qt_global(free.chain.first().map(String::as_str), offset);
            }
            // A global of a name `Ljos.Core` gives, in a file that imports
            // it, is that one: no global of QML's or JavaScript's has it.
            if matches!(r.resolved, Resolved::Global { .. })
                && ljos_front::names::CORE_GLOBALS.contains(&free.name.as_str())
                && self.types.imports(ljos_front::names::CORE)
            {
                self.cores.insert(free.name.clone());
                core_names.insert(free.name.clone());
            }
            if let Some((text, _)) = &plan.replace
                && let Some(core) = text.strip_prefix(QUALIFIED_CORE)
            {
                self.qualified_cores.insert(core.to_string());
            }
            self.qt_behind |= !self.ljos_ui
                && matches!(&plan.param, Some(param) if matches!(param.arg, Arg::Types { .. }))
                && matches!(&r.resolved, Resolved::ImportNs(source) if source.has_qt_object());
            // `url(…)` in a delegate: a model's role of the name comes
            // first, as for any name of `Ljos.Core`'s, but `url` resolves
            // against this file, so no global the running program has is
            // it. Without a role it is the file's own helper.
            if free.name == "url"
                && !free.written
                && plan.param.as_ref().is_some_and(|param| {
                    param.name == "url"
                        && matches!(
                            &param.arg,
                            Arg::Context { fallback: Some(f), .. } if matches!(&**f, Arg::Core(_))
                        )
                })
            {
                self.qualified_cores.insert("url".to_string());
                let read = format!("(url ?? {QUALIFIED_CORE}url)");
                edits.push(js::Edit {
                    span: free.span,
                    text: if free.shorthand {
                        format!("url: {read}")
                    } else {
                        read
                    },
                });
            }
            if !refs.contains(&r) {
                refs.push(r);
            }
            let value_base = value_bases.contains(&free.span.start);
            if free.changed && !own && plan.replace.is_none() && self.is_value_type(&free.name) {
                // Qt 6.11: `size += 1` adds to the type and writes the
                // property. It starts with `new` so that no line before it
                // without a semicolon goes on into it.
                let name = &free.name;
                let types = self.value_types();
                let to = match &plan.rewrite {
                    Some(through) => format!("{through}.{name}"),
                    None => name.clone(),
                };
                edits.push(js::Edit {
                    span: free.span,
                    text: format!(
                        "new class {{ get v() {{ return {types}.{name} }} set v($v) {{ {to} = $v }} }}().v"
                    ),
                });
            } else if let Some(through) = &plan.rewrite {
                let text = if free.shorthand {
                    format!("{0}: {through}.{0}", free.name)
                } else if value_base {
                    let base = js::ValueSource::Free(free.span.start);
                    let on = self.written_on(&base, &analysis.free, given, span.start, true);
                    format!("{VALUE_AT}({through}, {:?}{})", free.name, js::On::mark(on))
                } else {
                    format!("{through}.{}", free.name)
                };
                edits.push(js::Edit {
                    span: free.span,
                    text,
                });
            } else if value_base
                && plan.replace.is_none()
                && plan.param.as_ref().is_some_and(|param| {
                    param.name == free.name
                        && matches!(
                            param.arg,
                            Arg::Context { .. } | Arg::Dynamic(_) | Arg::MadeIn { .. }
                        )
                })
            {
                // The name reached the function by value: it is a variable
                // of the function's like any other.
                let unknown = plan
                    .param
                    .as_ref()
                    .is_some_and(|param| matches!(param.arg, Arg::Dynamic(_)));
                let text = if unknown {
                    let name = &free.name;
                    format!("{VALUE_IN}({}, ($v) => {name} = $v)", read_or_throw(name))
                } else {
                    let base = js::ValueSource::Free(free.span.start);
                    let on = self.written_on(&base, &analysis.free, given, span.start, true);
                    value_in(&free.name, on)
                };
                edits.push(js::Edit {
                    span: free.span,
                    text,
                });
            } else if plan.replace.is_none()
                && plan.param.as_ref().is_some_and(|param| {
                    param.name == free.name && matches!(param.arg, Arg::Dynamic(_))
                })
            {
                // Nothing in sight has the name. Where the running program
                // has none either, reading it throws.
                edits.push(js::Edit {
                    span: free.span,
                    text: or_throw(free),
                });
            }
            if let Some((text, members)) = &plan.replace {
                let end = match members.checked_sub(1) {
                    Some(last) => free.chain_ends.get(last).copied(),
                    None => Some(free.span.end),
                };
                if let Some(end) = end {
                    // `{ Theme }` is `{ Theme: Theme }`.
                    let text = if free.shorthand {
                        format!("{}: {text}", free.name)
                    } else {
                        text.clone()
                    };
                    edits.push(js::Edit {
                        span: Span::new(free.span.start, end),
                        text,
                    });
                }
            }
        }
        // `const p = a.b` of a `p` whose members are written: the variable
        // keeps where its value was read from beside it, unless an edit
        // already made runs across where the place is cut. One given an
        // object keeps none: the object is what its members are written on.
        let mut placed: HashSet<u32> = HashSet::new();
        let mut objects: HashSet<u32> = analysis
            .typed
            .iter()
            .filter(|typed| match &typed.by {
                js::TypedBy::Name(name) => object_type(&self.types, name).is_some(),
                js::TypedBy::Argument(at) => given_objects.get(*at) == Some(&true),
            })
            .map(|typed| typed.symbol)
            .collect();
        for place in &analysis.places {
            let holds_an_object = match &place.source {
                _ if objects.contains(&place.symbol) => true,
                js::ValueSource::Local { symbol, .. } => objects.contains(symbol),
                source => {
                    self.written_on(source, &analysis.free, given, span.start, false)
                        == Some(js::On::Object)
                }
            };
            if holds_an_object {
                objects.insert(place.symbol);
                continue;
            }
            // A name read through the object that has it; one the engine
            // passes in by value has no place to go back to.
            let through = |start: u32| {
                let free = analysis.free.iter().find(|free| free.span.start == start)?;
                let plan = plans.get(&key(free))?;
                plan.replace.is_none().then_some(())?;
                Some((free.span, plan.rewrite.clone()?, free.name.clone()))
            };
            if place.keep(text, &mut edits, &placed, through) {
                placed.insert(place.symbol);
            }
        }
        // Before the edits for attached objects: where both start at the same
        // place, this one is the outer call.
        for write in &analysis.member_writes {
            match write {
                js::ValueSource::Member { .. } | js::ValueSource::Element { .. } => {
                    let on = self.written_on(write, &analysis.free, given, span.start, true);
                    edits.extend(write.edits(text, on));
                }
                js::ValueSource::Local { symbol, .. } if objects.contains(symbol) => {}
                js::ValueSource::Local { span, name, symbol } => edits.push(js::Edit {
                    span: *span,
                    text: if placed.contains(symbol) {
                        format!("{VALUE_HELD}({name}, {name}{HELD}, ($v) => {name} = $v)")
                    } else {
                        value_in(name, None)
                    },
                }),
                js::ValueSource::Free(_) => {}
            }
        }
        // Which members are read as attached objects, settled before any is
        // rewritten: a chain's rest ends only where one of these wraps it,
        // never at a member named like a type that stays a plain read
        // (`parent?.Keys.forwardTo.Foo.x`).
        let attached: Vec<Attached> = analysis
            .type_members
            .iter()
            .filter_map(|member| {
                // `Text.AlignLeft`, `Controls.Button`: a name that is a type
                // or a module has no object a type could have attached to.
                let named = member.base.is_some_and(|start| {
                    analysis
                        .free
                        .iter()
                        .filter(|free| free.span.start == start)
                        .filter_map(|free| plans.get(&key(free)))
                        .any(|plan| {
                            matches!(
                                plan.resolved,
                                Resolved::ImportNs(_)
                                    | Resolved::Type(_)
                                    | Resolved::Enum(_)
                                    | Resolved::Attached { .. }
                                    | Resolved::Global { .. }
                            )
                        })
                });
                if named {
                    return None;
                }
                // `item.L.Layout`: the type is named through a namespace,
                // and what it attached to is `item`.
                let through = member
                    .through
                    .as_ref()
                    .and_then(|(ns, object)| Some((self.attaches(&[ns, &member.name])?, *object)));
                let (type_name, object) =
                    through.or_else(|| Some((self.attaches(&[&member.name])?, member.object)))?;
                Some((member, type_name, object))
            })
            .collect();
        for (member, (module, name), _) in &attached {
            let at = span.start + member.starts;
            self.reads.push(crate::NameRead {
                name: member.name.clone(),
                chain: member.tail.clone(),
                resolved: Resolved::Attached {
                    ty: TypeRef::Native {
                        module: module.clone(),
                        name: name.clone(),
                    },
                    member: member.tail.first().cloned().unwrap_or_default(),
                },
                scope: self.place[scope],
                span: self.span(Span::new(at, at + member.name.len() as u32)),
            });
        }
        let (made, yields) = attached_edits(&analysis, &attached);
        edits.extend(made);
        for at in yields {
            let at = span.start + at;
            self.diagnostics.push(Diagnostic::error(
                Code::Semantic,
                YIELDS_IN_CHAIN.to_owned(),
                self.span(Span::new(at, at + 5)),
            ));
        }
        // A handler that is a function takes the signal's arguments as its
        // own parameters: the wrapper's are not in its scope at run time.
        let injected = !(kind == BindingKind::Handler && analysis.is_function_value);
        for local in analysis.locals.iter().filter(|_| injected) {
            refs.push(Ref {
                name: local.clone(),
                resolved: Resolved::Local,
            });
        }
        for call in &analysis.calls {
            if let Some((translatable, _)) = self.translatable(&call.callee, &call.args) {
                self.translations.push(translatable);
            }
        }
        let mut signature: Vec<String> = params.iter().map(|p| p.name.clone()).collect();
        // A method is the exported function itself where it can be: a
        // function applied would be made anew, with a list of the
        // arguments, on every call.
        let flat = (form == Form::Function)
            .then_some(analysis.flat.as_ref())
            .flatten()
            .filter(|flat| !flat.names.iter().any(|name| signature.contains(name)));
        if let Some(flat) = flat {
            edits.push(js::Edit {
                span: flat.head,
                text: String::new(),
            });
        }
        self.lower_messages(span, &analysis.messages, &core_names, &mut edits);
        let body = js::apply(text, &edits);
        let close = if body.contains("//") { "\n  " } else { "" };
        let wrapped = args.is_none() || analysis.uses_arguments;
        let known = args.clone().unwrap_or_default();
        let (body_args, code) = match form {
            Form::Function if flat.is_some() => {
                let between = if signature.is_empty() || analysis.function_params.is_empty() {
                    ""
                } else {
                    ", "
                };
                let code = format!(
                    "export function {export}({}{between}{body}\n",
                    signature.join(", ")
                );
                (analysis.function_params.clone(), code)
            }
            Form::Function => {
                signature.push("...$args".into());
                let code = format!(
                    "export function {export}({}) {{\n  return ({body}{close}).apply(this, $args);\n}}\n",
                    signature.join(", ")
                );
                (analysis.function_params.clone(), code)
            }
            Form::Expression if kind == BindingKind::Handler && analysis.is_function_value => {
                signature.push("...$args".into());
                let code = format!(
                    "export function {export}({}) {{\n  return ({body}{close}).apply(this, $args);\n}}\n",
                    signature.join(", ")
                );
                (known, code)
            }
            _ if wrapped => {
                signature.push("...$args".into());
                let inner = match form {
                    Form::Expression => format!(
                        "function ({}) {{ return ({body}{close}); }}",
                        known.join(", ")
                    ),
                    _ => format!("function ({}) {}", known.join(", "), block(&body)),
                };
                let code = format!(
                    "export function {export}({}) {{\n  return ({inner}).apply(this, $args);\n}}\n",
                    signature.join(", ")
                );
                (known, code)
            }
            Form::Expression => {
                signature.extend(known.iter().cloned());
                let code = format!(
                    "export function {export}({}) {{\n  return ({body}{close});\n}}\n",
                    signature.join(", ")
                );
                (known, code)
            }
            Form::Statement => {
                signature.extend(known.iter().cloned());
                let code = format!(
                    "export function {export}({}) {}\n",
                    signature.join(", "),
                    block(&body)
                );
                (known, code)
            }
        };
        (params, refs, body_args, code)
    }

    /// What a free name is, and how the function gets it. `taken` is true
    /// of a name the script may bind itself, which a name made for it
    /// avoids.
    fn resolve(&mut self, read: Read<'_>, scope: usize, taken: &dyn Fn(&str) -> bool) -> Plan {
        let Read {
            name,
            offset,
            chain,
            first_ends,
            first_is_key,
            is_written,
        } = read;
        let context = self.tree.objects[self.tree.object_at(offset)].context;
        let Some(mut resolution) = self.lookup(name, offset) else {
            if self.project.dynamic_names().contains(name) {
                return made_where(name);
            }
            if self.warned.insert(name.to_string()) {
                let span = self.span(Span::new(offset, offset + name.len() as u32));
                self.diagnostics.push(Diagnostic::warning(
                    Code::UnresolvedName,
                    format!(
                        "`{name}` is not a name in sight: it is looked up when the program runs"
                    ),
                    span,
                ));
            }
            return Plan {
                resolved: Resolved::Unknown,
                param: Some(Param {
                    name: name.to_string(),
                    arg: Arg::Dynamic(name.to_string()),
                }),
                rewrite: None,
                replace: None,
            };
        };
        // A key read off a script's name is an export of the module's.
        let chain: &[String] = match &resolution.target {
            Some(Target::Namespace(source)) if first_is_key && is_script_source(source) => &[],
            _ => chain,
        };
        match &resolution.target {
            Some(Target::Type(found)) => self.check_type_member(name, found, chain, offset),
            // Only an id that is surely the object: a PropertyChanges' target,
            // a model's role or the id where an inline component is made may
            // be what the name is instead, which only the running program knows.
            Some(Target::Id(object))
                if resolution.aimed.is_none()
                    && resolution.roles.is_empty()
                    && !resolution.made_in =>
            {
                self.check_id_member(name, *object, chain, offset)
            }
            _ => {}
        }
        // `H.SceneGizmo.Mode`: a type read through its module's qualifier
        // that stands in is told where it is read, as one read bare is.
        if let Some(Target::Namespace(_)) = &resolution.target
            && let Some(ty) = chain.first().filter(|ty| is_key_name(ty))
            && let Some(Found {
                origin: Origin::StandIn(uri),
                ..
            }) = self.types.find(&[name, ty.as_str()])
        {
            let span = Span::new(offset, first_ends.unwrap_or(offset + name.len() as u32));
            self.stood_in_at(&[name, ty.as_str()], &uri, span);
        }
        // DECISION: in a file of Ljós's own API `Map` is JavaScript's,
        // whatever the project names a file: what `new Map()` means is not
        // to change with a file put beside this one. In a `.qml` file the
        // project's comes first, as in Qt.
        if let Some(Target::Global(_)) = &resolution.target
            && self.types.is_projects_own(name)
            && self.warned.insert(format!("global:{name}"))
        {
            let span = self.span(Span::new(offset, offset + name.len() as u32));
            self.diagnostics.push(Diagnostic::warning(
                Code::GlobalShadow,
                format!(
                    "`{name}` is the global `{name}` here, not the project's: rename the \
                     project's, or read it through the name of an import"
                ),
                span,
            ));
        }
        // A role of the delegate's model was the only guess left for a name
        // nothing in sight has. Where a component of the project has the name
        // the running program may find it where the component is made (an
        // inline component's delegate reading an id of the file that made
        // it), after the model.
        let mut made = None;
        if resolution.aimed.is_none()
            && let Some(Target::Context { context, .. }) = resolution.target
            && !ljos_front::names::GIVEN.contains(&name)
            && self.project.dynamic_names().contains(name)
        {
            resolution.roles.push(context);
            resolution.target = None;
            made = Some(made_where(name));
        }
        let base = resolution
            .target
            .as_ref()
            .map(|target| self.target(name, target, chain, scope, context))
            .or(made);
        let core = matches!(resolution.target, Some(Target::Global(Global::Core)));
        if resolution.made_in {
            // Qt reads the id, else the component's own property as it is
            // when read, and assigns the property, in the same function: a
            // read after `this.label = …` sees what was written. That write
            // is not of the free name, so a name only read takes this plan
            // too: the one below reads the property once, as the function
            // is entered.
            if resolution.aimed.is_none()
                && let Some(plan) = base
                    .as_ref()
                    .and_then(|base| made_in_written(name, base, taken))
            {
                return plan;
            }
            if !is_written {
                let mut fallback = fallback_of(name, base.as_ref(), core);
                // Qt 6.12 reads the target of a PropertyChanges after the id
                // where the component is made and before what the component
                // has itself.
                if resolution.aimed.is_some() {
                    fallback = Some(Box::new(Arg::Context {
                        component: None,
                        name: name.to_string(),
                        fallback,
                    }));
                }
                // With no property of its own of the name, qml6 6.12 goes on
                // to the ids and members around, those of the file that uses
                // this one too.
                let fallback = fallback.or_else(|| Some(Box::new(Arg::Dynamic(name.to_string()))));
                return made_in(name, base, fallback);
            }
        }
        let role = resolution.roles.first().copied();
        if role.is_none()
            && resolution.aimed.is_none()
            && let Some(base) = base
        {
            return base;
        }
        // The running program may have the name first: a role of the model,
        // or what the target of a PropertyChanges has.
        let component = role.map(|c| CompIdx(c as u32));
        let fallback_arg = fallback_of(name, base.as_ref(), core);
        Plan {
            resolved: Resolved::ContextProp {
                component,
                fallback: base.map(|base| Box::new(base.resolved)),
            },
            param: Some(Param {
                name: name.to_string(),
                arg: Arg::Context {
                    component,
                    name: name.to_string(),
                    fallback: fallback_arg,
                },
            }),
            rewrite: None,
            replace: None,
        }
    }

    fn target(
        &self,
        name: &str,
        target: &Target<AnyType>,
        chain: &[String],
        scope: usize,
        context: usize,
    ) -> Plan {
        let as_is = |arg: Arg| {
            Some(Param {
                name: name.to_string(),
                arg,
            })
        };
        match target {
            Target::Id(object) => {
                let at = self.place[*object];
                let resolved = if self.tree.objects[*object].context == context {
                    Resolved::Id(at)
                } else {
                    Resolved::OuterId(at)
                };
                Plan {
                    resolved,
                    param: as_is(Arg::Object(at)),
                    rewrite: None,
                    replace: None,
                }
            }
            Target::Property { object, .. } => {
                let at = self.place[*object];
                let root = self.tree.contexts[context].root;
                let (resolved, through) = if *object == scope {
                    (Resolved::ScopeProp, "$scope".to_string())
                } else if *object == root {
                    (Resolved::RootProp, "$root".to_string())
                } else {
                    (
                        Resolved::OuterProp(at),
                        format!("$c{}o{}", at.component.0, at.object.0),
                    )
                };
                Plan {
                    resolved,
                    param: Some(Param {
                        name: through.clone(),
                        arg: Arg::Object(at),
                    }),
                    rewrite: Some(through),
                    replace: None,
                }
            }
            Target::Context { context, .. } => {
                let component = Some(CompIdx(*context as u32));
                Plan {
                    resolved: Resolved::ContextProp {
                        component,
                        fallback: None,
                    },
                    param: as_is(Arg::Context {
                        component,
                        name: name.to_string(),
                        fallback: None,
                    }),
                    rewrite: None,
                    replace: None,
                }
            }
            Target::Type(found) => self.type_plan(name, found, None, chain, scope),
            Target::Namespace(source) => {
                // `LjosCore.rgba(…)`: what the module gives, read through
                // the name a file imports it under, is what it gives bare.
                // A file whose own name hides the bare one reaches it so.
                if matches!(source, ljos_front::project::Source::Module(uri) if uri == ljos_front::names::CORE)
                    && let Some(member) = chain.first().filter(|m| qualified_core(m))
                {
                    return Plan {
                        resolved: Resolved::Global { is_qml: true },
                        param: None,
                        rewrite: None,
                        replace: Some((format!("{QUALIFIED_CORE}{member}"), 1)),
                    };
                }
                let source = import_source(source);
                // `Q.Qt` after `import QtQuick as Q` is the file's `Qt`. A
                // file of Ljós's API has none to name.
                if !self.ljos_ui
                    && source.has_qt_object()
                    && chain.first().is_some_and(|member| member == "Qt")
                {
                    return Plan {
                        resolved: Resolved::Global { is_qml: true },
                        param: None,
                        rewrite: None,
                        replace: Some(("Qt".to_string(), 1)),
                    };
                }
                // `S.Prices.label(5)`: a script the module's `qmldir` lists
                // is one object, as an import of its file would name it.
                if let Some(member) = chain.first()
                    && let Some(path) = self.listed_script(name, member)
                {
                    let through = format!("$l_{name}_{member}");
                    let source = ImportSource::Path(path);
                    return Plan {
                        resolved: Resolved::ImportNs(source.clone()),
                        param: Some(Param {
                            name: through.clone(),
                            arg: Arg::Namespace {
                                alias: format!("{name}.{member}"),
                                source,
                            },
                        }),
                        rewrite: None,
                        replace: Some((through, 1)),
                    };
                }
                // `S.Theme.accent`: the script reads a type of the module,
                // which is what the reference is, through the namespace.
                let through = chain
                    .first()
                    .filter(|ty| is_key_name(ty))
                    .and_then(|ty| Some((self.types.find(&[name, ty.as_str()])?, &chain[1..])))
                    .map(|(found, rest)| self.type_plan(name, &found, Some(name), rest, scope));
                // `L.Layout.row`: what the type attached is all the script
                // needs, where the namespace alone is nothing to it.
                if let Some(plan) = &through
                    && plan.replace.is_some()
                {
                    return plan.clone();
                }
                // `Q[type]`, `const { ListView } = Q`, `Q` handed on: which
                // of the import's types is read is known only as it runs,
                // so the script is given them all. A script has no types.
                if chain.is_empty()
                    && !matches!(&source, ImportSource::Path(path) if ljos_front::project::is_script(path))
                {
                    return Plan {
                        resolved: Resolved::ImportNs(source),
                        param: Some(Param {
                            name: format!("$n_{name}"),
                            arg: Arg::Types {
                                alias: name.to_string(),
                                object: self.place[scope],
                                types: self.named_types(name),
                                scripts: self.named_scripts(name),
                            },
                        }),
                        rewrite: None,
                        replace: Some((format!("$n_{name}"), 0)),
                    };
                }
                Plan {
                    resolved: through
                        .map_or_else(|| Resolved::ImportNs(source.clone()), |plan| plan.resolved),
                    param: as_is(Arg::Namespace {
                        alias: name.to_string(),
                        source,
                    }),
                    rewrite: None,
                    replace: None,
                }
            }
            // `count` of `import { count } from "./logic.lts"` is read off
            // the script, as `Logic.count` of `import * as Logic` is: the
            // script is the one object every importer shares.
            Target::Imported {
                specifier,
                name: imported,
            } => {
                let through = self.import_param(specifier);
                let source = ImportSource::Path(specifier.clone());
                Plan {
                    resolved: Resolved::ImportNs(source.clone()),
                    param: Some(Param {
                        name: through.clone(),
                        arg: Arg::Namespace {
                            alias: through.clone(),
                            source,
                        },
                    }),
                    rewrite: None,
                    replace: Some((format!("{through}.{imported}"), 0)),
                }
            }
            Target::Global(global) => {
                if name == "Qt"
                    && let Some(value) = self.qt_key(chain)
                {
                    return Plan {
                        resolved: Resolved::Enum(value),
                        param: None,
                        rewrite: None,
                        replace: None,
                    };
                }
                Plan {
                    resolved: Resolved::Global {
                        is_qml: *global != Global::Js,
                    },
                    param: None,
                    rewrite: None,
                    replace: None,
                }
            }
        }
    }

    /// The key of `Qt` a script reads by `chain`: `Qt.AlignLeft`, or
    /// `Qt.ColorScheme.Dark`.
    fn qt_key(&self, chain: &[String]) -> Option<EnumRef> {
        match chain {
            [scope, key, ..]
                if ljos_ir::QT_SCOPED_ENUMS.contains(&scope.as_str()) && is_key_name(key) =>
            {
                self.qt_enum(Some(scope), key)
            }
            [key, ..] if is_key_name(key) => self.qt_enum(None, key),
            _ => None,
        }
    }

    /// The types the file has behind the import name `alias`, each with
    /// what its name alone gives a script ([`type_plan`](Self::type_plan)).
    pub(super) fn named_types(&self, alias: &str) -> Vec<NamedType> {
        // Qt's table has `Qt` as a singleton of QtQml. It is an object each
        // file has of its own, which the running program gives past these.
        let behind = self.types.types_behind(alias).into_iter();
        behind
            .filter(|(_, found)| !matches!(found.kind, Kind::Builtin(ty) if Some(ty) == self.qt))
            .map(|(name, found)| self.named_type(name, &found, Some(alias)))
            .collect()
    }

    /// The way from the file to the script a `qmldir` lists as `name`
    /// behind the import name `alias`.
    pub(super) fn listed_script(&self, alias: &str, name: &str) -> Option<String> {
        let key = self.types.listed_script(Some(alias), name)?;
        Some(ljos_front::project::relative(self.key, key))
    }

    /// The scripts the file has behind the import name `alias`, each by the
    /// name its `qmldir` lists it under.
    pub(super) fn named_scripts(&self, alias: &str) -> Vec<NamedScript> {
        let behind = self.types.scripts_behind(alias).into_iter();
        behind
            .map(|(name, key)| NamedScript {
                name,
                path: ljos_front::project::relative(self.key, key),
            })
            .collect()
    }

    /// The type `found` is, behind the import name `alias`, as a script
    /// has it that comes to it by `name`.
    fn named_type(&self, name: String, found: &Found<AnyType>, alias: Option<&str>) -> NamedType {
        let attaches = || {
            let base = self.types.base(&found.kind)?;
            self.types.oracle.attached(base)
        };
        let kind = if self.types.is_singleton(&found.kind) {
            NamedTypeKind::Singleton
        } else if attaches().is_some() {
            NamedTypeKind::Attached
        } else {
            NamedTypeKind::Type
        };
        NamedType {
            name,
            ty: self.type_ref(found, alias),
            kind,
        }
    }

    /// The types in scope the file's scripts may read off an object
    /// ([`CompiledFile::named`]): of those `spelled`, the project's, and the
    /// native ones a script reads by name, so that a program built without
    /// the types it does not use keeps them.
    ///
    /// DECISION: a text (`"Panel"`) counts where a script of the file reads
    /// by a key it works out, and only a component's: a native type of the
    /// name is found as the program runs, and `ljos build` asks which it
    /// needs across all of the program's files.
    ///
    /// DECISION: where such a key reads what the file says is an object
    /// (`item[key]` of an `id`), it may name any component in scope, and all
    /// are written down. Of anything else read so (`map[key]` of a `var`, a
    /// parameter) none is: that is nearly always data, and every file with
    /// one would keep every component it can name in a build cut down to
    /// what the program uses. The engine warns where it was an object after
    /// all.
    pub(super) fn named_in_scope(&self, spelled: &js::Spelled, aliases: &[&str]) -> Vec<NamedType> {
        let texts = spelled.text.iter().filter(|_| spelled.by_key);
        let names: BTreeMap<&str, bool> = texts
            .map(|name| (name.as_str(), false))
            .chain(spelled.read.iter().map(|name| (name.as_str(), true)))
            .collect();
        let mut named: Vec<NamedType> = names
            .iter()
            .filter_map(|(name, is_read)| self.spelled_type(None, name, *is_read))
            .collect();
        let every = |alias: Option<&str>| {
            let names = self.types.project_type_names(alias);
            let types = names.iter();
            types
                .filter_map(|name| self.spelled_type(alias, name, false))
                .collect::<Vec<_>>()
        };
        if spelled.objects {
            named.extend(every(None));
        }
        for alias in aliases {
            // `item[key][name]`, `item.C[name]`.
            if spelled.objects || spelled.keyed_members.contains(*alias) {
                named.extend(every(Some(*alias)));
            }
            // `item.C.Button`: both are written.
            let Some(alias_is_read) = names.get(alias) else {
                continue;
            };
            named.extend(names.iter().filter_map(|(name, is_read)| {
                self.spelled_type(Some(alias), name, *is_read && *alias_is_read)
            }));
        }
        named.sort_by(|a, b| a.name.cmp(&b.name));
        named.dedup_by(|a, b| a.name == b.name);
        named
    }

    /// Whether `name`, read at `offset`, is an object as far as the file
    /// says: an `id`, or a property of an object type (`parent`, `property
    /// Item target`).
    fn is_object(&self, name: &str, offset: u32) -> bool {
        match self.lookup(name, offset).and_then(|found| found.target) {
            Some(Target::Id(_)) => true,
            Some(Target::Property { object, name }) => matches!(
                self.held_kind(object, &Slot::Own, &name),
                Some(Held::Object(_))
            ),
            _ => false,
        }
    }

    fn spelled_type(&self, alias: Option<&str>, name: &str, is_read: bool) -> Option<NamedType> {
        let (written, found) = match alias {
            Some(alias) => (format!("{alias}.{name}"), self.types.find(&[alias, name])?),
            None => (name.to_owned(), self.types.find(&[name])?),
        };
        if matches!(found.origin, Origin::StandIn(_)) {
            return None;
        }
        let named = self.named_type(written, &found, alias);
        let is_listed = match &found.kind {
            // Qt 6.12.1: a file's own name is not in its scope.
            Kind::Component(key) => key.inline.is_some() || key.file != self.key,
            Kind::Builtin(ty) => {
                // What attaches to an object is read as that by the
                // compiler, which notes the type there.
                is_read
                    && Some(*ty) != self.qt
                    && (alias.is_some() || named.kind != NamedTypeKind::Attached)
            }
        };
        is_listed.then_some(named)
    }

    /// The parameter a script the file imports names from by `specifier`
    /// is given under: one per script, whichever names are read off it.
    fn import_param(&self, specifier: &str) -> String {
        let index = self
            .project
            .front
            .summary(self.key)
            .and_then(|summary| {
                summary
                    .module_imports
                    .iter()
                    .position(|import| import.specifier == specifier)
            })
            .unwrap_or(0);
        // A binding's own `$import0` would hide the script's.
        format!("{}import{index}", "$".repeat(self.dollars))
    }

    /// The module and name of the type `path` names in this file (`Layout`,
    /// or `L.Layout` through a namespace), when it is one that attaches an
    /// object to others.
    pub(super) fn attaches(&self, path: &[&str]) -> Option<(String, String)> {
        let found = self.types.find(path)?;
        let base = self.types.base(&found.kind)?;
        self.types.oracle.attached(base)?;
        match self.type_ref(&found, None) {
            TypeRef::Native { module, name } => Some((module, name)),
            _ => None,
        }
    }

    /// A type named in a script: what of it the script reads. `scope` is
    /// the object the script is written in.
    fn type_plan(
        &self,
        name: &str,
        found: &Found<AnyType>,
        qualifier: Option<&str>,
        chain: &[String],
        scope: usize,
    ) -> Plan {
        let ty = self.type_ref(found, qualifier);
        let kind = &found.kind;
        // Through a namespace the name the script has is the namespace's,
        // and every type of it is read by that one name: each gets a
        // parameter of its own, written where `Alias.Type` was.
        let through = |prefix: &str| match qualifier {
            Some(qualifier) => format!("${prefix}_{qualifier}_{}", type_name(&ty)),
            None => format!("${prefix}_{name}"),
        };
        let qualified = qualifier.map(|_| through("t"));
        let param = |arg: Arg| {
            Some(Param {
                name: qualified.clone().unwrap_or_else(|| name.to_string()),
                arg,
            })
        };
        let replace = || qualified.clone().map(|through| (through, 1));
        let enumeration = |scope: Option<&str>, key: &str| Plan {
            resolved: Resolved::Enum(EnumRef {
                ty: ty.clone(),
                scope: scope.map(str::to_string),
                key: key.to_string(),
                value: self.enum_value(kind, scope, key),
            }),
            param: param(Arg::Type(ty.clone())),
            rewrite: None,
            replace: replace(),
        };
        if let Some(first) = chain.first() {
            match self.types.declared_enum(kind, first) {
                Some(false) => return enumeration(None, first),
                Some(true) => {
                    if let Some(key) = chain.get(1)
                        && self.types.is_key(kind, Some(first), key)
                    {
                        return enumeration(Some(first), key);
                    }
                }
                None => {}
            }
        }
        if self.types.is_singleton(kind) {
            // The object is made when the script first comes to the name,
            // not when the function is called: a branch not taken leaves it
            // unmade. So the function is given what stands for it, and asks
            // for the object where the name was.
            let through = through("s");
            return Plan {
                resolved: Resolved::Singleton(ty.clone()),
                param: Some(Param {
                    name: through.clone(),
                    arg: Arg::Singleton(ty),
                }),
                rewrite: None,
                replace: Some((
                    format!("{SINGLETON}({through})"),
                    usize::from(qualifier.is_some()),
                )),
            };
        }
        let attaches = self
            .types
            .base(kind)
            .and_then(|base| self.types.oracle.attached(base))
            .is_some();
        // The name alone, as a value (`target: Component`), is what the type
        // attached to the scope object too, as in Qt; its member is "".
        let member = match chain.first() {
            Some(member) if member.starts_with(|c: char| c.is_ascii_lowercase()) => {
                Some(member.as_str())
            }
            None => Some(""),
            Some(_) => None,
        };
        match member {
            // What the type has of its own (`Component.load`) is read off
            // the type, as the checker types it. A file of Qt's QML has
            // `Qt` for it, and reads the member off what the type attached,
            // as Qt does.
            Some(member)
                if attaches
                    && !(self.ljos_ui
                        && super::statics::has_static(self.types.oracle, kind, member)) =>
            {
                // Its own parameter: the type's name may also be read for an
                // enum in the same script (`Accessible.Button`), and that is
                // the type, not what it attached.
                let through = through("a");
                Plan {
                    resolved: Resolved::Attached {
                        ty: ty.clone(),
                        member: member.to_string(),
                    },
                    param: Some(Param {
                        name: through.clone(),
                        arg: Arg::Attached {
                            ty,
                            object: self.place[scope],
                        },
                    }),
                    rewrite: None,
                    replace: Some((through, usize::from(qualifier.is_some()))),
                }
            }
            _ => Plan {
                resolved: Resolved::Type(ty.clone()),
                param: param(Arg::Type(ty)),
                rewrite: None,
                replace: replace(),
            },
        }
    }
}

/// A free name as a script reads it.
struct Read<'n> {
    name: &'n str,
    /// Where the name starts in the file.
    offset: u32,
    /// The members read off it.
    chain: &'n [String],
    /// Where the first of them ends in the file.
    first_ends: Option<u32>,
    /// The first of them is written as a key.
    first_is_key: bool,
    /// The script assigns to the name.
    is_written: bool,
}

impl Compiler<'_, '_, '_> {
    /// Writes each call of a message macro of `Ljos.Core`'s as the call of
    /// the runtime's that gives its text, or says why it cannot be.
    fn lower_messages(
        &mut self,
        span: Span,
        messages: &[js::MessageSite],
        core_names: &HashSet<String>,
        edits: &mut Vec<js::Edit>,
    ) {
        use crate::i18n::message::MessageErrorKind;
        for site in messages
            .iter()
            .filter(|site| core_names.contains(&site.callee))
        {
            match &site.message {
                Err(error) => {
                    let code = match error.kind {
                        MessageErrorKind::Literal => Code::I18nLiteral,
                        MessageErrorKind::Other => Code::I18nOther,
                        MessageErrorKind::Shape => Code::Semantic,
                    };
                    self.diagnostics.push(Diagnostic::error(
                        code,
                        error.message.clone(),
                        self.span(Span::new(
                            span.start + error.span.start,
                            span.start + error.span.end,
                        )),
                    ));
                }
                Ok(call) => {
                    if let Some(translatable) = super::message_translatable(call) {
                        self.translations.push(translatable);
                    }
                    let Some(lowering) = call.lowering() else {
                        continue;
                    };
                    // The names the call's own text reads, its callee
                    // among them, are the lowering's now.
                    // What is put at either end of the call, such as the
                    // `return (` of a block's last statement, stays.
                    let at_end = |edit: &js::Edit| {
                        edit.span.is_empty()
                            && (edit.span.start == call.span.start
                                || edit.span.end == call.span.end)
                    };
                    edits.retain(|edit| !call.covers(edit.span) || at_end(edit));
                    edits.extend(
                        lowering
                            .into_iter()
                            .map(|(span, text)| js::Edit { span, text }),
                    );
                }
            }
        }
    }
}

/// A name only the context an instance is made in has, found there at run
/// time.
fn made_where(name: &str) -> Plan {
    Plan {
        resolved: Resolved::ContextProp {
            component: None,
            fallback: None,
        },
        param: Some(Param {
            name: name.to_string(),
            arg: Arg::Context {
                component: None,
                name: name.to_string(),
                fallback: None,
            },
        }),
        rewrite: None,
        replace: None,
    }
}

/// What the engine reads for `name` when what the running program has
/// first does not have it: `base` as the function would be given it.
/// `core` says `base` is a const of `Ljos.Core`, which the function is not
/// given, so the engine reads it from the module.
fn fallback_of(name: &str, base: Option<&Plan>, core: bool) -> Option<Box<Arg>> {
    let base = base?;
    if core && base.param.is_none() {
        return Some(Box::new(Arg::Core(name.to_string())));
    }
    let param = base.param.as_ref()?;
    Some(Box::new(match (&base.rewrite, &param.arg) {
        (Some(_), Arg::Object(object)) => Arg::Property {
            object: *object,
            name: name.to_string(),
        },
        (_, arg) => arg.clone(),
    }))
}

/// A name of an inline component under `pragma ComponentBehavior: Bound`
/// that may be an id where the component is made: that id, else what
/// `fallback` reads.
/// What the function is given stands for both, so a member `base` reaches
/// through its object is given as a value.
fn made_in(name: &str, base: Option<Plan>, fallback: Option<Box<Arg>>) -> Plan {
    Plan {
        resolved: Resolved::ContextProp {
            component: None,
            fallback: base.map(|base| Box::new(base.resolved)),
        },
        param: Some(Param {
            name: name.to_string(),
            arg: Arg::MadeIn {
                name: name.to_string(),
                fallback,
                writes: None,
            },
        }),
        rewrite: None,
        replace: None,
    }
}

/// The plan for a name of a Bound inline component that may be an id where
/// it is made, where `base` is its own property: the script reads and
/// writes the name through what it is given, which reads the id where the
/// component is made, else the property as it is then, and writes the
/// property.
fn made_in_written(name: &str, base: &Plan, taken: &dyn Fn(&str) -> bool) -> Option<Plan> {
    let (
        Some(_),
        Some(Param {
            arg: Arg::Object(object),
            ..
        }),
    ) = (&base.rewrite, &base.param)
    else {
        return None;
    };
    // A formal or local of the same name would shadow what the function is
    // given.
    let mut through = format!("$m_{name}");
    while taken(&through) {
        through.push('_');
    }
    Some(Plan {
        resolved: base.resolved.clone(),
        param: Some(Param {
            name: through.clone(),
            arg: Arg::MadeIn {
                name: name.to_string(),
                fallback: None,
                writes: Some(*object),
            },
        }),
        rewrite: Some(through),
        replace: None,
    })
}

/// What the file names a member of `Ljos.Core` it reads through the name it
/// imports the module under (`LjosCore.rgba` is `$core_rgba`).
pub(super) const QUALIFIED_CORE: &str = "$core_";

/// A member of `Ljos.Core` a script reads through the module's name. What
/// translates is lowered where it is called, so it is read bare only.
pub(super) fn qualified_core(name: &str) -> bool {
    ljos_front::names::CORE_GLOBALS.contains(&name)
        && !matches!(name, "t" | "msg" | "plural" | "select" | "selectOrdinal")
}
