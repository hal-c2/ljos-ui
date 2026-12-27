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
    LjosBindingValue, LjosDocument, LjosImport, LjosImportSource, LjosMember, LjosObject,
    LjosQualifiedName, LjosTypeName,
};
use oxc_ast::ast::{
    Comment, CommentKind, Expression, IdentifierReference, StaticMemberExpression, TSAsExpression,
    TSQualifiedName, TSTypeName,
};
use oxc_ast_visit::{Visit, walk};
use qt_types::{Module, Type};

use crate::{
    Kept,
    bindings::{Bindings, Node},
    cause::Aliased,
    handlers::Handlers,
    modules::{self, Ljos},
    unnamed,
};

/// The file with the names of its imports of Qt's taken away.
pub(crate) struct Unaliased {
    pub(crate) text: String,
    /// What was taken away, as ranges of the file, in order.
    deletions: Vec<Range<usize>>,
    /// Each name written as `Q.Name` before: where it stands in
    /// [`text`](Self::text), and the type it is in Qt.
    pub(crate) named: Vec<Named>,
    /// What was taken away of a name that holds Qt's controls alone, which
    /// a lowered file may say again ([`Unaliased::keep_names`]): the
    /// ` as Name` of its imports, and each `Name.` of its uses.
    named_controls: Vec<(Range<usize>, TakenAway)>,
    /// Asked for every reason ([`unalias`]'s `every`), each name the file
    /// could not have written without its qualifier, which keeps it: the
    /// name is left as written and the rest read on. Empty otherwise.
    pub(crate) kept: Vec<Kept>,
}

