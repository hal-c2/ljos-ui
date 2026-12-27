//! The compiler's table of the modules Ljós implements is what their types
//! declare.
//!
//! The front end reads QML against a table of types (`qt_types`). Ljós's
//! description of its own modules is `crates/qt_types/src/ljos.txt`, which
//! is committed: it is the whole table of a build that has no table of Qt's
//! types, and the part for Ljós's own modules (`Ljos`, `QtTest`) of a build
//! that has one. The crates that read QML must not link the runtime that has
//! the types, so they cannot ask them: the description reaches them as that
//! text, and this is what writes it and holds it to the types.
//!
//! ```text
//! LJOS_OWN_TYPES=write cargo test -p ljos_cli --test it -- own_types::
//! ```
//!
//! writes the file from the types as they are now. Without that, the test
//! fails when the file is not what would be written: a property added to
//! `Rectangle` in Rust cannot be left out of what the compiler knows.
//!
//! Nothing here reads Qt's table to write: what is written is what the
//! engine's registry, the value types and the style's QML files say
//! (CLEAN_ROOM.md, ARCHITECTURE.md D1). What a function of a QML file gives
//! is read from the file's text ([`Types::written_returns`]): the engine
//! runs it whatever it is written to give, and does not keep that. Where
//! Qt's table is compiled in, `what_qt_says_of_a_type_ljos_has` compares the
//! two, which is how a native type that says too little is found.

use std::{
    collections::{BTreeMap, BTreeSet, HashMap, VecDeque},
    fmt::Write as _,
    fs,
    path::PathBuf,
};

use ljos_engine::{
    DescribedValue, Engine, EnumInfo, LjosType, MetaObject, MetaRef, PropertyAccess, PropertyFlags,
    PropertyInfo, TypeTag, Value, qt_namespace,
};
use ljos_front::project::{Key, Project, Shape, Written};
use ljos_front::{QtTypeOracle, TypeOracle};
use ljos_ir::Dialect;

/// Set to `write` to write the table instead of comparing it.
const WRITE: &str = "LJOS_OWN_TYPES";

/// The command that writes the table.
const COMMAND: &str = "LJOS_OWN_TYPES=write cargo test -p ljos_cli --test it -- own_types::";

/// The module whose `Qt` is the namespace of enums every script has.
const QT_NAMESPACE: (&str, &str) = ("QtQml", "Qt");

/// The type an object is when nothing says more, as a description names it.
const OBJECT: &str = "QtQml.QtObject";

/// The module that describes what a signal hands its handler and no module
/// exports ([`Set::handed`]).
const HANDED_IN: &str = "QtQuick";

/// What a table says of a set of types beside what their registry does.
#[derive(Clone, Copy)]
pub(super) struct Set {
    pub(super) header: &'static str,
    /// The types of what a signal hands its handler that no module exports,
    /// as Qt exports neither of the whole set's: a file's own
    /// `TextLine.qml` keeps its name. Nothing registered leads to them, so
    /// they are listed here, and a signal that names a type found nowhere
    /// fails the test.
    pub(super) handed: &'static [fn() -> &'static MetaObject],
    /// Whether a script of the set's programs has the whole `Qt` object,
    /// which only an engine for scripts makes.
    pub(super) has_scripts: bool,
}

/// Every type there is.
pub(super) const WHOLE: Set = Set {
    header: HEADER,
    handed: &[
        <ljos_quick::PinchEvent as LjosType>::static_meta,
        <ljos_quick::TextLine as LjosType>::static_meta,
    ],
    has_scripts: true,
};

const HEADER: &str = "\
# Every module Ljós implements, as its native types and the QML files of its
# style declare them, in the format of `qt_types` (see that crate's
# documentation). Nothing in it comes from Qt's description of its types.
#
# Do not edit: `crates/ljos_cli/tests/it/own_types.rs` writes this file from a
# running engine, and fails when it is not what the types declare now.
#
#     LJOS_OWN_TYPES=write cargo test -p ljos_cli --test it -- own_types::
#
# The order things are built in, which is not a circle because this text is
# committed: `qt_types` compiles this file in; `ljos_controls`' build script
# compiles the style's QML against it; the command above links the runtime
# and writes this file. After a native member is added that a style file
# uses, a build without Qt's table needs the command twice: once to write
# the native types (the style does not compile yet and is left out), once
# more for the style's own. The command says when that is so.
";

fn committed() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../qt_types/src/ljos.txt")
}

/// An engine with every native module the `ljos` program can run.
pub(super) fn engine() -> Engine {
    let engine = Engine::new();
    ljos_quick::register(&engine);
    ljos_controls::register(&engine);
    // The platform styles (`Ljos.Controls.macOS` and the rest), which `run`
    // and `render` register: without them a `.ljos` file that imports one
    // compiles against nothing in `ljos run`.
    ljos_styles::register(&engine);
    ljos_media::register(&engine);
    ljos_pdf::register(&engine);
    // What `render::register_modules` gives `run`, `render` and `test`.
    ljos_localstorage::register(&engine);
    ljos_xml::register(&engine);
    ljos_jsonmodel::register(&engine);
    ljos_packages_qml::register(&engine);
    ljos_lottie::register(&engine);
    ljos_quick3d::register(&engine);
    ljos_quick3d_physics::register(&engine);
    ljos_timeline::register(&engine);
    ljos_folderlistmodel::register(&engine);
    ljos_positioning::register(&engine);
    ljos_websockets::register(&engine);
    ljos_test::qttest::register(&engine);
    // Opt-in for the program (the `webrtc` feature), described all the same.
    ljos_webrtc::register(&engine);
    engine
}

/// What tells one registered type from another: a native type is its
/// description, a type written in QML is its file (the engine makes a
/// description of it wherever it is asked for one).
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
enum Id {
    Native(usize),
    File(String),
}

fn pointer(meta: &MetaObject) -> usize {
    std::ptr::from_ref(meta) as usize
}

pub(super) struct Registered {
    pub(super) meta: MetaRef,
    id: Id,
}

/// Where a type is described. Several modules may register one type
/// (`Window` is in `QtQuick` and in `QtQuick.Window`): it is described in
/// one, its home, and the others export it from there.
struct Home {
    module: String,
    name: String,
    class: String,
}

impl Home {
    /// The type as another description names it: what a file that imports
    /// the module calls it.
    fn named(&self) -> String {
        format!("{}.{}", self.module, self.name)
    }
}

/// Everything the engine has registered, by module and name.
pub(super) struct Types<'a> {
    engine: &'a Engine,
    set: Set,
    values: Vec<DescribedValue>,
    pub(super) modules: BTreeMap<String, BTreeMap<String, Registered>>,
    homes: HashMap<Id, Home>,
    by_pointer: HashMap<usize, Id>,
}

impl<'a> Types<'a> {
    pub(super) fn new(engine: &'a Engine, set: Set) -> Self {
        let mut modules: BTreeMap<String, BTreeMap<String, Registered>> = BTreeMap::new();
        let mut by_pointer = HashMap::new();
        let values = engine.described_values();
        for value in &values {
            modules.entry(value.module.clone()).or_default();
        }
        for module in engine.type_dump().modules {
            let types = modules.entry(module.uri.clone()).or_default();
            for ty in module.types {
                let meta = engine
                    .lookup_type(&module.uri, &ty.name)
                    .expect("a registered type");
                let id = match engine.qml_type_file(&module.uri, &ty.name) {
                    Some(key) => Id::File(key),
                    None => Id::Native(pointer(&meta)),
                };
                by_pointer.insert(pointer(&meta), id.clone());
                types.insert(ty.name, Registered { meta, id });
            }
        }

        // In the order of the modules' names, so that the home of a type no
        // module claims does not depend on what was registered first.
        let mut exporters: HashMap<&Id, Vec<&str>> = HashMap::new();
        for (uri, types) in &modules {
            for registered in types.values() {
                exporters.entry(&registered.id).or_default().push(uri);
            }
        }
        let mut homes = HashMap::new();
        for types in modules.values() {
            for (name, registered) in types {
                let exporters = &exporters[&registered.id];
                let claimed = match &registered.id {
                    // A file is of the module its directory is.
                    Id::File(key) => key.rsplit_once('/').map(|(dir, _)| dir.replace('/', ".")),
                    Id::Native(_) => registered.meta.module.as_ref().map(ToString::to_string),
                };
                // A type no module claims (`Palette`, whose struct is a group
                // too) is at home in Qt's module before Ljós's: `Ljos.Ui`
                // then exports the type Qt's table has, which is the one a
                // control's `palette` is.
                let module = claimed
                    .filter(|claimed| exporters.contains(&claimed.as_str()))
                    .unwrap_or_else(|| {
                        let qt_s = exporters.iter().find(|uri| uri.starts_with("Qt"));
                        (*qt_s.unwrap_or(&exporters[0])).to_owned()
                    });
                let class = match &registered.id {
                    Id::File(key) => format!("{key}.qml"),
                    Id::Native(_) => format!("{module}.{name}"),
                };
                let home = Home {
                    module,
                    name: name.clone(),
                    class,
                };
                // A type a module exports under another name
                // (`Ljos.Controls`' `AbstractControl`) is at home under its
                // own, wherever that module sorts.
                let alias =
                    matches!(registered.id, Id::Native(_)) && *name != *registered.meta.name;
                if alias {
                    homes.entry(registered.id.clone()).or_insert(home);
                } else {
                    homes.insert(registered.id.clone(), home);
                }
            }
        }
        Types {
            engine,
            set,
            values,
            modules,
            homes,
            by_pointer,
        }
    }

    /// The home of the type a description refers to, when a module exports
    /// that type.
    fn home_of(&self, meta: &MetaObject) -> Option<&Home> {
        self.homes.get(self.by_pointer.get(&pointer(meta))?)
    }

