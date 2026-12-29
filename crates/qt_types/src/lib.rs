//! What the QML types are: the modules, types, properties, signals and enum
//! keys a file may name. This says what a name *is* (a type, a property, a
//! signal, an enum key); what it means on a render target is not for a table
//! to say.
//!
//! There are two descriptions, in one format, and nobody writes either by
//! hand:
//!
//! - **Qt's of its own types.** Qt ships a `qmldir` and a `.qmltypes` next to
//!   every plugin, and `mise run types` (`crates/qmltypes`) boils them down to
//!   `src/types.txt`. It is derived from a local Qt install, so it is
//!   git-ignored and never committed (ARCHITECTURE.md D1): a machine has it
//!   only when somebody generated it there.
//! - **Ljós's of its own types**, `src/ljos.txt`, which is committed. It is
//!   what the native types of the runtime and the QML files of its style
//!   declare of themselves, written out by
//!   `crates/ljos_cli/tests/it/own_types.rs`. Nothing in it comes from Qt.
//!
//! # Which one is read
//!
//! Without Qt's table, Ljós's own is the whole table: QML is read, checked
//! and compiled against what Ljós has. Nothing needs a Qt anywhere.
//! [`has_qt_table`] is false, and the only thing lost is what only Qt's
//! table can say: that a type nobody here has is one Qt has. Such a type is
//! an unknown type like any other.
//!
//! With Qt's table, Qt's description is the whole truth of every module it
//! describes, and Ljós's own table gives only the modules Qt's has not
//! (`Ljos`, `QtTest`, a module of an add-on the local Qt was installed
//! without). The choice is made by module, never by type, for three reasons:
//!
//! 1. Qt's is the complete description. It also lists what Qt has and Ljós
//!    has not yet, which is what `ljos check`, the `api_status` tool and the
//!    lints tell apart; and a file written for Qt is read as Qt reads it,
//!    which is what parity work needs.
//! 2. A type's description names others (what it inherits, what a property
//!    holds). Taking one type from one table and its base from the other
//!    would make chains nobody described.
//! 3. It is what a build with Qt's table has always done, so nothing that
//!    was read one way there is read another way now.
//!
//! So the two never describe one type at once, and a build without Qt's
//! table is held to the other by tests that compare the two where both
//! exist (`crates/ljos_cli/tests/it/own_types.rs`), not by mixing them.
//! Two things of a passed-over module are kept. One is the names of the
//! members Ljós adds to a type Qt's table has (`font.scaleWithSystem`, the
//! actions of `Accessible.`), which [`Type::adds`] answers for. The other
//! is a type Qt's module has no name for at all (`BackdropEffect` in
//! `QtQuick.Effects`): there is no description of Qt's for it to differ
//! from, so it is read from Ljós's own, as a type of an own module is, and
//! what it names is what Qt's table says that is. A name that is no
//! member of Qt's type is wrong only if the runtime lacks it too. A QML
//! file Qt's table names in such a module that Ljós's own does not list
//! (a part of a style Ljós has no file for, or one added since `ljos.txt`
//! was written) is marked [`Type::is_unlisted`], for the compiler to warn of.
//!
//! What goes into a file's IR is Ljós's own to say, whichever table is read:
//! code compiled ahead of time is found by the IR, so one file has to have
//! one IR in every build. That is the module a type is named by
//! ([`Type::own_module`]), the types behind an import ([`built_names`]),
//! what the name of each is ([`Type::is_built_singleton`],
//! [`Type::built_attached`]) and the number of an enum's key
//! ([`Type::enum_number`]).
//!
//! `LJOS_QT_TYPES=/path/to/types.txt` at build time takes Qt's table from
//! elsewhere; `LJOS_QT_TYPES=none` builds without one on a machine that has
//! it.
//!
//! # The format
//!
//! The table is lines of words, indented by what they belong to:
//!
//! ```text
//! module QtQuick                        a module, by the URI it is imported as
//!     import QtQml                      its qmldir `import`: QtQml's types are QtQuick's too
//!     import QtQuick.Controls.Basic default     `default import`, see [`ImportKind`]
//!     Item QQuickItem                   an export: QML name, class
//!     type QQuickItem Item              a class, and the QML name it is known by if it has one
//!         prototype QObject             what it inherits
//!         extension QQuickFontValueType [namespace]   a class whose members are its own
//!         attached QQuickKeysAttached   the type of `Keys.` on another object
//!         default data                  the property that takes its children
//!         is singleton uncreatable value namespace parser
//!         is unsealed                   what it inherits is not `final` here
//!         is template                   as a type, it is the one it inherits
//!         enum TransformOrigin TopLeft Top ...        `flags` when the keys combine
//!         prop anchors QQuickAnchors readonly pointer   also `list`, `required`, `reset`, `script`, `final`
//!         signal clicked mouse:QQuickMouseEvent   the arguments by name, `_` for one
//!                                       without, each with `:` and its type when known
//!         method forceActiveFocus
//!         method points returns:real    what it gives, when the table says
//! ```
//!
//! A `method` line that names what every object has (`destroy`, `toString`)
//! and does not say what it gives is passed over, in either table: it is no
//! member of the type, and only Qt's table has such lines.
//!
//! A class is what a type is registered from: in Qt's table the C++ class, in
//! Ljós's own the module and the name (`QtQuick.Item`; no class of Qt's has a
//! dot before its last word). A type that is a QML file (Controls'
//! `Button.qml`) is a class named by that file's path under the directory of
//! QML modules. Qt's generator reads only `qmldir` and `.qmltypes`, never the
//! QML file itself, so such a type of Qt's has no members of its own: its
//! prototype is the type of the same name in a module its qmldir depends on
//! (Basic's `Button` is Templates' `QQuickButton`), when there is one.
//!
//! Enum keys of Qt's table have no numbers: `.qmltypes` has listed only the
//! names since Qt 5.15. Ljós's own types say theirs (`Top=1`). Versions are
//! not kept; the table is one Qt, the newest name wins.
//!
//! # What Ljós's own table adds to the format
//!
//! A native type names what it inherits and what its properties hold as
//! QML does (`Item`, `string`), not by classes, so that file has one thing
//! Qt's table has no use for:
//!
//! ```text
//! module Ljos
//!     type Ljos.ErrorBoundary ErrorBoundary
//!         prototype QtQuick.Item named  `named`: what a file that imports QtQuick calls `Item`
//!         prop failed QtQml.bool named readonly
//!     type Ljos.Ui.Text Text
//!         prop wrap WrapMode was=wrapMode   what the type it is a face of calls it
//! ```
//!
//! A `named` type is the module and the name: it is looked up as a file
//! that imports that module would find it, in whichever table describes the
//! module. This is what lets one text serve both builds: `QtQuick.Item
//! named` is Qt's `QQuickItem` beside Qt's table and Ljós's `QtQuick.Item`
//! without it. Naming a type of another module gives the module nothing: a
//! file that imports `Ljos` has no `Item`.
//!
//! A face (a native type under other names) says the old name of each
//! member it renames, with `was=`, so that what lowers a file written for
//! the faced type has the rename from the runtime that makes it
//! ([`Type::renamed`]).
//!
//! # How the committed table is made, and why that is not a circle
//!
//! The crates that read QML must not link the runtime that has the types
//! (ARCHITECTURE.md principle 5), so the description
//! reaches them as text, and the text is written by a test that links
//! both. In order:
//!
//! 1. This crate compiles `src/ljos.txt` in, as committed.
//! 2. `ljos_controls`' build script compiles the Basic style's QML with the
//!    compiler, which reads it against that text (or against Qt's table,
//!    where there is one).
//! 3. `LJOS_OWN_TYPES=write cargo test -p ljos_cli --test it -- own_types::` links
//!    the runtime, asks every registered type what it declares and writes
//!    `src/ljos.txt`; without `write` it fails when the file is not what
//!    would be written.
//!
//! The committed text is what breaks the circle: step 2 never needs step 3
//! to have run on this machine. The one case where it does is a style file
//! that uses a native member added since the text was last written. Then,
//! in a build without Qt's table, the style does not compile until the text
//! is written again, which needs the build: so with `LJOS_OWN_TYPES=write`
//! set the build script only warns and packs no style, the text is written
//! from the native types, and running the same command once more (the
//! style compiles now) adds what the style's files declare. The test says so
//! when it is the case.
//!
//! # The small set
//!
//! A program for a device with no operating system has other types: those of
//! `ljos_bare_ui`, fewer and with fewer members, under the same names
//! (docs/research/17-size-tiers.md, section 4). `src/ljos_device.txt` says
//! what they are, in this format and committed as `ljos.txt` is.
//! `crates/ljos_cli/tests/it/device_types.rs` writes it from an engine that
//! has only them (`LJOS_OWN_TYPES=write cargo test -p ljos_cli --test it --
//! device_types::`), fails when it is stale, and holds every name in it to
//! the whole set's. It is no part of the table above: a file is read against
//! the whole set, whatever it is built for. [`sets`] reads both, for the
//! tool that tells what a size tier has.

mod brought;
pub mod ljos_enums;
pub mod sets;

#[cfg(test)]
mod tests;

use std::{
    collections::{HashMap, HashSet},
    sync::{Arc, OnceLock},
};

