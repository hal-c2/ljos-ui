//! What compiling a shipped file ahead of time reads (ARCHITECTURE.md §5.4,
//! the amendment for shipped files).
//!
//! The functions of a file's module are JavaScript text, which the runtime
//! never parses itself. A build that compiles a file to Rust needs their
//! code as a tree, and that tree is here, beside the rest of the IR, so that
//! the generator (`ljos_aot`) reads the IR and nothing else: the compiler
//! lowers a function to a [`Body`] or says why it cannot, and the generator
//! types it against the file's declarations.
//!
//! The tree is the part of JavaScript a typed QML script, and a TypeScript
//! module of plain functions and constants, is written in: literals, names,
//! members, calls, the operators, `if`, `switch`, loops, `return`, local
//! `const`/`let`, arrays, records and arrows. Anything else never reaches
//! it.
//!
//! [`content_key`] is how compiled code is matched to a file: the runtime
//! uses code compiled for a file only when the file it loaded is the very one
//! the code was made from.

use alloc::{boxed::Box, string::String, vec::Vec};
use core::fmt;

use serde::{Deserialize, Serialize};

pub use crate::tier1::{BinaryOp, UnaryOp};
use crate::{CompiledFile, Docs, IR_VERSION};

/// A file's module as the generator reads it: by [`crate::ExprId`], each
/// expression's function as a tree, or why it is not one.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Module {
    pub functions: Vec<Result<Body, Refused>>,
    /// The context of the file's own `qsTr`, when the module binds one.
    pub context: Option<String>,
    /// The file's scripts, by their index in [`CompiledFile::scripts`].
    pub scripts: Vec<Result<ScriptModule, Refused>>,
}

/// A script (a `.ts` module, a `.js` file) as the generator reads it: the
/// functions and constants it declares at its top, and which of them its
/// object has. A script with anything else at its top (a variable, a
/// statement that runs) stays with the JavaScript engine whole.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ScriptModule {
    /// [`crate::Script::key`].
    pub key: String,
    /// In the order the script declares them.
    pub functions: Vec<(String, Result<Body, Refused>)>,
    /// `const name = value`, in order: one may read those before it.
    pub consts: Vec<(String, Result<Expr, Refused>)>,
    /// The names the script's object has.
    pub exports: Vec<String>,
}

/// Why an expression stays with the dynamic tiers: what a report groups by
/// and which one.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Refused {
    pub kind: String,
    pub detail: String,
}

impl Refused {
    pub fn new(kind: impl Into<String>, detail: impl Into<String>) -> Self {
        Refused {
            kind: kind.into(),
            detail: detail.into(),
        }
    }
}

impl fmt::Display for Refused {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.detail.is_empty() {
            f.write_str(&self.kind)
        } else {
            write!(f, "{}: {}", self.kind, self.detail)
        }
    }
}

