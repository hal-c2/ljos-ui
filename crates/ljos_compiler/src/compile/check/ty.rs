//! The checker's types: those of docs/DIALECT.md's TypeScript subset, as
//! the brief's TYPES.md maps QML onto them, interned so that a type is a
//! number and the same type is made once.

use std::cell::Cell;
use std::collections::{HashMap, HashSet};

use ljos_ir::number::number_to_string;

use super::members::{Member, Members};

mod circle;

use circle::Circles;

/// A type, by its place in the [`Arena`].
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
pub(crate) struct Ty(u32);

impl Ty {
    /// What an error already reported gives: it takes and goes anywhere,
    /// so one mistake is said once.
    pub(crate) const ERROR: Ty = Ty(0);
    pub(crate) const UNKNOWN: Ty = Ty(1);
    pub(crate) const NEVER: Ty = Ty(2);
    pub(crate) const UNDEFINED: Ty = Ty(3);
    pub(crate) const VOID: Ty = Ty(4);
    pub(crate) const BOOLEAN: Ty = Ty(5);
    pub(crate) const NUMBER: Ty = Ty(6);
    pub(crate) const STRING: Ty = Ty(7);
    /// A `color`: a string to TypeScript, said as a colour.
    pub(crate) const COLOR: Ty = Ty(8);
    pub(crate) const TRUE: Ty = Ty(9);
    pub(crate) const FALSE: Ty = Ty(10);
    /// TypeScript's `object`: what `typeof v === "object"` leaves of an
    /// unknown value once it is not `null`, with no member known yet.
    pub(crate) const OBJECT: Ty = Ty(11);
    /// `null`, only as narrowing finds it: the subset has no `null` to
    /// write, but `typeof v === "object"` is true of it.
    pub(crate) const NULL: Ty = Ty(12);
    /// TypeScript's `{}`: an unknown value known to be neither `null` nor
    /// `undefined`, as `v !== null` leaves it with `undefined` beside it.
    /// Nothing can be read off it, but `typeof` still narrows it.
    pub(crate) const NON_NULLISH: Ty = Ty(13);
    /// `symbol`: what keys a `[key: symbol]` index signature reads.
    pub(crate) const SYMBOL: Ty = Ty(14);
}

/// A built-in global of TYPES.md.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(crate) enum Global {
    Math,
    Number,
    String,
    Console,
    /// `Qt`, for its enums' keys.
    Qt,
    QsTr,
    QsTrId,
    /// `Map`, to be made with `new`.
    Map,
    /// `Array`, for `Array.isArray`.
    Array,
    /// `JSON`: what `parse` gives is unknown, for a decoder to narrow.
    Json,
    /// ECMAScript's `Object`, for its static functions: `Object.keys(row)`
    /// (docs/DIALECT.md §4.27). Ljós's type of the name is only where a
    /// type goes.
    Object,
    /// ECMAScript's `Promise`, for its static functions:
    /// `await Promise.all(loads)` (docs/DIALECT.md §4.3). `new Promise<T>`
    /// is the checker's `new`.
    Promise,
    /// `fetch` (docs/DIALECT.md §4.19).
    Fetch,
    /// `encodeURIComponent`, `decodeURIComponent`, `encodeURI` or
    /// `decodeURI`, by its name: a string made of a string.
    Uri(&'static str),
    /// A class of the web's a script names, to make one with `new` or for
    /// what it has of its own: `Headers`, `AbortSignal.timeout`.
    Class(Web),
}

/// A class that every script has, with the names and meanings its standard
/// gives it: WHATWG's, for what `fetch` takes and gives (docs/DIALECT.md
/// §4.19), and ECMAScript's stacks of disposables (§4.22).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(crate) enum Web {
    Response,
    Request,
    Headers,
    AbortController,
    AbortSignal,
    DOMException,
    ArrayBuffer,
    Uint8Array,
    DisposableStack,
    AsyncDisposableStack,
}

impl Web {
    pub(crate) const ALL: [Web; 10] = [
        Web::Response,
        Web::Request,
        Web::Headers,
        Web::AbortController,
        Web::AbortSignal,
        Web::DOMException,
        Web::ArrayBuffer,
        Web::Uint8Array,
        Web::DisposableStack,
        Web::AsyncDisposableStack,
    ];

    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Response => "Response",
            Self::Request => "Request",
            Self::Headers => "Headers",
            Self::AbortController => "AbortController",
            Self::AbortSignal => "AbortSignal",
            Self::DOMException => "DOMException",
            Self::ArrayBuffer => "ArrayBuffer",
            Self::Uint8Array => "Uint8Array",
            Self::DisposableStack => "DisposableStack",
            Self::AsyncDisposableStack => "AsyncDisposableStack",
        }
    }

    pub(crate) fn named(name: &str) -> Option<Web> {
        Web::ALL.into_iter().find(|web| web.name() == name)
    }
}

impl Global {
    /// The name a script writes.
    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Math => "Math",
            Self::Number => "Number",
            Self::String => "String",
            Self::Console => "console",
            Self::Qt => "Qt",
            Self::QsTr => "qsTr",
            Self::QsTrId => "qsTrId",
            Self::Map => "Map",
            Self::Array => "Array",
            Self::Json => "JSON",
            Self::Object => "Object",
            Self::Promise => "Promise",
            Self::Fetch => "fetch",
            Self::Uri(name) => name,
            Self::Class(web) => web.name(),
        }
    }
}

/// A method of a built-in type or global, bound to what it is read off.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(crate) enum Method {
    /// Of a string, a number or a boolean.
    Primitive(&'static str),
    Array(&'static str),
    Map(&'static str),
    /// Of what lib's `IteratorObject` is: `names.values().map`.
    Iterator(&'static str),
    /// `Math.max`, `Number.isFinite`, `console.log`, …
    Static(Global, &'static str),
    /// `then`, `catch` and `finally` of a promise.
    Promise(&'static str),
    /// A method of an object of a class of the web's: `reply.json`.
    Web(Web, &'static str),
}

#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub(crate) struct Field {
    pub(crate) name: Box<str>,
    pub(crate) ty: Ty,
    pub(crate) optional: bool,
    /// Written `readonly`: a script may read it, not write it.
    pub(crate) readonly: bool,
    /// Keyed by a symbol (`[Symbol.dispose]`), which `name` spells: no
    /// string key is it, though one may be written as that text.
    pub(crate) symbol: bool,
    /// Written as a number (`{ 0: string }`): `keyof` names it by the
    /// number `0`, where one written `"0"` it names by the string.
    pub(crate) numeric: bool,
}

impl Field {
    /// Whether `other` is of the same key: the same name, both a string's
    /// or both a symbol's.
    pub(crate) fn same_key(&self, other: &Field) -> bool {
        self.symbol == other.symbol && self.name == other.name
    }

    /// What names it: whether its key is a symbol, and the key.
    fn key(&self) -> (bool, &str) {
        (self.symbol, &self.name)
    }

    /// Whether this is the member the string key `name` reads.
    pub(crate) fn named(&self, name: &str) -> bool {
        !self.symbol && *self.name == *name
    }
}

/// An object type with an index signature: `{ [key: string]: number }`,
/// `{ a: string; [key: number]: string }`. A number key names a field by
/// the text JavaScript makes of it (`0x10` is the field `16`).
#[derive(Clone, PartialEq, Eq, Hash, Debug, Default)]
pub(crate) struct Indexed {
    /// The fields written by name, in the order written.
    pub(crate) fields: Box<[Field]>,
    /// `[key: string]: T`: what any key reads.
    pub(crate) string: Option<Index>,
    /// `[key: number]: T`: what a number key, and a field named by a
    /// number, reads.
    pub(crate) number: Option<Index>,
    /// `[key: symbol]: T`: what a symbol key reads, which no other index
    /// signature covers.
    pub(crate) symbol: Option<Index>,
    /// ``[key: `data-${string}`]: T``: what a key of the pattern reads.
    pub(crate) patterns: Box<[(Pattern, Index)]>,
}

/// The value of an index signature, and whether it is written `readonly`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(crate) struct Index {
    pub(crate) value: Ty,
    pub(crate) readonly: bool,
}

/// A key an index signature or `Record<K, V>` is written with.
pub(crate) enum IndexKey {
    String,
    Number,
    Symbol,
    Pattern(Pattern),
    /// A member's name: `"a"`.
    Literal(Box<str>),
    /// A member's name written as a number: `0` as `"0"`, which `keyof`
    /// reads back as `0`.
    Numeral(Box<str>),
}

/// A template literal type: ``data-${string}`` is the text `data-` and
/// then any string.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub(crate) struct Pattern(pub(crate) Box<[Piece]>);

#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub(crate) enum Piece {
    Text(Box<str>),
    /// `${string}`: any text, none too.
    String,
    /// `${number}`: text JavaScript reads as a finite number.
    Number,
    /// `${bigint}`: text JavaScript reads as a bigint written in place,
    /// without its `n`: `12`, `-0x1f`.
    BigInt,
    /// `${Uppercase<string>}`: text of the hole inside that the case
    /// leaves as it is, tsc's string mapping type.
    Cased(Case, Box<Piece>),
    /// `${T}`: what a type parameter (or its `NoInfer`) stands for, or a
    /// string that is of another type too (`string & { unit: "px" }`). No
    /// text is surely of it.
    Hole(Ty),
}

/// What `Uppercase`, `Lowercase`, `Capitalize` and `Uncapitalize` do to a
/// string, as JavaScript's `toUpperCase` and `toLowerCase` do it.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(crate) enum Case {
    Upper,
    Lower,
    Capital,
    Uncapital,
}

impl Case {
    /// The case the library type `name` changes to.
    pub(crate) fn of(name: &str) -> Option<Case> {
        Some(match name {
            "Uppercase" => Case::Upper,
            "Lowercase" => Case::Lower,
            "Capitalize" => Case::Capital,
            "Uncapitalize" => Case::Uncapital,
            _ => return None,
        })
    }

    fn name(self) -> &'static str {
        match self {
            Case::Upper => "Uppercase",
            Case::Lower => "Lowercase",
            Case::Capital => "Capitalize",
            Case::Uncapital => "Uncapitalize",
        }
    }

    /// Whether it changes every character, not only the first.
    pub(crate) fn whole(self) -> bool {
        matches!(self, Case::Upper | Case::Lower)
    }

    /// `text` in this case.
    pub(crate) fn apply(self, text: &str) -> String {
        let mut chars = text.chars();
        let first = |f: fn(char) -> String, chars: &mut std::str::Chars<'_>| match chars.next() {
            Some(c) => f(c) + chars.as_str(),
            None => String::new(),
        };
        match self {
            Case::Upper => text.to_uppercase(),
            Case::Lower => text.to_lowercase(),
            Case::Capital => first(|c| c.to_uppercase().collect(), &mut chars),
            Case::Uncapital => first(|c| c.to_lowercase().collect(), &mut chars),
        }
    }

    /// `hole` in this case, as tsc's `getStringMappingType` makes it: a
    /// hole already in it is as it was.
    pub(crate) fn hole(self, hole: Piece) -> Piece {
        match hole {
            Piece::Cased(case, _) if case == self => hole,
            hole => Piece::Cased(self, Box::new(hole)),
        }
    }

    /// The template of `pieces` in this case, as tsc's
    /// `applyTemplateStringMapping`: `Uppercase` and `Lowercase` change each
    /// text and hold each hole to the case; `Capitalize` and `Uncapitalize`
    /// only the first text, or the first hole where the template starts
    /// with one. A string is a template of one hole.
    pub(crate) fn pieces(self, pieces: &[Piece]) -> Vec<Piece> {
        pieces
            .iter()
            .enumerate()
            .map(|(at, piece)| match piece {
                _ if at > 0 && !self.whole() => piece.clone(),
                Piece::Text(text) => Piece::Text(self.apply(text).into()),
                hole => self.hole(hole.clone()),
            })
            .collect()
    }
}

impl Pattern {
    /// Whether the key `name` is of this pattern, as tsc tells: it reads
    /// the key left to right once, without backtracking. Each hole but the
    /// last runs to where the text after it is first found, a hole with
    /// another hole right after it takes one character, and the last takes
    /// the rest; then each hole's text must be of its type. So
    /// `"a-b-1"` is not of `` `${string}-${number}` `` (its holes read `a`
    /// and `b-1`), and a key costs one pass, however the pattern is made.
    pub(crate) fn matches(&self, name: &str) -> bool {
        self.spans(&[name]).is_some_and(|read| {
            let holes = self
                .0
                .iter()
                .filter(|piece| !matches!(piece, Piece::Text(_)));
            holes
                .zip(read)
                .all(|(hole, ((_, from), (_, to)))| takes_text(hole, &name[from..to]))
        })
    }

    /// Whether an index signature of this pattern covers the member
    /// `field`. As tsc has it, one written as a number (`{ 1: string }`) is
    /// no template's, though the string `"1"` reads it by one.
    pub(crate) fn holds(&self, field: &Field) -> bool {
        !field.symbol && !field.numeric && self.matches(&field.name)
    }

    /// Whether every key of `narrow` is a key of this pattern, as tsc
    /// relates two templates: it reads `narrow` as it reads a key, a hole
    /// of `narrow` standing for one character no text is, so a hole of
    /// this pattern takes what of `narrow` it reads: `${string}` anything,
    /// `${number}` number text or one `${number}` hole alone, and a cased
    /// hole what is in its case.
    /// `` `data-${string}` `` covers `` `data-${number}` `` and
    /// `` `data-${number}-x` ``, and `` `${number}` `` covers no
    /// `` `${string}` ``.
    pub(crate) fn covers(&self, narrow: &Pattern) -> bool {
        self.covers_with(narrow, &mut |hole, given| hole == given)
    }

    /// `covers`, where `alone` says whether one hole of `narrow` goes into
    /// one of this pattern that reads it and nothing else.
    pub(crate) fn covers_with(
        &self,
        narrow: &Pattern,
        alone: &mut dyn FnMut(&Piece, &Piece) -> bool,
    ) -> bool {
        self.given(narrow).is_some_and(|given| {
            given
                .iter()
                .all(|(hole, read)| takes_pieces(hole, read, alone))
        })
    }

    /// The type of each hole that is a type parameter's or an
    /// intersection's, in a case or not.
    pub(crate) fn open_holes(&self) -> impl Iterator<Item = Ty> {
        self.0.iter().filter_map(|piece| match cases_of(piece).1 {
            Piece::Hole(ty) => Some(*ty),
            _ => None,
        })
    }

    /// Whether this is `` `${number}` ``, the keys a number index
    /// signature reads as tsc sees them.
    pub(crate) fn is_number(&self) -> bool {
        matches!(&*self.0, [Piece::Number])
    }

    /// The pattern made of `pieces` as tsc makes a template literal type:
    /// texts side by side are one, a pattern of no hole is the string it
    /// writes, and one of `${string}` holes alone (`${string}${string}`)
    /// is `string`.
    pub(crate) fn normal(pieces: Vec<Piece>) -> Result<Pattern, Normal> {
        let mut merged: Vec<Piece> = Vec::with_capacity(pieces.len());
        for piece in pieces {
            match (merged.last_mut(), piece) {
                (_, Piece::Text(text)) if text.is_empty() => {}
                (Some(Piece::Text(last)), Piece::Text(text)) => {
                    *last = format!("{last}{text}").into();
                }
                (_, piece) => merged.push(piece),
            }
        }
        match merged.as_slice() {
            [] => Err(Normal::Text("".into())),
            [Piece::Text(text)] => Err(Normal::Text(text.clone())),
            holes if holes.iter().all(|piece| matches!(piece, Piece::String)) => {
                Err(Normal::String)
            }
            _ => Ok(Pattern(merged.into_boxed_slice())),
        }
    }

    /// The pattern as a JSON Schema (ECMA-262) regular expression that
    /// finds only keys of it, which a tool's arguments are held to: a
    /// `${string}` hole reads exactly what tsc reads, a `${number}` hole's
    /// digits are bounded so that each is finite, and a number, bigint or
    /// cased hole that runs to a longer text holds none of that text's
    /// first character, so the text is found where the hole ends. It leaves
    /// out a few keys of the pattern, a number of more than 200 digits or
    /// over 1e99 among them.
    pub(crate) fn sure_regex(&self) -> String {
        self.expression(true)
    }

    /// A regular expression that finds every key of the pattern, and some
    /// that are none, which a tool's answer is held to, so that nothing the
    /// checker lets a call give is refused once it has run: a `${number}`
    /// is told by its characters only, so `1e400` is let by, a number or
    /// bigint hole that runs to a longer text reads anything of its
    /// characters, and a cased hole what its inside reads. The tests hold
    /// `sure_regex` and the checker between this and nothing.
    pub(crate) fn regex(&self) -> String {
        self.expression(false)
    }

    fn expression(&self, sure: bool) -> String {
        let (texts, holes) = self.split();
        let any = Piece::String;
        let mut regex = String::from("^");
        push_escaped(&mut regex, &texts[0], false);
        for (at, hole) in holes.iter().enumerate() {
            let after = &texts[at + 1];
            let last = at + 1 == holes.len();
            // The character the hole holds none of: tsc runs it to where the
            // text after it is first found.
            let avoid = match single(after) {
                _ if last => None,
                Some(c) => Some(c),
                None if sure => after.chars().next(),
                None => None,
            };
            // The full expression of a cased hole is the hole's inside's;
            // the sure one holds only what the case surely leaves.
            let mut hole: &Piece = hole;
            while let (false, Piece::Cased(_, inner)) = (sure, hole) {
                hole = inner;
            }
            if let (false, Piece::Hole(_)) = (sure, hole) {
                hole = &any;
            }
            let hole = match hole {
                Piece::Hole(_) => NOTHING.to_string(),
                Piece::Cased(..) => cased_regex(hole, avoid, !last && after.is_empty()),
                // The rest, which a pattern that ends there need not say.
                Piece::String if last && after.is_empty() => return regex,
                Piece::String if last => "[\\s\\S]*".to_string(),
                Piece::String if after.is_empty() => "[\\s\\S]".to_string(),
                // A hole that runs to a longer text: exactly the texts it
                // reads, where that is not too long to write.
                Piece::String if single(after).is_none() && until_regex(after).is_some() => {
                    until_regex(after).expect("written")
                }
                Piece::String => match avoid {
                    Some(c) => {
                        let mut class = String::from("[^");
                        push_escaped(&mut class, &c.to_string(), true);
                        class.push_str("]*");
                        class
                    }
                    None => "[\\s\\S]*?".to_string(),
                },
                Piece::Number if !last && after.is_empty() => {
                    let one: Vec<(char, char)> = [('0', '9')]
                        .into_iter()
                        .chain(SPACE.iter().copied())
                        .collect();
                    class(&one, None).expect("digits")
                }
                Piece::Number => number_regex(avoid, sure, &[]),
                Piece::BigInt if !last && after.is_empty() => "[0-9]".to_string(),
                Piece::BigInt => bigint_regex(avoid, &[]),
                Piece::Text(_) => unreachable!("a hole is no text"),
            };
            regex.push_str(&hole);
            push_escaped(&mut regex, after, false);
        }
        regex.push('$');
        regex
    }

    /// The pattern as tsc keeps a template: texts around its holes, one
    /// more text than holes.
    fn split(&self) -> (Vec<String>, Vec<&Piece>) {
        let mut texts: Vec<String> = vec![String::new()];
        let mut holes: Vec<&Piece> = Vec::new();
        for piece in &self.0 {
            match piece {
                Piece::Text(text) => texts.last_mut().expect("one text").push_str(text),
                hole => {
                    holes.push(hole);
                    texts.push(String::new());
                }
            }
        }
        (texts, holes)
    }

    /// tsc's `inferFromLiteralPartsToTemplateLiteral`: what each hole of
    /// this pattern reads of the texts of a key or a template,
    /// `source_texts`, from (text, offset) to (text, offset), or None where
    /// they are not of its texts. A text of this pattern is found within
    /// one text of the source, never across a hole of it.
    fn spans(&self, source_texts: &[&str]) -> Option<Vec<Span>> {
        let (texts, holes) = self.split();
        let (Some(start), Some(end)) = (texts.first(), texts.last()) else {
            return None;
        };
        let last = source_texts.len() - 1;
        if holes.is_empty() {
            return (last == 0 && source_texts[0] == start).then(Vec::new);
        }
        if (last == 0 && source_texts[0].len() < start.len() + end.len())
            || !source_texts[0].starts_with(&**start)
        {
            return None;
        }
        let rest = source_texts[last].strip_suffix(&**end)?;
        let text = |at: usize| if at < last { source_texts[at] } else { rest };
        let mut read: Vec<Span> = Vec::with_capacity(holes.len());
        let (mut seg, mut at) = (0, start.len());
        for delimiter in &texts[1..texts.len() - 1] {
            if !delimiter.is_empty() {
                let (mut s, mut from) = (seg, at);
                let found = loop {
                    if let Some(found) = text(s).get(from..).and_then(|t| t.find(&**delimiter)) {
                        break from + found;
                    }
                    s += 1;
                    if s > last {
                        return None;
                    }
                    from = 0;
                };
                read.push(((seg, at), (s, found)));
                (seg, at) = (s, found + delimiter.len());
            } else if let Some(next) = text(seg).get(at..).and_then(|t| t.chars().next()) {
                read.push(((seg, at), (seg, at + next.len_utf8())));
                at += next.len_utf8();
            } else if seg < last {
                read.push(((seg, at), (seg + 1, 0)));
                (seg, at) = (seg + 1, 0);
            } else {
                return None;
            }
        }
        read.push(((seg, at), (last, text(last).len())));
        Some(read)
    }

    /// What each hole of this pattern reads of `source`, a key or a
    /// template: the texts and the whole holes of it that are where the
    /// hole is, no empty text among them.
    pub(crate) fn given<'p>(&'p self, source: &Pattern) -> Option<Vec<(&'p Piece, Vec<Piece>)>> {
        let (texts, source_holes) = source.split();
        let texts: Vec<&str> = texts.iter().map(String::as_str).collect();
        let read = self.spans(&texts)?;
        let pieces = |((s0, a0), (s1, a1)): Span| -> Vec<Piece> {
            let mut pieces: Vec<Piece> = Vec::new();
            for seg in s0..=s1 {
                let from = if seg == s0 { a0 } else { 0 };
                let to = if seg == s1 { a1 } else { texts[seg].len() };
                if from < to {
                    pieces.push(Piece::Text(texts[seg][from..to].into()));
                }
                if seg < s1 {
                    pieces.push(source_holes[seg].clone());
                }
            }
            pieces
        };
        let (_, holes) = self.split();
        Some(
            holes
                .into_iter()
                .zip(read.into_iter().map(pieces))
                .collect(),
        )
    }
}

/// What a hole reads, from (text, offset) to (text, offset).
type Span = ((usize, usize), (usize, usize));

/// How a hole's type is written: the type, and whether a case is around it.
type Names<'n> = &'n dyn Fn(Ty, bool) -> String;

/// Whether what a hole reads of a template, `read`, is of it: any for
/// `${string}`, a text the hole takes, one hole that `alone` says goes into
/// it, and for a cased one what its cases leave as it is and its inside
/// takes (tsc's `isMemberOfStringMapping`): `` `A${Uppercase<string>}` ``
/// is of `Uppercase<string>`, and `` `A${string}` `` of
/// `Capitalize<string>`.
fn takes_pieces(
    hole: &Piece,
    read: &[Piece],
    alone: &mut dyn FnMut(&Piece, &Piece) -> bool,
) -> bool {
    match (hole, read) {
        (Piece::String, _) => true,
        (_, []) => takes_text(hole, ""),
        (_, [Piece::Text(text)]) => takes_text(hole, text),
        (_, [one]) if alone(hole, one) => true,
        (Piece::Cased(..), _) => {
            let (cases, inner) = cases_of(hole);
            let mapped = cases
                .iter()
                .rev()
                .fold(read.to_vec(), |read, case| case.pieces(&read));
            mapped == read && takes_pieces(inner, read, alone)
        }
        _ => false,
    }
}

/// A regular expression no text is of.
const NOTHING: &str = "[^\\s\\S]";

/// Whether the text a hole reads is of it.
pub(crate) fn takes_text(hole: &Piece, text: &str) -> bool {
    match hole {
        Piece::Hole(_) => false,
        Piece::String | Piece::Text(_) => true,
        Piece::Number => is_number_text(text),
        Piece::BigInt => is_bigint_text(text),
        Piece::Cased(..) => {
            let (cases, inner) = cases_of(hole);
            mapped(&cases, text) == text && takes_text(inner, text)
        }
    }
}

/// The cases of a cased `hole`, outermost first, and the hole inside them.
pub(crate) fn cases_of(hole: &Piece) -> (Vec<Case>, &Piece) {
    let mut cases: Vec<Case> = Vec::new();
    let mut inner = hole;
    while let Piece::Cased(case, of) = inner {
        cases.push(*case);
        inner = of;
    }
    (cases, inner)
}

/// `text` mapped by `cases` (outermost first) as tsc maps a string to a
/// string mapping type of them: the innermost case first, each on what the
/// one inside it made. Text is of the mappings when that leaves it as it is:
/// `ABC` is of `Uppercase<Lowercase<string>>`, as `Lowercase` makes it
/// `abc` and `Uppercase` `ABC` again, though `Lowercase` alone changes it.
fn mapped(cases: &[Case], text: &str) -> String {
    cases
        .iter()
        .rev()
        .fold(text.to_string(), |text, case| case.apply(&text))
}

/// What a template literal type of no pattern is.
pub(crate) enum Normal {
    /// The string it writes.
    Text(Box<str>),
    /// `string`.
    String,
}

/// JavaScript's white space and line ends: what `+text` drops around a
/// number.
const SPACE: &[(char, char)] = &[
    ('\t', '\r'),
    (' ', ' '),
    ('\u{a0}', '\u{a0}'),
    ('\u{1680}', '\u{1680}'),
    ('\u{2000}', '\u{200a}'),
    ('\u{2028}', '\u{2029}'),
    ('\u{202f}', '\u{202f}'),
    ('\u{205f}', '\u{205f}'),
    ('\u{3000}', '\u{3000}'),
    ('\u{feff}', '\u{feff}'),
];

/// The longest regular expression `until_regex` writes, and the longest
/// text it writes one for: a longer one is left to a hole's other forms.
const UNTIL_LONGEST: usize = 4096;
const UNTIL_TEXT: usize = 64;