/// Whether Qt's own description of its types was compiled in. Without it
/// the table is Ljós's description of its own types alone: every lookup
/// still answers, but a type that is not found may be one Qt has, which a
/// caller that reports it should say ([`WITHOUT_QT_TABLE`]).
pub fn has_qt_table() -> bool {
    cfg!(qt_types_table)
}

/// What a message about a name the table does not have ends with in a build
/// without Qt's table: the name may be Qt's all the same.
pub const WITHOUT_QT_TABLE: &str = "this build knows Ljós's own types only: with a table of Qt's types it could tell whether Qt has it";

/// Qt's modules Ljós does not build (ARCHITECTURE.md §1), with the modules
/// below them: what they draw (a web page, a map, a chart) is one part of
/// a window, and the rest of an application that shows one still loads.
/// `QtWebEngine` is built only with the `webengine` feature (§7.9); without
/// it, its types stand in here.
/// Then the ones it has not built yet: the modules below `QtQuick3D`
/// (which itself is built, `ljos_quick3d`), and Qt Design Studio's modules
/// (a timeline, design effects, its components), with which an application
/// shows where it starts. Of a module
/// Ljós has built part of (`QtQuick3D.Helpers`), a type Ljós's own table
/// has is itself ([`Type::is_built`]) and the others stand in.
const STANDING_IN: &[&str] = &[
    "QtQuick3D.AssetUtils",
    "QtQuick3D.Helpers",
    "QtQuick3D.SpatialAudio",
    "QtQuick3D.Xr",
    "Qt3D",
    "QtWebEngine",
    "QtLocation",
    "QtGraphs",
    "QtQuick.Studio.DesignEffects",
    "QtQuick.Studio.Components",
];

/// Whether `uri` is one of Qt's modules Ljós does not build, or builds only
/// part of: a type of it stands in as an empty `Item`, whether or not Qt's
/// table describes it, unless Ljós builds that type.
pub fn stands_in(uri: &str) -> bool {
    STANDING_IN.iter().any(|module| {
        uri.strip_prefix(module)
            .is_some_and(|rest| rest.is_empty() || rest.starts_with('.'))
    })
}

/// The module of those ([`stands_in`]) the dotted `name` begins with, whether
/// or not a table has it: `QtWebEngine` of `QtWebEngine.WebEngineView.url`.
/// `Qt3D` is a family and no module itself: the name after it is the
/// module's too (`Qt3D.Core`).
pub fn standing_in_module(name: &str) -> Option<&str> {
    let of = |module: &str| {
        let rest = name.strip_prefix(module)?.strip_prefix('.')?;
        let more = match module {
            "Qt3D" => 1 + rest.split('.').next()?.len(),
            _ => 0,
        };
        Some(&name[..module.len() + more])
    };
    STANDING_IN.iter().find_map(|module| of(module))
}

/// Of those modules, the ones Ljós builds part of: what a file uses of one
/// may be all built (`RuntimeLoader` of `QtQuick3D.AssetUtils`), so the
/// import says nothing of it, and only a type of it that stands in is told,
/// where it is written.
pub const PARTLY_BUILT: &[&str] = &["QtQuick3D.AssetUtils", "QtQuick3D.Helpers"];

/// Whether `uri`, a module that [`stands_in`], is one Ljós builds part of.
pub fn builds_part_of(uri: &str) -> bool {
    PARTLY_BUILT.contains(&uri)
}

/// The types of those modules that are Items in Qt, placed in a window as
/// any other: the rest (a 3D node, a material, a keyframe) is not, and
/// keeps nothing of the Item it stands in as but its name, its children
/// and what the file declares on it.
const STANDING_IN_ITEMS: &[&str] = &[
    "WebEngineView",
    "MapView",
    "Map",
    "GraphsView",
    "Bars3D",
    "Scatter3D",
    "Surface3D",
];

/// Whether `name`, a type of a module that [`stands_in`], is an Item in Qt.
pub fn stands_in_as_item(name: &str) -> bool {
    STANDING_IN_ITEMS.contains(&name)
}

/// For a test that holds only of Qt's description of its types (a class
/// name, a type Ljós does not have): whether there is one to hold it of.
/// Without it the test is named as skipped on the terminal, past what the
/// test harness captures, so that a green run does not pass for a run of it.
pub fn test_has_qt_table(test: &str) -> bool {
    if !has_qt_table() {
        use std::io::Write as _;
        // Written to the stream itself: `eprintln!` in a passing test is
        // swallowed by the harness.
        let _ = writeln!(
            std::io::stderr(),
            "SKIPPED {test}: it is about Qt's own description of its types, and this build has \
             no table of them (`mise run types`, and build without LJOS_QT_TYPES=none)"
        );
    }
    has_qt_table()
}

/// Qt's table as it was compiled in, empty without one.
const TEXT: &str = include_str!(concat!(env!("OUT_DIR"), "/types.txt"));

/// The Qt (major, minor) Qt's table describes, as its first line says;
/// none without a table. Qt's description of its own types changes between
/// releases, so a test that compares Ljós's types with it says which
/// differences it expects of which Qt.
pub fn qt_version() -> Option<(u32, u32)> {
    version_of(TEXT)
}

/// The version `crates/qmltypes` writes on a table's first line:
/// `# The QML types of Qt 6.12, …`.
fn version_of(text: &str) -> Option<(u32, u32)> {
    let rest = text
        .lines()
        .next()?
        .strip_prefix("# The QML types of Qt ")?;
    let version = rest.split([',', ' ']).next()?;
    let (major, minor) = version.split_once('.')?;
    Some((major.parse().ok()?, minor.parse().ok()?))
}

/// The module `uri` is imported as, when the table has it.
pub fn module(uri: &str) -> Option<&'static Module> {
    table().modules.get(uri)
}

/// The URI of every module the table has, in order: what a file may import,
/// and what [`module`] finds.
pub fn modules() -> Vec<&'static str> {
    let mut uris: Vec<&'static str> = table().modules.keys().copied().collect();
    uris.sort_unstable();
    uris
}

/// The type of the class `class` (`QQuickItem`, `QtQuick.Item`): what a
/// signal's parameter or a property is said to be by its class alone.
pub fn type_of_class(class: &str) -> Option<&'static Type> {
    let table = table();
    table.classes.get(class).map(|index| &table.types[*index])
}

/// The names a file that imports the module `uri` has types by that Ljós
/// builds, each once, in order: what Ljós's own table lists, whichever table
/// the build reads. Qt's modules bring some of those types by other imports
/// (`Easing` is `QtQml`'s too), and a list of what is behind an import is in
/// a file's IR, which must not depend on the table (#1898).
pub fn built_names(uri: &str) -> Vec<&'static str> {
    table().built_names(uri).into_iter().collect()
}

/// The types of the module `uri` that are native and not QML files: of Qt's
/// description, what a runtime has to have of it. None when the table has no
/// such module.
pub fn native_types(uri: &str) -> Option<Vec<&'static str>> {
    types_of(uri, false)
}

/// The types of the module `uri` that are QML files: of Qt's description,
/// what is there only where Qt's own module is installed. None when the
/// table has no such module.
pub fn written_types(uri: &str) -> Option<Vec<&'static str>> {
    types_of(uri, true)
}

fn types_of(uri: &str, written: bool) -> Option<Vec<&'static str>> {
    let module = module(uri)?;
    let types = &table().types;
    let mut names: Vec<&'static str> = module
        .exports
        .iter()
        .filter(|(name, index)| {
            name.starts_with(|c: char| c.is_ascii_uppercase())
                && types[**index].qml_file.is_some() == written
        })
        .map(|(name, _)| *name)
        .collect();
    names.sort_unstable();
    Some(names)
}

#[derive(Debug)]
pub struct Module {
    pub uri: &'static str,
    /// The modules its qmldir imports, in the order it does.
    pub imports: Vec<Import>,
    /// Described by Ljós's own table, not by Qt's.
    pub is_own: bool,
    exports: HashMap<&'static str, usize>,
    /// Where Qt's table describes the module, what Ljós's own lists of it.
    listed: Option<Listed>,
}

/// What Ljós's own table lists of a module that Qt's describes.
#[derive(Debug, Default)]
struct Listed {
    names: Vec<&'static str>,
    imports: Vec<Import>,
}

#[derive(Debug)]
pub struct Import {
    pub module: &'static str,
    pub kind: ImportKind,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ImportKind {
    /// `import`: importing the module imports this one too. `QtQuick` has
    /// `Timer` because it imports `QtQml`.
    Always,
    /// `default import`: as `import` unless one of the optional imports is
    /// chosen in its place. This is how `QtQuick.Controls` has a style: its
    /// `Button` is `QtQuick.Controls.Basic`'s. Qt itself loads no such
    /// import; the module's plugin does, having a choice to make. One that
    /// has none (`QtQuick.VectorImage` names `QtQuick.Shapes` so) is not
    /// followed: `Shape` is no type until `QtQuick.Shapes` is imported.
    Default,
    /// `optional import`: what may be chosen at run time in place of the
    /// default (`QtQuick.Controls.Material`). Not followed; a file that wants
    /// one imports it by name.
    Optional,
}

/// Those of a module's imports that bring their modules' types with its own.
fn followed(imports: &[Import]) -> impl Iterator<Item = &Import> {
    let chooses = imports
        .iter()
        .any(|import| import.kind == ImportKind::Optional);
    imports.iter().filter(move |import| match import.kind {
        ImportKind::Always => true,
        ImportKind::Default => chooses,
        ImportKind::Optional => false,
    })
}

impl Module {
    /// The imports that bring their modules' types with this one's.
    fn followed(&self) -> impl Iterator<Item = &Import> {
        followed(&self.imports)
    }

