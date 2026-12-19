//! A `.ljsh` file's text: JSON, written and read here field by field.
//!
//! Not serde's derives, for their size in a binary: ljos-web's compiler
//! reads and writes `.ljsh` as wasm within a budget, where the derived
//! code and a pretty printer of serde_json's of its own were about
//! 16 kB gzip (#1500). The writer lays the text out as
//! `serde_json::to_string_pretty` did, so the files `ljos shaders` wrote
//! before are the files it writes now; the reader takes any JSON of that
//! shape, through `serde_json::Value`.

use serde_json::Value;

use crate::{Block, Compiled, FORMAT, Member, Sampler, Stage, Type};

/// What a `.ljsh` file of `stages` holds.
pub(crate) fn write(stages: &[Compiled]) -> String {
    let mut out = Json::default();
    out.open('{');
    out.key("format");
    out.number(FORMAT);
    out.key("stages");
    out.open('[');
    for stage in stages {
        out.item();
        compiled(&mut out, stage);
    }
    out.close(']');
    out.close('}');
    out.text.push('\n');
    out.text
}

fn compiled(out: &mut Json, c: &Compiled) {
    out.open('{');
    out.key("stage");
    out.string(match c.stage {
        Stage::Vertex => "Vertex",
        Stage::Fragment => "Fragment",
    });
    for (key, text) in [
        ("es300", &c.es300),
        ("gl330", &c.gl330),
        ("wgsl", &c.wgsl),
        ("entry", &c.entry),
    ] {
        out.key(key);
        out.string(text);
    }
    out.key("blocks");
    out.open('[');
    for block in &c.blocks {
        out.item();
        out.open('{');
        out.key("gl_name");
        out.string(&block.gl_name);
        for (key, n) in [
            ("group", block.group),
            ("binding", block.binding),
            ("offset", block.offset),
            ("size", block.size),
        ] {
            out.key(key);
            out.number(n);
        }
        out.key("members");
        out.open('[');
        for member in &block.members {
            out.item();
            out.open('{');
            out.key("name");
            out.string(&member.name);
            out.key("offset");
            out.number(member.offset);
            out.key("ty");
            ty(out, member.ty);
            out.close('}');
        }
        out.close(']');
        out.close('}');
    }
    out.close(']');
    out.key("samplers");
    out.open('[');
    for sampler in &c.samplers {
        out.item();
        out.open('{');
        out.key("name");
        out.string(&sampler.name);
        out.key("gl_name");
        out.string(&sampler.gl_name);
        for (key, (group, binding)) in [("texture", sampler.texture), ("sampler", sampler.sampler)]
        {
            out.key(key);
            out.open('[');
            out.item();
            out.number(group);
            out.item();
            out.number(binding);
            out.close(']');
        }
        out.close('}');
    }
    out.close(']');
    out.close('}');
}

/// A type as serde names an enum's variants: a word for one without
/// fields, an object of the one variant otherwise.
fn ty(out: &mut Json, ty: Type) {
    let (name, n) = match ty {
        Type::Float => return out.string("Float"),
        Type::Int => return out.string("Int"),
        Type::Uint => return out.string("Uint"),
        Type::Other => return out.string("Other"),
        Type::Vec(n) => ("Vec", n),
        Type::IVec(n) => ("IVec", n),
        Type::Mat { columns, rows } => {
            out.open('{');
            out.key("Mat");
            out.open('{');
            out.key("columns");
            out.number(u32::from(columns));
            out.key("rows");
            out.number(u32::from(rows));
            out.close('}');
            out.close('}');
            return;
        }
    };
    out.open('{');
    out.key(name);
    out.number(u32::from(n));
    out.close('}');
}

/// JSON laid out as serde_json's pretty printer does: two spaces a level,
/// `"key": value`, and an empty array or object on one line.
#[derive(Default)]
struct Json {
    text: String,
    depth: usize,
    /// Whether what is open has anything in it yet.
    any: bool,
}

impl Json {
    fn open(&mut self, bracket: char) {
        self.text.push(bracket);
        self.depth += 1;
        self.any = false;
    }

    fn close(&mut self, bracket: char) {
        self.depth -= 1;
        if self.any {
            self.line();
        }
        self.text.push(bracket);
        self.any = true;
    }

    /// Before an element of an array.
    fn item(&mut self) {
        if self.any {
            self.text.push(',');
        }
        self.line();
        self.any = true;
    }

    fn key(&mut self, key: &str) {
        self.item();
        self.string(key);
        self.text.push_str(": ");
    }

    fn line(&mut self) {
        self.text.push('\n');
        for _ in 0..self.depth {
            self.text.push_str("  ");
        }
    }

    fn number(&mut self, n: u32) {
        use core::fmt::Write;
        let _ = write!(self.text, "{n}");
    }

    /// Escaped as serde_json escapes: the quote, the backslash, and the
    /// control characters, those with a short form by it.
    fn string(&mut self, s: &str) {
        self.text.push('"');
        for c in s.chars() {
            match c {
                '"' => self.text.push_str("\\\""),
                '\\' => self.text.push_str("\\\\"),
                '\n' => self.text.push_str("\\n"),
                '\r' => self.text.push_str("\\r"),
                '\t' => self.text.push_str("\\t"),
                '\u{8}' => self.text.push_str("\\b"),
                '\u{c}' => self.text.push_str("\\f"),
                c if c < ' ' => {
                    use core::fmt::Write;
                    let _ = write!(self.text, "\\u{:04x}", u32::from(c));
                }
                c => self.text.push(c),
            }
        }
        self.text.push('"');
    }
}

