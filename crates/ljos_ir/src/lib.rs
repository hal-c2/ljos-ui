//! The compiled form of one QML file (ARCHITECTURE.md §5.3).
//!
//! `ljos_compiler` writes it and the runtime reads it; nothing here knows how
//! a file was parsed, so a shipped app links this crate and never a parser
//! (§4). Everything is owned and arena-free, and the whole of it serialises
//! with serde, so a build can cache it with postcard and a dev host can send
//! it over a wire.
//!
//! The shape, top down:
//!
//! - [`CompiledFile`]: one per `.qml` or `.ljos` file. Its components, the expressions
//!   of all of them, and one JavaScript module with a function per expression.
//! - [`ComponentDef`]: the file's own component, each inline `component`, and
//!   each template written inline (a `delegate`, the content of a
//!   `Component { }`). Its objects are a flat list, the root first.
//! - [`ObjectDef`]: one object as written: its type, what it declares and
//!   what it sets. A value is a [`Literal`] when it is the same every time it
//!   is read, and an [`ExprId`] into [`CompiledFile::exprs`] otherwise.
//! - [`Binding`]: one binding, handler or function: the function in the module
//!   that evaluates it, the names it uses and what each name is
//!   ([`Resolved`]), and how the engine fills the function's parameters
//!   ([`Arg`]).
//!
//! A file is decoded into the heap, or lies in the program's image as
//! `static`s and is read there (the `in-place` feature, [`placed`]): the
//! types are the same but for what their text and lists are ([`Text`],
//! [`List`]).
//!
//! It needs an allocator and nothing else of an operating system, so a
//! device with none reads the same IR a desktop does (`mise run
//! check:nostd`); the default `std` feature only lets its dependencies use
//! the standard library (blake3's SIMD, chosen when the program runs).

#![no_std]

extern crate alloc;

use alloc::{format, string::String, vec::Vec};

use serde::{Deserialize, Serialize};

pub mod aot;
pub mod color;
pub mod docs;
pub mod files;
pub mod number;
pub mod placed;
pub mod script;

pub use docs::Docs;
pub use files::Dialect;

/// The text, lists and boxes a compiled file is made of: with the
/// `in-place` feature they may lie in the program's image ([`placed`]).
#[cfg(feature = "in-place")]
pub use placed::{List, One, Text};
/// The text a compiled file is made of. With the `in-place` feature it may
/// lie in the program's image ([`placed`]).
#[cfg(not(feature = "in-place"))]
pub type Text = String;
/// As [`Text`], a list.
#[cfg(not(feature = "in-place"))]
pub type List<T> = Vec<T>;
/// As [`Text`], a value of its own.
#[cfg(not(feature = "in-place"))]
pub type One<T> = alloc::boxed::Box<T>;

/// The modules a `.ljos` file sees without importing them, in the order
/// they are looked in (docs/DIALECT.md §4.24). The compiler writes them as
/// the file's last imports; the engine, which links no parser, finds them
/// here.
pub const PRELUDE: &[&str] = &["Ljos.Ui", "Ljos.Layout", "Ljos.Core"];

/// Bumped whenever the serialised shape changes, or what the compiled
/// functions ask of the engine, so a cache written by an older compiler is
/// rebuilt instead of misread.
pub const IR_VERSION: u32 = 31;

macro_rules! index {
    ($(#[$doc:meta])* $name:ident) => {
        $(#[$doc])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
        pub struct $name(pub u32);

        impl $name {
            pub fn index(self) -> usize {
                self.0 as usize
            }
        }
    };
}

index!(
    /// A component of the file: an index into [`CompiledFile::components`].
    CompIdx
);
index!(
    /// An object of a component: an index into [`ComponentDef::objects`].
    ObjIdx
);
index!(
    /// An expression of the file: an index into [`CompiledFile::exprs`].
    ExprId
);
index!(
    /// A function of the file's module: an index into [`JsModule::functions`].
    FnIndex
);

/// One QML file, compiled.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CompiledFile {
    pub version: u32,
    /// The file's key in its project: its path from the project root without
    /// `.qml` or `.ljos`, with forward slashes.
    pub file: Text,
    /// Which extension the file has, so its URL names it and its mode is
    /// the file's, not its imports' (docs/DIALECT.md §4.23).
    pub dialect: Dialect,
    /// blake3 of the source text: what a cache is keyed by.
    pub source_hash: [u8; 32],
    pub imports: List<Import>,
    pub pragmas: List<Pragma>,
    /// `[0]` is the file's own component.
    pub components: List<ComponentDef>,
    pub exprs: List<Binding>,
    /// Every string the file marks for translation, for the catalogue
    /// (ARCHITECTURE.md §15), whether or not it is a static value.
    pub translations: List<Translatable>,
    pub js: JsModule,
    /// What the file's programs take of other files to be so.
    pub invocable: List<Invocable>,
    /// The script files the file imports by path (`import "calc.js" as Calc`).
    pub scripts: List<Script>,
    /// Where the file writes each property it gives members through (`sub`,
    /// of `sub.x: 5`), for the engine to name where one holds no object.
    pub through: List<ThroughPlace>,
    /// blake3 of the text [`CompiledFile::strip_script_text`] dropped, or
    /// `None` for a file that has all of it. The text is gone, but what was
    /// compiled from it is not: the scripts' compiled code runs in their
    /// place, so the file must still say which scripts it was. Without
    /// this, two builds that differ only in a script's body strip to the
    /// same file, and [`aot::content_key`] would match either's code to
    /// the other's file.
    pub stripped: Option<[u8; 32]>,
    /// The types in scope that a script of the file may read off an object
    /// by their names (`item.Panel`, `item[key]`), sorted by name; one behind
    /// the name of an import is `Alias.Name`. The running program looks a
    /// native type up by its name, but has no list of what a directory
    /// holds, so a component of the project's is found here alone. Empty in
    /// a file of Ljós's API, whose objects give no types.
    ///
    /// These are the names the file's scripts write, and where one reads an
    /// `id`, `this` or a property of an object type by a key it works out
    /// (`item[key]`), all the project's types in scope. A key that reads
    /// anything else (a `var`, a parameter) adds none: a name put together
    /// as the program runs is not found off that, and the engine warns.
    pub named: List<NamedType>,
    /// What the file's `///` comments say (docs/DIALECT.md §4.26), for the
    /// tools: the engine never reads it, and a build may drop it
    /// ([`CompiledFile::strip_docs`]).
    ///
    /// Keep it the last field. [`aot::content_key`] leaves its bytes out by
    /// cutting them off the end of the serialised file, so a file with its
    /// descriptions dropped still runs the compiled code made for it.
    pub docs: Docs,
}

/// Where a file first writes a property it gives members through.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ThroughPlace {
    /// The object it is written on.
    pub at: ObjRef,
    /// The names down to the property's own, after those of the type that
    /// attaches the first: `sub`, `sub.mid`, `ScrollBar.vertical`.
    pub path: Text,
    /// Of the property's own name, from one.
    pub line: u32,
    pub column: u32,
}