/// Of what a name that holds the controls had taken away, which it is.
#[derive(Clone, Copy, PartialEq, Eq)]
enum TakenAway {
    /// ` as Name` after an import.
    Alias,
    /// `Name.` before a type of the controls.
    Use,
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
/// one, and the pass says so of the import as written. Where `every`, a
/// name that keeps the file is noted in [`Unaliased::kept`] and the walk
/// goes on past it, so the reasons after it are read too.
pub(crate) fn unalias(
    source: &str,
    document: &LjosDocument<'_>,
    comments: &[Comment],
    every: bool,
) -> Option<Result<Unaliased, Kept>> {
    unalias_as(source, document, comments, None, every)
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
    comments: &[Comment],
    locals: &dyn crate::Locals,
) -> Option<Result<(String, usize), Kept>> {
    unalias_as(source, document, comments, Some(locals), false).map(|done| {
        done.map(|unaliased| {
            let edits = unaliased.deletions.len();
            (unaliased.text, edits)
        })
    })
}

/// [`unalias`], or with the project's `whole` [`unalias_in_ljos_api`].
fn unalias_as(
    source: &str,
    document: &LjosDocument<'_>,
    comments: &[Comment],
    whole: Option<&dyn crate::Locals>,
    every: bool,
) -> Option<Result<Unaliased, Kept>> {
    // Imported bare as well, the controls are named bare: `C.Button` and
    // `Button` are one type, and a name of them says nothing more.
    let controls_bare = document.imports.iter().any(|import| {
        import.alias.is_none()
            && matches!(&import.source, LjosImportSource::Module(name)
            if modules::row(&name.to_string()).is_some_and(|row| {
                row.under_name == modules::UnderName::Drops && row.lowers_to == Ljos::Controls
            }))
    });
    let mut qualifiers: Vec<Qualifier> = Vec::new();
    let mut others: Vec<(String, String)> = Vec::new();
    let mut plain: Vec<&'static Module> = Vec::new();
    let mut ljos: Vec<&'static Module> = Vec::new();
    let mut unnamed: Vec<Unnamed> = Vec::new();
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
            match import.source {
                LjosImportSource::Module(_) => match qt_types::module(&uri) {
                    Some(module) if row.is_some() => plain.push(module),
                    // A Qt file's import of a module of Ljós's API is of
                    // the project's to Qt: what Ljós's API names bare is
                    // the lowered file's, as without the name.
                    Some(module) if crate::is_ljos_api(&uri) => {
                        if whole.is_some() {
                            ljos.push(module);
                            unnamed.push(Unnamed::Ljos(module));
                        }
                    }
                    Some(module) => unnamed.push(Unnamed::Described(module)),
                    None => unnamed.push(Unnamed::Module(uri)),
                },
                LjosImportSource::Path(path) => {
                    if !crate::group::is_script(path) {
                        unnamed.push(Unnamed::Dir(uri));
                    }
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
        let through_as = before_trivia(source, at, comments);
        let before = source[..through_as].strip_suffix("as")?;
        let start = before.trim_end_matches([' ', '\t']).len();
        // A comment or a line break between `as` and the name is kept, as
        // every line is.
        let end = alias.span.end as usize;
        let name_at: Vec<_> = match source[through_as..at].trim_matches([' ', '\t']).is_empty() {
            true => [Some(start..end), None],
            false => [Some(start..through_as), Some(at..end)],
        }
        .into_iter()
        .flatten()
        .collect();
        let controls = whole.is_none()
            && !controls_bare
            && row.is_some_and(|row| row.lowers_to == Ljos::Controls);
        let from = import.span.start as usize;
        let above = comments_above(source, from, &document.imports, comments);
        if whole.is_some() {
            let statement = statement(source, from, import.span.end as usize);
            // Taken out whole, the import takes the comment that says why
            // it is there with it.
            deletions.push(match above {
                Some((first, _)) => first..statement.end,
                None => statement,
            });
        } else {
            deletions.extend(name_at.iter().cloned());
            // Without its name the import is one another import's line
            // already has, which the lowering empties: the comment that says
            // why it is there goes with it, leaving its lines empty.
            let merged = row.is_some_and(|row| {
                !controls
                    && document.imports.iter().any(|other| {
                        other.span.start != import.span.start
                            && match &other.source {
                                LjosImportSource::Module(name) => modules::row(&name.to_string())
                                    .is_some_and(|o| o.lowers_to == row.lowers_to),
                                LjosImportSource::Path(_) => false,
                            }
                    })
            });
            if merged && let Some((_, lines)) = above {
                deletions.extend(lines);
            }
        }
        match qualifiers.iter_mut().find(|q| q.name == name) {
            Some(qualifier) => {
                qualifier.modules.push(module);
                qualifier.controls &= controls;
                qualifier.aliases.extend(name_at);
            }
            None => qualifiers.push(Qualifier {
                name,
                modules: vec![module],
                at,
                controls,
                aliases: name_at,
            }),
        }
    }
    if qualifiers.is_empty() || (whole.is_some() && ljos.is_empty()) {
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
    let others: Vec<String> = others.into_iter().map(|(name, _)| name).collect();
    let mut walk = Walk {
        source,
        qualifiers: &qualifiers,
        plain: &plain,
        ljos: &ljos,
        unnamed: whole.map(|locals| (&unnamed[..], locals)),
        others: &others,
        deletions,
        named: Vec::new(),
        inline: Vec::new(),
        functions: Vec::new(),
        handlers: Handlers::of(document),
        every: every.then(Vec::new),
    };
    Some(walk.document(document).map(|()| walk.finish()))
}

/// Where what stands before `at` ends, the space and comments between left
/// out.
fn before_trivia(source: &str, at: usize, comments: &[Comment]) -> usize {
    let mut end = source[..at].trim_end().len();
    while let Some(comment) = comments.iter().find(|c| c.span.end as usize == end) {
        end = source[..comment.span.start as usize].trim_end().len();
    }
    end
}

/// The `//` lines right above the import at `from`, which say why it is
/// there: where the first starts, and each comment from its `//` to the end
/// of its line. None where the import does not start its line, or where no
/// import is above them: those are the file's own (a licence). A line is
/// one of them where the parse has a line comment start at its `//`: in a
/// block comment, a `//` is the block's.
fn comments_above(
    source: &str,
    from: usize,
    imports: &[LjosImport<'_>],
    parsed: &[Comment],
) -> Option<(usize, Vec<Range<usize>>)> {
    let line_comment = |at: usize| {
        parsed
            .binary_search_by_key(&at, |comment| comment.span.start as usize)
            .is_ok_and(|index| parsed[index].kind == CommentKind::Line)
    };
    let line_start = source[..from].rfind('\n').map_or(0, |at| at + 1);
    if !source[line_start..from].trim().is_empty() {
        return None;
    }
    let mut comments = Vec::new();
    let mut start = line_start;
    while start > 0 {
        let above = source[..start - 1].rfind('\n').map_or(0, |at| at + 1);
        let content = source[above..start - 1].trim_end_matches('\r');
        let comment = content.trim_start();
        if !comment.starts_with("//") || !line_comment(above + content.len() - comment.len()) {
            break;
        }
        comments.push(above + content.len() - comment.len()..above + content.len());
        start = above;
    }
    if comments.is_empty()
        || !imports
            .iter()
            .any(|import| import.span.end as usize <= start)
    {
        return None;
    }
    comments.reverse();
    Some((start, comments))
}

/// The import statement `from..to`, from its `import`, with its `;`: its
/// line where it is alone on it, else with the blanks between it and what
/// shares the line, so that another import on the line stays as written.
fn statement(source: &str, from: usize, to: usize) -> Range<usize> {
    let line_start = source[..from].rfind('\n').map_or(0, |at| at + 1);
    let mut end = to;
    if source[end..].starts_with(';') {
        end += 1;
    }
    let line_end = source[end..]
        .find('\n')
        .map_or(source.len(), |at| end + at + 1);
    let before = &source[line_start..from];
    let after = &source[end..line_end];
    match (before.trim().is_empty(), after.trim().is_empty()) {
        (true, true) => line_start..line_end,
        // What follows on the line starts where the statement did.
        (_, false) => from..line_end - after.trim_start_matches([' ', '\t']).len(),
        // The line ends where what is before the statement does.
        (false, true) => line_start + before.trim_end_matches([' ', '\t']).len()..end,
    }
}

struct Qualifier {
    name: String,
    modules: Vec<&'static Module>,
    /// Where its first import names it.
    at: usize,
    /// Whether every import under it is of Qt's controls, which lower to
    /// one Ljós module (`Ljos.Controls.Basic`), in a file of Qt's.
    controls: bool,
    /// The ` as Name` of each of its imports.
    aliases: Vec<Range<usize>>,
}

impl Qualifier {
    fn ty(&self, name: &str) -> Option<&'static Type> {
        self.modules.iter().find_map(|m| m.type_named(name))
    }
}

/// An import of a file in Ljós's API without a name, which may give the
/// file a type under a name the modules of Ljós's API have.
enum Unnamed {
    Ljos(&'static Module),
    /// A module of the tables that is not Ljós's API.
    Described(&'static Module),
    /// A module the tables do not describe: the project's or the
    /// program's.
    Module(String),
    /// A directory, as written.
    Dir(String),
}

impl Unnamed {
    /// Whether the import may give the file a type `name`: one whose types
    /// are not known may.
    fn may_have(&self, name: &str, locals: &dyn crate::Locals) -> bool {
        match self {
            Unnamed::Ljos(module) | Unnamed::Described(module) => module.type_named(name).is_some(),
            Unnamed::Module(uri) => match locals.natives() {
                Some(natives) if natives.has_module(uri) => {
                    natives.module_type(uri, name).is_some()
                }
                _ => locals.imports_type(crate::Imported::Module(uri), name) != Some(false),
            },
            Unnamed::Dir(path) => {
                locals.imports_type(crate::Imported::Dir(path), name) != Some(false)
            }
        }
    }
}

struct Walk<'w> {
    source: &'w str,
    qualifiers: &'w [Qualifier],
    plain: &'w [&'static Module],
    /// In a file in Ljós's API, its imports without a name in order, and
    /// what the project says they have: the loader takes the last that has
    /// a name, so `Q.Name` is `Name` only where no import after the module
    /// of Ljós's API that has it may have it too.
    unnamed: Option<(&'w [Unnamed], &'w dyn crate::Locals)>,
    /// The names the file's other imports are under (`import "utils.js"
    /// as Item`), which a name is found as before a type.
    others: &'w [String],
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
    handlers: Handlers,
    /// Asked for every reason, those noted so far ([`Walk::no`]).
    every: Option<Vec<Kept>>,
}

impl Walk<'_> {
    /// `kept` keeps the file: asked for every reason it is noted and the
    /// walk reads on, else it stops the walk.
    fn no(&mut self, kept: Kept) -> Result<(), Kept> {
        match &mut self.every {
            Some(every) => {
                every.push(kept);
                Ok(())
            }
            None => Err(kept),
        }
    }

    fn document(&mut self, document: &LjosDocument<'_>) -> Result<(), Kept> {
        self.object(&document.root)?;
        let mut found = Vec::new();
        for (range, name, qualifier, _) in &self.named {
            if self.inline.contains(name) || self.others.contains(name) {
                found.push(kept(
                    Aliased::Shadowed {
                        name: name.clone(),
                        qualifier: qualifier.clone(),
                    },
                    range.start,
                ));
            } else if self.functions.contains(name) {
                found.push(kept(Aliased::Local { name: name.clone() }, range.start));
            }
        }
        if !self.ljos.is_empty() {
            for (range, name, qualifier, ty) in &self.named {
                if let Err(cause) = self.in_ljos_api(name, qualifier, ty) {
                    found.push(kept(cause, range.start));
                } else if self.taken_after(name) {
                    found.push(kept(
                        Aliased::Shadowed {
                            name: name.clone(),
                            qualifier: qualifier.clone(),
                        },
                        range.start,
                    ));
                }
            }
        }
        for kept in found {
            self.no(kept)?;
        }
        Ok(())
    }

    /// Whether an import after the last module of Ljós's API that has
    /// `name` may have a type of that name, which `Name` would then be.
    fn taken_after(&self, name: &str) -> bool {
        let Some((unnamed, locals)) = self.unnamed else {
            return false;
        };
        let Some(at) = unnamed.iter().rposition(
            |import| matches!(import, Unnamed::Ljos(module) if module.type_named(name).is_some()),
        ) else {
            return false;
        };
        unnamed[at + 1..]
            .iter()
            .any(|import| import.may_have(name, locals))
    }

    /// Whether `Q.Name`, Qt's `ty`, is `Name` in the file's modules of
    /// Ljós's API; why not, naming what Ljós's API lacks, where it is not.
    fn in_ljos_api(&self, name: &str, qualifier: &str, ty: &'static Type) -> Result<(), Aliased> {
        // The last import that has the name is the type, as the loader
        // takes the last.
        let imported = self
            .ljos
            .iter()
            .rev()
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
                    None => {
                        let (qualifier, name) = (qualifier.to_owned(), name.to_owned());
                        match unnamed::why(&name, ty) {
                            Some(why) => Aliased::Unnamed {
                                qualifier,
                                name,
                                why,
                            },
                            None => Aliased::Missing { qualifier, name },
                        }
                    }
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
        let controls = |name: &str| self.qualifiers.iter().any(|q| q.name == name && q.controls);
        let mut named_controls: Vec<(Range<usize>, TakenAway)> = self
            .qualifiers
            .iter()
            .filter(|q| q.controls)
            .flat_map(|q| q.aliases.iter().map(|r| (r.clone(), TakenAway::Alias)))
            .chain(
                self.named
                    .iter()
                    .filter(|(_, _, qualifier, _)| controls(qualifier))
                    .map(|(range, ..)| (range.clone(), TakenAway::Use)),
            )
            .collect();
        named_controls.sort_by_key(|(r, _)| r.start);
        let mut unaliased = Unaliased {
            text,
            deletions: self.deletions,
            named: Vec::new(),
            named_controls,
            kept: self.every.take().unwrap_or_default(),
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
                return self.no(kept(
                    Aliased::Read {
                        qualifier: qualifier_name,
                    },
                    at,
                ));
            }
            let part = name.parts[1];
            let Some(ty) = qualifier.ty(part) else {
                return self.no(kept(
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
            return self.no(kept(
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
            return self.no(kept(Aliased::Read { qualifier }, range.start));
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
                return self.no(kept(
                    Aliased::NotAType {
                        qualifier: qualifier_name,
                        name: part.to_owned(),
                    },
                    at,
                ));
            };
            if name.parts.len() < 3 {
                return self.no(kept(
                    Aliased::Read {
                        qualifier: qualifier_name,
                    },
                    at,
                ));
            }
            let start = crate::part_range(self.source, name, 1).map_or(at, |r| r.start);
            self.name(at..start, part, qualifier_name, ty)?;
        } else if let Some(qualifier) = self.bare(first) {
            return self.no(kept(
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
        let own = Bindings::of(node, self.handlers.declared_here(node));
        let mut script = Script {
            walk: self,
            own,
            kept: Vec::new(),
            reads_type: false,
        };
        node.visit(&mut script);
        for kept in std::mem::take(&mut script.kept) {
            self.no(kept)?;
        }
        Ok(())
    }
}

/// The names a script reads of the modules imported under a name.
struct Script<'s, 'w> {
    walk: &'s mut Walk<'w>,
    own: Bindings,
    /// What keeps the file, in the script's order: the walk stops at the
    /// first unless asked for every reason ([`Walk::no`]).
    kept: Vec<Kept>,
    /// Whether the name being visited is one the running script reads, and
    /// not only the type a parameter or a variable says it has.
    reads_type: bool,
}

impl Script<'_, '_> {
    fn keep(&mut self, cause: Aliased, at: u32) {
        self.kept.push(kept(cause, at as usize));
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
        if self.reads_type && name.starts_with(|c: char| c.is_ascii_lowercase()) {
            self.keep(
                Aliased::ValueType {
                    qualifier: qualifier_name,
                    name: name.to_owned(),
                },
                q.span.start,
            );
            return true;
        }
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
        if let Err(kept) = self.walk.name(range, name, qualifier_name, ty) {
            self.kept.push(kept);
        }
        true
    }
}

impl<'a> Visit<'a> for Script<'_, '_> {
    fn visit_static_member_expression(&mut self, it: &StaticMemberExpression<'a>) {
        if let Expression::Identifier(q) = &it.object {
            let around = std::mem::replace(&mut self.reads_type, true);
            let done = self.qualified(q, &it.property.name, it.property.span.start);
            self.reads_type = around;
            if done {
                return;
            }
        }
        walk::walk_static_member_expression(self, it);
    }

    /// The type of a cast is one the running program reads. The type a
    /// parameter says it has is not.
    fn visit_ts_as_expression(&mut self, it: &TSAsExpression<'a>) {
        self.visit_expression(&it.expression);
        let around = std::mem::replace(&mut self.reads_type, true);
        self.visit_ts_type(&it.type_annotation);
        self.reads_type = around;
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

impl Unaliased {
    /// The composed edits of the file ([`compose`](Self::compose)), with
    /// the name a file imports Qt's controls under said again: `import
    /// QtQuick.Controls as Controls` with `Controls.Button` is `import
    /// Ljos.Controls.Basic as Controls` with `Controls.Button`, as a person
    /// writes it, where `lowered` is the text the edits make. The controls
    /// are one Ljós module, so the name holds what it held. None where the
    /// file has no such name, or where saying it again would not give each
    /// use a type of that module: the file is then lowered without it.
    pub(crate) fn keep_names(
        &self,
        source: &str,
        composed: &[Change],
        lowered: &str,
    ) -> Option<Vec<Change>> {
        if self.named_controls.is_empty() {
            return None;
        }
        let mut changes = composed.to_vec();
        // Where each name taken away stands in the changes: as its own
        // deletion, gone; at the start of an edit, written before what it
        // writes; at the end of one, after.
        let mut placed: Vec<(Range<usize>, TakenAway, Place)> = Vec::new();
        for (range, kept) in &self.named_controls {
            let text = &source[range.clone()];
            if let Some(at) = changes
                .iter()
                .position(|c| c.range == *range && c.replacement.is_empty())
            {
                changes.remove(at);
                placed.push((range.clone(), *kept, Place::Untouched));
                continue;
            }
            let at = changes
                .iter()
                .position(|c| c.range.start <= range.start && range.end <= c.range.end)?;
            let change = &mut changes[at];
            if change.range.start == range.start {
                change.replacement.insert_str(0, text);
                placed.push((range.clone(), *kept, Place::Before(change.range.start)));
            } else if change.range.end == range.end {
                change.replacement.push_str(text);
                placed.push((range.clone(), *kept, Place::After(change.range.start)));
            } else {
                return None;
            }
        }
        let text = ljos_edit::splice(source, &changes);
        // Where a place of the file, outside every edit, is in the text.
        let shift = |at: usize| -> isize {
            changes
                .iter()
                .filter(|c| c.range.end <= at)
                .map(|c| c.replacement.len() as isize - c.range.len() as isize)
                .sum()
        };
        let edit = |start: usize| changes.iter().find(|c| c.range.start == start);
        let mut said: Vec<(Range<usize>, TakenAway)> = placed
            .iter()
            .map(|(range, kept, place)| {
                let len = range.len();
                let at = match place {
                    Place::Untouched => (range.start as isize + shift(range.start)) as usize,
                    Place::Before(start) => (*start as isize + shift(*start)) as usize,
                    Place::After(start) => {
                        let replacement = edit(*start).map_or(0, |c| c.replacement.len());
                        (*start as isize + shift(*start)) as usize + replacement - len
                    }
                };
                (at..at + len, *kept)
            })
            .collect();
        said.sort_by_key(|(r, _)| r.start);
        // Without what was said again, the text is the lowered one.
        let mut without = String::with_capacity(text.len());
        let mut from = 0;
        for (range, _) in &said {
            without.push_str(text.get(from..range.start)?);
            from = range.end;
        }
        without.push_str(text.get(from..)?);
        if without != lowered {
            return None;
        }
        let controls = qt_types::module(Ljos::Controls.uri())?;
        let import = format!("import {}", Ljos::Controls.uri());
        let mut named: Vec<&str> = Vec::new();
        for (range, kept) in &said {
            match kept {
                TakenAway::Alias => {
                    if !text[..range.start].ends_with(&import) {
                        return None;
                    }
                }
                TakenAway::Use => {
                    let after = &text[range.end..];
                    let name = &after[..after
                        .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
                        .unwrap_or(after.len())];
                    controls.type_named(name)?;
                    named.push(name);
                }
            }
        }
        // A use the lowering writes itself (the `enabled` a `Hover` copies
        // from a `MouseArea`) is bare, with no name to say again: the name
        // would leave it naming nothing.
        named.sort_unstable();
        named.dedup();
        if named
            .iter()
            .any(|name| bare_uses(&text, name) > bare_uses(source, name))
        {
            return None;
        }
        Some(changes)
    }
}

/// How many times `text` names `name` bare: as a word of its own, not
/// read off another (`C.Button`).
fn bare_uses(text: &str, name: &str) -> usize {
    let word = |c: char| c.is_ascii_alphanumeric() || c == '_' || c == '$';
    text.match_indices(name)
        .filter(|(at, _)| {
            !text[..*at].ends_with(|c: char| word(c) || c == '.')
                && !text[at + name.len()..].starts_with(word)
        })
        .count()
}

/// Where a name taken away is said again: the start of the edit it is in.
enum Place {
    Untouched,
    Before(usize),
    After(usize),
}

fn kept(cause: Aliased, at: usize) -> Kept {
    Kept {
        cause: cause.into(),
        at,
    }
}