/// Reads a `.ljsh` file's text: its stages.
pub(crate) fn read(text: &str) -> Result<Vec<Compiled>, String> {
    let file: Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
    let format = field(&file, "format")?;
    let format = number(format, "format")?;
    if format != u64::from(FORMAT) {
        return Err(format!(
            "made by another version of Ljós (format {format}, not {FORMAT}); run `ljos shaders` again"
        ));
    }
    // Absent in a file of another format, which is refused by its number.
    let Some(stages) = file.get("stages") else {
        return Ok(Vec::new());
    };
    list(stages, "stages")?.iter().map(read_compiled).collect()
}

fn read_compiled(c: &Value) -> Result<Compiled, String> {
    let stage = match string(field(c, "stage")?, "stage")? {
        "Vertex" => Stage::Vertex,
        "Fragment" => Stage::Fragment,
        other => return Err(format!("unknown stage `{other}`")),
    };
    let text = |key| string(field(c, key)?, key).map(str::to_owned);
    Ok(Compiled {
        stage,
        es300: text("es300")?,
        gl330: text("gl330")?,
        wgsl: text("wgsl")?,
        entry: text("entry")?,
        blocks: list(field(c, "blocks")?, "blocks")?
            .iter()
            .map(read_block)
            .collect::<Result<_, _>>()?,
        samplers: list(field(c, "samplers")?, "samplers")?
            .iter()
            .map(read_sampler)
            .collect::<Result<_, _>>()?,
    })
}

fn read_block(b: &Value) -> Result<Block, String> {
    let n = |key| u32_of(field(b, key)?, key);
    Ok(Block {
        gl_name: string(field(b, "gl_name")?, "gl_name")?.to_owned(),
        group: n("group")?,
        binding: n("binding")?,
        offset: n("offset")?,
        size: n("size")?,
        members: list(field(b, "members")?, "members")?
            .iter()
            .map(|m| {
                Ok(Member {
                    name: string(field(m, "name")?, "name")?.to_owned(),
                    offset: u32_of(field(m, "offset")?, "offset")?,
                    ty: read_type(field(m, "ty")?)?,
                })
            })
            .collect::<Result<_, String>>()?,
    })
}

fn read_type(ty: &Value) -> Result<Type, String> {
    if let Some(name) = ty.as_str() {
        return match name {
            "Float" => Ok(Type::Float),
            "Int" => Ok(Type::Int),
            "Uint" => Ok(Type::Uint),
            "Other" => Ok(Type::Other),
            _ => Err(format!("unknown type `{name}`")),
        };
    }
    let unknown = || format!("unknown type {ty}");
    let (name, of) = ty
        .as_object()
        .filter(|o| o.len() == 1)
        .and_then(|o| o.iter().next())
        .ok_or_else(unknown)?;
    let small = |v: &Value, key| {
        number(v, key).and_then(|n| u8::try_from(n).map_err(|_| format!("`{key}` is {n}")))
    };
    match name.as_str() {
        "Vec" => Ok(Type::Vec(small(of, "Vec")?)),
        "IVec" => Ok(Type::IVec(small(of, "IVec")?)),
        "Mat" => Ok(Type::Mat {
            columns: small(field(of, "columns")?, "columns")?,
            rows: small(field(of, "rows")?, "rows")?,
        }),
        _ => Err(unknown()),
    }
}

fn read_sampler(s: &Value) -> Result<Sampler, String> {
    let pair = |key| -> Result<(u32, u32), String> {
        match list(field(s, key)?, key)? {
            [group, binding] => Ok((u32_of(group, key)?, u32_of(binding, key)?)),
            _ => Err(format!("`{key}` is not a group and a binding")),
        }
    };
    Ok(Sampler {
        name: string(field(s, "name")?, "name")?.to_owned(),
        gl_name: string(field(s, "gl_name")?, "gl_name")?.to_owned(),
        texture: pair("texture")?,
        sampler: pair("sampler")?,
    })
}

fn field<'v>(object: &'v Value, key: &str) -> Result<&'v Value, String> {
    object
        .get(key)
        .ok_or_else(|| format!("missing field `{key}`"))
}

fn string<'v>(v: &'v Value, key: &str) -> Result<&'v str, String> {
    v.as_str().ok_or_else(|| format!("`{key}` is not a string"))
}

fn number(v: &Value, key: &str) -> Result<u64, String> {
    v.as_u64().ok_or_else(|| format!("`{key}` is not a number"))
}

fn u32_of(v: &Value, key: &str) -> Result<u32, String> {
    let n = number(v, key)?;
    u32::try_from(n).map_err(|_| format!("`{key}` is {n}"))
}

fn list<'v>(v: &'v Value, key: &str) -> Result<&'v [Value], String> {
    v.as_array()
        .map(Vec::as_slice)
        .ok_or_else(|| format!("`{key}` is not a list"))
}