    /// The imports Ljós's own table follows from this module, which are
    /// not all Qt's: none of a module only Qt's table has.
    fn followed_here(&self) -> impl Iterator<Item = &Import> {
        followed(match &self.listed {
            Some(listed) => &listed.imports,
            None if self.is_own => &self.imports,
            None => &[],
        })
    }

    /// The type `name` is in a file that imports this module: one of its own
    /// or of a module that comes with it.
    pub fn type_named(&self, name: &str) -> Option<&'static Type> {
        let table = table();
        let index = table.type_named(self.uri, name, &mut Vec::new())?;
        Some(&table.types[index])
    }

    /// The names a file that imports this module has types by: those
    /// [`type_named`](Self::type_named) finds, each once, in order.
    pub fn type_names(&self) -> Vec<&'static str> {
        let mut names = std::collections::BTreeSet::new();
        table().names_of(self.uri, &mut names, &mut Vec::new());
        names.into_iter().collect()
    }

    /// Whether a file that imports this module has `ty` by its name. Which
    /// module describes a type is the table's to say, and the two say it
    /// differently: Qt's has its builtins (`QtObject`, `Component`, `Qt`)
    /// in a module of their own that `QtQml` imports, and `DelegateChooser`
    /// in `Qt.labs.qmlmodels`, where Ljós's own has them in `QtQml` and
    /// `QtQml.Models`. Whose a type is, asked this way rather than by
    /// [`Type::module`], is the same with either table.
    pub fn has(&self, ty: &Type) -> bool {
        self.type_named(ty.name)
            .is_some_and(|found| std::ptr::eq(found, ty))
    }
}

#[derive(Debug)]
pub struct Type {
    /// The QML name. A type no module exports (`anchors` is a
    /// `QQuickAnchors`) has only its class.
    pub name: &'static str,
    /// The C++ class, or the path of the QML file under Qt's QML directory.
    /// Of a type Ljós describes, the module and the name: `QtQuick.Item`.
    pub class: &'static str,
    /// Described by Ljós's own table, not by Qt's.
    pub is_own: bool,
    /// The module that describes it; of a type several modules export, one
    /// of them.
    pub module: &'static str,
    /// Set when the type is a QML file: `QtQuick/Controls/Basic/Button.qml`.
    pub qml_file: Option<&'static str>,
    pub is_singleton: bool,
    /// May be written as `Name { }`: exported, and not a singleton, a value,
    /// a namespace or a type Qt registers as uncreatable (`Keys`, `Layout`).
    pub is_creatable: bool,
    /// Copied, not referred to: `color`, `font`, `point`.
    pub is_value: bool,
    /// Qt reads the object's body itself, so anything may be in it:
    /// `ListElement`, `Connections`, `PropertyChanges`.
    pub has_custom_parser: bool,
    /// What the type inherits is not `final` in it (`is unsealed`): Ljós's
    /// `Window` is a `Rectangle` underneath, Qt's is no item.
    pub unseals_base: bool,
    /// As a type, it is the one it inherits (`is template`):
    /// [`Type::template`].
    is_template: bool,
    /// The type's own members; the lookups below also see inherited ones.
    pub enums: Vec<Enum>,
    pub properties: Vec<Property>,
    pub signals: Vec<Signal>,
    pub methods: Vec<&'static str>,
    /// What a method of [`Type::methods`] gives, by name, when the table
    /// says: Ljós's own table does for a method that gives a `bool`, a
    /// number or a string; Qt's never does.
    pub method_returns: Vec<(&'static str, &'static str)>,
    default_property: Option<&'static str>,
    prototype: Option<usize>,
    extension: Option<usize>,
    /// The extension is there for its enums only (`Qt.AlignLeft`).
    extension_is_namespace: bool,
    attached: Option<usize>,
    /// What Ljós's own table says of the type where Qt's describes it: the
    /// properties, signals and methods the runtime adds to one of Qt's
    /// types (`font.scaleWithSystem`) are there, with what they hold, and
    /// so are the ones Qt's lists too, which are Qt's ([`Type::additions`]).
    added: Vec<Arc<Type>>,
    /// Of a type of Ljós's own table that Qt's describes ([`added`](Self::added)):
    /// whether it attaches anything there ([`Type::attached`]).
    own_attaches: bool,
    /// Of a QML file Qt's table names but does not describe (the parts of
    /// a style, `CheckIndicator`), the type Ljós's own file is built on:
    /// the runtime has what that has.
    stands_on: Option<usize>,
    /// A QML file Qt's table names in a module Ljós's own table describes
    /// too, which that table does not list and nothing stands behind: what
    /// it has is not known, and the runtime has no such file.
    pub is_unlisted: bool,
    /// Ljós's own table has it: the runtime builds it. Of a module Ljós
    /// has only part of (`QtQuick3D.Helpers`), such a type is itself and
    /// the rest stand in.
    pub is_built: bool,
}

impl Type {
    /// Gives back the room the lists grew while they were read.
    fn shrink(&mut self) {
        self.enums.shrink_to_fit();
        self.properties.shrink_to_fit();
        self.signals.shrink_to_fit();
        self.methods.shrink_to_fit();
        self.method_returns.shrink_to_fit();
        self.added.shrink_to_fit();
    }