/// A regular expression of exactly the texts a `${string}` hole reads
/// before `text`, as tsc reads it: those `h` where `text` is first found in
/// `h` and `text` at the end of `h`, so that tsc stops the hole there.
/// `x${string}yz` reads `xyayz`, its hole `ya`. Written from the automaton
/// that finds `text` (Knuth, Morris and Pratt's), whose states are how much
/// of `text` the characters read so far end with: a hole's text never
/// reaches all of it, and neither does `text` read after it, until its
/// last character. `None` where it would be longer than `UNTIL_LONGEST`.
fn until_regex(text: &str) -> Option<String> {
    let d: Vec<char> = text.chars().collect();
    let n = d.len();
    if n == 0 || n > UNTIL_TEXT {
        return None;
    }
    // The longest proper prefix of `d[..=i]` that ends it.
    let mut border = vec![0usize; n];
    for i in 1..n {
        let mut k = border[i - 1];
        while k > 0 && d[i] != d[k] {
            k = border[k - 1];
        }
        if d[i] == d[k] {
            k += 1;
        }
        border[i] = k;
    }
    let step = |mut q: usize, c: char| loop {
        if q < n && d[q] == c {
            break q + 1;
        }
        if q == 0 {
            break 0;
        }
        q = border[q - 1];
    };
    let mut alphabet = d.clone();
    alphabet.sort_unstable();
    alphabet.dedup();
    // The states, then the start and the end.
    let (start, end) = (n, n + 1);
    let mut edges: Vec<Vec<Option<Re>>> = vec![vec![None; n + 2]; n + 2];
    edges[start][0] = Some(Re::Nil);
    for (q, row) in edges.iter_mut().enumerate().take(n) {
        let reads_on = d[..n - 1].iter().try_fold(q, |q, &c| {
            let q = step(q, c);
            (q < n).then_some(q)
        });
        if reads_on.is_some() {
            row[end] = Some(Re::Nil);
        }
        let mut to: Vec<Vec<char>> = vec![Vec::new(); n];
        for &c in &alphabet {
            let next = step(q, c);
            if next < n {
                to[next].push(c);
            }
        }
        for (next, chars) in to.into_iter().enumerate() {
            let label = if next == 0 {
                // Every character `text` does not hold starts it over.
                let others: Vec<(char, char)> = alphabet
                    .iter()
                    .filter(|c| !chars.contains(c))
                    .map(|&c| (c, c))
                    .collect();
                if others.is_empty() {
                    "[\\s\\S]".to_string()
                } else {
                    let mut class = String::from("[^");
                    for (c, _) in others {
                        push_class_char(&mut class, c);
                    }
                    class.push(']');
                    class
                }
            } else if chars.is_empty() {
                continue;
            } else {
                let ranges: Vec<(char, char)> = chars.iter().map(|&c| (c, c)).collect();
                class(&ranges, None).expect("a character")
            };
            row[next] = Re::or(row[next].take(), Re::Atom(label));
        }
    }
    // Each state taken out, the last first, leaves the paths through it
    // as the expressions of the edges around it.
    for k in (0..n).rev() {
        let looped = edges[k][k].take().map(Re::star).unwrap_or(Re::Nil);
        for i in (0..n + 2).filter(|&i| i != k) {
            let Some(into) = edges[i][k].take() else {
                continue;
            };
            for j in (0..n + 2).filter(|&j| j != k) {
                if let Some(out) = edges[k][j].clone() {
                    let path = Re::then(vec![into.clone(), looped.clone(), out]);
                    edges[i][j] = Re::or(edges[i][j].take(), path);
                }
            }
        }
        edges[k].fill(None);
    }
    let regex = edges[start][end].take()?.written();
    (regex.len() <= UNTIL_LONGEST).then_some(regex)
}

/// A regular expression as `until_regex` builds it.
#[derive(Clone, PartialEq)]
enum Re {
    /// The empty text.
    Nil,
    /// One character, or a class of them.
    Atom(String),
    Then(Vec<Re>),
    Or(Vec<Re>),
    Star(Box<Re>),
}

impl Re {
    fn then(parts: Vec<Re>) -> Re {
        let mut all: Vec<Re> = Vec::new();
        for part in parts {
            match part {
                Re::Nil => {}
                Re::Then(inner) => all.extend(inner),
                part => all.push(part),
            }
        }
        match all.len() {
            0 => Re::Nil,
            1 => all.pop().expect("one"),
            _ => Re::Then(all),
        }
    }

    fn or(was: Option<Re>, more: Re) -> Option<Re> {
        let Some(was) = was else {
            return Some(more);
        };
        let mut all: Vec<Re> = match was {
            Re::Or(parts) => parts,
            was => vec![was],
        };
        for part in match more {
            Re::Or(parts) => parts,
            more => vec![more],
        } {
            if !all.contains(&part) {
                all.push(part);
            }
        }
        Some(if all.len() == 1 {
            all.pop().expect("one")
        } else {
            Re::Or(all)
        })
    }

    fn star(self) -> Re {
        match self {
            Re::Nil => Re::Nil,
            star @ Re::Star(_) => star,
            // The empty text a star takes anyway.
            Re::Or(parts) => {
                let parts: Vec<Re> = parts.into_iter().filter(|p| *p != Re::Nil).collect();
                match parts.len() {
                    0 => Re::Nil,
                    1 => Re::Star(Box::new(parts.into_iter().next().expect("one"))),
                    _ => Re::Star(Box::new(Re::Or(parts))),
                }
            }
            re => Re::Star(Box::new(re)),
        }
    }

    fn written(&self) -> String {
        let mut out = String::new();
        self.write(&mut out);
        out
    }

    /// Written to stand alone: a choice in a group.
    fn write(&self, out: &mut String) {
        match self {
            Re::Nil => {}
            Re::Atom(atom) => out.push_str(atom),
            Re::Then(parts) => {
                for part in parts {
                    match part {
                        Re::Or(_) => part.write_group(out),
                        part => part.write(out),
                    }
                }
            }
            Re::Or(_) => self.write_group(out),
            Re::Star(inner) => {
                match &**inner {
                    Re::Atom(atom) => out.push_str(atom),
                    inner => inner.write_group(out),
                }
                out.push('*');
            }
        }
    }

    /// Written as one item, which a star or what follows cannot split:
    /// a choice of the empty text is its other choices made optional.
    fn write_group(&self, out: &mut String) {
        let Re::Or(parts) = self else {
            out.push_str("(?:");
            self.write(out);
            out.push(')');
            return;
        };
        let kept: Vec<&Re> = parts.iter().filter(|p| **p != Re::Nil).collect();
        out.push_str("(?:");
        for (at, part) in kept.iter().enumerate() {
            if at > 0 {
                out.push('|');
            }
            part.write(out);
        }
        out.push(')');
        if kept.len() < parts.len() {
            out.push('?');
        }
    }
}

/// A regular expression of `is_number_text`'s texts that hold no `avoid`,
/// but that it lets by a number too big to be finite, unless `finite`
/// bounds its digits so that each is. Each class leaves `avoid` out and
/// each form that writes it is dropped, which leaves exactly the texts
/// without it. Of those, only the ones `cases` leave as they are: `1E3` and
/// not `1e3` of `Uppercase`.
fn number_regex(avoid: Option<char>, finite: bool, cases: &[Case]) -> String {
    let of = |ranges: &[(char, char)]| class(&kept(ranges, cases), avoid);
    let space = of(SPACE).expect("more than one space");
    let digit = of(&[('0', '9')]).expect("more than one digit");
    let [int, exp, hex, oct, bin] = if finite {
        ["{1,200}", "{1,2}", "{1,200}", "{1,300}", "{1,1000}"]
    } else {
        ["+"; 5]
    };
    let sign = of(&[('+', '+'), ('-', '-')])
        .map(|sign| format!("{sign}?"))
        .unwrap_or_default();
    let mantissa = if avoid == Some('.') {
        format!("{digit}{int}")
    } else {
        format!("{digit}{int}(?:\\.{digit}*)?|\\.{digit}+")
    };
    let exponent = of(&[('E', 'E'), ('e', 'e')])
        .map(|e| format!("(?:{e}{sign}{digit}{exp})?"))
        .unwrap_or_default();
    let mut forms = vec![format!("{sign}(?:{mantissa}){exponent}")];
    forms.extend(radix_forms(avoid, [hex, oct, bin], cases));
    format!("(?:{space}*(?:{}){space}*|{space}+)", forms.join("|"))
}

/// A regular expression of exactly `is_bigint_text`'s texts that hold no
/// `avoid` and that `cases` leave as they are.
fn bigint_regex(avoid: Option<char>, cases: &[Case]) -> String {
    let mut forms = radix_forms(avoid, ["+"; 3], cases);
    if avoid != Some('0') {
        forms.push("0".to_string());
    }
    if let (Some(lead), Some(digit)) = (class(&[('1', '9')], avoid), class(&[('0', '9')], avoid)) {
        forms.push(format!("{lead}{digit}*"));
    }
    let sign = if avoid == Some('-') { "" } else { "-?" };
    format!("{sign}(?:{})", forms.join("|"))
}

/// The `ranges` that `cases` leave as they are after a text's first
/// character, which in a number or a bigint is no letter: each range is of
/// letters of one case, or of none.
fn kept(ranges: &[(char, char)], cases: &[Case]) -> Vec<(char, char)> {
    let cases: Vec<Case> = cases.iter().copied().filter(|case| case.whole()).collect();
    ranges
        .iter()
        .copied()
        .filter(|(from, _)| {
            let text = from.to_string();
            mapped(&cases, &text) == text
        })
        .collect()
}

/// A regular expression of texts of a cased `hole` that hold no `avoid`,
/// one character where `one`: of a number or bigint, every text the cases
/// leave as it is, a number's digits bounded as `number_regex` bounds them;
/// of any other string, those of ASCII. The rest of a string's keys it
/// leaves out, which a schema holds to its other rules.
fn cased_regex(hole: &Piece, avoid: Option<char>, one: bool) -> String {
    let (cases, inner) = cases_of(hole);
    let digit = class(&[('0', '9')], avoid).expect("more than one digit");
    match inner {
        Piece::Hole(_) => NOTHING.to_string(),
        Piece::Number | Piece::BigInt if one => digit,
        Piece::Number => number_regex(avoid, true, &cases),
        Piece::BigInt => bigint_regex(avoid, &cases),
        _ => {
            // The ASCII characters the cases, mapped one on another, leave
            // as they are, first or after it: a case maps each of them to
            // one character, and `Capitalize` and `Uncapitalize` only the
            // first.
            let kept = |first: bool| -> Vec<(char, char)> {
                let cases: Vec<Case> = cases
                    .iter()
                    .copied()
                    .filter(|case| first || case.whole())
                    .collect();
                let mut ranges: Vec<(char, char)> = Vec::new();
                for c in (0u8..=0x7f).map(char::from) {
                    let text = c.to_string();
                    if mapped(&cases, &text) == text {
                        match ranges.last_mut() {
                            Some((_, to)) if *to as u32 + 1 == c as u32 => *to = c,
                            _ => ranges.push((c, c)),
                        }
                    }
                }
                ranges
            };
            let first = class(&kept(true), avoid).expect("ASCII a case keeps");
            if one {
                return first;
            }
            let rest = class(&kept(false), avoid).expect("ASCII a case keeps");
            format!("(?:{first}{rest}*)?")
        }
    }
}

/// `0x1f`, `0o7` and `0b1` as regular expressions of texts holding no
/// `avoid` that `cases` leave as they are, each with its digits' count.
fn radix_forms(avoid: Option<char>, counts: [&str; 3], cases: &[Case]) -> Vec<String> {
    if avoid == Some('0') {
        return Vec::new();
    }
    type Ranges = &'static [(char, char)];
    let radixes: [(Ranges, Ranges); 3] = [
        (
            &[('X', 'X'), ('x', 'x')],
            &[('0', '9'), ('A', 'F'), ('a', 'f')],
        ),
        (&[('O', 'O'), ('o', 'o')], &[('0', '7')]),
        (&[('B', 'B'), ('b', 'b')], &[('0', '1')]),
    ];
    radixes
        .into_iter()
        .zip(counts)
        .filter_map(|((letter, digits), count)| {
            Some(format!(
                "0{}{}{count}",
                class(&kept(letter, cases), avoid)?,
                class(&kept(digits, cases), avoid)?
            ))
        })
        .collect()
}

/// A class of the characters `ranges` holds but `avoid`, or `None` when
/// that is none. A character a pattern gives a meaning to is escaped, and
/// one past ASCII's letters, digits and punctuation written `\uXXXX`, as
/// both ECMA-262 and Rust's `regex` read it.
fn class(ranges: &[(char, char)], avoid: Option<char>) -> Option<String> {
    let mut out = String::from("[");
    let mut any = false;
    let mut push = |out: &mut String, from: char, to: char| {
        any = true;
        push_class_char(out, from);
        if to != from {
            out.push('-');
            push_class_char(out, to);
        }
    };
    for &(from, to) in ranges {
        match avoid {
            Some(c) if from <= c && c <= to => {
                let below = char_before(c).filter(|_| c > from);
                let above = char_after(c).filter(|_| c < to);
                if let Some(below) = below {
                    push(&mut out, from, below);
                }
                if let Some(above) = above {
                    push(&mut out, above, to);
                }
            }
            _ => push(&mut out, from, to),
        }
    }
    out.push(']');
    any.then_some(out)
}

/// The character before `c`, past the surrogates, which are none; none
/// before NUL.
fn char_before(c: char) -> Option<char> {
    match c {
        '\0' => None,
        '\u{e000}' => Some('\u{d7ff}'),
        c => char::from_u32(c as u32 - 1),
    }
}

/// The character after `c`, past the surrogates; none after the last.
fn char_after(c: char) -> Option<char> {
    match c {
        '\u{d7ff}' => Some('\u{e000}'),
        c => char::from_u32(c as u32 + 1),
    }
}

/// `c` in a class: `\uXXXX` in the Basic Multilingual Plane and `\u{X}`
/// past it, both of which ECMA-262's unicode mode and Rust's `regex` read
/// as one code point.
fn push_class_char(out: &mut String, c: char) {
    if c.is_ascii_graphic() || c == ' ' {
        push_escaped(out, &c.to_string(), true);
    } else if (c as u32) <= 0xffff {
        out.push_str(&format!("\\u{:04X}", c as u32));
    } else {
        out.push_str(&format!("\\u{{{:X}}}", c as u32));
    }
}

/// The one character `text` is, if it is one.
fn single(text: &str) -> Option<char> {
    let mut chars = text.chars();
    chars.next().filter(|_| chars.next().is_none())
}

/// `text` into `regex`, each character a regular expression gives a
/// meaning to behind a backslash, which ECMA-262's unicode mode and Rust's
/// `regex` both read as the character itself: `-` only in a class, where
/// it means something, as unicode mode refuses `\-` elsewhere.
fn push_escaped(regex: &mut String, text: &str, in_class: bool) {
    for c in text.chars() {
        if "^$\\.*+?()[]{}|".contains(c) || (in_class && c == '-') {
            regex.push('\\');
        }
        regex.push(c);
    }
}

impl Pattern {
    /// The pattern as a type is written: a cased hole alone is tsc's
    /// string mapping type, written without the quotes a template's
    /// syntax has (`Uppercase<string> | undefined`).
    fn written(&self, names: Names) -> String {
        match &*self.0 {
            [hole @ Piece::Cased(..)] => hole_name(hole, names),
            _ => self.text(names),
        }
    }

    /// The pattern between backticks, each open hole as `names` says it. A
    /// cased hole alone is written as tsc writes it: `Uppercase<string>`.
    fn text(&self, names: Names) -> String {
        let mut text = String::from("`");
        match &*self.0 {
            [hole @ Piece::Cased(..)] => text.push_str(&hole_name(hole, names)),
            pieces => {
                for piece in pieces {
                    match piece {
                        Piece::Text(of) => text.push_str(of),
                        hole => {
                            text.push_str("${");
                            text.push_str(&hole_name(hole, names));
                            text.push('}');
                        }
                    }
                }
            }
        }
        text.push('`');
        text
    }

    /// Whether it is a cased hole alone, which tsc writes and orders as a
    /// string mapping type (`Uppercase<string>`), not as a template.
    pub(crate) fn is_cased(&self) -> bool {
        matches!(&*self.0, [Piece::Cased(..)])
    }

    /// The order tsc writes two templates in a union: by their texts, the
    /// one before each hole and the one after the last, then by their
    /// holes (`string`, `number`, `bigint`, then cased ones by the case's
    /// name, then type parameters as they are declared).
    fn written_cmp(&self, other: &Pattern) -> std::cmp::Ordering {
        fn split(pattern: &Pattern) -> (Vec<Vec<u16>>, Vec<&Piece>) {
            let mut texts = vec![Vec::new()];
            let mut holes = Vec::new();
            for piece in &pattern.0 {
                match piece {
                    Piece::Text(text) => texts
                        .last_mut()
                        .expect("a text before every hole")
                        .extend(text.encode_utf16()),
                    hole => {
                        holes.push(hole);
                        texts.push(Vec::new());
                    }
                }
            }
            (texts, holes)
        }
        fn hole_cmp(a: &Piece, b: &Piece) -> std::cmp::Ordering {
            let rank = |hole: &Piece| match hole {
                Piece::Text(_) | Piece::String => 0,
                Piece::Number => 1,
                Piece::BigInt => 2,
                Piece::Cased(..) => 3,
                Piece::Hole(_) => 4,
            };
            match (a, b) {
                (Piece::Hole(x), Piece::Hole(y)) => x.0.cmp(&y.0),
                (Piece::Cased(x, of_x), Piece::Cased(y, of_y)) => {
                    x.name().cmp(y.name()).then_with(|| hole_cmp(of_x, of_y))
                }
                _ => rank(a).cmp(&rank(b)),
            }
        }
        let (texts_a, holes_a) = split(self);
        let (texts_b, holes_b) = split(other);
        texts_a.cmp(&texts_b).then_with(|| {
            for (a, b) in holes_a.iter().zip(&holes_b) {
                let order = hole_cmp(a, b);
                if order.is_ne() {
                    return order;
                }
            }
            holes_a.len().cmp(&holes_b.len())
        })
    }
}

/// The pattern as `Arena::pattern_text` writes it, but for the names of its
/// open holes, which only the arena has.
impl std::fmt::Display for Pattern {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.text(&|_, _| "…".to_string()))
    }
}

/// A hole's type as tsc writes it in a template: `string`,
/// `` Uppercase<`${number}`> ``, an open one as `names` says.
fn hole_name(hole: &Piece, names: Names) -> String {
    match hole {
        Piece::Text(text) => text.to_string(),
        Piece::String => "string".to_string(),
        Piece::Number => "number".to_string(),
        Piece::BigInt => "bigint".to_string(),
        Piece::Hole(ty) => names(*ty, false),
        Piece::Cased(case, inner) => {
            let inner = match &**inner {
                Piece::Number | Piece::BigInt => format!("`${{{}}}`", hole_name(inner, names)),
                Piece::Hole(ty) => names(*ty, true),
                inner => hole_name(inner, names),
            };
            format!("{}<{inner}>", case.name())
        }
    }
}

/// Whether JavaScript reads `text` as a finite number (`+text`), as tsc
/// holds a `${number}` hole to: `1`, `2.5`, `1e3`, `0x10`, ` 42`, not ``
/// nor `1px` nor `1e400`. `+text` drops the white space around a number,
/// and reads white space alone as 0.
fn is_number_text(text: &str) -> bool {
    if text.is_empty() {
        return false;
    }
    // JavaScript's white space and line ends: U+0085 is none, U+FEFF is.
    let text = text.trim_matches(|c: char| (c.is_whitespace() && c != '\u{85}') || c == '\u{feff}');
    if text.is_empty() {
        return true;
    }
    for (prefix, radix) in [
        ("0x", 16),
        ("0X", 16),
        ("0o", 8),
        ("0O", 8),
        ("0b", 2),
        ("0B", 2),
    ] {
        if let Some(digits) = text.strip_prefix(prefix) {
            return !digits.is_empty()
                && digits.chars().all(|c| c.is_digit(radix))
                && digits
                    .chars()
                    .filter_map(|c| c.to_digit(radix))
                    .fold(0.0_f64, |value, digit| {
                        value * f64::from(radix) + f64::from(digit)
                    })
                    .is_finite();
        }
    }
    let unsigned = text.strip_prefix(['+', '-']).unwrap_or(text);
    let (mantissa, exponent) = match unsigned.find(['e', 'E']) {
        Some(at) => (&unsigned[..at], Some(&unsigned[at + 1..])),
        None => (unsigned, None),
    };
    let (whole, fraction) = mantissa.split_once('.').unwrap_or((mantissa, ""));
    let digits = |s: &str| s.chars().all(|c| c.is_ascii_digit());
    let mantissa_ok =
        (!whole.is_empty() || !fraction.is_empty()) && digits(whole) && digits(fraction);
    let exponent_ok = exponent.is_none_or(|e| {
        let e = e.strip_prefix(['+', '-']).unwrap_or(e);
        !e.is_empty() && digits(e)
    });
    mantissa_ok && exponent_ok && text.parse::<f64>().is_ok_and(f64::is_finite)
}

/// Whether JavaScript reads `text` followed by `n` as a bigint written in
/// place, a minus before it allowed, as tsc holds a `${bigint}` hole to:
/// `0`, `-12`, `0x1f`, not `01`, `1.0`, ` 1`, `+1`, `1_0` nor ``.
fn is_bigint_text(text: &str) -> bool {
    let text = text.strip_prefix('-').unwrap_or(text);
    for (prefix, radix) in [("0x", 16), ("0o", 8), ("0b", 2)] {
        // `get` and not `[..2]`: a character of more than one byte may
        // straddle the prefix's end, and is no digit of any radix.
        if text.len() > 2
            && let Some(head) = text.get(..2)
            && head.eq_ignore_ascii_case(prefix)
        {
            return text[2..].chars().all(|c| c.is_digit(radix));
        }
    }
    text == "0"
        || (text.starts_with(|c: char| ('1'..='9').contains(&c))
            && text.chars().all(|c| c.is_ascii_digit()))
}

/// A member's key as TypeScript writes it in an object type: quoted
/// where it is neither a name, a number nor a symbol (`"data-x"`).
fn key_text(field: &Field) -> std::borrow::Cow<'_, str> {
    let name = &*field.name;
    let mut chars = name.chars();
    let identifier = chars
        .next()
        .is_some_and(|c| c.is_alphabetic() || c == '_' || c == '$')
        && chars.all(|c| c.is_alphanumeric() || c == '_' || c == '$');
    if identifier || is_number_name(name) || field.symbol {
        name.into()
    } else {
        format!("{name:?}").into()
    }
}

impl Indexed {
    /// The index signatures: string, number, symbol, then the patterns.
    pub(crate) fn indexes(&self) -> impl Iterator<Item = Index> + '_ {
        self.string
            .iter()
            .chain(self.number.iter())
            .chain(self.symbol.iter())
            .copied()
            .chain(self.patterns.iter().map(|(_, index)| *index))
    }

    /// The index signatures the string key `name` reads, as tsc's
    /// `getApplicableIndexInfo` finds them: every one but the string one
    /// that covers it (the number one for a number's name, each pattern
    /// it is of), which it reads all at once; else the string one.
    pub(crate) fn indexes_of(&self, name: &str) -> Vec<Index> {
        let found: Vec<Index> = self
            .number
            .filter(|_| is_number_name(name))
            .into_iter()
            .chain(
                self.patterns
                    .iter()
                    .filter(|(pattern, _)| pattern.matches(name))
                    .map(|(_, index)| *index),
            )
            .collect();
        if found.is_empty() {
            self.string.into_iter().collect()
        } else {
            found
        }
    }

    /// The index signatures a key of the template `pattern` reads, as
    /// tsc's `getApplicableIndexInfos` finds them: the number one for a
    /// template of numbers and each pattern whose keys hold the
    /// template's, all at once; else the string one.
    pub(crate) fn pattern_indexes(&self, pattern: &Pattern) -> Vec<Index> {
        let found: Vec<Index> = self
            .number
            .filter(|_| pattern.is_number())
            .into_iter()
            .chain(
                self.patterns
                    .iter()
                    .filter(|(wide, _)| wide.covers(pattern))
                    .map(|(_, index)| *index),
            )
            .collect();
        if found.is_empty() {
            self.string.into_iter().collect()
        } else {
            found
        }
    }

    /// Whether what the string key `name` reads by an index signature is
    /// readonly, as each one it reads is; None where none covers it.
    pub(crate) fn index_readonly(&self, name: &str) -> Option<bool> {
        let found = self.indexes_of(name);
        (!found.is_empty()).then(|| found.iter().all(|index| index.readonly))
    }

    /// Takes on each index signature `other` has that this has not, as an
    /// interface does its base's.
    pub(crate) fn inherit(&mut self, other: &Indexed) {
        self.string = self.string.or(other.string);
        self.number = self.number.or(other.number);
        self.symbol = self.symbol.or(other.symbol);
        let mut patterns = self.patterns.to_vec();
        for (pattern, index) in other.patterns.iter() {
            if !patterns.iter().any(|(p, _)| p == pattern) {
                patterns.push((pattern.clone(), *index));
            }
        }
        self.patterns = patterns.into_boxed_slice();
    }

    /// Adds the index signature of the keys of `pattern`, in the place of
    /// one of the same pattern.
    pub(crate) fn add_pattern(&mut self, pattern: Pattern, index: Index) {
        let mut patterns = self.patterns.to_vec();
        patterns.retain(|(p, _)| *p != pattern);
        patterns.push((pattern, index));
        self.patterns = patterns.into_boxed_slice();
    }

    /// Whether it has an index signature.
    pub(crate) fn has_index(&self) -> bool {
        self.indexes().next().is_some()
    }

    /// The index signatures by their keys: string, number, symbol, then
    /// the patterns.
    pub(crate) fn keyed_indexes(&self) -> Vec<(Keys<'_>, Index)> {
        let mut keyed: Vec<(Keys<'_>, Index)> = Vec::new();
        keyed.extend(self.string.map(|index| (Keys::String, index)));
        keyed.extend(self.number.map(|index| (Keys::Number, index)));
        keyed.extend(self.symbol.map(|index| (Keys::Symbol, index)));
        keyed.extend(
            self.patterns
                .iter()
                .map(|(pattern, index)| (Keys::Pattern(pattern), *index)),
        );
        keyed
    }
}

/// The keys of one index signature.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Keys<'a> {
    String,
    Number,
    Symbol,
    Pattern(&'a Pattern),
}

impl Keys<'_> {
    /// Whether the index signature of `narrow`'s keys is held to this one
    /// (tsc's TS2413), as `isApplicableIndexType` tells: a string one
    /// holds a number one and every pattern, a number one
    /// `` `${number}` ``, and a pattern each other pattern it covers. A
    /// symbol is no other key.
    pub(crate) fn holds(&self, narrow: &Keys<'_>) -> bool {
        match (self, narrow) {
            (Keys::String, Keys::Number | Keys::Pattern(_)) => true,
            (Keys::Number, Keys::Pattern(pattern)) => pattern.is_number(),
            (Keys::Pattern(wide), Keys::Pattern(narrow)) => wide != narrow && wide.covers(narrow),
            _ => false,
        }
    }
}

/// Whether `name` is the text JavaScript makes of a number (`0`, `1.5`,
/// `-1`): a key a number index signature covers.
pub(crate) fn is_number_name(name: &str) -> bool {
    name.parse::<f64>()
        .is_ok_and(|value| number_key(value) == name)
}

/// The key a number names in an object, as the engine names it: `0x10` is
/// `16`, `1.0` is `1`.
pub(crate) fn number_key(value: f64) -> String {
    number_to_string(value)
}

/// What `put_templates` has found, and is in.
#[derive(Default)]
struct PutTemplates {
    found: bool,
    /// The types with names around what it reads.
    within: Vec<Ty>,
}

