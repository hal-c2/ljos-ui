//! Whether two parsed texts are the same document. The formatter runs this
//! on its own output before it answers.
//!
//! QML nodes are compared here, field by field. JavaScript nodes are
//! compared with oxc's `ContentEq`, which looks at every node and value and
//! at no span, so a change of spacing is equal and a change of a token is
//! not. Comments are compared as text, a line at a time without the white
//! space around it (a block comment moves with the member it is in), and
//! a `///` comment must still describe what it described (docs/DIALECT.md
//! §4.26): a line that came or went between them would change what the
//! tools show without changing a comment's text.

use ljos_syntax::{
    Comment, Parsed,
    ast::{
        LjosBindingValue, LjosDocument, LjosImportSource, LjosMember, LjosObject,
        LjosQualifiedName, LjosTypeName,
    },
    docs::{DocFinding, DocTarget, doc_comments},
};
use oxc_span::ContentEq;

type Same = Result<(), String>;

fn differ(what: impl std::fmt::Display, a: impl std::fmt::Debug, b: impl std::fmt::Debug) -> Same {
    Err(format!("{what}: {a:?} became {b:?}"))
}

fn check<T: PartialEq + std::fmt::Debug>(what: &str, a: T, b: T) -> Same {
    if a == b { Ok(()) } else { differ(what, a, b) }
}

pub(crate) fn documents(sa: &str, a: &Parsed<'_>, sb: &str, b: &Parsed<'_>) -> Same {
    header(&a.document, &b.document)?;
    check(
        "a file of components",
        a.document.rootless,
        b.document.rootless,
    )?;
    object(&a.document.root, &b.document.root, "the root object")?;
    comments(sa, &a.comments, sb, &b.comments)?;
    descriptions(sa, a, sb, b)
}

/// One line of the header: what it is and what it says.
fn header_lines(doc: &LjosDocument<'_>) -> Vec<(u32, String)> {
    let mut lines: Vec<(u32, String)> = Vec::new();
    for p in &doc.pragmas {
        let values: Vec<_> = p.values.iter().map(|value| value.text).collect();
        lines.push((p.span.start, format!("pragma {} {values:?}", p.name)));
    }
    for i in &doc.imports {
        let source = match &i.source {
            LjosImportSource::Module(name) => format!("module {name}"),
            LjosImportSource::Path(path) => format!("path {path:?}"),
        };
        let alias = i.alias.as_ref().map(|a| a.name.as_str());
        lines.push((
            i.span.start,
            format!("import {source} {:?} {alias:?}", i.version),
        ));
    }
    for i in &doc.module_imports {
        let names: Vec<_> = i
            .names
            .iter()
            .map(|n| {
                (
                    n.type_only,
                    n.imported.name.as_str(),
                    n.local.as_ref().map(|l| l.name.as_str()),
                )
            })
            .collect();
        let namespace = i.namespace.as_ref().map(|n| n.name.as_str());
        lines.push((
            i.span.start,
            format!(
                "import {} {namespace:?} {names:?} from {:?}",
                i.type_only, i.specifier
            ),
        ));
    }
    lines.sort();
    lines
}

fn header(a: &LjosDocument<'_>, b: &LjosDocument<'_>) -> Same {
    let (la, lb) = (header_lines(a), header_lines(b));
    let (la, lb): (Vec<&str>, Vec<&str>) = (
        la.iter().map(|l| l.1.as_str()).collect(),
        lb.iter().map(|l| l.1.as_str()).collect(),
    );
    check("the pragmas and imports", la, lb)
}

fn name(a: &LjosQualifiedName<'_>, b: &LjosQualifiedName<'_>, what: &str) -> Same {
    check(what, a.to_string(), b.to_string())
}

fn type_name(a: Option<&LjosTypeName<'_>>, b: Option<&LjosTypeName<'_>>, what: &str) -> Same {
    let say = |t: Option<&LjosTypeName<'_>>| t.map(|t| (t.name.to_string(), t.is_list));
    check(what, say(a), say(b))
}

fn object(a: &LjosObject<'_>, b: &LjosObject<'_>, at: &str) -> Same {
    name(&a.type_name, &b.type_name, "a type name")?;
    let at = format!("{at} > {}", a.type_name);
    let on = |o: &LjosObject<'_>| o.on.as_ref().map(ToString::to_string);
    check("the target of `on`", on(a), on(b))?;
    if a.members.len() != b.members.len() {
        return differ(
            format!("the number of members of {at}"),
            a.members.len(),
            b.members.len(),
        );
    }
    for (ma, mb) in a.members.iter().zip(&b.members) {
        member(ma, mb, &at)?;
    }
    Ok(())
}