    pub fn prototype(&self) -> Option<&'static Type> {
        self.prototype.map(|index| &table().types[index])
    }

    /// The properties a face calls otherwise than the type it faces does,
    /// its bases' too: (that type's name, this one's). None but a type of
    /// Ljós's own table is a face.
    pub fn renamed(&'static self) -> impl Iterator<Item = (&'static str, &'static str)> {
        std::iter::successors(Some(self), |ty| ty.prototype())
            .flat_map(|ty| ty.properties.iter())
            .filter_map(|property| Some((property.was?, property.name)))
    }

    /// The class whose properties, signals and methods are the type's own
    /// too, looked in before what it inherits. None when it has none, or
    /// one that is there for its enums only.
    pub fn member_extension(&self) -> Option<&'static Type> {
        let index = self.extension.filter(|_| !self.extension_is_namespace)?;
        Some(&table().types[index])
    }

    /// The class whose enums are the type's too, of either kind: beside
    /// Qt's table, `Qt.Key_W` is a key of the namespace that extends the
    /// `Qt` singleton, not of the singleton itself.
    pub fn enum_extension(&self) -> Option<&'static Type> {
        Some(&table().types[self.extension?])
    }

    /// Whether Ljós adds a member called `name` to the type or to one it
    /// inherits, where Qt's table describes them: the runtime has it,
    /// though Qt does not.
    pub fn adds(&'static self, name: &str) -> bool {
        // A Qt newer than the runtime's addition has the member itself
        // (`Accessible.showOnScreenAction`, Qt 6.11): then it is Qt's.
        if self.property(name).is_some() || self.signal(name).is_some() || self.has_method(name) {
            return false;
        }
        self.additions().into_iter().any(|ty| {
            ty.property(name).is_some() || ty.signal(name).is_some() || ty.has_method(name)
        })
    }

    /// Where Qt's table describes the type, the types that say what Ljós
    /// adds to it, nearest first: Ljós's own description of the type and
    /// of what it inherits, those Ljós names no type for (the `ItemView` a
    /// `ListView` is) too, each without what that inherits, and of a
    /// style's part Qt's table names but does not describe, the type
    /// Ljós's file builds it on. A member one of them has and the type
    /// lacks is one the runtime adds ([`Type::adds`]), and it holds what
    /// that description says (`font.size` an `int`, `Screen.points` gives
    /// a `real`), so a script that reads it is typed beside Qt's table as
    /// it is without it. Empty for a type of Ljós's own table.
    pub fn additions(&'static self) -> Vec<&'static Type> {
        self.additions_in(table())
    }

    fn additions_in(&'static self, table: &'static Table) -> Vec<&'static Type> {
        let mut found: Vec<&'static Type> = self.added.iter().map(|ty| &**ty).collect();
        if let Some(index) = self.prototype {
            found.extend(table.types[index].additions_in(table));
        }
        if let Some(index) = self.stands_on {
            let base = &table.types[index];
            found.push(base);
            found.extend(base.additions_in(table));
        }
        found
    }

    /// The module Ljós's own table has the type in, where Qt's table
    /// describes it too: `Easing` is in Qt's pseudo-module `QML`, and in
    /// `QtQuick` in Ljós's own. A file that imports that module has this
    /// type by its name, as it was matched by that name.
    pub fn own_module(&'static self) -> Option<&'static str> {
        self.own().map(|own| own.module)
    }

    /// Ljós's own description of the type, where Qt's table describes it.
    fn own(&self) -> Option<&Type> {
        let mut added = self.added.iter();
        added.find(|own| own.name == self.name).map(|own| &**own)
    }

    /// Whether the name of the type is, in Ljós, the one object there is of
    /// it. Qt has an object for the keys of `Easing`, and its table says so;
    /// Ljós has the type itself for them, with either table.
    pub fn is_built_singleton(&self) -> bool {
        self.own().map_or(self.is_singleton, |own| own.is_singleton)
    }

    /// What the type attaches where Ljós attaches anything by its name:
    /// nothing, of a type that attaches in Qt and that Ljós has without
    /// what it attaches.
    pub fn built_attached(&'static self) -> Option<&'static Type> {
        self.built_attached_in(table())
    }

    /// [`built_attached`](Self::built_attached) in `table`, which a test may
    /// write itself.
    fn built_attached_in(&'static self, table: &'static Table) -> Option<&'static Type> {
        if self.own().is_some_and(|own| !own.own_attaches) {
            return None;
        }
        self.attached_in(table)
    }

    /// Whether the type is, or inherits, one of `classes`. The same type has
    /// one class in Qt's table and another in Ljós's own (`QQuickImage`,
    /// `QtQuick.Image`), so whoever asks names both.
    pub fn is_a(&self, classes: &[&str]) -> bool {
        classes.contains(&self.class) || self.prototype().is_some_and(|ty| ty.is_a(classes))
    }

    /// The type this one is as a type, where that is the one it inherits: a
    /// style's `AbstractButton.qml` only sizes the template it is built on,
    /// so what is built on that template (every button) goes where an
    /// `AbstractButton` of the style is wanted. Ljós's to say, of a type of
    /// Qt's table too.
    ///
    /// A `Button` is no `instanceof` it all the same, as in Qt.
    pub fn template(&'static self) -> Option<&'static Type> {
        // Qt 6.11: a file of a style is a type of its own, and a `Button`
        // is refused where the style's `AbstractButton` is wanted.
        self.is_template.then(|| self.prototype()).flatten()
    }

    /// The property an object written inside this one is put in (`data` for
    /// an `Item`).
    pub fn default_property(&'static self) -> Option<&'static str> {
        self.find(false, &|ty| ty.default_property)
    }

    /// The type of `Name.` on another object, for a type that attaches:
    /// `Layout.fillWidth` is a property of `Layout`'s attached type.
    ///
    /// None of it is inherited: `RowLayout` is a `Layout`, and
    /// `RowLayout.fillWidth` is no property. A QML file attaches what the
    /// type it is written on does, as a style's `ScrollBar` has to.
    pub fn attached(&'static self) -> Option<&'static Type> {
        self.attached_in(table())
    }

    fn attached_in(&'static self, table: &'static Table) -> Option<&'static Type> {
        if let Some(index) = self.attached {
            return Some(&table.types[index]);
        }
        self.qml_file?;
        table.types[self.prototype?].attached_in(table)
    }

    /// Whether `Name.member` is of what the type attaches. A `PathView`
    /// attaches whatever its path names too: `PathView.iconScale`.
    pub fn attaches(&'static self, member: &str) -> bool {
        self.attached().is_some_and(|attached| {
            attached.property(member).is_some()
                || attached.signal(member).is_some()
                || attached.has_method(member)
                || (attached.class == "QQuickPathViewAttached"
                    && member.starts_with(|c: char| c.is_ascii_lowercase()))
        })
    }

    pub fn property(&'static self, name: &str) -> Option<&'static Property> {
        self.property_in(table(), name)
    }

    /// [`property`](Self::property) in `table`, which a test may write
    /// itself.
    fn property_in(&'static self, table: &'static Table, name: &str) -> Option<&'static Property> {
        let found = self.find_in(table, false, &|ty| {
            ty.properties.iter().find(|property| property.name == name)
        })?;
        Some(self.narrowed(table, found).unwrap_or(found))
    }

    /// What Ljós's own table says of the property `name` of the type, also
    /// where Qt's describes both. The two differ in more than names: Qt's
    /// has a value in `easing` and in a button's `icon`, where the runtime
    /// has an object, and has `currentItem`, which may hold none, as final.
    /// None for a property Ljós's own table does not have.
    pub fn built_property(&'static self, name: &str) -> Option<&'static Property> {
        if !has_qt_table() {
            return self.property(name);
        }
        std::iter::successors(Some(self), |ty| ty.prototype())
            .filter(|ty| ty.is_own)
            .chain(self.additions())
            .find_map(|ty| ty.properties.iter().find(|property| property.name == name))
    }

    /// Where Qt's table declares an object property once on a base and
    /// Ljós's own description of a type between this one and that base
    /// says it again with a class built on Qt's (every sensor's `reading`
    /// is a `SensorReading` to Qt's table, an `Accelerometer`'s is an
    /// `AccelerometerReading` to Ljós's), the narrower one: the runtime
    /// puts that there, and Qt's documentation says so too. Qt's table
    /// still decides what the property is everywhere else.
    fn narrowed(
        &'static self,
        table: &'static Table,
        found: &Property,
    ) -> Option<&'static Property> {
        let base = table.classes.get(found.type_name)?;
        let inherits = |mut index: usize| loop {
            if index == *base {
                return true;
            }
            match table.types[index].prototype {
                Some(next) => index = next,
                None => return false,
            }
        };
        let mut ty = self;
        // Only the types below the one Qt's table declares it on.
        while !ty.properties.iter().any(|p| std::ptr::eq(p, found)) {
            let said = ty.added.iter().find_map(|own| {
                own.properties.iter().find(|p| {
                    p.name == found.name
                        && p.type_name != found.type_name
                        && p.is_list == found.is_list
                        && table
                            .classes
                            .get(p.type_name)
                            .is_some_and(|at| inherits(*at))
                })
            });
            if let Some(said) = said {
                return Some(said);
            }
            ty = &table.types[ty.prototype?];
        }
        None
    }

    /// Whether the property `name` is `final` in this type: it is where it
    /// is declared, unless a type between that one and this one unseals
    /// what it inherits.
    pub fn is_final_property(&'static self, name: &str) -> bool {
        let Some(property) = self.property(name).filter(|p| p.is_final) else {
            return false;
        };
        for ty in std::iter::successors(Some(self), |ty| ty.prototype()) {
            if ty.properties.iter().any(|p| std::ptr::eq(p, property)) {
                return true;
            }
            if ty.unseals_base {
                return false;
            }
        }
        true
    }

    /// The signal `name`, which `onName` handles. A property's change signal
    /// is one of these.
    pub fn signal(&'static self, name: &str) -> Option<&'static Signal> {
        self.find(false, &|ty| {
            ty.signals.iter().find(|signal| signal.name == name)
        })
    }

    pub fn has_method(&'static self, name: &str) -> bool {
        self.find(false, &|ty| ty.methods.contains(&name).then_some(()))
            .is_some()
    }

    /// Whether what a script holds by this type has the method `name` as
    /// every object has it ([`on_every_object`]), no type listing it. A value
    /// and a name that stands for enums alone have no [`DESTROY`], and nor
    /// has Ljós's `Qt`, an object of the script's and not one of QML's.
    pub fn has_unlisted_method(&'static self, name: &str) -> bool {
        OBJECT_METHODS.contains(&name)
            || (name == DESTROY
                && self.class != "QtQml.Qt"
                && self.find(false, &|ty| ty.is_value.then_some(())).is_none()
                && (self.is_creatable
                    || self.is_singleton
                    || self.prototype.is_some()
                    || self.attached.is_some()
                    || !self.properties.is_empty()
                    || !self.signals.is_empty()
                    || !self.methods.is_empty()))
    }

    /// What the method `name` gives, as the table writes a type (`real`),
    /// when it says: from the nearest type that has a method of that name.
    pub fn method_returns(&'static self, name: &str) -> Option<&'static str> {
        self.method_returns_in(table(), name)
    }

    fn method_returns_in(&'static self, table: &'static Table, name: &str) -> Option<&'static str> {
        self.find_in(table, false, &|ty| {
            ty.methods.contains(&name).then(|| {
                ty.method_returns
                    .iter()
                    .find_map(|(method, returns)| (*method == name).then_some(*returns))
            })
        })
        .flatten()
    }

    /// The enum key `Type.key` names: `Text.Raised`, `Qt.AlignLeft`.
    pub fn enum_value(&'static self, key: &str) -> Option<EnumValue> {
        self.enum_value_in(table(), None, key)
    }

    /// The key `Type.scope.key` names: the key of the enum called `scope`
    /// (or the flags made of it), where several enums of the type have a
    /// key of that name (`NetworkInformation.TransportMedium.Unknown`).
    pub fn scoped_enum_value(&'static self, scope: &str, key: &str) -> Option<EnumValue> {
        self.enum_value_in(table(), Some(scope), key)
    }

    fn enum_value_in(
        &'static self,
        table: &'static Table,
        scope: Option<&str>,
        key: &str,
    ) -> Option<EnumValue> {
        let get = |ty: &'static Type| {
            ty.enums
                .iter()
                .filter(|e| scope.is_none_or(|scope| e.is_called(scope)))
                .find_map(|enumeration| {
                    let (key, number) = enumeration.keys.iter().find(|(known, _)| *known == key)?;
                    Some(EnumValue {
                        enumeration,
                        key,
                        number: *number,
                    })
                })
        };
        self.find_in(table, true, &get)
            .or_else(|| self.additions_in(table).into_iter().find_map(get))
    }

    /// The number of the key `Type.key`, or `Type.scope.key`, names, when
    /// Ljós has the key.
    ///
    /// Qt's table names an enum's keys without their numbers. The number is
    /// then the one Ljós's own description of the type, or of what that is
    /// built on, has for the same question, which is the answer of a build
    /// without Qt's table. What the two call the enum is not asked where the
    /// file does not say it: Qt has `Binding.RestoreNone` in another enum
    /// than Ljós, and `Qt.Key_W` in one Ljós has no name for.
    pub fn enum_number(&'static self, scope: Option<&str>, key: &str) -> Option<i64> {
        self.enum_number_in(table(), scope, key)
    }

    fn enum_number_in(
        &'static self,
        table: &'static Table,
        scope: Option<&str>,
        key: &str,
    ) -> Option<i64> {
        let found = self.enum_value_in(table, scope, key)?;
        let asked = |e: &&Enum| {
            let names = [scope, Some(found.enumeration.name), found.enumeration.alias];
            scope.is_none() || names.into_iter().flatten().any(|name| e.is_called(name))
        };
        found.number.or_else(|| {
            self.additions_in(table).into_iter().find_map(|own| {
                let mut enums = own.enums.iter().filter(asked);
                let of = enums.find_map(|e| e.keys.iter().find(|(known, _)| *known == key));
                of.and_then(|(_, number)| *number)
            })
        })
    }

    /// Whether a property declared with the enum `name` of the type holds
    /// several of its keys at once: `Alignment`, not `AlignmentFlag` or
    /// `Orientation`. None when the type has no enum of that name.
    pub fn enum_is_flags(&'static self, name: &str) -> Option<bool> {
        self.find_enum(&|ty| {
            let own = |enumeration: &&Enum| enumeration.name == name;
            // The name of one key's enum is what the flags are made of.
            let of_flags = |enumeration: &&Enum| enumeration.alias == Some(name);
            ty.enums
                .iter()
                .find(own)
                .map(|enumeration| enumeration.is_flag)
                .or_else(|| ty.enums.iter().find(of_flags).map(|_| false))
        })
    }

    /// The keys of the enum `name` of the type, its extension or what it
    /// inherits, in the order declared: those of the enum a flags name
    /// (`Alignment`) is made of, too. Where Qt's table has the enum and
    /// Ljós adds keys to it (`Accessible.Banner` to `Role`), Qt's come
    /// first and the added ones after, so a match over them is whole.
    pub fn enum_keys(&'static self, name: &str) -> Option<Vec<&'static str>> {
        let keys_of = |ty: &'static Type| {
            ty.enums
                .iter()
                .find(|enumeration| enumeration.name == name)
                .or_else(|| {
                    ty.enums
                        .iter()
                        .find(|enumeration| enumeration.alias == Some(name))
                })
                .map(|enumeration| enumeration.keys.iter().map(|(key, _)| *key))
        };
        let added = self.additions().into_iter().find_map(keys_of);
        let Some(qt) = self.find(true, &keys_of) else {
            return added.map(Iterator::collect);
        };
        let mut keys: Vec<&'static str> = qt.collect();
        for key in added.into_iter().flatten() {
            if !keys.contains(&key) {
                keys.push(key);
            }
        }
        Some(keys)
    }

    /// [`find`](Self::find) for an enum: where Qt's table describes the
    /// type, an enum or key only Ljós's own description has is one the
    /// runtime adds (`Accessible.Banner`, `Locale.Format`), as a member is
    /// ([`Type::adds`]). Qt's comes first: a Qt newer than the addition
    /// has it itself.
    fn find_enum<T>(&'static self, get: &impl Fn(&'static Type) -> Option<T>) -> Option<T> {
        self.find(true, get)
            .or_else(|| self.additions().into_iter().find_map(get))
    }

    /// Whether the type, or one it inherits, has an enum called `name`, or
    /// a flags name made of one, that only Ljós's own description of it
    /// has.
    pub fn adds_enum(&'static self, name: &str) -> bool {
        let declares = |ty: &Type| ty.enums.iter().any(|e| e.is_called(name));
        self.find(true, &|ty| declares(ty).then_some(())).is_none()
            && self.additions().into_iter().any(declares)
    }

    /// The first thing `get` finds in the type, its extension or what it
    /// inherits, in the order QML looks.
    fn find<T>(&'static self, enums: bool, get: &impl Fn(&'static Type) -> Option<T>) -> Option<T> {
        self.find_in(table(), enums, get)
    }

    /// [`find`](Self::find) in `table`, which a test may write itself.
    fn find_in<T>(
        &'static self,
        table: &'static Table,
        enums: bool,
        get: &impl Fn(&'static Type) -> Option<T>,
    ) -> Option<T> {
        let extension = || {
            let extension = &table.types[self.extension?];
            (enums || !self.extension_is_namespace).then(|| extension.find_in(table, enums, get))?
        };
        let prototype = || Some(&table.types[self.prototype?]);
        get(self)
            .or_else(extension)
            .or_else(|| prototype()?.find_in(table, enums, get))
    }
}

#[derive(Debug)]
pub struct Property {
    pub name: &'static str,
    /// The class of the value (`QColor`, `double`, `QQuickItem`), or the name
    /// of an enum: of the class that has the property (`TransformOrigin`) or
    /// of another (`Qt::Alignment`). In a QML file's `property alias`,
    /// `alias`.
    pub type_name: &'static str,
    pub is_list: bool,
    /// The property cannot be assigned. Its value can still be written into
    /// when it is an object or a list: `anchors.fill`, `border.color` and
    /// `children` are all read-only.
    pub is_readonly: bool,
    /// The value is an object, not a value type.
    pub is_pointer: bool,
    /// A `required property`: whoever makes the object has to set it.
    pub is_required: bool,
    /// Assigning `undefined` takes the property back to the state it had
    /// before anything gave it a value. False in a table written before
    /// this was recorded.
    pub has_reset: bool,
    /// The value is a `Component`: what is written there is a template that
    /// is instantiated later (a `delegate`), not an object that exists.
    pub is_component: bool,
    /// What is written there is run when its time comes and is worth nothing
    /// until then: the `script` of a `ScriptAction`.
    pub is_script: bool,
    /// No type deriving from the one that has it may declare a member of
    /// its name: Qt refuses to make such a type. False in a table written
    /// before this was recorded.
    pub is_final: bool,
    /// Of a property of a face, what the type it faces calls it: `wrap` of
    /// `Ljos.Ui`'s `Text` was `wrapMode`. Only Ljós's own table has faces.
    pub was: Option<&'static str>,
}

impl Property {
    /// The type of the value, which is where `font.bold` and `anchors.fill`
    /// go on. None for an enum.
    pub fn value_type(&self) -> Option<&'static Type> {
        let table = table();
        table
            .classes
            .get(self.type_name)
            .map(|index| &table.types[*index])
    }
}