#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub(crate) struct Param {
    pub(crate) name: Box<str>,
    pub(crate) ty: Ty,
    pub(crate) optional: bool,
    /// The type as the file writes it (`real`), for a message.
    pub(crate) written: Option<Box<str>>,
}

#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub(crate) struct Sig {
    /// The type parameters it declares (`T` of `<T>(x: T) => T`), in the
    /// order written: what a call of it, and only of it, says.
    pub(crate) generics: Box<[Ty]>,
    pub(crate) params: Box<[Param]>,
    /// The element type of a rest parameter.
    pub(crate) rest: Option<Ty>,
    pub(crate) ret: Ty,
    /// What a type guard or an assertion function says of a parameter.
    pub(crate) guard: Option<Guard>,
}

/// A tuple type: what it holds at each place, and whether it is readonly.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub(crate) struct Tuple {
    pub(crate) elems: Box<[Elem]>,
    pub(crate) readonly: bool,
    /// What any of its elements is, an optional one's `undefined` too: the
    /// element type of the array it is read as where no place is known
    /// (`for … of`, `map`, a spread, an array type it goes to).
    pub(crate) elem: Ty,
    /// The array of `elem`, readonly where the tuple is.
    pub(crate) array: Ty,
    /// What its `length` is: each count it may hold, or `number` where a
    /// rest element makes any.
    pub(crate) length: Ty,
}

/// One place of a tuple.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(crate) struct Elem {
    /// A rest element's is that of each element it stands for.
    pub(crate) ty: Ty,
    pub(crate) place: Place,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(crate) enum Place {
    Required,
    /// `string?`: it may be left out, and is no `undefined` where it is
    /// given (`exactOptionalPropertyTypes`).
    Optional,
    /// `...string[]`: any number of them.
    Rest,
}

impl Tuple {
    /// How many elements it holds at least.
    pub(crate) fn required(&self) -> usize {
        self.elems
            .iter()
            .filter(|elem| elem.place == Place::Required)
            .count()
    }

    /// How many it holds at most, or None where a rest element makes any
    /// number.
    pub(crate) fn most(&self) -> Option<usize> {
        let rest = self.elems.iter().any(|elem| elem.place == Place::Rest);
        (!rest).then_some(self.elems.len())
    }

    /// Its elements where it holds `count`, which it may, or that many and
    /// maybe more: what an optional place and a rest stand for is there.
    pub(crate) fn of_length(&self, count: usize, more: bool) -> Vec<Elem> {
        let after = self.rest().map_or(0, |at| self.elems.len() - at - 1);
        let (head, tail) = self.elems.split_at(self.elems.len() - after);
        let there = |elem: &Elem| Elem {
            ty: elem.ty,
            place: Place::Required,
        };
        let head_count = count.saturating_sub(after);
        let rest = head.last().filter(|elem| elem.place == Place::Rest);
        let places = head.iter().filter(|elem| elem.place != Place::Rest);
        let mut elems: Vec<Elem> = places.clone().take(head_count).map(there).collect();
        if let Some(rest) = rest {
            elems.resize(head_count, there(rest));
        }
        if more {
            elems.extend(places.skip(head_count).copied());
            elems.extend(rest.copied());
        }
        elems.extend(tail.iter().copied());
        elems
    }

    /// Where its rest element is, if it has one: the places before it are
    /// counted from the start, those after it from the end.
    fn rest(&self) -> Option<usize> {
        self.elems.iter().position(|elem| elem.place == Place::Rest)
    }

    /// What it may hold at `at`, and whether it may be missing there: None
    /// where no element of it is.
    pub(crate) fn at(&self, at: usize) -> Option<(Vec<Ty>, bool)> {
        match self.rest() {
            // Each element after a rest is counted from the end, so an
            // index past the rest's start may be any of them. It is there
            // while it is short of every place but the rest
            // (`[number, ...string[], boolean]` has a second).
            Some(start) if at >= start => Some((
                self.elems[start..].iter().map(|elem| elem.ty).collect(),
                // Not `at + 1`: an index as large as `1e20` saturates to
                // usize::MAX.
                at >= self.elems.len() - 1,
            )),
            _ => self
                .elems
                .get(at)
                .map(|elem| (vec![elem.ty], elem.place != Place::Required)),
        }
    }

    /// Its member named by the index `at`, and whether it is optional:
    /// only a place before a rest is one, as TypeScript gives a tuple a
    /// member for each place it counts from the start
    /// (`[number, ...string[]]` has no `1`).
    pub(crate) fn member(&self, at: usize) -> Option<(Ty, bool)> {
        self.elems
            .get(at)
            .filter(|_| self.rest().is_none_or(|start| at < start))
            .map(|elem| (elem.ty, elem.place != Place::Required))
    }

    /// The place that the element at `at` of `given` elements goes into,
    /// as TypeScript lines up two tuples: those before its rest from the
    /// start, those after it from the end, and the rest takes what is
    /// left between them.
    pub(crate) fn place_of(&self, at: usize, given: usize) -> Option<Elem> {
        let Some(start) = self.rest() else {
            return self.elems.get(at).copied();
        };
        let end = self.elems.len() - start - 1;
        let from_end = given.checked_sub(at)?.checked_sub(1)?;
        let place = match (at < start, from_end < end) {
            (true, _) => at,
            (false, true) => self.elems.len() - 1 - from_end,
            (false, false) => start,
        };
        self.elems.get(place).copied()
    }

    /// Whether a tuple of `given`'s places has as many elements as this
    /// one needs and no more than it takes, each place where its own
    /// goes being left to `place_of`.
    pub(crate) fn holds_count(&self, given: &Tuple) -> bool {
        if given.required() < self.required() {
            return false;
        }
        match (self.most(), given.most()) {
            (Some(_), None) => false,
            (Some(most), Some(count)) => count <= most,
            (None, _) => true,
        }
    }
}

/// `v is T` (a type guard, which returns a boolean) or `asserts v is T`
/// (an assertion function, which returns only when it holds).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(crate) struct Guard {
    /// The parameter it narrows, by its place.
    pub(crate) param: usize,
    pub(crate) ty: Ty,
    pub(crate) asserts: bool,
}

impl Sig {
    pub(crate) fn required(&self) -> usize {
        self.params.iter().filter(|p| !p.optional).count()
    }
}

#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub(crate) enum Kind {
    Error,
    Unknown,
    Never,
    Undefined,
    Void,
    Boolean,
    Number,
    String,
    Color,
    Bool(bool),
    /// TypeScript's `object`.
    NonPrimitive,
    Null,
    /// TypeScript's `{}`.
    NonNullish,
    /// `symbol`.
    Symbol,
    /// A number literal type, by its bits.
    Num(u64),
    Str(Box<str>),
    /// A template literal type with a hole: the strings of its pattern.
    Template(Pattern),
    /// Two or more, flat, without duplicates, in order of [`Ty`].
    Union(Box<[Ty]>),
    /// An intersection of two or more types that are not all object types
    /// (`string & { unit: "px" }`, `` `a${string}` & `${string}b` ``,
    /// `T & { id: number }`), flat, in the order written: a value of it is
    /// of each. One of object types alone is an object type of all their
    /// members (`Arena::meet`).
    Meet(Box<[Ty]>),
    /// An object of a QML type, by its place in the checker's objects.
    Object(u32),
    /// A QML type as a value: `Text` of `Text.AlignLeft`.
    Type(u32),
    /// What a file imports `as` the name.
    Namespace(Box<str>),
    /// A TypeScript module as a value, by its key: what a file's `import
    /// "filter.ts" as Logic` and a module's `import * as` name.
    Module(Box<str>),
    /// A JavaScript file with no declarations beside it, as a value, by
    /// its key: what a file's `import "calc.js" as Calc` names. Nothing is
    /// read off it (`ts-boundary`).
    Script(Box<str>),
    /// A TypeScript object type. Its fields are in the order written.
    Record(Box<[Field]>),
    /// A TypeScript object type with an index signature.
    Indexed(Box<Indexed>),
    Array {
        elem: Ty,
        readonly: bool,
    },
    /// A TypeScript tuple: `[number, string?, ...boolean[]]`.
    Tuple(Box<Tuple>),
    Map {
        key: Ty,
        value: Ty,
    },
    Function(Box<Sig>),
    /// `Promise<T>`: what an async function gives, and `fetch`.
    Promise(Ty),
    /// `Generator<Y, R, unknown>`, `AsyncGenerator` where `asynchronous`:
    /// what a generator function's call gives, which yields `yields` and
    /// returns `returns`.
    Generator {
        yields: Ty,
        returns: Ty,
        asynchronous: bool,
    },
    /// `Iterator<Y>`, `AsyncIterator<Y>` where `asynchronous`: what goes
    /// over a value, giving `yields` one by one. `class` is the one of lib's
    /// that an array's, a string's or a `Map`'s own method makes
    /// (`ArrayIterator`), or `IterableIterator`: those are gone over
    /// themselves, which a plain `Iterator` is not.
    Iterator {
        yields: Ty,
        asynchronous: bool,
        class: Option<&'static str>,
    },
    /// An object of a class of the web's: a `Response`, a `Headers`.
    Web(Web),
    Global(Global),
    Method(Ty, Method),
    /// A value of an enum of a QML type: `Text.VAlignment`.
    Enum {
        object: u32,
        name: Box<str>,
    },
    /// One key of a QML type's enums, as written: `Text.AlignTop`.
    Key {
        object: u32,
        key: Box<str>,
    },
    /// An enum of a QML type named as a value, for its keys:
    /// `Image.FillMode` of `Image.FillMode.Stretch`.
    EnumNs {
        object: u32,
        name: Box<str>,
    },
    /// A type parameter of a function's signature, `T` of `given<T>`: `id`
    /// tells it from every other, `index` is its place in the list it is
    /// declared in, and `constraint` what it `extends` (`unknown` where
    /// nothing is written). A call puts what its arguments make of it in
    /// its place; elsewhere it is let by, as an error is.
    Param {
        id: u32,
        index: u32,
        name: Box<str>,
        constraint: Ty,
    },
    /// `NoInfer<T>`: the type parameter `T` (a `Param`), which a call
    /// infers nothing from where it stands, and puts what it infers
    /// elsewhere in its place (`Arena::substitute`). Elsewhere it is `T`.
    NoInfer(Ty),
    /// `Record<K, V>` of a type parameter `K`: no members until a call
    /// puts a type in `K`'s place, which makes it the record `Record` of
    /// that type is (`Arena::mapped`). Elsewhere it is let by, as an error
    /// is. `optional` and `readonly` are what `Partial` and `Readonly`
    /// around it give its members once it has them.
    Mapped {
        key: Ty,
        value: Ty,
        optional: bool,
        readonly: bool,
    },
}

impl Kind {
    /// An object type's fields and index signatures: a `Record` is one with
    /// no index signature.
    pub(crate) fn shape(&self) -> Option<(&[Field], Option<Index>, Option<Index>)> {
        match self {
            Kind::Record(fields) => Some((fields, None, None)),
            Kind::Indexed(indexed) => Some((&indexed.fields, indexed.string, indexed.number)),
            _ => None,
        }
    }

    /// Whether what an object type's index signatures give the string key
    /// `name` is readonly (`Indexed::index_readonly`).
    pub(crate) fn index_readonly(&self, name: &str) -> Option<bool> {
        match self {
            Kind::Indexed(indexed) => indexed.index_readonly(name),
            _ => None,
        }
    }

    /// An object type's index signatures by key: none of a `Record`.
    pub(crate) fn keyed(&self) -> Option<&Indexed> {
        static NONE: std::sync::OnceLock<Indexed> = std::sync::OnceLock::new();
        match self {
            Kind::Record(_) => Some(NONE.get_or_init(Indexed::default)),
            Kind::Indexed(indexed) => Some(indexed),
            _ => None,
        }
    }
}

/// The most members looked through one by one for a name; an object type
/// of more has them in order by name (`Arena::position`).
pub(crate) const FEW: usize = 16;