    /// The type that says what `meta` attaches: itself, or of one written in
    /// QML the first under it that is not.
    fn attacher<'m>(&self, meta: &'m MetaObject) -> &'m MetaObject {
        let is_file =
            |meta: &&MetaObject| matches!(self.by_pointer.get(&pointer(meta)), Some(Id::File(_)));
        meta.chain().find(|meta| !is_file(meta)).unwrap_or(meta)
    }

    /// The modules that come with `uri`, itself first.
    pub(super) fn with_imports(&self, uri: &str) -> Vec<String> {
        let mut all = vec![uri.to_owned()];
        let mut at = 0;
        while at < all.len() {
            for imported in self.engine.imports_of(&all[at]) {
                if !all.contains(&imported) {
                    all.push(imported);
                }
            }
            at += 1;
        }
        all
    }

    /// The type `name` is in a file that imports `uri`.
    pub(super) fn visible(&self, uri: &str, name: &str) -> Option<&Registered> {
        let near = self.with_imports(uri);
        near.iter().find_map(|uri| self.modules.get(uri)?.get(name))
    }

    /// The type `name` is in a file that imports a module `uri` comes with,
    /// not counting `uri`'s own.
    fn imported(&self, uri: &str, name: &str) -> Option<&Registered> {
        let near = self.with_imports(uri);
        near[1..]
            .iter()
            .find_map(|uri| self.modules.get(uri)?.get(name))
    }

    /// The type a property of a type of `module` means by `name`: the one a
    /// file that imports the module has by that name, or else the native type
    /// of that name in the module this one is under (a `Camera` of
    /// `QtQuick3D.Helpers` is QtQuick3D's, not QtMultimedia's), or else the
    /// native type of that name anywhere, or else any type of that name. A
    /// native type names the type of another module without importing
    /// anything, and a file that names a type through a qualified import
    /// (`T.Control`) leaves only the bare name, which a style's own file of
    /// that name must not take: it would move with every style that lands.
    fn meant(&self, module: &str, name: &str) -> Option<&Home> {
        let native = |registered: &&Registered| matches!(registered.id, Id::Native(_));
        let above = || {
            std::iter::successors(module.rsplit_once('.'), |(above, _)| above.rsplit_once('.'))
                .find_map(|(above, _)| self.modules.get(above)?.get(name).filter(native))
        };
        let anywhere = || self.modules.values().filter_map(|types| types.get(name));
        self.visible(module, name)
            .or_else(above)
            .or_else(|| anywhere().find(native))
            .or_else(|| anywhere().next())
            .map(|registered| &self.homes[&registered.id])
    }

    /// Whether the checker can type a call by what the method gives: a
    /// primitive, a value type (`point`), an object type, or a list of one,
    /// the method names (`#[ljos(object = ..)]`), or a promise it settles
    /// later (`Promised`). Anything else is `unknown` to it, as a method of
    /// Qt's table is.
    fn types_a_call(&self, gives: &TypeTag) -> bool {
        match gives {
            TypeTag::Bool
            | TypeTag::Int
            | TypeTag::Real
            | TypeTag::String
            | TypeTag::Color
            | TypeTag::Point
            | TypeTag::Size
            | TypeTag::Rect
            | TypeTag::Font
            | TypeTag::Vector2d
            | TypeTag::Vector3d
            | TypeTag::Vector4d
            | TypeTag::Quaternion
            | TypeTag::Url
            | TypeTag::Object(Some(_))
            | TypeTag::List(Some(_))
            | TypeTag::Promise => true,
            // One the table describes: a name it does not have types nothing.
            TypeTag::Custom(name) => self.values.iter().any(|value| *value.name == **name),
            TypeTag::Var
            | TypeTag::Data
            | TypeTag::Copied
            | TypeTag::AsPassed
            | TypeTag::Object(None)
            | TypeTag::List(None)
            | TypeTag::Enum(_)
            | TypeTag::Flags(_)
            | TypeTag::Group(_)
            | TypeTag::Void => false,
        }
    }

    /// What the functions of a type written in QML are written to give, by
    /// their names: `color` for `function alpha(c: color, a: real): color`.
    /// Nothing for a native type, whose description says it, and nothing for
    /// a function without a return type or with one a name does not say.
    ///
    /// DECISION: read from the file's text and not from the compiled file,
    /// which does not keep it: only a tool asks, and every program would
    /// carry it.
    fn written_returns(&self, meta: &MetaObject) -> HashMap<String, TypeTag> {
        let Some(Id::File(key)) = self.by_pointer.get(&pointer(meta)) else {
            return HashMap::new();
        };
        if meta.own_methods().is_empty() {
            return HashMap::new();
        }
        let (source, dialect) = self.source_of(key);
        let mut project = Project::new();
        // A file the engine has compiled has nothing wrong with it.
        let read = match dialect {
            Dialect::Ljos => project.add_ljos(key, &source),
            Dialect::Qml => project.add(key, &source),
        };
        read.unwrap_or_else(|errors| panic!("{key} was compiled and is not read: {errors:?}"));
        let root = Key {
            file: key.clone(),
            inline: None,
        };
        let shape = project
            .shape(&root)
            .unwrap_or_else(|| panic!("{key} has no root"));
        functions_give(shape)
    }

    /// The text the library file `key` was compiled from, and what it is
    /// written in. Two crates may have a file of one key (`ljos_styles`' and
    /// `ljos_controls`' `QtQuick/Controls/Material/Button`): it is the one
    /// the engine runs.
    fn source_of(&self, key: &str) -> (String, Dialect) {
        let compiled = self
            .engine
            .library_compiled(key)
            .unwrap_or_else(|| panic!("{key} is a type's file and no library has it"));
        let name = compiled.dialect.file_name(key);
        let crates = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..");
        fs::read_dir(&crates)
            .expect("the crates can be listed")
            .filter_map(|entry| fs::read_to_string(entry.ok()?.path().join("qml").join(&name)).ok())
            .find(|text| ljos_compiler::reach::compiled_from(&compiled, text))
            .map(|text| (text, compiled.dialect))
            .unwrap_or_else(|| {
                panic!(
                    "no `crates/*/qml/{name}` is the text this build compiled: what its \
                     functions give cannot be read"
                )
            })
    }

    /// The whole table.
    pub(super) fn written(&self) -> String {
        let mut out = String::from(self.set.header);
        let mut classes = HashMap::new();
        for uri in self.modules.keys() {
            out.push('\n');
            out.push_str(&Module::new(self, uri, &mut classes).written());
        }
        out
    }
}

/// One module being written.
struct Module<'a, 'c> {
    all: &'a Types<'a>,
    uri: &'a str,
    /// Types the described ones lead to that no module exports: a group
    /// (`fault` of `fault.kind`), what a type attaches, a base that has no
    /// name in QML.
    unnamed: VecDeque<MetaRef>,
    /// Every class described so far, in any module, and the type it is.
    classes: &'c mut HashMap<String, usize>,
    types: String,
}

impl<'a, 'c> Module<'a, 'c> {
    fn new(all: &'a Types<'a>, uri: &'a str, classes: &'c mut HashMap<String, usize>) -> Self {
        Module {
            all,
            uri,
            unnamed: VecDeque::new(),
            classes,
            types: String::new(),
        }
    }

    fn written(mut self) -> String {
        let all = self.all;
        let mut out = format!("module {}\n", self.uri);
        for imported in all.engine.imports_of(self.uri) {
            let _ = writeln!(out, "\timport {imported}");
        }

        let mut exports = BTreeMap::new();
        let uri = self.uri;
        for value in all.values.iter().filter(|value| value.module == uri) {
            exports.insert(value.name.clone(), self.class(&value.name));
            self.describe_value(value);
        }
        if self.uri == QT_NAMESPACE.0 {
            exports.insert(QT_NAMESPACE.1.to_owned(), self.class(QT_NAMESPACE.1));
            self.describe_namespace();
        }
        for (name, registered) in &all.modules[self.uri] {
            let home = &all.homes[&registered.id];
            // What an import gives as the same type is the import's to give.
            // Copied here, it would stay Ljós's where another table
            // describes the imported module: a style would miss a control
            // of Qt's Basic that Ljós's Basic has not.
            let given = all
                .imported(self.uri, name)
                .is_some_and(|imported| imported.id == registered.id);
            if !given {
                exports.insert(name.clone(), home.class.clone());
            }
            if home.module == self.uri {
                self.claim(&home.class, &registered.meta);
                self.describe(&registered.meta, &home.class, true);
            }
        }
        if self.uri == HANDED_IN {
            for handed in all.set.handed {
                self.link(&MetaRef::from(handed()));
            }
        }
        while let Some(meta) = self.unnamed.pop_front() {
            let class = self.class(&meta.name);
            self.describe(&meta, &class, false);
        }

        for (name, class) in exports {
            let _ = writeln!(out, "\t{name} {class}");
        }
        out + &self.types
    }

    /// The class of a type of this module that is not a file. No class of
    /// Qt's has a dot before its last word.
    fn class(&self, name: &str) -> String {
        format!("{}.{name}", self.uri)
    }

    /// Takes `class` for `meta`. False when it is that type's already.
    fn claim(&mut self, class: &str, meta: &MetaObject) -> bool {
        match self.classes.insert(class.to_owned(), pointer(meta)) {
            None => true,
            Some(other) => {
                assert!(
                    other == pointer(meta),
                    "two types would be the class `{class}`: one that `{}` exports and one that \
                     it does not. Give one of them another name.",
                    self.uri
                );
                false
            }
        }
    }

    /// How a description refers to the type `meta`: by what a module calls
    /// it when one exports it, by a class of this module otherwise.
    fn link(&mut self, meta: &MetaRef) -> String {
        if let Some(home) = self.all.home_of(meta) {
            return format!("{} named", home.named());
        }
        let class = self.class(&meta.name);
        if self.claim(&class, meta) {
            self.unnamed.push_back(meta.clone());
        }
        class
    }

    fn describe_value(&mut self, value: &DescribedValue) {
        let name = &value.name;
        let _ = writeln!(self.types, "\ttype {} {name}", self.class(name));
        let _ = writeln!(self.types, "\t\tis value");
        for member in &value.members {
            let of = if member.ty.contains('.') {
                self.value(&TypeTag::Enum(member.ty.into()))
            } else {
                self.value(&TypeTag::parse(member.ty))
            };
            let readonly = if member.is_readonly { " readonly" } else { "" };
            let _ = writeln!(self.types, "\t\tprop {} {of}{readonly}", member.name);
        }
        for method in &value.methods {
            let _ = writeln!(self.types, "\t\tmethod {method}");
        }
    }