/// Whether an import's path names a file of script: JavaScript (`.js`,
/// `.mjs`) or a TypeScript module (`.ts`, `.lts`; a `.d.ts` is types alone, and
/// runs nothing). Anything else imported by path is a directory of types.
pub fn is_script_path(path: &str) -> bool {
    path.ends_with(".js")
        || path.ends_with(".mjs")
        || path.ends_with(".lts")
        || (path.ends_with(".ts") && !path.ends_with(".d.ts"))
}

/// Whether an import's path names a shader (`.wgsl`, or GLSL's `.frag`),
/// which is a type of the import's name (docs/DIALECT.md §4.14), not a
/// directory of types.
pub fn is_shader_path(path: &str) -> bool {
    path.ends_with(".wgsl") || path.ends_with(".frag")
}

/// A JavaScript file a QML file imports by path, ready to run: the engine
/// has no parser, so what it needs of the file is worked out here. A
/// TypeScript module is one too, its types erased.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Script {
    /// As the import writes it, or the way to it from the file for one a
    /// `qmldir` lists: what an [`Arg::Namespace`] names. Empty for a script
    /// only other scripts import.
    pub path: Text,
    /// Where the file is from the project's root: two imports of one file
    /// name the same script.
    pub key: Text,
    /// `.pragma library`: one copy for every importer. Without it each
    /// instance of the importing component has its own.
    pub library: bool,
    /// An expression that makes the script's object when evaluated: its
    /// top-level names as members, read and written through to the
    /// script's own variables. It is a function of the script's address
    /// and of the objects of [`Script::imports`], in that order.
    pub source: Text,
    /// The scripts this one imports itself (`.import "other.js" as Other`),
    /// each among the file's [`CompiledFile::scripts`].
    pub imports: List<ScriptImport>,
    /// What the script reads by the file's own imports: a type, a singleton
    /// or a script a `qmldir` lists by its name, what an import is named,
    /// and `Alias.Type` for a type or such a script read through one. An
    /// import read by a name the script works out, or handed on, is
    /// [`Arg::Types`], all there is behind it. Only a script the file
    /// imports or reads itself, that is no library and has no `.import`
    /// line, sees them.
    pub names: List<Param>,
}

impl Script {
    /// Between the name and the module of the declaration `.import Module
    /// as Name` is compiled to. [`Script::imports`] has the scripts a
    /// script imports, those it reads through a module too, and no module:
    /// one it imports is in its source only.
    pub const MODULE_OF: &'static str = " = __ljos_module(\"";

    /// Whether the script has the names of a file that imports it by its
    /// path: a library has not, and Qt gives none to a script with an
    /// `.import` of its own.
    pub fn sees_its_importer(&self) -> bool {
        !self.library
            && !self.path.is_empty()
            && self.imports.is_empty()
            && !self.source.contains(Self::MODULE_OF)
    }

    /// The modules the compiled script `source` imports itself (`.import
    /// Module as Name`), each after the name it has there.
    pub fn modules_in(source: &str) -> impl Iterator<Item = (&str, &str)> {
        source
            .match_indices(Self::MODULE_OF)
            .filter_map(move |(at, _)| {
                let name = source[..at].rsplit(' ').next()?;
                let (module, _) = source[at + Self::MODULE_OF.len()..].split_once('"')?;
                Some((name, module))
            })
    }

    /// Whether it is a TypeScript module (`.ts`, `.lts`).
    pub fn is_typescript(&self) -> bool {
        self.key.ends_with(".ts") || self.key.ends_with(".lts")
    }
}

