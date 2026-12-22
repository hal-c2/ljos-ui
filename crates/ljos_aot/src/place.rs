//! Compiled files as Rust `static`s, for a device that reads them where
//! its flash has them.
//!
//! A pack is bytes: a program that reads one decodes every file into its
//! heap and keeps it there, since the engine reads a file whenever it makes
//! an object of it. [`place`] writes the same files as constants of the
//! IR's own types instead (`ljos_ir::placed`), so the engine reads them in
//! place and the heap holds none of it.
//!
//! The Rust is written by serialising the file: the IR derives `Serialize`
//! for every type it has, and what the serialiser is told (a struct's name
//! and fields, a variant's) is what Rust writes. A type added to the IR is
//! therefore placed without a word here, with one exception: a `Box`
//! serialises as what is in it, so the fields that are boxed are listed
//! ([`BOXED`]). A field missing there does not compile where the statics
//! are built. The file's content key is computed from the placed file
//! again, so one written wrong runs no compiled code made for it.

use std::collections::HashMap;
use std::fmt::Write as _;

use ljos_ir::CompiledFile;
use serde::ser::{self, Serialize};

/// The fields that hold a [`ljos_ir::One`]: the enum, the variant, the
/// field.
const BOXED: [(&str, &str, &str); 3] = [
    ("Arg", "Context", "fallback"),
    ("Arg", "MadeIn", "fallback"),
    ("Resolved", "ContextProp", "fallback"),
];

/// Why the files could not be written as Rust: the IR has a shape the
/// writer does not know.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("the compiled files cannot be written as Rust: {0}")]
pub struct Unplaced(String);

impl ser::Error for Unplaced {
    fn custom<T: std::fmt::Display>(why: T) -> Self {
        Unplaced(why.to_string())
    }
}

/// The items of a module that has each of `tables` as
/// `pub static NAME: &[(&str, &CompiledFile)]`, a file by its key, as
/// `ljos_engine::MapSource::from_placed` takes it. `rt` is the path the
/// runtime is at in the crate the module is built in
/// (`ljos_engine::aot`), whose engine must have the `in-place` feature.
///
/// Descriptions ([`CompiledFile::docs`]) are left out: they are for tools,
/// and no key has them. Lists that are the same are written once, whichever
/// files have them.
pub fn place(tables: &[(&str, &[(&str, &CompiledFile)])], rt: &str) -> Result<String, Unplaced> {
    let mut statics = Statics::default();
    let mut named = String::new();
    for (name, files) in tables {
        let mut entries = String::new();
        for (key, file) in *files {
            let file = if file.docs.is_empty() {
                file.serialize(Writer::new(&mut statics))?
            } else {
                let mut file = (*file).clone();
                file.strip_docs();
                file.serialize(Writer::new(&mut statics))?
            };
            let at = statics.one(&file)?;
            let _ = write!(entries, "({key:?}, &{at}), ");
        }
        let _ = writeln!(
            named,
            "pub static {name}: &[(&str, &ir::CompiledFile)] = &[{entries}];"
        );
    }
    Ok(format!("use {rt}::ir;\n{}{named}", statics.items))
}

/// A value as Rust writes it, and its type where the value tells it (a
/// `None` or an empty list does not).
#[derive(Debug, Clone)]
struct Made {
    ty: Option<String>,
    code: String,
}

impl Made {
    fn of(ty: impl Into<String>, code: impl Into<String>) -> Self {
        Made {
            ty: Some(ty.into()),
            code: code.into(),
        }
    }

    fn untyped(code: impl Into<String>) -> Self {
        Made {
            ty: None,
            code: code.into(),
        }
    }
}

/// The items written so far, each of another type or value.
#[derive(Debug, Default)]
struct Statics {
    items: String,
    /// By an item's type and value, its name.
    known: HashMap<String, String>,
}

