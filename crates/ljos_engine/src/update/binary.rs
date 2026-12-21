//! The binary form a program carries its kept set in, and an update what
//! it reaches (docs/research/14-tree-shaking.md §7, S9). Read as the pack
//! is read, so a program that checks an update links no reader of a text
//! format for it: the JSON reader cost a shaken program 34 KB (#1250).
//!
//! A form is a mark of eight bytes (`LJOS` and its kind, `KEPT` or
//! `WANT`), the version of its layout ([`KEPT_LAYOUT`], [`WANT_LAYOUT`])
//! and the length of what
//! follows, each a little-endian `u32`. Then a table of the names it
//! holds (modules, types, files, patterns), sorted and each written once,
//! as a count and then each name's length and bytes; then its fields in
//! the order of the struct's, each name an index into the table. Every
//! count, length and index is a little-endian `u32`, as in the pack; a
//! flag is a byte, 0 or 1; a field that may be absent is a flag and then,
//! when it is 1, the field.

use crate::collections::{BTreeMap, BTreeSet};
use alloc::borrow::ToOwned;
use alloc::string::String;
use alloc::vec::Vec;

use super::{Installed, ReadError, Wants};

/// The version of a kept set's layout, after its mark. Bump it with any
/// change to the layout: a form of a newer one is refused with both
/// numbers rather than misread. Layout 2 added the key updates are signed
/// with ([`Installed::update_key`]) after `needs`; a form of layout 1 is
/// still read, as a program that takes any update.
pub(super) const KEPT_LAYOUT: u32 = 2;

/// The layouts of a kept set this version reads.
const KEPT_READS: &[u32] = &[1, 2];

/// The version of an update's record's layout. It is the one an update is
/// read by in programs built before, so it moves only when the record
/// itself does, never with the kept set's.
pub(super) const WANT_LAYOUT: u32 = 1;

/// The layouts of an update's record this version reads.
const WANT_READS: &[u32] = &[1];

/// The length of a public key's hex, which is all [`Installed::update_key`]
/// may be.
const KEY_HEX: usize = 64;

/// How many times its own length the names a form's fields spell out may
/// come to. Each field names an entry of the table by index, so a few
/// bytes can stand for a long name, and a record read from an update's
/// pack is not the program's own: a name of a mebibyte named four
/// thousand times would spell out four gibibytes. A form Ljós writes
/// names each module, type and file once or twice, and its fields come
/// to well under its length; this leaves room for that and refuses the
/// rest before it is allocated.
const SPELLED_PER_BYTE: usize = 16;

/// The kind of a program's kept set, after `LJOS` in its mark.
const KEPT: &[u8; 4] = b"KEPT";

/// The kind of an update's record of what it reaches.
const WANT: &[u8; 4] = b"WANT";

/// What a refusal calls a kept set.
const KEPT_SET: &str = "the kept set";

/// What a refusal calls an update's record of what it reaches.
const WANTS_RECORD: &str = "the update's record of what it reaches";

/// The mark a form of `kind` begins with. Made at run time, so that a
/// program that links the reader does not carry the whole mark among its
/// constants, where [`Installed::find`] would come upon it before the kept
/// set itself.
fn mark(kind: &[u8; 4]) -> Vec<u8> {
    [b"LJOS".as_slice(), kind].concat()
}