    /// `Qt`: one object every script has, and the enums read off it.
    fn describe_namespace(&mut self) {
        let _ = writeln!(
            self.types,
            "\ttype {} {}",
            self.class(QT_NAMESPACE.1),
            QT_NAMESPACE.1
        );
        let _ = writeln!(self.types, "\t\tis singleton");
        for enumeration in qt_namespace() {
            let name = match (enumeration.name, enumeration.alias) {
                // Keys the engine has without the name of their enum.
                ("", _) => "enum _".to_owned(),
                (name, "") => format!("enum {name}"),
                (name, alias) => format!("flags {name}={alias}"),
            };
            let _ = write!(self.types, "\t\t{name}");
            for (key, number) in &enumeration.keys {
                let _ = write!(self.types, " {key}={number}");
            }
            self.types.push('\n');
        }
        if self.all.set.has_scripts {
            self.describe_namespace_members();
        }
    }

    /// The functions and properties of `Qt`. Nothing declares them: the
    /// engine and the modules put them on the object as they start, so the
    /// object is what is asked. Numbers are enum keys and capitals enums,
    /// both written above; a leading `_` is the engine's own, and `destroy`
    /// and `toString` are every object's, which no type is said to have.
    /// `rgb` is Ljós's alone, so it is in no listing of `Qt`'s.
    fn describe_namespace_members(&mut self) {
        const MEMBERS: &str = r#"
            [...Object.getOwnPropertyNames(Qt), "rgb"]
                .filter(name => !/^([A-Z_].*|destroy|toString)$/.test(name) && typeof Qt[name] !== "number")
                .sort()
                .map(name => {
                    const kind = /Changed$/.test(name) ? "signal" : typeof Qt[name];
                    const { writable, set } = Object.getOwnPropertyDescriptor(Qt, name);
                    return [name, kind, writable || set ? "" : " readonly"].join(",");
                })
                .join("\n")
        "#;
        let members = self
            .all
            .engine
            .eval_js(MEMBERS)
            .expect("what is on Qt can be listed");
        let Value::String(members) = members else {
            panic!("the list of what is on Qt is a string: {members:?}");
        };
        for member in members.lines() {
            let mut words = member.split(',');
            let (name, kind) = (words.next().unwrap_or(""), words.next().unwrap_or(""));
            let readonly = words.next().unwrap_or("");
            let held = match kind {
                "function" => {
                    let _ = writeln!(self.types, "\t\tmethod {name}");
                    continue;
                }
                "signal" => {
                    let _ = writeln!(self.types, "\t\tsignal {name}");
                    continue;
                }
                "string" => "QtQml.string",
                "object" => OBJECT,
                other => panic!("Qt.{name} is a {other}: say what a description calls that"),
            };
            let _ = writeln!(self.types, "\t\tprop {name} {held} named{readonly}");
        }
    }

    fn describe(&mut self, meta: &MetaRef, class: &str, exported: bool) {
        let engine = self.all.engine;
        let mut out = format!("\ttype {class} {}\n", meta.name);
        // A face is described flat: its prototype is the one of the type
        // it faces, and that type's own members are its own.
        if let Some(base) = meta.prototype() {
            let link = self.link(base);
            let _ = writeln!(out, "\t\tprototype {link}");
        }
        if let Some(attached) = meta.attached {
            // A device's are no `QtObject` yet (`device_types.rs`).
            assert!(
                !self.all.set.has_scripts
                    || attached().inherits(<ljos_engine::QtObject as LjosType>::static_meta()),
                "what {} attaches is an object, so its type builds on QtObject",
                meta.name
            );
            let link = self.link(&attached());
            let _ = writeln!(out, "\t\tattached {link}");
        }
        if let Some(name) = &meta.default_property {
            let _ = writeln!(out, "\t\tdefault {name}");
        }
        if exported && engine.is_singleton_type(self.uri, &meta.name) {
            let _ = writeln!(out, "\t\tis singleton");
        } else if !exported || meta.create.is_none() {
            let _ = writeln!(out, "\t\tis uncreatable");
        }
        if engine.has_open_body(meta) {
            let _ = writeln!(out, "\t\tis parser");
        }
        if meta.unsealed_base {
            let _ = writeln!(out, "\t\tis unsealed");
        }
        if engine.is_its_template(meta) {
            let _ = writeln!(out, "\t\tis template");
        }
        for enumeration in &meta.enums {
            if inherits_enum(meta, enumeration) {
                continue;
            }
            let is_flags = meta
                .own_properties()
                .iter()
                .any(|p| matches!(&p.ty, TypeTag::Flags(name) if *name == enumeration.name))
                || enumeration.flags;
            let word = if is_flags { "flags" } else { "enum" };
            let _ = write!(out, "\t\t{word} {}", enumeration.name);
            for (key, number) in &enumeration.keys {
                let _ = write!(out, " {key}={number}");
            }
            out.push('\n');
        }
        // A group's type, by the group's name, from its leaves.
        let groups: HashMap<&str, &'static MetaObject> = meta
            .own_properties()
            .iter()
            .filter_map(|p| match &p.access {
                PropertyAccess::Group { meta: group, .. } => {
                    Some((p.name.split_once('.')?.0, *group))
                }
                _ => None,
            })
            .collect();
        let faced = meta.face_of();
        // A property a base declares and this type narrows
        // (`object_inherited`), or makes read-only or writable again
        // (`readonly_inherited`), is said again as it is here. A face says
        // what the type it faces changes, against the prototype it names.
        let narrowed = match meta.prototype() {
            Some(base) => meta.properties[..meta.property_offset as usize]
                .iter()
                .zip(base.properties.iter())
                .filter(|(here, there)| {
                    here.ty != there.ty || here.is_readonly() != there.is_readonly()
                })
                .map(|(here, _)| (None, here))
                .collect(),
            None => Vec::new(),
        };
        let own = meta.own_properties().iter().enumerate();
        for (at, property) in narrowed.into_iter().chain(own.map(|(at, p)| (Some(at), p))) {
            // `fault.kind` is a property of what `fault` is.
            if let PropertyAccess::Group { meta: group, .. } = &property.access {
                let _ = self.link(&MetaRef::from(*group));
                continue;
            }
            // A property that takes any object says the class a
            // description has it hold, where it says one.
            let value = match (&property.ty, &property.holds) {
                (TypeTag::Object(None), Some(class)) => {
                    self.value(&TypeTag::Object(Some(class.clone())))
                }
                (TypeTag::List(None), Some(class)) => {
                    self.value(&TypeTag::List(Some(class.clone())))
                }
                // A group whose type a module exports is that type, which
                // is described there and not again as a class of this one.
                // It is named, as `link` names one: beside Qt's table that
                // module may be Qt's, which has no class of Ljós's.
                (TypeTag::Group(_), _) => match groups
                    .get(&*property.name)
                    .and_then(|group| self.all.home_of(group))
                {
                    Some(home) => format!("{} named pointer", home.named()),
                    None => self.value(&property.ty),
                },
                (ty, _) => self.value(ty),
            };
            let _ = write!(out, "\t\tprop {} {value}", property.name);
            // A list by how it is assigned, whatever it is declared to hold.
            if property.is_list() && !matches!(property.ty, TypeTag::List(_)) {
                out.push_str(" list");
            }
            for (flag, word) in [
                (PropertyFlags::READONLY, " readonly"),
                (PropertyFlags::REQUIRED, " required"),
                (PropertyFlags::SEALED, " final"),
            ] {
                if property.flags.contains(flag) {
                    out.push_str(word);
                }
            }
            if property.reset.is_some() {
                out.push_str(" reset");
            }
            if engine.is_script_property_of(meta, &property.name) {
                out.push_str(" script");
            }
            // A face's own members are the faced type's, at its indices:
            // what lowers a file written for that type renames this one.
            if let Some(old) = faced
                .zip(at)
                .and_then(|(of, at)| of.properties.get(meta.property_offset as usize + at))
                .map(|old| &old.name)
                .filter(|old| **old != property.name)
            {
                let _ = write!(out, " was={old}");
            }
            out.push('\n');
        }
        // A description says what a face renames of a property only: a
        // signal or a method renamed would lower a file to a name the face
        // does not have, so a face that renames one is refused here.
        let kept = |new: &str, old: Option<&str>| {
            if let Some(old) = old.filter(|old| *old != new) {
                panic!(
                    "{}: `{old}` is renamed `{new}`, which no description says yet",
                    meta.name
                );
            }
        };
        for (at, signal) in meta.own_signals().iter().enumerate() {
            // A property's change signal is renamed with it.
            if signal.notify_of.is_none() {
                let old = faced
                    .and_then(|of| of.signals.get(meta.signal_offset as usize + at))
                    .map(|old| &*old.name);
                kept(&signal.name, old);
            }
        }
        for (at, method) in meta.own_methods().iter().enumerate() {
            let old = faced
                .and_then(|of| of.methods.get(meta.method_offset as usize + at))
                .map(|old| &*old.name);
            kept(&method.name, old);
        }
        for signal in meta.own_signals() {
            let _ = write!(out, "\t\tsignal {}", signal.name);
            for (name, ty) in &signal.params {
                let name = if name.is_empty() { "_" } else { name };
                let _ = write!(out, " {name}:{}", self.argument(ty, meta, &signal.name));
            }
            out.push('\n');
        }
        let mut methods = BTreeSet::new();
        let written = self.all.written_returns(meta);
        for method in meta.own_methods() {
            if methods.insert(method.name.as_str()) {
                let _ = write!(out, "\t\tmethod {}", method.name);
                let gives = written.get(method.name.as_str()).unwrap_or(&method.ret);
                if self.all.types_a_call(gives) {
                    let _ = write!(out, " returns:{}", gives.name());
                }
                out.push('\n');
            }
        }
        self.types.push_str(&out);
    }

    /// What the signal `signal` of `meta` hands, as the table writes it: an
    /// object type by the name a module exports it by, or by its class where
    /// none does.
    fn argument(&self, ty: &TypeTag, meta: &MetaObject, signal: &str) -> String {
        let TypeTag::Object(Some(name)) = ty else {
            return ty.name();
        };
        if self.all.meant(self.uri, name).is_some() {
            return ty.name();
        }
        assert!(
            self.all
                .set
                .handed
                .iter()
                .any(|handed| *handed().name == **name),
            "`{signal}` of {} hands a `{name}`, which no module exports: a handler could read \
             anything off it. Add its type to the set's `handed`.",
            meta.name
        );
        format!("{HANDED_IN}.{name}")
    }