#[derive(Debug)]
pub struct Signal {
    pub name: &'static str,
    /// What a handler may call the arguments without declaring them. Empty
    /// for an argument Qt gives no name.
    pub parameters: Vec<&'static str>,
    /// Each argument's type, beside `parameters`; empty where the table has
    /// none. In Qt's table it is the C++ name (`QQuickMouseEvent`), in
    /// Ljós's own the QML name (`real`).
    pub parameter_types: Vec<&'static str>,
}

#[derive(Debug)]
pub struct Enum {
    pub name: &'static str,
    /// The name properties are declared with when it is not the enum's:
    /// `Flags` is the alias of `Flag`.
    pub alias: Option<&'static str>,
    /// The keys are bits to combine.
    pub is_flag: bool,
    /// In the order declared, which is not their value. The number is there
    /// only when Qt's description gives it, and Qt 6's never does.
    pub keys: Vec<(&'static str, Option<i64>)>,
}

impl Enum {
    /// Whether `name` is the enum's, or that of the flags made of it.
    fn is_called(&self, name: &str) -> bool {
        self.name == name || self.alias == Some(name)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct EnumValue {
    pub enumeration: &'static Enum,
    pub key: &'static str,
    pub number: Option<i64>,
}

/// The value types a script of Qt's QML can name, those of `QtQml`.
const QML_VALUE_TYPES: &[&str] = &[
    "bool", "date", "double", "int", "point", "real", "rect", "regexp", "size", "string", "url",
    "var", "variant",
];

/// What `QtQuick` has beside [`QML_VALUE_TYPES`].
const QUICK_VALUE_TYPES: &[&str] = &[
    "color",
    "font",
    "matrix4x4",
    "quaternion",
    "vector2d",
    "vector3d",
    "vector4d",
];

/// Whether `module`, one of Qt's, gives a script the value type `name`.
pub fn has_value_type(module: &str, name: &str) -> bool {
    match module {
        "QtQml" => QML_VALUE_TYPES.contains(&name),
        "QtQuick" | "QtQuick.Window" => {
            QML_VALUE_TYPES.contains(&name) || QUICK_VALUE_TYPES.contains(&name)
        }
        _ => false,
    }
}

/// Whether some module of the table has a type called `name`.
pub fn is_type_name(name: &str) -> bool {
    static NAMES: OnceLock<HashSet<&'static str>> = OnceLock::new();
    NAMES
        .get_or_init(|| {
            let modules = table().modules.values();
            modules
                .flat_map(|module| module.exports.keys().copied())
                .collect()
        })
        .contains(name)
}

/// Whether `name` is the name (or the alias, what properties are declared
/// with) of an enum of some type of the table: a property whose type is
/// named `name` then holds one of that enum's keys.
pub fn is_enum_name(name: &str) -> bool {
    static NAMES: OnceLock<HashSet<&'static str>> = OnceLock::new();
    NAMES
        .get_or_init(|| {
            let names = |enumeration: &'static Enum| {
                std::iter::once(enumeration.name).chain(enumeration.alias)
            };
            table()
                .types
                .iter()
                .flat_map(|ty| ty.enums.iter().flat_map(names))
                .collect()
        })
        .contains(name)
}

/// Whether some type of the table has a member called `name`: a name that
/// is most likely that member wherever it is written.
pub fn is_member_name(name: &str) -> bool {
    static NAMES: OnceLock<HashSet<&'static str>> = OnceLock::new();
    NAMES
        .get_or_init(|| {
            let mut names = HashSet::new();
            for ty in &table().types {
                names.extend(ty.properties.iter().map(|property| property.name));
                names.extend(ty.signals.iter().map(|signal| signal.name));
                names.extend(ty.methods.iter().copied());
            }
            names
        })
        .contains(name)
}

#[derive(Default)]
struct Table {
    modules: HashMap<&'static str, Module>,
    types: Vec<Type>,
    /// A type's index by its class.
    classes: HashMap<&'static str, usize>,
}

impl Table {
    /// Gives back the room the lists grew while they were read: the table
    /// lives as long as the program, and that room was about half of it.
    fn shrink(&mut self) {
        for ty in &mut self.types {
            ty.shrink();
        }
        for module in self.modules.values_mut() {
            module.imports.shrink_to_fit();
            module.exports.shrink_to_fit();
        }
        self.types.shrink_to_fit();
        self.classes.shrink_to_fit();
        self.modules.shrink_to_fit();
    }