impl Installed {
    /// The binary form a program carries (`modules.rs`'s `KEPT`), which
    /// [`from_binary`](Self::from_binary) reads and [`find`](Self::find)
    /// finds in a program's bytes.
    pub fn to_binary(&self) -> Vec<u8> {
        let mut names: BTreeSet<&str> =
            BTreeSet::from([self.ljos.as_str(), self.shake.as_str(), self.root.as_str()]);
        names.extend(self.keep.iter().map(String::as_str));
        names.extend(self.keep_styles.iter().map(String::as_str));
        names.extend(self.locales.iter().flatten().map(String::as_str));
        names.extend(self.subset_fonts.iter().map(String::as_str));
        names.extend(self.files.iter().flatten().map(String::as_str));
        names.extend(self.modules.iter().map(String::as_str));
        for (module, types) in &self.left_out {
            names.insert(module);
            names.extend(types.iter().map(String::as_str));
        }
        names.extend(self.style_files.iter().flatten().map(String::as_str));
        names.extend(self.needs.iter().flatten().map(String::as_str));
        names.extend(self.update_key.as_deref());
        let mut form = Writer::new(names);
        form.u32(self.format);
        form.u32(self.ir);
        form.u32(self.pack);
        form.name(&self.ljos);
        form.name(&self.shake);
        form.flag(self.sources);
        form.name(&self.root);
        form.names(&self.keep);
        form.names(&self.keep_styles);
        form.maybe(self.locales.as_ref(), |form, locales| form.names(locales));
        form.names(&self.subset_fonts);
        form.maybe(self.files.as_ref(), |form, files| form.names(files));
        form.maybe(self.strip_docs, Writer::flag);
        form.names(&self.modules);
        form.len(self.left_out.len());
        for (module, types) in &self.left_out {
            form.name(module);
            form.names(types);
        }
        form.maybe(self.style_files.as_ref(), |form, files| form.names(files));
        form.maybe(self.needs.as_ref(), |form, needs| form.names(needs));
        form.maybe(self.update_key.as_deref(), Writer::name);
        form.finish(KEPT, KEPT_LAYOUT)
    }

    /// The kept set of [`to_binary`](Self::to_binary)'s form: what a
    /// program checks an update against (`ljos::App::update` takes its
    /// `KEPT`). Bytes of another form, of another layout, cut short or
    /// with more after it are refused, saying which.
    pub fn from_binary(bytes: &[u8]) -> Result<Self, ReadError> {
        let (installed, after) = Self::read_binary(bytes)?;
        if after.is_empty() {
            Ok(installed)
        } else {
            Err(ReadError::Damaged {
                what: KEPT_SET,
                why: "bytes follow its end",
            })
        }
    }

    /// The kept set at the start of `bytes`, and the bytes after it.
    fn read_binary(bytes: &[u8]) -> Result<(Self, &[u8]), ReadError> {
        let (mut form, layout, after) = Reader::open(bytes, KEPT, KEPT_READS, KEPT_SET)?;
        // A struct's fields are read in the order they are written here,
        // which is the order `to_binary` writes them.
        let installed = Self {
            format: form.u32()?,
            ir: form.u32()?,
            pack: form.u32()?,
            ljos: form.name()?,
            shake: form.name()?,
            sources: form.flag()?,
            root: form.name()?,
            keep: form.names()?,
            keep_styles: form.names()?,
            locales: form.maybe(|form| form.names())?,
            subset_fonts: form.names()?,
            files: form.maybe(|form| form.names())?,
            strip_docs: form.maybe(Reader::flag)?,
            modules: form.names()?,
            left_out: {
                let mut left_out = BTreeMap::new();
                for _ in 0..form.len()? {
                    let module = form.name()?;
                    left_out.insert(module, form.names()?);
                }
                left_out
            },
            style_files: form.maybe(|form| form.names())?,
            needs: form.maybe(|form| form.names())?,
            update_key: if layout >= 2 {
                form.maybe(Reader::name)?
            } else {
                None
            },
        };
        if let Some(key) = &installed.update_key
            && !(key.len() == KEY_HEX
                && key.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')))
        {
            return Err(form.damaged("its update key is not 64 lower-case hex digits"));
        }
        form.close()?;
        Ok((installed.of_its_format(), after))
    }

    /// The kept set a program's bytes (or a file holding its
    /// [`to_binary`](Self::to_binary) form) carry, or none when they
    /// carry none. Each place the mark is found is read until one is a
    /// kept set: the first that is not one is the error, when none is.
    pub fn find(bytes: &[u8]) -> Option<Result<Self, ReadError>> {
        let mark = mark(KEPT);
        let mut first_error = None;
        let mut at = 0;
        while let Some(found) = find_bytes(&bytes[at..], &mark) {
            let start = at + found;
            at = start + mark.len();
            match Self::read_binary(&bytes[start..]) {
                Ok((installed, _)) => return Some(Ok(installed)),
                Err(e) => {
                    first_error.get_or_insert(e);
                }
            }
        }
        first_error.map(Err)
    }
}

impl Wants {
    /// The binary form an update's pack carries at
    /// [`WANTS`](super::WANTS), which [`from_binary`](Self::from_binary)
    /// reads.
    pub fn to_binary(&self) -> Vec<u8> {
        let mut names: BTreeSet<&str> = BTreeSet::from([self.ljos.as_str()]);
        for (module, types) in &self.types {
            names.insert(module);
            names.extend(types.iter().map(String::as_str));
        }
        names.extend(self.style_files.iter().map(String::as_str));
        names.extend(self.needs.iter().map(String::as_str));
        let mut form = Writer::new(names);
        form.u32(self.format);
        form.u32(self.ir);
        form.u32(self.pack);
        form.name(&self.ljos);
        form.flag(self.sources);
        form.len(self.types.len());
        for (module, types) in &self.types {
            form.name(module);
            form.names(types);
        }
        form.names(&self.style_files);
        form.names(&self.needs);
        form.finish(WANT, WANT_LAYOUT)
    }