    /// An object type as a property names it.
    fn object(&self, name: &str) -> String {
        match self.all.meant(self.uri, name) {
            Some(home) => format!("{} named", home.named()),
            // What `transform` holds: a class types of this module derive
            // from and no module exports, described beside them (`link`).
            None if self.has_base(name) => self.class(name),
            // A name no module has: a value of no known type.
            None => name.to_owned(),
        }
    }

    /// Whether a type of this module derives from a class called `name`.
    fn has_base(&self, name: &str) -> bool {
        self.all.modules[self.uri].values().any(|registered| {
            self.all.homes[&registered.id].module == self.uri
                && std::iter::successors(registered.meta.base.as_ref(), |base| base.base.as_ref())
                    .any(|base| &*base.name == name)
        })
    }

    /// What a property holds, in the table's words: the type as a module
    /// calls it (`named`), and what kind of value it is.
    fn value(&self, ty: &TypeTag) -> String {
        match ty {
            TypeTag::Object(None) => format!("{OBJECT} named pointer"),
            TypeTag::Object(Some(name)) => format!("{} pointer", self.object(name)),
            TypeTag::List(None) => format!("{} named list", self.value_named("var")),
            TypeTag::List(Some(of)) => {
                if is_object_name(of) {
                    format!("{} list pointer", self.object(of))
                } else {
                    format!("{} named list", self.value_named(of))
                }
            }
            // An enum is named as the table names one: by its own name in
            // the type that has it, `Qt::Alignment` in another.
            TypeTag::Enum(name) | TypeTag::Flags(name) => name.replace('.', "::"),
            TypeTag::Group(name) => format!("{} pointer", self.class(name)),
            TypeTag::Void => format!("{} named", self.value_named("var")),
            _ => format!("{} named", self.value_named(&ty.name())),
        }
    }

    /// A value type as a description names it. A name the engine has no
    /// value type for is held as anything.
    fn value_named(&self, name: &str) -> String {
        let values = &self.all.values;
        let named = |name: &str| values.iter().find(|value| value.name == name);
        let value = named(name).or_else(|| named("var")).expect("`var`");
        format!("{}.{}", value.module, value.name)
    }
}

/// What each function of `shape` is written to give, by its name.
fn functions_give(shape: &Shape) -> HashMap<String, TypeTag> {
    shape
        .functions
        .iter()
        .filter_map(|(name, function)| {
            let Written::Name(written) = &function.returns else {
                return None;
            };
            // `T`, or `T[]`, of `function first<T>(..): T` is no type.
            let one = written.trim_end_matches("[]");
            if function.generics.iter().any(|generic| generic.name == one) {
                return None;
            }
            Some((name.to_string(), returned(written)?))
        })
        .collect()
}

/// What a function written to give `written` gives, as a native method's
/// description says it. `None` for what is no one type a method is described
/// with: nothing, and an enum's name.
fn returned(written: &str) -> Option<TypeTag> {
    if let Some(of) = written.strip_suffix("[]") {
        let of = returned(of)?;
        let is_list = matches!(of, TypeTag::List(_) | TypeTag::Var);
        return (!is_list).then(|| TypeTag::parse(&format!("list<{}>", of.name())));
    }
    match written {
        // TypeScript's name of it, which a `.ljos` file writes.
        "boolean" => Some(TypeTag::Bool),
        "void" | "undefined" | "never" => None,
        _ if written.contains('.') => None,
        _ => Some(TypeTag::parse(written)),
    }
}

/// Whether a type a property names is an object's: those are capitalised.
fn is_object_name(name: &str) -> bool {
    name.starts_with(|c: char| c.is_ascii_uppercase())
}

/// Where two texts first differ, for a failure a reader can act on.
pub(super) fn first_difference(committed: &str, now: &str) -> String {
    let (mut old, mut new) = (committed.lines(), now.lines());
    let mut line = 1;
    loop {
        match (old.next(), new.next()) {
            (Some(a), Some(b)) if a == b => line += 1,
            (None, None) => return "the line ends differ".to_owned(),
            (a, b) => {
                return format!(
                    "line {line}\n  committed: {}\n  declared:  {}",
                    a.unwrap_or("(the file ends)"),
                    b.unwrap_or("(nothing more)")
                );
            }
        }
    }
}

/// Whether the style's QML files are types of this engine. They are not
/// when they did not compile as this build was made.
fn has_style(engine: &Engine) -> bool {
    let dump = engine.type_dump();
    dump.modules.iter().any(|module| {
        module
            .types
            .iter()
            .any(|ty| engine.qml_type_file(&module.uri, &ty.name).is_some())
    })
}

/// Whether the table is being written. The table this build has compiled
/// in is then the one being replaced, and nothing here judges it: run the
/// tests again without `LJOS_OWN_TYPES` for that.
pub(super) fn writing() -> bool {
    std::env::var_os(WRITE).is_some_and(|value| value == "write")
}

#[test]
fn the_table_of_own_types_is_what_the_types_declare() {
    let engine = engine();
    let now = Types::new(&engine, WHOLE).written();
    let path = committed();
    if writing() {
        fs::write(&path, now).expect("the table can be written");
        assert!(
            has_style(&engine),
            "{} is written from the native types, but the QML files of the style did not compile \
             against the table as it was, so their types are not in it yet. Run the same command \
             once more:\n\n    {COMMAND}\n",
            path.display()
        );
        return;
    }
    let committed = fs::read_to_string(&path).expect("the table is committed");
    assert!(
        committed == now,
        "{} is not what Ljós's types declare now: a type or a member was added, changed or \
         taken away. Write it again with\n\n    {COMMAND}\n\nand commit it. First difference: {}",
        path.display(),
        first_difference(&committed, &now)
    );
}

/// What Ljós's own types hold is held to no table of Qt's
/// ([`what_qt_says_of_a_type_ljos_has`]), so a property of theirs that says
/// it holds any object has to be one that does.
#[test]
fn an_own_type_says_what_its_objects_are() {
    if writing() {
        return;
    }
    let committed = fs::read_to_string(committed()).expect("the table is committed");
    let mut holder = "";
    let mut any = Vec::new();
    for line in committed.lines() {
        if let Some(of) = line.strip_prefix("\ttype ") {
            holder = of.split(' ').next().unwrap_or_default();
        } else if let Some(property) = line.strip_prefix("\t\tprop ")
            && holder.starts_with("Ljos.")
            && let [name, OBJECT, ..] = property.split(' ').collect::<Vec<_>>()[..]
        {
            any.push(format!("{holder}.{name}"));
        }
    }
    assert_eq!(
        any, ANY_OBJECT,
        "a property that holds one type of object says so (`object = \"Item\"`, on the left \
         only); one that takes any object is listed in `ANY_OBJECT` (on the right only)"
    );
}

/// The properties of Ljós's own types that hold any object, in the table's
/// order: what a component made, a window or an object that is no item among
/// them; whatever is written in a controller; a drag's source and target; and
/// a track's `VideoOutput` or `VideoSink`.
const ANY_OBJECT: &[&str] = &[
    "Ljos.ErrorBoundary.item",
    "Ljos.Blocks.ShellLoader.item",
    "Ljos.Core.Controller.data",
    "Ljos.Ui.Loader.item",
    "Ljos.Ui.DragAttached.source",
    "Ljos.Ui.DragAttached.target",
    "Ljos.WebRtc.MediaTrack.videoOutput",
];

/// The enums of `Qt` as types of `Ljos.Ui`, beside the table: what the
/// compiler, the checker and `ljos migrate` know of them
/// (docs/DIALECT.md §4.3.1).
#[test]
fn the_table_of_ljos_enums_is_the_engines() {
    let now = ljos_engine::ljos_enums::written();
    let path = committed().with_file_name("ljos_enums.txt");
    if writing() {
        fs::write(&path, now).expect("the table can be written");
        return;
    }
    let committed = fs::read_to_string(&path).expect("the table is committed");
    assert!(
        committed == now,
        "{} is not the engine's table of Ljós's enums. Write it again with\n\n    {COMMAND}\n\n\
         and commit it. First difference: {}",
        path.display(),
        first_difference(&committed, &now)
    );
}

/// An enum of `Ljos.Ui` is named nothing another module of Ljós's has: a
/// file imports `Ljos.Ui` beside them, and the one imported last would be
/// what `Button.Left` reads (the controls' `Button` is why Qt's
/// `MouseButtons` is `MouseButton`).
#[test]
fn no_enum_of_ljos_ui_has_the_name_of_a_type_of_another_ljos_module() {
    if writing() {
        return;
    }
    let modules = qt_types::modules();
    let others = modules
        .iter()
        .filter(|uri| uri.starts_with("Ljos") && **uri != "Ljos.Ui");
    assert!(
        others.clone().any(|uri| *uri == "Ljos.Controls"),
        "{modules:?}"
    );
    for module in others {
        let described = qt_types::module(module).expect("a listed module is described");
        for e in ljos_engine::ljos_enums::ljos_enums() {
            let name = e.name.split('.').next().unwrap_or(e.name);
            if let Some(ty) = described.type_named(name) {
                assert!(
                    ty.class.starts_with("Ljos.Ui."),
                    "`{name}` is an enum of Ljos.Ui and a type of {module} ({})",
                    ty.class
                );
            }
        }
    }
}

/// The modules the table has from Ljós's own description: all of them in a
/// build without Qt's table, the ones Qt has not in a build with it.
fn own_modules(engine: &Engine) -> Vec<String> {
    let dump = engine.type_dump();
    let uris = dump.modules.into_iter().map(|module| module.uri);
    uris.filter(|uri| qt_types::module(uri).is_some_and(|module| module.is_own))
        .collect()
}

#[test]
fn the_compiler_knows_every_module_that_is_registered() {
    if writing() {
        return;
    }
    let oracle = QtTypeOracle;
    for module in engine().type_dump().modules {
        assert!(
            oracle.has_module(&module.uri),
            "`{}` has types and the compiler does not know it: write the table again with\n\n    \
             {COMMAND}\n",
            module.uri
        );
    }
}