    /// The type `name` is in a file that imports the module `uri`, by its
    /// index: one of the module's own or of a module that comes with it.
    fn type_named(&self, uri: &str, name: &str, seen: &mut Vec<&'static str>) -> Option<usize> {
        let module = self.modules.get(uri)?;
        if seen.contains(&module.uri) {
            return None;
        }
        seen.push(module.uri);
        if let Some(index) = module.exports.get(name) {
            return Some(*index);
        }
        module
            .followed()
            .find_map(|import| self.type_named(import.module, name, seen))
    }

    /// The names of the module `uri`'s types and of those that come with
    /// it, which is what [`type_named`](Self::type_named) looks through.
    fn names_of(
        &self,
        uri: &str,
        names: &mut std::collections::BTreeSet<&'static str>,
        seen: &mut Vec<&'static str>,
    ) {
        let Some(module) = self.modules.get(uri) else {
            return;
        };
        if seen.contains(&module.uri) {
            return;
        }
        seen.push(module.uri);
        names.extend(module.exports.keys());
        for import in module.followed() {
            self.names_of(import.module, names, seen);
        }
    }

    /// [`built_names`] in this table.
    fn built_names(&self, uri: &str) -> std::collections::BTreeSet<&'static str> {
        let mut names = std::collections::BTreeSet::new();
        self.names_listed(uri, &mut names, &mut Vec::new());
        names
    }

    fn names_listed(
        &self,
        uri: &str,
        names: &mut std::collections::BTreeSet<&'static str>,
        seen: &mut Vec<&'static str>,
    ) {
        let Some(module) = self.modules.get(uri) else {
            return;
        };
        if seen.contains(&module.uri) {
            return;
        }
        seen.push(module.uri);
        match &module.listed {
            Some(listed) => names.extend(&listed.names),
            None if module.is_own => names.extend(module.exports.keys()),
            None => {}
        }
        for import in module.followed_here() {
            self.names_listed(import.module, names, seen);
        }
    }

    /// The type a description means by `Module.Name`: what `Name` is in a
    /// file that imports `Module`.
    fn type_meant(&self, named: &str) -> Option<usize> {
        let (uri, name) = named.rsplit_once('.')?;
        self.type_named(uri, name, &mut Vec::new())
    }
}

fn table() -> &'static Table {
    static TABLE: OnceLock<Table> = OnceLock::new();
    TABLE.get_or_init(|| read(TEXT, OWN))
}

/// Every module Ljós implements, in the table's format. Committed, and
/// nothing in it comes from Qt: it is what Ljós's native types and the QML
/// files of its style declare, kept so by
/// `crates/ljos_cli/tests/it/own_types.rs` (see the crate's documentation).
const OWN: &str = include_str!("ljos.txt");

/// Ljós's own description of its types, as committed, whatever Qt's table
/// says of the same modules. [`module`] and the lookups answer from Qt's
/// description where there is one, so a tool that asks what *Ljós* has
/// (`ljos check --port`, `api_status`) reads this text itself.
pub fn own_text() -> &'static str {
    OWN
}

/// The classes of the types the front end knows by what they are, in each
/// table: Qt's class, and the one of Ljós's own description.
pub mod class {
    pub const COMPONENT: [&str; 2] = ["QQmlComponent", "QtQml.Component"];
    pub const CONNECTIONS: [&str; 2] = ["QQmlConnections", "QtQml.Connections"];
    pub const PROPERTY_CHANGES: [&str; 2] = ["QQuickPropertyChanges", "QtQuick.PropertyChanges"];
    pub const ANCHOR_CHANGES: [&str; 2] = ["QQuickAnchorChanges", "QtQuick.AnchorChanges"];
    pub const LIST_ELEMENT: [&str; 2] = ["QQmlListElement", "QtQml.Models.ListElement"];
    pub const STRING: [&str; 2] = ["QString", "QtQml.string"];
    pub const URL: [&str; 2] = ["QUrl", "QtQml.url"];
}