/// Every type the checker has made for one file.
pub(crate) struct Arena {
    kinds: Vec<Kind>,
    /// Each type by itself, so that a lone type's members are a slice.
    alone: Vec<Ty>,
    index: HashMap<Kind, Ty>,
    /// Whether each type has a type parameter in it.
    generic: Vec<bool>,
    /// The type parameters made so far, for the next one's `id`.
    params: u32,
    /// The arrays with no type parameter in them made so far: each has
    /// a member made for every name in `wanted`.
    arrays: Vec<Ty>,
    /// Each name of an array's member (`builtins::array_member_name`)
    /// that an object type made so far has a field of. Only such a field
    /// holds an array to one of its members, so no other is made.
    wanted: Vec<&'static str>,
    /// Each array's members named in `wanted`, as
    /// `builtins::array_member_value` types them. They are made here, as
    /// types are made, because `Checker::takes` makes no type and holds
    /// an array's methods to what they take and give where an object type
    /// is wanted; that object type was made first, so its names are
    /// wanted.
    array_members: HashMap<Ty, Vec<(&'static str, Ty)>>,
    /// Each primitive's method (`Ty::STRING`, `Ty::NUMBER`, `Ty::BOOLEAN`)
    /// that an object type made so far has a field of, as the function it
    /// is as a value: made here for `Checker::takes`, which makes no type,
    /// as `array_members` are.
    primitive_members: HashMap<(Ty, &'static str), Ty>,
    /// The names `primitive_members` has made.
    primitive_wanted: Vec<&'static str>,
    /// The types of the library's own with no type parameter in them made
    /// so far, as `arrays` are: a `Map`, a `Promise`, the web's, `Math`.
    libraries: Vec<Ty>,
    /// The names object types made so far have fields of.
    named: Vec<Box<str>>,
    /// `named`, to look one up in.
    named_once: HashSet<Box<str>>,
    /// Each member of `libraries`' that `named` names, as
    /// `builtins::library_member_value` types it, made as `array_members`
    /// are and for the same reason.
    library_members: HashMap<Ty, Vec<(Box<str>, Ty)>>,
    /// `() => string`: any object's `toString`, made with the arena for
    /// `Checker::takes`, which makes no type.
    to_string: Ty,
    /// What each member of TypeScript's `Object` is on any object that has
    /// no other, made with the arena for the same reason.
    object_given: Vec<(&'static str, Ty)>,
    /// The `valueOf` of a string, a number, a boolean and a symbol, by the
    /// type each is of, made with the arena for the same reason.
    values_of: Vec<(Ty, Ty)>,
    /// The name of each interface's type: a type of its own, apart from
    /// the type `{ … }` of the same members (see `interface`).
    interfaces: HashMap<Ty, Box<str>>,
    /// Each interface's type by the object type of its members, its name
    /// and the type arguments it was given.
    declared: HashMap<Declared, Ty>,
    /// The type parameters of each generic interface and generic type
    /// alias, by the type it declares (see `declare_generic`).
    generic_declared: HashMap<Ty, Generic>,
    /// What each generic alias is an alias of, its parameters in it.
    aliased: HashMap<Ty, Ty>,
    /// Each interface given type arguments: the generic interface it is
    /// of, and the arguments (see `instantiate`).
    instances: HashMap<Ty, (Ty, Box<[Ty]>)>,
    /// The places of the fields of each object type of more than `FEW`, in
    /// order by key.
    by_name: HashMap<Ty, std::rc::Rc<[u32]>>,
    /// The library's `ArrayLike`, once a type names it (see `array_like`).
    array_like: Option<Ty>,
    /// What each intersection of object types is made of: like an
    /// interface's, a type of its own, apart from the one written
    /// `{ … }` with all their members (see `meet`).
    meets: HashMap<Ty, Met>,
    /// Each intersection by its parts, one of object types alone or not.
    met: HashMap<Box<[Ty]>, Ty>,
    /// The object type of the object types in each `Kind::Meet` that has
    /// any: their intersection, or the one there is.
    joint: HashMap<Ty, Ty>,
    /// Each `Kind::Meet` that no value is of, as `Met::never` says it of an
    /// intersection of object types.
    valueless: HashSet<Ty>,
    /// The `keyof` of each array and tuple type asked for, and the other
    /// way round (see `keyof`).
    keyof: HashMap<Ty, Ty>,
    keyof_of: HashMap<Ty, Ty>,
    /// What each template with a type parameter in it extends, made with it
    /// for `Checker::takes`, which makes no type (see `template_base`).
    bases: HashMap<Ty, Ty>,
    /// How many types a template was to make when a type was last put in a
    /// type parameter's place, where they are more than it may: whoever put
    /// it there takes this and says so at what is written.
    pub(crate) overflow: Option<usize>,
    /// The types that refer to themselves.
    circles: Circles,
}

/// Why a type is no hole of a template.
pub(crate) enum Unfit {
    /// It is an error, or holds one: let by.
    Open,
    /// No template takes it.
    Misfit,
}

/// The most types a template may be a union of: tsc's own limit.
pub(crate) const MOST_PATTERNS: usize = 100_000;

/// How far a chain of type parameters that extend each other is followed.
const MOST_BOUNDS: u32 = 16;

/// An interface by the object type of its members, its name and the
/// type arguments it was given.
type Declared = (Ty, Box<str>, Box<[Ty]>);

/// What a generic interface or type alias declares its type parameters
/// as: each parameter, and the default written for it.
#[derive(Clone)]
struct Generic {
    params: Box<[Ty]>,
    defaults: Box<[Option<Ty>]>,
}

/// An intersection of object types.
#[derive(Clone)]
struct Met {
    /// In the order written; no union and no intersection among them.
    parts: Box<[Ty]>,
    /// Whether no value is of it: a member a literal type tells it by has
    /// no type left (`{ kind: "a" } & { kind: "b" }`), where tsc makes it
    /// `never`.
    never: bool,
    /// Whether one of them is an interface, which has no index signature
    /// it was not given.
    interface: bool,
}

/// The most terms an intersection of unions may be a union of: tsc's own
/// limit, past which it says the type is too complex.
pub(crate) const MEET_MOST: usize = 100_000;

impl Arena {
    pub(crate) fn new() -> Self {
        let mut arena = Arena {
            kinds: Vec::new(),
            alone: Vec::new(),
            index: HashMap::new(),
            generic: Vec::new(),
            params: 0,
            arrays: Vec::new(),
            wanted: Vec::new(),
            array_members: HashMap::new(),
            primitive_members: HashMap::new(),
            primitive_wanted: Vec::new(),
            libraries: Vec::new(),
            named: Vec::new(),
            named_once: HashSet::new(),
            library_members: HashMap::new(),
            to_string: Ty::ERROR,
            object_given: Vec::new(),
            values_of: Vec::new(),
            interfaces: HashMap::new(),
            declared: HashMap::new(),
            generic_declared: HashMap::new(),
            aliased: HashMap::new(),
            instances: HashMap::new(),
            by_name: HashMap::new(),
            array_like: None,
            meets: HashMap::new(),
            met: HashMap::new(),
            joint: HashMap::new(),
            valueless: HashSet::new(),
            keyof: HashMap::new(),
            keyof_of: HashMap::new(),
            bases: HashMap::new(),
            overflow: None,
            circles: Circles::default(),
        };
        for kind in [
            Kind::Error,
            Kind::Unknown,
            Kind::Never,
            Kind::Undefined,
            Kind::Void,
            Kind::Boolean,
            Kind::Number,
            Kind::String,
            Kind::Color,
            Kind::Bool(true),
            Kind::Bool(false),
            Kind::NonPrimitive,
            Kind::Null,
            Kind::NonNullish,
            Kind::Symbol,
        ] {
            arena.intern(kind);
        }
        arena.to_string = super::builtins::to_string(&mut arena);
        for name in super::builtins::OBJECT_MEMBERS {
            if let Some(member) = super::builtins::object_member(&mut arena, name) {
                arena.object_given.push((*name, member));
            }
        }
        arena.values_of = super::builtins::values_of(&mut arena);
        arena
    }

    /// `() => string`, what `toString` is on any object that has no other.
    pub(crate) fn to_string(&self) -> Ty {
        self.to_string
    }

    /// What `name` is on any object that has no other: a member of
    /// TypeScript's `Object`, which every value but `null` and `undefined`
    /// has.
    pub(crate) fn object_given(&self, name: &str) -> Option<Ty> {
        let mut given = self.object_given.iter();
        given.find(|(member, _)| *member == name).map(|(_, ty)| *ty)
    }

    /// What `valueOf` is on a string, a number, a boolean or a symbol, a
    /// literal one too: it gives the type the value is of. None for any
    /// other, whose `valueOf` is [`Arena::object_given`]'s.
    pub(crate) fn value_of(&self, ty: Ty) -> Option<Ty> {
        let of = match self.kind(ty) {
            Kind::String | Kind::Str(_) | Kind::Template(_) | Kind::Color => Ty::STRING,
            Kind::Number | Kind::Num(_) => Ty::NUMBER,
            Kind::Boolean | Kind::Bool(_) => Ty::BOOLEAN,
            Kind::Symbol => Ty::SYMBOL,
            _ => return None,
        };
        let mut values = self.values_of.iter();
        values.find(|(value, _)| *value == of).map(|(_, ty)| *ty)
    }

    pub(crate) fn kind(&self, ty: Ty) -> &Kind {
        if self.has_bare() {
            self.peek(ty);
        }
        &self.kinds[ty.0 as usize]
    }

    pub(crate) fn intern(&mut self, kind: Kind) -> Ty {
        if let Some(ty) = self.index.get(&kind) {
            return *ty;
        }
        let ty = Ty(self.kinds.len() as u32);
        let generic = self.has_param(&kind);
        self.kinds.push(kind.clone());
        self.alone.push(ty);
        self.generic.push(generic);
        self.order_fields(ty, &kind);
        self.index.insert(kind, ty);
        self.make_array_members(ty, generic);
        if generic && let Kind::Template(pattern) = self.kind(ty) {
            let pattern = pattern.clone();
            let base = self.make_template_base(&pattern);
            self.bases.insert(ty, base);
        }
        ty
    }

    /// The type of `kind`, where one was made.
    pub(crate) fn known(&self, kind: &Kind) -> Option<Ty> {
        self.index.get(kind).copied()
    }

    /// Keeps the fields of `ty`, which is `kind`, in order by key, if it is
    /// an object type of more than a few.
    fn order_fields(&mut self, ty: Ty, kind: &Kind) {
        let Some((fields, ..)) = kind.shape().filter(|(fields, ..)| fields.len() > FEW) else {
            return;
        };
        let mut order: Vec<u32> = (0..fields.len() as u32).collect();
        // Stable, so the first of two of one key is found, as by a scan.
        order.sort_by_key(|&at| fields[at as usize].key());
        self.by_name.insert(ty, order.into());
    }

    /// Keeps the fields of `like`, a type of its own of `ty`'s members, in
    /// the order `ty`'s are.
    fn keep_order(&mut self, ty: Ty, like: Ty) {
        if let Some(order) = self.by_name.get(&ty) {
            let order = order.clone();
            self.by_name.insert(like, order);
        }
    }

    /// The place among the fields of `ty` of the one of the key `name`, a
    /// symbol's where `symbol` is: none of what is no object type.
    pub(crate) fn position(&self, ty: Ty, name: &str, symbol: bool) -> Option<usize> {
        let (fields, ..) = self.kind(ty).shape()?;
        let key = (symbol, name);
        if fields.len() <= FEW {
            return fields.iter().position(|field| field.key() == key);
        }
        let order = self.by_name.get(&ty)?;
        let at = order.partition_point(|&at| fields[at as usize].key() < key);
        let at = *order.get(at)? as usize;
        (fields[at].key() == key).then_some(at)
    }

    /// The field of the object type `ty` of the key of `field`.
    pub(crate) fn same_field(&self, ty: Ty, field: &Field) -> Option<&Field> {
        self.field(ty, &field.name, field.symbol)
    }

    /// The field of the object type `ty` of the key `name`, a symbol's
    /// where `symbol` is.
    pub(crate) fn field(&self, ty: Ty, name: &str, symbol: bool) -> Option<&Field> {
        let at = self.position(ty, name, symbol)?;
        self.kind(ty).shape().map(|(fields, ..)| &fields[at])
    }

    /// Makes the members of `ty`'s that some object type wants, if it is
    /// an array or of the library's own, or each one's member `ty` is the
    /// first object type to want, if it is one. Only of a type with no type
    /// parameter: `map`'s `U[]` has a `map` of its own, and so on without
    /// end.
    fn make_array_members(&mut self, ty: Ty, generic: bool) {
        match self.kind(ty) {
            Kind::Array { .. } if !generic => {
                self.arrays.push(ty);
                // Indexed, as making one may want another name.
                let mut at = 0;
                while let Some(&name) = self.wanted.get(at) {
                    self.make_array_member(ty, name);
                    at += 1;
                }
            }
            Kind::Map { .. } | Kind::Promise(_) | Kind::Web(_) | Kind::Global(_) if !generic => {
                self.libraries.push(ty);
                let mut at = 0;
                while let Some(name) = self.named.get(at).cloned() {
                    self.make_library_member(ty, &name);
                    at += 1;
                }
            }
            kind @ (Kind::Record(_) | Kind::Indexed(_)) => {
                let Some((fields, _, _)) = kind.shape() else {
                    return;
                };
                let names: Vec<&'static str> = fields
                    .iter()
                    .filter_map(|field| super::builtins::array_member_name(&field.name))
                    .filter(|name| !self.wanted.contains(name))
                    .collect();
                let primitive: Vec<&'static str> = fields
                    .iter()
                    .filter_map(|field| super::builtins::primitive_method_name(&field.name))
                    .filter(|name| !self.primitive_wanted.contains(name))
                    .collect();
                let named: Vec<Box<str>> = fields
                    .iter()
                    .filter(|field| !field.symbol && !self.named_once.contains(&field.name))
                    .map(|field| field.name.clone())
                    .collect();
                for name in named {
                    if !self.named_once.insert(name.clone()) {
                        continue;
                    }
                    self.named.push(name.clone());
                    let mut at = 0;
                    while let Some(&library) = self.libraries.get(at) {
                        self.make_library_member(library, &name);
                        at += 1;
                    }
                }
                for name in primitive {
                    if self.primitive_wanted.contains(&name) {
                        continue;
                    }
                    self.primitive_wanted.push(name);
                    for (receiver, member) in super::builtins::primitive_member_values(self, name) {
                        self.primitive_members.insert((receiver, name), member);
                    }
                }
                for name in names {
                    if self.wanted.contains(&name) {
                        continue;
                    }
                    self.wanted.push(name);
                    // Indexed, as making one may make another array.
                    let mut at = 0;
                    while let Some(&array) = self.arrays.get(at) {
                        self.make_array_member(array, name);
                        at += 1;
                    }
                }
            }
            _ => {}
        }
    }

    fn make_array_member(&mut self, array: Ty, name: &'static str) {
        // An array made, or a name wanted, while one of its members is
        // made makes the members it can already.
        if self.member_of_array(array, name).is_some() || self.array_waits(array) {
            return;
        }
        if let Some(member) = super::builtins::array_member_value(self, array, name) {
            self.array_members
                .entry(array)
                .or_default()
                .push((name, member));
        }
    }

    fn make_library_member(&mut self, library: Ty, name: &str) {
        if self.member_of_library(library, name).is_some() {
            return;
        }
        if let Some(member) = super::builtins::library_member_value(self, library, name) {
            self.library_members
                .entry(library)
                .or_default()
                .push((name.into(), member));
        }
    }

    /// `library.name`, of a `Map`, a `Promise`, an object of the web's or a
    /// global with no type parameter in it, a method as the function it is
    /// as a value, where an object type made so far has a field `name`.
    pub(crate) fn member_of_library(&self, library: Ty, name: &str) -> Option<Ty> {
        let members = self.library_members.get(&library)?;
        members
            .iter()
            .find(|(member, _)| **member == *name)
            .map(|(_, ty)| *ty)
    }

    /// The method `name` of the primitive `receiver` (`Ty::STRING`,
    /// `Ty::NUMBER` or `Ty::BOOLEAN`) as the function it is as a value,
    /// where an object type made so far has a field `name`.
    pub(crate) fn member_of_primitive(&self, receiver: Ty, name: &str) -> Option<Ty> {
        let name = super::builtins::primitive_method_name(name)?;
        self.primitive_members.get(&(receiver, name)).copied()
    }

    /// `array.name`, of an array with no type parameter in it, as the
    /// function it is as a value, and its `toString`, where an object type
    /// made so far has a field `name`.
    pub(crate) fn member_of_array(&self, array: Ty, name: &str) -> Option<Ty> {
        let members = self.array_members.get(&array)?;
        members
            .iter()
            .find(|(member, _)| *member == name)
            .map(|(_, ty)| *ty)
    }

    fn has_param(&self, kind: &Kind) -> bool {
        let of = |ty: &Ty| self.generic[ty.0 as usize];
        match kind {
            Kind::Param { .. } | Kind::NoInfer(_) => true,
            Kind::Union(parts) | Kind::Meet(parts) => parts.iter().any(of),
            Kind::Template(pattern) => pattern.open_holes().any(|ty| of(&ty)),
            Kind::Record(fields) => fields.iter().any(|f| of(&f.ty)),
            Kind::Indexed(indexed) => {
                indexed.fields.iter().any(|f| of(&f.ty))
                    || indexed.indexes().any(|index| of(&index.value))
            }
            Kind::Array { elem, .. } => of(elem),
            Kind::Tuple(tuple) => tuple.elems.iter().any(|elem| of(&elem.ty)),
            Kind::Map { key, value } | Kind::Mapped { key, value, .. } => of(key) || of(value),
            Kind::Promise(value) => of(value),
            Kind::Generator {
                yields, returns, ..
            } => of(yields) || of(returns),
            Kind::Iterator { yields, .. } => of(yields),
            Kind::Function(sig) => {
                sig.params.iter().any(|p| of(&p.ty))
                    || sig.rest.as_ref().is_some_and(of)
                    || of(&sig.ret)
                    || sig.guard.as_ref().is_some_and(|g| of(&g.ty))
            }
            _ => false,
        }
    }

    /// The object type `ty` as the interface `name` declares it: a type
    /// of its own with `ty`'s members, which has no index signature it was
    /// not given, where TypeScript gives a type written `{ … }` one of what
    /// its members read. What is not an object type is itself. A type made
    /// again from its members (widened, mapped) is the type `{ … }`.
    pub(crate) fn interface(&mut self, ty: Ty, name: &str) -> Ty {
        self.interface_of(ty, name, &[])
    }

    /// `interface`, of the interface `name` given the type `arguments`:
    /// a type of its own for each list of them, which TypeScript writes
    /// with them (`Box<string>`).
    fn interface_of(&mut self, ty: Ty, name: &str, arguments: &[Ty]) -> Ty {
        if self.kind(ty).shape().is_none() {
            return ty;
        }
        let key = (ty, Box::<str>::from(name), Box::<[Ty]>::from(arguments));
        if let Some(found) = self.declared.get(&key) {
            return *found;
        }
        let interface = Ty(self.kinds.len() as u32);
        let kind = self.kind(ty).clone();
        // One whose argument is a type parameter is generic in it even
        // where no member reads it, so that what stands in for it names
        // the interface with what it is.
        let generic = self.generic[ty.0 as usize] || arguments.iter().any(|a| self.is_generic(*a));
        self.keep_order(ty, interface);
        self.kinds.push(kind);
        self.alone.push(interface);
        self.generic.push(generic);
        self.interfaces.insert(interface, key.1.clone());
        self.declared.insert(key, interface);
        interface
    }

    /// The union `keys` as the `keyof` of the array or tuple type `of`: a
    /// type of its own with `keys`' parts, which a message writes
    /// `keyof string[]`, as TypeScript does, where forty names would say
    /// less. A union made with it is of its parts and has no such name.
    // DECISION: a `keyof` of an object type is still written as its names,
    // where TypeScript writes `keyof O`: they are the program's own, and
    // say what may stand there.
    pub(crate) fn keyof(&mut self, keys: Ty, of: Ty) -> Ty {
        if let Some(found) = self.keyof.get(&of) {
            return *found;
        }
        // What takes a type parameter's place is not put into the name.
        if self.is_generic(of) || !matches!(self.kind(keys), Kind::Union(_)) {
            return keys;
        }
        let named = Ty(self.kinds.len() as u32);
        let kind = self.kind(keys).clone();
        self.kinds.push(kind);
        self.alone.push(named);
        self.generic.push(self.generic[keys.0 as usize]);
        self.keyof.insert(of, named);
        self.keyof_of.insert(named, of);
        named
    }

    /// The interface `name` whose members are `ty`, generic in `params`
    /// with the `defaults` written for them: read with type arguments, it
    /// is `instantiate`d.
    pub(crate) fn generic_interface(
        &mut self,
        ty: Ty,
        name: &str,
        params: Vec<Ty>,
        defaults: Vec<Option<Ty>>,
    ) -> Ty {
        if params.is_empty() {
            return self.interface(ty, name);
        }
        let interface = self.interface_of(ty, name, &params);
        if interface == ty {
            return ty;
        }
        self.instances
            .insert(interface, (interface, params.clone().into_boxed_slice()));
        self.declare_generic(interface, params, defaults);
        interface
    }

    /// The type alias of `ty` generic in `params`, with the `defaults`
    /// written for them: a type of its own, which stands for the alias
    /// until it is `instantiate`d. `ty` may be no generic's own: it need not
    /// read a parameter (`type Id<T> = number`), and the alias takes as many
    /// arguments still.
    pub(crate) fn generic_alias(
        &mut self,
        ty: Ty,
        params: Vec<Ty>,
        defaults: Vec<Option<Ty>>,
    ) -> Ty {
        if params.is_empty() {
            return ty;
        }
        let alias = Ty(self.kinds.len() as u32);
        let kind = self.kind(ty).clone();
        self.kinds.push(kind);
        self.alone.push(alias);
        self.generic.push(self.generic[ty.0 as usize]);
        self.keep_order(ty, alias);
        self.declare_generic(alias, params, defaults);
        self.aliased.insert(alias, ty);
        alias
    }

    fn declare_generic(&mut self, ty: Ty, params: Vec<Ty>, defaults: Vec<Option<Ty>>) {
        self.generic_declared.insert(
            ty,
            Generic {
                params: params.into_boxed_slice(),
                defaults: defaults.into_boxed_slice(),
            },
        );
    }

    /// How many type arguments the generic interface or type alias `ty`
    /// takes: from as many as come before its last without a default to
    /// all of them (tsc's TS2314 and TS2707). None where it is no generic.
    pub(crate) fn type_arity(&self, ty: Ty) -> Option<(usize, usize)> {
        let generic = self.generic_declared.get(&ty)?;
        let least = generic
            .defaults
            .iter()
            .rposition(Option::is_none)
            .map_or(0, |at| at + 1);
        Some((least, generic.params.len()))
    }

    /// The generic interface or type alias `declared` given the type
    /// `arguments`: each of its type parameters what the argument in its
    /// place is, else its default, else what lets anything by (where the
    /// type is written, too few are said, and the type lets anything by
    /// whole). What is no generic is itself.
    pub(crate) fn instantiate(&mut self, declared: Ty, arguments: &[Ty]) -> Ty {
        let Some(generic) = self.generic_declared.get(&declared).cloned() else {
            return declared;
        };
        let mut put: Vec<(Ty, Ty)> = Vec::with_capacity(generic.params.len());
        for (at, &param) in generic.params.iter().enumerate() {
            let argument = match (arguments.get(at), generic.defaults.get(at)) {
                (Some(&argument), _) => argument,
                // A default may read the parameters before it
                // (`<A, B = A>`).
                (None, Some(&Some(default))) => self.substitute(default, &|p| {
                    put.iter().find(|(q, _)| *q == p).map(|(_, ty)| *ty)
                }),
                (None, _) => Ty::ERROR,
            };
            put.push((param, argument));
        }
        let arguments: Vec<Ty> = put.iter().map(|(_, ty)| *ty).collect();
        if let Some(given) = self.circular_given(declared, &arguments) {
            return given;
        }
        let name = self.interface_name(declared).map(Box::<str>::from);
        // The members as the type `{ … }`, as `substitute` makes them.
        let members = match name {
            Some(_) => {
                let kind = self.kind(declared).clone();
                self.intern(kind)
            }
            None => self.aliased.get(&declared).copied().unwrap_or(declared),
        };
        let members = self.substitute(members, &|p| {
            put.iter().find(|(q, _)| *q == p).map(|(_, ty)| *ty)
        });
        let Some(name) = name else {
            return members;
        };
        // Each default is kept as an argument, as tsc names the type
        // (`Labelled<number, string>` for `Labelled<number>`).
        let interface = self.interface_of(members, &name, &arguments);
        if interface != members {
            self.instances
                .insert(interface, (declared, arguments.into_boxed_slice()));
        }
        interface
    }

    /// lib's `interface ArrayLike<T> { readonly length: number;
    /// readonly [n: number]: T }`, of `elem`: an interface as a module's own
    /// generic one is, so that it keeps its name where a generic function
    /// or alias that reads it is given its arguments.
    pub(crate) fn array_like(&mut self, elem: Ty) -> Ty {
        let declared = match self.array_like {
            Some(declared) => declared,
            None => {
                let param = self.param("T", 0, Ty::UNKNOWN);
                let members = self.object(Indexed {
                    fields: Box::new([Field {
                        name: "length".into(),
                        ty: Ty::NUMBER,
                        optional: false,
                        readonly: true,
                        symbol: false,
                        numeric: false,
                    }]),
                    number: Some(Index {
                        value: param,
                        readonly: true,
                    }),
                    ..Indexed::default()
                });
                let declared =
                    self.generic_interface(members, "ArrayLike", vec![param], vec![None]);
                self.array_like = Some(declared);
                declared
            }
        };
        self.instantiate(declared, &[elem])
    }

    /// Whether `ty` is an interface, which a type alias that refers to
    /// itself is not, though it is written by its name too.
    pub(crate) fn is_interface(&self, ty: Ty) -> bool {
        self.interfaces.contains_key(&ty) && !self.is_circular_alias(ty)
    }

    /// The name of the interface `ty` is, if it is one, or of the type
    /// alias that refers to itself.
    pub(crate) fn interface_name(&self, ty: Ty) -> Option<&str> {
        self.interfaces.get(&ty).map(|name| &**name)
    }

    /// `types[0] & types[1] & …` as tsc makes an intersection. Unions among
    /// them are met part by part; `never` takes it all, `unknown` is
    /// nothing, and so is `{}` beside a type that is neither `null` nor
    /// `undefined`; two primitives are the narrower one or `never`. What is
    /// left stays as it was written, each type once.
    ///
    /// Object types make an object type of all their members, a member of
    /// more than one the intersection of its types, optional and readonly
    /// where it is so in each, and so for index signatures of the same
    /// keys. Everything that reads an object type reads that one; what it
    /// was made of (`met_parts`) is what writes it and what a value given to
    /// it is held to, one by one.
    // DECISION: past tsc's limit of terms (TS2590) the type is let by, as an
    // error is.
    pub(crate) fn meet(&mut self, types: impl IntoIterator<Item = Ty>) -> Ty {
        let types: Vec<Ty> = types.into_iter().collect();
        match self.waits(true, &types) {
            Some(open) => open,
            None => self.meet_known(types),
        }
    }

    /// `meet` of what is known.
    fn meet_known(&mut self, types: Vec<Ty>) -> Ty {
        if types.contains(&Ty::ERROR) {
            return Ty::ERROR;
        }
        let mut terms: Vec<Vec<Ty>> = vec![Vec::new()];
        for ty in types {
            let mut next: Vec<Vec<Ty>> = Vec::new();
            for term in &terms {
                for &part in self.parts(ty) {
                    let mut parts = term.clone();
                    let more = self.met_parts(part).unwrap_or(std::slice::from_ref(&part));
                    for more in more {
                        if !parts.contains(more) {
                            parts.push(*more);
                        }
                    }
                    if let Some(parts) = self.reduced(parts) {
                        next.push(parts);
                    }
                    if next.len() > MEET_MOST {
                        return Ty::ERROR;
                    }
                }
            }
            terms = next;
        }
        let many = terms.len() > 1;
        let mut met: Vec<Ty> = Vec::with_capacity(terms.len());
        for term in terms {
            let ty = self.meet_term(term);
            if !many || !self.is_never(ty) {
                met.push(ty);
            }
        }
        self.union(met)
    }

    /// The types of one term of an intersection without those another of
    /// them makes needless, or None where no value is of them all.
    pub(crate) fn reduced(&self, mut parts: Vec<Ty>) -> Option<Vec<Ty>> {
        parts.retain(|ty| *ty != Ty::UNKNOWN);
        if parts.contains(&Ty::NEVER) {
            return None;
        }
        // What a type parameter stands for is not known yet, so it is held
        // against nothing here; a call meets what it puts in its place.
        let open = |ty: Ty| {
            matches!(
                self.kind(ty),
                Kind::Param { .. } | Kind::NoInfer(_) | Kind::Mapped { .. }
            )
        };
        let known: Vec<Ty> = parts.iter().copied().filter(|ty| !open(*ty)).collect();
        if known.len() < 2 {
            return Some(parts);
        }
        let missing = |ty: &Ty| matches!(*ty, Ty::UNDEFINED | Ty::VOID);
        if known.iter().all(missing) {
            parts.retain(|ty| *ty != Ty::VOID);
            return Some(parts);
        }
        if known.iter().any(|ty| missing(ty) || *ty == Ty::NULL) {
            return None;
        }
        // The primitive each is of: a value is of one.
        let family = |ty: Ty| match self.kind(ty) {
            Kind::String | Kind::Color | Kind::Str(_) | Kind::Template(_) => Some(Ty::STRING),
            Kind::Number | Kind::Num(_) | Kind::Enum { .. } | Kind::Key { .. } => Some(Ty::NUMBER),
            Kind::Boolean | Kind::Bool(_) => Some(Ty::BOOLEAN),
            Kind::Symbol => Some(Ty::SYMBOL),
            _ => None,
        };
        let mut primitives = known.iter().filter_map(|ty| family(*ty));
        if let Some(first) = primitives.next() {
            if primitives.any(|other| other != first) || known.contains(&Ty::OBJECT) {
                return None;
            }
            let literals: Vec<Ty> = known
                .iter()
                .copied()
                .filter(|ty| matches!(self.kind(*ty), Kind::Str(_) | Kind::Num(_) | Kind::Bool(_)))
                .collect();
            if literals.len() > 1 {
                return None;
            }
            let text = literals.iter().find_map(|ty| match self.kind(*ty) {
                Kind::Str(text) => Some(text),
                _ => None,
            });
            if let Some(text) = text {
                let of_each = known.iter().all(|ty| match self.kind(*ty) {
                    // What a type parameter stands for may make it the
                    // text, where what it extends can: both stay.
                    Kind::Template(pattern) => match self.template_base(*ty) {
                        Some(base) => self.parts(base).iter().any(|base| match self.kind(*base) {
                            Kind::Str(of) => of == text,
                            Kind::Template(pattern) => pattern.matches(text),
                            _ => true,
                        }),
                        None => pattern.matches(text),
                    },
                    _ => true,
                });
                if !of_each {
                    return None;
                }
                parts.retain(|ty| {
                    !matches!(self.kind(*ty), Kind::Template(_)) || self.is_generic(*ty)
                });
            }
            // `string`, and then a `color`, beside a narrower one.
            for wide in [first, Ty::COLOR] {
                let narrower = |ty: &Ty| *ty != wide && family(*ty) == Some(first);
                if parts.iter().any(narrower) {
                    parts.retain(|ty| *ty != wide);
                }
            }
        }
        // DECISION: `string & {}`, which tsc writes so, is `string`: a value
        // is of both or of neither.
        let empty = |ty: &Ty| {
            *ty == Ty::NON_NULLISH
                || (matches!(self.kind(*ty), Kind::Record(fields) if fields.is_empty())
                    && !self.is_interface(*ty))
        };
        if known.iter().any(|ty| !empty(ty)) {
            parts.retain(|ty| !empty(ty));
        }
        Some(parts)
    }

    /// The type of one term of an intersection, as `reduced` leaves it.
    fn meet_term(&mut self, parts: Vec<Ty>) -> Ty {
        match parts[..] {
            [] => return Ty::UNKNOWN,
            [one] => return one,
            _ => {}
        }
        if let Some(found) = self.met.get(&*parts) {
            return *found;
        }
        let objects: Vec<Ty> = parts
            .iter()
            .copied()
            .filter(|ty| self.kind(*ty).shape().is_some())
            .collect();
        let only_objects = parts
            .iter()
            .all(|ty| *ty == Ty::OBJECT || objects.contains(ty));
        let key = parts.clone().into_boxed_slice();
        if objects.is_empty() || !only_objects {
            let met = self.intern(Kind::Meet(key.clone()));
            if !objects.is_empty() {
                let joint = self.meet_term(objects);
                self.joint.insert(met, joint);
            }
            // One of an open type is another once that is closed.
            if !parts.iter().any(|part| self.is_open(*part)) {
                self.met.insert(key, met);
            }
            if self.leave_no_value(&parts) {
                self.valueless.insert(met);
            } else {
                self.valueless.remove(&met);
            }
            return met;
        }
        self.meeting(&key, |arena, met| {
            let (members, never) = arena.joined(&objects);
            let alike = arena.object(members);
            let kind = arena.kind(alike).clone();
            let interface = parts.iter().any(|ty| arena.is_interface(*ty));
            arena.keep_order(alike, met);
            arena.kinds[met.0 as usize] = kind;
            arena.meets.insert(
                met,
                Met {
                    parts: key.clone(),
                    never,
                    interface,
                },
            );
        })
    }

    /// Whether no value is of all of `parts`, which are not all object
    /// types: one of their members leaves none, as `joined` tells it. A type
    /// parameter has the members of what it `extends`.
    fn leave_no_value(&mut self, parts: &[Ty]) -> bool {
        let bound = |ty: Ty| match self.kind(ty) {
            Kind::Param { constraint, .. } => Some(*constraint),
            Kind::NoInfer(param) => Some(*param),
            _ => None,
        };
        if parts.iter().any(|ty| bound(*ty).is_some()) {
            let bounds: Vec<Ty> = parts.iter().map(|ty| bound(*ty).unwrap_or(*ty)).collect();
            let met = self.meet(bounds);
            return self.is_never(met);
        }
        let mut names: Vec<Box<str>> = parts
            .iter()
            .filter_map(|part| self.kind(*part).shape())
            .flat_map(|(fields, _, _)| fields)
            .filter(|field| !field.symbol)
            .map(|field| field.name.clone())
            .collect();
        names.sort_unstable();
        names.dedup();
        let mut shapes: Vec<Ty> = Vec::with_capacity(parts.len());
        for part in parts {
            shapes.extend(self.told_by(*part, &names));
        }
        shapes.len() > 1 && self.joined(&shapes).1
    }

    /// The object type of the members of `ty` that a literal type may tell
    /// it by: all of an object type's, and of a string's, an array's, a
    /// tuple's, a symbol's and a library value's those that are no methods,
    /// of a library value's only its `[Symbol.toStringTag]` and those among
    /// `names`, which the types beside it have. tsc makes no `never` of a
    /// method beside a literal, nor of what a function has.
    fn told_by(&mut self, ty: Ty, names: &[Box<str>]) -> Option<Ty> {
        let field = |name: &str, ty: Ty, optional: bool| Field {
            name: name.into(),
            ty,
            optional,
            readonly: false,
            symbol: false,
            numeric: false,
        };
        let tag = super::builtins::string_tag(self, ty);
        let mut fields = match self.kind(ty) {
            Kind::Record(_) | Kind::Indexed(_) => return Some(ty),
            Kind::String | Kind::Color | Kind::Str(_) | Kind::Template(_) | Kind::Array { .. } => {
                vec![field("length", Ty::NUMBER, false)]
            }
            Kind::Tuple(tuple) => {
                let mut fields = vec![field("length", tuple.length, false)];
                for at in 0..tuple.elems.len() {
                    if let Some((ty, optional)) = tuple.member(at) {
                        fields.push(field(&at.to_string(), ty, optional));
                    }
                }
                fields
            }
            Kind::Symbol => {
                let description = self.or(Ty::STRING, Ty::UNDEFINED);
                vec![field("description", description, false)]
            }
            Kind::Map { .. } | Kind::Promise(_) | Kind::Web(_) | Kind::Global(_) => names
                .iter()
                .filter_map(|name| {
                    let value = super::builtins::library_member_value(self, ty, name)
                        .or_else(|| super::builtins::web_beside(self, ty, name))?;
                    let method = matches!(self.kind(value), Kind::Function(_));
                    (!method).then(|| field(name, value, false))
                })
                .collect(),
            Kind::Generator { .. } | Kind::Iterator { .. } => Vec::new(),
            _ => return None,
        };
        fields.extend(tag.map(|tag| Field {
            symbol: true,
            ..field(super::expr::TO_STRING_TAG, tag, false)
        }));
        Some(self.object(Indexed {
            fields: fields.into_boxed_slice(),
            ..Indexed::default()
        }))
    }

    /// The members of all of `objects`, and whether one of them leaves the
    /// whole with no value: one that must be there, that a literal type
    /// tells an object by, and that no type is left of.
    fn joined(&mut self, objects: &[Ty]) -> (Indexed, bool) {
        let mut all = Indexed::default();
        // By name, as either may be a table of thousands.
        let mut fields: Members<()> = Members::default();
        for &object in objects {
            let Some(members) = self.indexed(object) else {
                continue;
            };
            for field in members.fields {
                match fields.get(&field.name, field.symbol) {
                    Some(Member { field: was, .. }) => {
                        // One type makes it optional, so what the other has
                        // it as meets the `undefined` its absence reads as.
                        let (one, other) = match (was.optional, field.optional) {
                            (true, false) => (self.or(was.ty, Ty::UNDEFINED), field.ty),
                            (false, true) => (was.ty, self.or(field.ty, Ty::UNDEFINED)),
                            _ => (was.ty, field.ty),
                        };
                        was.ty = self.meet([one, other]);
                        was.optional &= field.optional;
                        was.readonly &= field.readonly;
                    }
                    None => fields.push(Member {
                        field,
                        nested: None,
                    }),
                }
            }
            all.string = self.meet_index(all.string, members.string);
            all.number = self.meet_index(all.number, members.number);
            all.symbol = self.meet_index(all.symbol, members.symbol);
            let mut patterns = all.patterns.into_vec();
            for (pattern, index) in members.patterns {
                match patterns.iter().position(|(p, _)| *p == pattern) {
                    Some(at) => {
                        let was = patterns[at].1;
                        patterns[at].1 = self.meet_index(Some(was), Some(index)).unwrap_or(index);
                    }
                    None => patterns.push((pattern, index)),
                }
            }
            all.patterns = patterns.into_boxed_slice();
        }
        let fields: Box<[Field]> = fields.into_members().map(|member| member.field).collect();
        let literal = |ty: Ty| {
            self.parts(ty).iter().all(|part| {
                self.is_literal(*part)
                    || matches!(
                        self.kind(*part),
                        Kind::Boolean | Kind::Null | Kind::Template(_)
                    )
            })
        };
        let never = fields.iter().any(|field| {
            field.ty == Ty::NEVER && !field.optional && {
                let of: Vec<Ty> = objects
                    .iter()
                    .filter_map(|object| self.same_field(*object, field))
                    .map(|f| f.ty)
                    .collect();
                !of.contains(&Ty::NEVER) && of.iter().any(|ty| literal(*ty))
            }
        });
        all.fields = fields;
        (all, never)
    }

    fn meet_index(&mut self, a: Option<Index>, b: Option<Index>) -> Option<Index> {
        match (a, b) {
            (Some(a), Some(b)) => Some(Index {
                value: self.meet([a.value, b.value]),
                readonly: a.readonly && b.readonly,
            }),
            (a, b) => a.or(b),
        }
    }

    /// The type of `field`, a member of the object type `object`, without
    /// the `undefined` that only its absence reads as, where it takes no
    /// `undefined` written: an optional one's, and in an intersection one's
    /// that a type of it makes optional (`{ k?: 5 } & { k: number |
    /// undefined }` reads `5 | undefined` and takes `5`).
    pub(crate) fn exact(&mut self, object: Ty, field: &Field) -> Option<Ty> {
        if field.optional {
            return Some(field.ty);
        }
        let unset = self.has_undefined(field.ty)
            && self
                .met_parts(object)?
                .iter()
                .any(|part| self.is_unset(*part, field));
        unset.then(|| self.without_undefined(field.ty))
    }

    /// Whether the object type `part` has `field`'s key as optional and
    /// takes no `undefined` written for it.
    fn is_unset(&self, part: Ty, field: &Field) -> bool {
        self.same_field(part, field)
            .is_some_and(|own| own.optional && !self.has_undefined(own.ty))
    }

    /// Whether `source` has `undefined` for a member that one of `parts`,
    /// the object types the intersection `target` is of, makes optional and
    /// takes none for, and that another makes required: `target`'s own
    /// member says `undefined` of its absence, and not that it takes it.
    pub(crate) fn sets_unset(&self, target: Ty, parts: &[Ty], source: Ty) -> bool {
        let of = self
            .met_parts(source)
            .unwrap_or(std::slice::from_ref(&source));
        parts
            .iter()
            .filter(|part| !of.contains(part))
            .filter_map(|part| self.kind(*part).shape())
            .flat_map(|(fields, ..)| fields)
            .filter(|field| field.optional && !self.has_undefined(field.ty))
            .any(|field| {
                self.same_field(target, field)
                    .is_some_and(|joined| !joined.optional && self.has_undefined(joined.ty))
                    && self
                        .same_field(source, field)
                        .is_some_and(|given| self.has_undefined(given.ty))
            })
    }

    /// The types the intersection `ty` is of, in the order written: none of
    /// what is no intersection.
    pub(crate) fn met_parts(&self, ty: Ty) -> Option<&[Ty]> {
        match self.kind(ty) {
            Kind::Meet(parts) => Some(parts),
            _ => self.meets.get(&ty).map(|met| &*met.parts),
        }
    }

    /// Whether `a` and `b` are one type to tsc: the same one, or two
    /// intersections of the same types in another order.
    pub(crate) fn same(&self, a: Ty, b: Ty) -> bool {
        a == b
            || match (self.met_parts(a), self.met_parts(b)) {
                (Some(a), Some(b)) => a.len() == b.len() && a.iter().all(|part| b.contains(part)),
                _ => {
                    let named = |ty| self.keyof_of.contains_key(&ty);
                    (named(a) || named(b)) && self.kind(a) == self.kind(b)
                }
            }
    }

    /// Whether no value is of `ty`: `never`, or an intersection tsc makes
    /// `never` of. It stays the object type of its members, so that an
    /// object literal given to it is refused at the member at fault, and one
    /// that is not only object types stays as written.
    pub(crate) fn is_never(&self, ty: Ty) -> bool {
        ty == Ty::NEVER
            || self.meets.get(&ty).is_some_and(|met| met.never)
            || self.valueless.contains(&ty)
    }

    /// Whether `ty` is an interface, or an intersection with one in it: an
    /// object type with no index signature but those written.
    pub(crate) fn is_declared(&self, ty: Ty) -> bool {
        self.is_interface(ty) || self.meets.get(&ty).is_some_and(|met| met.interface)
    }

    /// What `ty` is to what runs it: of an intersection, the part that is
    /// not only members (the `string` of `string & { unit: "px" }`, the
    /// function of `(() => void) & { tag: string }`); any other type itself.
    pub(crate) fn base(&self, ty: Ty) -> Ty {
        let Kind::Meet(parts) = self.kind(ty) else {
            return ty;
        };
        let members_only = |part: &Ty| {
            self.kind(*part).shape().is_some()
                || matches!(
                    self.kind(*part),
                    Kind::NonPrimitive
                        | Kind::NonNullish
                        | Kind::Param { .. }
                        | Kind::NoInfer(_)
                        | Kind::Mapped { .. }
                )
        };
        parts
            .iter()
            .copied()
            .find(|part| !members_only(part))
            // What a type parameter stands for may be anything.
            .or_else(|| {
                let shaped = |part: &Ty| self.kind(*part).shape().is_some();
                parts.iter().copied().find(|part| !shaped(part))
            })
            .unwrap_or(parts[0])
    }

    /// What a call of `ty` calls: of an intersection, the function in it.
    // DECISION: several functions are overloads, which the checker does not
    // choose between: a call of them is let by.
    pub(crate) fn called(&self, ty: Ty) -> Ty {
        let Kind::Meet(parts) = self.kind(ty) else {
            return ty;
        };
        if self.is_never(ty) {
            return ty;
        }
        let mut functions = parts
            .iter()
            .filter(|part| matches!(self.kind(**part), Kind::Function(_) | Kind::Method(..)));
        match (functions.next(), functions.next()) {
            (Some(one), None) => *one,
            (Some(_), Some(_)) => Ty::ERROR,
            (None, _) => self.base(ty),
        }
    }

    /// The object type `ty` has the members of: itself, or of an
    /// intersection with other types in it, that of its object types.
    pub(crate) fn object_part(&self, ty: Ty) -> Option<Ty> {
        match self.kind(ty) {
            Kind::Record(_) | Kind::Indexed(_) => Some(ty),
            Kind::Meet(_) => self.joint.get(&ty).copied(),
            _ => None,
        }
    }

    /// A type parameter not made before: `name`, at `index` of the list it
    /// is declared in, that `extends` `constraint`.
    pub(crate) fn param(&mut self, name: &str, index: u32, constraint: Ty) -> Ty {
        let id = self.params;
        self.params += 1;
        self.intern(Kind::Param {
            id,
            index,
            name: name.into(),
            constraint,
        })
    }

    /// Whether `ty` has a type parameter in it.
    pub(crate) fn is_generic(&self, ty: Ty) -> bool {
        self.generic[ty.0 as usize]
    }

    /// The type parameters the function `f` declares: none of what is not
    /// a function.
    pub(crate) fn generics(&self, f: Ty) -> &[Ty] {
        match self.kind(f) {
            Kind::Function(sig) => &sig.generics,
            _ => &[],
        }
    }

    /// The type parameters `generics` of one function, each after those
    /// its `extends` names, so that what stands in for them is known when
    /// its bound is read (`<T extends U, U>` reads `U` first). Those of a
    /// cycle, which the checker lets extend anything, keep their place
    /// at the end.
    pub(crate) fn in_bound_order(&mut self, generics: &[Ty]) -> Vec<Ty> {
        let mut order: Vec<Ty> = Vec::with_capacity(generics.len());
        while order.len() < generics.len() {
            let mut next = None;
            for &param in generics {
                if order.contains(&param) {
                    continue;
                }
                let Kind::Param { constraint, .. } = *self.kind(param) else {
                    next = Some(param);
                    break;
                };
                let waits = Cell::new(false);
                self.substitute(constraint, &|other| {
                    if other != param && generics.contains(&other) && !order.contains(&other) {
                        waits.set(true);
                    }
                    None
                });
                if !waits.get() {
                    next = Some(param);
                    break;
                }
            }
            match next {
                Some(param) => order.push(param),
                None => {
                    let left: Vec<Ty> = generics
                        .iter()
                        .copied()
                        .filter(|param| !order.contains(param))
                        .collect();
                    order.extend(left);
                }
            }
        }
        order
    }

    /// `ty` with each type parameter in it put as `with` says: what it
    /// gives for one, or the parameter itself where it gives nothing. A
    /// signature's own type parameters are its own: what stands in the
    /// place of another's of the same name or place does not reach them.
    pub(crate) fn substitute(&mut self, ty: Ty, with: &impl Fn(Ty) -> Option<Ty>) -> Ty {
        self.substitute_under(ty, with, &mut Vec::new())
    }

    /// `NoInfer<ty>`: each type parameter in `ty` one a call infers
    /// nothing from, as tsc's `NoInfer` blocks inference through all of
    /// what it wraps.
    pub(crate) fn no_infer(&mut self, ty: Ty) -> Ty {
        if !self.is_generic(ty) {
            return ty;
        }
        let mut blocked: Vec<(Ty, Ty)> = Vec::new();
        for param in self.params_in(ty) {
            if matches!(self.kind(param), Kind::Param { .. }) {
                let wrapped = self.intern(Kind::NoInfer(param));
                blocked.push((param, wrapped));
            }
        }
        self.substitute(ty, &|param| {
            blocked
                .iter()
                .find(|(open, _)| *open == param)
                .map(|(_, blocked)| *blocked)
        })
    }

    /// The type parameters in `ty`, but a signature's own.
    pub(crate) fn params_in(&mut self, ty: Ty) -> Vec<Ty> {
        let params = std::cell::RefCell::new(Vec::new());
        self.substitute(ty, &|param| {
            params.borrow_mut().push(param);
            None
        });
        params.into_inner()
    }

    /// `ty` with each `NoInfer<T>` in it `T` again: what a function's
    /// body reads its parameters as.
    pub(crate) fn open(&mut self, ty: Ty) -> Ty {
        if !self.is_generic(ty) {
            return ty;
        }
        self.substitute(ty, &|param| Some(param))
    }

    // `dyn`: a signature's own type parameters whose bounds change are put
    // by a closure over `with`, which a generic `with` would make a new
    // function of at each depth.
    fn substitute_under(
        &mut self,
        ty: Ty,
        with: &dyn Fn(Ty) -> Option<Ty>,
        bound: &mut Vec<Ty>,
    ) -> Ty {
        if !self.is_generic(ty) {
            return ty;
        }
        // An interface given type arguments is given them put so, and
        // keeps its name.
        if let Some((declared, arguments)) = self.instances.get(&ty).cloned() {
            let arguments: Vec<Ty> = arguments
                .iter()
                .map(|argument| self.substitute_under(*argument, with, bound))
                .collect();
            return self.instantiate(declared, &arguments);
        }
        if let Some(parts) = self.met_parts(ty) {
            let mut parts = parts.to_vec();
            for part in &mut parts {
                *part = self.substitute_under(*part, with, bound);
            }
            return self.meet(parts);
        }
        match self.kind(ty).clone() {
            Kind::Param { .. } if bound.contains(&ty) => ty,
            Kind::Param { .. } => with(ty).unwrap_or(ty),
            Kind::NoInfer(param) if bound.contains(&param) => ty,
            Kind::NoInfer(param) => with(param).unwrap_or(ty),
            Kind::Union(parts) => {
                let parts: Vec<Ty> = parts
                    .iter()
                    .map(|p| self.substitute_under(*p, with, bound))
                    .collect();
                self.union(parts)
            }
            Kind::Template(pattern) => {
                let made = self.put_holes(&pattern, &mut |arena, hole| {
                    arena.substitute_under(hole, with, bound)
                });
                match made {
                    Some(Ok(ty)) => ty,
                    Some(Err(made)) => {
                        self.overflow = Some(made);
                        Ty::ERROR
                    }
                    // What is no hole's was said where it was given.
                    None => Ty::ERROR,
                }
            }
            Kind::Record(fields) => {
                let fields: Vec<Field> = fields
                    .into_vec()
                    .into_iter()
                    .map(|f| Field {
                        ty: self.substitute_under(f.ty, with, bound),
                        ..f
                    })
                    .collect();
                self.intern(Kind::Record(fields.into_boxed_slice()))
            }
            Kind::Indexed(indexed) => self.map_indexed(&indexed, &mut |arena, ty| {
                arena.substitute_under(ty, with, bound)
            }),
            Kind::Array { elem, readonly } => {
                let elem = self.substitute_under(elem, with, bound);
                self.array(elem, readonly)
            }
            Kind::Tuple(tuple) => {
                let elems = tuple
                    .elems
                    .iter()
                    .map(|elem| Elem {
                        ty: self.substitute_under(elem.ty, with, bound),
                        ..*elem
                    })
                    .collect();
                self.tuple(elems, tuple.readonly)
            }
            Kind::Map { key, value } => {
                let key = self.substitute_under(key, with, bound);
                let value = self.substitute_under(value, with, bound);
                self.intern(Kind::Map { key, value })
            }
            Kind::Promise(value) => {
                let value = self.substitute_under(value, with, bound);
                self.intern(Kind::Promise(value))
            }
            Kind::Mapped {
                key,
                value,
                optional,
                readonly,
            } => {
                let key = self.substitute_under(key, with, bound);
                let value = self.substitute_under(value, with, bound);
                self.mapped(key, value, optional, readonly)
            }
            Kind::Generator {
                yields,
                returns,
                asynchronous,
            } => {
                let yields = self.substitute_under(yields, with, bound);
                let returns = self.substitute_under(returns, with, bound);
                self.intern(Kind::Generator {
                    yields,
                    returns,
                    asynchronous,
                })
            }
            Kind::Iterator {
                yields,
                asynchronous,
                class,
            } => {
                let yields = self.substitute_under(yields, with, bound);
                self.intern(Kind::Iterator {
                    yields,
                    asynchronous,
                    class,
                })
            }
            Kind::Function(sig) => {
                let Sig {
                    generics,
                    params,
                    rest,
                    ret,
                    guard,
                } = *sig;
                let depth = bound.len();
                bound.extend(generics.iter().copied());
                // What a type parameter of its own `extends` is put as
                // its other types are (`<U extends T>` under `T` a
                // number): one whose bound changes is a new parameter, of
                // the new bound, in its place.
                let mut renamed: Vec<(Ty, Ty)> = Vec::new();
                // In bound order, so that one that `extends` another of
                // its own (`<V extends U, U extends T>`) is read after that
                // one's rename and follows it, not the `U` no longer there.
                let mut own = generics.to_vec();
                for param in self.in_bound_order(&generics) {
                    let Some(at) = generics.iter().position(|g| *g == param) else {
                        continue;
                    };
                    let Kind::Param {
                        index,
                        ref name,
                        constraint,
                        ..
                    } = *self.kind(param)
                    else {
                        continue;
                    };
                    let name = name.clone();
                    let put = |param: Ty| {
                        renamed
                            .iter()
                            .find(|(old, _)| *old == param)
                            .map(|(_, new)| *new)
                            .or_else(|| with(param))
                    };
                    let bounded = self.substitute_under(constraint, &put, bound);
                    if bounded != constraint {
                        let new = self.param(&name, index, bounded);
                        renamed.push((param, new));
                        bound[depth + at] = new;
                        own[at] = new;
                    }
                }
                let put = |param: Ty| {
                    renamed
                        .iter()
                        .find(|(old, _)| *old == param)
                        .map(|(_, new)| *new)
                        .or_else(|| with(param))
                };
                let with: &dyn Fn(Ty) -> Option<Ty> = if renamed.is_empty() { with } else { &put };
                let params: Vec<Param> = params
                    .into_vec()
                    .into_iter()
                    .map(|p| Param {
                        ty: self.substitute_under(p.ty, with, bound),
                        ..p
                    })
                    .collect();
                let rest = rest.map(|rest| self.substitute_under(rest, with, bound));
                let ret = self.substitute_under(ret, with, bound);
                let guard = guard.map(|g| Guard {
                    ty: self.substitute_under(g.ty, with, bound),
                    ..g
                });
                bound.truncate(depth);
                self.function(Sig {
                    generics: own.into_boxed_slice(),
                    params: params.into_boxed_slice(),
                    rest,
                    ret,
                    guard,
                })
            }
            _ => ty,
        }
    }

    /// The function `f` with its own type parameters put as `with` says:
    /// those it puts are no longer the function's to declare.
    pub(crate) fn specialize(&mut self, f: Ty, with: &[(Ty, Ty)]) -> Ty {
        let Kind::Function(sig) = self.kind(f).clone() else {
            return f;
        };
        let Sig {
            generics,
            params,
            rest,
            ret,
            guard,
        } = *sig;
        let left: Vec<Ty> = generics
            .iter()
            .copied()
            .filter(|g| !with.iter().any(|(p, _)| p == g))
            .collect();
        // The signature with no type parameters of its own, so that those
        // put reach its parameters and its return.
        let open = self.function(Sig {
            generics: Box::new([]),
            params,
            rest,
            ret,
            guard,
        });
        let put = self.substitute(open, &|param| {
            with.iter().find(|(p, _)| *p == param).map(|(_, ty)| *ty)
        });
        let Kind::Function(sig) = self.kind(put).clone() else {
            return put;
        };
        self.function(Sig {
            generics: left.into_boxed_slice(),
            ..*sig
        })
    }

    /// The generic function `f` with its own type parameters let by, as an
    /// error is: what it is where nothing says what they are.
    pub(crate) fn erase(&mut self, f: Ty) -> Ty {
        let with: Vec<(Ty, Ty)> = self.generics(f).iter().map(|g| (*g, Ty::ERROR)).collect();
        self.specialize(f, &with)
    }

    pub(crate) fn num(&mut self, value: f64) -> Ty {
        // `-0` and `0` are one literal type.
        let value = if value == 0.0 { 0.0 } else { value };
        self.intern(Kind::Num(value.to_bits()))
    }

    pub(crate) fn str(&mut self, value: &str) -> Ty {
        self.intern(Kind::Str(value.into()))
    }

    /// The template literal type of `pieces`, as `Pattern::normal` makes
    /// it: the string it writes where it has no hole, `string` where it is
    /// `${string}`.
    pub(crate) fn template(&mut self, pieces: Vec<Piece>) -> Ty {
        match Pattern::normal(pieces) {
            Ok(pattern) => self.intern(Kind::Template(pattern)),
            Err(Normal::Text(text)) => self.str(&text),
            Err(Normal::String) => Ty::STRING,
        }
    }

    /// The templates of `parts`, one after the other, each one of a few:
    /// the union of what each choice of them makes, `never` where a part
    /// has none, however many the rest make. More than `MOST_PATTERNS` are
    /// the error, how many.
    pub(crate) fn templates(&mut self, parts: Vec<Vec<Vec<Piece>>>) -> Result<Ty, usize> {
        if parts.iter().any(Vec::is_empty) {
            return Ok(Ty::NEVER);
        }
        let made = parts
            .iter()
            .fold(1usize, |made, options| made.saturating_mul(options.len()));
        if made > MOST_PATTERNS {
            return Err(made);
        }
        let mut patterns: Vec<Vec<Piece>> = vec![Vec::new()];
        for options in &parts {
            patterns = patterns
                .iter()
                .flat_map(|pattern| {
                    options.iter().map(move |option| {
                        let mut pieces = pattern.clone();
                        pieces.extend(option.iter().cloned());
                        pieces
                    })
                })
                .collect();
        }
        let types: Vec<Ty> = patterns
            .into_iter()
            .map(|pieces| self.template(pieces))
            .collect();
        Ok(self.union(types))
    }

    /// The strings a template's hole of the type `ty` makes, one for each
    /// member of a union and none for `never`: a type parameter that holds
    /// only what a hole takes is a hole of its own, as `string & { … }` is.
    /// A `value` of a type no template takes is any string.
    pub(crate) fn hole_options(&self, ty: Ty, value: bool) -> Result<Vec<Vec<Piece>>, Unfit> {
        let mut options: Vec<Vec<Piece>> = Vec::new();
        let mut open = false;
        let written = |text: &str| vec![Piece::Text(text.into())];
        for part in self.members(ty) {
            match self.kind(part) {
                Kind::Error => open = true,
                Kind::String | Kind::Color => options.push(vec![Piece::String]),
                Kind::Number | Kind::Enum { .. } | Kind::Key { .. } => {
                    options.push(vec![Piece::Number]);
                }
                Kind::Boolean => {
                    options.push(written("true"));
                    options.push(written("false"));
                }
                Kind::Bool(b) => options.push(written(if *b { "true" } else { "false" })),
                Kind::Num(bits) => options.push(written(&number_key(f64::from_bits(*bits)))),
                Kind::Str(text) => options.push(written(text)),
                Kind::Template(pattern) => options.push(pattern.0.to_vec()),
                Kind::Undefined | Kind::Void => options.push(written("undefined")),
                Kind::Null => options.push(written("null")),
                Kind::Param { .. } | Kind::NoInfer(_) if self.hole_param(part, 0) => {
                    options.push(vec![Piece::Hole(part)]);
                }
                Kind::Meet(parts) if self.hole_meet(parts, 0) => {
                    options.push(vec![Piece::Hole(part)]);
                }
                Kind::Never if !value => {}
                _ if value => options.push(vec![Piece::String]),
                _ => return Err(Unfit::Misfit),
            }
        }
        if open { Err(Unfit::Open) } else { Ok(options) }
    }

    /// Whether the type parameter `param` holds only what a template's
    /// hole takes, by its constraint: `T extends string` and
    /// `T extends number | boolean` do, an unconstrained one (`unknown`)
    /// and `T extends object` do not.
    fn hole_param(&self, param: Ty, depth: u32) -> bool {
        let constraint = match *self.kind(param) {
            Kind::Param { constraint, .. } => constraint,
            Kind::NoInfer(param) => return self.hole_param(param, depth),
            _ => return false,
        };
        depth < MOST_BOUNDS
            && self
                .members(constraint)
                .iter()
                .all(|&part| match self.kind(part) {
                    Kind::String
                    | Kind::Color
                    | Kind::Number
                    | Kind::Enum { .. }
                    | Kind::Key { .. }
                    | Kind::Boolean
                    | Kind::Bool(_)
                    | Kind::Num(_)
                    | Kind::Str(_)
                    | Kind::Template(_)
                    | Kind::Undefined
                    | Kind::Void
                    | Kind::Null
                    | Kind::Never => true,
                    Kind::Param { .. } => self.hole_param(part, depth + 1),
                    Kind::Meet(parts) => self.hole_meet(parts, depth + 1),
                    _ => false,
                })
    }

    /// Whether the intersection of `parts` holds only what a template's
    /// hole takes, as one with `string` in it does: every value of it is of
    /// each of them.
    fn hole_meet(&self, parts: &[Ty], depth: u32) -> bool {
        parts
            .iter()
            .any(|&part| self.is_primitive(part) || self.hole_param(part, depth))
    }

    /// The template `pattern` with what `put` makes of each type parameter
    /// or intersection in its place, or None where that is no hole's. More
    /// types than a template may make are the error, how many, as in
    /// `templates`.
    fn put_holes(
        &mut self,
        pattern: &Pattern,
        put: &mut dyn FnMut(&mut Arena, Ty) -> Ty,
    ) -> Option<Result<Ty, usize>> {
        let mut parts: Vec<Vec<Vec<Piece>>> = Vec::with_capacity(pattern.0.len());
        for piece in &pattern.0 {
            let (cases, inner) = cases_of(piece);
            let Piece::Hole(ty) = inner else {
                parts.push(vec![vec![piece.clone()]]);
                continue;
            };
            let ty = put(self, *ty);
            let mut options = self.hole_options(ty, false).ok()?;
            for case in cases.iter().rev() {
                for option in &mut options {
                    *option = case.pieces(option);
                }
            }
            parts.push(options);
        }
        Some(self.templates(parts))
    }

    /// The strings of the template `pattern` as JSON writes them: a type
    /// parameter's hole is of what it extends, and that of an intersection
    /// (`` `row-${string & { at: number }}` ``) of what is no member in it,
    /// for no text says which members its string has.
    pub(crate) fn written_template(&mut self, pattern: &Pattern) -> Ty {
        match self.put_holes(pattern, &mut |arena, hole| arena.written_hole(hole, 0)) {
            Some(Ok(ty)) => ty,
            _ => Ty::STRING,
        }
    }

    /// What `hole` is of there, `depth` type parameters down. A chain of them
    /// longer than `MOST_BOUNDS`, or one that comes back to itself, is read
    /// as a string's.
    fn written_hole(&mut self, hole: Ty, depth: u32) -> Ty {
        if depth > MOST_BOUNDS {
            return Ty::STRING;
        }
        let parts: Vec<Ty> = self
            .members(hole)
            .into_iter()
            .map(|part| {
                let within = match self.kind(part) {
                    Kind::Param { constraint, .. } => *constraint,
                    Kind::NoInfer(param) => *param,
                    Kind::Meet(parts) => {
                        let text = parts
                            .iter()
                            .find(|part| self.is_primitive(**part) || self.hole_param(**part, 0));
                        text.copied().unwrap_or(Ty::STRING)
                    }
                    _ => return part,
                };
                self.written_hole(within, depth + 1)
            })
            .collect();
        self.union(parts)
    }

    /// The regular expressions that find the keys `written_template` says
    /// of `pattern`, each as `Pattern::sure_regex` writes it.
    pub(crate) fn written_keys(&mut self, pattern: &Pattern) -> Vec<String> {
        let written = self.written_template(pattern);
        self.members(written)
            .into_iter()
            .map(|part| match self.kind(part) {
                Kind::Template(pattern) => pattern.sure_regex(),
                Kind::Str(text) => Pattern(Box::new([Piece::Text(text.clone())])).sure_regex(),
                _ => "^".to_string(),
            })
            .collect()
    }

    /// What the template `pattern` extends: the template of what each type
    /// parameter in it does, those each of these is of in turn. One of more
    /// types than a template may make is read as `string`: what it is made
    /// with is said where it is made.
    fn make_template_base(&mut self, pattern: &Pattern) -> Ty {
        let base = self.put_holes(pattern, &mut |arena, hole| {
            let bounds: Vec<(Ty, Ty)> = arena
                .params_in(hole)
                .into_iter()
                .filter_map(|param| match *arena.kind(param) {
                    Kind::Param { constraint, .. } => Some((param, constraint)),
                    _ => None,
                })
                .collect();
            arena.substitute(hole, &|param| {
                let bound = bounds.iter().find(|(of, _)| *of == param);
                bound.map(|(_, constraint)| *constraint)
            })
        });
        let base = match base {
            Some(Ok(base)) => base,
            _ => Ty::STRING,
        };
        if !self.is_generic(base) {
            return base;
        }
        let parts: Vec<Ty> = self
            .members(base)
            .into_iter()
            .map(|part| self.template_base(part).unwrap_or(part))
            .collect();
        self.union(parts)
    }

    /// What a template with a type parameter in it extends, which has none:
    /// `"ka" | "kb"` for `` `k${T}` `` where `T extends "a" | "b"`. None for
    /// any other type.
    pub(crate) fn template_base(&self, ty: Ty) -> Option<Ty> {
        self.bases.get(&ty).copied()
    }

    /// `ty` with what each template with a type parameter in it extends in
    /// its place, at any depth of its objects, arrays, unions and what its
    /// functions return, and `other` in that of anything else a type
    /// parameter is in. A union keeps `other` only where it has nothing
    /// else. None where `ty` holds no such template.
    pub(crate) fn with_templates(&mut self, ty: Ty, other: Ty) -> Option<Ty> {
        let mut put = PutTemplates::default();
        let ty = self.put_templates(ty, other, &mut put);
        put.found.then_some(ty)
    }

    fn put_templates(&mut self, ty: Ty, other: Ty, put: &mut PutTemplates) -> Ty {
        if !self.is_generic(ty) {
            return ty;
        }
        if let Some(base) = self.template_base(ty) {
            put.found = true;
            return base;
        }
        // Only a type with a name refers to itself, and what it is inside
        // itself is no more than was found outside.
        let named = self.interface_name(ty).is_some();
        if named {
            if put.within.contains(&ty) {
                return other;
            }
            put.within.push(ty);
        }
        let made = self.put_templates_in(ty, other, put);
        if named {
            put.within.pop();
        }
        made
    }

    fn put_templates_in(&mut self, ty: Ty, other: Ty, put: &mut PutTemplates) -> Ty {
        match self.kind(ty).clone() {
            Kind::Union(parts) => {
                let mut kept = Vec::new();
                for part in parts {
                    let part = self.put_templates(part, other, put);
                    if part != other {
                        kept.push(part);
                    }
                }
                if kept.is_empty() {
                    return other;
                }
                self.union(kept)
            }
            Kind::Record(mut fields) => {
                for field in &mut fields {
                    field.ty = self.put_templates(field.ty, other, put);
                }
                self.intern(Kind::Record(fields))
            }
            Kind::Indexed(indexed) => self.map_indexed(&indexed, &mut |arena, ty| {
                arena.put_templates(ty, other, put)
            }),
            Kind::Array { elem, readonly } => {
                let elem = self.put_templates(elem, other, put);
                self.array(elem, readonly)
            }
            Kind::Tuple(tuple) => {
                let mut elems = tuple.elems.into_vec();
                for elem in &mut elems {
                    elem.ty = self.put_templates(elem.ty, other, put);
                }
                self.tuple(elems, tuple.readonly)
            }
            Kind::Promise(inner) => {
                let before = std::mem::replace(&mut put.found, false);
                let inner = self.put_templates(inner, other, put);
                let held = put.found;
                put.found |= before;
                if held {
                    self.intern(Kind::Promise(inner))
                } else {
                    other
                }
            }
            // Its parameters say nothing of what the templates are: one a
            // type parameter is in is let by.
            Kind::Function(mut sig) if sig.generics.is_empty() => {
                let before = std::mem::replace(&mut put.found, false);
                let ret = self.put_templates(sig.ret, Ty::ERROR, put);
                let held = put.found;
                put.found |= before;
                if !held {
                    return other;
                }
                sig.ret = ret;
                for param in &mut sig.params {
                    if self.is_generic(param.ty) {
                        param.ty = Ty::ERROR;
                    }
                }
                if let Some(rest) = &mut sig.rest
                    && self.is_generic(*rest)
                {
                    *rest = Ty::ERROR;
                }
                self.function(*sig)
            }
            _ => other,
        }
    }

    /// The function `ty`, or the functions of the union `ty`, with what
    /// each returns read by `with_templates`; anything else is itself. One
    /// with type parameters of its own is left as it is.
    pub(crate) fn returning_templates(&mut self, ty: Ty) -> Ty {
        match self.kind(ty).clone() {
            Kind::Function(mut sig) if sig.generics.is_empty() => {
                match self.with_templates(sig.ret, Ty::ERROR) {
                    Some(ret) => {
                        sig.ret = ret;
                        self.function(*sig)
                    }
                    None => ty,
                }
            }
            Kind::Union(parts) => {
                let parts: Vec<Ty> = parts
                    .iter()
                    .map(|part| self.returning_templates(*part))
                    .collect();
                self.union(parts)
            }
            _ => ty,
        }
    }

    /// What the type parameter `ty` extends, or the one it extends does;
    /// any other type is itself.
    pub(crate) fn bound(&self, ty: Ty) -> Ty {
        let mut ty = ty;
        for _ in 0..MOST_BOUNDS {
            ty = match *self.kind(ty) {
                Kind::Param { constraint, .. } => constraint,
                Kind::NoInfer(param) => param,
                _ => break,
            };
        }
        ty
    }

    pub(crate) fn boolean(&mut self, value: bool) -> Ty {
        if value { Ty::TRUE } else { Ty::FALSE }
    }

    pub(crate) fn array(&mut self, elem: Ty, readonly: bool) -> Ty {
        self.intern(Kind::Array { elem, readonly })
    }

    /// `[first, second]`, as a `Map` gives its keys and values.
    pub(crate) fn pair(&mut self, first: Ty, second: Ty) -> Ty {
        let elem = |ty| Elem {
            ty,
            place: Place::Required,
        };
        self.tuple(vec![elem(first), elem(second)], false)
    }

    /// The iterator of lib's `class` that gives `yields`.
    pub(crate) fn iterator(&mut self, class: &'static str, yields: Ty) -> Ty {
        self.intern(Kind::Iterator {
            yields,
            asynchronous: false,
            class: Some(class),
        })
    }

    /// The tuple of `elems`: an array where it is only a rest element.
    pub(crate) fn tuple(&mut self, elems: Vec<Elem>, readonly: bool) -> Ty {
        if let [
            Elem {
                ty,
                place: Place::Rest,
            },
        ] = elems[..]
        {
            return self.array(ty, readonly);
        }
        let mut parts = Vec::new();
        for elem in &elems {
            parts.push(elem.ty);
            if elem.place == Place::Optional {
                parts.push(Ty::UNDEFINED);
            }
        }
        let elem = self.union(parts);
        let array = self.array(elem, readonly);
        let rest = elems.iter().any(|elem| elem.place == Place::Rest);
        let length = if rest {
            Ty::NUMBER
        } else {
            let least = elems
                .iter()
                .filter(|elem| elem.place == Place::Required)
                .count();
            let counts: Vec<Ty> = (least..=elems.len())
                .map(|count| self.num(count as f64))
                .collect();
            self.union(counts)
        };
        self.intern(Kind::Tuple(Box::new(Tuple {
            elems: elems.into_boxed_slice(),
            readonly,
            elem,
            array,
            length,
        })))
    }

    /// The array a tuple is read as where no place is known; any other
    /// type itself.
    pub(crate) fn as_array(&self, ty: Ty) -> Ty {
        match self.kind(ty) {
            Kind::Tuple(tuple) => tuple.array,
            _ => ty,
        }
    }

    /// Whether `ty` is written in parentheses before a `[]` or `?` that
    /// follows it: `(string | number)[]`, `(() => void)?`, and
    /// `(readonly number[])[]` or `...(readonly [string])[]`, where
    /// `readonly` unwrapped would read as the outer array's or the place's.
    fn wrapped_before_suffix(&self, ty: Ty) -> bool {
        if self.met_parts(ty).is_some() {
            return true;
        }
        match self.kind(ty) {
            Kind::Union(_) | Kind::Function(_) => true,
            _ => self.elem_of(ty).is_some_and(|(_, readonly)| readonly),
        }
    }

    /// The element type of an array, or of the array a tuple is read as.
    pub(crate) fn elem_of(&self, ty: Ty) -> Option<(Ty, bool)> {
        match self.kind(ty) {
            Kind::Array { elem, readonly } => Some((*elem, *readonly)),
            Kind::Tuple(tuple) => Some((tuple.elem, tuple.readonly)),
            Kind::Meet(parts) => parts.iter().find_map(|part| self.elem_of(*part)),
            _ => None,
        }
    }

    /// `indexed` with the type of each field and each index signature's
    /// value put through `map`.
    pub(crate) fn map_indexed(
        &mut self,
        indexed: &Indexed,
        map: &mut dyn FnMut(&mut Arena, Ty) -> Ty,
    ) -> Ty {
        let fields: Vec<Field> = indexed
            .fields
            .iter()
            .map(|f| Field {
                ty: map(self, f.ty),
                ..f.clone()
            })
            .collect();
        let mut index = |arena: &mut Arena, index: Index| Index {
            value: map(arena, index.value),
            ..index
        };
        let string = indexed.string.map(|i| index(self, i));
        let number = indexed.number.map(|i| index(self, i));
        let symbol = indexed.symbol.map(|i| index(self, i));
        let patterns = indexed
            .patterns
            .iter()
            .map(|(pattern, i)| (pattern.clone(), index(self, *i)))
            .collect();
        self.intern(Kind::Indexed(Box::new(Indexed {
            fields: fields.into_boxed_slice(),
            string,
            number,
            symbol,
            patterns,
        })))
    }

    /// `ty` as lib's `Readonly<T>` makes it: an array a readonly one, an
    /// object type's members and index signatures readonly, anything else
    /// itself.
    pub(crate) fn readonly(&mut self, ty: Ty) -> Ty {
        match self.kind(ty).clone() {
            Kind::Array { elem, .. } => self.array(elem, true),
            Kind::Tuple(tuple) => self.tuple(tuple.elems.to_vec(), true),
            Kind::Union(parts) => {
                let parts: Vec<Ty> = parts.iter().map(|part| self.readonly(*part)).collect();
                self.union(parts)
            }
            Kind::Record(_) | Kind::Indexed(_) => {
                let mut members = self.indexed(ty).expect("an object type");
                let readonly = |index: Index| Index {
                    readonly: true,
                    ..index
                };
                members.fields = members
                    .fields
                    .iter()
                    .map(|field| Field {
                        readonly: true,
                        ..field.clone()
                    })
                    .collect();
                members.string = members.string.map(readonly);
                members.number = members.number.map(readonly);
                members.symbol = members.symbol.map(readonly);
                members.patterns = members
                    .patterns
                    .iter()
                    .map(|(pattern, index)| (pattern.clone(), readonly(*index)))
                    .collect();
                self.object(members)
            }
            Kind::Mapped {
                key,
                value,
                optional,
                ..
            } => self.mapped(key, value, optional, true),
            _ => ty,
        }
    }

    /// The object type of `indexed` with each member optional (`Partial`)
    /// or not (`Required`). `Partial`'s index signatures read, and take,
    /// `undefined` too.
    pub(crate) fn fields_optional(&mut self, mut indexed: Indexed, optional: bool) -> Ty {
        let fields = indexed.fields.iter().map(|field| Field {
            optional,
            ..field.clone()
        });
        indexed.fields = fields.collect();
        if optional {
            for index in [
                &mut indexed.string,
                &mut indexed.number,
                &mut indexed.symbol,
            ]
            .into_iter()
            .flatten()
            {
                index.value = self.or(index.value, Ty::UNDEFINED);
            }
            let mut patterns = indexed.patterns.to_vec();
            for (_, index) in &mut patterns {
                index.value = self.or(index.value, Ty::UNDEFINED);
            }
            indexed.patterns = patterns.into_boxed_slice();
        }
        self.object(indexed)
    }

    /// The members of the object type `ty`, its index signatures among
    /// them: none of what is not an object type.
    pub(crate) fn indexed(&self, ty: Ty) -> Option<Indexed> {
        match self.kind(ty) {
            Kind::Record(fields) => Some(Indexed {
                fields: fields.clone(),
                ..Indexed::default()
            }),
            Kind::Indexed(indexed) => Some((**indexed).clone()),
            _ => None,
        }
    }

    /// `Record<key, value>`: the record of `key`'s members once it has no
    /// type parameter in it, as `Record` of a key written out is, and a
    /// `Mapped` until then, with what `Partial` (`optional`) and `Readonly`
    /// around it make of its members.
    pub(crate) fn mapped(&mut self, key: Ty, value: Ty, optional: bool, readonly: bool) -> Ty {
        if self.is_generic(key) {
            return self.intern(Kind::Mapped {
                key,
                value,
                optional,
                readonly,
            });
        }
        let mut keys = Vec::new();
        if !self.index_keys_of(key, &mut keys) {
            return Ty::ERROR;
        }
        let mut record = self.record_of(keys, value);
        if optional && let Some(indexed) = self.indexed(record) {
            record = self.fields_optional(indexed, true);
        }
        if readonly {
            record = self.readonly(record);
        }
        record
    }

    /// The keys of an index signature, or of `Record<K, V>`, the type
    /// `key` says, into `keys`: `string`, `number`, `symbol`, a template
    /// literal type, and string and number literals, of a union each of its
    /// members'. False for any other.
    pub(crate) fn index_keys_of(&self, key: Ty, keys: &mut Vec<IndexKey>) -> bool {
        for &part in self.parts(key) {
            keys.push(match self.kind(part) {
                Kind::String => IndexKey::String,
                Kind::Number => IndexKey::Number,
                Kind::Symbol => IndexKey::Symbol,
                Kind::Template(pattern) => IndexKey::Pattern(pattern.clone()),
                Kind::Str(name) => IndexKey::Literal(name.clone()),
                Kind::Num(bits) => IndexKey::Numeral(number_key(f64::from_bits(*bits)).into()),
                Kind::Never => continue,
                _ => return false,
            });
        }
        true
    }

    /// `Record<K, value>` of the keys `K` says: a member of `value` for each
    /// name, and an index signature of it for each other key.
    pub(crate) fn record_of(&mut self, keys: Vec<IndexKey>, value: Ty) -> Ty {
        let index = Index {
            value,
            readonly: false,
        };
        let mut indexed = Indexed::default();
        let mut fields: Vec<Field> = Vec::new();
        for key in keys {
            let numeric = matches!(key, IndexKey::Numeral(_));
            match key {
                IndexKey::String => indexed.string = Some(index),
                IndexKey::Number => indexed.number = Some(index),
                IndexKey::Symbol => indexed.symbol = Some(index),
                IndexKey::Pattern(pattern) => indexed.add_pattern(pattern, index),
                IndexKey::Literal(name) | IndexKey::Numeral(name) => {
                    if !fields.iter().any(|field| field.named(&name)) {
                        fields.push(Field {
                            numeric,
                            name,
                            ty: value,
                            optional: false,
                            readonly: false,
                            symbol: false,
                        });
                    }
                }
            }
        }
        indexed.fields = fields.into_boxed_slice();
        self.object(indexed)
    }

    /// The object type of `members`: a `Record` where it has no index
    /// signature.
    pub(crate) fn object(&mut self, members: Indexed) -> Ty {
        if members.has_index() {
            self.intern(Kind::Indexed(Box::new(members)))
        } else {
            self.intern(Kind::Record(members.fields))
        }
    }

    pub(crate) fn function(&mut self, sig: Sig) -> Ty {
        self.intern(Kind::Function(Box::new(sig)))
    }

    /// The members of `ty`: itself, unless it is a union.
    pub(crate) fn parts(&self, ty: Ty) -> &[Ty] {
        match self.kind(ty) {
            Kind::Union(parts) => parts,
            _ => std::slice::from_ref(&self.alone[ty.0 as usize]),
        }
    }

    /// The members of `ty`, owned.
    pub(crate) fn members(&self, ty: Ty) -> Vec<Ty> {
        match self.kind(ty) {
            Kind::Union(parts) => parts.to_vec(),
            _ => vec![ty],
        }
    }

    /// `a | b`.
    pub(crate) fn or(&mut self, a: Ty, b: Ty) -> Ty {
        if a == b {
            return a;
        }
        self.union([a, b])
    }

    /// The union of `types`, made flat: an error or `unknown` takes it all,
    /// `never` is nothing, `true | false` is `boolean`, and a literal goes
    /// into its base type when that is there.
    pub(crate) fn union(&mut self, types: impl IntoIterator<Item = Ty>) -> Ty {
        let types: Vec<Ty> = types.into_iter().collect();
        match self.waits(false, &types) {
            Some(open) => open,
            None => self.union_known(types),
        }
    }

    /// `union` of what is known.
    fn union_known(&mut self, types: Vec<Ty>) -> Ty {
        let mut flat: Vec<Ty> = Vec::new();
        for ty in types {
            match self.kind(ty) {
                Kind::Union(parts) => flat.extend(parts.iter().copied()),
                _ => flat.push(ty),
            }
        }
        if flat.contains(&Ty::ERROR) {
            return Ty::ERROR;
        }
        if flat.contains(&Ty::UNKNOWN) {
            return Ty::UNKNOWN;
        }
        flat.retain(|ty| *ty != Ty::NEVER);
        // An intersection no value is of is nothing beside another type; alone
        // it is what an object literal is held to.
        if flat.len() > 1 {
            flat.retain(|ty| !self.is_never(*ty));
        }
        // `{}` holds every value but `null` and `undefined`, and with both
        // of them it is `unknown` again.
        if flat.contains(&Ty::NON_NULLISH) {
            flat.retain(|ty| matches!(*ty, Ty::NON_NULLISH | Ty::NULL | Ty::UNDEFINED | Ty::VOID));
            if flat.contains(&Ty::NULL)
                && (flat.contains(&Ty::UNDEFINED) || flat.contains(&Ty::VOID))
            {
                return Ty::UNKNOWN;
            }
        }
        if flat.contains(&Ty::TRUE) && flat.contains(&Ty::FALSE) {
            flat.push(Ty::BOOLEAN);
        }
        let has = |flat: &[Ty], ty: Ty| flat.contains(&ty);
        let boolean = has(&flat, Ty::BOOLEAN);
        let number = has(&flat, Ty::NUMBER);
        let string = has(&flat, Ty::STRING);
        let kinds = &self.kinds;
        // tsc's `removeStringLiteralsMatchedByTemplateLiterals`: a string
        // goes into a template it is of, as into `string`.
        let patterns: Vec<&Pattern> = flat
            .iter()
            .filter_map(|ty| match &kinds[ty.0 as usize] {
                Kind::Template(pattern) => Some(pattern),
                _ => None,
            })
            .collect();
        let of_a_pattern = |name: &str| patterns.iter().any(|pattern| pattern.matches(name));
        let kept: Vec<Ty> = flat
            .iter()
            .copied()
            .filter(|ty| match &kinds[ty.0 as usize] {
                Kind::Bool(_) => !boolean,
                Kind::Num(_) => !number,
                Kind::Str(name) => !string && !of_a_pattern(name),
                Kind::Color | Kind::Template(_) => !string,
                _ => true,
            })
            .collect();
        flat = kept;
        flat.sort_unstable();
        flat.dedup();
        match flat.len() {
            0 => Ty::NEVER,
            1 => flat[0],
            _ => self.intern(Kind::Union(flat.into_boxed_slice())),
        }
    }

    /// The members of `ty` that `keep` keeps.
    pub(crate) fn filter(&mut self, ty: Ty, keep: impl Fn(&Arena, Ty) -> bool) -> Ty {
        let kept: Vec<Ty> = self
            .members(ty)
            .into_iter()
            .filter(|part| keep(self, *part))
            .collect();
        self.union(kept)
    }

    /// The type a literal widens to where a variable may change: `let`, an
    /// inferred return, a field of an object literal.
    pub(crate) fn widen(&mut self, ty: Ty) -> Ty {
        // An interface's members are declared, never a literal's, and
        // its name is what keeps it from an index signature. So are an
        // intersection's.
        if self.interface_name(ty).is_some() || self.met_parts(ty).is_some() {
            return ty;
        }
        match self.kind(ty) {
            Kind::Bool(_) => Ty::BOOLEAN,
            Kind::Num(_) => Ty::NUMBER,
            Kind::Str(_) => Ty::STRING,
            Kind::Union(parts) => {
                let parts = parts.to_vec();
                let widened: Vec<Ty> = parts.into_iter().map(|p| self.widen(p)).collect();
                self.union(widened)
            }
            Kind::Record(fields) => {
                let fields = fields.to_vec();
                let fields: Vec<Field> = fields
                    .into_iter()
                    .map(|f| Field {
                        ty: self.widen(f.ty),
                        ..f
                    })
                    .collect();
                self.intern(Kind::Record(fields.into_boxed_slice()))
            }
            Kind::Indexed(indexed) => {
                let indexed = (**indexed).clone();
                self.map_indexed(&indexed, &mut |arena, ty| arena.widen(ty))
            }
            Kind::Array { elem, readonly } => {
                let (elem, readonly) = (*elem, *readonly);
                let elem = self.widen(elem);
                self.array(elem, readonly)
            }
            _ => ty,
        }
    }

    /// Whether `ty` is or holds, where `widen` widens, a template's
    /// strings: a literal goes there, and the string it widens to doesn't.
    pub(crate) fn has_template(&self, ty: Ty) -> bool {
        if self.interface_name(ty).is_some() || self.met_parts(ty).is_some() {
            return false;
        }
        match self.kind(ty) {
            Kind::Template(_) => true,
            Kind::Union(parts) => parts.iter().any(|part| self.has_template(*part)),
            Kind::Record(fields) => fields.iter().any(|field| self.has_template(field.ty)),
            Kind::Indexed(indexed) => {
                let fields = indexed.fields.iter().map(|field| field.ty);
                let mut held = fields.chain(indexed.indexes().map(|index| index.value));
                held.any(|ty| self.has_template(ty))
            }
            Kind::Array { elem, .. } => self.has_template(*elem),
            _ => false,
        }
    }

    /// `ty` with only its parts in `written` widened: the literals written
    /// where it was made, and not those of a type it was given.
    pub(crate) fn widen_parts(&mut self, ty: Ty, written: &[Ty]) -> Ty {
        if written.is_empty() {
            return ty;
        }
        let parts: Vec<Ty> = self
            .members(ty)
            .into_iter()
            .map(|part| {
                if written.contains(&part) {
                    self.widen(part)
                } else {
                    part
                }
            })
            .collect();
        self.union(parts)
    }

    pub(crate) fn without_undefined(&mut self, ty: Ty) -> Ty {
        self.filter(ty, |_, part| part != Ty::UNDEFINED && part != Ty::VOID)
    }

    pub(crate) fn has_undefined(&self, ty: Ty) -> bool {
        self.parts(ty)
            .iter()
            .any(|p| *p == Ty::UNDEFINED || *p == Ty::VOID)
    }

    /// Whether every member of `ty` is a string, a number or a boolean, or
    /// a literal of one.
    pub(crate) fn is_primitive(&self, ty: Ty) -> bool {
        self.parts(ty).iter().all(|p| {
            matches!(
                self.kind(self.base(*p)),
                Kind::Boolean
                    | Kind::Number
                    | Kind::String
                    | Kind::Color
                    | Kind::Bool(_)
                    | Kind::Num(_)
                    | Kind::Str(_)
                    | Kind::Template(_)
            )
        })
    }

    pub(crate) fn is_number(&self, ty: Ty) -> bool {
        self.parts(ty).iter().all(|p| {
            matches!(
                self.kind(self.base(*p)),
                Kind::Number | Kind::Num(_) | Kind::Enum { .. } | Kind::Key { .. }
            )
        })
    }

    pub(crate) fn is_string(&self, ty: Ty) -> bool {
        self.parts(ty).iter().all(|p| {
            matches!(
                self.kind(self.base(*p)),
                Kind::String | Kind::Color | Kind::Str(_) | Kind::Template(_)
            )
        })
    }

    pub(crate) fn is_boolean(&self, ty: Ty) -> bool {
        self.parts(ty)
            .iter()
            .all(|p| matches!(self.kind(self.base(*p)), Kind::Boolean | Kind::Bool(_)))
    }

    /// What `typeof` says of a member of a union, where it can tell.
    pub(crate) fn type_of(&self, ty: Ty) -> Option<&'static str> {
        Some(match self.kind(self.base(ty)) {
            Kind::Undefined | Kind::Void => "undefined",
            Kind::Boolean | Kind::Bool(_) => "boolean",
            Kind::Number | Kind::Num(_) | Kind::Enum { .. } | Kind::Key { .. } => "number",
            Kind::String | Kind::Color | Kind::Str(_) | Kind::Template(_) => "string",
            Kind::Symbol => "symbol",
            Kind::Function(_) | Kind::Method(..) => "function",
            Kind::Object(_)
            | Kind::Record(_)
            | Kind::Indexed(_)
            | Kind::Array { .. }
            | Kind::Tuple(_)
            | Kind::Map { .. }
            | Kind::Promise(_)
            | Kind::Generator { .. }
            | Kind::Iterator { .. }
            | Kind::Web(_)
            | Kind::NonPrimitive
            | Kind::Null => "object",
            _ => return None,
        })
    }

    /// Whether `ty` is a literal type, for `switch` and `===` narrowing.
    pub(crate) fn is_literal(&self, ty: Ty) -> bool {
        matches!(
            self.kind(ty),
            Kind::Bool(_) | Kind::Num(_) | Kind::Str(_) | Kind::Undefined
        )
    }

    /// Whether `ty` written out stays within a message's length: no more
    /// than a few hundred types in it, counted as written, so the count
    /// stops there however many it would come to.
    pub(crate) fn written_short(&self, ty: Ty) -> bool {
        self.written_within(ty, &mut 256)
    }

    /// `written_short`, of what is left of `budget`.
    fn written_within(&self, ty: Ty, budget: &mut usize) -> bool {
        let Some(left) = budget.checked_sub(1) else {
            return false;
        };
        *budget = left;
        // An interface is written by its name and its type arguments.
        if self.interface_name(ty).is_some() {
            return self.instances.get(&ty).is_none_or(|(_, arguments)| {
                arguments
                    .iter()
                    .all(|argument| self.written_within(*argument, budget))
            });
        }
        if let Some(parts) = self.met_parts(ty) {
            return parts.iter().all(|&part| self.written_within(part, budget));
        }
        if let Some(of) = self.keyof_of.get(&ty) {
            return self.written_within(*of, budget);
        }
        match self.kind(ty) {
            Kind::Union(parts) => parts.iter().all(|&part| self.written_within(part, budget)),
            Kind::Record(fields) => fields
                .iter()
                .all(|field| self.written_within(field.ty, budget)),
            Kind::Indexed(indexed) => {
                indexed
                    .fields
                    .iter()
                    .all(|field| self.written_within(field.ty, budget))
                    && indexed
                        .indexes()
                        .all(|index| self.written_within(index.value, budget))
            }
            Kind::Array { elem: inner, .. } | Kind::Promise(inner) => {
                self.written_within(*inner, budget)
            }
            Kind::Tuple(tuple) => tuple
                .elems
                .iter()
                .all(|elem| self.written_within(elem.ty, budget)),
            Kind::Generator {
                yields, returns, ..
            } => self.written_within(*yields, budget) && self.written_within(*returns, budget),
            Kind::Iterator { yields, .. } => self.written_within(*yields, budget),
            Kind::Map { key, value } => {
                self.written_within(*key, budget) && self.written_within(*value, budget)
            }
            Kind::Function(sig) => {
                sig.params
                    .iter()
                    .all(|param| self.written_within(param.ty, budget))
                    && sig
                        .rest
                        .is_none_or(|rest| self.written_within(rest, budget))
                    && self.written_within(sig.ret, budget)
            }
            _ => true,
        }
    }

    /// `pattern` as tsc writes it, between backticks.
    pub(crate) fn pattern_text(&self, pattern: &Pattern, object: &dyn Fn(u32) -> String) -> String {
        pattern.text(&|ty, cased| self.hole_text(ty, cased, object))
    }

    /// The type of a template's hole as tsc writes it: an intersection a
    /// case is of is written as the template of it.
    fn hole_text(&self, ty: Ty, cased: bool, object: &dyn Fn(u32) -> String) -> String {
        let text = self.display(ty, object);
        if cased && matches!(self.kind(ty), Kind::Meet(_)) {
            format!("`${{{text}}}`")
        } else {
            text
        }
    }

    /// The type as TypeScript writes it.
    pub(crate) fn display(&self, ty: Ty, object: &dyn Fn(u32) -> String) -> String {
        // TypeScript names an interface, where its members would say
        // another type of the same shape (one that has index signatures).
        if let Some(name) = self.interface_name(ty) {
            return match self.instances.get(&ty) {
                Some((_, arguments)) => {
                    let arguments: Vec<String> = arguments
                        .iter()
                        .map(|argument| self.display(*argument, object))
                        .collect();
                    format!("{name}<{}>", arguments.join(", "))
                }
                None => name.to_string(),
            };
        }
        if let Some(parts) = self.met_parts(ty) {
            return parts
                .iter()
                .map(|part| match self.kind(*part) {
                    Kind::Function(_) => format!("({})", self.display(*part, object)),
                    _ => self.display(*part, object),
                })
                .collect::<Vec<_>>()
                .join(" & ");
        }
        if let Some(of) = self.keyof_of.get(&ty) {
            return format!("keyof {}", self.display(*of, object));
        }
        match self.kind(ty) {
            Kind::Error => "error".into(),
            Kind::Unknown => "unknown".into(),
            Kind::Never => "never".into(),
            Kind::Undefined => "undefined".into(),
            Kind::Void => "void".into(),
            Kind::Boolean => "boolean".into(),
            Kind::Number => "number".into(),
            Kind::String => "string".into(),
            Kind::Color => "color".into(),
            Kind::Bool(b) => b.to_string(),
            Kind::NonPrimitive => "object".into(),
            Kind::Null => "null".into(),
            Kind::NonNullish => "{}".into(),
            Kind::Symbol => "symbol".into(),
            Kind::Num(bits) => number_to_string(f64::from_bits(*bits)),
            Kind::Str(s) => format!("\"{s}\""),
            Kind::Template(pattern) => {
                pattern.written(&|ty, cased| self.hole_text(ty, cased, object))
            }
            Kind::Meet(_) => unreachable!("written by its parts"),
            // `string | (() => number)`: unwrapped, the union would be the
            // function's result. tsc wraps an intersection too.
            Kind::Union(parts) => {
                let parts = self
                    .written_order(parts, object)
                    .iter()
                    .map(|p| match self.kind(*p) {
                        Kind::Function(_) => format!("({})", self.display(*p, object)),
                        _ if self.met_parts(*p).is_some() => {
                            format!("({})", self.display(*p, object))
                        }
                        _ => self.display(*p, object),
                    })
                    .collect();
                union_text(parts)
            }
            Kind::Object(o) | Kind::Type(o) => object(*o),
            Kind::Namespace(name) => name.to_string(),
            Kind::Module(key) | Kind::Script(key) => format!("typeof import(\"./{key}\")"),
            Kind::Record(fields) => {
                let fields: Vec<String> = fields
                    .iter()
                    .map(|f| {
                        let optional = if f.optional { "?" } else { "" };
                        let readonly = if f.readonly { "readonly " } else { "" };
                        format!(
                            "{readonly}{}{optional}: {}",
                            key_text(f),
                            self.display(f.ty, object)
                        )
                    })
                    .collect();
                members_text(&fields)
            }
            Kind::Indexed(indexed) => {
                let field = |f: &Field| {
                    let optional = if f.optional { "?" } else { "" };
                    let readonly = if f.readonly { "readonly " } else { "" };
                    format!(
                        "{readonly}{}{optional}: {}",
                        key_text(f),
                        self.display(f.ty, object)
                    )
                };
                let index = |key: &str, index: Index| {
                    let readonly = if index.readonly { "readonly " } else { "" };
                    format!(
                        "{readonly}[key: {key}]: {}",
                        self.display(index.value, object)
                    )
                };
                // As TypeScript writes one: its index signatures first.
                let mut members: Vec<String> = Vec::new();
                members.extend(indexed.string.map(|i| index("string", i)));
                members.extend(indexed.number.map(|i| index("number", i)));
                members.extend(indexed.symbol.map(|i| index("symbol", i)));
                members.extend(
                    indexed
                        .patterns
                        .iter()
                        .map(|(pattern, i)| index(&self.pattern_text(pattern, object), *i)),
                );
                members.extend(indexed.fields.iter().map(field));
                members_text(&members)
            }
            Kind::Array { elem, readonly } => {
                let elem_text = self.display(*elem, object);
                let elem_text = if self.wrapped_before_suffix(*elem) {
                    format!("({elem_text})")
                } else {
                    elem_text
                };
                if *readonly {
                    format!("readonly {elem_text}[]")
                } else {
                    format!("{elem_text}[]")
                }
            }
            Kind::Tuple(tuple) => {
                let elems: Vec<String> = tuple
                    .elems
                    .iter()
                    .map(|elem| {
                        let text = self.display(elem.ty, object);
                        let text = match elem.place {
                            Place::Required => return text,
                            _ if self.wrapped_before_suffix(elem.ty) => format!("({text})"),
                            _ => text,
                        };
                        match elem.place {
                            Place::Optional => format!("{text}?"),
                            _ => format!("...{text}[]"),
                        }
                    })
                    .collect();
                let readonly = if tuple.readonly { "readonly " } else { "" };
                format!("{readonly}[{}]", elems.join(", "))
            }
            Kind::Map { key, value } => format!(
                "Map<{}, {}>",
                self.display(*key, object),
                self.display(*value, object)
            ),
            Kind::Function(sig) => {
                let mut params: Vec<String> = sig
                    .params
                    .iter()
                    .map(|p| {
                        let optional = if p.optional { "?" } else { "" };
                        format!("{}{optional}: {}", p.name, self.display(p.ty, object))
                    })
                    .collect();
                if let Some(rest) = sig.rest {
                    params.push(format!("...rest: {}[]", self.display(rest, object)));
                }
                let ret = match sig.guard {
                    Some(guard) => {
                        let name = sig.params.get(guard.param).map_or("v", |p| &*p.name);
                        let asserts = if guard.asserts { "asserts " } else { "" };
                        format!("{asserts}{name} is {}", self.display(guard.ty, object))
                    }
                    None => self.display(sig.ret, object),
                };
                format!("({}) => {ret}", params.join(", "))
            }
            Kind::Promise(value) => format!("Promise<{}>", self.display(*value, object)),
            Kind::Iterator {
                yields,
                asynchronous,
                class,
            } => format!(
                "{}<{}>",
                class.unwrap_or(if *asynchronous {
                    "AsyncIterator"
                } else {
                    "Iterator"
                }),
                self.display(*yields, object)
            ),
            Kind::Generator {
                yields,
                returns,
                asynchronous,
            } => format!(
                "{}<{}, {}, unknown>",
                if *asynchronous {
                    "AsyncGenerator"
                } else {
                    "Generator"
                },
                self.display(*yields, object),
                self.display(*returns, object)
            ),
            Kind::Web(web) => web.name().into(),
            Kind::Global(Global::Class(web)) => format!("typeof {}", web.name()),
            Kind::Global(global) => global.name().into(),
            Kind::Enum { object: o, name } | Kind::EnumNs { object: o, name } => {
                // An enum of Ljos.Ui is a type of its own name
                // (docs/DIALECT.md §4.3.1): `MotionPreference`, not
                // `MotionPreference.MotionPreference`.
                let of = object(*o);
                if of == **name {
                    of
                } else {
                    format!("{of}.{name}")
                }
            }
            Kind::Key { object: o, key } => format!("{}.{key}", object(*o)),
            Kind::Param { name, .. } => name.to_string(),
            Kind::NoInfer(param) => format!("NoInfer<{}>", self.display(*param, object)),
            Kind::Mapped {
                key,
                value,
                optional,
                readonly,
            } => {
                let record = format!(
                    "Record<{}, {}>",
                    self.display(*key, object),
                    self.display(*value, object)
                );
                let record = if *optional {
                    format!("Partial<{record}>")
                } else {
                    record
                };
                if *readonly {
                    format!("Readonly<{record}>")
                } else {
                    record
                }
            }
            Kind::Method(_, method) => match method {
                Method::Primitive(name)
                | Method::Array(name)
                | Method::Map(name)
                | Method::Iterator(name)
                | Method::Static(_, name)
                | Method::Promise(name)
                | Method::Web(_, name) => format!("{name}()"),
            },
        }
    }

    /// A union's parts in the order TypeScript 7 writes them, whatever
    /// order they were made in: `void`, then `string`, `number`, `symbol`,
    /// string literals by their text, number literals by their value,
    /// `boolean`, `object`, type parameters in the order they were
    /// declared, the named object types by name and then by their type
    /// arguments, the object types written out as they came, templates by
    /// their text and then their holes, a cased string alone
    /// (`Uppercase<string>`) after them, then intersections as they came,
    /// and `null` and `undefined` last.
    pub(crate) fn written_order(&self, parts: &[Ty], object: &dyn Fn(u32) -> String) -> Vec<Ty> {
        let mut parts = parts.to_vec();
        parts.sort_by(|a, b| self.written_cmp(*a, *b, object));
        parts
    }

    fn written_cmp(&self, a: Ty, b: Ty, object: &dyn Fn(u32) -> String) -> std::cmp::Ordering {
        use std::cmp::Ordering;
        let rank = |ty: Ty| -> u8 {
            if self.interface_name(ty).is_some() {
                return 10;
            }
            if self.met_parts(ty).is_some() {
                return 15;
            }
            match self.kind(ty) {
                Kind::Void => 0,
                Kind::String | Kind::Color => 1,
                Kind::Number => 2,
                Kind::Symbol => 3,
                Kind::Enum { .. } | Kind::Key { .. } => 4,
                Kind::Str(_) => 5,
                Kind::Num(_) => 6,
                Kind::Boolean | Kind::Bool(_) => 7,
                Kind::NonPrimitive => 8,
                Kind::Param { .. } => 9,
                Kind::Array { .. }
                | Kind::Map { .. }
                | Kind::Promise(_)
                | Kind::Web(_)
                | Kind::Object(_)
                | Kind::Type(_) => 10,
                // tsc's string mapping types come after its templates.
                Kind::Template(pattern) if pattern.is_cased() => 14,
                Kind::Template(_) => 13,
                Kind::Null => 20,
                Kind::Undefined => 21,
                _ => 12,
            }
        };
        let (ra, rb) = (rank(a), rank(b));
        if ra != rb {
            return ra.cmp(&rb);
        }
        match (self.kind(a), self.kind(b)) {
            _ if ra == 15 => Ordering::Equal,
            // By UTF-16 code unit, as TypeScript compares strings.
            (Kind::Str(x), Kind::Str(y)) => x.encode_utf16().cmp(y.encode_utf16()),
            (Kind::Num(x), Kind::Num(y)) => f64::from_bits(*x).total_cmp(&f64::from_bits(*y)),
            (Kind::Bool(x), Kind::Bool(y)) => x.cmp(y),
            (Kind::Param { id: x, .. }, Kind::Param { id: y, .. }) => x.cmp(y),
            (Kind::Template(x), Kind::Template(y)) => x.written_cmp(y),
            _ if ra == 10 => {
                let (na, args_a) = self.written_name(a, object);
                let (nb, args_b) = self.written_name(b, object);
                na.encode_utf16().cmp(nb.encode_utf16()).then_with(|| {
                    for (x, y) in args_a.iter().zip(&args_b) {
                        let order = self.written_cmp(*x, *y, object);
                        if order != Ordering::Equal {
                            return order;
                        }
                    }
                    args_a.len().cmp(&args_b.len())
                })
            }
            // An object type written out keeps its place.
            _ => Ordering::Equal,
        }
    }

    /// A named object type's name and type arguments: `Array` and
    /// `[number]` of `number[]`, `Box` and `[string]` of the interface
    /// `Box<string>`.
    fn written_name(&self, ty: Ty, object: &dyn Fn(u32) -> String) -> (String, Vec<Ty>) {
        if let Some(name) = self.interface_name(ty) {
            let arguments = self.instances.get(&ty);
            return (
                name.to_string(),
                arguments.map_or_else(Vec::new, |(_, arguments)| arguments.to_vec()),
            );
        }
        match self.kind(ty) {
            Kind::Array {
                elem,
                readonly: false,
            } => ("Array".into(), vec![*elem]),
            Kind::Array {
                elem,
                readonly: true,
            } => ("ReadonlyArray".into(), vec![*elem]),
            Kind::Map { key, value } => ("Map".into(), vec![*key, *value]),
            Kind::Promise(value) => ("Promise".into(), vec![*value]),
            _ => (self.display(ty, object), Vec::new()),
        }
    }

    /// An object type in a message's words: written out, or its
    /// interface's name, where that stays short; else "an object".
    fn object_word(&self, ty: Ty, object: &dyn Fn(u32) -> String) -> String {
        if !self.written_short(ty) {
            return "an object".into();
        }
        let text = self.display(ty, object);
        // TypeScript's own limit before it cuts a type short in a message.
        if text.chars().count() > 160 {
            return "an object".into();
        }
        format!("`{text}`")
    }

    /// The type in a message's words: "a number", "a string or undefined".
    pub(crate) fn word(&self, ty: Ty, object: &dyn Fn(u32) -> String) -> String {
        let mut words: Vec<String> = Vec::new();
        for part in &self.written_order(self.parts(ty), object) {
            let word = match self.kind(*part) {
                Kind::Error => "an error".into(),
                Kind::Unknown => "an unknown value".into(),
                Kind::Never => "never".into(),
                Kind::Undefined | Kind::Void => "undefined".into(),
                Kind::Enum { .. } => article(&self.display(*part, object)),
                Kind::Key { .. } => format!("`{}`", self.display(*part, object)),
                Kind::EnumNs { .. } => format!("the enum {}", self.display(*part, object)),
                Kind::Boolean | Kind::Bool(_) => "a boolean".into(),
                Kind::Number | Kind::Num(_) => "a number".into(),
                Kind::String | Kind::Str(_) => "a string".into(),
                Kind::Template(pattern) => {
                    format!("a string of {}", self.pattern_text(pattern, object))
                }
                Kind::Symbol => "a symbol".into(),
                Kind::Color => "a color".into(),
                Kind::NonPrimitive => "an object".into(),
                Kind::Null => "null".into(),
                Kind::NonNullish => "an unknown value that is not null or undefined".into(),
                Kind::Object(o) => article(&object(*o)),
                Kind::Type(o) => format!("the type {}", object(*o)),
                Kind::Namespace(name) => format!("the namespace {name}"),
                Kind::Module(key) => format!("the module {key}"),
                Kind::Script(key) => format!("the JavaScript file {key}"),
                // An object type is named by its members, as TypeScript
                // names it, where they stay within a message.
                Kind::Record(_) | Kind::Indexed(_) => self.object_word(*part, object),
                Kind::Array { .. } | Kind::Tuple(_) => article(&self.display(*part, object)),
                Kind::Map { .. } => "a Map".into(),
                Kind::Promise(_) | Kind::Generator { .. } | Kind::Iterator { .. } => {
                    article(&self.display(*part, object))
                }
                Kind::Web(web) => article(web.name()),
                Kind::Function(_)
                | Kind::Method(..)
                | Kind::Global(Global::QsTr)
                | Kind::Global(Global::QsTrId)
                | Kind::Global(Global::Fetch)
                | Kind::Global(Global::Uri(_)) => "a function".into(),
                Kind::Global(Global::Class(web)) => format!("the class {}", web.name()),
                Kind::Global(Global::Promise) => "the class Promise".into(),
                Kind::Global(global) => global.name().into(),
                Kind::Param { name, .. } => format!("a `{name}`"),
                Kind::NoInfer(param) => format!("a `NoInfer<{}>`", self.display(*param, object)),
                Kind::Mapped { .. } => format!("a `{}`", self.display(*part, object)),
                Kind::Meet(parts)
                    if parts
                        .iter()
                        .all(|part| matches!(self.kind(*part), Kind::Template(_))) =>
                {
                    format!("a string of {}", self.display(*part, object))
                }
                Kind::Meet(_) => self.object_word(*part, object),
                Kind::Union(_) => unreachable!("a union's parts are not unions"),
            };
            if !words.contains(&word) {
                words.push(word);
            }
        }
        // What may be missing is said last, as TypeScript writes `T | undefined`.
        if let Some(at) = words.iter().position(|word| word == "undefined") {
            let missing = words.remove(at);
            words.push(missing);
        }
        words.join(" or ")
    }
}

/// A union's `parts` as TypeScript writes them, cut where it cuts them in
/// a message: past 160 characters, counting two between parts, the last
/// one alone follows how many are left out, where those are more than
/// three (`"a" | "b" | ... 23 more ... | "z"`).
fn union_text(mut parts: Vec<String>) -> String {
    let mut length = 0;
    let shown = parts.iter().position(|part| {
        let past = length > 160;
        length += part.chars().count() + 2;
        past
    });
    if let Some(shown) = shown {
        let last = parts.len() - 1;
        let more = last.saturating_sub(shown);
        if more > 3 {
            parts.splice(shown..last, [format!("... {more} more ...")]);
        }
    }
    parts.join(" | ")
}

/// An object type's members as TypeScript writes them: `{}` for none.
fn members_text(members: &[String]) -> String {
    if members.is_empty() {
        "{}".into()
    } else {
        format!("{{ {} }}", members.join("; "))
    }
}

/// `a real`, `an Item`.
pub(crate) fn article(word: &str) -> String {
    let an = word
        .chars()
        .next()
        .is_some_and(|c| "aeiouAEIOU".contains(c));
    if an {
        format!("an {word}")
    } else {
        format!("a {word}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn array(arena: &mut Arena, elem: Ty, readonly: bool) -> Ty {
        arena.intern(Kind::Array { elem, readonly })
    }

    fn wants(arena: &mut Arena, name: &str) {
        let field = Field {
            name: name.into(),
            ty: Ty::NUMBER,
            optional: false,
            readonly: false,
            symbol: false,
            numeric: false,
        };
        arena.intern(Kind::Record(Box::new([field])));
    }

    /// A number's key is the text JavaScript writes of it: an exponent from
    /// 22 digits before the point or 6 zeros after it (node's `String(x)`).
    #[test]
    fn a_number_key_is_written_as_javascript_writes_it() {
        for (value, text) in [
            (1e21, "1e+21"),
            (-1e21, "-1e+21"),
            (1e20, "100000000000000000000"),
            (123e19, "1.23e+21"),
            (1e-7, "1e-7"),
            (1e-6, "0.000001"),
            (2.0717e-89, "2.0717e-89"),
            (-2.5e-30, "-2.5e-30"),
            (1.5, "1.5"),
            (0.1, "0.1"),
            (16.0, "16"),
            (123456789012345680000.0, "123456789012345680000"),
            (1.7976931348623157e308, "1.7976931348623157e+308"),
            (5e-324, "5e-324"),
            // Two shortest texts read as this number, as near to it: the one
            // whose last digit is even.
            (0.5 + 2f64.powi(-17), "0.5000076293945312"),
            (0.0, "0"),
            (-0.0, "0"),
        ] {
            assert_eq!(number_key(value), text, "{value:e}");
        }
        assert!(is_number_name("1e+21"));
        assert!(!is_number_name("1000000000000000000000"));
        assert!(!is_number_name("1e21"));
        assert!(!is_number_name("0.0000001"));
    }

    #[test]
    fn an_array_has_made_only_the_members_an_object_type_names() {
        let mut arena = Arena::new();
        let before = arena.kinds.len();
        let numbers = array(&mut arena, Ty::NUMBER, false);
        assert_eq!(
            arena.kinds.len(),
            before + 1,
            "an array alone makes no member"
        );
        assert_eq!(arena.member_of_array(numbers, "push"), None);

        wants(&mut arena, "push");
        assert!(arena.member_of_array(numbers, "push").is_some());
        assert_eq!(arena.member_of_array(numbers, "map"), None);

        let strings = array(&mut arena, Ty::STRING, false);
        assert!(arena.member_of_array(strings, "push").is_some());
        let frozen = array(&mut arena, Ty::STRING, true);
        assert_eq!(arena.member_of_array(frozen, "push"), None);

        wants(&mut arena, "toString");
        assert!(arena.member_of_array(frozen, "toString").is_some());
        assert!(arena.member_of_array(numbers, "toString").is_some());
    }

    fn pattern(pieces: &[Piece]) -> Pattern {
        Pattern(pieces.to_vec().into_boxed_slice())
    }

    fn text(text: &str) -> Piece {
        Piece::Text(text.into())
    }

    #[test]
    fn a_key_is_read_left_to_right_as_tsc_reads_it() {
        let dashed = pattern(&[Piece::String, text("-"), Piece::Number]);
        assert!(dashed.matches("a-1"));
        // tsc's hole runs to the first `-`, which leaves `b-1` to `${number}`.
        assert!(!dashed.matches("a-b-1"));
        let adjacent = pattern(&[Piece::String, Piece::String, text("x")]);
        assert!(adjacent.matches("abx"));
        // A hole with a hole after it takes one character.
        assert!(!adjacent.matches("x"));
        let two = pattern(&[Piece::String, Piece::String, Piece::Number]);
        assert!(two.matches("ab1"));
        assert!(!two.matches("a1"));
        let numbers = pattern(&[Piece::Number, Piece::Number]);
        assert!(numbers.matches("12.5"));
        assert!(!numbers.matches("1.5.3"));
        let wide = pattern(&[Piece::String, Piece::Number]);
        assert!(wide.matches("\u{1f600}1"));
        let between = pattern(&[
            text("a"),
            Piece::String,
            text("b"),
            Piece::String,
            text("b"),
        ]);
        assert!(between.matches("abb"));
        assert!(between.matches("abxb"));
        assert!(!between.matches("ab"));
    }

    /// A pattern covers another where each key of that one is of it, as
    /// tsc reads a template against a template (checked against tsc 7.0.2).
    #[test]
    fn a_pattern_covers_the_patterns_whose_keys_are_of_it() {
        let data = pattern(&[text("data-"), Piece::String]);
        let numbered = pattern(&[text("data-"), Piece::Number]);
        assert!(data.covers(&numbered));
        assert!(!numbered.covers(&data));
        assert!(data.covers(&data));
        let between = pattern(&[text("a-"), Piece::Number, text("-x")]);
        assert!(pattern(&[text("a-"), Piece::String]).covers(&between));
        assert!(!pattern(&[text("b-"), Piece::String]).covers(&between));
        // A `${number}` hole takes a `${number}` hole, and no wider one.
        let number = pattern(&[Piece::Number]);
        assert!(number.is_number());
        assert!(number.covers(&number));
        assert!(!number.covers(&pattern(&[Piece::String])));
        assert!(!numbered.is_number());
    }

    /// A hole reads whole holes of the template it is held to, and the texts
    /// around them that are no text of its own.
    #[test]
    fn a_pattern_gives_each_hole_what_it_reads_of_a_template() {
        let pair = pattern(&[Piece::String, text("-"), Piece::String]);
        let source = pattern(&[text("a"), Piece::Number, text("-b-"), Piece::String]);
        let given = pair.given(&source).expect("of the pattern");
        let read: Vec<Vec<Piece>> = given.into_iter().map(|(_, read)| read).collect();
        assert_eq!(
            read,
            [
                vec![text("a"), Piece::Number],
                vec![text("b-"), Piece::String],
            ]
        );
        // The `-` is looked for in the texts: a hole may hold none.
        assert!(pair.given(&pattern(&[text("a"), Piece::String])).is_none());
        let key = pattern(&[text("k"), Piece::String]);
        let empty = key.given(&pattern(&[text("k")])).expect("of the pattern");
        assert!(empty[0].1.is_empty());
    }

    /// What a case leaves as it was is of the cased hole (checked against
    /// tsc 7.0.2).
    #[test]
    fn a_cased_hole_takes_a_template_its_case_leaves_as_it_was() {
        let upper = pattern(&[Case::Upper.hole(Piece::String)]);
        let capital = pattern(&[Case::Capital.hole(Piece::String)]);
        let loud = pattern(&[text("A"), Case::Upper.hole(Piece::String)]);
        let any = pattern(&[text("A"), Piece::String]);
        assert!(upper.covers(&loud));
        assert!(!upper.covers(&any));
        assert!(!upper.covers(&pattern(&[text("a"), Case::Upper.hole(Piece::String)])));
        assert!(capital.covers(&any));
        assert!(!capital.covers(&pattern(&[Piece::String, text("A")])));
        assert!(
            pattern(&[text("k"), Case::Upper.hole(Piece::String)])
                .covers(&pattern(&[text("kA"), Case::Upper.hole(Piece::String),]))
        );
    }

    /// A type parameter stays in the template it is a hole of, which then
    /// extends what the parameter does and is made anew for what a call
    /// puts in its place.
    #[test]
    fn a_template_of_a_type_parameter_is_made_for_what_takes_its_place() {
        let mut arena = Arena::new();
        let a = arena.str("a");
        let b = arena.str("b");
        let either = arena.union(vec![a, b]);
        let wide = arena.param("T", 0, Ty::STRING);
        let few = arena.param("V", 1, either);
        let key = arena.template(vec![text("k"), Piece::Hole(wide)]);
        let short = arena.template(vec![text("k"), Piece::Hole(few)]);
        assert!(arena.is_generic(key));

        let keys = arena.template(vec![text("k"), Piece::String]);
        assert_eq!(arena.template_base(key), Some(keys));
        assert_eq!(arena.template_base(keys), None);
        let ka = arena.str("ka");
        let kb = arena.str("kb");
        let both = arena.union(vec![ka, kb]);
        assert_eq!(arena.template_base(short), Some(both));

        assert_eq!(arena.substitute(key, &|_| Some(a)), ka);
        assert_eq!(arena.substitute(key, &|_| Some(either)), both);
        assert_eq!(arena.substitute(key, &|_| Some(Ty::STRING)), keys);
        assert_eq!(arena.substitute(key, &|_| Some(Ty::NEVER)), Ty::NEVER);
        assert_eq!(arena.substitute(key, &|_| Some(few)), short);

        let cased = arena.template(vec![Case::Upper.hole(Piece::Hole(wide))]);
        let loud = arena.str("A");
        assert_eq!(arena.substitute(cased, &|_| Some(a)), loud);
    }

    #[test]
    fn a_type_is_read_as_what_the_templates_in_it_extend() {
        let mut arena = Arena::new();
        let wide = arena.param("T", 0, Ty::STRING);
        let key = arena.template(vec![text("k"), Piece::Hole(wide)]);
        let keys = arena.template(vec![text("k"), Piece::String]);
        let auto = arena.str("auto");

        let either = arena.union(vec![key, auto]);
        let wanted = arena.array(either, true);
        let either = arena.union(vec![keys, auto]);
        let read = arena.array(either, true);
        assert_eq!(arena.with_templates(wanted, Ty::UNKNOWN), Some(read));
        let names = arena.array(auto, true);
        assert!(arena.has_template(read) && !arena.has_template(names));

        // What only names the type parameter stands for anything, but in a
        // union with something else.
        let both = arena.union(vec![key, wide]);
        assert_eq!(arena.with_templates(both, Ty::UNKNOWN), Some(keys));
        let mut pair = |first, second| {
            let elems = [first, second].map(|ty| Elem {
                ty,
                place: Place::Required,
            });
            arena.tuple(elems.to_vec(), false)
        };
        let (pair, read) = (pair(key, wide), pair(keys, Ty::UNKNOWN));
        assert_eq!(arena.with_templates(pair, Ty::UNKNOWN), Some(read));

        let list = arena.array(wide, false);
        assert_eq!(arena.with_templates(list, Ty::UNKNOWN), None);
        assert_eq!(arena.with_templates(keys, Ty::UNKNOWN), None);

        let mut gives = |ret| {
            arena.function(Sig {
                generics: Box::default(),
                params: Box::default(),
                rest: None,
                ret,
                guard: None,
            })
        };
        let (given, read, plain) = (gives(key), gives(keys), gives(wide));
        assert_eq!(arena.returning_templates(given), read);
        assert_eq!(arena.returning_templates(plain), plain);

        // At any depth, what a function returns is read so too, one that
        // returns a promise of it as well.
        let held = arena.array(given, true);
        let inside = arena.array(read, true);
        assert_eq!(arena.with_templates(held, Ty::UNKNOWN), Some(inside));
        assert_eq!(arena.with_templates(plain, Ty::UNKNOWN), None);
        let later = arena.intern(Kind::Promise(key));
        let read = arena.intern(Kind::Promise(keys));
        assert_eq!(arena.with_templates(later, Ty::ERROR), Some(read));
    }

    /// A type parameter is a hole where all that it extends is.
    #[test]
    fn a_type_parameter_is_a_hole_by_what_it_extends() {
        let mut arena = Arena::new();
        let text_or_number = arena.union(vec![Ty::STRING, Ty::NUMBER]);
        let held = arena.param("T", 0, text_or_number);
        let of_held = arena.param("V", 1, held);
        let open = arena.param("U", 2, Ty::UNKNOWN);
        for param in [held, of_held] {
            let options = arena.hole_options(param, false);
            assert!(matches!(options, Ok(options) if options == [vec![Piece::Hole(param)]]));
        }
        assert!(matches!(
            arena.hole_options(open, false),
            Err(Unfit::Misfit)
        ));
        // A value of it is written into the string whatever it is.
        let value = arena.hole_options(open, true);
        assert!(matches!(value, Ok(options) if options == [vec![Piece::String]]));
        assert!(matches!(
            arena.hole_options(Ty::ERROR, false),
            Err(Unfit::Open)
        ));
    }

    /// No key is of a hole whose type parameter has no type yet, and the
    /// full expression says so only of the sure one.
    #[test]
    fn the_hole_of_a_type_parameter_reads_no_key() {
        let mut arena = Arena::new();
        let param = arena.param("T", 0, Ty::STRING);
        let open = pattern(&[text("k"), Piece::Hole(param)]);
        assert!(!open.matches("ka"));
        let full = regex::Regex::new(&open.regex()).expect("a regular expression");
        let sure = regex::Regex::new(&open.sure_regex()).expect("a regular expression");
        assert!(full.is_match("ka"));
        assert!(!sure.is_match("ka"));
    }

    /// Backtracking over every split of the key took time exponential in
    /// the holes; tsc's single pass takes one pass however many there are.
    #[test]
    fn many_holes_and_a_long_key_take_one_pass() {
        let mut pieces = vec![Piece::String; 64];
        pieces.push(text("!"));
        let many = pattern(&pieces);
        let key = "a".repeat(100_000);
        let started = std::time::Instant::now();
        assert!(!many.matches(&key));
        assert!(many.matches(&format!("{key}!")));
        let numbers = pattern(&vec![Piece::Number; 64]);
        assert!(!numbers.matches(&"1".repeat(100_000)));
        assert!(numbers.matches(&"1".repeat(64)));
        assert!(
            started.elapsed() < std::time::Duration::from_secs(5),
            "took {:?}",
            started.elapsed()
        );
    }

    #[test]
    fn a_number_hole_reads_as_javascript_reads_a_number() {
        for number in [
            "1", "2.5", "5.", ".5", "1e3", "-1", "+1", "0x10", "0b101", "0o7",
        ] {
            assert!(is_number_text(number), "{number:?} is a number");
        }
        // `+text` drops JavaScript's white space and reads it alone as 0.
        for padded in [" 42", "42 ", " ", "\n", "\u{feff}1", "\u{a0}1\u{3000}"] {
            assert!(is_number_text(padded), "{padded:?} is a number");
        }
        let huge_hex = format!("0x{}", "f".repeat(300));
        for not in [
            "",
            "1px",
            "1_0",
            "Infinity",
            "-Infinity",
            "1e400",
            "--0x10",
            "-0x10",
            "0x",
            ".",
            "\u{85}1",
            "inf",
            "NaN",
            &huge_hex,
        ] {
            assert!(!is_number_text(not), "{not:?} is not a number");
        }
    }

    #[test]
    fn a_bigint_hole_reads_what_javascript_writes_before_its_n() {
        for bigint in ["0", "12", "-12", "0x1f", "0X1F", "-0o7", "0b101"] {
            assert!(is_bigint_text(bigint), "{bigint:?} is a bigint");
        }
        // A character of more than one byte ends no prefix in the middle.
        for not in [
            "", "01", "1.0", " 1", "+1", "1_0", "0x", "0b2", "-", "1e3", "€", "-€", "0€", "0x€",
            "é1", "0xé",
        ] {
            assert!(!is_bigint_text(not), "{not:?} is not a bigint");
        }
        let id = pattern(&[Piece::BigInt, text("n")]);
        assert!(id.matches("-12n"));
        assert!(!id.matches("1.5n"));
        assert!(!id.matches("€n"));
        assert!(!pattern(&[Piece::BigInt]).matches("€"));
    }

    /// A template's regular expression, which an MCP schema holds a key to,
    /// lets by every key the checker reads as of it.
    #[test]
    fn a_template_regex_leaves_out_no_key_of_the_template() {
        let patterns = [
            (pattern(&[text("data-"), Piece::String]), "^data-"),
            (pattern(&[text("row-"), Piece::Number]), "^row-(?:"),
            (pattern(&[Piece::BigInt, text("n")]), ""),
            (
                pattern(&[Piece::String, text("-"), Piece::Number]),
                "^[^\\-]*-",
            ),
            (
                pattern(&[Piece::String, text(".a"), Piece::String, text("$")]),
                "",
            ),
            (pattern(&[Piece::Number, Piece::String]), "^[0-9"),
        ];
        let keys = [
            "data-", "data-x", "row-1", "row-1.5", "row-0x10", "row- 1", "row-x", "-12n", "0x1fn",
            "1.5n", "a-1", "a-b-1", "x.a.b$", "x.ab$", "1x", "1", "x", "",
        ];
        for (pattern, starts) in &patterns {
            let regex = pattern.regex();
            assert!(regex.starts_with(starts), "{pattern}: {regex}");
            let compiled = regex::Regex::new(&regex).expect("a regular expression");
            for key in keys {
                if pattern.matches(key) {
                    assert!(
                        compiled.is_match(key),
                        "{pattern} reads {key:?}, {regex} does not"
                    );
                }
            }
        }
        let dashed = regex::Regex::new(&patterns[3].0.regex()).expect("a regular expression");
        assert!(!dashed.is_match("ab"));
        assert!(
            !regex::Regex::new(&patterns[1].0.regex())
                .unwrap()
                .is_match("row-x")
        );
    }

    /// A hole stops where tsc stops reading it, at the first of the one
    /// character after it, so the regular expression of a template reads a
    /// key no other way than the checker; and the sure one finds only keys
    /// of the template, a finite number in each `${number}` hole.
    #[test]
    fn a_template_regex_stops_each_hole_where_the_checker_does() {
        let full = |p: &Pattern| regex::Regex::new(&p.regex()).expect("a regular expression");
        let dotted = pattern(&[Piece::Number, text("."), Piece::Number]);
        assert!(!dotted.matches(".1.2"));
        assert!(!full(&dotted).is_match(".1.2"));
        assert!(full(&dotted).is_match("1.2"));
        let signed = pattern(&[Piece::Number, text("-"), Piece::BigInt]);
        assert!(!signed.matches("-1-2"));
        assert!(!full(&signed).is_match("-1-2"));
        assert!(full(&signed).is_match("1e3-2"));
        let exponent = pattern(&[Piece::BigInt, text("e"), Piece::Number]);
        assert!(!full(&exponent).is_match("0xee1"));
        assert!(full(&exponent).is_match("0x1e1"));
        assert!(exponent.matches("0x1e1"));
        let row = pattern(&[text("row-"), Piece::Number]);
        let sure = regex::Regex::new(&row.sure_regex()).unwrap();
        assert!(sure.is_match("row-1.5e99"));
        assert!(!sure.is_match("row-1e400"));
        assert!(full(&row).is_match("row-1e400"));
        let data = pattern(&[text("data-"), Piece::String]);
        assert_eq!(data.sure_regex(), data.regex());
        let patterns = [
            dotted,
            signed,
            exponent,
            row,
            pattern(&[Piece::String, text(".a"), Piece::String, text("$")]),
            pattern(&[Piece::Number, text("px"), Piece::String]),
            pattern(&[Piece::BigInt, text("n-"), Piece::Number]),
            pattern(&[Piece::Number, Piece::Number]),
        ];
        let keys = [
            ".1.2",
            "1.2",
            "1..2",
            "1.2.3",
            " 1. 2",
            "0x1.0b1",
            "-1-2",
            "1-2",
            "1e3-2",
            "0x1-0",
            "0xee1",
            "0x1e1",
            "1e1e1",
            "row-1",
            "row-1e400",
            "row-0x1f",
            "x.a.b$",
            "x.ab$",
            ".a.a$",
            "1pxa",
            "1px",
            "1pxpx",
            "-1n-2",
            "1n-n-2",
            "12",
            "1",
            "",
        ];
        for pattern in &patterns {
            let full = full(pattern);
            let exact = pattern.sure_regex() == pattern.regex();
            let sure = regex::Regex::new(&pattern.sure_regex()).expect("a regular expression");
            for key in keys {
                let of = pattern.matches(key);
                assert!(!of || full.is_match(key), "{pattern} reads {key:?}");
                assert!(of || !sure.is_match(key), "{pattern} does not read {key:?}");
                if exact {
                    assert_eq!(of, full.is_match(key), "{pattern} and {key:?}");
                }
            }
        }
        for key in [".1.2", "1.2", "1..2", "1.2.3", "1e1e1"] {
            assert_eq!(
                patterns[0].matches(key),
                full(&patterns[0]).is_match(key),
                "{key:?}"
            );
        }
    }

    /// A cased hole reads text its case leaves as it is and its inside
    /// takes, and is written as tsc writes it (checked against tsc 7.0.2).
    #[test]
    fn a_cased_hole_reads_what_its_case_keeps() {
        let upper = |hole: Piece| Case::Upper.hole(hole);
        let shout = pattern(&[text("PRE-"), upper(Piece::String)]);
        assert!(shout.matches("PRE-AB1"));
        assert!(shout.matches("PRE-"));
        assert!(!shout.matches("PRE-aB"));
        assert_eq!(shout.to_string(), "`PRE-${Uppercase<string>}`");
        let alone = pattern(&[upper(Piece::String)]);
        assert_eq!(alone.to_string(), "`Uppercase<string>`");
        // A hole already in the case is as it was.
        assert_eq!(upper(upper(Piece::String)), upper(Piece::String));
        let number = pattern(&[text("N"), upper(Piece::Number)]);
        assert_eq!(number.to_string(), "`N${Uppercase<`${number}`>}`");
        assert!(number.matches("N12"));
        // `1e3` is a number, but `Uppercase` writes it `1E3`.
        assert!(!number.matches("N1e3"));
        assert!(number.matches("N1E3"));
        let capital = pattern(&[Case::Capital.hole(Piece::String), text("-x")]);
        assert_eq!(capital.to_string(), "`${Capitalize<string>}-x`");
        assert!(capital.matches("Ab-x"));
        assert!(!capital.matches("ab-x"));
        let patterns = [
            shout,
            alone,
            number,
            capital,
            pattern(&[Case::Lower.hole(Piece::BigInt), text("n")]),
            pattern(&[Case::Uncapital.hole(Piece::String), Piece::String]),
            pattern(&[upper(Piece::String), text("-"), Piece::Number]),
        ];
        let keys = [
            "",
            "PRE-",
            "PRE-AB",
            "PRE-aB",
            "PRE-\u{e9}",
            "N12",
            "N1e3",
            "N1E3",
            "N0x1F",
            "Ab-x",
            "ab-x",
            "\u{c9}b-x",
            "12n",
            "0x1fn",
            "0X1Fn",
            "-1n",
            "aB",
            "AB",
            "A-1",
            "a-1",
            "-1",
            "ß",
            "SS-2",
        ];
        for pattern in &patterns {
            let sure = regex::Regex::new(&pattern.sure_regex()).expect("a regular expression");
            let full = regex::Regex::new(&pattern.regex()).expect("a regular expression");
            for key in keys {
                let of = pattern.matches(key);
                assert!(!of || full.is_match(key), "{pattern} reads {key:?}");
                assert!(of || !sure.is_match(key), "{pattern} does not read {key:?}");
            }
        }
    }

    /// The expression a tool's argument is held to finds the numbers a cased
    /// `${number}` holds, a point, an exponent and another base among them,
    /// each only as its case writes it (checked against tsc 7.0.2).
    #[test]
    fn a_cased_number_is_found_as_its_case_writes_it() {
        let upper = pattern(&[text("N"), Case::Upper.hole(Piece::Number)]);
        let lower = pattern(&[text("N"), Case::Lower.hole(Piece::Number)]);
        for (pattern, of, not) in [
            (
                &upper,
                ["N1.5", "N12", "N-0.25", "N1E3", "N1E-7", "N0X1F"],
                ["N1e3", "N0x1f", "N0x1F", "N1.5.2", "N", "N1E999"],
            ),
            (
                &lower,
                ["N1.5", "N12", "N-0.25", "N1e3", "N1e-7", "N0x1f"],
                ["N1E3", "N0X1F", "N0x1F", "N1.5.2", "N", "N1e999"],
            ),
        ] {
            let sure = regex::Regex::new(&pattern.sure_regex()).expect("a regular expression");
            for key in of {
                assert!(pattern.matches(key), "{pattern} reads {key:?}");
                assert!(sure.is_match(key), "{pattern} finds {key:?}");
            }
            for key in not {
                assert!(!pattern.matches(key), "{pattern} does not read {key:?}");
                assert!(!sure.is_match(key), "{pattern} does not find {key:?}");
            }
        }
    }

    /// What two types meet in is tsc's intersection of them (checked against
    /// tsc 7.0.2).
    #[test]
    fn types_meet_as_tsc_reduces_an_intersection() {
        let mut arena = Arena::new();
        let record = |arena: &mut Arena, name: &str, ty: Ty| {
            let field = Field {
                name: name.into(),
                ty,
                optional: false,
                readonly: false,
                symbol: false,
                numeric: false,
            };
            arena.intern(Kind::Record(Box::new([field])))
        };
        let a = record(&mut arena, "a", Ty::NUMBER);
        let b = record(&mut arena, "b", Ty::STRING);
        let starts = pattern(&[text("a"), Piece::String]);
        let starts = arena.intern(Kind::Template(starts));
        let ends = pattern(&[Piece::String, text("b")]);
        let ends = arena.intern(Kind::Template(ends));
        let ab = arena.intern(Kind::Str("ab".into()));
        let bb = arena.intern(Kind::Str("bb".into()));
        for (types, met) in [
            ([Ty::STRING, Ty::NUMBER], Ty::NEVER),
            ([Ty::OBJECT, Ty::STRING], Ty::NEVER),
            ([Ty::UNDEFINED, a], Ty::NEVER),
            ([Ty::STRING, ab], ab),
            ([starts, ab], ab),
            ([starts, bb], Ty::NEVER),
            ([starts, Ty::STRING], starts),
            ([Ty::UNKNOWN, a], a),
            ([Ty::NON_NULLISH, a], a),
            ([Ty::ERROR, a], Ty::ERROR),
            ([a, a], a),
        ] {
            assert_eq!(arena.meet(types), met, "{types:?}");
            let [one, other] = types;
            assert_eq!(arena.meet([other, one]), met, "{types:?}, the other way");
        }
        // Two object types are one of the members of both, two templates
        // and an object type beside a string stay.
        let both = arena.meet([a, b]);
        assert_eq!(arena.met_parts(both), Some(&[a, b][..]));
        assert_eq!(arena.object_part(both), Some(both));
        assert_eq!(arena.meet([both, a]), both);
        let two = arena.meet([starts, ends]);
        assert_eq!(arena.met_parts(two), Some(&[starts, ends][..]));
        let tagged = arena.meet([Ty::STRING, a]);
        assert_eq!(arena.base(tagged), Ty::STRING);
        assert_eq!(arena.object_part(tagged), Some(a));
        // One of a union is that of each of its parts.
        let either = arena.union([a, Ty::NULL]);
        assert_eq!(arena.meet([either, b]), both);
    }

    /// tsc makes `never` of an intersection that a member told by a literal
    /// leaves no value of, whatever other types are in it (checked against
    /// tsc 7.0.2).
    #[test]
    fn no_value_is_of_a_type_met_with_two_that_a_literal_tells_apart() {
        fn record(arena: &mut Arena, name: &str, ty: Ty, optional: bool) -> Ty {
            arena.intern(Kind::Record(Box::new([Field {
                name: name.into(),
                ty,
                optional,
                readonly: false,
                symbol: false,
                numeric: false,
            }])))
        }
        fn tuple(arena: &mut Arena, ty: Ty, place: Place) -> Ty {
            arena.tuple(vec![Elem { ty, place }], false)
        }
        let mut arena = Arena::new();
        let [x, y] = ["x", "y"].map(|text| arena.intern(Kind::Str(text.into())));
        let [one, two] = [1.0, 2.0].map(|value| arena.num(value));
        let a = record(&mut arena, "kind", x, false);
        let b = record(&mut arena, "kind", y, false);
        let starts = pattern(&[text("a"), Piece::String]);
        let starts = arena.intern(Kind::Template(starts));
        let list = arena.array(Ty::NUMBER, false);
        let fixed = arena.array(Ty::NUMBER, true);
        let single = tuple(&mut arena, one, Place::Required);
        let other = tuple(&mut arena, two, Place::Required);
        let perhaps = tuple(&mut arena, one, Place::Optional);
        let map = arena.intern(Kind::Map {
            key: Ty::STRING,
            value: Ty::NUMBER,
        });
        let call = arena.function(Sig {
            generics: Box::new([]),
            params: Box::new([]),
            rest: None,
            ret: Ty::VOID,
            guard: None,
        });
        let free = arena.param("T", 0, Ty::UNKNOWN);
        let string = arena.param("S", 0, Ty::STRING);
        for beside in [
            Ty::STRING,
            Ty::NUMBER,
            Ty::BOOLEAN,
            Ty::TRUE,
            Ty::SYMBOL,
            Ty::OBJECT,
            Ty::NON_NULLISH,
            x,
            one,
            starts,
            list,
            fixed,
            single,
            map,
            call,
            free,
            string,
        ] {
            for types in [[beside, a, b], [a, beside, b], [a, b, beside]] {
                let met = arena.meet(types);
                assert!(arena.is_never(met), "{types:?}");
                assert_eq!(arena.union([met, Ty::NULL]), Ty::NULL, "{types:?}");
            }
            let met = arena.meet([beside, a]);
            assert!(!arena.is_never(met), "{beside:?} and one of the two");
        }
        // Its own members tell it apart as well, and a type parameter's
        // those of what it extends.
        let bound = arena.param("A", 0, a);
        let inner = arena.param("B", 0, bound);
        let either = arena.union([a, b]);
        let either = arena.param("E", 0, either);
        let long = record(&mut arena, "length", x, false);
        let short = record(&mut arena, "length", one, false);
        let sized = record(&mut arena, "size", x, false);
        let first = record(&mut arena, "0", two, false);
        let first_or_none = record(&mut arena, "0", two, true);
        let place = record(&mut arena, "0", x, false);
        for (types, never) in [
            ([Ty::STRING, long], true),
            ([Ty::STRING, short], false),
            ([list, long], true),
            ([list, short], false),
            ([list, place], false),
            ([single, short], false),
            ([single, first], true),
            ([single, first_or_none], true),
            ([single, other], true),
            ([perhaps, first], true),
            ([perhaps, first_or_none], false),
            ([map, sized], true),
            ([call, long], false),
            ([bound, b], true),
            ([inner, b], true),
            ([either, b], false),
            ([string, long], true),
        ] {
            let met = arena.meet(types);
            assert_eq!(arena.is_never(met), never, "{types:?}");
        }
    }

    /// An intersection is worked out to its end however deep its types' own
    /// members meet: a type holds only types made before it, so each member
    /// met is of older types than the whole. What it is hangs neither on
    /// which was asked for first nor on what was asked for before.
    #[test]
    fn an_intersection_of_deep_types_ends_and_is_one_whichever_is_asked_first() {
        const DEEP: usize = 64;
        let field = |name: &str, ty: Ty| Field {
            name: name.into(),
            ty,
            optional: false,
            readonly: false,
            symbol: false,
            numeric: false,
        };
        // `{ self: { self: …; list: …[] }; list: …[] }`, `DEEP` times.
        let chain = |arena: &mut Arena, tag: &str| {
            let tag = arena.intern(Kind::Str(tag.into()));
            let mut chain = vec![arena.intern(Kind::Record(Box::new([field("k", tag)])))];
            for _ in 0..DEEP {
                let last = chain[chain.len() - 1];
                let list = arena.array(last, false);
                let fields = [field("self", last), field("list", list)];
                chain.push(arena.intern(Kind::Record(Box::new(fields))));
            }
            chain
        };
        let mut down = Arena::new();
        let (a, b) = (chain(&mut down, "a"), chain(&mut down, "b"));
        let whole = down.meet([a[DEEP], b[DEEP]]);
        let mut up = Arena::new();
        let (c, d) = (chain(&mut up, "a"), chain(&mut up, "b"));
        let met: Vec<Ty> = (0..=DEEP).map(|at| up.meet([c[at], d[at]])).collect();
        assert_eq!(down.meet([a[DEEP], b[DEEP]]), whole);
        for at in 0..=DEEP {
            let first = down.meet([a[at], b[at]]);
            // Only the innermost has a member that tells its types apart.
            assert_eq!(down.is_never(first), at == 0, "{at} asked for last");
            assert_eq!(up.is_never(met[at]), at == 0, "{at} asked for first");
        }
        let inner = down.field(whole, "self", false).expect("a member").ty;
        assert_eq!(inner, down.meet([a[DEEP - 1], b[DEEP - 1]]));
    }

    /// `A & B` and `B & A` are two types that hold the same values, as tsc
    /// keeps them: which is first is what an overload is looked up by, and
    /// how the type is written.
    #[test]
    fn an_intersection_keeps_the_order_it_is_written_in() {
        let mut arena = Arena::new();
        let record = |arena: &mut Arena, name: &str| {
            let field = Field {
                name: name.into(),
                ty: Ty::NUMBER,
                optional: false,
                readonly: false,
                symbol: false,
                numeric: false,
            };
            arena.intern(Kind::Record(Box::new([field])))
        };
        let (a, b) = (record(&mut arena, "a"), record(&mut arena, "b"));
        let (one, other) = (arena.meet([a, b]), arena.meet([b, a]));
        assert_ne!(one, other);
        assert!(arena.same(one, other));
        let written = |ty| arena.display(ty, &|_| String::new());
        assert_eq!(written(one), "{ a: number } & { b: number }");
        assert_eq!(written(other), "{ b: number } & { a: number }");
    }

    /// Case mappings one inside another map a text one after another, the
    /// innermost first, as tsc does (checked against tsc 7.0.2): `ABC` is of
    /// `Uppercase<Lowercase<string>>`, though `Lowercase` alone changes it.
    #[test]
    fn cases_one_inside_another_map_one_after_another() {
        let of = |outer: Case, inner: Case| pattern(&[outer.hole(inner.hole(Piece::String))]);
        let cases = [
            (of(Case::Upper, Case::Lower), "ABC", "aBC"),
            (of(Case::Lower, Case::Upper), "abc", "Abc"),
            (of(Case::Capital, Case::Lower), "Abc", "ABc"),
            (of(Case::Uncapital, Case::Upper), "aBC", "abc"),
        ];
        for (pattern, of, not) in &cases {
            assert!(pattern.matches(of), "{pattern} reads {of:?}");
            assert!(!pattern.matches(not), "{pattern} does not read {not:?}");
            let sure = regex::Regex::new(&pattern.sure_regex()).expect("a regular expression");
            let full = regex::Regex::new(&pattern.regex()).expect("a regular expression");
            assert!(
                sure.is_match(of),
                "{pattern}: {} and {of:?}",
                pattern.sure_regex()
            );
            for key in [
                "", "A", "a", "ABC", "aBC", "abc", "Abc", "ABc", "a1", "\u{e9}",
            ] {
                let reads = pattern.matches(key);
                assert!(!reads || full.is_match(key), "{pattern} reads {key:?}");
                assert!(
                    reads || !sure.is_match(key),
                    "{pattern} does not read {key:?}"
                );
            }
        }
    }

    /// A class leaves out a character at either end of a range, NUL and
    /// those beside the surrogates among them, and writes one past the
    /// Basic Multilingual Plane as one code point.
    #[test]
    fn a_class_leaves_out_any_character() {
        assert_eq!(
            class(&[('\0', 'z')], Some('\0')).as_deref(),
            Some("[\\u0001-z]")
        );
        assert_eq!(class(&[('\0', '\0')], Some('\0')), None);
        assert_eq!(
            class(&[('\u{d000}', '\u{e100}')], Some('\u{e000}')).as_deref(),
            Some("[\\uD000-\\uD7FF\\uE001-\\uE100]")
        );
        assert_eq!(
            class(&[('\u{d000}', '\u{e100}')], Some('\u{d7ff}')).as_deref(),
            Some("[\\uD000-\\uD7FE\\uE000-\\uE100]")
        );
        let wide = class(&[('a', '\u{1f600}')], Some('b')).expect("a class");
        assert_eq!(wide, "[ac-\\u{1F600}]");
        let wide = regex::Regex::new(&wide).expect("a regular expression");
        assert!(wide.is_match("\u{1f600}"));
        assert!(!wide.is_match("b"));
        // A cased hole before a text that starts with NUL.
        let nul = pattern(&[Case::Upper.hole(Piece::String), text("\0@"), Piece::String]);
        let sure = regex::Regex::new(&nul.sure_regex()).expect("a regular expression");
        assert!(nul.matches("AB\0@x"));
        assert!(sure.is_match("AB\0@x"));
        assert!(!sure.is_match("aB\0@x"));
    }

    /// A `${string}` hole that runs to a longer text reads exactly what tsc
    /// reads, up to where that text is first found, in both expressions:
    /// every text of up to two characters for the hole's text, and every
    /// key of up to seven, of three letters.
    #[test]
    fn a_string_hole_runs_to_the_first_of_a_longer_text_exactly() {
        let letters = ['a', 'b', 'c'];
        let mut keys: Vec<String> = vec![String::new()];
        let mut last: Vec<String> = vec![String::new()];
        for _ in 0..7 {
            last = last
                .iter()
                .flat_map(|key| letters.iter().map(move |c| format!("{key}{c}")))
                .collect();
            keys.extend(last.iter().cloned());
        }
        let mut texts: Vec<String> = Vec::new();
        for len in 2..=4 {
            texts.extend(
                keys.iter()
                    .filter(|k| k.len() == len && !k.contains('c'))
                    .cloned(),
            );
        }
        for after in &texts {
            for pattern in [
                pattern(&[Piece::String, text(after), Piece::String]),
                pattern(&[text("c"), Piece::String, text(after)]),
                pattern(&[Piece::String, text(after), Piece::Number]),
            ] {
                let full = regex::Regex::new(&pattern.regex()).expect("a regular expression");
                let sure = regex::Regex::new(&pattern.sure_regex()).expect("a regular expression");
                let exact = !pattern.0.contains(&Piece::Number);
                for key in &keys {
                    let reads = pattern.matches(key);
                    assert!(!reads || full.is_match(key), "{pattern} reads {key:?}");
                    assert!(
                        reads || !sure.is_match(key),
                        "{pattern} does not read {key:?}"
                    );
                    if exact {
                        assert_eq!(reads, sure.is_match(key), "{pattern} and {key:?}");
                    }
                }
            }
        }
        // The text after a `${number}`: the hole before it reads `ya`.
        let value = pattern(&[text("x"), Piece::String, text("yz"), Piece::Number]);
        let sure = regex::Regex::new(&value.sure_regex()).expect("a regular expression");
        assert!(value.matches("xyayz1"));
        assert!(sure.is_match("xyayz1"));
        assert!(!sure.is_match("xyzyz1"));
        assert!(!value.matches("xyzyz1"));
    }

    #[test]
    fn a_wider_index_holds_the_keys_of_a_narrower_one() {
        let number = pattern(&[Piece::Number]);
        let data = pattern(&[text("data-"), Piece::String]);
        let data_number = pattern(&[text("data-"), Piece::Number]);
        assert!(Keys::String.holds(&Keys::Number));
        assert!(Keys::String.holds(&Keys::Pattern(&data)));
        assert!(!Keys::String.holds(&Keys::Symbol));
        assert!(!Keys::String.holds(&Keys::String));
        assert!(Keys::Number.holds(&Keys::Pattern(&number)));
        assert!(!Keys::Number.holds(&Keys::Pattern(&data_number)));
        assert!(!Keys::Pattern(&number).holds(&Keys::Number));
        assert!(Keys::Pattern(&data).holds(&Keys::Pattern(&data_number)));
        assert!(!Keys::Pattern(&data_number).holds(&Keys::Pattern(&data)));
        assert!(!Keys::Pattern(&data).holds(&Keys::Pattern(&data)));
        assert!(!Keys::Symbol.holds(&Keys::String));
    }
}