    /// What an update reaches, from [`to_binary`](Self::to_binary)'s
    /// form. Bytes of another form, of another layout, cut short or with
    /// more after it are refused, saying which.
    pub fn from_binary(bytes: &[u8]) -> Result<Self, ReadError> {
        let (mut form, _, after) = Reader::open(bytes, WANT, WANT_READS, WANTS_RECORD)?;
        let wants = Self {
            format: form.u32()?,
            ir: form.u32()?,
            pack: form.u32()?,
            ljos: form.name()?,
            sources: form.flag()?,
            types: {
                let mut types = BTreeMap::new();
                for _ in 0..form.len()? {
                    let module = form.name()?;
                    types.insert(module, form.names()?);
                }
                types
            },
            style_files: form.names()?,
            needs: form.names()?,
            // The tool's, never in the form: the program names no place.
            js_places: Vec::new(),
        };
        form.close()?;
        if after.is_empty() {
            Ok(wants)
        } else {
            Err(ReadError::Damaged {
                what: WANTS_RECORD,
                why: "bytes follow its end",
            })
        }
    }
}

/// A form being written: its table of names, and its fields after it.
struct Writer<'a> {
    names: Vec<&'a str>,
    out: Vec<u8>,
}

impl<'a> Writer<'a> {
    /// A form whose fields name only `names`, each written once in its
    /// table.
    fn new(names: BTreeSet<&'a str>) -> Self {
        let mut form = Self {
            names: names.into_iter().collect(),
            out: Vec::new(),
        };
        form.len(form.names.len());
        for at in 0..form.names.len() {
            let name = form.names[at];
            form.len(name.len());
            form.out.extend_from_slice(name.as_bytes());
        }
        form
    }

    fn u32(&mut self, n: u32) {
        self.out.extend_from_slice(&n.to_le_bytes());
    }

    fn len(&mut self, n: usize) {
        // A kept set names the toolkit's modules, types and files, and an
        // update what its QML names of them: never near 4 GiB.
        self.u32(u32::try_from(n).expect("a kept set under 4 GiB"));
    }

    fn flag(&mut self, flag: bool) {
        self.out.push(u8::from(flag));
    }

    fn name(&mut self, name: &str) {
        let at = self
            .names
            .binary_search_by(|probe| (*probe).cmp(name))
            .expect("every name a form writes is in its table");
        self.len(at);
    }

    fn names<'n>(&mut self, names: impl IntoIterator<Item = &'n String>) {
        let names: Vec<&String> = names.into_iter().collect();
        self.len(names.len());
        for name in names {
            self.name(name);
        }
    }

    fn maybe<T>(&mut self, value: Option<T>, write: impl FnOnce(&mut Self, T)) {
        self.flag(value.is_some());
        if let Some(value) = value {
            write(self, value);
        }
    }

    /// The form: its mark, layout and length, then what was written.
    fn finish(self, kind: &[u8; 4], layout: u32) -> Vec<u8> {
        let mut form = mark(kind);
        form.extend_from_slice(&layout.to_le_bytes());
        let len = u32::try_from(self.out.len()).expect("a kept set under 4 GiB");
        form.extend_from_slice(&len.to_le_bytes());
        form.extend_from_slice(&self.out);
        form
    }
}

