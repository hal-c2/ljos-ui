//! What a type attached to another object (`item.Layout.row`), read in a
//! file's scripts and in the JavaScript files it imports.

use std::collections::HashSet;

use oxc_span::Span;

use crate::compile::{
    ATTACHED, CHAIN_LINK, CHAIN_THIS, OPTIONAL, OPTIONAL_CALL, OPTIONAL_CALL_WAITS,
};
use crate::js::{Analysis, Edit, Link, LinkKind, OptionalChain, Suspend, This, TypeMember};

/// A member read as an attached object, the module and type that attach
/// it, and what it is read off.
pub(crate) type Attached<'m> = (&'m TypeMember, (String, String), Span);

/// `other.Layout` as `__ljos_att(other, "QtQuick.Layouts", "Layout")`.
fn attach((member, (module, name), object): &Attached) -> [Edit; 2] {
    [
        Edit {
            span: Span::new(object.start, object.start),
            text: format!("{ATTACHED}("),
        },
        Edit {
            span: Span::new(object.end, member.end),
            text: format!(", {module:?}, {name:?})"),
        },
    ]
}

/// Why a script that yields where [`attached_edits`] says cannot run.
pub(crate) const YIELDS_IN_CHAIN: &str = "a `?.` chain that reads an attached object cannot \
                                          `yield` after its first `?.`, nor where it reads the \
                                          function a `?.()` calls: yield before the chain";

/// The edits that read each of `attached` as the object its type attached,
/// and where the script yields in a chain that could not be read so
/// ([`YIELDS_IN_CHAIN`]).
pub(crate) fn attached_edits(analysis: &Analysis, attached: &[Attached]) -> (Vec<Edit>, Vec<u32>) {
    let mut edits = Vec::new();
    let mut yields = Vec::new();
    // A read made off a chain's spine after a `?.` waits for the chain
    // to meet something: see `chain_edits`.
    let mut chained: Vec<Vec<&Attached>> = vec![Vec::new(); analysis.optional_chains.len()];
    for read in attached {
        match read.0.chain {
            Some(chain) => chained[chain].push(read),
            None => edits.extend(attach(read)),
        }
    }
    // A callee that is itself an attached read is the attached object's
    // member: it is called as it is read.
    let ends: HashSet<u32> = attached.iter().map(|(member, _, _)| member.end).collect();
    let called_attached = |end: u32| ends.contains(&end);
    for (chain, reads) in analysis.optional_chains.iter().zip(&chained) {
        let Some(last) = reads.iter().map(|(member, _, _)| member.end).max() else {
            continue;
        };
        let links: Vec<&Link> = chain
            .links
            .iter()
            .filter(|link| link.token.start < last)
            .collect();
        let Some(first) = links.first() else {
            edits.extend(reads.iter().flat_map(|read| attach(read)));
            continue;
        };
        // What waits from here on, in the function the chain is in,
        // ends up in a function of the chain's own: from the first
        // `?.`, or before it where that is an optional call whose
        // callee is read by a function too (`o[await k]?.()`).
        let from = match kept_this(first, &called_attached) {
            Some(This::Value { object, .. }) => object.end,
            Some(This::Super) => chain.span.start,
            None => first.token.start,
        };
        let suspends: Vec<&Suspend> = analysis
            .suspends
            .iter()
            .filter(|s| s.at >= from && s.at < chain.span.end)
            .filter(|s| s.function.is_none_or(|start| start < chain.span.start))
            .collect();
        if let Some(suspend) = suspends.iter().find(|s| s.yields) {
            yields.push(suspend.at);
            edits.extend(reads.iter().flat_map(|read| attach(read)));
            continue;
        }
        edits.extend(chain_edits(
            chain,
            &links,
            reads,
            !suspends.is_empty(),
            &called_attached,
        ));
    }
    (edits, yields)
}