impl Statics {
    fn add(&mut self, item: String) -> String {
        let next = self.known.len();
        self.known
            .entry(item)
            .or_insert_with_key(|item| {
                let name = format!("P{next}");
                let _ = writeln!(self.items, "static {name}: {item};");
                name
            })
            .clone()
    }

    fn one(&mut self, value: &Made) -> Result<String, Unplaced> {
        let ty = known_type(value)?;
        Ok(self.add(format!("{ty} = {}", value.code)))
    }

    fn list(&mut self, items: &[Made]) -> Result<Made, Unplaced> {
        if items.is_empty() {
            return Ok(Made::untyped("ir::List::new()"));
        }
        let ty = items
            .iter()
            .find_map(|m| m.ty.as_deref())
            .ok_or_else(|| Unplaced("a list of values that do not tell their type".into()))?
            .to_owned();
        let mut code = format!("[{ty}; {}] = [", items.len());
        for item in items {
            let _ = write!(code, "{}, ", item.code);
        }
        code.push(']');
        let at = self.add(code);
        Ok(Made::of(
            format!("ir::List<{ty}>"),
            format!("ir::List::Placed(&{at})"),
        ))
    }
}

fn known_type(value: &Made) -> Result<&str, Unplaced> {
    value
        .ty
        .as_deref()
        .ok_or_else(|| Unplaced(format!("`{}` does not tell its type", value.code)))
}

struct Writer<'s> {
    statics: &'s mut Statics,
    /// The value is an `Option` of something boxed ([`BOXED`]).
    boxed: bool,
}

impl<'s> Writer<'s> {
    fn new(statics: &'s mut Statics) -> Self {
        Writer {
            statics,
            boxed: false,
        }
    }

    fn parts(self, what: What) -> Parts<'s> {
        Parts {
            statics: self.statics,
            what,
            parts: Vec::new(),
        }
    }
}

/// What a [`Parts`] is the parts of.
enum What {
    List,
    Tuple,
    /// `ty`, and what stands before the fields: the type itself or one of
    /// its variants, with the enum's and the variant's names.
    Fields {
        ty: &'static str,
        variant: Option<&'static str>,
    },
    /// As `Fields`, the fields without names.
    Values {
        ty: &'static str,
        variant: &'static str,
    },
}

struct Parts<'s> {
    statics: &'s mut Statics,
    what: What,
    parts: Vec<(Option<&'static str>, Made)>,
}

impl Parts<'_> {
    fn add<T: Serialize + ?Sized>(
        &mut self,
        name: Option<&'static str>,
        value: &T,
    ) -> Result<(), Unplaced> {
        let boxed = match (&self.what, name) {
            (
                What::Fields {
                    ty,
                    variant: Some(variant),
                },
                Some(name),
            ) => BOXED.contains(&(*ty, *variant, name)),
            _ => false,
        };
        let made = value.serialize(Writer {
            statics: self.statics,
            boxed,
        })?;
        self.parts.push((name, made));
        Ok(())
    }

    fn made(self) -> Result<Made, Unplaced> {
        let values = |parts: &[(Option<&'static str>, Made)]| {
            parts.iter().fold(String::new(), |mut out, (name, made)| {
                if let Some(name) = name {
                    let _ = write!(out, "{name}: ");
                }
                let _ = write!(out, "{}, ", made.code);
                out
            })
        };
        Ok(match self.what {
            What::List => {
                let items: Vec<Made> = self.parts.into_iter().map(|(_, made)| made).collect();
                self.statics.list(&items)?
            }
            // serde writes an array as a tuple of its items. The IR's
            // arrays are digests; no tuple of it is as long.
            What::Tuple if self.parts.len() > 2 => {
                let ty = known_type(&self.parts[0].1)?.to_owned();
                if self.parts.iter().any(|(_, m)| m.ty.as_ref() != Some(&ty)) {
                    return Err(Unplaced(
                        "a tuple of more than two values that is no array".into(),
                    ));
                }
                Made::of(
                    format!("[{ty}; {}]", self.parts.len()),
                    format!("[{}]", values(&self.parts)),
                )
            }
            What::Tuple => {
                let types: Option<Vec<String>> =
                    self.parts.iter().map(|(_, m)| m.ty.clone()).collect();
                Made {
                    ty: types.map(|t| format!("({},)", t.join(", "))),
                    code: format!("({})", values(&self.parts)),
                }
            }
            What::Fields { ty, variant } => {
                let path = variant.map_or_else(String::new, |v| format!("::{v}"));
                Made::of(
                    format!("ir::{ty}"),
                    format!("ir::{ty}{path} {{ {}}}", values(&self.parts)),
                )
            }
            What::Values { ty, variant } => Made::of(
                format!("ir::{ty}"),
                format!("ir::{ty}::{variant}({})", values(&self.parts)),
            ),
        })
    }
}

