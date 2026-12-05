//! A module of Qt's imported under a name, read as imported without one.
//!
//! `import QtQuick as Q` with `Q.Item { }` says what `import QtQuick` with
//! `Item { }` says, and Ljós's import under a name holds one module where
//! Qt's `QtQuick` is Ljós's `Ljos.Ui`, `Ljos.Core` and `Ljos.Layout`: the
//! pass takes the name away, from the import and from each use, and lowers
//! the text that leaves. Its edits are then edits of the file as written
//! ([`Unaliased::compose`]).
//!
//! That says the same only where no name of the file is, or would be, read
//! otherwise: where the file names a type bare that Qt finds only as `Q.`
//! (`Item` beside `Q.Item`, an error in Qt that the import without its
//! name would mend), where a script binds `Q` or the type's name, where `Q`
//! is read as a value, or where the name without `Q.` is another type. The
//! file is then kept, and [`Aliased`] says why.

use std::ops::Range;

use ljos_edit::Change;
use ljos_syntax::ast::{
    LjosBindingValue, LjosDocument, LjosImportSource, LjosMember, LjosObject, LjosQualifiedName,
    LjosTypeName,
};
use oxc_ast::ast::{
    Expression, IdentifierReference, StaticMemberExpression, TSQualifiedName, TSTypeName,
};
use oxc_ast_visit::{Visit, walk};
use qt_types::{Module, Type};

use crate::{
    Kept,
    bindings::{Bindings, Node},
    cause::Aliased,
    modules,
};

/// The file with the names of its imports of Qt's taken away.
pub(crate) struct Unaliased {
    pub(crate) text: String,
    /// What was taken away, as ranges of the file, in order.
    deletions: Vec<Range<usize>>,
    /// Each name written as `Q.Name` before: where it stands in
    /// [`text`](Self::text), and the type it is in Qt.
    pub(crate) named: Vec<Named>,
}

pub(crate) struct Named {
    pub(crate) name: String,
    pub(crate) qualifier: String,
    pub(crate) at: usize,
    pub(crate) ty: &'static Type,
}

/// The names of the globals of a script, which a file names bare whatever
/// it imports; a type of Qt's of one of them is not the global.
const GLOBALS: &[&str] = &[
    "Array",
    "ArrayBuffer",
    "BigInt",
    "Boolean",
    "DataView",
    "Date",
    "Error",
    "EvalError",
    "Float32Array",
    "Float64Array",
    "Function",
    "Infinity",
    "Int16Array",
    "Int32Array",
    "Int8Array",
    "JSON",
    "Map",
    "Math",
    "NaN",
    "Number",
    "Object",
    "Promise",
    "Proxy",
    "RangeError",
    "ReferenceError",
    "Reflect",
    "RegExp",
    "Set",
    "String",
    "Symbol",
    "SyntaxError",
    "TypeError",
    "URIError",
    "Uint16Array",
    "Uint32Array",
    "Uint8Array",
    "Uint8ClampedArray",
    "WeakMap",
    "WeakSet",
    // QML's global object: `Qt` is in sight of every file, as `Q.Qt` is.
    "Qt",
];

/// `source` without the names of its imports of Qt's modules: none when it
/// imports none of them under a name, or when this build does not describe
/// one, and the pass says so of the import as written.
pub(crate) fn unalias(
    source: &str,
    document: &LjosDocument<'_>,
) -> Option<Result<Unaliased, Kept>> {
    unalias_as(source, document, false)
}

/// `source`, a file in Ljós's API, with its imports of Qt's modules under
/// a name taken out whole and each `Q.Name` written `Name`, and how many
/// edits that is: a `.ljos` file imports no module of Qt's whose place
/// Ljós's API takes (`ljos-qt-import`), and names bare what the modules of
/// Ljós's API it imports have. None where it imports none of Qt's modules
/// under a name, or no module of Ljós's API without one.
pub(crate) fn unalias_in_ljos_api(
    source: &str,
    document: &LjosDocument<'_>,
) -> Option<Result<(String, usize), Kept>> {
    unalias_as(source, document, true).map(|done| {
        done.map(|unaliased| {
            let edits = unaliased.deletions.len();
            (unaliased.text, edits)
        })
    })
}

