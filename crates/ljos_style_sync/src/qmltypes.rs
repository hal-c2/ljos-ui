//! `--qmltypes <dir>`: the manifests against a local Qt's `.qmltypes`.
//!
//! Only `.qmltypes` files are read (CLEAN_ROOM.md allows them; never a
//! style's `.qml`, images or C++), and only to print where the docs and the
//! type description disagree. Nothing read here is written anywhere
//! (ARCHITECTURE.md D1): a difference is for a person to look into, and
//! the manifest still says what the docs say.

use std::{
    fs,
    path::{Path, PathBuf},
};

use ljos_style_manifest::Manifest;

/// One `Component { … }` of a `.qmltypes` file: what the cross-check reads.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Component {
    pub exports: Vec<String>,
    pub properties: Vec<String>,
    pub methods: Vec<String>,
    pub enums: Vec<(String, Vec<String>)>,
}

/// The differences between a style's manifest and the `.qmltypes` under
/// `<qml>/QtQuick/Controls/<Style>/`, one line each.
pub fn cross_check(manifest: &Manifest, qml: &Path) -> Vec<String> {
    let dir = qml.join("QtQuick/Controls").join(&manifest.style);
    let mut components = Vec::new();
    for file in files(&dir) {
        match fs::read_to_string(&file).map(|text| read(&text)) {
            Ok(Ok(mut found)) => components.append(&mut found),
            Ok(Err(e)) => return vec![format!("{}: cannot read: {e}", file.display())],
            Err(e) => return vec![format!("{}: {e}", file.display())],
        }
    }
    if components.is_empty() {
        return vec![format!("no .qmltypes under {}", dir.display())];
    }

    let mut out = Vec::new();
    for a in &manifest.attached {
        // The attached type is exported under the style's module by the
        // attached type's name (`QtQuick.Controls.Material/Material 2.0`).
        let export = format!("{}/{} ", manifest.module, a.name);
        let Some(c) = components
            .iter()
            .find(|c| c.exports.iter().any(|e| e.starts_with(&export)))
        else {
            out.push(format!(
                "{}: no type exported as {}",
                manifest.style,
                export.trim()
            ));
            continue;
        };
        for p in &c.properties {
            if !a.properties.iter().any(|m| &m.name == p) {
                out.push(format!("{}.{p}: in .qmltypes, not in the docs", a.name));
            }
        }
        for p in &a.properties {
            if !c.properties.contains(&p.name) {
                out.push(format!(
                    "{}.{}: in the docs, not in .qmltypes",
                    a.name, p.name
                ));
            }
        }
        for m in &a.methods {
            if !c.methods.contains(&m.name) {
                out.push(format!(
                    "{}.{}(): in the docs, not in .qmltypes",
                    a.name, m.name
                ));
            }
        }
        for (name, values) in &c.enums {
            match manifest.enumeration(&a.name, name) {
                None => out.push(format!(
                    "enum {}.{name}: in .qmltypes, not in the docs",
                    a.name
                )),
                Some(e) => {
                    for v in values.iter().filter(|v| !e.values.contains(v)) {
                        out.push(format!(
                            "enum {}.{name}.{v}: in .qmltypes, not in the docs",
                            a.name
                        ));
                    }
                }
            }
        }
    }
    out
}

fn files(dir: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let Ok(entries) = fs::read_dir(dir) else {
        return found;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            found.extend(files(&path));
        } else if path.extension().is_some_and(|e| e == "qmltypes") {
            found.push(path);
        }
    }
    found.sort();
    found
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Token {
    Ident(String),
    Str(String),
    Punct(char),
    Other(String),
}

fn tokens(text: &str) -> Vec<Token> {
    let mut out = Vec::new();
    let mut chars = text.chars().peekable();
    while let Some(&c) = chars.peek() {
        if c.is_whitespace() {
            chars.next();
        } else if c == '/' {
            chars.next();
            match chars.peek() {
                Some('/') => {
                    for c in chars.by_ref() {
                        if c == '\n' {
                            break;
                        }
                    }
                }
                Some('*') => {
                    chars.next();
                    let mut last = ' ';
                    for c in chars.by_ref() {
                        if last == '*' && c == '/' {
                            break;
                        }
                        last = c;
                    }
                }
                _ => out.push(Token::Punct('/')),
            }
        } else if c == '"' {
            chars.next();
            let mut s = String::new();
            while let Some(c) = chars.next() {
                match c {
                    '"' => break,
                    '\\' => {
                        if let Some(n) = chars.next() {
                            s.push(n);
                        }
                    }
                    c => s.push(c),
                }
            }
            out.push(Token::Str(s));
        } else if "{}[]:;,".contains(c) {
            chars.next();
            out.push(Token::Punct(c));
        } else if c.is_alphanumeric() || c == '_' || c == '.' || c == '-' {
            let mut s = String::new();
            while let Some(&c) = chars.peek() {
                if c.is_alphanumeric() || c == '_' || c == '.' || c == '-' {
                    s.push(c);
                    chars.next();
                } else {
                    break;
                }
            }
            if s.starts_with(|c: char| c.is_alphabetic() || c == '_') {
                out.push(Token::Ident(s));
            } else {
                out.push(Token::Other(s));
            }
        } else {
            chars.next();
            out.push(Token::Other(c.to_string()));
        }
    }
    out
}

/// An object of the file: its type, its `name: value` pairs, its children.
#[derive(Debug, Default)]
struct Object {
    kind: String,
    values: Vec<(String, Vec<String>)>,
    children: Vec<Object>,
}