/// One `.import "path" as Name` line of a script.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScriptImport {
    /// As the line writes it: from the importing script's directory.
    pub path: Text,
    /// The imported script's [`Script::key`].
    pub key: Text,
}

/// The functions of a singleton another file is, each with a tier-1 program
/// of its own that writes nothing when this file was compiled: what a
/// program of this file may call in place ([`Op::Invoke`]). The engine looks
/// again when it runs one, as the other file may have changed since.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Invocable {
    pub ty: TypeRef,
    pub functions: List<Text>,
}

impl CompiledFile {
    /// The entry of [`CompiledFile::named`] for `written`.
    pub fn named_type(&self, written: &str) -> Option<&NamedType> {
        let at = self
            .named
            .binary_search_by(|named| named.name.as_str().cmp(written))
            .ok()?;
        Some(&self.named[at])
    }

    /// Whether `import` is one the file's prelude gives it: an unaliased
    /// import of a [`PRELUDE`] module in a `.ljos` file that does not say
    /// `pragma Prelude: none`. Written out or not, such a line gives the
    /// file nothing the prelude did not, and the prelude is what the file
    /// may name, not what it needs: a program built without the module
    /// still loads the file, and only a type of it the file names is
    /// missed.
    pub fn from_prelude(&self, import: &Import) -> bool {
        self.dialect == Dialect::Ljos
            && import.alias.is_none()
            && matches!(&import.source,
                ImportSource::Module(uri) if PRELUDE.contains(&uri.as_str()))
            && !self
                .pragmas
                .iter()
                .any(|pragma| pragma.name == "Prelude" && pragma.value.as_deref() == Some("none"))
    }

    /// Writes down each object's [`ObjectDef::facts`] and each
    /// component's [`ComponentDef::ids`]: the compiler's last step, and
    /// that of anything else that writes IR.
    pub fn note_facts(&mut self) {
        for c in &mut self.components {
            c.ids.clear();
            for (k, od) in c.objects.iter_mut().enumerate() {
                od.flags = od.facts();
                if let Some(id) = &od.id {
                    c.ids.push((id.clone(), ObjIdx(k as u32)));
                }
            }
        }
    }

    pub fn component(&self, index: CompIdx) -> &ComponentDef {
        &self.components[index.index()]
    }

    pub fn expr(&self, id: ExprId) -> &Binding {
        &self.exprs[id.index()]
    }

    pub fn object(&self, at: ObjRef) -> &ObjectDef {
        &self.components[at.component.index()].objects[at.object.index()]
    }

    /// The stable key of an object (ARCHITECTURE.md §12): the path of
    /// segments from its component's root, the root's being empty.
    pub fn object_key(&self, at: ObjRef) -> ObjectKey {
        let component = self.component(at.component);
        let mut segments = Vec::new();
        let mut object = Some(at.object);
        while let Some(index) = object {
            let def = &component.objects[index.index()];
            if def.parent.is_some() {
                segments.push(def.key.clone());
            }
            object = def.parent;
        }
        segments.reverse();
        ObjectKey {
            component: component.id.as_str().into(),
            segments,
        }
    }

    /// Drops the descriptions: a build that ships none
    /// (`ljos bundle --strip-docs`). Nothing that runs reads them, and the
    /// file's [`aot::content_key`] stays what it was.
    pub fn strip_docs(&mut self) {
        self.docs = Docs::default();
    }

    /// Drops the text an engine without JS never reads, for a build whose
    /// compiled code runs the file: each script's text, which that code
    /// runs in its place, and the file's translation catalogue list
    /// ([`CompiledFile::translations`]), which only a catalogue's tools
    /// read. The translatable values themselves stay where the file uses
    /// them ([`Literal::Translatable`]), so the running app still
    /// translates them. The module's text stays too: the engine reads it
    /// when the file loads ([`JsModule::source`]).
    ///
    /// A build opts in: `ljos_compiler::aot::generate_stripped` strips the
    /// file it makes code for, and nothing strips a file by itself. What is
    /// dropped leaves its digest ([`CompiledFile::stripped`]), so the file's
    /// [`aot::content_key`] is another than the whole file's and still
    /// tells two scripts' bodies apart: code made from one is never matched
    /// to the file made from the other. Stripping a stripped file changes
    /// nothing.
    pub fn strip_script_text(&mut self) {
        let left = self.scripts.iter().any(|script| !script.source.is_empty())
            || !self.translations.is_empty();
        if !left && self.stripped.is_some() {
            return;
        }
        let mut hasher = blake3::Hasher::new();
        // A file stripped once and given text after is still the first
        // strip's file and then some.
        if let Some(earlier) = &self.stripped {
            hasher.update(earlier);
        }
        // The text as it serialises: each script's key and body, and the
        // catalogue, length-prefixed so no two lists hash alike.
        let text = (
            self.scripts
                .iter()
                .map(|script| (script.key.as_str(), script.source.as_str()))
                .collect::<Vec<_>>(),
            &self.translations,
        );
        match postcard::to_allocvec(&text) {
            Ok(bytes) => {
                hasher.update(&bytes);
            }
            // Text that does not serialise has no digest worth having; the
            // file then has one nothing else has.
            Err(_) => {
                hasher.update(b"unserialisable");
                hasher.update(self.file.as_bytes());
                hasher.update(&self.source_hash);
            }
        }
        self.stripped = Some(*hasher.finalize().as_bytes());
        for script in &mut self.scripts {
            script.source = Text::new();
        }
        self.translations = List::new();
    }