#[test]
fn the_compiler_sees_every_member_the_types_declare() {
    if writing() {
        return;
    }
    let oracle = QtTypeOracle;
    let engine = engine();
    let types = Types::new(&engine, WHOLE);
    let own = own_modules(&engine);
    assert!(own.iter().any(|uri| uri == "Ljos"), "{own:?}");
    for uri in &own {
        for (name, registered) in &types.modules[uri] {
            let meta = &registered.meta;
            let home = &types.homes[&registered.id];
            let what = format!("{uri}.{name}");
            let ty = oracle
                .module_type(uri, name)
                .unwrap_or_else(|| panic!("the compiler has no `{what}`"));
            if !own.contains(&home.module) {
                // Described where Qt's table describes that module: what it
                // is there is Qt's to say.
                continue;
            }
            // A name registered for another type (`AbstractControl` for
            // `Control`) gives the type its home names.
            assert_eq!(oracle.name(ty), home.name, "{what}");
            assert_eq!(
                oracle.module(ty).as_deref(),
                Some(home.module.as_str()),
                "{what}"
            );
            assert_eq!(
                oracle.is_singleton(ty),
                engine.is_singleton_type(uri, name),
                "{what}"
            );
            assert_eq!(
                oracle.default_property(ty),
                meta.default_property().map(|name| name.as_str()),
                "the default property of {what}"
            );
            // What the type has from a base Qt's table describes is Qt's
            // to say, as that base itself is.
            let (said, qt_base) = said_by_ljos(&types, &own, meta);
            let qt_base = qt_base.map(|home| {
                oracle
                    .module_type(&home.module, &home.name)
                    .unwrap_or_else(|| panic!("the compiler has no `{}`", home.named()))
            });
            assert_eq!(
                oracle.members_known(ty),
                !said.iter().any(|meta| engine.has_open_body(meta))
                    && qt_base.is_none_or(|base| oracle.members_known(base)),
                "whether {what} takes only its members"
            );
            // So a style's own `TextArea` has Qt's `TextArea.flickable`,
            // which Ljós's template does not attach yet (`NOT_YET`).
            let attacher = types.attacher(meta);
            let in_qt = types
                .home_of(attacher)
                .filter(|home| !own.contains(&home.module))
                .and_then(|home| oracle.module_type(&home.module, &home.name));
            assert_eq!(
                oracle.attached(ty).is_some(),
                in_qt.map_or(attacher.attached.is_some(), |ty| oracle
                    .attached(ty)
                    .is_some()),
                "what {what} attaches"
            );
            for declared in meta.own_properties() {
                let what = format!("{what}.{}", declared.name);
                // `fault.kind`: a property of the value of `fault`.
                let mut path = declared.name.split('.');
                let first = path.next().expect("a name");
                let mut known = oracle.property(ty, first).expect(&what);
                for part in path {
                    let value = known.value.expect(&what);
                    known = oracle.property(value, part).expect(&what);
                }
                assert_eq!(known.is_readonly, declared.is_readonly(), "{what}");
                assert_eq!(known.is_list, holds_list(declared), "{what}");
                assert_eq!(known.is_text, declared.ty == TypeTag::String, "{what}");
                assert_eq!(known.is_url, declared.ty == TypeTag::Url, "{what}");
                assert_eq!(known.is_component, holds_component(&declared.ty), "{what}");
                assert_eq!(
                    known.is_script,
                    engine.is_script_property_of(meta, &declared.name),
                    "{what}"
                );
                // Every type a property names is one the table has: a
                // value under it can be looked into.
                let is_enum = matches!(declared.ty, TypeTag::Enum(_) | TypeTag::Flags(_));
                let is_unknown = matches!(
                    &declared.ty,
                    TypeTag::Object(Some(of)) | TypeTag::List(Some(of))
                        if is_object_name(of) && types.meant(uri, of).is_none()
                );
                assert!(
                    known.value.is_some() || is_enum || is_unknown,
                    "the type of {what}"
                );
            }
            for signal in meta.own_signals() {
                let parameters: Vec<String> =
                    signal.params.iter().map(|(p, _)| p.to_string()).collect();
                assert_eq!(
                    oracle.signal(ty, &signal.name),
                    Some(parameters),
                    "{what}.{}",
                    signal.name
                );
            }
            let written = types.written_returns(meta);
            let mut overloads = BTreeSet::new();
            for method in meta.own_methods() {
                // The table has the first of the methods of one name.
                if !overloads.insert(method.name.as_str()) {
                    continue;
                }
                let what = format!("{what}.{}", method.name);
                assert!(oracle.has_method(ty, &method.name), "{what}");
                let gives = written.get(method.name.as_str()).unwrap_or(&method.ret);
                if types.types_a_call(gives) {
                    assert_eq!(
                        oracle.method_returns(ty, &method.name),
                        Some(gives.name()),
                        "what {what} gives"
                    );
                }
            }
            // An enum the type has from the base Qt's table describes is
            // Qt's to say too: a window's `TransformOrigin`, from the item
            // Ljós's window is underneath, is not in Qt's description of
            // it. One from a base Ljós says is checked here.
            let from_qt = |enumeration: &EnumInfo| {
                meta.chain()
                    .nth(said.len())
                    .is_some_and(|base| base.enums.iter().any(|e| same_enum(e, enumeration)))
            };
            for enumeration in meta.enums.iter().filter(|e| !from_qt(e)) {
                for (key, _) in &enumeration.keys {
                    assert!(oracle.has_enum_key(ty, None, key), "{what}.{key}");
                }
            }
            // What it inherits is there too, and nothing that is not. A
            // face's base is the type it faces; what it inherits is that
            // type's base, which Qt's attached `Drag` has none of.
            if meta.prototype().is_some() {
                assert!(oracle.property(ty, "objectName").is_some(), "{what}");
            }
            assert!(oracle.property(ty, "nothing").is_none(), "{what}");
            assert!(oracle.signal(ty, "nothing").is_none(), "{what}");
            assert!(!oracle.has_method(ty, "nothing"), "{what}");
        }
    }
}

/// What a method gives is in the table for a value type as for a primitive,
/// and for a function written in QML as for a native one.
#[test]
fn the_table_says_what_a_method_gives() {
    let engine = engine();
    let types = Types::new(&engine, WHOLE);
    let gives = |module: &str, name: &str, method: &str| {
        let meta = &types.modules[module][name].meta;
        let own = meta.own_methods().iter().find(|m| m.name == *method);
        let own = own.unwrap_or_else(|| panic!("{module}.{name} has no `{method}`"));
        let written = types.written_returns(meta).remove(method);
        written.unwrap_or_else(|| own.ret.clone())
    };
    assert_eq!(gives("QtQuick", "Item", "mapToGlobal"), TypeTag::Point);
    assert_eq!(
        gives("QtQuick", "FontMetrics", "boundingRect"),
        TypeTag::Rect
    );
    for (name, method) in [("Item", "mapToGlobal"), ("FontMetrics", "boundingRect")] {
        assert!(types.types_a_call(&gives("QtQuick", name, method)));
    }
    if !has_style(&engine) {
        return;
    }
    // Written in a `.qml` file, and in a `.ljos` one.
    let aqua = "QtQuick.Controls.macOS.impl";
    assert_eq!(gives(aqua, "Aqua", "alpha"), TypeTag::Color);
    assert_eq!(gives(aqua, "Aqua", "luminance"), TypeTag::Real);
    assert_eq!(
        gives("Ljos.Controls.Windows", "Theme", "contrast"),
        TypeTag::Real
    );
    // `var` is what a function without a return type gives too.
    assert!(!types.types_a_call(&gives(aqua, "Aqua", "metrics")));
}

#[test]
fn a_written_return_type_is_a_native_methods() {
    let name = |written| returned(written).map(|ty| ty.name());
    assert_eq!(name("boolean").as_deref(), Some("bool"));
    assert_eq!(name("number").as_deref(), Some("real"));
    assert_eq!(name("color").as_deref(), Some("color"));
    assert_eq!(name("Item").as_deref(), Some("Item"));
    assert_eq!(name("number[]").as_deref(), Some("list<real>"));
    assert_eq!(name("void"), None);
    assert_eq!(name("Text.HAlignment"), None);
    // No method is described as giving a list of these.
    assert_eq!(name("number[][]"), None);
    assert_eq!(name("var[]"), None);
}

/// A function's type parameter is not the type of that name.
#[test]
fn a_type_parameter_is_no_type_a_function_gives() {
    let source = "import Ljos.Ui\n\
                  Item {\n\
                    function first<Item>(rows: Item[]): Item { return rows[0] }\n\
                    function all<Item>(rows: Item[]): Item[] { return rows }\n\
                    function count<Item>(rows: Item[]): number { return rows.length }\n\
                    function itself(): Item { return this }\n\
                  }\n";
    let mut project = Project::new();
    project.add_ljos("Rows", source).expect("it is read");
    let root = Key {
        file: "Rows".into(),
        inline: None,
    };
    let given = functions_give(project.shape(&root).expect("it has a root"));
    let given: BTreeMap<_, _> = given
        .iter()
        .map(|(name, ty)| (&**name, ty.name()))
        .collect();
    let given: Vec<_> = given.iter().map(|(name, ty)| (*name, &**ty)).collect();
    assert_eq!(given, [("count", "real"), ("itself", "Item")]);
}

/// The types of `meta`'s chain that Ljós's description says, most derived
/// first, and the first base past them, which Qt's table describes.
fn said_by_ljos<'m, 't>(
    types: &'t Types<'_>,
    own: &[String],
    meta: &'m MetaObject,
) -> (Vec<&'m MetaObject>, Option<&'t Home>) {
    let mut said = Vec::new();
    for meta in meta.chain() {
        match types.home_of(meta) {
            Some(home) if !said.is_empty() && !own.contains(&home.module) => {
                return (said, Some(home));
            }
            _ => said.push(meta),
        }
    }
    (said, None)
}

/// Whether `enumeration` is one the type has from its base. A type's enums
/// are flattened, so one a base has is said there, unless this type gives
/// the name keys of its own.
fn inherits_enum(meta: &MetaObject, enumeration: &EnumInfo) -> bool {
    meta.prototype()
        .into_iter()
        .flat_map(|base| base.enums.iter())
        .any(|e| same_enum(e, enumeration))
}