/// One function of the module, as the generator reads it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Body {
    /// The names the call's arguments are given: a signal's parameters, a
    /// function's.
    pub formals: Vec<String>,
    pub code: Code,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Code {
    Statements(Vec<Stmt>),
    /// An arrow function written without braces: its value is the result.
    Expression(Expr),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Stmt {
    Expr(Expr),
    /// `const` or `let`, one name.
    Let {
        name: String,
        constant: bool,
        init: Option<Expr>,
    },
    If {
        test: Expr,
        then: Vec<Stmt>,
        otherwise: Vec<Stmt>,
    },
    Return(Option<Expr>),
    /// Cases are compared with `===`; `None` is `default`. A case without
    /// a `break` or `return` at its end falls into the next.
    Switch {
        on: Expr,
        cases: Vec<(Option<Expr>, Vec<Stmt>)>,
    },
    /// Out of the `switch` around it.
    Break,
    Block(Vec<Stmt>),
    // Last, so that the variants before it keep their serialised index
    // and the code compiled for them keeps its key.
    /// `using`, one name: a constant whose value is disposed of when its
    /// block ends.
    Using {
        name: String,
        init: Expr,
    },
    /// `while`, `for` and `do`: `init` once, then `test` before each pass
    /// (after it with `after`, a `do`), `update` at the end of each. `break`
    /// leaves the innermost loop or `switch`, `continue` goes to `update`.
    Loop {
        init: Vec<Stmt>,
        test: Option<Expr>,
        update: Option<Expr>,
        body: Vec<Stmt>,
        after: bool,
    },
    /// `for (const name of iter)`.
    ForOf {
        name: String,
        iter: Expr,
        body: Vec<Stmt>,
    },
    Continue,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Expr {
    Number(f64),
    String(String),
    Bool(bool),
    Null,
    Undefined,
    /// A parameter, a local or a global.
    Name(String),
    Member(Box<Expr>, String),
    Call {
        callee: Box<Expr>,
        args: Vec<Expr>,
    },
    Unary(UnaryOp, Box<Expr>),
    Binary(BinaryOp, Box<Expr>, Box<Expr>),
    /// `&&` when true, `||` when false.
    Logical {
        and: bool,
        a: Box<Expr>,
        b: Box<Expr>,
    },
    Conditional {
        test: Box<Expr>,
        then: Box<Expr>,
        otherwise: Box<Expr>,
    },
    /// `target = value`, or `target op= value` with `op`.
    Assign {
        op: Option<BinaryOp>,
        target: Box<Expr>,
        value: Box<Expr>,
    },
    /// `++` or `--`, before or after.
    Update {
        increment: bool,
        prefix: bool,
        target: Box<Expr>,
    },
    // Last, for the same reason as `Stmt::Using`.
    /// `[a, b]`.
    Array(Vec<Expr>),
    /// `{ a: x, b: y }`, the keys as written, in order.
    Object(Vec<(String, Expr)>),
    /// `a[i]`.
    Index(Box<Expr>, Box<Expr>),
    /// `a ?? b`.
    Nullish(Box<Expr>, Box<Expr>),
    /// A chain with `?.` in it: where an [`Expr::Optional`] inside ends it.
    Chain(Box<Expr>),
    /// `a` of `a?.`: the chain around it is `undefined` when `a` is `null`
    /// or `undefined`.
    Optional(Box<Expr>),
    /// `(a, b)`: each in turn, the last's value.
    Sequence(Vec<Expr>),
    /// `key in a`.
    In(Box<Expr>, Box<Expr>),
    /// An arrow function: called where it is written, or handed to an
    /// array's method.
    Arrow(Box<Body>),
}

/// What a file's compiled code is matched by: the whole of the compiled
/// file, so that code made from other text, or from the same text compiled
/// against other types, is never run for it. A file a development build
/// changes (hot reload) has another key and runs in the dynamic tiers.
///
/// The descriptions ([`CompiledFile::docs`]) are left out: no code reads
/// them, and a build that drops them (`--strip-docs`) must still match the
/// code made from the file that had them.
///
/// A file whose scripts' text was dropped
/// ([`CompiledFile::strip_script_text`]) keeps that text's digest
/// ([`CompiledFile::stripped`]), which is in the key: code made from one
/// script body does not match a file stripped from another.
pub fn content_key(file: &CompiledFile) -> [u8; 32] {
    let mut hasher = blake3::Hasher::new();
    hasher.update(&IR_VERSION.to_le_bytes());
    // Nothing to leave out, as in every file a device has: hashed as it
    // serialises, so no copy of the file is made to read its key.
    let hashed = if file.docs.is_empty() {
        postcard::serialize_with_flavor(file, Hashed::new(&mut hasher))
    } else {
        without_docs(file).map(|bytes| update_by_chunks(&mut hasher, &bytes))
    };
    // The IR serialises: a file that did not would have no key worth
    // having, and gets one nothing matches.
    if hashed.is_err() {
        hasher = blake3::Hasher::new();
        hasher.update(&IR_VERSION.to_le_bytes());
        hasher.update(b"unserialisable");
        hasher.update(file.file.as_bytes());
        hasher.update(&file.source_hash);
    }
    *hasher.finalize().as_bytes()
}

/// The most a hasher is fed at a time: one blake3 chunk.
const CHUNK: usize = 1024;

/// Feeds `bytes` to `hasher` at most one blake3 chunk (1 KiB) at a time on
/// a device: the same hash, as blake3 defines it, without the path that
/// hashes many chunks in one call. Built by the Xtensa toolchain
/// (`opt-level = "s"`), that path writes its subtrees' outputs past a slice
/// it took as empty and panics, or, inlined otherwise, comes out with
/// another hash: a device's key then matches no compiled code made on the
/// desktop. Elsewhere that path is the fast one, and is taken.
fn update_by_chunks(hasher: &mut blake3::Hasher, bytes: &[u8]) {
    let most = if cfg!(any(target_arch = "xtensa", test)) {
        CHUNK
    } else {
        bytes.len().max(1)
    };
    for piece in bytes.chunks(most) {
        hasher.update(piece);
    }
}

/// Where postcard writes a file that is only hashed: a chunk's worth is
/// gathered, since most of what a file serialises to is a byte or two at a
/// time, and fed to the hasher when it is full.
struct Hashed<'a> {
    hasher: &'a mut blake3::Hasher,
    held: [u8; CHUNK],
    len: usize,
}

impl<'a> Hashed<'a> {
    fn new(hasher: &'a mut blake3::Hasher) -> Self {
        Hashed {
            hasher,
            held: [0; CHUNK],
            len: 0,
        }
    }
}

impl postcard::ser_flavors::Flavor for Hashed<'_> {
    type Output = ();

    fn try_push(&mut self, byte: u8) -> postcard::Result<()> {
        self.try_extend(&[byte])
    }

    fn try_extend(&mut self, mut bytes: &[u8]) -> postcard::Result<()> {
        while !bytes.is_empty() {
            let (now, later) = bytes.split_at(bytes.len().min(CHUNK - self.len));
            self.held[self.len..self.len + now.len()].copy_from_slice(now);
            self.len += now.len();
            bytes = later;
            if self.len == CHUNK {
                self.hasher.update(&self.held);
                self.len = 0;
            }
        }
        Ok(())
    }

    fn finalize(self) -> postcard::Result<()> {
        self.hasher.update(&self.held[..self.len]);
        Ok(())
    }
}