/// [`unalias`], or with `whole` [`unalias_in_ljos_api`].
fn unalias_as(
    source: &str,
    document: &LjosDocument<'_>,
    whole: bool,
) -> Option<Result<Unaliased, Kept>> {
    let mut qualifiers: Vec<Qualifier> = Vec::new();
    let mut others: Vec<(String, String)> = Vec::new();
    let mut plain: Vec<&'static Module> = Vec::new();
    let mut ljos: Vec<&'static Module> = Vec::new();
    let mut deletions = Vec::new();
    for import in &document.imports {
        let uri = match &import.source {
            LjosImportSource::Module(name) => name.to_string(),
            LjosImportSource::Path(path) => (*path).to_owned(),
        };
        let row = matches!(import.source, LjosImportSource::Module(_))
            .then(|| modules::row(&uri))
            .flatten()
            .filter(|row| row.under_name == modules::UnderName::Drops);
        let Some(alias) = &import.alias else {
            if let LjosImportSource::Module(_) = import.source
                && let Some(module) = qt_types::module(&uri)
            {
                if row.is_some() {
                    plain.push(module);
                } else if crate::is_ljos_api(&uri) {
                    ljos.push(module);
                }
            }
            continue;
        };
        let name = alias.name.to_string();
        let Some(_) = row else {
            others.push((name, uri));
            continue;
        };
        let module = qt_types::module(&uri)?;
        let at = alias.span.start as usize;
        let before = source[..at].trim_end_matches([' ', '\t']);
        let before = before.strip_suffix("as")?;
        let start = before.trim_end_matches([' ', '\t']).len();
        if whole {
            deletions.push(statement(
                source,
                import.span.start as usize,
                alias.span.end as usize,
            ));
        } else {
            deletions.push(start..alias.span.end as usize);
        }
        match qualifiers.iter_mut().find(|q| q.name == name) {
            Some(qualifier) => qualifier.modules.push(module),
            None => qualifiers.push(Qualifier {
                name,
                modules: vec![module],
                at,
            }),
        }
    }
    if qualifiers.is_empty() || (whole && ljos.is_empty()) {
        return None;
    }
    if let Some((qualifier, uri)) = others
        .iter()
        .find(|(name, _)| qualifiers.iter().any(|q| &q.name == name))
    {
        let at = qualifiers.iter().find(|q| &q.name == qualifier)?.at;
        return Some(Err(kept(
            Aliased::Shared {
                qualifier: qualifier.clone(),
                uri: uri.clone(),
            },
            at,
        )));
    }
    let mut walk = Walk {
        source,
        qualifiers: &qualifiers,
        plain: &plain,
        ljos: &ljos,
        deletions,
        named: Vec::new(),
        inline: Vec::new(),
        functions: Vec::new(),
    };
    Some(walk.document(document).map(|()| walk.finish()))
}

/// The import statement around `from..to`, with its `;`, or its line
/// where it is alone on it.
fn statement(source: &str, from: usize, to: usize) -> Range<usize> {
    let line_start = source[..from].rfind('\n').map_or(0, |at| at + 1);
    let start = source[line_start..from]
        .rfind("import")
        .map_or(from, |at| line_start + at);
    let mut end = to;
    if source[end..].starts_with(';') {
        end += 1;
    }
    let line_end = source[end..]
        .find('\n')
        .map_or(source.len(), |at| end + at + 1);
    if source[line_start..start].trim().is_empty() && source[end..line_end].trim().is_empty() {
        line_start..line_end
    } else {
        start..end
    }
}

struct Qualifier {
    name: String,
    modules: Vec<&'static Module>,
    /// Where its first import names it.
    at: usize,
}

impl Qualifier {
    fn ty(&self, name: &str) -> Option<&'static Type> {
        self.modules.iter().find_map(|m| m.type_named(name))
    }
}

struct Walk<'w> {
    source: &'w str,
    qualifiers: &'w [Qualifier],
    plain: &'w [&'static Module],
    /// The modules of Ljós's API the file imports without a name: a file
    /// in Ljós's API names their types bare, and each `Q.Name` is `Name`
    /// only where one of them has Qt's type under that name
    /// (docs/DIALECT.md §6).
    ljos: &'w [&'static Module],
    deletions: Vec<Range<usize>>,
    /// Each `Q.Name`, as a range of the file from `Q` to `Name`'s start.
    named: Vec<(Range<usize>, String, String, &'static Type)>,
    inline: Vec<String>,
    functions: Vec<String>,
}