    pub fn to_bytes(&self) -> Result<Vec<u8>, Error> {
        Ok(postcard::to_allocvec(self)?)
    }

    /// Reads what [`CompiledFile::to_bytes`] wrote, refusing another IR
    /// version rather than misreading it.
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, Error> {
        // The version leads every layout, and another version's layout may
        // not decode as this one's at all: it is read on its own first.
        let (found, _) = postcard::take_from_bytes::<u32>(bytes)?;
        if found != IR_VERSION {
            return Err(Error::Version {
                found,
                expected: IR_VERSION,
            });
        }
        Ok(postcard::from_bytes(bytes)?)
    }
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("the IR does not serialise: {0}")]
    Postcard(#[from] postcard::Error),
    #[error("the IR is version {found}, this build reads {expected}")]
    Version { found: u32, expected: u32 },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Import {
    pub source: ImportSource,
    pub version: Option<Text>,
    pub alias: Option<Text>,
    /// The module is the project's own: its types are files compiled with
    /// this one, and the runtime has no module of the name to look for.
    pub in_project: bool,
    /// The runtime does not have the module, and its types stand in as
    /// empty Items: the file loads without it.
    pub stands_in: bool,
    /// Of such a module the runtime builds part of, the types of it the
    /// file names that stand in, each where it is first named: none, and
    /// the file loses nothing of the module. `None` for a module none of
    /// whose types the runtime builds, which the import itself tells.
    pub stood_in: Option<List<StoodIn>>,
    /// The compiler added it, as the prelude of a `.ljos` file that does not
    /// import the module itself: a name is looked for in it after every
    /// import the file writes. One the file writes keeps its place among
    /// them, though [`CompiledFile::from_prelude`] says it is the prelude's
    /// too.
    pub implicit: bool,
}

impl Import {
    /// Whether `other` is the same import, wherever the types that stand
    /// in are written: an edit that moves them leaves the module as it was.
    pub fn same_but_spans(&self, other: &Import) -> bool {
        let same_types = match (&self.stood_in, &other.stood_in) {
            (Some(a), Some(b)) => {
                a.len() == b.len()
                    && a.iter()
                        .zip(b)
                        .all(|(a, b)| a.name == b.name && a.known == b.known)
            }
            (a, b) => a.is_none() && b.is_none(),
        };
        self.source == other.source
            && self.version == other.version
            && self.alias == other.alias
            && self.in_project == other.in_project
            && self.stands_in == other.stands_in
            && self.implicit == other.implicit
            && same_types
    }
}

/// A type of a module the runtime builds part of that stands in as an
/// empty Item where a file names it ([`Import::stood_in`]).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StoodIn {
    pub name: Text,
    pub span: SourceSpan,
    /// Whether the module is known to have the type. False when the file
    /// imports several modules the runtime builds part of and none of
    /// their tables has the name: it is filed under the one it resolved
    /// through, and is told without naming a module.
    pub known: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ImportSource {
    /// `import QtQuick.Controls`.
    Module(Text),
    /// `import "content"`, `import "logic.js" as Logic`.
    Path(Text),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pragma {
    pub name: Text,
    pub value: Option<Text>,
}

/// One component: something QML makes a context for.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ComponentDef {
    /// The file's stem, the inline component's name, or for a template the
    /// type of its root.
    pub name: Text,
    /// Stable across edits that do not move the component: the file key,
    /// `file#Inline`, or for a template the key of the object it is written
    /// in and the property it is the value of. [`ObjectKey`]s start with it.
    pub id: Text,
    pub kind: ComponentKind,
    /// `[0]` is the root. An object comes before the objects inside it.
    pub objects: List<ObjectDef>,
    pub signature: ComponentSignature,
    /// Each id written in it and the object it names, which an instance
    /// resolves the id by: its objects are in the same order.
    pub ids: List<(Text, ObjIdx)>,
}

impl ComponentDef {
    pub fn root(&self) -> &ObjectDef {
        &self.objects[0]
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ComponentKind {
    /// The file's own component. It sees nothing around it.
    File,
    /// `component Name: Type { }`. It sees nothing around it either.
    Inline,
    /// Written where a template goes: a `delegate`, the content of a
    /// `Component { }`. It sees the names of `outer`, and when `is_delegate`
    /// what a view gives each of its delegates (`index`, `modelData`, roles).
    Template { outer: CompIdx, is_delegate: bool },
}

/// What a change to a component must keep live instances from surviving
/// (ARCHITECTURE.md §12): when it changes, an instance is remade; when it
/// does not, the instance keeps its state and takes the new bindings.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ComponentSignature(pub [u8; 32]);

impl ComponentSignature {
    /// Hashes the root's declared properties (names and types), its signals,
    /// and the names of the file's inline components. The order they are
    /// written in does not matter.
    pub fn of(root: &ObjectDef, inline: &[Text]) -> Self {
        let mut properties: Vec<String> = root
            .properties
            .iter()
            .map(|p| {
                let list = if p.is_list { "list " } else { "" };
                format!("{}:{list}{}", p.name, p.ty)
            })
            .chain(root.required.iter().map(|name| format!("{name}:required")))
            .collect();
        properties.sort();
        let mut signals: Vec<String> = root
            .signals
            .iter()
            .map(|s| {
                let params: Vec<String> = s
                    .params
                    .iter()
                    .map(|p| format!("{}:{}", p.name, p.ty.as_deref().unwrap_or("var")))
                    .collect();
                format!("{}({})", s.name, params.join(","))
            })
            .collect();
        signals.sort();
        let mut inline: Vec<String> = inline.iter().map(|n| String::from(n.as_str())).collect();
        inline.sort();
        let mut hasher = blake3::Hasher::new();
        // Each part is length-prefixed, so names cannot run into each other.
        for (tag, items) in [("p", &properties), ("s", &signals), ("i", &inline)] {
            hasher.update(tag.as_bytes());
            hasher.update(&(items.len() as u64).to_le_bytes());
            for item in items.iter() {
                hasher.update(&(item.len() as u64).to_le_bytes());
                hasher.update(item.as_bytes());
            }
        }
        Self(*hasher.finalize().as_bytes())
    }
}

/// An object of a component, by the component and its index there.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ObjRef {
    pub component: CompIdx,
    pub object: ObjIdx,
}

/// Where an object is, stable across edits that do not move it
/// (ARCHITECTURE.md §12).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ObjectKey {
    pub component: String,
    pub segments: Vec<KeySeg>,
}

/// One step of an [`ObjectKey`], the most stable the object allows.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum KeySeg {
    /// The object's `id`.
    Id(Text),
    /// Its literal `objectName`.
    Named(Text),
    /// The row of the model a delegate instance is made for. Only the
    /// running program makes these.
    ModelRow(u64),
    /// The `nth` object of type `ty`, among its siblings with neither an id
    /// nor a name.
    Typed { ty: Text, nth: u32 },
}