/// Reads Qt's table, then of Ljós's own the modules Qt's does not describe
/// (see "Which one is read" in the crate's documentation).
fn read(qt: &'static str, own: &'static str) -> Table {
    let mut table = Table::default();
    // Classes are named before they are described, so what refers to one is
    // looked up once all are read.
    let mut exports = Vec::new();
    let mut links = Vec::new();
    // What is `named` is a QML name, which only the exports can turn into
    // a class: the properties to look up once those are read.
    let mut named = Vec::new();
    let mut module = "";
    // A module of the own table that Qt's has described already is passed
    // over, with everything in it but the names of what its types have:
    // what the runtime adds to Qt's types.
    let mut passed_over = false;
    let mut over = PassedOver::default();
    // The classes of a passed-over module that Qt's module has no name for
    // (`BackdropEffect` in `QtQuick.Effects`), and whether the type being
    // read is one: such a type is read as it is, beside Qt's.
    let mut kept = HashSet::new();
    let mut keeping = false;
    let mut qt_exported = false;

    let lines = |text: &'static str, is_own| text.lines().map(move |line| (line, is_own));
    for (line, is_own) in lines(qt, false).chain(lines(own, true)) {
        if is_own && !qt_exported {
            // Whether Qt's module has a name is asked of its exports and
            // imports, so those are in before the own table is read.
            qt_exported = true;
            export(&mut table, std::mem::take(&mut exports), &[]);
        }
        let depth = line.len() - line.trim_start_matches('\t').len();
        let mut words = line.split_ascii_whitespace();
        let mut word = || words.next().unwrap_or("");
        match (depth, word()) {
            (0, "module") => {
                module = word();
                passed_over = is_own && table.modules.contains_key(module);
                if passed_over {
                    over.modules.push(module);
                    let qt = table.modules.get_mut(module).expect("a module");
                    qt.listed = Some(Listed::default());
                    continue;
                }
                let empty = Module {
                    uri: module,
                    imports: Vec::new(),
                    is_own,
                    exports: HashMap::new(),
                    listed: None,
                };
                table.modules.insert(module, empty);
            }
            (0, _) => {}
            (1, "import") if passed_over => {
                let import = read_import(words);
                listed(&mut table, module).imports.push(import);
            }
            (1, "type") if passed_over => {
                let (class, name) = (word(), word());
                keeping = kept.contains(class);
                if keeping {
                    table.classes.insert(class, table.types.len());
                    table.types.push(new_type(class, name, true, module));
                    continue;
                }
                over.classes.insert(class, over.types.len());
                over.types.push(OverType {
                    ty: new_type(class, name, true, module),
                    attached: None,
                    prototype: None,
                });
            }
            (1, name) if passed_over => {
                let class = word();
                listed(&mut table, module).names.push(name);
                if table.type_named(module, name, &mut Vec::new()).is_none() {
                    kept.insert(class);
                    exports.push((module, name, class));
                } else {
                    over.exports.push((module, name, class));
                }
            }
            (_, member) if passed_over && !keeping => {
                let Some(at) = over.types.len().checked_sub(1) else {
                    continue;
                };
                let ty = &mut over.types[at];
                match member {
                    "attached" => ty.attached = Some(word()),
                    "prototype" => ty.prototype = Some((word(), word() == "named")),
                    "is" => {
                        for flag in words {
                            ty.ty.is_template |= flag == "template";
                            ty.ty.is_singleton |= flag == "singleton";
                        }
                    }
                    _ => {
                        if read_member(&mut ty.ty, member, words) {
                            over.named.push((at, ty.ty.properties.len() - 1));
                        }
                    }
                }
            }
            (1, "import") => {
                let import = read_import(words);
                table
                    .modules
                    .get_mut(module)
                    .expect("a module")
                    .imports
                    .push(import);
            }
            (1, "type") => {
                let (class, name) = (word(), word());
                table.classes.insert(class, table.types.len());
                table.types.push(new_type(class, name, is_own, module));
            }
            (1, name) => exports.push((module, name, word())),
            (_, member) => {
                let index = table.types.len() - 1;
                let ty = &mut table.types[index];
                match member {
                    "prototype" | "attached" => {
                        let to = word();
                        links.push((index, member, to, word() == "named"));
                    }
                    "extension" => {
                        links.push((index, member, word(), false));
                        ty.extension_is_namespace = word() == "namespace";
                    }
                    "default" => ty.default_property = Some(word()),
                    "is" => {
                        for flag in words {
                            if flag == "unsealed" {
                                ty.unseals_base = true;
                                continue;
                            }
                            if flag == "template" {
                                ty.is_template = true;
                                continue;
                            }
                            match flag {
                                "singleton" => ty.is_singleton = true,
                                "value" => ty.is_value = true,
                                "parser" => ty.has_custom_parser = true,
                                _ => {}
                            }
                            // Only `parser` leaves a type one to instantiate.
                            ty.is_creatable &= flag == "parser";
                        }
                    }
                    _ => {
                        if read_member(ty, member, words) {
                            named.push((index, ty.properties.len() - 1));
                        }
                    }
                }
            }
        }
    }

    export(&mut table, exports, &over.modules);
    for (index, at) in named {
        let meant = table.type_meant(table.types[index].properties[at].type_name);
        // A name nothing has stays as it is written: a value of no known
        // type, as a class the table does not describe is.
        if let Some(class) = meant.map(|index| table.types[index].class) {
            let property = &mut table.types[index].properties[at];
            property.type_name = class;
            property.is_component = class::COMPONENT.contains(&class);
        }
    }
    for (index, link, class, named) in links {
        let to = if named {
            table.type_meant(class)
        } else {
            table.classes.get(class).copied()
        };
        let ty = &mut table.types[index];
        match link {
            "prototype" => ty.prototype = to,
            "extension" => ty.extension = to,
            _ => ty.attached = to,
        }
    }
    // What a passed-over type's property holds is named as the other
    // properties are, and is Qt's type of that name (`QtQml.int` is `int`).
    // Where that name is a type of Ljós's own too (`metaData` holds
    // `QtMultimedia.MediaMetaData`, which Qt's table has as well), the own
    // description is kept by the Qt class it now names, so the group below
    // still finds what the runtime says of the value.
    // Two own names can mean one Qt class (a type re-exported under another
    // module's name), so the class is not 1:1 with an own type by
    // construction: a class two different own types claim keeps neither
    // (`None`), rather than whichever came first.
    let mut own_of_class: HashMap<&'static str, Option<usize>> = HashMap::new();
    for (at, property) in std::mem::take(&mut over.named) {
        let written = over.types[at].ty.properties[property].type_name;
        let meant = table.type_meant(written);
        if let Some(class) = meant.map(|index| table.types[index].class) {
            if let Some(&own) = over.classes.get(written) {
                own_of_class
                    .entry(class)
                    .and_modify(|kept| {
                        if *kept != Some(own) {
                            *kept = None;
                        }
                    })
                    .or_insert(Some(own));
            }
            let property = &mut over.types[at].ty.properties[property];
            property.type_name = class;
            property.is_component = class::COMPONENT.contains(&class);
        }
    }
    let brought = over.brought(&table);
    over.exports.extend(brought);
    for at in 0..over.types.len() {
        over.types[at].ty.own_attaches = over.attaches(&table, at);
    }
    let bases = over.unnamed_bases();
    let (described, over_links): (Vec<Arc<Type>>, Vec<_>) = over
        .types
        .into_iter()
        .map(|mut over| {
            over.ty.shrink();
            (Arc::new(over.ty), (over.attached, over.prototype))
        })
        .unzip();
    let add = |ty: &mut Type, own: usize| {
        if !ty
            .added
            .iter()
            .any(|added| Arc::ptr_eq(added, &described[own]))
        {
            ty.added.push(Arc::clone(&described[own]));
        }
    };
    for uri in &over.modules {
        let Some(module) = table.modules.get(uri) else {
            continue;
        };
        let listed = |name: &str| over.exports.iter().any(|(m, n, _)| m == uri && *n == name);
        let unlisted: Vec<usize> = module
            .exports
            .iter()
            .filter(|(name, index)| {
                let ty = &table.types[**index];
                ty.qml_file.is_some() && ty.prototype.is_none() && !listed(name)
            })
            .map(|(_, index)| *index)
            .collect();
        for index in unlisted {
            table.types[index].is_unlisted = true;
        }
    }
    for (module, name, class) in over.exports {
        let Some(index) = table.type_named(module, name, &mut Vec::new()) else {
            continue;
        };
        table.types[index].is_built = true;
        let Some(own) = over.classes.get(class) else {
            continue;
        };
        table.types[index].is_template |= described[*own].is_template;
        let (attached, prototype) = over_links[*own];
        for own in std::iter::once(own).chain(&bases[*own]) {
            add(&mut table.types[index], *own);
        }
        if table.types[index].qml_file.is_some() && table.types[index].prototype.is_none() {
            let base = prototype.and_then(|(class, named)| {
                if named {
                    table.type_meant(class)
                } else {
                    table.classes.get(class).copied()
                }
            });
            table.types[index].stands_on = base;
        }
        // What one attaches is the same type of the other: `Accessible.`.
        let attached = attached.and_then(|class| over.classes.get(class));
        if let (Some(own), Some(to)) = (attached, table.types[index].attached) {
            for own in std::iter::once(own).chain(&bases[*own]) {
                add(&mut table.types[to], *own);
            }
        }
    }
    // A group property holds a value Qt's table names otherwise than Ljós's
    // own does (`border` holds Qt's `QQuickPen`, Ljós's
    // `QtQuick.RectangleBorder`): what that value is described as is what
    // the runtime adds to Qt's class (`border.dash`). A group in a group
    // is followed on.
    let mut queue: Vec<usize> = (0..table.types.len())
        .filter(|index| !table.types[*index].added.is_empty())
        .collect();
    while let Some(index) = queue.pop() {
        let mut groups = Vec::new();
        for own in &table.types[index].added {
            for property in &own.properties {
                let own = over.classes.get(property.type_name);
                let of = own
                    .copied()
                    .or_else(|| own_of_class.get(property.type_name).copied().flatten());
                let Some(of) = of else {
                    continue;
                };
                let Some(to) = held_class(&table, index, property.name) else {
                    continue;
                };
                // The own name came to mean a Qt class: only where Qt holds
                // that value is its description the held one's.
                if own.is_none() && !holds_what_is_meant(&table, property.type_name, to) {
                    continue;
                }
                groups.push((to, of));
            }
        }
        for (to, of) in groups {
            let known = table.types[to]
                .added
                .iter()
                .any(|added| Arc::ptr_eq(added, &described[of]));
            if !known {
                add(&mut table.types[to], of);
                queue.push(to);
            }
        }
    }
    table.shrink();
    table
}

/// What Ljós's own table lists of the module `uri`, which Qt's describes.
fn listed<'t>(table: &'t mut Table, uri: &str) -> &'t mut Listed {
    let module = table.modules.get_mut(uri).expect("a module");
    module.listed.get_or_insert_default()
}

/// The rest of an `import` line.
fn read_import(mut words: std::str::SplitAsciiWhitespace<'static>) -> Import {
    let mut word = || words.next().unwrap_or("");
    Import {
        module: word(),
        kind: match word() {
            "default" => ImportKind::Default,
            "optional" => ImportKind::Optional,
            _ => ImportKind::Always,
        },
    }
}