impl ser::SerializeSeq for Parts<'_> {
    type Ok = Made;
    type Error = Unplaced;

    fn serialize_element<T: Serialize + ?Sized>(&mut self, value: &T) -> Result<(), Unplaced> {
        self.add(None, value)
    }

    fn end(self) -> Result<Made, Unplaced> {
        self.made()
    }
}

impl ser::SerializeTuple for Parts<'_> {
    type Ok = Made;
    type Error = Unplaced;

    fn serialize_element<T: Serialize + ?Sized>(&mut self, value: &T) -> Result<(), Unplaced> {
        self.add(None, value)
    }

    fn end(self) -> Result<Made, Unplaced> {
        self.made()
    }
}

impl ser::SerializeTupleVariant for Parts<'_> {
    type Ok = Made;
    type Error = Unplaced;

    fn serialize_field<T: Serialize + ?Sized>(&mut self, value: &T) -> Result<(), Unplaced> {
        self.add(None, value)
    }

    fn end(self) -> Result<Made, Unplaced> {
        self.made()
    }
}

impl ser::SerializeStruct for Parts<'_> {
    type Ok = Made;
    type Error = Unplaced;

    fn serialize_field<T: Serialize + ?Sized>(
        &mut self,
        name: &'static str,
        value: &T,
    ) -> Result<(), Unplaced> {
        self.add(Some(name), value)
    }

    fn end(self) -> Result<Made, Unplaced> {
        self.made()
    }
}

impl ser::SerializeStructVariant for Parts<'_> {
    type Ok = Made;
    type Error = Unplaced;

    fn serialize_field<T: Serialize + ?Sized>(
        &mut self,
        name: &'static str,
        value: &T,
    ) -> Result<(), Unplaced> {
        self.add(Some(name), value)
    }

    fn end(self) -> Result<Made, Unplaced> {
        self.made()
    }
}

macro_rules! numbers {
    ($($method:ident $ty:ident),* $(,)?) => {
        $(fn $method(self, value: $ty) -> Result<Made, Unplaced> {
            Ok(Made::of(stringify!($ty), value.to_string()))
        })*
    };
}

impl<'s> ser::Serializer for Writer<'s> {
    type Ok = Made;
    type Error = Unplaced;
    type SerializeSeq = Parts<'s>;
    type SerializeTuple = Parts<'s>;
    type SerializeTupleStruct = ser::Impossible<Made, Unplaced>;
    type SerializeTupleVariant = Parts<'s>;
    type SerializeMap = ser::Impossible<Made, Unplaced>;
    type SerializeStruct = Parts<'s>;
    type SerializeStructVariant = Parts<'s>;

    numbers!(
        serialize_bool bool,
        serialize_i8 i8,
        serialize_i16 i16,
        serialize_i32 i32,
        serialize_i64 i64,
        serialize_u8 u8,
        serialize_u16 u16,
        serialize_u32 u32,
        serialize_u64 u64,
    );