/// A form being read: what is left of its fields, and its table of names.
struct Reader<'a> {
    rest: &'a [u8],
    names: Vec<&'a str>,
    what: &'static str,
    /// How many more bytes of names the fields may spell out
    /// ([`SPELLED_PER_BYTE`]).
    spell: usize,
}

impl<'a> Reader<'a> {
    /// The form of `kind` that `bytes` begin with, opened at its first
    /// field, its layout, one of `reads`, and the bytes after it. `what`
    /// is what a refusal calls it.
    fn open(
        bytes: &'a [u8],
        kind: &[u8; 4],
        reads: &[u32],
        what: &'static str,
    ) -> Result<(Self, u32, &'a [u8]), ReadError> {
        let mark = mark(kind);
        let Some(rest) = bytes.strip_prefix(mark.as_slice()) else {
            return Err(ReadError::Foreign {
                what,
                mark: String::from_utf8_lossy(&mark).into_owned(),
            });
        };
        let mut head = Self {
            rest,
            names: Vec::new(),
            what,
            spell: 0,
        };
        let layout = head.u32()?;
        if !reads.contains(&layout) {
            return Err(ReadError::Layout {
                what,
                found: layout,
                reads: reads.iter().copied().max().unwrap_or_default(),
            });
        }
        let len = head.len()?;
        let body = head.take(len)?;
        let mut form = Self {
            rest: body,
            names: Vec::new(),
            what,
            spell: body.len().saturating_mul(SPELLED_PER_BYTE),
        };
        for _ in 0..form.len()? {
            let len = form.len()?;
            let name = core::str::from_utf8(form.take(len)?)
                .map_err(|_| form.damaged("a name is not UTF-8"))?;
            form.names.push(name);
        }
        Ok((form, layout, head.rest))
    }

    fn take(&mut self, n: usize) -> Result<&'a [u8], ReadError> {
        if self.rest.len() < n {
            return Err(ReadError::Cut { what: self.what });
        }
        let (head, tail) = self.rest.split_at(n);
        self.rest = tail;
        Ok(head)
    }

    fn u32(&mut self) -> Result<u32, ReadError> {
        let b = self.take(4)?;
        Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }

    fn len(&mut self) -> Result<usize, ReadError> {
        Ok(self.u32()? as usize)
    }

    fn flag(&mut self) -> Result<bool, ReadError> {
        match self.take(1)?[0] {
            0 => Ok(false),
            1 => Ok(true),
            _ => Err(self.damaged("a flag is neither 0 nor 1")),
        }
    }

    fn name(&mut self) -> Result<String, ReadError> {
        let at = self.len()?;
        let Some(name) = self.names.get(at).copied() else {
            return Err(self.damaged("a name's index is past its table"));
        };
        // Counted before the copy is made, so a record that would spell
        // out more than its bound allocates none of the excess.
        match self.spell.checked_sub(name.len()) {
            Some(left) => self.spell = left,
            None => {
                return Err(
                    self.damaged("its fields spell out names far longer than the record itself")
                );
            }
        }
        Ok(name.to_owned())
    }

    fn names<C: FromIterator<String>>(&mut self) -> Result<C, ReadError> {
        let count = self.len()?;
        (0..count).map(|_| self.name()).collect()
    }

    fn maybe<T>(
        &mut self,
        read: impl FnOnce(&mut Self) -> Result<T, ReadError>,
    ) -> Result<Option<T>, ReadError> {
        if self.flag()? {
            read(self).map(Some)
        } else {
            Ok(None)
        }
    }

    fn damaged(&self, why: &'static str) -> ReadError {
        ReadError::Damaged {
            what: self.what,
            why,
        }
    }

    /// Every field read: what its length says is left is an error.
    fn close(self) -> Result<(), ReadError> {
        if self.rest.is_empty() {
            Ok(())
        } else {
            Err(self.damaged("its length is past its fields"))
        }
    }
}

fn find_bytes(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() || haystack.len() < needle.len() {
        return None;
    }
    haystack
        .windows(needle.len())
        .position(|window| window == needle)
}