impl Walk<'_> {
    fn document(&mut self, document: &LjosDocument<'_>) -> Result<(), Kept> {
        self.object(&document.root)?;
        for (range, name, qualifier, _) in &self.named {
            if self.inline.contains(name) {
                return Err(kept(
                    Aliased::Shadowed {
                        name: name.clone(),
                        qualifier: qualifier.clone(),
                    },
                    range.start,
                ));
            }
            if self.functions.contains(name) {
                return Err(kept(Aliased::Local { name: name.clone() }, range.start));
            }
        }
        if !self.ljos.is_empty() {
            for (range, name, qualifier, ty) in &self.named {
                self.in_ljos_api(name, qualifier, ty)
                    .map_err(|cause| kept(cause, range.start))?;
            }
        }
        Ok(())
    }

    /// Whether `Q.Name`, Qt's `ty`, is `Name` in the file's modules of
    /// Ljós's API; why not, naming what Ljós's API lacks, where it is not.
    fn in_ljos_api(&self, name: &str, qualifier: &str, ty: &'static Type) -> Result<(), Aliased> {
        let imported = self
            .ljos
            .iter()
            .find_map(|m| Some((m.uri, m.type_named(name)?)));
        match imported {
            Some((_, found)) if std::ptr::eq(found, ty) => Ok(()),
            Some((ljos, _)) => Err(Aliased::OwnType {
                qualifier: qualifier.to_owned(),
                name: name.to_owned(),
                ljos: ljos.to_owned(),
            }),
            None => Err(
                match qt_types::modules().into_iter().find(|uri| {
                    crate::is_ljos_api(uri)
                        && qt_types::module(uri).is_some_and(|m| m.type_named(name).is_some())
                }) {
                    Some(ljos) => Aliased::NotImported {
                        qualifier: qualifier.to_owned(),
                        name: name.to_owned(),
                        ljos: ljos.to_owned(),
                    },
                    None => Aliased::Missing {
                        qualifier: qualifier.to_owned(),
                        name: name.to_owned(),
                    },
                },
            ),
        }
    }

    fn finish(mut self) -> Unaliased {
        self.deletions
            .extend(self.named.iter().map(|(range, ..)| range.clone()));
        self.deletions.sort_by_key(|r| r.start);
        self.deletions.dedup();
        let changes: Vec<Change> = self
            .deletions
            .iter()
            .map(|range| Change {
                range: range.clone(),
                replacement: String::new(),
            })
            .collect();
        let text = ljos_edit::splice(self.source, &changes);
        let mut unaliased = Unaliased {
            text,
            deletions: self.deletions,
            named: Vec::new(),
        };
        unaliased.named = self
            .named
            .into_iter()
            .map(|(range, name, qualifier, ty)| Named {
                at: unaliased.to_text(range.end),
                name,
                qualifier,
                ty,
            })
            .collect();
        unaliased
    }

    fn qualifier(&self, name: &str) -> Option<&Qualifier> {
        self.qualifiers.iter().find(|q| q.name == name)
    }

    /// The qualifier of Qt's that has a type `name`, when no import
    /// without a name gives the file that type: a file that names it bare
    /// names what Qt does not find.
    fn bare(&self, name: &str) -> Option<&Qualifier> {
        if !name.starts_with(|c: char| c.is_ascii_uppercase()) {
            return None;
        }
        // Ljós's API gives it, which Qt's tools need not find: the file is
        // Ljós's, read by Ljós alone.
        if self.ljos.iter().any(|m| m.type_named(name).is_some()) {
            return None;
        }
        self.qualifiers.iter().find(|q| {
            q.ty(name).is_some_and(|ty| {
                !self
                    .plain
                    .iter()
                    .any(|m| m.type_named(name).is_some_and(|t| std::ptr::eq(t, ty)))
            })
        })
    }

    /// A type's name as written, `Q.Name` or `Name`.
    fn type_name(&mut self, name: &LjosQualifiedName<'_>) -> Result<(), Kept> {
        let at = name.span.start as usize;
        let first = name.parts[0];
        if let Some(qualifier) = self.qualifier(first) {
            let qualifier_name = qualifier.name.clone();
            if name.parts.len() != 2 {
                return Err(kept(
                    Aliased::Read {
                        qualifier: qualifier_name,
                    },
                    at,
                ));
            }
            let part = name.parts[1];
            let Some(ty) = qualifier.ty(part) else {
                return Err(kept(
                    Aliased::NotAType {
                        qualifier: qualifier_name,
                        name: part.to_owned(),
                    },
                    at,
                ));
            };
            let start = crate::part_range(self.source, name, 1).map_or(at, |r| r.start);
            self.name(at..start, part, qualifier_name, ty)?;
        } else if let Some(qualifier) = self.bare(first) {
            return Err(kept(
                Aliased::Bare {
                    name: first.to_owned(),
                    qualifier: qualifier.name.clone(),
                },
                at,
            ));
        }
        Ok(())
    }

    fn name(
        &mut self,
        range: Range<usize>,
        name: &str,
        qualifier: String,
        ty: &'static Type,
    ) -> Result<(), Kept> {
        // A lowered file keeps every line.
        if self.source[range.clone()].contains('\n') {
            return Err(kept(Aliased::Read { qualifier }, range.start));
        }
        self.named.push((range, name.to_owned(), qualifier, ty));
        Ok(())
    }

    fn type_of(&mut self, type_name: &LjosTypeName<'_>) -> Result<(), Kept> {
        self.type_name(&type_name.name)
    }

    fn object(&mut self, object: &LjosObject<'_>) -> Result<(), Kept> {
        self.type_name(&object.type_name)?;
        for member in &object.members {
            match member {
                LjosMember::Object(child) => self.object(child)?,
                LjosMember::Binding(binding) => {
                    self.binding_name(&binding.name)?;
                    self.value(&binding.value)?;
                }
                LjosMember::Property(property) => {
                    if let Some(type_name) = &property.type_name {
                        self.type_of(type_name)?;
                    }
                    if let Some(value) = &property.value {
                        self.value(value)?;
                    }
                }
                LjosMember::Signal(signal) => {
                    for param in &signal.params {
                        if let Some(type_name) = &param.type_name {
                            self.type_of(type_name)?;
                        }
                    }
                }
                LjosMember::Function(function) => {
                    if let Some(id) = &function.id {
                        self.functions.push(id.name.to_string());
                    }
                    self.script(Node::Function(function))?;
                }
                LjosMember::InlineComponent(component) => {
                    self.inline.push(component.name.name.to_string());
                    self.object(&component.object)?;
                }
                LjosMember::Enum(_) => {}
            }
        }
        Ok(())
    }

    /// A binding's name: an attached group's or a signal's of a type is
    /// `Q.Keys.onPressed`, `Q.Component.onCompleted`.
    fn binding_name(&mut self, name: &LjosQualifiedName<'_>) -> Result<(), Kept> {
        if name.parts.len() < 2 {
            return Ok(());
        }
        let at = name.span.start as usize;
        let first = name.parts[0];
        if let Some(qualifier) = self.qualifier(first) {
            let qualifier_name = qualifier.name.clone();
            let part = name.parts[1];
            let Some(ty) = qualifier.ty(part) else {
                return Err(kept(
                    Aliased::NotAType {
                        qualifier: qualifier_name,
                        name: part.to_owned(),
                    },
                    at,
                ));
            };
            if name.parts.len() < 3 {
                return Err(kept(
                    Aliased::Read {
                        qualifier: qualifier_name,
                    },
                    at,
                ));
            }
            let start = crate::part_range(self.source, name, 1).map_or(at, |r| r.start);
            self.name(at..start, part, qualifier_name, ty)?;
        } else if let Some(qualifier) = self.bare(first) {
            return Err(kept(
                Aliased::Bare {
                    name: first.to_owned(),
                    qualifier: qualifier.name.clone(),
                },
                at,
            ));
        }
        Ok(())
    }

    fn value(&mut self, value: &LjosBindingValue<'_>) -> Result<(), Kept> {
        match value {
            LjosBindingValue::Expression(expression) => self.script(Node::Expression(expression)),
            LjosBindingValue::Statement(statement) => self.script(Node::Statement(statement)),
            LjosBindingValue::Object(object) => self.object(object),
            LjosBindingValue::Objects(objects) => {
                objects.iter().try_for_each(|object| self.object(object))
            }
        }
    }

    fn script(&mut self, node: Node<'_, '_>) -> Result<(), Kept> {
        let mut script = Script {
            walk: self,
            own: Bindings::of(node),
            kept: None,
        };
        node.visit(&mut script);
        script.kept.map_or(Ok(()), Err)
    }
}