/// A type, as the runtime is to find it.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TypeRef {
    /// A type the runtime provides, by the module that has it.
    Native { module: Text, name: Text },
    /// A QML file of the project, or an inline component of one.
    Component { file: Text, inline: Option<Text> },
    /// A name the compiler could not find, as written. Reported.
    Unresolved(Text),
}

impl Default for TypeRef {
    fn default() -> Self {
        TypeRef::Unresolved(Text::new())
    }
}

/// Where in the file something is written.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct SourceSpan {
    /// Byte offsets.
    pub start: u32,
    pub end: u32,
    /// 1-based line and column (in characters) of `start`.
    pub line: u32,
    pub column: u32,
}

/// One object as written.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ObjectDef {
    pub ty: TypeRef,
    /// The object's step of its [`ObjectKey`].
    pub key: KeySeg,
    /// The object it is written in, in the same component. None for a root.
    pub parent: Option<ObjIdx>,
    pub id: Option<Text>,
    /// `Behavior on x`, `NumberAnimation on opacity`: the property path the
    /// object is a value source or interceptor of.
    pub on: Option<List<Text>>,
    pub span: SourceSpan,
    pub properties: List<PropertyDecl>,
    /// `required name`: a property it inherits that whoever makes it must set.
    pub required: List<Text>,
    pub signals: List<SignalDecl>,
    pub functions: List<FunctionDecl>,
    pub enums: List<EnumDecl>,
    /// What it sets on itself.
    pub members: Members,
    /// What it sets on its groups: `anchors.left`, `font { pixelSize: 12 }`,
    /// and in a PropertyChanges `rect.width`.
    pub grouped: List<Group>,
    /// What it sets on what a type attaches to it: `Keys.onPressed`,
    /// `Layout.fillWidth`, `Component.onCompleted`.
    pub attached: List<Attached>,
    /// The objects written in it that go to its default property, and the
    /// value sources and interceptors written on it.
    pub children: List<ObjectValue>,
    /// What [`ObjectDef::facts`] finds, written down by the compiler so the
    /// runtime does not look again for every instance it makes.
    pub flags: ObjectFlags,
}

/// What an object is, from what is written alone: nothing here depends
/// on what the native types are (docs/adr/0002).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ObjectFlags(u16);

impl ObjectFlags {
    /// It is given `Component.onCompleted` or `Component.onReloaded`.
    pub const COMPLETION: Self = Self(1);
    /// A `ListModel`, whose `ListElement`s are rows, not objects.
    pub const LIST_MODEL: Self = Self(1 << 2);
    /// A `ListElement`: a row of the model it is written in.
    pub const LIST_ELEMENT: Self = Self(1 << 3);

    pub const fn empty() -> Self {
        Self(0)
    }

    /// The flags a file was written with, for a file that is Rust
    /// ([`placed`]).
    pub const fn from_bits(bits: u16) -> Self {
        Self(bits)
    }

    pub const fn contains(self, other: Self) -> bool {
        self.0 & other.0 == other.0
    }

    pub const fn intersects(self, other: Self) -> bool {
        self.0 & other.0 != 0
    }

    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }
}