fn member(a: &LjosMember<'_>, b: &LjosMember<'_>, at: &str) -> Same {
    match (a, b) {
        (LjosMember::Object(a), LjosMember::Object(b)) => object(a, b, at),
        (LjosMember::Binding(a), LjosMember::Binding(b)) => {
            name(&a.name, &b.name, "a binding's name")?;
            value(&a.value, &b.value, &format!("{at} > {}", a.name))
        }
        (LjosMember::Property(a), LjosMember::Property(b)) => {
            let at = format!("{at} > property {}", a.name.name);
            check(&at, a.name.name.as_str(), b.name.name.as_str())?;
            check(
                &at,
                (a.is_default, a.is_required, a.is_readonly),
                (b.is_default, b.is_required, b.is_readonly),
            )?;
            type_name(a.type_name.as_ref(), b.type_name.as_ref(), &at)?;
            match (&a.value, &b.value) {
                (None, None) => Ok(()),
                (Some(a), Some(b)) => value(a, b, &at),
                _ => Err(format!("{at}: its value came or went")),
            }
        }
        (LjosMember::Signal(a), LjosMember::Signal(b)) => {
            let at = format!("{at} > signal {}", a.name.name);
            check(&at, a.name.name.as_str(), b.name.name.as_str())?;
            check(&at, a.params.len(), b.params.len())?;
            for (pa, pb) in a.params.iter().zip(&b.params) {
                check(&at, pa.name.name.as_str(), pb.name.name.as_str())?;
                type_name(pa.type_name.as_ref(), pb.type_name.as_ref(), &at)?;
            }
            Ok(())
        }
        (LjosMember::Function(a), LjosMember::Function(b)) => {
            if a.content_eq(b) {
                Ok(())
            } else {
                Err(format!("{at}: a function is not what it was"))
            }
        }
        (LjosMember::InlineComponent(a), LjosMember::InlineComponent(b)) => {
            check(
                "a component's name",
                a.name.name.as_str(),
                b.name.name.as_str(),
            )?;
            check(
                "whether a component is exported",
                a.export.is_some(),
                b.export.is_some(),
            )?;
            object(
                &a.object,
                &b.object,
                &format!("{at} > component {}", a.name.name),
            )
        }
        (LjosMember::Enum(a), LjosMember::Enum(b)) => {
            let at = format!("{at} > enum {}", a.name.name);
            check(&at, a.name.name.as_str(), b.name.name.as_str())?;
            let keys = |e: &ljos_syntax::ast::LjosEnumDeclaration<'_>| {
                e.members
                    .iter()
                    .map(|m| (m.name.name.to_string(), m.value))
                    .collect::<Vec<_>>()
            };
            check(&at, keys(a), keys(b))
        }
        _ => Err(format!("{at}: a member became another kind of member")),
    }
}

fn value(a: &LjosBindingValue<'_>, b: &LjosBindingValue<'_>, at: &str) -> Same {
    let same = match (a, b) {
        (LjosBindingValue::Expression(a), LjosBindingValue::Expression(b)) => a.content_eq(b),
        (LjosBindingValue::Statement(a), LjosBindingValue::Statement(b)) => a.content_eq(b),
        (LjosBindingValue::Object(a), LjosBindingValue::Object(b)) => return object(a, b, at),
        (LjosBindingValue::Objects(a), LjosBindingValue::Objects(b)) => {
            check(&format!("the objects of {at}"), a.len(), b.len())?;
            for (oa, ob) in a.iter().zip(b) {
                object(oa, ob, at)?;
            }
            return Ok(());
        }
        _ => return Err(format!("{at}: its value became another kind of value")),
    };
    if same {
        Ok(())
    } else {
        Err(format!("{at}: its JavaScript is not what it was"))
    }
}

/// A comment as its lines, each without the white space around it.
fn comment_lines<'s>(source: &'s str, comment: &Comment) -> Vec<&'s str> {
    source[comment.span.start as usize..comment.span.end as usize]
        .lines()
        .map(str::trim)
        .collect()
}

pub(crate) fn comments(sa: &str, a: &[Comment], sb: &str, b: &[Comment]) -> Same {
    if a.len() != b.len() {
        return differ("the number of comments", a.len(), b.len());
    }
    for (ca, cb) in a.iter().zip(b) {
        let (la, lb) = (comment_lines(sa, ca), comment_lines(sb, cb));
        if la != lb {
            return differ("a comment", la, lb);
        }
    }
    Ok(())
}

/// What each `///` run describes, and the runs that describe nothing or
/// have another form, without where they are.
fn descriptions(sa: &str, a: &Parsed<'_>, sb: &str, b: &Parsed<'_>) -> Same {
    type Described = (Vec<(DocTarget, Vec<String>)>, Vec<String>);
    let say = |source: &str, parsed: &Parsed<'_>| -> Described {
        let found = doc_comments(source, &parsed.document, &parsed.comments);
        let described = found
            .comments
            .iter()
            .map(|c| {
                let lines = c.texts(source).into_iter().map(|l| l.trim().to_string());
                (c.target.clone(), lines.collect())
            })
            .collect();
        let findings = found
            .findings
            .iter()
            .map(|f| match f {
                DocFinding::Detached { declaration, .. } => format!("detached from {declaration}"),
                DocFinding::Style { .. } => "a `/**` description".to_string(),
                DocFinding::Reference { .. } => "a `/// <reference`".to_string(),
            })
            .collect();
        (described, findings)
    };
    let (da, db) = (say(sa, a), say(sb, b));
    check("what the `///` comments describe", da.0, db.0)?;
    check("the comments that describe nothing", da.1, db.1)
}