/// The names a script reads of the modules imported under a name.
struct Script<'s, 'w> {
    walk: &'s mut Walk<'w>,
    own: Bindings,
    kept: Option<Kept>,
}

impl Script<'_, '_> {
    fn keep(&mut self, cause: Aliased, at: u32) {
        if self.kept.is_none() {
            self.kept = Some(kept(cause, at as usize));
        }
    }

    /// `Q.Name` in a script, `Q` at `q` and `Name` from `name_at`.
    fn qualified(&mut self, q: &IdentifierReference<'_>, name: &str, name_at: u32) -> bool {
        let Some(qualifier) = self.walk.qualifier(&q.name) else {
            return false;
        };
        // The script's own `Q` is not the import's.
        if self.own.binds(&q.name, q.span.start) {
            return false;
        }
        let qualifier_name = qualifier.name.clone();
        let Some(ty) = qualifier.ty(name) else {
            self.keep(
                Aliased::NotAType {
                    qualifier: qualifier_name,
                    name: name.to_owned(),
                },
                q.span.start,
            );
            return true;
        };
        if self.own.binds(name, q.span.start) {
            self.keep(
                Aliased::Local {
                    name: name.to_owned(),
                },
                q.span.start,
            );
            return true;
        }
        let range = q.span.start as usize..name_at as usize;
        if let Err(kept) = self.walk.name(range, name, qualifier_name, ty)
            && self.kept.is_none()
        {
            self.kept = Some(kept);
        }
        true
    }
}