impl ObjectDef {
    /// The flags what is written gives the object.
    pub fn facts(&self) -> ObjectFlags {
        let mut f = ObjectFlags::empty();
        match &self.ty {
            TypeRef::Native { name, .. } if name == "ListModel" => {
                f = f.union(ObjectFlags::LIST_MODEL);
            }
            TypeRef::Native { name, .. } if name == "ListElement" => {
                f = f.union(ObjectFlags::LIST_ELEMENT);
            }
            _ => {}
        }
        let completion = self.attached.iter().any(|at| {
            at.ty.is_component()
                && at
                    .members
                    .handlers
                    .iter()
                    .any(|h| h.signal == "completed" || h.signal == "reloaded")
        });
        if completion {
            f = f.union(ObjectFlags::COMPLETION);
        }
        f
    }
}

impl TypeRef {
    /// `Component`, of `QtQml`: what `Component.onCompleted` is attached by.
    pub fn is_component(&self) -> bool {
        matches!(self, TypeRef::Native { module, name }
            if name == "Component" && (module == "QML" || module == "QtQml"))
    }
}

impl Default for KeySeg {
    fn default() -> Self {
        KeySeg::Typed {
            ty: Text::new(),
            nth: 0,
        }
    }
}

/// `property <type> name`, with whatever modifiers. Its initial value, if
/// any, is in [`ObjectDef::members`] under the same name.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PropertyDecl {
    pub name: Text,
    /// As written: `int`, `color`, `Item`, `alias`. For `list<Item>`, `Item`.
    pub ty: Text,
    /// `ty` is a component of the project (a file's, or an inline one), as
    /// the compiler chose among what the file imports. The engine, which
    /// has no list of what the project's modules export, then asks no
    /// module of its own for the name.
    pub names_component: bool,
    pub is_list: bool,
    pub is_default: bool,
    pub is_readonly: bool,
    pub is_required: bool,
    pub alias: Option<AliasTarget>,
    pub span: SourceSpan,
}

/// `property alias name: id.path`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AliasTarget {
    pub id: Text,
    /// The object the id names, when it names one in sight.
    pub object: Option<ObjRef>,
    /// Empty for `property alias name: id`.
    pub path: List<Text>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SignalDecl {
    pub name: Text,
    pub params: List<SignalParam>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SignalParam {
    pub name: Text,
    pub ty: Option<Text>,
    /// As [`PropertyDecl::names_component`].
    pub names_component: bool,
}

/// `function name(...) { }` on an object: a method, `this` being the object.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FunctionDecl {
    pub name: Text,
    pub expr: ExprId,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EnumDecl {
    pub name: Text,
    pub keys: List<(Text, i64)>,
}

/// What an object, one of its groups, or what is attached to it is given.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Members {
    pub assignments: List<Assignment>,
    pub bindings: List<PropertyBinding>,
    pub handlers: List<Handler>,
    pub objects: List<ObjectAssignment>,
}

impl Members {
    pub fn is_empty(&self) -> bool {
        self.assignments.is_empty()
            && self.bindings.is_empty()
            && self.handlers.is_empty()
            && self.objects.is_empty()
    }
}

/// A property given a value that never changes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Assignment {
    pub name: Text,
    pub value: Literal,
    pub span: SourceSpan,
}

/// A property given an expression.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PropertyBinding {
    pub name: Text,
    pub expr: ExprId,
    /// Where the name is written: `border` of `border.width: ...`, `width`
    /// inside `border { width: ... }`, and the whole declaration for a
    /// value given with `property int p: ...`. Qt's binding-loop message
    /// names this place, not the expression.
    pub name_span: SourceSpan,
}

/// `onClicked: ...`: run when the object emits `signal`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Handler {
    /// `clicked` for `onClicked`. Of what is attached, dotted as the names
    /// of its other members are: `vertical.positionChanged` for
    /// `ScrollBar.vertical.onPositionChanged`.
    pub signal: Text,
    pub expr: ExprId,
    /// Where `onClicked` is written; a function `onClicked` of a
    /// `Connections`, where the function is. Qt's warnings of a handler
    /// name this place, not the expression.
    pub name_span: SourceSpan,
}