/// Puts each `(module, name, class)` in its module's exports.
/// `passed_over` are the own table's modules Qt's describes.
fn export(
    table: &mut Table,
    exports: Vec<(&'static str, &'static str, &'static str)>,
    passed_over: &[&'static str],
) {
    for (module, name, class) in exports {
        // An own module may export a type of another own module that Qt's
        // table describes (`Ljos.Ui`'s `Item` is `QtQuick.Item`). That
        // module was passed over, so its class is not there: the export is
        // what the name means in a file that imports that module, as a
        // `named` type is, which beside Qt's table is Qt's `QQuickItem`.
        let index = table.classes.get(class).copied().or_else(|| {
            let (of, _) = class.rsplit_once('.')?;
            let own = table.modules.get(module).is_some_and(|m| m.is_own);
            if !(own && passed_over.contains(&of)) {
                return None;
            }
            table.type_meant(class)
        });
        if let Some(index) = index {
            table
                .modules
                .get_mut(module)
                .expect("a module")
                .exports
                .insert(name, index);
        }
    }
}

/// The class of what the property `name` of the type at `index` holds, as
/// [`Type::property`] finds it, while `table` is still being read.
fn held_class(table: &Table, index: usize, name: &str) -> Option<usize> {
    let mut at = Some(index);
    // The chains are short; a bound keeps a table that loops from hanging.
    for _ in 0..64 {
        let ty = &table.types[at?];
        if let Some(property) = ty.properties.iter().find(|p| p.name == name) {
            return table.classes.get(property.type_name).copied();
        }
        let extension = ty.extension.filter(|_| !ty.extension_is_namespace);
        if let Some(found) = extension.and_then(|extension| held_class(table, extension, name)) {
            return Some(found);
        }
        at = ty.prototype;
    }
    None
}

/// Whether Qt's class `held` is the value of the Qt class `meant`: that
/// class, or a value type it stands on (Qt exports `MediaMetaData` as a
/// namespace over the value `QMediaMetaData` a property holds). An object
/// held by a base it stands on (`GrabGestureEvent.touchPoints` is a list of
/// `QObject`) may be any object of that base, so what one of them is
/// described as is not the base's: `QObject` would give every object a
/// touch point's `x` and `pressed`.
fn holds_what_is_meant(table: &Table, meant: &str, held: usize) -> bool {
    let start = table.classes.get(meant).copied();
    let mut at = start;
    // The chains are short; a bound keeps a table that loops from hanging.
    for _ in 0..64 {
        let Some(index) = at else {
            return false;
        };
        if index == held {
            return Some(index) == start || table.types[index].is_value;
        }
        at = table.types[index].prototype;
    }
    false
}

/// A type of a passed-over module.
struct OverType {
    /// Its members, as Ljós's own table describes them.
    ty: Type,
    /// The class it attaches.
    attached: Option<&'static str>,
    /// The class it is built on, and whether that is a QML name.
    prototype: Option<(&'static str, bool)>,
}

/// What a module of Ljós's own table that Qt's describes has.
#[derive(Default)]
struct PassedOver {
    types: Vec<OverType>,
    classes: HashMap<&'static str, usize>,
    /// The module, the name and the class.
    exports: Vec<(&'static str, &'static str, &'static str)>,
    /// The modules passed over.
    modules: Vec<&'static str>,
    /// The properties of `types` whose type is `named`: the type and the
    /// property, by index.
    named: Vec<(usize, usize)>,
}

impl PassedOver {
    /// The types Ljós's own table has in a passed-over module only by an
    /// import of it, where Qt's module exports one of its own: Qt's
    /// Universal has a `BusyIndicator.qml`, and Ljós's gives Basic's. They
    /// are what Ljós builds for those names, as the ones the module lists.
    fn brought(&self, table: &Table) -> Vec<(&'static str, &'static str, &'static str)> {
        let mut classes = HashMap::new();
        for (module, name, class) in &self.exports {
            classes.insert((*module, *name), *class);
        }
        let mut brought = Vec::new();
        for uri in &self.modules {
            let module = &table.modules[uri];
            for (name, index) in &module.exports {
                if table.types[*index].is_own || classes.contains_key(&(*uri, *name)) {
                    continue;
                }
                let mut seen = vec![*uri];
                let class = module
                    .followed_here()
                    .find_map(|import| own_class(table, &classes, import.module, name, &mut seen));
                brought.extend(class.map(|class| (*uri, *name, class)));
            }
        }
        brought
    }

    /// Of each type, the ones it is built on that no module gives a name:
    /// `ListView` is an `ItemView`, a name Qt's table has and Ljós's does
    /// not give. Nothing else says what `ListView` has from there, so it is
    /// described with the type, up to one that has a name and is described
    /// as itself.
    fn unnamed_bases(&self) -> Vec<Vec<usize>> {
        let named: HashSet<_> = self.exports.iter().map(|(_, _, class)| *class).collect();
        let base = |at: &usize| {
            let (class, _) = self.types[*at].prototype?;
            let base = *self.classes.get(class)?;
            (!named.contains(class)).then_some(base)
        };
        (0..self.types.len())
            // The chains are short; a bound keeps a table that loops from hanging.
            .map(|at| std::iter::successors(base(&at), base).take(64).collect())
            .collect()
    }

    /// Whether the type at `at` attaches anything ([`Type::attached`]).
    fn attaches(&self, table: &Table, at: usize) -> bool {
        let mut at = at;
        // The chains are short; a bound keeps a table that loops from hanging.
        for _ in 0..64 {
            let over = &self.types[at];
            if over.attached.is_some() {
                return true;
            }
            let Some((class, named)) = over.prototype.filter(|_| over.ty.qml_file.is_some()) else {
                return false;
            };
            let Some(base) = self.classes.get(class) else {
                // One read as it is, beside Qt's.
                let mut base = if named {
                    table.type_meant(class)
                } else {
                    table.classes.get(class).copied()
                };
                for _ in 0..64 {
                    let Some(ty) = base.map(|index| &table.types[index]) else {
                        return false;
                    };
                    if ty.attached.is_some() || ty.qml_file.is_none() {
                        return ty.attached.is_some();
                    }
                    base = ty.prototype;
                }
                return false;
            };
            at = *base;
        }
        false
    }
}

/// The class Ljós's own table gives `name` in a file that imports `uri`,
/// where `classes` are the passed-over modules' own.
fn own_class(
    table: &Table,
    classes: &HashMap<(&'static str, &'static str), &'static str>,
    uri: &'static str,
    name: &'static str,
    seen: &mut Vec<&'static str>,
) -> Option<&'static str> {
    if seen.contains(&uri) {
        return None;
    }
    seen.push(uri);
    let module = table.modules.get(uri)?;
    if let Some(class) = classes.get(&(uri, name)) {
        return Some(*class);
    }
    if module.is_own
        && let Some(index) = module.exports.get(name)
    {
        return Some(table.types[*index].class);
    }
    module
        .followed_here()
        .find_map(|import| own_class(table, classes, import.module, name, seen))
}

/// A type of the class `class`, named `name` where it has a QML name, of
/// the module `module`, with nothing in it yet.
fn new_type(class: &'static str, name: &'static str, is_own: bool, module: &'static str) -> Type {
    Type {
        name: if name.is_empty() { class } else { name },
        class,
        is_own,
        module,
        qml_file: class.ends_with(".qml").then_some(class),
        is_singleton: false,
        // What has a QML name is exported; `is` takes the rest back.
        is_creatable: !name.is_empty(),
        is_value: false,
        has_custom_parser: false,
        unseals_base: false,
        is_template: false,
        enums: Vec::new(),
        properties: Vec::new(),
        signals: Vec::new(),
        methods: Vec::new(),
        method_returns: Vec::new(),
        default_property: None,
        prototype: None,
        extension: None,
        extension_is_namespace: false,
        attached: None,
        added: Vec::new(),
        own_attaches: false,
        stands_on: None,
        is_unlisted: false,
        is_built: is_own,
    }
}

/// The method QML gives every object and no type lists. A value type
/// (`font`, `point`) has none.
pub const DESTROY: &str = "destroy";

/// What JavaScript gives every object, so an object of QML's too, though no
/// type lists it: by the bare name it is the scope object's, as a member of
/// a type is. (`constructor` is left out: as a bare name it means nothing.)
pub const OBJECT_METHODS: &[&str] = &[
    "hasOwnProperty",
    "isPrototypeOf",
    "propertyIsEnumerable",
    "toLocaleString",
    "toString",
    "valueOf",
];

/// Whether `name` is a method every object has whatever its type, which the
/// readers of a table know by its name: [`DESTROY`] or one of
/// [`OBJECT_METHODS`].
///
/// Qt's table lists `destroy` and `toString` on `QObject`, and `toString` on
/// its value types, without what they give; Ljós's own table lists none. A
/// member found in a table hides what the compiler knows of the name, so
/// those lines are not read: with them a file checked one way beside Qt's
/// table and another without it (#1724).
pub fn on_every_object(name: &str) -> bool {
    name == DESTROY || OBJECT_METHODS.contains(&name)
}

/// Reads a member of a type, the `enum`, `flags`, `prop`, `signal` or
/// `method` line `member` begins and `words` goes on with, into `ty`. True
/// for a property whose type is `named`, which only the exports can turn
/// into a class.
fn read_member(
    ty: &mut Type,
    member: &str,
    mut words: std::str::SplitAsciiWhitespace<'static>,
) -> bool {
    let mut word = || words.next().unwrap_or("");
    match member {
        "enum" | "flags" => {
            let name = word();
            let (name, alias) = match name.split_once('=') {
                Some((name, alias)) => (name, Some(alias)),
                None => (name, None),
            };
            let keys = words.map(|key| match key.split_once('=') {
                Some((key, number)) => (key, number.parse().ok()),
                None => (key, None),
            });
            let is_flag = member == "flags";
            ty.enums.push(Enum {
                name,
                alias,
                is_flag,
                keys: keys.collect(),
            });
        }
        "prop" => {
            let (name, type_name) = (word(), word());
            let flags: Vec<&str> = words.collect();
            ty.properties.push(Property {
                name,
                type_name,
                is_list: flags.contains(&"list"),
                is_readonly: flags.contains(&"readonly"),
                is_pointer: flags.contains(&"pointer"),
                is_required: flags.contains(&"required"),
                has_reset: flags.contains(&"reset"),
                is_component: class::COMPONENT.contains(&type_name),
                // Qt's table has no word for it: there it is
                // the property of that name and type.
                is_script: flags.contains(&"script")
                    || (type_name == "QQmlScriptString" && name == "script"),
                is_final: flags.contains(&"final"),
                was: flags.iter().find_map(|flag| flag.strip_prefix("was=")),
            });
            return flags.contains(&"named");
        }
        "signal" => {
            let name = word();
            // Only the first `:`: a C++ type has `::` in it.
            let (parameters, parameter_types) = words
                .map(|word| {
                    let (name, ty) = word.split_once(':').unwrap_or((word, ""));
                    (if name == "_" { "" } else { name }, ty)
                })
                .unzip();
            ty.signals.push(Signal {
                name,
                parameters,
                parameter_types,
            });
        }
        "method" => {
            let name = word();
            let returns = words.find_map(|w| w.strip_prefix("returns:"));
            if returns.is_none() && on_every_object(name) {
                return false;
            }
            ty.methods.push(name);
            if let Some(returns) = returns {
                ty.method_returns.push((name, returns));
            }
        }
        _ => {}
    }
    false
}