/// Whether two enums are one: the same name with the same keys.
fn same_enum(a: &EnumInfo, b: &EnumInfo) -> bool {
    a.name == b.name && a.keys == b.keys
}

/// Whether a property takes several values: declared a list, or assigned
/// as one.
pub(super) fn holds_list(property: &PropertyInfo) -> bool {
    property.is_list() || matches!(property.ty, TypeTag::List(_))
}

/// Whether what is written in a property of the type is a template.
fn holds_component(ty: &TypeTag) -> bool {
    matches!(ty, TypeTag::Object(Some(of)) if of == "Component")
}

#[test]
fn a_value_has_the_members_the_engine_gives_it() {
    if writing() {
        return;
    }
    let oracle = QtTypeOracle;
    for value in engine().described_values() {
        let (module, name) = (&value.module, &value.name);
        // A Qt installed without the add-on leaves the module to Ljós's
        // own table, which is held to the engine all the same.
        let ty = oracle
            .module_type(module, name)
            .unwrap_or_else(|| panic!("`{module}` has no `{name}`"));
        for member in &value.members {
            let what = format!("{name}.{}", member.name);
            // Qt's table describes Qt's values: what Ljós adds to one is
            // not in it, and is all that may be missing from it.
            let added = qt_types::has_qt_table() && ADDED_TO_QT_S_VALUES.contains(&what.as_str());
            let known = oracle.property(ty, member.name);
            assert_eq!(known.is_some(), !added, "{what}");
            if let Some(known) = known {
                assert_eq!(known.is_readonly, member.is_readonly, "{what}");
            }
        }
    }
}

/// The members Ljós gives a value type of Qt's that Qt does not have
/// (`features/a11y/font-scale.feature`; `font.size`, Ljós's name for the
/// pixel size, `features/text/ljos-text-names.feature`; `font.families`,
/// `features/text/font-families.feature`). A build with Qt's table does not
/// know them, so `ljos check` there holds one to be a slip.
const ADDED_TO_QT_S_VALUES: &[&str] = &["font.scaleWithSystem", "font.size", "font.families"];

#[test]
fn the_namespace_has_the_keys_the_engine_gives_a_script() {
    if writing() {
        return;
    }
    let oracle = QtTypeOracle;
    let qt = oracle
        .module_type(QT_NAMESPACE.0, QT_NAMESPACE.1)
        .expect("Qt");
    for enumeration in qt_namespace() {
        for (key, number) in &enumeration.keys {
            assert!(oracle.has_enum_key(qt, None, key), "Qt.{key}");
            assert_eq!(oracle.enum_value(qt, None, key), Some(*number), "Qt.{key}");
        }
        if !enumeration.alias.is_empty() {
            assert!(oracle.enum_is_flags(qt, enumeration.name));
            assert!(!oracle.enum_is_flags(qt, enumeration.alias));
        }
    }
}

#[test]
fn a_test_case_has_its_own_members_and_an_items() {
    if writing() {
        return;
    }
    let oracle = QtTypeOracle;
    let case = oracle.module_type("QtTest", "TestCase").expect("TestCase");
    assert!(oracle.has_method(case, "compare"));
    assert!(oracle.property(case, "when").is_some());
    assert!(oracle.property(case, "width").is_some(), "an Item's");
    assert!(oracle.signal(case, "whenChanged").is_some());
    assert!(oracle.signal(case, "widthChanged").is_some());
    assert_eq!(oracle.default_property(case), Some("data"));
    let spy = oracle
        .module_type("QtTest", "SignalSpy")
        .expect("SignalSpy");
    assert!(oracle.has_method(spy, "clear") && !oracle.has_method(spy, "compare"));
}

#[test]
fn a_module_has_its_own_types_and_no_others() {
    if writing() {
        return;
    }
    let oracle = QtTypeOracle;
    assert!(oracle.module_type("QtQuick", "TestCase").is_none());
    assert!(oracle.module_type("QtQuick", "ErrorBoundary").is_none());
    assert!(oracle.module_type("QtTest", "ErrorBoundary").is_none());
    // What a module's types are written with is not the module's: a file
    // that imports only `Ljos` has no `Item`.
    assert!(oracle.module_type("Ljos", "Item").is_none());
    assert!(oracle.module_type("QtTest", "Item").is_none());
    let item = oracle.module_type("QtQuick", "Item").expect("Item");
    assert!(!oracle.has_method(item, "compare"));
    // A group is a type of its own that no file can write.
    assert!(oracle.module_type("Ljos", "ErrorBoundaryFault").is_none());
    // What comes with a module is the module's to a file that imports it.
    assert!(oracle.module_type("QtQuick", "Timer").is_some());
    assert!(oracle.module_type("QtQml", "Item").is_none());
}

#[test]
fn a_control_is_its_style_file_over_its_template() {
    if writing() {
        return;
    }
    let oracle = QtTypeOracle;
    let button = oracle
        .module_type("QtQuick.Controls", "Button")
        .expect("Button");
    assert_eq!(
        oracle.module_type("QtQuick.Controls.Basic", "Button"),
        Some(button)
    );
    let template = oracle
        .module_type("QtQuick.Templates", "Button")
        .expect("the template");
    assert_ne!(button, template);
    assert!(oracle.property(button, "text").is_some(), "the template's");
    assert!(oracle.property(button, "width").is_some(), "an Item's");
    assert!(oracle.signal(button, "clicked").is_some());
}

/// What the front end goes by, of one type.
#[derive(Debug, PartialEq, Eq)]
struct Facts {
    creatable: bool,
    singleton: bool,
    attaches: bool,
    default_property: Option<String>,
}

/// What the front end goes by, of one property.
#[derive(Debug, PartialEq, Eq)]
struct PropertyFacts {
    list: bool,
    component: bool,
    script: bool,
    text: bool,
    url: bool,
}

/// Qt's table and Ljós's types describe the same modules. Neither is
/// written from the other, so where both have a name they can disagree, and
/// a file would then be read one way with Qt's table and another without.
/// This finds it: for every type and property Ljós has that Qt's table has
/// too, what the front end goes by is the same.
///
/// A difference is a native type that says too little or the wrong thing
/// (a `delegate` that does not say it holds a `Component`); the fix is in
/// the type. What Qt has and Ljós has not is no difference: that is what
/// `ljos check` reports.
///
/// The differences there are today are in [`NOT_YET`] and
/// [`NOT_YET_FROM_QT`], each with what it would take. The test fails on one
/// that is not listed, and on one that is listed and gone, so the lists only
/// get shorter. The table is the local Qt's, and Qt's description of its
/// types changes between releases and with the add-ons installed, so a
/// listed difference is only missed where it could be seen: its module is in
/// the table, and the table's Qt is one it is a difference of.
#[test]
fn what_qt_says_of_a_type_ljos_has() {
    if writing() {
        return;
    }
    if !qt_types::test_has_qt_table("what_qt_says_of_a_type_ljos_has") {
        return;
    }
    let oracle = QtTypeOracle;
    let engine = engine();
    let types = Types::new(&engine, WHOLE);
    let mut differences: Vec<(String, String)> = Vec::new();
    let every_name: BTreeSet<&String> = types.modules.values().flat_map(BTreeMap::keys).collect();
    for (uri, registered) in &types.modules {
        if qt_types::module(uri).is_none_or(|module| module.is_own) {
            continue;
        }
        // Which of the names Ljós has an import of the module gives.
        for name in &every_name {
            // A type only Ljós has is read from its own table beside
            // Qt's (`QtQuick.Effects.BackdropEffect`): not Qt's.
            let in_qt = oracle.module_type(uri, name).is_some_and(|ty| !ty.0.is_own);
            let in_ljos = types.visible(uri, name).is_some();
            if in_qt && !in_ljos {
                differences.push((
                    format!("{uri}: {name}"),
                    "a type of a file that imports the module to Qt and not to Ljós, which has \
                     the type elsewhere"
                        .to_owned(),
                ));
            }
        }
        for (name, registered) in registered {
            let Some(ty) = oracle.module_type(uri, name).filter(|ty| !ty.0.is_own) else {
                // A type of Ljós's own in a module of Qt's: Qt's table has
                // nothing of it.
                differences.push((
                    format!("{uri}: {name}"),
                    "no type of Qt's module".to_owned(),
                ));
                continue;
            };
            let meta = &registered.meta;
            let singleton = engine.is_singleton_type(uri, name);
            let ljos = Facts {
                creatable: meta.create.is_some() && !singleton,
                singleton,
                attaches: types.attacher(meta).attached.is_some(),
                default_property: meta.default_property().map(ToString::to_string),
            };
            // What a type takes from its base is not known of one whose base
            // is not.
            // `singleton` and `attaches` are asked of Qt's table itself: the
            // oracle answers them from Ljós's description with either table.
            let (attaches, default_property) = if undescribed(ty.0) {
                (ljos.attaches, ljos.default_property.clone())
            } else {
                (
                    ty.0.attached().is_some(),
                    oracle.default_property(ty).map(str::to_owned),
                )
            };
            let qt = Facts {
                creatable: ty.0.is_creatable,
                singleton: ty.0.is_singleton,
                attaches,
                default_property,
            };
            if ljos != qt {
                differences.push((format!("{uri}.{name}"), format!("Ljós {ljos:?}, Qt {qt:?}")));
            }
            for declared in &meta.properties {
                if declared.name.contains('.') {
                    continue;
                }
                let Some(known) = oracle.property(ty, &declared.name) else {
                    continue;
                };
                let ljos = PropertyFacts {
                    list: holds_list(declared),
                    component: holds_component(&declared.ty),
                    script: engine.is_script_property_of(meta, &declared.name),
                    text: declared.ty == TypeTag::String,
                    url: declared.ty == TypeTag::Url,
                };
                let qt = PropertyFacts {
                    list: known.is_list,
                    component: known.is_component,
                    script: known.is_script,
                    text: known.is_text,
                    url: known.is_url,
                };
                if ljos != qt {
                    differences.push((
                        format!("{uri}.{name}.{}", declared.name),
                        format!("Ljós {ljos:?}, Qt {qt:?}"),
                    ));
                }
            }
            // What the objects it holds are, and those of what it attaches:
            // asked once of a type that several of Qt's modules export.
            let home = &types.homes[&registered.id];
            let elsewhere = qt_types::module(&home.module).is_some_and(|module| !module.is_own)
                && (&home.module, &home.name) != (uri, name);
            if !elsewhere {
                let holder = format!("{uri}.{name}");
                too_wide(&types, meta, ty.0, &holder, &mut differences);
                if let (Some(ljos), Some(qt)) = (meta.attached, ty.0.attached())
                    && pointer(types.attacher(meta)) == pointer(meta)
                {
                    let holder = format!("{holder}(attached)");
                    too_wide(&types, &ljos(), qt, &holder, &mut differences);
                }
            }
            // The names a handler that declares no parameters is given:
            // one Qt's signal does not name is the document's name there.
            for signal in meta.own_signals() {
                let Some(in_qt) = oracle.signal(ty, &signal.name) else {
                    continue;
                };
                let in_ljos: Vec<String> =
                    signal.params.iter().map(|(p, _)| p.to_string()).collect();
                // Fewer arguments than Qt passes is not this test's to say;
                // a name Qt does not give is.
                if in_ljos.iter().any(|n| !n.is_empty() && !in_qt.contains(n)) {
                    differences.push((
                        format!("{uri}.{name}.{}", signal.name),
                        format!("Ljós gives a handler {in_ljos:?}, Qt {in_qt:?}"),
                    ));
                }
            }
        }
    }
    differences.sort();
    differences.dedup();
    let qt = qt_types::qt_version().expect("Qt's table says which Qt it describes");
    // An entry from a later Qt is not one on this Qt: the same difference
    // here is new.
    let listed = |subject: &str| {
        NOT_YET.iter().any(|(known, _)| *known == subject)
            || NOT_YET_FROM_QT
                .iter()
                .any(|(from, known, _)| qt >= *from && *known == subject)
    };
    let new: Vec<String> = differences
        .iter()
        .filter(|(subject, _)| !listed(subject))
        .map(|(subject, detail)| format!("{subject}: {detail}"))
        .collect();
    assert!(
        new.is_empty(),
        "{} differences between what Ljós's types declare and Qt's table that `NOT_YET` does not \
         list. Each is a type that says too little (fix the type), or is added to the list with \
         what it would take:\n{}",
        new.len(),
        new.join("\n")
    );
    let expected = NOT_YET.iter().map(|(subject, _)| *subject).chain(
        NOT_YET_FROM_QT
            .iter()
            .filter(|(from, _, _)| qt >= *from)
            .map(|(_, subject, _)| *subject),
    );
    let gone: Vec<&str> = expected
        .filter(|subject| in_qt_table(subject))
        .filter(|subject| !differences.iter().any(|(found, _)| found == subject))
        .collect();
    assert!(
        gone.is_empty(),
        "no longer differences with Qt {}.{}, so take them out of `NOT_YET` or \
         `NOT_YET_FROM_QT`: {gone:?}",
        qt.0,
        qt.1
    );
}