/// The serialised file as it would be with no descriptions. `docs` is the
/// last field, and postcard writes a struct's fields in order with nothing
/// after them, so its bytes are the end of the file's: they are cut off and
/// an empty section's written in their place, which saves serialising a
/// copy of the file. Should a field ever follow `docs`, its bytes are not
/// the end and a stripped copy is serialised instead: slower, never a
/// wrong key.
fn without_docs(file: &CompiledFile) -> Result<Vec<u8>, postcard::Error> {
    let mut bytes = postcard::to_allocvec(file)?;
    let docs = postcard::to_allocvec(&file.docs)?;
    match bytes
        .len()
        .checked_sub(docs.len())
        .filter(|_| bytes.ends_with(&docs))
    {
        Some(rest) => {
            bytes.truncate(rest);
            bytes.extend(postcard::to_allocvec(&Docs::default())?);
            Ok(bytes)
        }
        None => {
            let mut stripped = file.clone();
            stripped.strip_docs();
            postcard::to_allocvec(&stripped)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A device's key is the desktop's: fed a chunk at a time, after the
    /// version's few bytes as `content_key` feeds it, the hash is the one
    /// of a single call, across chunk and subtree boundaries.
    #[test]
    fn chunk_by_chunk_hashes_as_one_call() {
        let bytes: Vec<u8> = (0..70_000u32).map(|i| (i % 251) as u8).collect();
        for len in [0, 1, 1020, 1024, 1025, 4096, 14_061, 70_000] {
            let mut whole = blake3::Hasher::new();
            whole.update(&IR_VERSION.to_le_bytes());
            whole.update(&bytes[..len]);
            let mut chunked = blake3::Hasher::new();
            chunked.update(&IR_VERSION.to_le_bytes());
            update_by_chunks(&mut chunked, &bytes[..len]);
            assert_eq!(whole.finalize(), chunked.finalize(), "{len} bytes");
        }
    }

    /// A file is hashed as it serialises, and has the key its bytes in one
    /// piece have: one with descriptions, whose bytes are made first, and
    /// the same file without them.
    #[test]
    fn a_file_hashed_as_it_serialises_has_the_key_of_its_bytes() {
        for sources in [0, 1, 40, 4000] {
            let mut file = CompiledFile {
                version: IR_VERSION,
                file: "A.ljos".into(),
                dialect: crate::Dialect::Ljos,
                source_hash: [7; 32],
                imports: Default::default(),
                pragmas: Default::default(),
                components: Default::default(),
                exprs: Default::default(),
                translations: Default::default(),
                js: Default::default(),
                invocable: Default::default(),
                scripts: Default::default(),
                through: Default::default(),
                stripped: None,
                named: Default::default(),
                docs: Docs::default(),
            };
            file.js.source = "return (a.b);\n".repeat(sources).as_str().into();
            let mut whole = blake3::Hasher::new();
            whole.update(&IR_VERSION.to_le_bytes());
            whole.update(&postcard::to_allocvec(&file).unwrap());
            assert_eq!(content_key(&file), *whole.finalize().as_bytes());
            let bare = content_key(&file);
            file.docs = Docs {
                entries: [crate::docs::Doc {
                    component: None,
                    member: None,
                    text: crate::docs::DocText::parse(&["What the file is."]).0,
                }]
                .into_iter()
                .collect(),
            };
            assert!(!file.docs.is_empty());
            assert_eq!(content_key(&file), bare);
        }
    }
}