/// A property given objects: `delegate: Rectangle { }`, `states: [ ... ]`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ObjectAssignment {
    pub name: Text,
    pub values: List<ObjectValue>,
    /// Written as `[ ... ]`.
    pub is_list: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ObjectValue {
    /// An object of the same component.
    Object(ObjIdx),
    /// A template: a component of its own, made later.
    Component(CompIdx),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Group {
    /// `["anchors"]`, `["font"]`; in a PropertyChanges `["rect"]`.
    pub path: List<Text>,
    pub members: Members,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Attached {
    /// The type that attaches: `Keys`, `Layout`, `Component`.
    pub ty: TypeRef,
    /// The type as written, `QQC.SplitView`.
    pub written: Text,
    /// Names are the attached object's, dotted for its groups.
    pub members: Members,
}

/// A value that is the same every time it is read.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Literal {
    Undefined,
    Null,
    Bool(bool),
    Number(f64),
    String(Text),
    /// A string given to a property of type `color`, as written.
    Color(Text),
    /// `Text.AlignHCenter`, `Image.Fill.Stretch`, `Qt.AlignLeft`.
    Enum(EnumRef),
    /// `qsTr("Open")`: translated when read, again when the language changes.
    Translatable(Translatable),
    List(List<Literal>),
    /// An object literal whose every value is static.
    Object(List<(Text, Literal)>),
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct EnumRef {
    pub ty: TypeRef,
    /// The enum, when written: `Fill` of `Image.Fill.Stretch`.
    pub scope: Option<Text>,
    pub key: Text,
    /// None when the compiler does not know the number: Qt's type table has
    /// none, so the runtime's registry decides.
    pub value: Option<i64>,
}

/// One translatable string: its catalogue key (ARCHITECTURE.md §15).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Translatable {
    pub kind: TranslationKind,
    /// `qsTr`: the file's stem, or `pragma Translator`. `qsTranslate`: its
    /// first argument. Empty for `qsTrId`. A message's own context, or empty.
    pub context: Text,
    /// The source text, or for `qsTrId` the id.
    pub source: Text,
    /// The disambiguation; a [`TranslationKind::Message`]'s comment for
    /// its translators.
    pub comment: Option<Text>,
    /// `n` of a plural form, when it is a literal.
    pub plural: Option<i64>,
    /// Whether the call has an `n` at all (it may be an expression).
    pub is_plural: bool,
    /// A [`TranslationKind::Message`]'s explicit id: the catalogue key in
    /// place of `source`.
    pub id: Option<Text>,
    /// A [`TranslationKind::Message`]'s placeholders, in the order their
    /// values are passed.
    pub placeholders: List<Text>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TranslationKind {
    /// `qsTr`, `qsTranslate`: translated.
    Text,
    /// `qsTrId`: translated by id.
    Id,
    /// `QT_TR_NOOP` and friends: only marked for the catalogue; the value is
    /// the source text.
    NoOp,
    /// `` t`…` ``, `plural`, `select`, `selectOrdinal`, `msg` of
    /// `Ljos.Core`: `source` is an ICU message, `context` its context (`""`
    /// for none), looked up in the catalogues' ICU messages, never among
    /// `qsTr`'s.
    Message,
}

/// The file's JavaScript: one ES module with a function per expression
/// (ARCHITECTURE.md §5.4, tier 2).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct JsModule {
    pub source: Text,
    pub functions: List<JsFunction>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct JsFunction {
    /// The name the module exports it by.
    pub export: Text,
    pub expr: ExprId,
}

/// One expression: a binding, a handler or a method.
///
/// Its function is called with `this` the scope object, then [`Binding::params`]
/// in order, then [`Binding::args`] (a signal's or a method's arguments).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Binding {
    pub kind: BindingKind,
    /// The object the expression's names are looked up from first.
    pub scope: ObjRef,
    pub js_fn: FnIndex,
    pub params: List<Param>,
    /// The names the function takes after its params. Empty when the
    /// signal's signature is unknown: then the function takes the arguments
    /// as they come and the body sees them as `arguments`.
    pub args: List<Text>,
    /// Every free name the expression uses, once, with what it is.
    pub refs: List<Ref>,
    pub span: SourceSpan,
    /// Of the expression's text: two expressions with the same hash and the
    /// same refs are the same.
    pub hash: u64,
    /// The register bytecode of tier 1, when the whole expression is in
    /// the subset tier 1 runs; the JS function means the same.
    pub tier1: Option<Tier1>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BindingKind {
    /// A property's value: read, never assigned.
    Property,
    /// Run when a signal is emitted.
    Handler,
    /// A method of the object.
    Function,
}

mod tier1;
pub use tier1::{BinaryOp, Builtin, Const, InlineArg, Op, QT_SCOPED_ENUMS, Reg, Tier1, UnaryOp};

/// A parameter of an expression's function, and what the engine passes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Param {
    /// As it appears in the function: the name itself for an id or a type,
    /// `$scope`, `$root` or `$c<component>o<object>` for an object whose
    /// properties the body reads through it.
    pub name: Text,
    pub arg: Arg,
}

impl Param {
    /// The object a name written without one was found on, where the body
    /// reads it through this parameter. Nothing for an object the source
    /// names itself, by its id: a file declares no id that starts so.
    pub fn found_on(&self) -> Option<ObjRef> {
        match self.arg {
            Arg::Object(at) if self.name.starts_with('$') => Some(at),
            _ => None,
        }
    }
}

/// What the engine passes for a parameter.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Arg {
    /// The instance of that object in the scope chain of the expression's
    /// own instance.
    Object(ObjRef),
    /// The type, as an object: `Text.AlignLeft` reads its enums, and
    /// `ListView.isCurrentItem` what it attaches to `this`.
    Type(TypeRef),
    /// The one object a singleton type is.
    Singleton(TypeRef),
    /// What the type attaches to `object`, made if it was not there:
    /// `Layout` of `Layout.row` written in that object.
    Attached { ty: TypeRef, object: ObjRef },
    /// What the file imports as `alias`.
    Namespace { alias: Text, source: ImportSource },
    /// What the file imports as `alias`, where the script reads a type of
    /// it by a name it works out (`Q[type]`) or keeps the import's name
    /// itself: every type behind it, and every script a `qmldir` lists,
    /// each sorted by name, so that what a script may reach is written where
    /// a program is cut down to what it uses. Where a type and a script have
    /// one name it is the script's.
    /// `object` is the object the script is written in, which the types
    /// attach to; among [`Script::names`] it is the file's root, and
    /// nothing attaches.
    Types {
        alias: Text,
        object: ObjRef,
        types: List<NamedType>,
        scripts: List<NamedScript>,
    },
    /// What the context of `component` is given (`index`, `modelData`, a
    /// role), or with no component, what the context the instance is made in
    /// has at run time. When it has nothing of the name, `fallback`, and
    /// without one the global of the name or `undefined`.
    Context {
        component: Option<CompIdx>,
        name: Text,
        fallback: Option<One<Arg>>,
    },
    /// The object that has `name`, for a script that assigns to it: the
    /// first context object from the context of `component` outwards (from
    /// the instance's own without one) that has a property so named, else
    /// `fallback`. The script reads and writes the name as a member of
    /// what it is given, so an assignment reaches the object. When nothing
    /// has the name the engine gives an object with only that member, set
    /// to what [`Arg::Context`] would have been: with `core`, what
    /// `Ljos.Core` gives the file under the name, as [`Arg::Core`].
    Holder {
        component: Option<CompIdx>,
        name: Text,
        fallback: Option<ObjRef>,
        core: bool,
    },
    /// The value of a property of an object: only ever a fallback of
    /// [`Arg::Context`], since a property the body uses directly is read
    /// through its object.
    Property { object: ObjRef, name: Text },
    /// A name the compiler could not resolve: the engine looks it up at run
    /// time. Where nothing has the name it passes what `__ljos_named` knows
    /// for nothing, and the function throws a ReferenceError where it reads
    /// the name.
    Dynamic(Text),
    /// What `Ljos.Core` gives the file under the name: only ever a fallback
    /// of [`Arg::Context`], where a delegate reads a name of one of its
    /// macros that the model may have as a role.
    Core(Text),
    /// The object an id names in the context the instance is made in, from
    /// there outwards, else `fallback`. Under `pragma ComponentBehavior:
    /// Bound` an inline component is made only in its own file, and the ids
    /// where it is made come before its own properties; which object an id
    /// names depends on where that is (the file's root, a delegate). The
    /// walk stops at the file: a context of the file that uses this one is
    /// not where the component is made.
    ///
    /// With `writes`, the script also assigns to the name and reads and
    /// writes it as a member of what it is given: reading gives the id,
    /// assigning reaches the property of `writes` (the component's own),
    /// and without the id both are that property.
    MadeIn {
        name: Text,
        fallback: Option<One<Arg>>,
        writes: Option<ObjRef>,
    },
}