    /// By its bits: the text of a number would lose a NaN or an infinity.
    fn serialize_f32(self, value: f32) -> Result<Made, Unplaced> {
        Ok(Made::of(
            "f32",
            format!("f32::from_bits({:#x})", value.to_bits()),
        ))
    }

    fn serialize_f64(self, value: f64) -> Result<Made, Unplaced> {
        Ok(Made::of(
            "f64",
            format!("f64::from_bits({:#x})", value.to_bits()),
        ))
    }

    fn serialize_char(self, value: char) -> Result<Made, Unplaced> {
        Ok(Made::of("char", format!("{value:?}")))
    }

    fn serialize_str(self, value: &str) -> Result<Made, Unplaced> {
        Ok(Made::of("ir::Text", format!("ir::Text::Placed({value:?})")))
    }

    fn serialize_bytes(self, _: &[u8]) -> Result<Made, Unplaced> {
        Err(Unplaced("a value of bytes".into()))
    }

    fn serialize_none(self) -> Result<Made, Unplaced> {
        Ok(Made::untyped("None"))
    }

    fn serialize_some<T: Serialize + ?Sized>(self, value: &T) -> Result<Made, Unplaced> {
        let made = value.serialize(Writer::new(self.statics))?;
        if self.boxed {
            let ty = known_type(&made)?.to_owned();
            let at = self.statics.one(&made)?;
            return Ok(Made::of(
                format!("Option<ir::One<{ty}>>"),
                format!("Some(ir::One::Placed(&{at}))"),
            ));
        }
        Ok(Made {
            ty: made.ty.map(|ty| format!("Option<{ty}>")),
            code: format!("Some({})", made.code),
        })
    }

    fn serialize_unit(self) -> Result<Made, Unplaced> {
        Ok(Made::of("()", "()"))
    }

    fn serialize_unit_struct(self, name: &'static str) -> Result<Made, Unplaced> {
        Ok(Made::of(format!("ir::{name}"), format!("ir::{name}")))
    }

    fn serialize_unit_variant(
        self,
        name: &'static str,
        _: u32,
        variant: &'static str,
    ) -> Result<Made, Unplaced> {
        Ok(Made::of(
            format!("ir::{name}"),
            format!("ir::{name}::{variant}"),
        ))
    }

    fn serialize_newtype_struct<T: Serialize + ?Sized>(
        self,
        name: &'static str,
        value: &T,
    ) -> Result<Made, Unplaced> {
        let made = value.serialize(self)?;
        let ty = format!("ir::{name}");
        // Its field is its own, so a value is made by the function it has.
        let code = if name == "ObjectFlags" {
            format!("{ty}::from_bits({})", made.code)
        } else {
            format!("{ty}({})", made.code)
        };
        Ok(Made::of(ty, code))
    }

    fn serialize_newtype_variant<T: Serialize + ?Sized>(
        self,
        name: &'static str,
        _: u32,
        variant: &'static str,
        value: &T,
    ) -> Result<Made, Unplaced> {
        let made = value.serialize(self)?;
        Ok(Made::of(
            format!("ir::{name}"),
            format!("ir::{name}::{variant}({})", made.code),
        ))
    }

    fn serialize_seq(self, _: Option<usize>) -> Result<Parts<'s>, Unplaced> {
        Ok(self.parts(What::List))
    }

    fn serialize_tuple(self, _: usize) -> Result<Parts<'s>, Unplaced> {
        Ok(self.parts(What::Tuple))
    }

    fn serialize_tuple_struct(
        self,
        name: &'static str,
        _: usize,
    ) -> Result<Self::SerializeTupleStruct, Unplaced> {
        Err(Unplaced(format!("`{name}`, a struct without field names")))
    }

    fn serialize_tuple_variant(
        self,
        ty: &'static str,
        _: u32,
        variant: &'static str,
        _: usize,
    ) -> Result<Parts<'s>, Unplaced> {
        Ok(self.parts(What::Values { ty, variant }))
    }

    fn serialize_map(self, _: Option<usize>) -> Result<Self::SerializeMap, Unplaced> {
        Err(Unplaced("a map".into()))
    }

    fn serialize_struct(self, ty: &'static str, _: usize) -> Result<Parts<'s>, Unplaced> {
        Ok(self.parts(What::Fields { ty, variant: None }))
    }

    fn serialize_struct_variant(
        self,
        ty: &'static str,
        _: u32,
        variant: &'static str,
        _: usize,
    ) -> Result<Parts<'s>, Unplaced> {
        Ok(self.parts(What::Fields {
            ty,
            variant: Some(variant),
        }))
    }
}