impl Object {
    fn value(&self, key: &str) -> Option<&Vec<String>> {
        self.values.iter().find(|(k, _)| k == key).map(|(_, v)| v)
    }

    fn first(&self, key: &str) -> String {
        self.value(key)
            .and_then(|v| v.first())
            .cloned()
            .unwrap_or_default()
    }
}

/// The components of a `.qmltypes` file. Tolerant: what it does not know it
/// skips, and only unbalanced braces are an error.
pub fn read(text: &str) -> Result<Vec<Component>, String> {
    let toks = tokens(text);
    let mut at = 0;
    let mut roots = Vec::new();
    while at < toks.len() {
        match (&toks[at], toks.get(at + 1)) {
            (Token::Ident(kind), Some(Token::Punct('{'))) => {
                let (obj, next) = object(&toks, at + 2, kind.clone())?;
                roots.push(obj);
                at = next;
            }
            _ => at += 1,
        }
    }
    let mut out = Vec::new();
    collect(&roots, &mut out);
    Ok(out)
}

fn collect(objects: &[Object], out: &mut Vec<Component>) {
    for o in objects {
        if o.kind == "Component" {
            out.push(Component {
                exports: o.value("exports").cloned().unwrap_or_default(),
                properties: names(o, "Property"),
                methods: names(o, "Method"),
                enums: o
                    .children
                    .iter()
                    .filter(|c| c.kind == "Enum")
                    .map(|c| {
                        (
                            c.first("name"),
                            c.value("values").cloned().unwrap_or_default(),
                        )
                    })
                    .collect(),
            });
        }
        collect(&o.children, out);
    }
}

fn names(o: &Object, kind: &str) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    for c in o.children.iter().filter(|c| c.kind == kind) {
        let n = c.first("name");
        if !names.contains(&n) {
            names.push(n);
        }
    }
    names
}

fn object(toks: &[Token], mut at: usize, kind: String) -> Result<(Object, usize), String> {
    let mut obj = Object {
        kind,
        ..Object::default()
    };
    while at < toks.len() {
        match (&toks[at], toks.get(at + 1)) {
            (Token::Punct('}'), _) => return Ok((obj, at + 1)),
            (Token::Ident(kind), Some(Token::Punct('{'))) => {
                let (child, next) = object(toks, at + 2, kind.clone())?;
                obj.children.push(child);
                at = next;
            }
            (Token::Ident(key), Some(Token::Punct(':'))) => {
                let (value, next) = value(toks, at + 2);
                obj.values.push((key.clone(), value));
                at = next;
            }
            _ => at += 1,
        }
    }
    Err(format!("`{} {{` is never closed", obj.kind))
}

/// A value: a string, a word, or a list of them, up to `;` or the end of
/// the line's object.
fn value(toks: &[Token], mut at: usize) -> (Vec<String>, usize) {
    let mut out = Vec::new();
    let mut depth = 0;
    while at < toks.len() {
        match &toks[at] {
            Token::Punct('[') => depth += 1,
            Token::Punct(']') => {
                depth -= 1;
                if depth == 0 {
                    return (out, at + 1);
                }
            }
            Token::Punct(';') if depth == 0 => return (out, at + 1),
            Token::Punct('}') if depth == 0 => return (out, at),
            Token::Str(s) | Token::Ident(s) | Token::Other(s) => {
                out.push(s.clone());
                if depth == 0 {
                    // A one-word value without a `;`, ended by the line's
                    // next key: stop before that key.
                    let next_is_key = matches!(
                        (toks.get(at + 1), toks.get(at + 2)),
                        (Some(Token::Ident(_)), Some(Token::Punct(':' | '{')))
                    );
                    if next_is_key {
                        return (out, at + 1);
                    }
                }
            }
            Token::Punct(_) => {}
        }
        at += 1;
    }
    (out, at)
}

#[cfg(test)]
mod tests {
    use super::*;

    // Written for this test in the shape the format has: not taken from a
    // Qt installation.
    const SAMPLE: &str = r#"
import QtQuick.tooling 1.2
// A comment.
Module {
    Component {
        file: "x.h"
        name: "StyleAttached"
        accessSemantics: "reference"
        exports: ["QtQuick.Controls.Sample/Sample 2.0", "QtQuick.Controls.Sample/Sample 6.0"]
        attachedType: "StyleAttached"
        Enum {
            name: "Theme"
            values: ["Light", "Dark", "System"]
        }
        Property { name: "accent"; type: "QColor"; read: "accent" }
        Property { name: "theme"; type: "Theme" }
        Method {
            name: "color"
            type: "QColor"
            Parameter { name: "predefined"; type: "Color" }
        }
        Method { name: "color"; type: "QColor" }
    }
}
"#;

    #[test]
    fn reads_components() {
        let c = read(SAMPLE).unwrap();
        assert_eq!(c.len(), 1);
        let c = &c[0];
        assert_eq!(c.exports[0], "QtQuick.Controls.Sample/Sample 2.0");
        assert_eq!(c.properties, ["accent", "theme"]);
        assert_eq!(c.methods, ["color"]);
        assert_eq!(
            c.enums,
            [(
                "Theme".to_owned(),
                vec!["Light".into(), "Dark".into(), "System".into()]
            )]
        );
    }

    #[test]
    fn unbalanced_braces_are_an_error() {
        assert!(read("Module { Component { name: \"x\" }").is_err());
    }
}