/// `parent?.Window.window`: the attached read is a call, and a call is no
/// member a `?.` could cut short. So each `?.` of the chain up to its last
/// attached read becomes a call that is given what the `?.` follows and
/// the rest of the chain as a function of it (`OPTIONAL`), and that
/// gives `undefined` without calling it when what it is given is nothing.
/// The rest of the chain is read as written: `x?.y.Window` throws where
/// `x.y` is nothing, as `x?.y.z` does.
///
/// `links` are the chain's `?.`s up to its last attached read. The
/// function after the `n`th starts with the calls that what follows it
/// up to the next is in, outermost first: the next `?.`'s, then the
/// attached reads', the last outermost. An optional call keeps its
/// `this` (`OPTIONAL_CALL`). Where the chain waits after its first `?.`,
/// the functions are `async` and the chain is waited for.
fn chain_edits(
    chain: &OptionalChain,
    links: &[&Link],
    reads: &[&Attached],
    waits: bool,
    called_attached: &dyn Fn(u32) -> bool,
) -> Vec<Edit> {
    let asynchronous = if waits { "async " } else { "" };
    let call = if waits {
        OPTIONAL_CALL_WAITS
    } else {
        OPTIONAL_CALL
    };
    let this = |link: &Link| kept_this(link, called_attached);
    // After how many of the `?.`s a read is made.
    let segment = |end: u32| links.iter().filter(|link| link.token.start < end).count();
    let openers = |n: usize| {
        let mut text = match links.get(n).map(|link| (link, this(link))) {
            Some((_, Some(This::Super))) => format!("{call}(this, {asynchronous}() => "),
            Some((_, Some(This::Value { .. }))) => format!("{call}("),
            Some(_) => format!("{OPTIONAL}("),
            None => String::new(),
        };
        let here = reads
            .iter()
            .filter(|(member, _, _)| segment(member.end) == n);
        text.push_str(&format!("{ATTACHED}(").repeat(here.count()));
        text
    };
    // The callee's object of an optional call, read by a function of it.
    let reader = |n: usize| format!(", {asynchronous}({CHAIN_THIS}{n}) => {CHAIN_THIS}{n}");
    let mut edits = vec![Edit {
        span: Span::new(chain.span.start, chain.span.start),
        text: format!("{}{}", if waits { "(await " } else { "" }, openers(0)),
    }];
    for paren in &chain.parens {
        edits.push(Edit {
            span: Span::new(paren.start, paren.start + 1),
            text: String::new(),
        });
        edits.push(Edit {
            span: Span::new(paren.end - 1, paren.end),
            text: String::new(),
        });
    }
    for (index, link) in links.iter().enumerate() {
        let n = index + 1;
        let mut text = format!(
            ", {asynchronous}({CHAIN_LINK}{n}) => {}{CHAIN_LINK}{n}",
            openers(n)
        );
        // `a?.f?.()`: what `f` is read off is what the `?.` before it met.
        if let Some(next) = links.get(n)
            && let Some(This::Value { object, .. }) = this(next)
            && object.end <= link.token.start
        {
            text.push_str(&reader(n + 1));
        }
        // `parent?.Window`: the attached read is made of what the `?.` met.
        let merged = reads.iter().find(|(member, _, object)| {
            object.end <= link.token.start && link.token.end <= member.end
        });
        match merged {
            Some((member, (module, name), object)) => edits.push(Edit {
                span: Span::new(object.end, member.end),
                text: format!("{text}, {module:?}, {name:?})"),
            }),
            None => {
                if link.kind == LinkKind::Member {
                    text.push('.');
                }
                edits.push(Edit {
                    span: link.token,
                    text,
                });
            }
        }
        // Unless the `?.` before gave it (see above).
        if let Some(This::Value { object, .. }) = this(link)
            && !index
                .checked_sub(1)
                .is_some_and(|before| object.end <= links[before].token.start)
        {
            edits.push(Edit {
                span: Span::new(object.end, object.end),
                text: reader(n),
            });
        }
    }
    for (member, (module, name), object) in reads {
        let merged = links
            .iter()
            .any(|link| object.end <= link.token.start && link.token.end <= member.end);
        if !merged {
            edits.push(Edit {
                span: Span::new(object.end, member.end),
                text: format!(", {module:?}, {name:?})"),
            });
        }
    }
    edits.push(Edit {
        span: Span::new(chain.span.end, chain.span.end),
        text: ")".repeat(links.len() + usize::from(waits)),
    });
    edits
}

/// The `this` an optional call keeps, where it is kept: its callee is
/// then read by a function of it.
fn kept_this(link: &Link, called_attached: &dyn Fn(u32) -> bool) -> Option<This> {
    match &link.kind {
        LinkKind::Call(Some(This::Value { name_end, .. }))
            if name_end.is_some_and(called_attached) =>
        {
            None
        }
        LinkKind::Call(Some(this)) => Some(this.clone()),
        _ => None,
    }
}