/// A type a script comes to by its name: one behind the name of an import
/// ([`Arg::Types`]), or one read off an object ([`CompiledFile::named`]).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NamedType {
    pub name: Text,
    pub ty: TypeRef,
    pub kind: NamedTypeKind,
}

/// A script a `qmldir` lists, behind the name of an import
/// ([`Arg::Types`]).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NamedScript {
    pub name: Text,
    /// [`Script::path`].
    pub path: Text,
}

/// What the name of a type gives a script that wrote it alone.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum NamedTypeKind {
    /// [`Arg::Type`].
    Type,
    /// [`Arg::Singleton`].
    Singleton,
    /// [`Arg::Attached`].
    Attached,
}

/// A free name an expression uses.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ref {
    pub name: Text,
    pub resolved: Resolved,
}

/// What a free name is (tier 0, ARCHITECTURE.md §5.4).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Resolved {
    /// A parameter of the handler's signal or of the method.
    Local,
    /// An object of the same component, by its id.
    Id(ObjRef),
    /// An object of a component around this one, by its id.
    OuterId(ObjRef),
    /// A member of the scope object.
    ScopeProp,
    /// A member of the component's root.
    RootProp,
    /// A member of another object: the root of a component around, or the
    /// target a PropertyChanges names.
    OuterProp(ObjRef),
    /// `ListView.isCurrentItem`: a member of what a type attaches. With an
    /// empty member, the name alone is what it attaches (`target: Component`).
    Attached {
        ty: TypeRef,
        member: Text,
    },
    /// `Text.AlignHCenter`.
    Enum(EnumRef),
    Singleton(TypeRef),
    /// A type named for anything else.
    Type(TypeRef),
    /// What the file imports `as` the name.
    ImportNs(ImportSource),
    /// What QML or JavaScript puts in every scope: `Math`, `qsTr`, `Qt`.
    Global {
        is_qml: bool,
    },
    /// What a context is given at run time: with a component, what a view
    /// gives its delegate; without one, a name only the context an instance
    /// is made in has. `fallback` is what the name is when the context has
    /// nothing of it.
    ContextProp {
        component: Option<CompIdx>,
        fallback: Option<One<Resolved>>,
    },
    /// Nothing in sight. Reported, and looked up at run time.
    Unknown,
}

impl Resolved {
    /// Whether the compiler knows what the name is.
    pub fn is_known(&self) -> bool {
        !matches!(self, Resolved::Unknown)
    }
}

mod reload;
pub use reload::{FilePatch, ReloadOp, ReloadPatch};

impl ImportSource {
    /// Whether a file of Qt's QML has the `Qt` object behind the name it
    /// imports this as (`import QtQuick as Q`, `Q.Qt`). Measured on Qt
    /// 6.12.1: `QtQml` and `QtQuick` have it, `QtQuick.Controls` has not.
    pub fn has_qt_object(&self) -> bool {
        matches!(self, Self::Module(uri) if uri == "QtQml" || uri == "QtQuick")
    }
}