/// Adds each property of `meta`, the type `holder` names, that holds an
/// object and says less of it than Qt's table does: a `ListView.view` that is
/// a `Flickable`, a `target` that is any object where Qt takes an `Item`. A
/// script then reads no member of what it holds, and Ljós takes objects Qt
/// refuses. One the type has from a base with a name in Qt's table is that
/// base's to say, unless Qt says more of it here.
fn too_wide(
    types: &Types<'_>,
    meta: &MetaObject,
    in_qt: &'static qt_types::Type,
    holder: &str,
    differences: &mut Vec<(String, String)>,
) {
    let base =
        std::iter::successors(meta.base.as_ref(), |base| base.base.as_ref()).find_map(|base| {
            let home = types.home_of(base)?;
            let ty = QtTypeOracle.module_type(&home.module, &home.name)?.0;
            (!ty.is_own).then_some((base, ty))
        });
    for (at, declared) in meta.properties.iter().enumerate() {
        let (Some(ljos), Some(qt)) = (object_held(declared), in_qt.property(&declared.name)) else {
            continue;
        };
        if !is_wider(ljos, qt) {
            continue;
        }
        let said_by_base = base.is_some_and(|(base, ty)| {
            let there = base.properties.get(at).and_then(|there| object_held(there));
            let in_qt = ty.property(&declared.name);
            there == Some(ljos) && in_qt.is_some_and(|there| there.type_name == qt.type_name)
        });
        if !said_by_base {
            differences.push((
                format!("{holder}.{}", declared.name),
                format!("Ljós says it holds a {ljos}, Qt a {}", qt.type_name),
            ));
        }
    }
}

/// What the object a property holds is, or each one of a list, as its
/// description says. None where it holds no object or says nothing of it.
fn object_held(property: &PropertyInfo) -> Option<&str> {
    match (&property.ty, &property.holds) {
        (TypeTag::Object(Some(class)), _)
        | (TypeTag::Object(None) | TypeTag::List(None), Some(class)) => Some(class),
        (TypeTag::List(Some(class)), _) => is_object_name(class).then_some(&**class),
        (TypeTag::Object(None), None) => Some("QtObject"),
        _ => None,
    }
}

/// Whether the class `ljos` names is one Qt's class for the property is built
/// on, and not that class itself.
fn is_wider(ljos: &str, qt: &qt_types::Property) -> bool {
    if !qt.is_pointer && !qt.is_list {
        return false;
    }
    if ljos == "QtObject" {
        // Qt's table may only have the name of the class (`QValidator`).
        return qt.is_pointer && qt.type_name != "QObject";
    }
    let held = qt.value_type().and_then(qt_types::Type::prototype);
    std::iter::successors(held, |ty| ty.prototype()).any(|ty| ty.name == ljos)
}

/// Whether Qt's table has the type's name and nothing else: a QML file it
/// knows no base of (`QtQuick.Controls.Fusion.impl.ButtonPanel`,
/// `QtQuick3D.LightmapperOutputWindow`), as the generator does not read the
/// file. Such a type has its base's default property and attached object all
/// the same, so none in the table is no difference.
fn undescribed(ty: &qt_types::Type) -> bool {
    ty.qml_file.is_some() && ty.prototype().is_none()
}

/// Whether Qt's table has the module a [`NOT_YET`] subject is of. The local
/// Qt may have been installed without an add-on (QtMultimedia, QtQuick3D,
/// QtSensors), and a difference in a module the table lacks is not seen.
/// Panics on a subject that names no module.
fn in_qt_table(subject: &str) -> bool {
    let of_qt = |uri: &str| qt_types::module(uri).is_some_and(|module| !module.is_own);
    if let Some((uri, _)) = subject.split_once(": ") {
        return of_qt(uri);
    }
    // `module.Type` or `module.Type.property`: the longest prefix that is a
    // module.
    let mut end = subject.len();
    while let Some(dot) = subject[..end].rfind('.') {
        end = dot;
        if qt_types::module(&subject[..end]).is_some() {
            return of_qt(&subject[..end]);
        }
    }
    // A subject that names no module at all is a typo, and it would sit in
    // the list unnoticed: the list is only to get shorter.
    panic!("{subject} names no module Ljós or Qt has")
}