impl<'a> Visit<'a> for Script<'_, '_> {
    fn visit_static_member_expression(&mut self, it: &StaticMemberExpression<'a>) {
        if let Expression::Identifier(q) = &it.object
            && self.qualified(q, &it.property.name, it.property.span.start)
        {
            return;
        }
        walk::walk_static_member_expression(self, it);
    }

    fn visit_ts_qualified_name(&mut self, it: &TSQualifiedName<'a>) {
        if let TSTypeName::IdentifierReference(q) = &it.left
            && self.qualified(q, &it.right.name, it.right.span.start)
        {
            return;
        }
        walk::walk_ts_qualified_name(self, it);
    }

    fn visit_identifier_reference(&mut self, it: &IdentifierReference<'a>) {
        let name = it.name.as_str();
        if self.own.binds(name, it.span.start) {
            return;
        }
        if let Some(qualifier) = self.walk.qualifier(name) {
            let qualifier = qualifier.name.clone();
            self.keep(Aliased::Read { qualifier }, it.span.start);
        } else if !GLOBALS.contains(&name)
            && let Some(qualifier) = self.walk.bare(name)
        {
            let qualifier = qualifier.name.clone();
            self.keep(
                Aliased::Bare {
                    name: name.to_owned(),
                    qualifier,
                },
                it.span.start,
            );
        }
    }
}

impl Unaliased {
    /// Where `at`, an offset into the file, is in [`text`](Self::text).
    fn to_text(&self, at: usize) -> usize {
        let gone: usize = self
            .deletions
            .iter()
            .map(|d| d.start.min(at)..d.end.min(at))
            .map(|d| d.len())
            .sum();
        at - gone
    }

    /// Where an offset into [`text`](Self::text) is in the file: before
    /// what was taken away there when `before`, else after it.
    fn to_file(&self, at: usize, before: bool) -> usize {
        let mut file = at;
        for deletion in &self.deletions {
            let there = self.to_text(deletion.start);
            if there < at || (there == at && !before) {
                file += deletion.len();
            } else {
                break;
            }
        }
        file
    }

    /// An offset into the text, as one into the file: where an error or a
    /// call is said to be.
    pub(crate) fn at(&self, at: usize) -> usize {
        self.to_file(at, true)
    }

    /// The edits of the text, as edits of the file that make the same
    /// lowered text: each takes in what was taken away where it reaches,
    /// and what none reaches is taken away on its own.
    pub(crate) fn compose(&self, changes: &[Change]) -> Vec<Change> {
        let mut composed: Vec<Change> = changes
            .iter()
            .enumerate()
            .map(|(index, change)| {
                let end = change.range.end;
                // What is taken away where another edit starts is that
                // one's to take in.
                let next = changes
                    .iter()
                    .enumerate()
                    .any(|(other, c)| other != index && c.range.start == end);
                let start = self.to_file(change.range.start, true);
                let end = self.to_file(end, next).max(start);
                Change {
                    range: start..end,
                    replacement: change.replacement.clone(),
                }
            })
            .collect();
        for deletion in &self.deletions {
            let taken = composed
                .iter()
                .any(|c| c.range.start <= deletion.start && deletion.end <= c.range.end);
            if !taken {
                composed.push(Change {
                    range: deletion.clone(),
                    replacement: String::new(),
                });
            }
        }
        composed.sort_by_key(|c| (c.range.start, c.range.end));
        composed
    }
}

fn kept(cause: Aliased, at: usize) -> Kept {
    Kept {
        cause: cause.into(),
        at,
    }
}