#[cfg(test)]
mod tests {
    use ljos_ir::{Arg, CompIdx, Literal, ObjRef, ObjectFlags, Resolved};

    use super::*;

    fn written(value: &impl Serialize) -> (String, String) {
        let mut statics = Statics::default();
        let made = value.serialize(Writer::new(&mut statics)).unwrap();
        (statics.items, made.code)
    }

    /// What is boxed serialises as what is in it: told by the field, and
    /// `Holder`'s field of the same name is not boxed.
    #[test]
    fn a_boxed_fallback_lies_beside_and_a_plain_one_inside() {
        let object = ObjRef {
            component: ljos_ir::CompIdx(1),
            object: ljos_ir::ObjIdx(2),
        };
        let boxed = Arg::Context {
            component: None::<CompIdx>,
            name: "index".into(),
            fallback: Some(Box::new(Arg::Object(object))),
        };
        let (items, code) = written(&boxed);
        assert_eq!(
            items,
            "static P0: ir::Arg = ir::Arg::Object(ir::ObjRef { component: ir::CompIdx(1), \
             object: ir::ObjIdx(2), });\n"
        );
        assert_eq!(
            code,
            "ir::Arg::Context { component: None, name: ir::Text::Placed(\"index\"), \
             fallback: Some(ir::One::Placed(&P0)), }"
        );

        let plain = Arg::Holder {
            component: None,
            name: "n".into(),
            fallback: Some(object),
            core: false,
        };
        let (items, code) = written(&plain);
        assert!(items.is_empty(), "{items}");
        assert!(code.contains("fallback: Some(ir::ObjRef {"), "{code}");

        let (_, code) = written(&Resolved::ContextProp {
            component: None,
            fallback: Some(Box::new(Resolved::Local)),
        });
        assert!(code.contains("Some(ir::One::Placed(&P0))"), "{code}");
    }

    /// Two files of a program have many equal lists (a binding on `width`
    /// refers to the same names everywhere): the flash holds one.
    #[test]
    fn equal_lists_are_written_once() {
        let two = vec![
            Literal::List(vec![Literal::Number(0.5), Literal::Number(f64::NAN)]),
            Literal::List(vec![Literal::Number(0.5), Literal::Number(f64::NAN)]),
            Literal::List(Vec::new()),
        ];
        let (items, code) = written(&two);
        assert_eq!(items.lines().count(), 2, "{items}");
        assert!(
            items.contains("ir::Literal::Number(f64::from_bits(0x3fe0000000000000))"),
            "{items}"
        );
        assert!(
            items.contains("ir::Literal::List(ir::List::new())"),
            "{items}"
        );
        assert_eq!(code, "ir::List::Placed(&P1)");
    }

    #[test]
    fn digests_tuples_flags_and_text_are_written_as_rust_reads_them() {
        assert_eq!(written(&[7u8; 32]).1, format!("[{}]", "7, ".repeat(32)));
        let (items, _) = written(&vec![("a\"\n".to_owned(), -3i64)]);
        assert_eq!(
            items,
            "static P0: [(ir::Text, i64,); 1] = [(ir::Text::Placed(\"a\\\"\\n\"), -3, ), ];\n"
        );
        let flags = written(&ObjectFlags::default()).1;
        assert_eq!(flags, "ir::ObjectFlags::from_bits(0)");
    }
}