/// Where Ljós's types and Qt's table disagree today, and why each is still
/// there. `module.Type` is the type itself, `module.Type.property` one of
/// its properties, `module.Type(attached).property` one of what it attaches,
/// `module: Type` a type an import of the module gives a file on Qt and not
/// here.
const NOT_YET: &[(&str, &str)] = &[
    (
        "QtMultimedia.AudioDevice.id",
        "a byte array to Qt, which a script sees as an ArrayBuffer; Ljós has no such value, so the id is the device's name as text",
    ),
    (
        "QtMultimedia.CameraDevice.id",
        "a byte array to Qt, which a script sees as an ArrayBuffer; Ljós has no such value, so the id is the camera's device name as text (as `QtMultimedia.AudioDevice.id`)",
    ),
    (
        "QtMultimedia.MediaPlayer.audioBufferOutput",
        "any object: a QAudioBufferOutput has no name in QML, and Ljós has none to put there",
    ),
    (
        "QtQuick.Application.styleHints",
        "any object: a QStyleHints has no name in QML, so there is none to say it by",
    ),
    (
        "QtQuick.TextInput.validator",
        "any object: the validators are built on no named type here, as Qt's are on a QValidator that has no name in QML",
    ),
    (
        "QtQuick.Templates.ComboBox.validator",
        "any object (as `QtQuick.TextInput.validator`)",
    ),
    (
        "QtQuick.Templates.DoubleSpinBox.validator",
        "any object (as `QtQuick.TextInput.validator`)",
    ),
    (
        "QtQuick.Templates.SpinBox.validator",
        "any object (as `QtQuick.TextInput.validator`)",
    ),
    (
        "QtQuick.Templates.HeaderViewDelegate.headerView",
        "a TableView: the two header views are one each here, with no type of their own that both are, which Qt has and gives no name",
    ),
    (
        "QtQuick.Templates.Overlay(attached).overlay",
        "an Item, which is what the overlay is here; `Overlay` is only what attaches",
    ),
    (
        "QtQuick: ItemGrabResult",
        "what `Item.grabToImage` calls back with, anonymous to Qt; named here so that the table can describe its `url`, `image` and `saveToFile`",
    ),
    (
        "QtQuick.Templates: SwipeDelegateSwipe",
        "the type of `SwipeDelegate.swipe`, anonymous to Qt; named here so that the table can describe it and a file's `swipe.left: Rectangle {}` is read as a component",
    ),
    (
        "QtQuick.Templates: Calendar",
        "Qt's Templates make it a creatable type; here it is the enum holder of QtQuick.Controls alone",
    ),
    (
        "QtQuick.Controls.Calendar",
        "a singleton to Qt; here a type that only holds the enum, which is all a file reads of it",
    ),
    (
        "QtQuick.Controls.Basic.Calendar",
        "a singleton to Qt; here a type that only holds the enum, which is all a file reads of it",
    ),
    (
        "QtQuick.Controls.Fusion.Calendar",
        "a singleton to Qt; here a type that only holds the enum, which is all a file reads of it",
    ),
    (
        "QtQuick.Controls.Material.Calendar",
        "a singleton to Qt; here a type that only holds the enum, which is all a file reads of it",
    ),
    (
        "QtQuick.Controls.Universal.Calendar",
        "a singleton to Qt; here a type that only holds the enum, which is all a file reads of it",
    ),
    (
        "QtQuick.PointerDevice.uniqueId",
        "a string here; Qt's pointingDeviceUniqueId value type is not a Ljós value yet",
    ),
    (
        "QtQml.Easing",
        "a singleton to Qt; here a type that only holds the enum, which is all a file reads of it",
    ),
    (
        "QtQuick.Easing",
        "a singleton to Qt; here a type that only holds the enum, which is all a file reads of it",
    ),
    // A gesture is a Controller here (DIALECT §4.20), whose default property
    // holds the Controllers that act on it as their host; Qt's handlers
    // have none.
    (
        "QtQuick.PointerHandler",
        "a Controller: `data` holds Controllers",
    ),
    (
        "QtQuick.DragHandler",
        "a Controller: `data` holds Controllers",
    ),
    (
        "QtQuick.HoverHandler",
        "a Controller: `data` holds Controllers",
    ),
    (
        "QtQuick.PinchHandler",
        "a Controller: `data` holds Controllers",
    ),
    (
        "QtQuick.PointHandler",
        "a Controller: `data` holds Controllers",
    ),
    (
        "QtQuick.TapHandler",
        "a Controller: `data` holds Controllers",
    ),
    (
        "QtQuick.WheelHandler",
        "a Controller: `data` holds Controllers",
    ),
    // Items to Qt, so they have an item's default property; neither can be
    // written as an object, so nothing is ever written in one.
    ("QtQuick.Positioner", "attached only: no default property"),
    (
        "QtQuick.Templates.Overlay",
        "attached only: no default property",
    ),
    (
        "QtQuick.Controls.Overlay",
        "attached only: no default property",
    ),
    (
        "QtQuick.Controls.Basic.Overlay",
        "attached only: no default property",
    ),
    (
        "QtQuick.Controls.Fusion.Overlay",
        "attached only: no default property",
    ),
    (
        "QtQuick.Controls.Material.Overlay",
        "attached only: no default property",
    ),
    (
        "QtQuick.Controls.Universal.Overlay",
        "attached only: no default property",
    ),
    (
        "QtQuick.Shortcut.sequences",
        "one sequence here, a list to Qt",
    ),
    (
        "QtQuick.ViewSection",
        "only what a view's `section` is; Qt lets a file make one as well",
    ),
    (
        "QtQuick.Controls.Fusion.impl: BusyIndicatorImpl",
        "a part of Qt's Fusion; Ljós's Fusion draws its ring in BusyIndicator itself, and has the name in QtQuick.Controls.Basic.impl alone",
    ),
    // Byte arrays to Qt, which a script sees as an ArrayBuffer; Ljós has
    // no such value, so each is text (as `QtMultimedia.AudioDevice.id`).
    (
        "QtQuick3D.Buffer.name",
        "a byte array to Qt; text here, as Ljós has no byte array value",
    ),
    (
        "QtQuick3D.BufferInput.sampler",
        "a byte array to Qt; text here, as Ljós has no byte array value",
    ),
    (
        "QtQuick3D.SetUniformValue.target",
        "a byte array to Qt; text here, as Ljós has no byte array value",
    ),
    (
        "QtSensors.Accelerometer.identifier",
        "a byte array to Qt; text here, as Ljós has no byte array value",
    ),
    (
        "QtSensors.Accelerometer.type",
        "a byte array to Qt; text here, as Ljós has no byte array value",
    ),
    (
        "QtSensors.AmbientLightSensor.identifier",
        "a byte array to Qt; text here, as Ljós has no byte array value",
    ),
    (
        "QtSensors.AmbientLightSensor.type",
        "a byte array to Qt; text here, as Ljós has no byte array value",
    ),
    (
        "QtSensors.Compass.identifier",
        "a byte array to Qt; text here, as Ljós has no byte array value",
    ),
    (
        "QtSensors.Compass.type",
        "a byte array to Qt; text here, as Ljós has no byte array value",
    ),
    (
        "QtSensors.Gyroscope.identifier",
        "a byte array to Qt; text here, as Ljós has no byte array value",
    ),
    (
        "QtSensors.Gyroscope.type",
        "a byte array to Qt; text here, as Ljós has no byte array value",
    ),
    (
        "QtSensors.Magnetometer.identifier",
        "a byte array to Qt; text here, as Ljós has no byte array value",
    ),
    (
        "QtSensors.Magnetometer.type",
        "a byte array to Qt; text here, as Ljós has no byte array value",
    ),
    (
        "QtSensors.OrientationSensor.identifier",
        "a byte array to Qt; text here, as Ljós has no byte array value",
    ),
    (
        "QtSensors.OrientationSensor.type",
        "a byte array to Qt; text here, as Ljós has no byte array value",
    ),
    (
        "QtSensors.PressureSensor.identifier",
        "a byte array to Qt; text here, as Ljós has no byte array value",
    ),
    (
        "QtSensors.PressureSensor.type",
        "a byte array to Qt; text here, as Ljós has no byte array value",
    ),
    (
        "QtSensors.Sensor.identifier",
        "a byte array to Qt; text here, as Ljós has no byte array value",
    ),
    (
        "QtSensors.Sensor.type",
        "a byte array to Qt; text here, as Ljós has no byte array value",
    ),
    (
        "QtQuick3D.Fog",
        "a QObject to Qt, with no default property; an Object3D here, whose `data` takes what a file writes inside",
    ),
    (
        "QtQuick3D.Helpers.InfiniteGrid",
        "a QObject to Qt, with no default property; an Object3D here, whose `data` takes what a file writes inside",
    ),
    (
        "QtQuick3D.Helpers.InstanceModel",
        "a QObject to Qt, with no default property; an Object3D here, whose `data` takes what a file writes inside",
    ),
    (
        "QtQuick3D.Command",
        "creatable to Qt, though one does nothing; only the commands built on it can be written here",
    ),
    (
        "QtQuick3D.Geometry",
        "uncreatable to Qt, where an application's C++ subclass gives the data; a file can write one here and give it from a script",
    ),
    (
        "QtQuick3D.TextureData",
        "uncreatable to Qt, where an application's C++ subclass gives the data; a file can write one here and give it from a script",
    ),
    // Lists of values to Qt; here a `var` that holds an array, which a
    // file writes the same way (`[…]`).
    (
        "QtQuick3D.Helpers.ProceduralMesh.binormals",
        "a list of values to Qt; a var holding an array here",
    ),
    (
        "QtQuick3D.Helpers.ProceduralMesh.colors",
        "a list of values to Qt; a var holding an array here",
    ),
    (
        "QtQuick3D.Helpers.ProceduralMesh.indexes",
        "a list of values to Qt; a var holding an array here",
    ),
    (
        "QtQuick3D.Helpers.ProceduralMesh.normals",
        "a list of values to Qt; a var holding an array here",
    ),
    (
        "QtQuick3D.Helpers.ProceduralMesh.positions",
        "a list of values to Qt; a var holding an array here",
    ),
    (
        "QtQuick3D.Helpers.ProceduralMesh.tangents",
        "a list of values to Qt; a var holding an array here",
    ),
    (
        "QtQuick3D.Model.inverseBindPoses",
        "a list of values to Qt; a var holding an array here",
    ),
    (
        "QtQuick3D.Skin.inverseBindPoses",
        "a list of values to Qt; a var holding an array here",
    ),
    (
        "QtQuick3D.Physics.DynamicRigidBody.inertiaMatrix",
        "a list of values to Qt; a var holding an array here",
    ),
    (
        "QtQuick3D.Particles3D.ParticleSceneShape3D.excludedNodes",
        "a QList<QQuick3DNode*> that Qt 6.12's table does not mark a list; a list of nodes here, as the documentation's list<Node> says",
    ),
    // Bases and values that are anonymous to Qt, named here so that the
    // table can describe what a property holds.
    (
        "QtQuick3D.Particles3D: Direction3D",
        "anonymous to Qt; named here so that the table can describe it",
    ),
    (
        "QtQuick3D.Particles3D: ParticleAbstractShape3D",
        "anonymous to Qt; named here so that the table can describe it",
    ),
    (
        "QtQuick3D.Particles3D: ParticleSystem3DLogging",
        "anonymous to Qt; named here so that the table can describe it",
    ),
    (
        "QtQuick3D.Particles3D: ParticleTable",
        "anonymous to Qt; named here so that the table can describe it",
    ),
    (
        "QtQuick3D.Helpers: RenderStatistics",
        "Ljós's own, what its DebugView shows the renderer's numbers from; Qt 6.12's QtQuick3D.Helpers has no such type",
    ),
    (
        "QtQuick.Effects: BackdropEffect",
        "Ljós's own, the item that blurs and tints what is behind it (Liquid Glass, Acrylic); Qt's QtQuick.Effects has no such type",
    ),
    (
        "QtQuick.Effects: BackdropGroup",
        "Ljós's own, which lets the BackdropEffects in it share one capture; Qt's QtQuick.Effects has no such type",
    ),
];

/// Differences that come with a Qt release: listed, and missed, only from
/// the Qt the tuple names on. Each says what it would take, as in
/// [`NOT_YET`].
const NOT_YET_FROM_QT: &[((u32, u32), &str, &str)] = &[
    (
        (6, 12),
        "QtQml.Models.ItemSelectionModel.selectedIndexes",
        "a QModelIndexList, which Qt 6.12's table does not mark a list (6.11's does); a list of indexes here",
    ),
    // Lists of values that Qt 6.12's table marks a list (6.11's does not),
    // as it does the other ProceduralMesh lists in `NOT_YET`.
    (
        (6, 12),
        "QtQuick3D.Helpers.ProceduralMesh.uv0s",
        "a list of values to Qt 6.12; a var holding an array here",
    ),
    (
        (6, 12),
        "QtQuick3D.Helpers.ProceduralMesh.uv1s",
        "a list of values to Qt 6.12; a var holding an array here",
    ),
    (
        (6, 12),
        "QtQuick3D.ResourceLoader.meshSources",
        "a list of URLs to Qt 6.12; a var holding an array here",
    ),
];
