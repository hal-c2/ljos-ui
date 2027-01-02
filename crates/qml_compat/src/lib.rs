//! Qt's QML lowered to Ljós's own API (docs/DIALECT.md,
//! docs/adr/0004-compat-lowering-before-the-ir.md).
//!
//! [`lower`] reads a file written against `QtQuick` and gives the edits that
//! say the same against `Ljos.Ui`: the import, the types Ljós renames, the
//! members it renames on the types that have them, and `var` declarations as
//! `unknown`. A project makes them as it loads the file, so the compiler, the
//! IR and the runtime see only Ljós's names; `ljos migrate` writes the same
//! edits back to the file.
//!
//! A file is lowered whole or not at all. Where the pass cannot tell what a
//! name is (`parent.color`: the parent may be a `Rectangle`, whose `color`
//! is `fill`), renaming it could be wrong and leaving it could be wrong, so
//! the file is [kept](Outcome::Kept) as written and says why. An edit never
//! adds or removes a line: what the compiler says of a line of the lowered
//! text is said of the same line of the file.
//!
//! Files that name one another are lowered together or not at all
//! ([`group`]): what one sets on another is then called the same in both.

// Android has no native thread locals, and std's fallback for them turns a
// `const { }` initialiser into the same lazy function as any other, which
// this lint then reports. Every initialiser here is checked on Linux.
#![cfg_attr(
    target_os = "android",
    allow(
        clippy::missing_const_for_thread_local,
        reason = "a false report where thread locals are not native"
    )
)]

mod bindings;
mod cause;
mod given;
mod group;
mod handlers;
mod lowering;
mod migrated;
mod modules;
mod own;
mod own_names;
mod qt_members;
mod rows;
mod rules;
mod scope;
mod tables;
mod unalias;
mod unnamed;
mod value_types;
mod words;

use std::{
    collections::{BTreeSet, HashSet},
    ops::Range,
};

use bindings::{Bindings, Node};
use handlers::{Given, Handlers};
use ljos_edit::Change;
use ljos_syntax::{
    Allocator, JsText as _,
    ast::{
        LjosBinding, LjosBindingValue, LjosDocument, LjosImportSource, LjosMember, LjosObject,
        LjosPropertyDeclaration, LjosQualifiedName, LjosTypeName,
    },
    translator,
};
use modules::{Ljos, Modules, Qt};
use oxc_ast::ast::{
    BindingIdentifier, CallExpression, ComputedMemberExpression, Expression, IdentifierReference,
    StaticMemberExpression,
};
use oxc_ast_visit::{Visit, walk};
use oxc_span::{GetSpan, Span};
use qt_types::Type;
use rows::{Delegate, Owns, Rows};
use rules::controls::Look;
use rules::states::animation::Animating;
use rules::{arrange, font, gesture, messages};
use scope::{Base, Home, PLACED};

pub use cause::Xhr;
pub use cause::{
    Aliased, Animated, Cause, Differs, Font, Hider, Layout, Loader, Message, OwnGlobal, Owner, Row,
    Shader, Synchronized, Taker,
};
pub use group::{Alone, Fills, Hidden, References, group, references};
pub use ljos_syntax::for_typescript;
pub use lowering::{Changed, Held, Lowering, Project, ProjectScript, ScriptEdit, rows_path};
pub use migrated::migrated;
pub use modules::{ljos_module_as_is, ljos_module_for, ljos_module_lacks};
pub use qt_members::{Where, where_is};
pub use rules::messages::{Translated, Translations, rewrite_message};
pub use rules::{FONT_RENAMES, LAYOUT_RENAMES, member_renames, type_renames};

/// The module a lowered file imports.
pub const MODULE: &str = "Ljos.Ui";

/// The module a lowered file imports its controls from: Ljós's controls
/// as Qt's Basic style draws them, so a lowered file looks as it did.
/// `Ljos.Controls`, Ljós's own style, is the one a file written for Ljós
/// imports (docs/DIALECT.md §4.16).
pub const CONTROLS: &str = "Ljos.Controls.Basic";

/// The modules of Qt's controls lowered to [`CONTROLS`]: the Basic style,
/// and `QtQuick.Controls` where the program starts with Basic
/// ([`Locals::controls_style`]). Qt's styles by name are lowered to Ljós's
/// look of the same name instead ([`MATERIAL`], [`UNIVERSAL`],
/// `Ljos.Controls.Fusion`, …); a style Ljós has no look of keeps its file.
pub const QT_CONTROLS: &[&str] = &["QtQuick.Controls", "QtQuick.Controls.Basic"];

/// Qt's Material style, imported by name.
pub const QT_MATERIAL: &str = "QtQuick.Controls.Material";

/// The module a file that imports [`QT_MATERIAL`] imports its controls from
/// once lowered: Ljós's Material controls, whose theme an item sets for
/// what is in it with the attached `Material` (docs/DIALECT.md §4.16).
pub const MATERIAL: &str = "Ljos.Controls.Material";

/// Qt's Universal style, imported by name.
pub const QT_UNIVERSAL: &str = "QtQuick.Controls.Universal";

/// The module a file that imports [`QT_UNIVERSAL`] imports its controls
/// from once lowered: Ljós's Universal controls, drawn from the appearance
/// an item sets for what is in it (docs/DIALECT.md §4.16).
pub const UNIVERSAL: &str = "Ljos.Controls.Universal";

/// The style [`CONTROLS`] draws.
pub const CONTROLS_STYLE: &str = "Basic";

/// The module of Ljós's models, which a lowered file imports when it makes
/// one of [`MODELS`].
pub const MODELS_MODULE: &str = "Ljos.Models";

/// The types of `QtQml.Models` that are `Ljos.Models`' as they are.
pub const MODELS: &[&str] = &[
    "ListModel",
    "ListElement",
    "Instantiator",
    "DelegateChooser",
    "DelegateChoice",
];

/// The module a lowered file imports too when it names what is not an
/// item: a `Timer`, a `Connections`, a `Component`.
pub const CORE: &str = "Ljos.Core";

/// Qt's dialogs, which [`CONTROLS`] has as they are.
pub const QT_DIALOGS: &str = "QtQuick.Dialogs";

/// The module a lowered file imports too when it arranges children.
pub const LAYOUT: &str = "Ljos.Layout";

/// The module a lowered file imports for `QtMultimedia`'s types, which it
/// has under their own names.
pub const MEDIA: &str = "Ljos.Media";

/// The module a lowered file imports for `QtNetwork`'s `NetworkInformation`
/// and `QtWebSockets`' socket, which it has under their own names.
pub const NET: &str = "Ljos.Net";

/// The module a lowered file imports for `QtQuick.Timeline`'s types, which
/// it has under their own names.
pub const TIMELINE: &str = "Ljos.Timeline";

/// The module a lowered file imports for `QtQuick.LocalStorage`'s
/// `LocalStorage`, which it has under its own name.
pub const LOCAL_STORAGE: &str = "Ljos.LocalStorage";

/// The module a lowered file imports for `Qt.labs.lottieqt`'s
/// `LottieAnimation`, which it has under its own name.
pub const LOTTIE: &str = "Ljos.Lottie";

/// The module a lowered file imports for `QtPositioning`'s types, which it
/// has under their own names.
pub const POSITIONING: &str = "Ljos.Positioning";

/// The module a lowered file imports for `QtQuick.Particles`' types, which
/// it has under their own names.
pub const PARTICLES: &str = "Ljos.Particles";

/// The module a lowered file imports for `QtCore`'s settings, paths and
/// permissions, which it has under their own names beside Ljós's own
/// `NotificationPermission`.
pub const PLATFORM: &str = "Ljos.Platform";

/// The module a lowered file imports for `Qt.labs.platform`'s menus, which
/// it has under their own names. They are not [`PLATFORM`]'s: a `Menu` is a
/// control's name too (docs/DIALECT.md §4.1).
pub const PLATFORM_MENUS: &str = "Ljos.Platform.Menus";

/// The module a lowered file imports for `QtSensors`' types, which it has
/// under their own names.
pub const SENSORS: &str = "Ljos.Sensors";

/// The module a lowered file imports for `QtQuick.Pdf`'s types, which it
/// has under their own names.
pub const PDF: &str = "Ljos.Pdf";

/// The modules a lowered file imports for the types of `QtQuick3D`,
/// `QtQuick3D.Helpers`, `QtQuick3D.Particles3D`, `QtQuick3D.Physics` and
/// `QtQuick3D.Effects`, which they have under their own names (docs/DIALECT.md §4.1).
pub const SCENE3D: &str = "Ljos.Scene3D";
pub const SCENE3D_HELPERS: &str = "Ljos.Scene3D.Helpers";
pub const SCENE3D_PARTICLES: &str = "Ljos.Scene3D.Particles";
pub const SCENE3D_PHYSICS: &str = "Ljos.Scene3D.Physics";
pub const SCENE3D_EFFECTS: &str = "Ljos.Scene3D.Effects";

/// What a lowered file says of its scripts: they are Qt's JavaScript, which
/// the checker of Ljós's API does not hold to its rules. A file is typed by
/// taking the pragma out, and `ljos check` then says what to change;
/// `ljos migrate` takes it out where the checker finds nothing more in the
/// file without it ([`migrated`], docs/DIALECT.md §8).
pub const JAVASCRIPT: &str = "pragma Scripts: JavaScript";

/// The `;` that ends the import of `source` that `end` is the end of, for
/// what is written in its place: `;` where the import has one and more
/// follows on its line, which nothing else would keep apart, else nothing.
#[must_use]
pub fn semicolon_kept(source: &str, end: usize) -> &'static str {
    let more = source[end..]
        .lines()
        .next()
        .is_some_and(|rest| !rest.trim().is_empty());
    if more && source[..end].ends_with(';') {
        ";"
    } else {
        ""
    }
}

/// What [`lower`] made of a file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// It imports no Qt module the pass lowers: there is nothing to lower.
    Unchanged,
    /// The file in Ljós's API.
    Lowered(Lowered),
    /// Not lowered, for the reason given.
    Kept(Kept),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Lowered {
    pub text: String,
    /// In order, not overlapping, none across a line break.
    pub changes: Vec<Change>,
    /// The modules the lowered text imports that the pass writes, each
    /// with its name beside the file (`Main.rows.ts`) and its text: the row
    /// types of its constant `ListModel`s (docs/DIALECT.md §4.8).
    pub modules: Vec<(String, String)>,
    /// The calls of Qt's translation functions the pass wrote as Ljós's,
    /// in the order they stand: what `ljos migrate --catalogue` writes a
    /// catalogue of Qt's for.
    pub messages: Vec<Translated>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Kept {
    /// What of the file the pass cannot lower; it is written as the reason
    /// `ljos migrate` prints: "`PathView` is not in Ljos.Ui yet".
    pub cause: Cause,
    /// Where, as a byte offset into the file.
    pub at: usize,
}

impl std::fmt::Display for Kept {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.cause.fmt(f)
    }
}

/// The root object of a file of the project, or of an inline component,
/// as it was written.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Root {
    /// The type it is written as.
    pub type_name: String,
    /// The names it binds, with those of its groups (`anchors.left` for
    /// `anchors { left: … }`): what it says of how it is placed.
    pub bindings: Vec<String>,
    /// Those of [`bindings`](Self::bindings) whose value is a number,
    /// `Infinity`, or `true` or `false`, with that value as the pass writes
    /// it (`40`, `2.5`, `true`): what a layout that holds the type can read of how it
    /// is sized.
    pub values: Vec<(String, String)>,
    /// The members a value source or a `Behavior` is written on (`x` for
    /// `NumberAnimation on x`).
    pub animated: Vec<String>,
    /// The modules its file imports without a name (`QtQuick.Controls`),
    /// in which the type it is written as is looked up; none for the root
    /// of an inline component, which is in sight of the file's imports.
    pub imports: Vec<String>,
    /// Whether its file imports a directory by path, whose types the type
    /// it is written as may be: the pass does not look in it from here.
    pub imports_a_dir: bool,
    /// The properties it declares: a `model` it declares is its own, not a
    /// delegate's row.
    pub properties: Vec<String>,
    /// The properties, functions and signals it declares: names in sight
    /// of a file built on it.
    pub declares: Vec<String>,
    /// The signals it declares, each with the names of its parameters,
    /// which the script of a handler of it reads undeclared.
    pub signals: Vec<(String, Vec<String>)>,
    /// Whether its file is kept in Qt's QML. A lowered file that uses its
    /// type binds Qt's names on it, as written: the type is Qt's, and Ljós
    /// reads its names as its file declares them.
    pub kept: bool,
    /// Whether its file is kept for a reason of its own, whatever the files
    /// that use it are: what it lays out is Qt's to lay out.
    pub kept_alone: bool,
    /// The modules its file imports under the name the type it is written
    /// as is qualified with (`QtQuick.Templates` for `T.Button`), in which
    /// alone that type is looked up.
    pub under: Vec<String>,
    /// The property it declares as its default, which takes the children an
    /// object of its type is written with.
    pub takes: Option<String>,
    /// Its aliases to a member of an object of its file, through one of
    /// which that object may be given children.
    pub gives: Vec<Gives>,
}

/// An alias a root object declares: `default property alias content:
/// below.data` gives what is given to `content` to the object `below`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Gives {
    /// The alias (`content`).
    pub name: String,
    /// The type of the object it is of, as its file writes it
    /// (`ColumnLayout`).
    pub to: String,
    /// The member of that object (`data`), which may be an alias of its
    /// own.
    pub through: String,
}

/// Whether `member` of an item is its children.
pub(crate) fn holds_children(member: &str) -> bool {
    matches!(member, "data" | "children")
}

/// What the pass needs to know of the project the file is in: for a type a
/// file of the project is (`SimpleButton` for `SimpleButton.qml`), its root
/// object, and what the modules and directories the file imports are.
pub trait Locals {
    /// The root object of the file `name` beside this one.
    fn root(&self, name: &str) -> Option<Root>;

    /// The style `import QtQuick.Controls` is where the file runs, as the
    /// program chooses it when it starts; none when that is not known, and
    /// a file that imports it is kept.
    fn controls_style(&self) -> Option<&str> {
        None
    }

    /// What the module `uri` is to the project, as its loader finds it on
    /// the import path: none for one the project does not have.
    fn module(&self, _uri: &str) -> Option<ProjectModule> {
        None
    }

    /// The root object of the type `name` that `from` brings: a file of a
    /// module of the project, or of a directory imported by path.
    fn imported(&self, _from: Imported<'_>, _name: &str) -> Option<Root> {
        None
    }

    /// Whether `from` has a type `name`, whatever its root is; none when
    /// what it has is not known, and a name the pass would bring into the
    /// file may then be one of its types.
    fn imports_type(&self, _from: Imported<'_>, _name: &str) -> Option<bool> {
        None
    }

    /// The root of a file `name` in a directory of the module `uri`'s
    /// files that the module does not list, as a file of the module finds
    /// it: `Some(None)` when no such directory has one, none when more
    /// than one has.
    fn unlisted(&self, _uri: &str, _name: &str) -> Option<Option<Root>> {
        Some(None)
    }

    /// The program's own types, as the checker is told them
    /// (`ljostypes.json`); none when they are not described, and a file
    /// that imports a module of them is kept. Ljós's own modules
    /// (`Ljos.Blocks`) are known without them, from Ljós's table.
    fn natives(&self) -> Option<&dyn Natives> {
        None
    }

    /// What of the project's own a file finds as `name` through `from`, or,
    /// with none, beside it and in the modules it is a type of. None where
    /// it finds nothing, or a type that is not the project's.
    fn project_name(&self, _from: Option<Imported<'_>>, _name: &str) -> Option<ProjectName> {
        None
    }
}

/// What a name of the project's own is to a file that finds it
/// ([`Locals::project_name`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ProjectName {
    /// A type: the file of this name (`Map.qml`), in the directory asked
    /// about, or at this path from there (`parts/Tag.qml`) where the
    /// directory's `qmldir` says so.
    File(String),
    /// A type of the project's module of this URI.
    Module(String),
    /// A script a `qmldir` lists.
    Script,
}

/// A native type, as the [`Natives`] that has it numbers it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Native(pub u32);

/// What a property of a native type holds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Holds {
    /// An object of another of the program's types.
    Native(Native),
    /// An object of a type of the toolkit's, in module `module`.
    Toolkit { module: String, name: String },
    /// A value, or an object the description does not type.
    Value,
}

/// The modules of types a program registers itself, which no table of
/// Qt's or Ljós's has: what the checker reads of them, for the pass.
pub trait Natives {
    /// Whether `uri` is a module of the program's own.
    fn has_module(&self, uri: &str) -> bool;

    fn module_type(&self, uri: &str, name: &str) -> Option<Native>;

    /// The type's name, for messages.
    fn name(&self, ty: Native) -> String;

    /// The type is one object a file reads, not one it makes.
    fn is_singleton(&self, ty: Native) -> bool;

    /// Whether the type has a member `name`: a property, its change
    /// signal, a signal, a method or an enum.
    fn has_member(&self, ty: Native, name: &str) -> bool;

    /// What its property `name` holds; None when it has no such property.
    fn property(&self, ty: Native, name: &str) -> Option<Holds>;

    /// The names of its signal `name`'s parameters, empty for one that has
    /// none; None where the description does not say, or has no such
    /// signal.
    fn signal_parameters(&self, _ty: Native, _name: &str) -> Option<Vec<String>> {
        None
    }

    /// The module and name of the toolkit type it is built on, whose
    /// members it has under Qt's names.
    fn toolkit_base(&self, ty: Native) -> Option<(String, String)>;

    /// Whether the type is one of Ljós's own, built on Ljós's face of its
    /// toolkit type: what it has of that type it has under Ljós's names.
    fn has_ljos_names(&self, _ty: Native) -> bool {
        false
    }
}

/// The project's files, in a program that starts with the controls style
/// `style`, with its own types `natives`.
pub struct Styled<'a> {
    pub locals: &'a dyn Locals,
    pub style: &'a str,
    pub natives: Option<&'a dyn Natives>,
}

impl std::fmt::Debug for Styled<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Styled")
            .field("style", &self.style)
            .finish_non_exhaustive()
    }
}

impl Locals for Styled<'_> {
    fn root(&self, name: &str) -> Option<Root> {
        self.locals.root(name)
    }

    fn module(&self, uri: &str) -> Option<ProjectModule> {
        self.locals.module(uri)
    }

    fn imported(&self, from: Imported<'_>, name: &str) -> Option<Root> {
        self.locals.imported(from, name)
    }

    fn imports_type(&self, from: Imported<'_>, name: &str) -> Option<bool> {
        self.locals.imports_type(from, name)
    }

    fn unlisted(&self, uri: &str, name: &str) -> Option<Option<Root>> {
        self.locals.unlisted(uri, name)
    }

    fn controls_style(&self) -> Option<&str> {
        Some(self.style)
    }

    fn natives(&self) -> Option<&dyn Natives> {
        self.natives
    }

    fn project_name(&self, from: Option<Imported<'_>>, name: &str) -> Option<ProjectName> {
        self.locals.project_name(from, name)
    }
}

impl<F: Fn(&str) -> Option<Root>> Locals for F {
    fn root(&self, name: &str) -> Option<Root> {
        self(name)
    }
}

/// A module the project has (a `qmldir` or a build describes it).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProjectModule {
    /// Its types are QML files of the project: they are lowered with the
    /// files that import them.
    Files,
    /// None of its types is a QML file: they are native, and not Qt's or
    /// Ljós's, so what a file sets on them is not known.
    Native,
}

/// What an import that is not Qt's brings a file's types from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Imported<'a> {
    /// A module of the project: `import My.Controls`.
    Module(&'a str),
    /// A directory, as written: `import "parts"`.
    Dir(&'a str),
}

/// Whether `uri` is a module of Ljós's own API (`Ljos.Blocks`), whose
/// types and members have Ljós's names. Without Qt's table QtQuick is
/// described by Ljós's table too, and it is still Qt's, so the name says.
pub fn is_ljos_api(uri: &str) -> bool {
    uri == "Ljos" || uri.starts_with("Ljos.")
}

/// `source`, a `.qml` file in Ljós's API that imports a module of Qt's
/// under a name, as its `.ljos` file: the import taken out and each
/// `Q.Name` written `Name`, with the number of edits, where each is Qt's
/// type in a module of Ljós's API the file imports (docs/DIALECT.md §6);
/// why not where one is not. `locals` says what the project's imports have:
/// an import after the module of Ljós's API that has a type of the name
/// takes it, as the loader takes the last. None where it imports no module
/// of Qt's under a name, or no module of Ljós's API, or does not parse.
pub fn without_qt_names(
    source: &str,
    locals: &dyn Locals,
) -> Option<Result<(String, usize), Kept>> {
    let allocator = Allocator::default();
    let parsed = ljos_syntax::parse(&allocator, source);
    if !parsed.is_ok() {
        return None;
    }
    unalias::unalias_in_ljos_api(source, &parsed.document, &parsed.comments, locals)
}

/// `text`, what is made of `source`, a `.qml` file in Ljós's API, for its
/// `.ljos` file, with the project's types its scripts read by the name of a
/// global of JavaScript's (`Map` for `Map.qml`) imported under names of
/// their own, and with the number of edits: in a `.ljos` file the bare name
/// is JavaScript's (docs/DIALECT.md §4.24). None where it reads none.
///
/// # Errors
/// A script reads by such a name what no import can name: why, and where in
/// `source`.
pub fn with_own_names(
    source: &str,
    text: &str,
    locals: &dyn Locals,
) -> Result<Option<(String, usize)>, Kept> {
    own_names::in_ljos_api(source, text, locals)
}

/// No files beside this one.
pub fn no_locals(_: &str) -> Option<Root> {
    None
}

/// `source` in Ljós's API, or why it stays as it is. Its constant
/// `ListModel`s stay as they are: what writes them as lists writes a module
/// beside the file, and names it for the file ([`lower_as`]).
pub fn lower(source: &str, locals: &dyn Locals) -> Outcome {
    lower_file(source, None, locals)
}

/// [`lower`] for the file `stem.qml`, whose constant `ListModel`s are
/// written as typed lists with their row types in the module
/// `stem.rows.ts` beside it ([`Lowered::modules`]).
pub fn lower_as(source: &str, stem: &str, locals: &dyn Locals) -> Outcome {
    lower_file(source, Some(stem), locals)
}

fn lower_file(source: &str, stem: Option<&str>, locals: &dyn Locals) -> Outcome {
    let allocator = Allocator::default();
    let parsed = ljos_syntax::parse(&allocator, source);
    lower_parsed(source, &parsed, stem, locals, &BTreeSet::new(), None).0
}

/// Every reason the pass keeps `source` as it is, in the order they stand
/// in the file, where [`lower_as`] gives only the first: the pass reads on
/// past a member it cannot lower to the next one. Empty when the file is
/// lowered or unchanged.
pub fn reasons(source: &str, stem: Option<&str>, locals: &dyn Locals) -> Vec<Kept> {
    let allocator = Allocator::default();
    let parsed = ljos_syntax::parse(&allocator, source);
    let mut every = Vec::new();
    lower_parsed(
        source,
        &parsed,
        stem,
        locals,
        &BTreeSet::new(),
        Some(&mut every),
    );
    every
}

/// The reasons in the order they stand, each once: two of a place that
/// say the same are one, whatever stands between them.
pub(crate) fn ordered(every: &mut Vec<Kept>) {
    every.sort_by_key(|kept| kept.at);
    let mut once: Vec<Kept> = Vec::with_capacity(every.len());
    for kept in every.drain(..) {
        if !once.contains(&kept) {
            once.push(kept);
        }
    }
    *every = once;
}

/// [`lower_file`] of a file parsed already, so that what else is read of
/// it ([`root_in`], [`group::references_in`]) is read from the same parse.
/// `named` are the texts whose `qsTr` without a disambiguation takes the
/// file's context ([`Translations::named`]). With the outcome are the
/// arrangements of other files that lay out what the file writes, as far as
/// it is read: a kept file is read to its end where `every` is asked for.
fn lower_parsed(
    source: &str,
    parsed: &ljos_syntax::Parsed<'_>,
    stem: Option<&str>,
    locals: &dyn Locals,
    named: &BTreeSet<String>,
    every: Option<&mut Vec<Kept>>,
) -> (Outcome, Vec<group::Fills>) {
    let Read {
        mut outcome,
        mut reasons,
        fills,
    } = lower_parsed_once(source, parsed, stem, locals, named, every.is_some());
    if let Some(named) = value_types::named(&parsed.document) {
        outcome = Outcome::Kept(match outcome {
            Outcome::Kept(kept) if kept.at <= named.at => {
                reasons.push(named);
                kept
            }
            Outcome::Kept(kept) => {
                reasons.push(kept);
                named
            }
            Outcome::Lowered(_) | Outcome::Unchanged => named,
        });
    }
    if let Some(every) = every {
        every.extend(reasons);
        if let Outcome::Kept(kept) = &outcome {
            every.push(kept.clone());
        }
        ordered(every);
    }
    (outcome, fills)
}

/// What the pass makes of a file, read once.
struct Read {
    outcome: Outcome,
    /// Where every reason is asked for, each past the first.
    reasons: Vec<Kept>,
    fills: Vec<group::Fills>,
}

impl Read {
    /// A file kept before what is in it is read.
    fn unread(outcome: Outcome) -> Read {
        Read {
            outcome,
            reasons: Vec::new(),
            fills: Vec::new(),
        }
    }
}

/// [`lower_parsed`], and where `every`, each reason past the first.
fn lower_parsed_once(
    source: &str,
    parsed: &ljos_syntax::Parsed<'_>,
    stem: Option<&str>,
    locals: &dyn Locals,
    named: &BTreeSet<String>,
    every: bool,
) -> Read {
    if !parsed.is_ok() {
        // The compiler says what is wrong with the file as written.
        return Read::unread(kept(Cause::Unparsed, 0));
    }
    match unalias::unalias(source, &parsed.document, &parsed.comments, every) {
        None => lower_unaliased(source, parsed, stem, locals, named, &[], every),
        Some(Err(kept)) => Read::unread(Outcome::Kept(kept)),
        Some(Ok(mut unaliased)) => {
            let allocator = Allocator::default();
            let again = ljos_syntax::parse(&allocator, &unaliased.text);
            if !again.is_ok() {
                return Read::unread(kept(Cause::Unparsed, 0));
            }
            let Read {
                outcome,
                mut reasons,
                fills,
            } = lower_unaliased(
                &unaliased.text,
                &again,
                stem,
                locals,
                named,
                &unaliased.named,
                every,
            );
            for reason in &mut reasons {
                reason.at = unaliased.at(reason.at);
            }
            // A name the file could not have written without its
            // qualifier is left as written: what the pass then says of
            // the same place is said of that name already.
            if !unaliased.kept.is_empty() {
                let said = |at: usize| unaliased.kept.iter().any(|k| k.at == at);
                let mut every: Vec<Kept> = reasons.into_iter().filter(|r| !said(r.at)).collect();
                if let Outcome::Kept(Kept { cause, at }) = outcome
                    && !said(unaliased.at(at))
                {
                    every.push(Kept {
                        cause,
                        at: unaliased.at(at),
                    });
                }
                every.append(&mut unaliased.kept);
                ordered(&mut every);
                let first = every.remove(0);
                return Read {
                    outcome: Outcome::Kept(first),
                    reasons: every,
                    fills,
                };
            }
            let outcome = match outcome {
                Outcome::Unchanged => Outcome::Unchanged,
                Outcome::Kept(Kept { cause, at }) => kept(cause, unaliased.at(at)),
                Outcome::Lowered(mut lowered) => {
                    lowered.changes = unaliased.compose(&lowered.changes);
                    debug_assert_eq!(ljos_edit::splice(source, &lowered.changes), lowered.text);
                    // The name Qt's controls are imported under holds one
                    // Ljós module, so the lowered file keeps it.
                    if let Some(changes) =
                        unaliased.keep_names(source, &lowered.changes, &lowered.text)
                    {
                        lowered.text = ljos_edit::splice(source, &changes);
                        lowered.changes = changes;
                    }
                    for message in &mut lowered.messages {
                        message.at = unaliased.at(message.at);
                    }
                    Outcome::Lowered(lowered)
                }
            };
            Read {
                outcome,
                reasons,
                fills,
            }
        }
    }
}

/// [`lower_parsed`] of a file that imports none of Qt's modules under a
/// name, or of one that did ([`unalias`]): `aliased` are the names it
/// wrote as `Q.Name`, which must be the same types written without `Q.`.
fn lower_unaliased(
    source: &str,
    parsed: &ljos_syntax::Parsed<'_>,
    stem: Option<&str>,
    locals: &dyn Locals,
    named: &BTreeSet<String>,
    aliased: &[unalias::Named],
    every: bool,
) -> Read {
    let modules = match Modules::new() {
        Ok(modules) => modules,
        Err(module) => return Read::unread(kept(Cause::NoDescription { module }, 0)),
    };
    let mut pass = Pass {
        source,
        scope: scope::Scope::new(modules, locals),
        read: HashSet::new(),
        fonts: Vec::new(),
        given_ids: HashSet::new(),
        fills: Vec::new(),
        ints: Vec::new(),
        id_typed: Vec::new(),
        here_typed: Vec::new(),
        root_typed: Vec::new(),
        changes: Vec::new(),
        listed: Vec::new(),
        given: None,
        view_rows: None,
        delegate: None,
        by_id: Vec::new(),
        loose: false,
        scope_owns: Owns::NONE,
        root_owns: Owns::NONE,
        stem,
        tables: Vec::new(),
        declared: Vec::new(),
        built: Vec::new(),
        members: qt_members::Members::default(),
        copies: Vec::new(),
        root_at: parsed.document.root.span.start,
        aliased,
        inline_roots: Vec::new(),
        unqualified: Vec::new(),
        aimed: Vec::new(),
        animating: Animating::None,
        changed: Vec::new(),
        requests: Vec::new(),
        messages: messages::Messages::new(
            translator(&parsed.document).or(stem).map(str::to_owned),
            named.clone(),
        ),
        translated: Vec::new(),
        filled: messages::Filled::default(),
        quoted: parsed
            .comments
            .iter()
            .map(|c| c.span.start as usize..c.span.end as usize)
            .collect(),
        look_values: Vec::new(),
        handlers: Handlers::of(&parsed.document),
        every: every.then(Vec::new),
    };
    let mut unqualified = Unqualified {
        handlers: &pass.handlers,
        found: Vec::new(),
        own: Bindings::default(),
    };
    unqualified.object(&parsed.document.root);
    pass.unqualified = unqualified.found;
    let done = pass.document(&parsed.document);
    let reasons = pass.every.take().unwrap_or_default();
    let fills = std::mem::take(&mut pass.fills);
    let read = |outcome, reasons| Read {
        outcome,
        reasons,
        fills,
    };
    // A reason noted past is one the file is kept for, though the pass
    // read on to the end of it.
    let done = match (done, reasons.first()) {
        (Ok(_), Some(first)) => Err(first.clone()),
        (done, _) => done,
    };
    let outcome = match done {
        Ok(false) => Outcome::Unchanged,
        Ok(true) => {
            let mut changes = pass.changes;
            // A text put before an expression goes before a change that
            // starts with it (`Math.ceil(` before a renamed name).
            changes.sort_by_key(|c| (c.range.start, c.range.end));
            changes.dedup();
            messages::fill(source, &mut changes, &pass.filled);
            if let Some(at) = into_requests(&changes, &pass.requests) {
                return read(kept(Cause::Xhr(Xhr::Moved), at), reasons);
            }
            let text = ljos_edit::splice(source, &changes);
            let allocator = Allocator::default();
            let again = ljos_syntax::parse(&allocator, &text);
            if !again.is_ok() {
                return read(kept(Cause::LoweredUnparsed, 0), reasons);
            }
            let modules = match (stem, pass.tables.is_empty()) {
                (Some(stem), false) => vec![(
                    rows_module(stem),
                    // The lowered file is in Ljós's API, which migrate
                    // renames to `.ljos` (docs/DIALECT.md §4.23).
                    tables::module(&format!("{stem}.ljos"), &pass.tables),
                )],
                _ => Vec::new(),
            };
            Outcome::Lowered(Lowered {
                text,
                changes,
                modules,
                messages: pass.translated,
            })
        }
        Err(kept) => Outcome::Kept(kept),
    };
    read(outcome, reasons)
}

/// Where an edit other than a request's reaches into what writing the
/// request as `fetch` copies or empties: the request's text is copied as
/// written, so the edit would be lost.
fn into_requests(changes: &[Change], requests: &[Range<usize>]) -> Option<usize> {
    let reaches = |edit: &Range<usize>, request: &Range<usize>| {
        if edit.is_empty() {
            request.start < edit.start && edit.start < request.end
        } else {
            edit.start < request.end && request.start < edit.end
        }
    };
    changes
        .iter()
        .filter(|change| !requests.contains(&change.range))
        .find(|change| {
            requests
                .iter()
                .any(|request| reaches(&change.range, request))
        })
        .map(|change| change.range.start)
}

/// The module of the row types of the file `stem.qml`.
pub fn rows_module(stem: &str) -> String {
    format!("{stem}.rows.ts")
}

/// The root object of `source`, a file whose scripts are `scripts`: what a
/// file of the project is, for [`Locals`]. A `.ljos` file's are typed, and
/// read as QML's, a member with `new Map<string, number>()` would be left out.
pub fn root(source: &str, scripts: ljos_syntax::Scripts) -> Option<Root> {
    let allocator = Allocator::default();
    root_in(&ljos_syntax::parse_as(&allocator, source, scripts))
}

/// [`root`] of a file parsed already.
fn root_in(parsed: &ljos_syntax::Parsed<'_>) -> Option<Root> {
    let mut root = Root::of(&parsed.document.root);
    root.imports = parsed
        .document
        .imports
        .iter()
        .filter(|import| import.alias.is_none())
        .filter_map(|import| match &import.source {
            LjosImportSource::Module(name) => Some(name.to_string()),
            LjosImportSource::Path(_) => None,
        })
        .collect();
    // `Q.Item` of `import QtQuick as Q` is `Item` of `QtQuick`, which is
    // how the pass writes it ([`unalias`]).
    if let Some((qualifier, name)) = root.type_name.split_once('.')
        && !name.contains('.')
    {
        let under: Vec<String> = parsed
            .document
            .imports
            .iter()
            .filter(|import| import.alias.as_ref().is_some_and(|a| a.name == qualifier))
            .filter_map(|import| match &import.source {
                LjosImportSource::Module(uri) => Some(uri.to_string()),
                LjosImportSource::Path(_) => None,
            })
            .collect();
        let keeps = |uri: &String| {
            modules::row(uri).is_some_and(|row| row.under_name == modules::UnderName::Drops)
        };
        if !under.is_empty() && under.iter().all(keeps) {
            root.type_name = name.to_owned();
            root.imports.extend(under);
        } else {
            root.under = under;
        }
    }
    // The object an alias gives to may be written as `L.RowLayout` too, or
    // be of an inline component of the file's, which no other file knows by
    // that name.
    let inline = inline_roots(&parsed.document.root);
    let mut gives = Vec::new();
    for mut given in std::mem::take(&mut root.gives) {
        // Bounded: a component based on itself is not followed for ever.
        for _ in 0..=inline.len() {
            let Some((_, component)) = inline.iter().find(|(name, _)| *name == given.to) else {
                break;
            };
            let on = (component.gives.iter())
                .find(|on| on.name == given.through && !holds_children(&given.through));
            match on {
                Some(on) => {
                    given.to.clone_from(&on.to);
                    given.through.clone_from(&on.through);
                }
                None => given.to.clone_from(&component.type_name),
            }
        }
        if let Some((qualifier, name)) = given.to.split_once('.') {
            let under: Vec<String> = parsed
                .document
                .imports
                .iter()
                .filter(|import| import.alias.as_ref().is_some_and(|a| a.name == qualifier))
                .filter_map(|import| match &import.source {
                    LjosImportSource::Module(uri) => Some(uri.to_string()),
                    LjosImportSource::Path(_) => None,
                })
                .collect();
            let named = |uri: &String| {
                qt_types::module(uri).is_some_and(|module| module.type_named(name).is_some())
            };
            if !under.iter().any(named) {
                continue;
            }
            given.to = name.to_owned();
            root.imports.extend(under);
        }
        gives.push(given);
    }
    root.gives = gives;
    root.imports_a_dir = parsed.document.imports.iter().any(|import| {
        import.alias.is_none()
            && matches!(&import.source, LjosImportSource::Path(path) if !group::is_script(path))
    });
    (!parsed.panicked && !root.type_name.is_empty()).then_some(root)
}

impl Root {
    fn of(object: &LjosObject<'_>) -> Root {
        Root {
            type_name: object.type_name.to_string(),
            bindings: arrange::binding_names(object),
            values: arrange::literal_values(object),
            animated: arrange::animated_names(object),
            imports: Vec::new(),
            imports_a_dir: false,
            properties: object
                .members
                .iter()
                .filter_map(|member| match member {
                    LjosMember::Property(property) => Some(property.name.name.to_string()),
                    _ => None,
                })
                .collect(),
            declares: object
                .members
                .iter()
                .filter_map(|member| match member {
                    LjosMember::Property(property) => Some(property.name.name.to_string()),
                    LjosMember::Function(function) => {
                        function.id.as_ref().map(|id| id.name.to_string())
                    }
                    LjosMember::Signal(signal) => Some(signal.name.name.to_string()),
                    _ => None,
                })
                .collect(),
            signals: object
                .members
                .iter()
                .filter_map(|member| match member {
                    LjosMember::Signal(signal) => {
                        Some((signal.name.name.to_string(), handlers::parameters(signal)))
                    }
                    _ => None,
                })
                .collect(),
            kept: false,
            kept_alone: false,
            under: Vec::new(),
            takes: object.members.iter().find_map(|member| match member {
                LjosMember::Property(property) if property.is_default => {
                    Some(property.name.name.to_string())
                }
                _ => None,
            }),
            gives: gives(object),
        }
    }
}

/// The aliases `object` declares to a member of an object in it.
fn gives(object: &LjosObject<'_>) -> Vec<Gives> {
    object
        .members
        .iter()
        .filter_map(|member| {
            let LjosMember::Property(property) = member else {
                return None;
            };
            let (id, through) = aliased_member(property)?;
            Some(Gives {
                name: property.name.name.to_string(),
                to: object_of_id(object, id)?.type_name.to_string(),
                through: through.to_owned(),
            })
        })
        .collect()
}

/// The id and the member `property` is an alias of: `below` and `data` of
/// `property alias content: below.data`.
fn aliased_member<'o>(property: &'o LjosPropertyDeclaration<'_>) -> Option<(&'o str, &'o str)> {
    if property.type_name.as_ref()?.name.as_simple() != Some("alias") {
        return None;
    }
    let Some(LjosBindingValue::Expression(Expression::StaticMemberExpression(of))) =
        &property.value
    else {
        return None;
    };
    let Expression::Identifier(id) = &of.object else {
        return None;
    };
    Some((id.name.as_str(), of.property.name.as_str()))
}

/// The object `id` names in `object` or in what is written in it; an inline
/// component's ids are its own.
fn object_of_id<'o, 'a>(object: &'o LjosObject<'a>, id: &str) -> Option<&'o LjosObject<'a>> {
    if object_id(object) == Some(id) {
        return Some(object);
    }
    let within = |value: &'o LjosBindingValue<'a>| match value {
        LjosBindingValue::Object(o) => object_of_id(o, id),
        LjosBindingValue::Objects(all) => all.iter().find_map(|o| object_of_id(o, id)),
        LjosBindingValue::Expression(_) | LjosBindingValue::Statement(_) => None,
    };
    object.members.iter().find_map(|member| match member {
        LjosMember::Object(child) => object_of_id(child, id),
        LjosMember::Binding(binding) => within(&binding.value),
        LjosMember::Property(property) => property.value.as_ref().and_then(within),
        _ => None,
    })
}

/// Each inline component written in `object`, by its name, with its root.
fn inline_roots(object: &LjosObject<'_>) -> Vec<(String, Root)> {
    let mut found = Vec::new();
    for member in &object.members {
        match member {
            LjosMember::InlineComponent(component) => {
                found.push((component.name.name.to_string(), Root::of(&component.object)));
                found.extend(inline_roots(&component.object));
            }
            LjosMember::Object(child) => found.extend(inline_roots(child)),
            _ => {}
        }
    }
    found
}

fn kept(cause: Cause, at: usize) -> Outcome {
    Outcome::Kept(Kept { cause, at })
}

/// What a property the file declares holds, as far as a script reads
/// members off it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Declared {
    /// A `font`, whose members [`FONT_RENAMES`] says.
    Font,
    /// A value of one of QML's value types other than `font`, whose members
    /// the pass renames none of.
    Value,
    /// Anything else: an object, a `var`, an `alias`, a list.
    Other,
}

impl Declared {
    /// QML's value types, which a declaration names in lower case.
    const VALUES: &'static [&'static str] = &[
        "bool",
        "int",
        "real",
        "double",
        "string",
        "url",
        "date",
        "color",
        "point",
        "size",
        "rect",
        "vector2d",
        "vector3d",
        "vector4d",
        "quaternion",
        "matrix4x4",
    ];

    fn of(type_name: Option<&str>) -> Declared {
        match type_name {
            Some("font") => Declared::Font,
            Some(name) if Declared::VALUES.contains(&name) => Declared::Value,
            _ => Declared::Other,
        }
    }
}

/// What the pass knows of what a name or an expression is.
#[derive(Clone, Copy, Debug)]
enum Ty {
    /// This object, of this type: an id, or the object a binding is on.
    Exact(&'static Type),
    /// Of this type or one derived from it.
    Derived(&'static Type),
    /// A value with no members the pass renames: a number, a string, a
    /// `color`.
    Plain,
    /// A `font`, whose members [`FONT_RENAMES`] says.
    Font,
    /// The pass does not know.
    Unknown,
    /// Of the program's own type, exactly when the flag says so, else of
    /// it or one derived from it.
    Native(Native, bool),
    /// Of a type of a file of the project kept in Qt's QML
    /// ([`Root::kept`]), or one built on it: each name on it, and on what
    /// it holds, is Qt's and stays as written.
    Kept,
    /// Of this type of a module a style is built from, whose import stays
    /// as written (`T.Button` of `import QtQuick.Templates as T`), or one
    /// built on it: the table says what it has, and each name on it, and
    /// on what it holds, is Qt's and stays as written.
    AsWritten(&'static Type),
}

struct Pass<'s> {
    source: &'s str,
    /// What the file says of the signals its handlers handle.
    handlers: Handlers,
    /// The names the file wrote as `Q.Name` ([`unalias`]).
    aliased: &'s [unalias::Named],
    /// What a name means in the file.
    scope: scope::Scope<'s>,
    /// Every name the file's scripts read unqualified, or a binding's name
    /// starts with.
    read: HashSet<String>,
    /// The properties the file declares as a `font`, a `var`, a `variant`
    /// or an `alias` (`property alias face: label.font`): what a script may
    /// hold a font in.
    fonts: Vec<String>,
    /// The ids of the objects an alias gives children to, which the files
    /// that use this one write.
    given_ids: HashSet<String>,
    /// The arrangements of other files that lay out what this one writes.
    fills: Vec<group::Fills>,
    /// The properties the file declares, and whether each is an `int`: a
    /// count `plural` reads as Qt does (docs/DIALECT.md §4.13).
    ints: Vec<(String, bool)>,
    /// The properties declared on an object with an id, by that id, and
    /// what each holds: what a script reads off `id.name` when no type of
    /// Qt's in sight has the member.
    id_typed: Vec<(String, String, Declared)>,
    /// What the scope object declares, and what each holds, as
    /// [`Self::declared`] names them.
    here_typed: Vec<(String, Declared)>,
    /// What the root object of the file or of its inline component
    /// declares, and what each holds.
    root_typed: Vec<(String, Declared)>,
    changes: Vec<Change>,
    /// The `ListModel`s with ids, and the rows they give.
    listed: Vec<(String, Rows)>,
    /// The rows of the view whose delegate the next object is.
    given: Option<Rows>,
    /// The rows of the view the pass is in, which a `DelegateChoice` or a
    /// `Component` hands its delegate.
    view_rows: Option<Rows>,
    /// The delegate the pass is in.
    delegate: Option<Delegate>,
    /// The `Component`s views are given by id alone, and those views' rows.
    by_id: Vec<(String, Rows)>,
    /// Whether the pass is in a `Component` that is no view's delegate the
    /// file shows.
    loose: bool,
    /// What the object whose members an unqualified name is first has.
    scope_owns: Owns,
    /// What the root of the file, or of the inline component, has.
    root_owns: Owns,
    /// The file's name without `.qml`, when the pass may write a module
    /// beside it.
    stem: Option<&'s str>,
    /// Its constant `ListModel`s, written as lists.
    tables: Vec<tables::Table>,
    /// What the scope object declares: an unqualified name it declares is
    /// its own, before the root's.
    declared: Vec<String>,
    /// What the files of the project the object's type is declare
    /// ([`Scope::declared_by`]): a member of them set on it is its own.
    built: Vec<String>,
    /// The members of `Qt` that `Ljos.Core` has under its own names.
    members: qt_members::Members,
    /// What rules copy into an object they make, written once the members
    /// of `Qt` are settled: a copy holds them lowered too.
    copies: Vec<Copied>,
    /// Where the file's root object starts.
    root_at: u32,
    /// The root object of each inline component, which is the scope of
    /// the scripts in it as the file's root is of the file's.
    inline_roots: Vec<Span>,
    /// Where a script names unqualified a member a rule asks about
    /// ([`rules::unqualified`]): a Loader's `source`, say, when one is in
    /// reach.
    unqualified: Vec<(u32, &'static str)>,
    /// What objects aimed at an id (`target: loader`) set or handle there.
    aimed: Vec<(String, String)>,
    /// What an animation here moves when it names no target.
    animating: Animating,
    /// What the file's `PropertyChanges` set: the id of the object, where
    /// it is one, and the member.
    changed: Vec<(Option<String>, String)>,
    /// What writing requests as `fetch` edits ([`rules::network::request`]).
    requests: Vec<Range<usize>>,
    /// The file's translated texts, written as Ljós's.
    messages: messages::Messages,
    /// The calls the file's messages were written from.
    translated: Vec<Translated>,
    /// The values the file's messages say in another place.
    filled: messages::Filled,
    /// Where the file's strings and comments are: a word there is no name.
    quoted: Vec<Range<usize>>,
    /// The values of a style's attached type (`Material`, `Universal`) the
    /// file sets, the style, and what the member of Ljós's appearance each
    /// is set on holds: the style's keys there are written as Ljós's
    /// values ([`rules::controls::Look`]).
    look_values: Vec<(Range<usize>, Look, rules::controls::Holds)>,
    /// Where the pass is asked for every reason the file is kept
    /// ([`reasons`]): each reason past the first, as the pass goes on past
    /// it to the next member.
    every: Option<Vec<Kept>>,
}

type Step = Result<(), Kept>;

impl<'s> Pass<'s> {
    /// Writes the file's translated texts as Ljós's, where `t`, `plural`
    /// and `msg` would be `Ljos.Core`'s. DECISION: where the pass cannot
    /// tell (an object of a type it does not know, or a delegate, whose
    /// row's roles come first), they stay Qt's and still run, as `Qt`'s
    /// members do; where the name is another of the file, the file is kept.
    fn messages(&mut self, members: &qt_members::Members) -> Step {
        let messages = std::mem::take(&mut self.messages);
        if !members.sure() {
            return Ok(());
        }
        if let Some(kept) = messages.kept {
            return Err(kept);
        }
        let written: Vec<Range<usize>> = messages.changes.iter().map(|c| c.range.clone()).collect();
        for &(name, at) in &messages.names {
            let own = |at: &usize| {
                written.iter().any(|r| r.contains(at)) || self.quoted.iter().any(|r| r.contains(at))
            };
            if members
                .hider(
                    self.source,
                    name,
                    self.scope.natives,
                    |n| self.scope.may_be_beside(n),
                    own,
                )
                .is_some()
            {
                return Err(Kept {
                    cause: Message::Taken { name }.into(),
                    at,
                });
            }
        }
        if !messages.names.is_empty() {
            self.scope.modules.names(Ljos::Core);
        }
        self.changes.extend(messages.changes);
        self.filled = messages.filled;
        self.translated = messages.translated;
        Ok(())
    }

    /// Whether the file imports a Qt module the pass lowers, one whose
    /// import takes a line, and so has something to lower.
    /// Each name the file wrote as `Q.Name` is, written as `Name`, the
    /// type of Qt's it was: no import after Qt's has another of that name.
    fn unaliased(&self) -> Result<(), Kept> {
        // Looking a name up says the file names it, which the look alone
        // does not: the lowered file imports what it names as it would
        // written without `Q.`.
        let named = self.scope.modules.named_so_far();
        let found = self.aliased.iter().try_for_each(|aliased| {
            match self.scope.ty(&aliased.name, aliased.at, 0)? {
                Ty::Exact(ty) if std::ptr::eq(ty, aliased.ty) => Ok(()),
                _ => Err(Kept {
                    cause: Aliased::Shadowed {
                        name: aliased.name.clone(),
                        qualifier: aliased.qualifier.clone(),
                    }
                    .into(),
                    at: aliased.at,
                }),
            }
        });
        self.scope.modules.restore(named);
        found
    }

    fn document(&mut self, document: &LjosDocument<'_>) -> Result<bool, Kept> {
        let qt_imports = self.scope.read(&document.imports, self.every.as_mut())?;
        let lines = modules::lines(&qt_imports.iter().map(|(row, _)| *row).collect::<Vec<_>>());
        let own = |ljos: Ljos| lines.contains(&modules::Line::Takes(ljos));
        // `QtQuick`'s line, else `QtQml`'s, else that of the first import
        // that takes one: a file of the controls alone has it on theirs.
        let shared = [Ljos::Ui, Ljos::Core]
            .into_iter()
            .find(|l| own(*l))
            .or_else(|| {
                lines.iter().find_map(|line| match line {
                    modules::Line::Takes(ljos) => Some(*ljos),
                    modules::Line::Emptied => None,
                })
            });
        let Some(shared) = shared else {
            return Ok(false);
        };
        // Only once there is something to lower: a file in Ljós's API
        // alone imports what the pass writes and is no one's to keep.
        let beside = self.scope.beside_what_it_lowers_to();
        self.read_on(beside)?;
        if self.stem.is_some() {
            let quick = self.scope.modules.quick();
            self.tables = tables::tables(self.source, &document.root, &|name| {
                quick.type_named(name).is_some()
            });
        }
        self.collect(&document.root);
        let unaliased = self.unaliased();
        self.read_on(unaliased)?;
        let mut names = gesture::Names::default();
        names.object(&document.root);
        self.read = names.0;
        let by_id = given::by_id(
            &document.root,
            &|o| self.is_view(o),
            &self.listed,
            &self.table_starts(),
        )
        .into_iter()
        .filter(|(id, _)| matches!(self.scope.id(id), Some(Ty::Exact(t)) if t.name == "Component"))
        .collect();
        self.by_id = by_id;
        let root = self.object_type(&document.root);
        let root = self.or_unknown(root)?;
        self.root_owns = self.owns(&document.root, root);
        self.root_typed = typed(&document.root);
        let done = self.object(&document.root, root, root, true);
        self.read_on(done)?;
        let members = std::mem::take(&mut self.members);
        let messages = self.messages(&members);
        self.read_on(messages)?;
        let settled = match members.settle(self.source, self.scope.natives, |name| {
            self.scope.may_be_beside(name)
        }) {
            Ok(settled) => settled,
            // What is lowered rests on the members settled: with every
            // reason noted, the file is kept and there is nothing to write.
            Err(kept) => {
                for kept in kept {
                    self.read_on(Err(kept))?;
                }
                let waits = self.scope.core_waits();
                self.read_on(waits)?;
                return Ok(true);
            }
        };
        let lowered: Vec<Change> = settled
            .changes
            .iter()
            .map(|(range, text)| Change {
                range: range.clone(),
                replacement: text.clone(),
            })
            .collect();
        // What a rule replaced is gone from where it was: a member of `Qt`
        // in it is lowered in the copy alone.
        let replaced: Vec<Range<usize>> = self
            .copies
            .iter()
            .flat_map(|c| c.replaced.iter().cloned())
            .collect();
        // What a copy writes of its own: the rest is the file's text.
        let mut written = self.changes.clone();
        for copied in std::mem::take(&mut self.copies) {
            let mut made = copied.made;
            made.extend(
                lowered
                    .iter()
                    .filter(|c| copied.ranges.iter().any(|r| rules::within(&c.range, r)))
                    .cloned(),
            );
            written.push(Change {
                range: copied.end..copied.end,
                replacement: copied.into.to_owned(),
            });
            written.extend(made.iter().cloned());
            let texts: Vec<String> = copied
                .ranges
                .iter()
                .map(|range| rules::lowered_text(self.source, range, &made))
                .collect();
            self.change(
                copied.end..copied.end,
                format!(" {} {{ {} }}", copied.into, texts.join("; ")),
            );
        }
        for change in lowered {
            if !replaced.iter().any(|r| rules::within(&change.range, r)) {
                written.push(change.clone());
                self.changes.push(change);
            }
        }
        if settled.core {
            self.scope.modules.names(Ljos::Core);
        }
        // Only now is it known whether the lowered file imports Ljos.Core.
        let waits = self.scope.core_waits();
        self.read_on(waits)?;
        for kept in self.taken_names(&written) {
            self.read_on(Err(kept))?;
        }
        // On the import's line, so every line stays where it was. Each Qt
        // import takes the line of the Ljós module it lowers to, or is
        // emptied ([`modules::lines`]). The `shared` line has the pragma
        // and the Ljós modules the file names a type of that no import of
        // its lowers to: a file that makes a model imports `Ljos.Models`
        // there, and one a child of a type of another file may be given a
        // `Layout` in, `Ljos.Layout`.
        // A file whose constant tables are typed lists imports their rows
        // module on that line too.
        let mut rows = match (self.stem, self.tables.is_empty()) {
            (Some(stem), false) => {
                format!("; import \"{}\" as {}", rows_module(stem), tables::ALIAS)
            }
            _ => String::new(),
        };
        if settled.qualified {
            rows.push_str(&format!(
                "; import {} as {}",
                Ljos::Core.uri(),
                qt_members::QUALIFIER
            ));
        }
        for ((_, span), line) in qt_imports.iter().zip(&lines) {
            // A Ljós module the file imports itself keeps that import: the
            // lowered file imports it once.
            let imported = |ljos: Ljos| self.scope.imports_ljos(ljos);
            let import = match line {
                modules::Line::Takes(ljos) if *ljos == shared => {
                    let line = modules::shared_line(
                        shared,
                        own,
                        |ljos| self.scope.modules.is_named(ljos),
                        imported,
                    );
                    format!("{line}{rows}")
                }
                modules::Line::Takes(ljos) if imported(*ljos) => String::new(),
                modules::Line::Takes(ljos) => format!("import {}", ljos.uri()),
                modules::Line::Emptied => String::new(),
            };
            // An import written over two lines leaves the first empty, so the
            // lines below stay where they were.
            let range = span.start as usize..span.end as usize;
            let breaks = "\n".repeat(self.source[range.clone()].matches('\n').count());
            let end = if import.is_empty() {
                ""
            } else {
                semicolon_kept(self.source, range.end)
            };
            self.change(range, format!("{breaks}{import}{end}"));
        }
        let edits: Vec<Change> = self
            .tables
            .iter()
            .flat_map(|t| t.changes.iter().cloned())
            .collect();
        self.changes.extend(edits);
        Ok(true)
    }

    /// Where the names of Ljós's types that `written` brings into the file
    /// are something else in it, in the order of the file. Every rule's
    /// text is looked at here, so none has to ask for itself.
    fn taken_names(&self, written: &[Change]) -> Vec<Kept> {
        let mut found: Vec<(usize, &str, Taker)> = Vec::new();
        for change in written {
            let was: Vec<&str> = type_words(&self.source[change.range.clone()]).collect();
            let now: Vec<&str> = type_words(&change.replacement).collect();
            for name in &now {
                // What the replaced text said already is the file's own.
                let times = |of: &[&str]| of.iter().filter(|n| *n == name).count();
                let at = change.range.start;
                if times(&now) > times(&was)
                    && !found.iter().any(|(a, n, _)| *a == at && n == name)
                    && let Some(by) = self.scope.taken(name, at)
                {
                    found.push((at, *name, by));
                }
            }
        }
        found.sort_by_key(|(at, ..)| *at);
        found
            .into_iter()
            .map(|(at, name, by)| {
                let name = name.to_owned();
                self.no(Cause::NameTaken { name, by }, at)
            })
            .collect()
    }

    /// Whether `object` is of a type that shows a model with a delegate.
    fn is_view(&self, object: &LjosObject<'_>) -> bool {
        let Some(name) = object.type_name.as_simple() else {
            return false;
        };
        matches!(
            self.named_type(name, 0, 0),
            Ok(Ty::Exact(t) | Ty::Derived(t))
                if t.property("model").is_some() && t.property("delegate").is_some()
        )
    }

    /// What keeps the file, `done`; asked for every reason ([`reasons`]),
    /// it is noted and the pass reads on.
    fn read_on(&mut self, done: Result<(), Kept>) -> Result<(), Kept> {
        match (done, &mut self.every) {
            (Err(kept), Some(every)) => {
                every.push(kept);
                Ok(())
            }
            (done, _) => done,
        }
    }

    /// The type an object is, `ty`, or where that keeps the file and the
    /// pass is asked for every reason, a type not known: what is inside the
    /// object is read on as an unknown type's.
    fn or_unknown(&mut self, ty: Result<Ty, Kept>) -> Result<Ty, Kept> {
        match ty {
            Ok(ty) => Ok(ty),
            Err(kept) => self.read_on(Err(kept)).map(|()| Ty::Unknown),
        }
    }

    fn no(&self, cause: impl Into<Cause>, at: usize) -> Kept {
        Kept {
            cause: cause.into(),
            at,
        }
    }

    fn change(&mut self, range: Range<usize>, replacement: impl Into<String>) {
        self.changes.push(Change {
            range,
            replacement: replacement.into(),
        });
    }

    /// The ids and inline components, before anything refers to them.
    fn collect(&mut self, object: &LjosObject<'_>) {
        let aimed_at = object.members.iter().find_map(|member| match member {
            LjosMember::Binding(LjosBinding {
                name,
                value: LjosBindingValue::Expression(Expression::Identifier(id)),
                ..
            }) if name.as_simple() == Some("target") => Some(id.name.to_string()),
            _ => None,
        });
        if object.type_name.as_simple() == Some("PropertyChanges") {
            self.collect_changed(object, aimed_at.as_deref());
        }
        if let Some(id) = aimed_at {
            for member in &object.members {
                let name = match member {
                    LjosMember::Binding(binding) => binding.name.parts[0].to_string(),
                    LjosMember::Function(function) => match &function.id {
                        Some(name) => name.name.to_string(),
                        None => continue,
                    },
                    _ => continue,
                };
                self.aimed.push((id.clone(), name));
            }
        }
        for member in &object.members {
            match member {
                LjosMember::Binding(binding) => {
                    if binding.name.as_simple() == Some("id")
                        && let LjosBindingValue::Expression(Expression::Identifier(id)) =
                            &binding.value
                    {
                        let ty = self.object_type(object).unwrap_or(Ty::Unknown);
                        self.scope.ids.push((id.name.to_string(), ty));
                    }
                    self.collect_value(&binding.value);
                }
                LjosMember::Property(property) => {
                    if let Some(type_name) = &property.type_name
                        && matches!(
                            type_name.name.as_simple(),
                            Some("font" | "var" | "variant" | "alias")
                        )
                    {
                        self.fonts.push(property.name.name.to_string());
                    }
                    if let Some(type_name) = &property.type_name {
                        if let Some(id) = object_id(object) {
                            self.id_typed.push((
                                id.to_owned(),
                                property.name.name.to_string(),
                                Declared::of(type_name.name.as_simple()),
                            ));
                        }
                        self.ints.push((
                            property.name.name.to_string(),
                            type_name.name.as_simple() == Some("int"),
                        ));
                    }
                    if let Some((id, through)) = aliased_member(property)
                        && holds_children(through)
                    {
                        self.given_ids.insert(id.to_owned());
                    }
                    if let Some(value) = &property.value {
                        self.collect_value(value);
                    }
                }
                LjosMember::Object(child) if self.is_table(child) => {
                    // A list of objects, which is not looked into.
                    if let Some(id) = object_id(child) {
                        self.scope.ids.push((id.to_owned(), Ty::Plain));
                        self.listed.push((id.to_owned(), Rows::Roles));
                    }
                }
                LjosMember::Object(child) => {
                    if child.type_name.as_simple() == Some("ListModel")
                        && let Some(id) = object_id(child)
                    {
                        let rows = rows::of_roles(rows::listed_roles(child), true);
                        self.listed.push((id.to_owned(), rows));
                    }
                    self.collect(child);
                }
                LjosMember::InlineComponent(component) => {
                    self.scope
                        .inline
                        .push((component.name.name.to_string(), Root::of(&component.object)));
                    self.inline_roots.push(component.object.span);
                    self.collect(&component.object);
                }
                LjosMember::Signal(_) | LjosMember::Function(_) | LjosMember::Enum(_) => {}
            }
        }
    }

    /// What a `PropertyChanges` sets, on its `target` or, without one, on
    /// the id each member is written through (`box.width: 30`).
    fn collect_changed(&mut self, object: &LjosObject<'_>, target: Option<&str>) {
        let targeted = object.members.iter().any(|member| {
            matches!(member, LjosMember::Binding(b) if b.name.as_simple() == Some("target"))
        });
        for member in &object.members {
            let LjosMember::Binding(binding) = member else {
                continue;
            };
            let parts = &binding.name.parts;
            let set = if targeted {
                if matches!(parts[0], "target" | "explicit" | "restoreEntryValues") {
                    continue;
                }
                // A target that is not an id: what it is, the file does
                // not say.
                (target.map(str::to_owned), parts[0].to_string())
            } else if let [id, name, ..] = parts.as_slice() {
                (Some(id.to_string()), name.to_string())
            } else {
                continue;
            };
            self.changed.push(set);
        }
    }

    fn collect_value(&mut self, value: &LjosBindingValue<'_>) {
        match value {
            LjosBindingValue::Object(object) if self.is_table(object) => {}
            LjosBindingValue::Object(object) => self.collect(object),
            LjosBindingValue::Objects(objects) => objects.iter().for_each(|o| self.collect(o)),
            LjosBindingValue::Expression(_) | LjosBindingValue::Statement(_) => {}
        }
    }

    /// Whether `object` is a constant `ListModel` the pass writes as a list.
    fn is_table(&self, object: &LjosObject<'_>) -> bool {
        self.tables.iter().any(|t| t.at == object.span.start)
    }

    /// Where the tables written as lists start.
    fn table_starts(&self) -> Vec<u32> {
        self.tables.iter().map(|t| t.at).collect()
    }

    /// The type an object is made as, renaming it in the text when Ljós
    /// calls it otherwise. A grouped property (`font { }`) is no type.
    fn object_type(&mut self, object: &LjosObject<'_>) -> Result<Ty, Kept> {
        let Some(name) = object.type_name.as_simple() else {
            // `T.Button` of a module imported under `T` whose import stays
            // as written: the name stays too.
            let written = object.type_name.to_string();
            let at = object.type_name.span.start as usize;
            return match written.split_once('.') {
                Some((qualifier, name)) if !name.contains('.') => {
                    match self.scope.qualified_type(qualifier, name) {
                        Some(ty) => Ok(ty),
                        None => Err(self.no(Cause::QualifiedType { name: written }, at)),
                    }
                }
                _ => Err(self.no(Cause::QualifiedType { name: written }, at)),
            };
        };
        if name.starts_with(|c: char| c.is_ascii_lowercase()) {
            return Ok(Ty::Plain);
        }
        let at = object.type_name.span;
        let ty = self.named_type(name, at.start as usize, 0)?;
        if let Some(new) = self.scope.renamed_type(name) {
            self.change(at.start as usize..at.end as usize, new);
        } else if name != "GridLayout"
            && matches!(ty, Ty::Exact(t) if t.module == "QtQuick.Layouts")
            && let Some(new) = rules::layout::new_name(name)
        {
            self.change(at.start as usize..at.end as usize, new);
        }
        Ok(ty)
    }
    /// The type `name` is in this file ([`Scope::ty`]).
    fn named_type(&self, name: &str, at: usize, depth: usize) -> Result<Ty, Kept> {
        self.scope.ty(name, at, depth)
    }

    /// The Ljós type that declares `name` final for an object of type `on`,
    /// written as `written`, once lowered, where it is one: `Item`'s
    /// `right`, say.
    fn final_owner(&self, on: Ty, written: Option<&str>, name: &str) -> Option<&'static str> {
        let qt = match on {
            Ty::Exact(t) | Ty::Derived(t) => t,
            Ty::Native(native, _) => self.scope.toolkit_base(native)?,
            // Ljós reads a file kept in Qt's QML as built on what its root
            // is, whose final members it has.
            Ty::Kept => self.scope.kept_base(written?)?,
            // Kept as written, it is the table's type, whose import stays.
            Ty::AsWritten(t) => return final_in(t, name),
            Ty::Plain | Ty::Font | Ty::Unknown => return None,
        };
        // Of the Ljós modules, as a lowered file's import lines name them: a
        // control is `Ljos.Controls.Basic`'s. A file of the project built on
        // one is so though this file does not import it.
        let ljos = rules::new_name(qt.name).unwrap_or(qt.name);
        let lowered = Ljos::ALL.into_iter().find_map(|of| {
            self.scope
                .modules
                .ljos(of)
                .or_else(|| qt_types::module(of.uri()))?
                .type_named(ljos)
        })?;
        final_in(lowered, name)
    }

    /// Lowers `object`, of type `ty`, whose unqualified names are looked up
    /// on `scope` (itself, or for a group the object it is a group of) and
    /// then on the file's root, `root`. `a_root` when what uses or holds it
    /// may size it, which the file does not show: the root of the file, of
    /// an inline component or of a `Component`, or an object given as a
    /// value (a `Loader` sizes its `sourceComponent`'s).
    fn object(&mut self, object: &LjosObject<'_>, ty: Ty, root: Ty, a_root: bool) -> Step {
        match ty {
            Ty::Exact(t) | Ty::Derived(t) => {
                self.members.object_type(t);
                // The lowered file's object is Ljós's, whose members are
                // in sight there.
                let ljos = rules::new_name(t.name).unwrap_or(t.name);
                if let Some(t) = [Ljos::Ui, Ljos::Core, Ljos::Layout]
                    .into_iter()
                    .find_map(|of| self.scope.modules.ljos(of)?.type_named(ljos))
                {
                    self.members.object_type(t);
                }
                if holds_a_delegate(t, object) {
                    self.members.delegate();
                }
            }
            // What the program's type has is in its description, and in
            // Qt's table as far as the toolkit type it is built on.
            Ty::Native(native, _) => {
                self.members.native(native);
                if let Some(base) = self.scope.toolkit_base(native) {
                    self.members.object_type(base);
                    if holds_a_delegate(base, object) {
                        self.members.delegate();
                    }
                }
            }
            Ty::AsWritten(t) => {
                self.members.object_type(t);
                if holds_a_delegate(t, object) {
                    self.members.delegate();
                }
            }
            Ty::Unknown | Ty::Kept => self.members.unknown_type(&object.type_name.to_string()),
            Ty::Plain | Ty::Font => {}
        }
        // A `Component` a view is given by id is its delegate as if it
        // were written in the view's `delegate:`.
        let given = self.given.take().or_else(|| match ty {
            Ty::Exact(t) if t.name == "Component" => {
                let id = object_id(object)?;
                let (_, rows) = self.by_id.iter().find(|(given, _)| *given == id)?;
                Some(rows.clone())
            }
            _ => None,
        });
        let saved = (
            self.delegate.clone(),
            self.scope_owns,
            self.view_rows.clone(),
            self.root_owns,
            self.loose,
            self.animating,
        );
        self.animating = animating(ty, self.animating);
        let done = self.object_in(object, ty, root, a_root, given);
        (
            self.delegate,
            self.scope_owns,
            self.view_rows,
            self.root_owns,
            self.loose,
            self.animating,
        ) = saved;
        done
    }

    /// [`Self::object`], given the rows of the view it is a delegate of.
    fn object_in(
        &mut self,
        object: &LjosObject<'_>,
        ty: Ty,
        root: Ty,
        a_root: bool,
        given: Option<Rows>,
    ) -> Step {
        let named = |names: &[&str]| matches!(ty, Ty::Exact(t) if names.contains(&t.name));
        // What hands a delegate on rather than being it.
        let carrier = given.is_some() && named(&["Component", "DelegateChooser", "DelegateChoice"]);
        if given.is_none() && named(&["Component"]) {
            self.loose = true;
        }
        let owns = self.owns(object, ty);
        match given {
            Some(rows) if carrier => self.view_rows = Some(rows),
            Some(rows) => self.delegate = Some(Delegate { rows, owns }),
            // A component made in the delegate: its root hides the row too.
            None if a_root => {
                if let Some(d) = &mut self.delegate {
                    d.owns = d.owns.or(owns);
                }
            }
            None => {}
        }
        if !matches!(ty, Ty::Plain) {
            self.scope_owns = owns;
        }
        let gives_rows =
            |t: &'static Type| t.property("model").is_some() && t.property("delegate").is_some();
        if let Ty::Exact(t) | Ty::Derived(t) = ty
            && gives_rows(t)
        {
            self.view_rows = Some(rows::of_view(object, &self.listed, &self.table_starts()));
        }
        let delegates_inside = match ty {
            Ty::Exact(t) | Ty::Derived(t) => {
                t.default_property() == Some("delegate") || (carrier && t.name == "Component")
            }
            _ => false,
        };
        for rule in rules::rules_of(ty) {
            match rule.object(object, ty, a_root, self) {
                Ok(changes) => self.changes.extend(changes),
                Err(kept) => self.read_on(Err(kept))?,
            }
        }
        for filled in arrange::content(object, self) {
            if filled.differs {
                self.fills.push(group::Fills {
                    through: filled.content.through,
                    qt: filled.content.qt.name,
                    ljos: filled.ljos,
                });
            }
            match filled.done {
                Ok(changes) if changes.is_empty() => {}
                Ok(changes) => {
                    // The file may import nothing else of the layouts.
                    self.scope.modules.names(Ljos::Layout);
                    self.changes.extend(changes);
                }
                Err(kept) => self.read_on(Err(kept))?,
            }
        }
        let scope = match ty {
            Ty::Plain => root,
            other => other,
        };
        // A group's names are the object's it is a group of.
        let outer = (!matches!(ty, Ty::Plain)).then(|| {
            (
                std::mem::replace(&mut self.declared, declared(object)),
                std::mem::replace(&mut self.here_typed, typed(object)),
            )
        });
        let built = match (ty, object.type_name.as_simple()) {
            (Ty::Derived(_) | Ty::Native(_, false), Some(name)) => self.scope.declared_by(name),
            _ => Vec::new(),
        };
        let built = std::mem::replace(&mut self.built, built);
        let aim = rules::rules_of(ty).find_map(|rule| rule.aim(object, ty, self));
        let prefix = aim
            .as_ref()
            .and_then(|aim| aim.through.as_ref())
            .map(|through| {
                self.change(through.taken_out.clone(), "");
                through.id.as_str()
            });
        let own = match aim.as_ref().map(|aim| aim.aimed) {
            Some(rules::Aimed::All { own, .. }) => own,
            _ => &[],
        };
        // A member the pass cannot lower keeps the file; asked for every
        // reason ([`reasons`]), it is noted and the next member is read.
        macro_rules! step {
            ($e:expr) => {
                match $e {
                    Ok(v) => v,
                    Err(kept) => match &mut self.every {
                        Some(every) => {
                            every.push(kept);
                            continue;
                        }
                        None => return Err(kept),
                    },
                }
            };
        }
        let names = binding_names(object);
        for (index, member) in object.members.iter().enumerate() {
            match member {
                LjosMember::Object(child) if self.is_table(child) => {}
                LjosMember::Object(child)
                    if let Some(written) = rules::rules_of(ty)
                        .find_map(|rule| rule.child(object, ty, index, self)) =>
                {
                    step!(self.child(child, written, root));
                }
                LjosMember::Object(child) => {
                    if prefix.is_some() {
                        step!(Err::<(), Kept>(self.no(
                            Cause::ThroughTarget {
                                what: format!("`{} {{ … }}`", child.type_name),
                            },
                            child.type_name.span.start as usize,
                        )));
                    }
                    let on = match &aim {
                        Some(aim) if matches!(aim.aimed, rules::Aimed::All { .. }) => aim.at,
                        _ => scope,
                    };
                    if let Some(group) = child.type_name.as_simple()
                        && group.starts_with(|c: char| c.is_ascii_lowercase())
                    {
                        let group_ty = match &aim {
                            Some(aim) if matches!(aim.aimed, rules::Aimed::All { .. }) => {
                                member_ty(on, group)
                            }
                            _ => self.member_or_declared(on, group),
                        };
                        if matches!(group_ty, Ty::Font) || group == "font" {
                            step!(self.font_group(child, group, group_ty, scope, root, &names));
                            continue;
                        }
                    }
                    let child_ty = self.object_type(child);
                    let child_ty = self.or_unknown(child_ty)?;
                    let child_root = if matches!(child_ty, Ty::Plain) {
                        scope
                    } else {
                        root
                    };
                    let made = matches!(ty, Ty::Exact(t) if t.name == "Component");
                    if delegates_inside && !matches!(child_ty, Ty::Plain) {
                        self.given = Some(self.view_rows.clone().unwrap_or(Rows::Unknown));
                    }
                    // `Behavior on color`: a member of this object, which
                    // what the child animates is too.
                    let animating = self.animating;
                    if let Some(on) = &child.on {
                        step!(self.member_name(on, scope, "a value source's target"));
                        // On a member of a group (`border.color`) a name is
                        // the group's, which the pass does not type here.
                        self.animating = match on.as_simple() {
                            Some(_) => Animating::On(scope),
                            None => Animating::None,
                        };
                    }
                    let done = self.object(child, child_ty, child_root, made);
                    self.animating = animating;
                    step!(done);
                }
                LjosMember::Binding(binding) => {
                    if binding.name.as_simple() == Some("delegate") {
                        self.members.delegate();
                    }
                    let made = self.changes.len();
                    let animating = self.animating;
                    if binding.name.as_simple() == Some("transitions") {
                        self.animating = Animating::Transitions;
                    }
                    let done = self.binding(binding, ty, scope, root, aim.as_ref(), &names);
                    self.animating = animating;
                    step!(done);
                    if let Some(id) = prefix {
                        step!(self.prefix(binding, id, own, made));
                    }
                }
                LjosMember::Property(property) => {
                    let name = property.name.name.as_str();
                    self.members
                        .typed(property.span.start as usize..property.name.span.start as usize);
                    self.members.declared(name);
                    if let (Some(type_name), Some(LjosBindingValue::Expression(value))) =
                        (&property.type_name, &property.value)
                        && type_name.name.as_simple() == Some("color")
                    {
                        let span = value.span();
                        self.members.colour(span.start as usize..span.end as usize);
                    }
                    if self
                        .scope
                        .renames_on(scope)
                        .is_some_and(|r| r.iter().any(|(o, n)| *o == name || *n == name))
                    {
                        step!(Err::<(), Kept>(self.no(
                            Cause::DeclaresRenamed {
                                name: name.to_owned(),
                            },
                            property.span.start as usize,
                        )));
                    }
                    // Ljós refuses a declaration that overrides a final member;
                    // renaming it would also rename every use in files the
                    // pass does not read. `required name` declares nothing.
                    if property.type_name.is_some()
                        && let Some(owner) =
                            self.final_owner(scope, object.type_name.as_simple(), name)
                    {
                        step!(Err::<(), Kept>(self.no(
                            Cause::DeclaresFinal {
                                name: name.to_owned(),
                                owner: owner.to_owned(),
                            },
                            property.span.start as usize,
                        )));
                    }
                    if let Some(type_name) = &property.type_name {
                        if let Some(simple) = type_name.name.as_simple()
                            && matches!(simple, "var" | "variant")
                        {
                            let span = type_name.name.span;
                            self.change(span.start as usize..span.end as usize, "unknown");
                        }
                        step!(self.written_type(type_name));
                    }
                    if let Some(value) = &property.value {
                        step!(self.value(value, scope, root));
                    }
                }
                LjosMember::Function(function) => {
                    let name = function.id.as_ref().map(|id| id.name.as_str());
                    if let Some(name) = name {
                        self.members.declared(name);
                    }
                    if let Some(aim) = &aim
                        && matches!(aim.aimed, rules::Aimed::Handlers)
                        && let (Some(name), Some(span)) =
                            (name, function.id.as_ref().map(|id| id.span))
                    {
                        step!(self.handler_name(
                            name,
                            span.start as usize..span.end as usize,
                            aim.at
                        ));
                    }
                    step!(self.script(scope, root, Node::Function(function)));
                }
                LjosMember::InlineComponent(component) => {
                    // Asked for every reason, a base not known is read as
                    // an unknown type's, and what is inside it read on.
                    let ty = self.object_type(&component.object);
                    let ty = step!(self.or_unknown(ty));
                    // Its own file, as far as names go.
                    let (delegate, root_owns) = (self.delegate.take(), self.root_owns);
                    let loose = std::mem::take(&mut self.loose);
                    self.root_owns = self.owns(&component.object, ty);
                    let root_typed =
                        std::mem::replace(&mut self.root_typed, typed(&component.object));
                    let done = self.object(&component.object, ty, ty, true);
                    (self.delegate, self.root_owns, self.loose) = (delegate, root_owns, loose);
                    self.root_typed = root_typed;
                    step!(done);
                }
                LjosMember::Signal(signal) => {
                    for param in &signal.params {
                        if let Some(type_name) = &param.type_name {
                            step!(self.written_type(type_name));
                        }
                    }
                }
                LjosMember::Enum(_) => {}
            }
        }
        if let Some((declared, typed)) = outer {
            (self.declared, self.here_typed) = (declared, typed);
        }
        self.built = built;
        Ok(())
    }

    /// A type the file writes, a property's or a signal argument's, is one
    /// it names as much as one it makes: renamed as one is, and had from
    /// the module that has it (`property QtObject o` imports `Ljos.Core`).
    /// A value type (`int`, `font`) and a dotted name, an enum's or a
    /// module's, are not types of either module.
    fn written_type(&mut self, type_name: &LjosTypeName<'_>) -> Result<(), Kept> {
        let Some(name) = type_name.name.as_simple() else {
            return Ok(());
        };
        if !name.starts_with(|c: char| c.is_ascii_uppercase()) {
            return Ok(());
        }
        let at = type_name.name.span;
        if let Some(new) = self.scope.renamed_type(name) {
            self.change(at.start as usize..at.end as usize, new);
        }
        self.named_type(name, at.start as usize, 0).map(|_| ())
    }

    /// Lowers `child` as the pass would, then makes it what a rule
    /// `written` it as.
    fn child(&mut self, child: &LjosObject<'_>, written: rules::Child, root: Ty) -> Step {
        let before = self.changes.len();
        let ty = self.object_type(child);
        let ty = self.or_unknown(ty)?;
        self.object(child, ty, root, false)?;
        let made = self.changes.split_off(before);
        self.changes.extend(made.iter().cloned());
        // Collecting the ids renamed the child's type already.
        self.changes.retain(|c| {
            !written
                .replace
                .iter()
                .any(|(r, _)| rules::within(&c.range, r))
        });
        let replaced: Vec<Range<usize>> = written.replace.iter().map(|(r, _)| r.clone()).collect();
        for (range, text) in written.replace {
            self.change(range, text);
        }
        if !written.copies.is_empty() {
            self.copies.push(Copied {
                ranges: written.copies,
                made,
                replaced,
                end: written.end,
                into: written.copied_into,
            });
        }
        Ok(())
    }

    /// Writes `id`, the target a rule aims an object at, into a binding of
    /// it: `width: 30` is `box.width: 30`, `onClicked` `box.onClicked`.
    /// The object's `own` names stay its own. What the pass renamed of it
    /// since `made` is renamed under the id too.
    fn prefix(&mut self, binding: &LjosBinding<'_>, id: &str, own: &[&str], made: usize) -> Step {
        let name = &binding.name;
        let first = name.parts[0];
        if first == "id" || own.contains(&first) {
            return Ok(());
        }
        if first.starts_with(|c: char| c.is_ascii_uppercase()) {
            return Err(self.no(
                Cause::ThroughTarget {
                    what: format!("`{name}`"),
                },
                name.span.start as usize,
            ));
        }
        if name.parts.len() > 1 && self.scope.id(first).is_some() {
            // Already through an id: `target: a; b.width: 3`.
            return Ok(());
        }
        let span = name.span.start as usize..name.span.end as usize;
        let start = span.start;
        match self.changes[made..]
            .iter_mut()
            .find(|c| c.range.start == start)
        {
            Some(renamed) => renamed.replacement = format!("{id}.{}", renamed.replacement),
            None => self.change(start..start, format!("{id}.")),
        }
        Ok(())
    }

    fn binding(
        &mut self,
        binding: &LjosBinding<'_>,
        ty: Ty,
        scope: Ty,
        root: Ty,
        aim: Option<&rules::Aim>,
        names: &[String],
    ) -> Step {
        let name = &binding.name;
        let at = name.span.start as usize;
        let first = name.parts[0];
        // `rect.color` in a `PropertyChanges` is through an id of the
        // target's.
        let aims_all = aim.is_some_and(|aim| matches!(aim.aimed, rules::Aimed::All { .. }));
        if name.parts.len() == 1 {
            if first == "id" {
                return Ok(());
            }
            if is_grab_permissions(first) {
                if first == "grabPermissions"
                    && aim.is_none()
                    && let Some(value) = self.takes_over(binding, ty)
                {
                    let span = name.span.start as usize..name.span.end as usize;
                    self.change(span, "takeOver");
                    self.change(value, "true");
                    return Ok(());
                }
                return Err(self.no(Cause::GrabPermissions, at));
            }
            match aim.map(|aim| (aim.at, aim.aimed)) {
                // `PropertyChanges { target: rect; color: ... }` sets the
                // target's members.
                Some((at, rules::Aimed::All { own, what })) if !own.contains(&first) => {
                    self.member_name(name, at, what)?;
                }
                Some((at, rules::Aimed::Handlers)) if first.starts_with("on") => {
                    let span = name.span;
                    self.handler_name(first, span.start as usize..span.end as usize, at)?;
                }
                _ if matches!(ty, Ty::Plain) => {}
                _ if self.built_declares(first) => {}
                _ => self.member_name(name, ty, "the object")?,
            }
            // Qt's Material draws a highlighted button filled in the
            // accent; Ljós's Material button is so where it is `primary`.
            // DECISION: only what the file sets is renamed: a script that
            // reads `highlighted` reads Ljós's button's own, which is not
            // set.
            if first == "highlighted" && aim.is_none() && self.is_material_s(ty, "Button") {
                let span = name.span.start as usize..name.span.end as usize;
                self.change(span, "primary");
            }
        } else if name.parts.len() > 2 && self.scope.qualified_type(first, name.parts[1]).is_some()
        {
            // `T.Overlay.modal`: an attached object of a module imported
            // under a name, whose import stays as written or is of the
            // program's own types, is that module's, and so are its names.
        } else if first.starts_with(|c: char| c.is_ascii_uppercase()) {
            // An attached object: `Keys.onPressed`, `Component.onCompleted`,
            // and `Drag.active`, which is `DragSource.active`.
            let attached = self.named_type(first, at, 0)?;
            if let Some(look) = self.look_of(attached) {
                return self.look_attached(look, binding, scope, root);
            }
            let paged = self.scope.attached_layout(first, at)?;
            if let Some(new) = paged.or_else(|| self.scope.renamed_type(first))
                && let Some(range) = part_range(self.source, name, 0)
            {
                self.change(range, new);
            }
        } else if let Some(id) = self.scope.id(first)
            && aims_all
        {
            // `PropertyChanges { rect.color: ... }`, `{ label.font.bold: ... }`.
            self.part(name, 1, id)?;
            if name.parts.len() > 2 {
                let group = match member_ty(id, name.parts[1]) {
                    Ty::Unknown => declared_ty(
                        self.id_typed
                            .iter()
                            .filter(|(i, n, _)| i == first && n == name.parts[1])
                            .map(|(_, _, d)| *d),
                    ),
                    known => known,
                };
                self.font_part(binding, 2, group, names)?;
            }
        } else {
            // A group's member: `font.pixelSize`, on the object or on the
            // target of a `PropertyChanges`.
            let group = match aim {
                Some(aim) if aims_all => member_ty(aim.at, first),
                _ => self.member_or_declared(ty, first),
            };
            self.font_part(binding, 1, group, names)?;
        }
        if name.parts.len() == 1
            && first == "delegate"
            && matches!(binding.value, LjosBindingValue::Object(_))
            && matches!(ty, Ty::Exact(t) | Ty::Derived(t) if t.property("delegate").is_some())
        {
            self.given = Some(self.view_rows.clone().unwrap_or(Rows::Unknown));
        }
        if let LjosBindingValue::Object(object) = &binding.value
            && self.is_table(object)
        {
            return Ok(());
        }
        // `color: Qt.red`, `border.color: Qt.red`: a colour of Qt's there
        // is the colour.
        let on = match aim {
            Some(aim) if aims_all => aim.at,
            _ => ty,
        };
        let goes_to = name.parts[..name.parts.len() - 1]
            .iter()
            .fold(on, |on, part| member_ty(on, part));
        if let (Ty::Exact(t) | Ty::Derived(t), LjosBindingValue::Expression(value)) =
            (goes_to, &binding.value)
            && t.property(name.parts[name.parts.len() - 1])
                .is_some_and(|p| p.type_name == "QColor")
        {
            let span = value.span();
            self.members.colour(span.start as usize..span.end as usize);
        }
        self.value(&binding.value, scope, root)
    }

    /// The style whose attached type `ty` is (`Material`, `Universal`), of
    /// a style the file imports by name.
    fn look_of(&self, ty: Ty) -> Option<Look> {
        Look::ALL
            .into_iter()
            .find(|look| self.is_look_s(*look, ty, look.name()))
    }

    /// Whether `ty` is exactly the type `name` of the Material style the
    /// file imports by name.
    fn is_material_s(&self, ty: Ty, name: &str) -> bool {
        self.is_look_s(Look::Material, ty, name)
    }

    /// Whether `ty` is exactly the type `name` of the style `look` the
    /// file imports by name.
    fn is_look_s(&self, look: Look, ty: Ty, name: &str) -> bool {
        let of = |qt: Qt| self.scope.modules.qt(qt).and_then(|m| m.type_named(name));
        // A plain `QtQuick.Controls` import that is the style's (#1292)
        // names the style's controls, as it does in Qt where it runs.
        let plain = (self.scope.controls() == look_ljos(look))
            .then(|| of(Qt::Controls))
            .flatten();
        let Ty::Exact(ty) = ty else {
            return false;
        };
        [of(look_qt(look)), plain]
            .into_iter()
            .flatten()
            .any(|m| std::ptr::eq(ty, m))
    }

    /// `Material.theme: Material.Dark`, a style's attached theme, lowered
    /// to the appearance an item sets for itself and what is in it:
    /// `Appearance.dark: true`. The keys in its value are written as the
    /// script is walked ([`Self::look_values`]).
    fn look_attached(
        &mut self,
        look: Look,
        binding: &LjosBinding<'_>,
        scope: Ty,
        root: Ty,
    ) -> Step {
        let name = &binding.name;
        let at = name.span.start as usize;
        let member = name.parts[1..].join(".");
        let (Some((attacher, new, holds)), LjosBindingValue::Expression(value)) =
            (look.member(&member), &binding.value)
        else {
            return Err(self.no(
                Cause::LookMember {
                    look: look.name(),
                    module: look.module(),
                    member,
                },
                at,
            ));
        };
        // A colour held elsewhere is a colour still, but a theme may be
        // `System`, which a bool has nothing like.
        if holds == rules::controls::Holds::Dark && !is_theme_keys(value, look.name()) {
            return Err(self.no(
                Cause::LookTheme {
                    look: look.name(),
                    module: look.module(),
                },
                at,
            ));
        }
        // `Appearance` is a name the file did not write: where the file
        // has a type or a qualifier of that name, it would be the file's.
        if name.parts[0] != attacher
            && (self.scope.inline.iter().any(|(n, _)| n == attacher)
                || self.scope.qualifiers.iter().any(|q| q == attacher)
                || self.scope.may_be_beside(attacher).is_some())
        {
            return Err(self.no(
                Cause::LookTaken {
                    look: look.name(),
                    name: attacher,
                },
                at,
            ));
        }
        if name.parts[0] != attacher
            && let Some(range) = part_range(self.source, name, 0)
        {
            self.change(range, attacher);
        }
        if let Some(range) = part_range(self.source, name, 1) {
            self.change(range, new);
        }
        let span = value.span();
        let range = span.start as usize..span.end as usize;
        if holds == rules::controls::Holds::Colour {
            self.members.colour(range);
        }
        // Only what the value can be is a key of the style's written as
        // the member's: a key a choice tests is compared as the style's
        // still (`mode === Material.Dark`), and keeps the file.
        let mut results = Vec::new();
        results_of(value, &mut results);
        self.look_values
            .extend(results.into_iter().map(|range| (range, look, holds)));
        self.value(&binding.value, scope, root)
    }

    /// What the member `name` of the scope object, of type `on`, holds: by
    /// its type, or else by what the object declares it as, so that a
    /// binding on `textFont.pixelSize` is lowered as its reads are.
    fn member_or_declared(&self, on: Ty, name: &str) -> Ty {
        match member_ty(on, name) {
            Ty::Unknown if !matches!(on, Ty::Plain) => declared_ty(
                self.here_typed
                    .iter()
                    .filter(|(n, _)| n == name)
                    .map(|(_, d)| *d),
            ),
            known => known,
        }
    }

    /// `font { pixelSize: 14; bold: true }`, a group of `font` called
    /// `name` on an object (`font` is what the pass knows of it). `outer`
    /// are the names set on that object: its `font.weight` is the group's
    /// `weight`.
    fn font_group(
        &mut self,
        group: &LjosObject<'_>,
        name: &str,
        font: Ty,
        scope: Ty,
        root: Ty,
        outer: &[String],
    ) -> Step {
        let prefix = format!("{name}.");
        let mut names = binding_names(group);
        names.extend(
            outer
                .iter()
                .filter_map(|n| n.strip_prefix(&prefix).map(str::to_owned)),
        );
        for member in &group.members {
            if let LjosMember::Binding(binding) = member {
                self.font_part(binding, 0, font, &names)?;
                self.value(&binding.value, scope, root)?;
            }
        }
        Ok(())
    }

    /// Lowers the `index`th part of `binding`'s name when it is the last
    /// and a member of a font, `group` being what the pass knows of the
    /// part before it. `names` are the bindings beside it.
    fn font_part(
        &mut self,
        binding: &LjosBinding<'_>,
        index: usize,
        group: Ty,
        names: &[String],
    ) -> Step {
        let name = &binding.name;
        if index + 1 != name.parts.len() || !font::is_member(name.parts[index]) {
            return Ok(());
        }
        let Some(range) = part_range(self.source, name, index) else {
            return Ok(());
        };
        match group {
            Ty::Font => {}
            // A group called `font` on an object whose type is not known
            // may be one; another group of a member called so is not.
            Ty::Unknown if index == 0 || name.parts[index - 1] == "font" => {
                return Err(self.no(
                    Cause::SetOnUnknownObject {
                        name: name.to_string(),
                    },
                    range.start,
                ));
            }
            _ => return Ok(()),
        }
        let beside = |member: &str| {
            let beside: Vec<&str> = name.parts[..index]
                .iter()
                .copied()
                .chain([member])
                .collect();
            names.contains(&beside.join("."))
        };
        let written = font::written(name.parts[index], &binding.value, beside)
            .map_err(|cause| self.no(cause, range.start))?;
        if name.parts[index] == "pointSize" {
            self.members.points(range.start);
            self.scope.modules.names(Ljos::Ui);
        }
        if let Some(new) = written.name {
            self.change(range, new);
        }
        match written.value {
            font::Value::AsWritten => {}
            font::Value::Replaced { range, with } => self.change(range, with),
            font::Value::Around {
                range,
                before,
                after,
            } => {
                // Around what the expression's own renames change, so first.
                self.change(range.start..range.start, before);
                self.change(range.end..range.end, after);
            }
        }
        Ok(())
    }

    /// Renames the simple name `name` when it is a member the type `on`
    /// has under another name in Ljós.
    fn member_name(&mut self, name: &LjosQualifiedName<'_>, on: Ty, what: &'static str) -> Step {
        let Some(simple) = name.as_simple() else {
            return Ok(());
        };
        let span = name.span.start as usize..name.span.end as usize;
        if simple.starts_with("on") && simple.len() > 2 {
            return self.handler_name(simple, span, on);
        }
        match self.member(simple, on) {
            Rename::To(new) => self.change(span, new),
            Rename::Keep => {}
            Rename::No(cause) => return Err(self.no(cause, span.start)),
            Rename::Unknown => {
                return Err(self.no(
                    Cause::SetOnUnknown {
                        name: simple.to_owned(),
                        on: what,
                    },
                    span.start,
                ));
            }
        }
        Ok(())
    }

    /// Where the value of `binding`, a `grabPermissions` set on an object of
    /// type `on`, is, when it is Qt's `CanTakeOverFromAnything` alone and
    /// the gesture Ljós's API has of `on` takes over: what a `takeOver:
    /// true` says. The key is read through a Qt handler's name, as Qt's
    /// documentation writes it, never through a type of the file's own of
    /// that name.
    fn takes_over(&self, binding: &LjosBinding<'_>, on: Ty) -> Option<Range<usize>> {
        let Ty::Exact(handler) = on else {
            return None;
        };
        let gesture = rules::new_name(handler.name).unwrap_or(handler.name);
        self.scope
            .modules
            .ljos(Ljos::Ui)?
            .type_named(gesture)?
            .property("takeOver")?;
        let LjosBindingValue::Expression(value) = &binding.value else {
            return None;
        };
        let Expression::StaticMemberExpression(key) = value.without_parentheses() else {
            return None;
        };
        let Expression::Identifier(owner) = &key.object else {
            return None;
        };
        if key.property.name != "CanTakeOverFromAnything" {
            return None;
        }
        let owner = self.scope.quick_type(&owner.name)?;
        let key = owner.enum_value(&key.property.name)?;
        if key.enumeration.name != "GrabPermissions"
            && key.enumeration.alias != Some("GrabPermissions")
        {
            return None;
        }
        let span = value.span();
        Some(span.start as usize..span.end as usize)
    }

    /// Whether `name`, set on the object, is a member the files of the
    /// project its type is declare, or a handler of one (`onColorChanged`
    /// for a declared `color`).
    fn built_declares(&self, name: &str) -> bool {
        let declares = |n: &str| self.built.iter().any(|d| d == n);
        if declares(name) {
            return true;
        }
        let Some(signal) = name.strip_prefix("on") else {
            return false;
        };
        let mut chars = signal.chars();
        let Some(first) = chars.next().filter(char::is_ascii_uppercase) else {
            return false;
        };
        let signal = format!("{}{}", first.to_ascii_lowercase(), chars.as_str());
        declares(&signal) || signal.strip_suffix("Changed").is_some_and(declares)
    }

    /// `onColorChanged` on a type whose `color` is `fill`: `onFillChanged`.
    fn handler_name(&mut self, handler: &str, span: Range<usize>, on: Ty) -> Step {
        let Some(signal) = handler.strip_prefix("on") else {
            return Ok(());
        };
        let mut chars = signal.chars();
        let Some(first) = chars.next() else {
            return Ok(());
        };
        let signal = format!("{}{}", first.to_ascii_lowercase(), chars.as_str());
        match self.member(&signal, on) {
            Rename::To(new) => {
                let mut chars = new.chars();
                let first: String = chars
                    .next()
                    .map(|c| c.to_ascii_uppercase())
                    .into_iter()
                    .collect();
                self.change(span, format!("on{first}{}", chars.as_str()));
            }
            Rename::Keep => {}
            Rename::No(cause) => return Err(self.no(cause, span.start)),
            Rename::Unknown => {
                return Err(self.no(
                    Cause::HandlerOnUnknown {
                        handler: handler.to_owned(),
                    },
                    span.start,
                ));
            }
        }
        Ok(())
    }

    /// Renames the `index`th part of a dotted name, a member of `on`.
    fn part(&mut self, name: &LjosQualifiedName<'_>, index: usize, on: Ty) -> Step {
        let Some(range) = part_range(self.source, name, index) else {
            return Ok(());
        };
        match self.member(name.parts[index], on) {
            Rename::To(new) => self.change(range, new),
            Rename::Keep => {}
            Rename::No(cause) => return Err(self.no(cause, range.start)),
            Rename::Unknown => {
                return Err(self.no(
                    Cause::SetOnUnknownObject {
                        name: name.to_string(),
                    },
                    range.start,
                ));
            }
        }
        Ok(())
    }

    /// What `name`, read off something of type `on`, is called in Ljós.
    fn member(&self, name: &str, on: Ty) -> Rename {
        if let Some(rename) = rules::rules_of(on).find_map(|rule| rule.member(name)) {
            return rename;
        }
        if !is_renamed_member(name) {
            return Rename::Keep;
        }
        match on {
            Ty::Plain | Ty::Font | Ty::Kept | Ty::AsWritten(_) => Rename::Keep,
            Ty::Unknown => Rename::Unknown,
            Ty::Exact(ty) | Ty::Derived(ty) => match renames_of(ty) {
                Some(renames) => match lookup_rename(renames, name) {
                    Some(new) => Rename::To(new),
                    None => Rename::Keep,
                },
                // Derived from a type that is not one that renames it, but
                // perhaps from one derived from that: an Item may be a
                // Rectangle.
                None if matches!(on, Ty::Derived(_)) && could_be_renaming(ty, name) => {
                    Rename::Unknown
                }
                None => Rename::Keep,
            },
            Ty::Native(ty, exact) => self.native_member(name, ty, exact),
        }
    }

    /// What `name`, read off something of the program's type `ty`, is
    /// called in Ljós.
    fn native_member(&self, name: &str, ty: Native, exact: bool) -> Rename {
        let Some(natives) = self.scope.natives else {
            return Rename::Unknown;
        };
        let Some(base) = self.scope.toolkit_base(ty) else {
            // Built on nothing of the toolkit's: no name of it is one Ljós
            // renames.
            return Rename::Keep;
        };
        if let Some(new) = renames_of(base).and_then(|renames| lookup_rename(renames, name)) {
            if natives.has_ljos_names(ty) {
                return Rename::To(new);
            }
            // The program's type is built on the native type, not on the
            // face Ljós's API has of it: it answers to Qt's name only.
            return Rename::No(Cause::NativeRenamed {
                name: name.to_owned(),
                native: natives.name(ty).to_string(),
                base: base.name.to_owned(),
                new: new.to_string(),
            });
        }
        if natives.has_member(ty, name) {
            return Rename::Keep;
        }
        self.member(
            name,
            if exact {
                Ty::Exact(base)
            } else {
                Ty::Derived(base)
            },
        )
    }

    fn value(&mut self, value: &LjosBindingValue<'_>, scope: Ty, root: Ty) -> Step {
        match value {
            LjosBindingValue::Expression(expression) => {
                self.script(scope, root, Node::Expression(expression))
            }
            LjosBindingValue::Statement(statement) => {
                self.script(scope, root, Node::Statement(statement))
            }
            LjosBindingValue::Object(object) => {
                let ty = self.object_type(object);
                let ty = self.or_unknown(ty)?;
                self.object(object, ty, root, true)
            }
            LjosBindingValue::Objects(objects) => {
                for object in objects {
                    let ty = self.object_type(object);
                    let ty = self.or_unknown(ty)?;
                    self.object(object, ty, root, true)?;
                }
                Ok(())
            }
        }
    }

    /// The names `node` has from the signal it handles, none where it
    /// handles none; else the handler's name, where the pass cannot see
    /// what declares the signal.
    fn given_names(&self, node: Node<'_, '_>) -> Result<Vec<String>, String> {
        let Some(handler) = self.handlers.handler(node) else {
            return Ok(Vec::new());
        };
        let names = match &handler.given {
            Given::Names(names) => Some(names.clone()),
            Given::Elsewhere(handled) => self.scope.signal_parameters(handled),
            Given::Unseen => None,
        };
        names.ok_or_else(|| handler.name.clone())
    }

    fn script(&mut self, scope: Ty, root: Ty, node: Node<'_, '_>) -> Step {
        let (given, unseen) = match self.given_names(node) {
            Ok(names) => (names, None),
            Err(handler) => (Vec::new(), Some(handler)),
        };
        // A name the lowering brings (`size` for `Qt.size`) would read as
        // the signal's of that name.
        for name in &given {
            self.members.declared(name);
        }
        let mut script = Script {
            pass: self,
            scope,
            root,
            kept: None,
            declared: Vec::new(),
            own: Bindings::of(node, &given),
            given,
            unseen,
            row: RowEdits::default(),
            called: Vec::new(),
        };
        node.visit(&mut script);
        script.row_done();
        script.pass.members.script(&script.own);
        if let Some(kept) = script.kept {
            return Err(kept);
        }
        let own = std::mem::take(&mut script.own);
        // A request of XMLHttpRequest's usual shape is written as `fetch`,
        // and no other edit may reach into what that rewrites.
        let requests = rules::network::request::lower(self.source, node, &own)?;
        for change in requests {
            self.requests.push(change.range.clone());
            self.changes.push(change);
        }
        Ok(())
    }

    /// Whether `object`, of type `ty`, has `model`, `modelData` and
    /// `index`: declared, or as members of its type.
    fn owns(&self, object: &LjosObject<'_>, ty: Ty) -> Owns {
        let one = |name: &str| -> Option<bool> {
            let declared = object
                .members
                .iter()
                .any(|m| matches!(m, LjosMember::Property(p) if p.name.name.as_str() == name));
            if declared {
                return Some(true);
            }
            match ty {
                Ty::Exact(t) => Some(t.property(name).is_some()),
                Ty::AsWritten(t) if t.property(name).is_some() => Some(true),
                Ty::Plain | Ty::Font => Some(false),
                // The program's type has it, or the toolkit type it is
                // built on; of a file built on it, the file may too.
                Ty::Native(native, exact) => {
                    let has = self
                        .scope
                        .natives
                        .is_some_and(|n| n.has_member(native, name))
                        || self
                            .scope
                            .toolkit_base(native)
                            .is_some_and(|base| base.property(name).is_some());
                    if has || exact {
                        Some(has)
                    } else {
                        object
                            .type_name
                            .as_simple()
                            .and_then(|n| self.type_declares(n, name, 0))
                    }
                }
                Ty::Derived(_) | Ty::Unknown | Ty::Kept | Ty::AsWritten(_) => object
                    .type_name
                    .as_simple()
                    .and_then(|n| self.type_declares(n, name, 0)),
            }
        };
        Owns {
            model: one("model"),
            model_data: one("modelData"),
            index: one("index"),
        }
    }

    /// What `name` is where the file's scope finds it. Looking it up says
    /// the file names it, which a rule's asking alone does not.
    fn scoped(&self, name: &str) -> Result<Ty, Kept> {
        let named = self.scope.modules.named_so_far();
        let ty = self.scope.ty(name, 0, 0);
        self.scope.modules.restore(named);
        ty
    }

    /// Whether the type `name` has the property `member`: Qt's, or one a
    /// file of the project or an inline component declares.
    fn type_declares(&self, name: &str, member: &str, depth: usize) -> Option<bool> {
        use rules::File;
        if let Some(t) = self.qt_type(name) {
            return Some(t.property(member).is_some());
        }
        if depth > 16 {
            return None;
        }
        let root = self
            .scope
            .inline
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, root)| root.clone())
            .or_else(|| self.scope.locals.root(name))?;
        if root.properties.iter().any(|p| p == member) {
            return Some(true);
        }
        if root.type_name == name {
            return None;
        }
        self.type_declares(&root.type_name, member, depth + 1)
    }
}

/// What a script writes of a delegate's row, held until the script is
/// read whole: a local it declares later may be what a name is.
#[derive(Default)]
struct RowEdits {
    changes: Vec<Change>,
    kept: Option<Kept>,
    /// Where it read `model` as the row.
    read: Option<u32>,
    /// The names the edits write: `index`, `modelData`.
    wrote: Vec<&'static str>,
}

/// What `model` names where a script is.
enum Model {
    /// A member of an object, or an id: the file's own.
    Own,
    /// The row of a delegate of a view of these rows; `None` for the row
    /// of a view the file is not shown in.
    Row(Option<Rows>),
    /// An object here may have it.
    Unsure,
}

impl rules::File for Pass<'_> {
    fn source(&self) -> &str {
        self.source
    }

    fn quick(&self) -> &'static qt_types::Module {
        self.scope.modules.quick()
    }

    fn ui(&self) -> &'static qt_types::Module {
        self.scope.modules.ui()
    }

    fn id(&self, name: &str) -> Option<Ty> {
        self.scope.id(name)
    }

    fn object_ty(&self, object: &LjosObject<'_>) -> Option<Ty> {
        // As [`Pass::object_type`] reads it, without renaming anything: a
        // qualified name is only ever a module's whose import stays as
        // written, or the program's own, since Qt's under a name are taken
        // away before the pass.
        match object.type_name.as_simple() {
            Some(name) => self
                .named_type(name, object.type_name.span.start as usize, 0)
                .ok(),
            None => {
                let written = object.type_name.to_string();
                let (qualifier, name) = written.split_once('.')?;
                if name.contains('.') {
                    return None;
                }
                self.scope.qualified_type(qualifier, name)
            }
        }
    }

    fn is_read(&self, name: &str) -> bool {
        self.read.contains(name)
    }

    fn animating(&self) -> Animating {
        self.animating
    }

    fn member_of(&self, name: &str, on: Ty) -> Rename {
        self.member(name, on)
    }

    fn changed(&self, name: &str) -> Vec<Ty> {
        self.changed
            .iter()
            .filter(|(_, member)| member == name)
            .map(|(id, _)| {
                id.as_deref()
                    .and_then(|id| self.scope.id(id))
                    .unwrap_or(Ty::Unknown)
            })
            .collect()
    }

    fn is_beside(&self, name: &str) -> bool {
        self.scope.locals.root(name).is_some()
    }

    fn aimed_at(&self, id: &str, member: &str) -> bool {
        self.aimed
            .iter()
            .any(|(at, name)| at == id && name == member)
    }

    fn names_unqualified(&self, object: &LjosObject<'_>, names: &[&str]) -> bool {
        let bare = || {
            self.unqualified
                .iter()
                .filter(|(_, name)| names.contains(name))
                .map(|(at, _)| *at)
        };
        if object.span.start == self.root_at {
            return bare().next().is_some();
        }
        if self.inline_roots.contains(&object.span) {
            return bare().any(|at| (object.span.start..object.span.end).contains(&at));
        }
        // One in a child is the child's own, unless the child has none and
        // the object is a root; the pass keeps the file then too.
        object.members.iter().any(|member| {
            let span = match member {
                LjosMember::Binding(binding) => match binding.value {
                    LjosBindingValue::Expression(_) | LjosBindingValue::Statement(_) => {
                        binding.span
                    }
                    _ => return false,
                },
                LjosMember::Function(function) => function.span,
                LjosMember::Property(property) if property.value.is_some() => property.span,
                _ => return false,
            };
            bare().any(|at| (span.start..span.end).contains(&at))
        })
    }

    fn qt_type(&self, name: &str) -> Option<&'static Type> {
        let qt = self.scope.modules.qt_type(&PLACED, name)?;
        // An import after Qt's that has the name too makes it that
        // import's, as the loader takes the last: the name is Qt's only
        // where the file's scope finds it so. A name the scope keeps the
        // file over is still Qt's: the object that writes it keeps the
        // file itself. `Kept` is a file of the project kept in Qt's QML,
        // whose root `file_root` follows. `AsWritten` is a module a style
        // is built from (`Button` of `QtQuick.Templates` imported after
        // `QtQuick.Controls`): answering the controls' type would size it
        // by a style it does not have, so a rule asks `as_written`.
        match self.scoped(name) {
            Ok(Ty::Exact(_)) | Err(_) => Some(qt),
            Ok(_) => None,
        }
    }

    fn as_written(&self, name: &str) -> Option<&'static Type> {
        match self.scoped(name) {
            Ok(Ty::AsWritten(ty)) => Some(ty),
            _ => None,
        }
    }

    fn native(&self, name: &str) -> Option<rules::NativeType> {
        let (module, native) = self.scope.native_module(name)?;
        // A project's file or a module of Qt's imported after the
        // program's may have the name too, and then it is theirs. A name
        // the scope keeps the file over is still the program's: the object
        // that writes it keeps the file itself.
        match self.scoped(name) {
            Ok(Ty::Native(found, _)) if found == native => {}
            Err(_) => {}
            Ok(_) => return None,
        }
        Some(rules::NativeType {
            module: module.to_owned(),
            base: self.scope.toolkit_base(native),
        })
    }

    fn file_root(&self, name: &str) -> Option<rules::FileRoot> {
        let mut found: Option<rules::FileRoot> = None;
        let mut name = name.to_string();
        // The file the name is written in, and that file's root, when it
        // is not this one.
        let mut written: Option<(Home, Root)> = None;
        // A root built on another file of the project binds what that
        // file's root binds too; as far as `named_type` follows it. The
        // 17th step may reach the type of Qt's the 16th file is built on,
        // not another file.
        for step in 0..=16 {
            let (root, home) = match self.base_in(written.as_ref(), &name) {
                Base::Qt(_, qt) => {
                    if let Some(found) = &mut found {
                        found.qt = Some(qt);
                    }
                    break;
                }
                Base::Native(_) | Base::AsWritten(_) | Base::Stop => break,
                Base::File(..) if step == 16 => break,
                Base::File(root, home) => (*root, home),
            };
            let found = found.get_or_insert_default();
            found.animated.extend(root.animated.iter().cloned());
            for bound in &root.bindings {
                if found.said(bound).is_none() {
                    let value = root
                        .values
                        .iter()
                        .find(|(n, _)| n == bound)
                        .map(|(_, v)| v.clone());
                    found.bindings.push((bound.clone(), value));
                }
            }
            if root.type_name == name {
                break;
            }
            name.clone_from(&root.type_name);
            // An inline component's root is written in this file.
            written = (home != Home::Here || written.is_some()).then_some((home, root));
        }
        found
    }

    fn content_of(&self, name: &str, through: Option<&str>) -> Option<rules::Content> {
        let mut name = name.to_owned();
        let mut through = through.map(str::to_owned);
        let mut written: Option<(Home, Root)> = None;
        let (mut kept, mut kept_alone, mut counted) = (false, false, false);
        let mut names = Vec::new();
        // As far as `file_root` follows what a file is built on.
        for step in 0..=16 {
            let (root, home) = match self.base_in(written.as_ref(), &name) {
                // An object of Qt's own type holds what it is written with:
                // its own rule reads that.
                Base::Qt(..) if step == 0 => return None,
                Base::Qt(_, qt) => {
                    let children = through.as_deref().is_none_or(holds_children);
                    return children.then_some(rules::Content {
                        qt,
                        kept,
                        kept_alone,
                        counted: counted && qt.module == "QtQuick" && qt.name == "Grid",
                        through: names,
                    });
                }
                Base::Native(_) | Base::AsWritten(_) | Base::Stop => return None,
                Base::File(root, home) => (*root, home),
            };
            (kept, kept_alone) = (root.kept, root.kept_alone);
            names.push(name.clone());
            let member = through.take().or_else(|| root.takes.clone());
            let gives = member
                .as_deref()
                .and_then(|member| root.gives.iter().find(|gives| gives.name == member));
            match (gives, member) {
                (Some(gives), _) => {
                    name.clone_from(&gives.to);
                    through = Some(gives.through.clone());
                    // Its own file reads what it binds.
                    counted = false;
                }
                // A property of its own that is no such alias holds them.
                (None, Some(member)) if root.properties.contains(&member) => return None,
                (None, member) => {
                    if root.type_name == name {
                        return None;
                    }
                    let binds = |n: &str| root.bindings.iter().any(|b| b == n);
                    counted |= ["spacing", "columnSpacing", "rowSpacing"]
                        .into_iter()
                        .any(binds)
                        || (binds("rows") && binds("columns"));
                    name.clone_from(&root.type_name);
                    through = member;
                }
            }
            written = (home != Home::Here || written.is_some()).then_some((home, root));
        }
        None
    }

    fn is_given(&self, id: &str) -> bool {
        self.given_ids.contains(id)
    }
}

impl Pass<'_> {
    /// What `name` is: in this file, or where `written`'s root is written.
    fn base_in(&self, written: Option<&(Home, Root)>, name: &str) -> Base {
        match written {
            None => match rules::File::qt_type(self, name) {
                Some(qt) => Base::Qt(Qt::Quick, qt),
                None => match self.scope.local_root_home(name) {
                    Some((root, home)) => Base::File(Box::new(root), home),
                    None => Base::Stop,
                },
            },
            Some((home, root)) => self.scope.step_in(home, root, name),
        }
    }
}

/// What an animation in an object of type `ty` moves, when it names no
/// target, given what one around it moves. A `Transition` is in one
/// object's `transitions`, or another's that the file does not say; an
/// animation or a `Behavior` animates what the one it is in does; anything
/// else starts over.
fn animating(ty: Ty, around: Animating) -> Animating {
    let (Ty::Exact(t) | Ty::Derived(t)) = ty else {
        return Animating::None;
    };
    let is = |name: &str| std::iter::successors(Some(t), |t| t.prototype()).any(|t| t.name == name);
    if is("Transition") {
        match around {
            Animating::Transitions => Animating::Transitions,
            _ => Animating::Elsewhere,
        }
    } else if is("Animation") || is("Behavior") {
        around
    } else {
        Animating::None
    }
}

/// The capitalised words of `text` read on their own (`Font` of
/// `Font.Bold`), which are the names of types where they are code.
fn type_words(text: &str) -> impl Iterator<Item = &str> {
    let is_word = |c: char| c.is_alphanumeric() || c == '_' || c == '$';
    let mut before = None;
    text.split_inclusive(move |c: char| !is_word(c))
        .filter_map(move |piece| {
            let word = piece.trim_end_matches(|c: char| !is_word(c));
            let off = std::mem::replace(&mut before, piece.chars().next_back()) == Some('.');
            (!off && word.starts_with(|c: char| c.is_ascii_uppercase())).then_some(word)
        })
}

/// What a rule copies into an object it makes ([`rules::Child`]).
struct Copied {
    /// The text copied, in the order written.
    ranges: Vec<Range<usize>>,
    /// What the pass changed in the object the rule rewrote.
    made: Vec<Change>,
    /// What the rule replaced.
    replaced: Vec<Range<usize>>,
    /// Where the object made goes.
    end: usize,
    into: &'static str,
}

enum Rename {
    To(String),
    Keep,
    /// The name cannot be lowered, for the reason given.
    No(Cause),
    Unknown,
}

/// A Qt type its Ljós module does not have: for good, where Ljós's API gives
/// a reason to have no name for it, or yet.
fn not_in(name: &str, ty: &'static Type, module: &'static str) -> Cause {
    let name = name.to_owned();
    match unnamed::why(&name, ty) {
        Some(why) => Cause::Unnamed { name, why },
        None => Cause::NotInModule { name, module },
    }
}

/// `grabPermissions`, its change signal or its handler.
fn is_grab_permissions(name: &str) -> bool {
    matches!(
        name,
        "grabPermissions" | "grabPermissionsChanged" | "onGrabPermissionsChanged"
    )
}

/// Of the renames `on` has, the one whose new name is `name` (or its change
/// signal's), where `on`'s Qt type has no `name` of its own: once lowered,
/// `name` unqualified is that member, where in Qt it is found further out.
fn captured(on: Ty, name: &str) -> Option<(&'static Type, &'static str)> {
    let (Ty::Exact(ty) | Ty::Derived(ty)) = on else {
        return None;
    };
    let (old, _) = renames_of(ty)?
        .iter()
        .find(|(_, new)| name == *new || name.strip_suffix("Changed") == Some(*new))?;
    let own = ty.property(name).is_some() || ty.signal(name).is_some() || ty.has_method(name);
    (!own).then_some((ty, *old))
}

/// The properties, signals and functions `object` declares.
fn declared(object: &LjosObject<'_>) -> Vec<String> {
    object
        .members
        .iter()
        .filter_map(|member| match member {
            LjosMember::Property(property) => Some(property.name.name.to_string()),
            LjosMember::Signal(signal) => Some(signal.name.name.to_string()),
            LjosMember::Function(function) => function.id.as_ref().map(|id| id.name.to_string()),
            _ => None,
        })
        .collect()
}

/// The typed properties `object` declares, and what each holds.
fn typed(object: &LjosObject<'_>) -> Vec<(String, Declared)> {
    object
        .members
        .iter()
        .filter_map(|member| match member {
            LjosMember::Property(property) => property.type_name.as_ref().map(|type_name| {
                (
                    property.name.name.to_string(),
                    Declared::of(type_name.name.as_simple()),
                )
            }),
            _ => None,
        })
        .collect()
}

/// What a declared property holds, when every declaration found says the
/// same value type.
fn declared_ty(mut found: impl Iterator<Item = Declared>) -> Ty {
    let Some(first) = found.next() else {
        return Ty::Unknown;
    };
    if !found.all(|d| d == first) {
        return Ty::Unknown;
    }
    match first {
        Declared::Font => Ty::Font,
        // No value type has a member a font or a Text renames, so a read
        // off one is known and left as written, whatever its name.
        Declared::Value => Ty::Plain,
        Declared::Other => Ty::Unknown,
    }
}

/// Whether `on`'s Qt type has a member `name`. A type the pass does not
/// know, or one derived from a known one, may have it or not: the root is
/// asked about it then too.
fn has_own(on: Ty, name: &str) -> bool {
    let Ty::Exact(ty) = on else {
        return false;
    };
    ty.property(name).is_some() || ty.signal(name).is_some() || ty.has_method(name)
}

/// An `Item`, or a type derived from one, in Qt's table or Ljós's own.
fn is_item(ty: &'static qt_types::Type) -> bool {
    ty.is_a(&["QQuickItem", "QtQuick.Item"])
}

/// The names of `object`'s bindings, as written: `font.bold`, and a
/// group's as if written so: `font { weight: 300 }` sets `font.weight`.
fn binding_names(object: &LjosObject<'_>) -> Vec<String> {
    let mut names = Vec::new();
    for member in &object.members {
        match member {
            LjosMember::Binding(binding) => names.push(binding.name.to_string()),
            LjosMember::Object(child) => {
                if let Some(group) = child.type_name.as_simple()
                    && group.starts_with(|c: char| c.is_ascii_lowercase())
                {
                    names.extend(child.members.iter().filter_map(|member| match member {
                        LjosMember::Binding(binding) => Some(format!("{group}.{}", binding.name)),
                        _ => None,
                    }));
                }
            }
            _ => {}
        }
    }
    names
}

/// A member name, with its change signal, that some type renames.
fn is_renamed_member(name: &str) -> bool {
    member_renames().any(|(_, renames)| lookup_rename(renames, name).is_some())
}

fn lookup_rename(renames: &[(&str, &str)], name: &str) -> Option<String> {
    renames.iter().find_map(|(old, new)| {
        if *old == name {
            return Some((*new).to_string());
        }
        // The change signal follows the property.
        let signal = name.strip_suffix("Changed")?;
        (signal == *old).then(|| format!("{new}Changed"))
    })
}

/// Whether `text` has `id.member` as whole names: `l.source` is not in
/// `l.sourceComponent` or `pool.source`.
fn names_member(text: &str, id: &str, member: &str) -> bool {
    let needle = format!("{id}.{member}");
    words::code_words(text, &needle).next().is_some()
}

/// A QML type's name: an ASCII capital, then letters, digits and `_`.
fn is_type_name(name: &str) -> bool {
    name.starts_with(|c: char| c.is_ascii_uppercase())
        && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// Where the scripts of a file name unqualified a member a rule asks about
/// ([`rules::unqualified`]). A name a script binds itself (a parameter, a
/// local) is the script's, as [`Script`] reads it, and no object's member.
struct Unqualified<'h> {
    handlers: &'h Handlers,
    found: Vec<(u32, &'static str)>,
    /// What the script being read binds.
    own: Bindings,
}

impl Unqualified<'_> {
    fn object(&mut self, object: &LjosObject<'_>) {
        for member in &object.members {
            match member {
                LjosMember::Binding(binding) => self.value(&binding.value),
                LjosMember::Property(property) => {
                    if let Some(value) = &property.value {
                        self.value(value);
                    }
                }
                LjosMember::Function(function) => self.script(Node::Function(function)),
                LjosMember::Object(child) => self.object(child),
                LjosMember::InlineComponent(component) => self.object(&component.object),
                LjosMember::Signal(_) | LjosMember::Enum(_) => {}
            }
        }
    }

    fn value(&mut self, value: &LjosBindingValue<'_>) {
        match value {
            LjosBindingValue::Expression(expression) => self.script(Node::Expression(expression)),
            LjosBindingValue::Statement(statement) => self.script(Node::Statement(statement)),
            LjosBindingValue::Object(object) => self.object(object),
            LjosBindingValue::Objects(objects) => objects.iter().for_each(|o| self.object(o)),
        }
    }

    fn script(&mut self, node: Node<'_, '_>) {
        self.own = Bindings::of(node, self.handlers.declared_here(node));
        node.visit(self);
    }
}

impl<'a> Visit<'a> for Unqualified<'_> {
    fn visit_identifier_reference(&mut self, it: &IdentifierReference<'a>) {
        let Some(name) = rules::unqualified().find(|name| *name == it.name.as_str()) else {
            return;
        };
        if !self.own.binds(&it.name, it.span.start) {
            self.found.push((it.span.start, name));
        }
    }
}

/// The `id` an object gives itself.
pub(crate) fn object_id<'a>(object: &LjosObject<'a>) -> Option<&'a str> {
    object.members.iter().find_map(|member| match member {
        LjosMember::Binding(LjosBinding {
            name,
            value: LjosBindingValue::Expression(Expression::Identifier(id)),
            ..
        }) if name.as_simple() == Some("id") => Some(id.name.as_str()),
        _ => None,
    })
}

/// The type that has `name` as a member final in `ty`, where it is one.
fn final_in(ty: &'static Type, name: &str) -> Option<&'static str> {
    if !ty.is_final_property(name) {
        return None;
    }
    std::iter::successors(Some(ty), |t| t.prototype())
        .find(|t| t.properties.iter().any(|p| p.name == name))
        .map(|t| t.name)
}

/// The renames of `ty` itself. A type built on one that renames (a
/// control's `Label` on `Text`) is built on the toolkit's type, not on
/// Ljós's face of it, and the runtime renames on the face alone: such a
/// type answers to Qt's names, whichever module exports it.
fn renames_of(ty: &'static Type) -> Option<&'static [(&'static str, &'static str)]> {
    member_renames()
        .find(|(name, _)| *name == ty.name)
        .map(|(_, renames)| renames)
}

fn renames_on(on: Ty) -> Option<&'static [(&'static str, &'static str)]> {
    match on {
        Ty::Exact(ty) | Ty::Derived(ty) => renames_of(ty),
        Ty::Plain | Ty::Font | Ty::Unknown | Ty::Native(..) | Ty::Kept | Ty::AsWritten(_) => None,
    }
}

/// Whether something of type `ty` may be of a type that renames the member
/// `name`: an `Item` may be a `Rectangle`, whose `color` is `fill`, and a
/// `QtObject` a `TapHandler`; a `Text` or a `Timer` may be neither.
fn could_be_renaming(ty: &'static Type, name: &str) -> bool {
    // One that is no further along than a renaming type's ancestors may be
    // one.
    member_renames()
        .filter(|(_, renames)| lookup_rename(renames, name).is_some())
        .any(|(renaming, _)| {
            qt_types::module("QtQuick")
                .and_then(|m| m.type_named(renaming))
                .is_some_and(|renaming| {
                    let mut at = Some(renaming);
                    while let Some(t) = at {
                        if std::ptr::eq(t, ty) {
                            return true;
                        }
                        at = t.prototype();
                    }
                    false
                })
        })
}

/// What of the text a member from `start` to `end` takes, with the `;`
/// after it and the blanks after that; on a line of its own, the line but
/// its line break, so that every other line stays where it was.
pub(crate) fn member_extent(source: &str, start: usize, end: usize) -> Range<usize> {
    let bytes = source.as_bytes();
    let blanks = |mut at: usize| {
        while bytes.get(at).is_some_and(|b| matches!(b, b' ' | b'\t')) {
            at += 1;
        }
        at
    };
    let mut after = blanks(end);
    if bytes.get(after) == Some(&b';') {
        after = blanks(after + 1);
    }
    let line = source[..start].rfind('\n').map_or(0, |at| at + 1);
    let alone = source[line..start].trim().is_empty()
        && matches!(bytes.get(after), None | Some(b'\n' | b'\r'));
    if alone { line..after } else { start..after }
}

/// Where the `index`th part of a dotted name is in the text.
fn part_range(source: &str, name: &LjosQualifiedName<'_>, index: usize) -> Option<Range<usize>> {
    let start = name.span.start as usize;
    let text = source.get(start..name.span.end as usize)?;
    let mut from = 0;
    for (i, part) in name.parts.iter().enumerate() {
        let found = text[from..].find(part)? + from;
        if i == index {
            return Some(start + found..start + found + part.len());
        }
        from = found + part.len();
    }
    None
}

/// Whether `value` is made of the keys of `look` (`Material`) alone, a choice between
/// them included (`night ? Material.Dark : Material.Light`). Which keys is
/// the script walk's to say ([`Script::look`]): `Material.System`
/// keeps the file there.
fn is_theme_keys(value: &Expression<'_>, look: &str) -> bool {
    match value.without_parentheses() {
        Expression::StaticMemberExpression(key) => {
            matches!(&key.object, Expression::Identifier(owner) if owner.name == look)
        }
        Expression::ConditionalExpression(choice) => {
            is_theme_keys(&choice.consequent, look) && is_theme_keys(&choice.alternate, look)
        }
        _ => false,
    }
}

/// Where what `value` can be is: each branch of a choice, never what it
/// tests (`night ? Material.Dark : Material.Light`).
fn results_of(value: &Expression<'_>, into: &mut Vec<Range<usize>>) {
    match value.without_parentheses() {
        Expression::ConditionalExpression(choice) => {
            results_of(&choice.consequent, into);
            results_of(&choice.alternate, into);
        }
        result => {
            let span = result.span();
            into.push(span.start as usize..span.end as usize);
        }
    }
}

/// The Qt module of the style `look`, imported by name.
fn look_qt(look: Look) -> Qt {
    match look {
        Look::Material => Qt::Material,
        Look::Universal => Qt::Universal,
    }
}

/// The Ljós module a plain `QtQuick.Controls` import lowers to when its
/// controls are the style `look`'s (#1292).
fn look_ljos(look: Look) -> Ljos {
    match look {
        Look::Material => Ljos::Material,
        Look::Universal => Ljos::Universal,
    }
}

/// The pass over a script: a binding's expression, a handler, a function.
struct Script<'p, 's> {
    pass: &'p mut Pass<'s>,
    /// The object whose members an unqualified name is first.
    scope: Ty,
    /// The file's root object, whose members it is next.
    root: Ty,
    kept: Option<Kept>,
    /// The locals it declares that a delegate's row has names of.
    declared: Vec<String>,
    /// Every name it binds itself or is given, and where each is seen.
    own: Bindings,
    /// The names it has from the signal it handles.
    given: Vec<String>,
    /// The handler it is of, where what declares the signal is not seen:
    /// any name it reads may then be the signal's.
    unseen: Option<String>,
    row: RowEdits,
    /// Where the names that are called start: a called name is a method,
    /// and every member Ljós renames is a property (`model.remove(0)`).
    called: Vec<u32>,
}

impl Script<'_, '_> {
    /// `Material.Dark`, a key of a style's attached type, written as the
    /// value of the member of Ljós's appearance it is set on (`true`), and
    /// anything else read of it keeping the file: `Material.theme`,
    /// `item.Universal.accent`, `Material.color(…)`. True where the member
    /// was a style's, and nothing in it is walked but the item a colour
    /// that reads as written is read off.
    fn look<'a>(&mut self, it: &StaticMemberExpression<'a>) -> bool {
        let name = it.property.name.as_str();
        match it.object.without_parentheses() {
            Expression::Identifier(owner)
                if Look::ALL.iter().any(|look| owner.name == look.name())
                    && matches!(self.meaning(&owner.name, owner.span.start), Meaning::Type) =>
            {
                let Some(look) = Look::ALL.into_iter().find(|look| {
                    owner.name == look.name()
                        && self
                            .pass
                            .named_type(look.name(), 0, 0)
                            .is_ok_and(|ty| self.pass.look_of(ty) == Some(*look))
                }) else {
                    return false;
                };
                if look.reads_as_is(name) {
                    return true;
                }
                let at = it.span.start as usize;
                let key = self
                    .pass
                    .look_values
                    .iter()
                    .find(|(range, of, _)| *of == look && range.contains(&at))
                    .and_then(|(_, _, holds)| look.key(*holds, name));
                match key {
                    Some(text) => self
                        .pass
                        .change(it.span.start as usize..it.span.end as usize, text),
                    None => self.keep(
                        Cause::LookRead {
                            look: look.name(),
                            module: look.module(),
                            name: name.to_owned(),
                        },
                        it.span.start,
                    ),
                }
                true
            }
            // Read off an item: `pane.Material.accent`.
            Expression::StaticMemberExpression(inner) => {
                let Some(look) = Look::ALL.into_iter().find(|look| {
                    inner.property.name == look.name()
                        && self.pass.scope.modules.qt(look_qt(*look)).is_some()
                }) else {
                    return false;
                };
                if look.reads_as_is(name) {
                    // The item it is read off is a script still, whose
                    // reads are lowered: `(r.color.r > 0.5 ? p : q)`.
                    self.visit_expression(&inner.object);
                    return true;
                }
                self.keep(
                    Cause::LookRead {
                        look: look.name(),
                        module: look.module(),
                        name: name.to_owned(),
                    },
                    inner.property.span.start,
                );
                true
            }
            _ => false,
        }
    }

    fn keep(&mut self, cause: impl Into<Cause>, at: u32) {
        let kept = Kept {
            cause: cause.into(),
            at: at as usize,
        };
        if self.kept.is_none() {
            self.kept = Some(kept);
        } else if let Some(every) = &mut self.pass.every {
            // The first is what the script returns; asked for every reason,
            // the rest are noted as the pass reads on.
            every.push(kept);
        }
    }

    /// What the pass knows of what `expression` is.
    fn ty(&self, expression: &Expression<'_>) -> Ty {
        match expression {
            Expression::Identifier(id) => self.name(&id.name, id.span.start),
            Expression::StaticMemberExpression(member) => {
                let on = self.ty(&member.object);
                let name = member.property.name.as_str();
                match self.member_ty(on, name) {
                    // A property the file declares on an object it names
                    // by its id, which no type of Qt's has.
                    Ty::Unknown if matches!(on, Ty::Exact(_) | Ty::Derived(_)) => {
                        match member.object.without_parentheses() {
                            Expression::Identifier(id)
                                if matches!(
                                    self.meaning(&id.name, id.span.start),
                                    Meaning::Id(_)
                                ) =>
                            {
                                self.declared_on(&id.name, name)
                            }
                            _ => Ty::Unknown,
                        }
                    }
                    known => known,
                }
            }
            Expression::NumericLiteral(_)
            | Expression::StringLiteral(_)
            | Expression::BooleanLiteral(_)
            | Expression::TemplateLiteral(_) => Ty::Plain,
            _ => Ty::Unknown,
        }
    }

    /// What `name`, read unqualified at `at`, is, asked in the order Qt
    /// looks: the script's own scopes first, then the file's qualifiers and
    /// types (a name starting in upper case is never an id or a member), then
    /// its ids, then the objects around the script. Every name a script
    /// reads is asked here, and every name a rewrite would make it read (a
    /// row's `index` for `model.index`), so what is read off a name and the
    /// name itself are never told apart. `model` alone is asked of the
    /// delegate first ([`Self::model`]).
    fn meaning(&self, name: &str, at: u32) -> Meaning {
        if self.own.binds(name, at) {
            Meaning::Own
        } else if name.starts_with(|c: char| c.is_ascii_uppercase()) {
            if self.pass.scope.qualifiers.iter().any(|q| q == name) {
                Meaning::Qualifier
            } else {
                Meaning::Type
            }
        } else if let Some(ty) = self.pass.scope.id(name) {
            Meaning::Id(ty)
        } else {
            Meaning::Free
        }
    }

    fn name(&self, name: &str, at: u32) -> Ty {
        match self.meaning(name, at) {
            // What a parameter or a local holds, or a module's namespace,
            // is not known here.
            Meaning::Own | Meaning::Qualifier => return Ty::Unknown,
            Meaning::Id(ty) => return ty,
            Meaning::Type
                if self
                    .pass
                    .scope
                    .local_root(name, self.pass.scope.imported_root(name))
                    .is_some() =>
            {
                // A type of the project read as a value is a singleton: the
                // one object its file makes, so of the type its root is and of
                // no type built on that. What the file declares is its own.
                return match self.pass.named_type(name, 0, 0) {
                    Ok(Ty::Exact(ty) | Ty::Derived(ty)) => Ty::Exact(ty),
                    Ok(other) => other,
                    Err(_) => Ty::Unknown,
                };
            }
            Meaning::Type | Meaning::Free => {}
        }
        if name == "parent" {
            // An Item; which one is known when the file runs.
            return self
                .pass
                .scope
                .modules
                .quick()
                .type_named("Item")
                .map_or(Ty::Unknown, Ty::Derived);
        }
        // Read only where no later import has a type of the name.
        if self.pass.scope.native_type(name).is_some()
            && let Ok(Ty::Native(ty, _)) = self.pass.named_type(name, 0, 0)
            && self.pass.scope.natives.is_some_and(|n| n.is_singleton(ty))
        {
            return Ty::Native(ty, true);
        }
        // What the scope object declares is its own, before the root's.
        let declared = |on: &[(String, Declared)]| {
            declared_ty(on.iter().filter(|(n, _)| n == name).map(|(_, d)| *d))
        };
        if self.pass.declared.iter().any(|n| n == name) {
            return match self.member_ty(self.scope, name) {
                Ty::Unknown => declared(&self.pass.here_typed),
                known => known,
            };
        }
        match self.member_ty(self.scope, name) {
            // The scope object's own, by the project's file of its type,
            // which says not what it holds: not the root's.
            Ty::Unknown if self.pass.built.iter().any(|n| n == name) => Ty::Unknown,
            Ty::Unknown => match self.member_ty(self.root, name) {
                Ty::Unknown => declared(&self.pass.root_typed),
                known => known,
            },
            known => known,
        }
    }

    /// What `name`, declared on the object with the id `id`, holds.
    fn declared_on(&self, id: &str, name: &str) -> Ty {
        declared_ty(
            self.pass
                .id_typed
                .iter()
                .filter(|(i, n, _)| i == id && n == name)
                .map(|(_, _, d)| *d),
        )
    }

    fn member_ty(&self, on: Ty, name: &str) -> Ty {
        if let Ty::Native(ty, _) = on {
            return self.pass.scope.native_member_ty(ty, name);
        }
        member_ty(on, name)
    }

    /// Whether `expression` is an `int`: a whole number written out, or a
    /// name or member Qt's types or the file's declarations say is one, or
    /// a `length`. What a parameter or a local holds is not followed.
    ///
    /// The file's declarations are known by name, not by object: a name
    /// is an `int` only when no type or declaration in sight of it says
    /// otherwise, so `property real count` beside another object's
    /// `property int count` keeps the file.
    fn whole(&self, expression: &Expression<'_>) -> bool {
        let qt = |ty: Ty, name: &str| match ty {
            Ty::Exact(ty) | Ty::Derived(ty) => ty
                .property(name)
                .map(|p| matches!(p.type_name, "int" | "QtQml.int")),
            _ => None,
        };
        let declared = |name: &str| {
            let mut found = self.pass.ints.iter().filter(|(n, _)| n == name).peekable();
            found.peek().is_some().then(|| found.all(|(_, int)| *int))
        };
        let int =
            |says: &[Option<bool>]| says.contains(&Some(true)) && !says.contains(&Some(false));
        match expression {
            Expression::NumericLiteral(n) => n.value.fract() == 0.0,
            Expression::Identifier(id) => match self.meaning(&id.name, id.span.start) {
                Meaning::Free => int(&[
                    qt(self.scope, &id.name),
                    qt(self.root, &id.name),
                    declared(&id.name),
                ]),
                _ => false,
            },
            Expression::StaticMemberExpression(member) => {
                let name = member.property.name.as_str();
                let on_id = matches!(
                    member.object.without_parentheses(),
                    Expression::Identifier(id)
                        if matches!(self.meaning(&id.name, id.span.start), Meaning::Id(_))
                );
                let says = [
                    qt(self.ty(&member.object), name),
                    on_id.then(|| declared(name)).flatten(),
                ];
                // An array's or a string's `length` is whole; one a type
                // or a declaration says is not an `int` is not.
                if name == "length" {
                    !says.contains(&Some(false))
                } else {
                    int(&says)
                }
            }
            _ => false,
        }
    }

    /// Whether `expression`, whose type the pass does not know, may be a
    /// font: a name or a member called `font`, or one the file declares as a
    /// font, a `var` or an `alias`. What a function is given or a local holds is not
    /// followed (docs/DIALECT.md §4.13).
    fn could_be_font(&self, expression: &Expression<'_>) -> bool {
        match expression {
            // A parameter or a local of the name is the script's, which
            // is not followed.
            Expression::Identifier(id) if self.own.binds(&id.name, id.span.start) => false,
            Expression::Identifier(id) => {
                id.name == "font" || self.pass.fonts.iter().any(|f| f == id.name.as_str())
            }
            Expression::StaticMemberExpression(member) => {
                let name = member.property.name.as_str();
                name == "font" || self.pass.fonts.iter().any(|f| f == name)
            }
            _ => false,
        }
    }
}

/// Whether `object`, of type `ty`, holds a delegate: a delegate's model
/// gives it roles, which come before anything else in sight.
fn holds_a_delegate(ty: &'static Type, object: &LjosObject<'_>) -> bool {
    ty.default_property() == Some("delegate")
        && object
            .members
            .iter()
            .any(|m| matches!(m, LjosMember::Object(_)))
}

/// The type of the member `name` of something of type `on`.
fn member_ty(on: Ty, name: &str) -> Ty {
    // What a member of a type whose names stay as written holds is Qt's
    // too, and so are the names read off it.
    if let Ty::AsWritten(ty) = on {
        return match ty.property(name) {
            Some(_) => Ty::Kept,
            None => Ty::Unknown,
        };
    }
    let (Ty::Exact(ty) | Ty::Derived(ty)) = on else {
        return Ty::Unknown;
    };
    let Some(property) = ty.property(name) else {
        return Ty::Unknown;
    };
    match property.value_type() {
        Some(value) if value.is_value && value.name == "font" => Ty::Font,
        Some(value) if value.is_value => Ty::Plain,
        Some(value) => Ty::Derived(value),
        None => Ty::Plain,
    }
}

impl Script<'_, '_> {
    /// What `model` is here.
    fn model(&self) -> Model {
        if self.given.iter().any(|name| name == "model") || self.pass.scope.id("model").is_some() {
            return Model::Own;
        }
        let behind = self
            .pass
            .delegate
            .as_ref()
            .map_or(self.pass.root_owns, |d| d.owns);
        match (self.pass.scope_owns.model, behind.model) {
            (Some(true), _) | (Some(false), Some(true)) => Model::Own,
            (None, _) | (_, None) => Model::Unsure,
            (Some(false), Some(false)) => {
                Model::Row(self.pass.delegate.as_ref().map(|d| d.rows.clone()))
            }
        }
    }

    /// Keeps the file for `name`, which the script of a handler reads as
    /// what the pass would rewrite, where it may be the signal's. True
    /// where it does.
    fn kept_as_maybe_given(&mut self, name: &str, at: u32) -> bool {
        let Some(handler) = &self.unseen else {
            return false;
        };
        let cause = Cause::MaybeParameter {
            name: name.to_owned(),
            handler: handler.clone(),
        };
        self.keep(cause, at);
        true
    }

    /// Writes `new` for the member `name` read unqualified at `span`, the
    /// scope object's or, `of_root`, the root's; or keeps the file, where
    /// one of the two names is something else's there.
    fn rename_read(&mut self, name: &str, new: String, of_root: bool, span: oxc_span::Span) {
        if self.kept_as_maybe_given(name, span.start) {
            return;
        }
        let taker = match self.meaning(&new, span.start) {
            Meaning::Own => Some(Taker::Local),
            Meaning::Id(_) => Some(Taker::Id),
            _ if of_root && self.scope_has(&new) => Some(Taker::Member),
            _ => None,
        };
        match taker {
            Some(by) => self.keep(Cause::NameTaken { name: new, by }, span.start),
            None => self
                .pass
                .change(span.start as usize..span.end as usize, new),
        }
    }

    /// Whether the scope object has a member `name`, its own or one the
    /// files its type is declare.
    fn scope_has(&self, name: &str) -> bool {
        let declares = |names: &[String]| names.iter().any(|n| n == name);
        let of_type = match self.scope {
            Ty::Exact(ty) | Ty::Derived(ty) => {
                ty.property(name).is_some() || ty.signal(name).is_some() || ty.has_method(name)
            }
            _ => false,
        };
        of_type || declares(&self.pass.declared) || declares(&self.pass.built)
    }

    /// Whether `name`, read unqualified at `at`, is the row's.
    fn free(&self, name: &str, at: u32) -> bool {
        let behind = self
            .pass
            .delegate
            .as_ref()
            .map_or(self.pass.root_owns, |d| d.owns);
        matches!(self.meaning(name, at), Meaning::Free)
            && self.pass.scope_owns.get(name) == Some(false)
            && behind.get(name) == Some(false)
    }

    fn row_keep(&mut self, cause: Row, at: u32) {
        if self.row.kept.is_none() {
            self.row.kept = Some(Kept {
                cause: cause.into(),
                at: at as usize,
            });
        }
    }

    /// Writes `span` as `name`, which a delegate's row gives, unless
    /// something here has a member of that name.
    fn row_write(&mut self, span: oxc_span::Span, name: &'static str, what: &str) {
        if matches!(self.meaning(name, span.start), Meaning::Own) {
            self.row_keep(
                Row::LocalRow {
                    name: name.to_owned(),
                },
                span.start,
            );
        } else if self.free(name, span.start) {
            self.row.changes.push(Change {
                range: span.start as usize..span.end as usize,
                replacement: name.to_string(),
            });
            self.row.wrote.push(name);
        } else {
            self.row_keep(
                Row::Taken {
                    what: what.to_owned(),
                    name,
                },
                span.start,
            );
        }
    }

    /// `model.<member>`, where `model` is the row of a delegate of `rows`.
    fn row_member(&mut self, it: &StaticMemberExpression<'_>, rows: Option<Rows>) {
        let member = it.property.name.as_str();
        let at = it.span.start;
        self.row.read.get_or_insert(at);
        let what = format!("model.{member}");
        match (member, rows) {
            ("index", Some(_)) => self.row_write(it.span, "index", &what),
            ("modelData", Some(_)) => self.row_write(it.span, "modelData", &what),
            // No view is shown, so what the row is is not known either.
            ("index", None) => self.row_keep(self.unshown(&what, "the row", "int index"), at),
            ("modelData", None) => {
                self.row_keep(self.unshown(&what, "the row", "var modelData"), at);
            }
            (_, Some(Rows::Roles)) => self.row_write(it.object.span(), "modelData", &what),
            (_, Some(Rows::OneRole(role))) if role == member => {
                self.row_write(it.span, "modelData", &what);
            }
            (_, Some(Rows::OneRole(_))) => self.row_keep(Row::MissingRole { what }, at),
            (_, Some(Rows::Objects)) => self.row_keep(
                Row::RoleOfArray {
                    what,
                    member: member.to_owned(),
                },
                at,
            ),
            (_, Some(Rows::Values)) => self.row_keep(Row::RoleOfValues { what }, at),
            (_, Some(Rows::Unknown)) => self.row_keep(
                Row::RoleOfUnshown {
                    what,
                    member: member.to_owned(),
                },
                at,
            ),
            (_, None) => self.row_keep(
                self.unshown(&what, "a role of the row", &format!("var {member}")),
                at,
            ),
        }
    }

    /// Why `what`, which reads `part` of a row where the file shows no
    /// view, keeps the file, and what to declare in its place.
    fn unshown(&self, what: &str, part: &'static str, declare: &str) -> Row {
        Row::Unshown {
            what: what.to_owned(),
            part,
            declare: declare.to_owned(),
            in_component: self.pass.loose,
        }
    }

    /// The script is read: what it wrote of the row is the file's, unless
    /// a local it declares has a name of the row.
    fn row_done(&mut self) {
        let row = std::mem::take(&mut self.row);
        if let Some(at) = row.read
            && self.declared.iter().any(|d| d == "model")
        {
            self.keep(Row::LocalModel, at);
            return;
        }
        for name in &row.wrote {
            if self.declared.iter().any(|d| d == name) {
                let at = row.changes.first().map_or(0, |c| c.range.start as u32);
                self.keep(
                    Row::LocalRow {
                        name: (*name).to_owned(),
                    },
                    at,
                );
                return;
            }
        }
        if let Some(kept) = row.kept {
            self.keep(kept.cause, kept.at as u32);
        }
        self.pass.changes.extend(row.changes);
    }
}

impl<'a> Visit<'a> for Script<'_, '_> {
    fn visit_string_literal(&mut self, it: &oxc_ast::ast::StringLiteral<'a>) {
        self.pass
            .quoted
            .push(it.span.start as usize..it.span.end as usize);
    }

    fn visit_template_element(&mut self, it: &oxc_ast::ast::TemplateElement<'a>) {
        self.pass
            .quoted
            .push(it.span.start as usize..it.span.end as usize);
    }

    fn visit_call_expression(&mut self, it: &CallExpression<'a>) {
        // A `ListElement`'s value stays as written: its list stays a
        // `ListModel`, which keeps a `qsTr` as Qt's does.
        let rewrite = !matches!(
            self.scope,
            Ty::Exact(ty) | Ty::Derived(ty) if ty.name == "ListElement"
        );
        let source = self.pass.source;
        // Taken out while it reads the call, so a count's type is looked
        // up only for one of Qt's translation functions.
        let mut messages = std::mem::take(&mut self.pass.messages);
        messages.call(
            source,
            it,
            rewrite,
            |name, at| !self.own.binds(name, at) && self.pass.scope.id(name).is_none(),
            |count| self.whole(count.without_parentheses()),
            |object| !matches!(self.ty(object), Ty::Unknown),
        );
        self.pass.messages = messages;
        // A member of `Qt` called is told of with its arguments: some are
        // lowered by them (`Qt.darker(c, 2)`, `Qt.locale()`).
        if let Expression::StaticMemberExpression(callee) = &it.callee
            && let Expression::Identifier(qt) = &callee.object
            && qt.name == "Qt"
            && !self.own.binds("Qt", qt.span.start)
        {
            let span = |s: ljos_syntax::Span| s.start as usize..s.end as usize;
            let call = qt_members::Call {
                arguments: it
                    .arguments
                    .iter()
                    .map(|a| (!a.is_spread()).then(|| span(a.span())))
                    .collect(),
                texts: it
                    .arguments
                    .iter()
                    .map(|a| {
                        matches!(
                            a.as_expression(),
                            Some(Expression::StringLiteral(_) | Expression::TemplateLiteral(_))
                        )
                    })
                    .collect(),
                locale_formats: it
                    .arguments
                    .iter()
                    .map(|a| match a.as_expression() {
                        Some(Expression::StaticMemberExpression(key))
                            if matches!(
                                &key.object,
                                Expression::Identifier(owner)
                                    if owner.name == "Locale"
                                        && !self.own.binds("Locale", owner.span.start)
                                        && self.pass.scope.id("Locale").is_none()
                            ) =>
                        {
                            qt_members::locale_format(&key.property.name)
                        }
                        _ => None,
                    })
                    .collect(),
                span: span(it.span),
            };
            self.pass.members.qt(
                span(callee.span),
                span(qt.span),
                &callee.property.name,
                span(callee.property.span),
                Some(call),
            );
        }
        match it.callee.without_parentheses() {
            Expression::StaticMemberExpression(m) => self.called.push(m.property.span.start),
            Expression::Identifier(id) => self.called.push(id.span.start),
            _ => {}
        }
        walk::walk_call_expression(self, it);
    }

    fn visit_static_member_expression(&mut self, it: &StaticMemberExpression<'a>) {
        if self.look(it) {
            return;
        }
        if let Expression::Identifier(object) = &it.object
            && object.name == "model"
        {
            match self.model() {
                Model::Own => {}
                Model::Unsure => {
                    let cause = Row::ModelMemberUnknown {
                        member: it.property.name.to_string(),
                    };
                    self.row_keep(cause, it.span.start);
                    return;
                }
                Model::Row(rows) => {
                    if !self.kept_as_maybe_given("model", it.span.start) {
                        self.row_member(it, rows);
                    }
                    return;
                }
            }
        }
        let name = it.property.name.as_str();
        // `Qt.application.name`: told before the walk reaches
        // `Qt.application`, which is lowered only where read off.
        if let Expression::StaticMemberExpression(inner) = &it.object
            && inner.property.name == "application"
            && let Expression::Identifier(qt) = &inner.object
            && qt.name == "Qt"
            && !self.own.binds("Qt", qt.span.start)
        {
            self.pass.members.read_off(qt.span.start as usize);
        }
        // A parameter or a local called `Qt` is no global: its members stay.
        let global_qt = matches!(&it.object, Expression::Identifier(qt)
            if qt.name == "Qt" && !self.own.binds("Qt", qt.span.start));
        if global_qt && let Expression::Identifier(qt) = &it.object {
            let span = |s: ljos_syntax::Span| s.start as usize..s.end as usize;
            self.pass.members.qt(
                span(it.span),
                span(qt.span),
                name,
                span(it.property.span),
                None,
            );
        }
        if name == "createQmlObject" && !global_qt {
            // Read off something the pass cannot follow to `Qt`: the text is
            // compiled when the script runs, through an object it does not
            // know.
            self.keep(Cause::ComponentText, it.property.span.start);
        }
        if is_grab_permissions(name) {
            self.keep(Cause::GrabPermissions, it.property.span.start);
        }
        // A key of the grab permissions read through a handler's name.
        if let Expression::Identifier(ty) = &it.object
            && let Some(ty) = self.pass.scope.modules.quick().type_named(&ty.name)
            && let Some(key) = ty.enum_value(name)
            && (key.enumeration.name == "GrabPermissions"
                || key.enumeration.alias == Some("GrabPermissions"))
        {
            self.keep(Cause::GrabPermissions, it.property.span.start);
        }
        // `Button.ClickFocus`: Qt's QML reads a key through a type of Qt's
        // that has neither a key nor an enum of that name as `undefined`.
        // Lowering `Qt`'s key of the name to Ljós's would make a binding
        // work that does not, so the file is kept, saying whose key it is.
        // Only `Qt`'s keys: they are what such a read is mistaken for, and
        // what else a type is read for (a script's own global) is not.
        // `(Button).ClickFocus` reads the same.
        if let Expression::Identifier(owner) = it.object.without_parentheses()
            && name.starts_with(|c: char| c.is_ascii_uppercase())
            && owner.name != "Qt"
            && matches!(self.meaning(&owner.name, owner.span.start), Meaning::Type)
            && self.pass.stem != Some(owner.name.as_str())
            && !self
                .pass
                .scope
                .inline
                .iter()
                .any(|(n, _)| n == owner.name.as_str())
            && self
                .pass
                .scope
                .local_root(&owner.name, self.pass.scope.imported_root(&owner.name))
                .is_none()
            // The type the name holds, imported last: Qt's where it is
            // imported after a program's type of that name.
            && let Ok(Ty::Exact(ty)) = self.pass.named_type(&owner.name, 0, 0)
            && ty.enum_value(name).is_none()
            && ty.enum_keys(name).is_none()
            && let Ok(Ty::Exact(qt)) = self.pass.named_type("Qt", 0, 0)
            && qt.enum_value(name).is_some()
        {
            self.keep(
                Cause::NotAKey {
                    ty: owner.name.to_string(),
                    key: name.to_owned(),
                },
                it.property.span.start,
            );
        }
        // An attached object read off an item: `item.Drag.active`. Of
        // anything else the name is a key of its own (`config.Drag`), and a
        // type that attaches nothing is never read off an object.
        let attaches = |of: Qt| {
            let ty = self.pass.scope.modules.qt_type(&[of], name);
            ty.is_some_and(|ty| ty.attached().is_some())
        };
        let renamed = if !name.starts_with(|c: char| c.is_ascii_uppercase()) {
            None
        } else if self
            .pass
            .scope
            .modules
            .quick()
            .type_named(name)
            .is_some_and(|ty| ty.attached().is_some())
        {
            self.pass.scope.renamed_type(name)
        } else if attaches(Qt::Layouts) {
            match self
                .pass
                .scope
                .attached_layout(name, it.property.span.start as usize)
            {
                Ok(new) => new,
                Err(kept) => {
                    self.keep(kept.cause, it.property.span.start);
                    None
                }
            }
        } else {
            None
        };
        if let Some(new) = renamed {
            let on = match self.ty(&it.object) {
                // The program's type attaches what the toolkit type it is
                // built on does.
                Ty::Native(native, _) => match self.pass.scope.toolkit_base(native) {
                    Some(base) => Ty::Derived(base),
                    None => Ty::Native(native, false),
                },
                on => on,
            };
            match on {
                Ty::Exact(ty) | Ty::Derived(ty) if is_item(ty) => {
                    let span = it.property.span;
                    self.pass
                        .change(span.start as usize..span.end as usize, new);
                }
                Ty::Exact(ty) | Ty::Derived(ty) => self.keep(
                    Cause::AttachedOffNoItem {
                        name: name.to_owned(),
                        on: ty.name.to_owned(),
                    },
                    it.property.span.start,
                ),
                Ty::Plain | Ty::Font => {}
                Ty::Native(..) => self.keep(
                    Cause::AttachedOffNative {
                        name: name.to_owned(),
                    },
                    it.property.span.start,
                ),
                Ty::Unknown | Ty::Kept | Ty::AsWritten(_) => self.keep(
                    Cause::AttachedOffUnknown {
                        name: name.to_owned(),
                    },
                    it.property.span.start,
                ),
            }
        }
        if (is_renamed_member(name) || font::is_member(name))
            && !self.called.contains(&it.property.span.start)
        {
            let on = self.ty(&it.object);
            let read = font::read(name, on, || self.could_be_font(&it.object))
                .unwrap_or_else(|| self.pass.member(name, on));
            match read {
                Rename::To(new) => {
                    let span = it.property.span;
                    self.pass
                        .change(span.start as usize..span.end as usize, new);
                }
                Rename::Keep => {}
                Rename::No(cause) => self.keep(cause, it.property.span.start),
                Rename::Unknown => self.keep(
                    Cause::ReadOffUnknown {
                        name: name.to_owned(),
                    },
                    it.property.span.start,
                ),
            }
        }
        walk::walk_static_member_expression(self, it);
    }

    fn visit_computed_member_expression(&mut self, it: &ComputedMemberExpression<'a>) {
        if let Expression::StringLiteral(key) = &it.expression
            && let name = key.value.text()
            && (is_renamed_member(&name) || font::is_member(&name))
        {
            self.keep(
                Cause::ComputedRenamed {
                    key: name.into_owned(),
                },
                key.span.start,
            );
        }
        walk::walk_computed_member_expression(self, it);
    }

    fn visit_identifier_reference(&mut self, it: &IdentifierReference<'a>) {
        let name = it.name.as_str();
        // `Qt` read alone: a member of it is told of before.
        if name == "Qt" && !self.own.binds("Qt", it.span.start) {
            self.pass
                .members
                .bare(it.span.start as usize..it.span.end as usize);
        }
        if name == "model" {
            match self.model() {
                Model::Own => {}
                Model::Unsure => {
                    self.row_keep(Row::ModelMaybeMember, it.span.start);
                }
                Model::Row(_) if self.unseen.is_some() => {
                    self.kept_as_maybe_given("model", it.span.start);
                }
                Model::Row(Some(Rows::Roles)) => {
                    self.row.read.get_or_insert(it.span.start);
                    self.row_write(it.span, "modelData", "model");
                }
                Model::Row(_) => {
                    self.row.read.get_or_insert(it.span.start);
                    self.row_keep(Row::ModelRolesUnshown, it.span.start);
                }
            }
            return;
        }
        if messages::is_qt(name)
            && !self.own.binds(name, it.span.start)
            && self.pass.scope.id(name).is_none()
        {
            self.pass.messages.read(name, it.span.start);
        }
        let meaning = self.meaning(name, it.span.start);
        if matches!(meaning, Meaning::Type) {
            if let Some(new) = self.pass.scope.renamed_type(name)
                && rules::JAVASCRIPT_NAMED.contains(&new)
            {
                // `QtObject` is `Object`, which a script reads as
                // JavaScript's: the type has no name a script can write.
                self.keep(
                    Cause::RenamedToGlobal {
                        name: name.to_owned(),
                        new,
                    },
                    it.span.start,
                );
            } else if let Some(new) = self.pass.scope.renamed_type(name) {
                if self.own.binds(new, it.span.start) {
                    self.keep(
                        Cause::NameTaken {
                            name: new.to_owned(),
                            by: Taker::Local,
                        },
                        it.span.start,
                    );
                }
                self.pass
                    .change(it.span.start as usize..it.span.end as usize, new);
            // QtQuick.Layouts' names are looked at below: a `GridLayout`'s
            // enumerations, and the objects its types attach.
            } else if self
                .pass
                .scope
                .modules
                .qt_type(
                    &[
                        Qt::Quick,
                        Qt::Controls,
                        Qt::Dialogs,
                        Qt::Material,
                        Qt::Universal,
                        Qt::Fusion,
                        Qt::MacOs,
                        Qt::Ios,
                        Qt::Windows,
                        Qt::FluentWinUI3,
                        Qt::Shapes,
                    ],
                    name,
                )
                .is_some()
                && let Err(kept) = self.pass.named_type(name, it.span.start as usize, 0)
            {
                self.keep(kept.cause, it.span.start);
            } else if matches!(name, "GridLayout" | "StackLayout") {
                match self.pass.scope.of_layouts(name, it.span.start as usize) {
                    // Its enumerations: `GridLayout.TopToBottom` is `Grid`'s.
                    // Or what it attaches: `StackLayout.index` is `Pages`'s.
                    Ok(true) => {
                        if let Err(kept) = self.pass.named_type(name, it.span.start as usize, 0) {
                            self.keep(kept.cause, it.span.start);
                        } else if let Some(new) = rules::layout::new_name(name) {
                            if self.own.binds(new, it.span.start) {
                                self.keep(
                                    Cause::NameTaken {
                                        name: new.to_owned(),
                                        by: Taker::Local,
                                    },
                                    it.span.start,
                                );
                            }
                            self.pass
                                .change(it.span.start as usize..it.span.end as usize, new);
                        }
                    }
                    Ok(false) => {}
                    Err(kept) => self.keep(kept.cause, it.span.start),
                }
            } else if let Err(kept) = self
                .pass
                .scope
                .attached_layout(name, it.span.start as usize)
            {
                self.keep(kept.cause, it.span.start);
            } else if !self.pass.scope.is_script_global(name)
                && self
                    .pass
                    .scope
                    .ljos_module_with(name, it.span.start as usize)
                    .is_some()
                && let Err(kept) = self.pass.named_type(name, it.span.start as usize, 0)
            {
                // A name the Qt imports lack, read in a script, is the
                // project's or the context's, or JavaScript's global, which
                // it stays; lowered, the first two would be Ljós's.
                self.keep(kept.cause, it.span.start);
            }
            return;
        }
        if is_grab_permissions(name) {
            self.keep(Cause::GrabPermissions, it.span.start);
            return;
        }
        // The script's own, the file's qualifier or id: it means in the
        // lowered file what it means in Qt's, whatever type or member of
        // Ljós's has its name.
        if !matches!(meaning, Meaning::Free) {
            return;
        }
        // Not the scope's own, the name is looked up on the root next, in
        // Qt as once lowered.
        let captor = captured(self.scope, name).or_else(|| {
            let own = has_own(self.scope, name) || self.pass.declared.iter().any(|d| d == name);
            (!own).then(|| captured(self.root, name))?
        });
        if let Some((ty, old)) = captor {
            let new = rules::new_name(ty.name).unwrap_or(ty.name);
            self.keep(
                Cause::OwnOnceLowered {
                    name: name.to_owned(),
                    new: new.to_owned(),
                    old: old.to_string(),
                },
                it.span.start,
            );
            return;
        }
        // A called name is a method, which no type renames as a property.
        if !is_renamed_member(name) || self.called.contains(&it.span.start) {
            return;
        }
        // An unqualified member: the scope object's, else the root's.
        let (on, of_root) = match self.pass.member(name, self.scope) {
            Rename::Keep if self.member_ty(self.scope, name).is_known() => return,
            // What a kept type has is not known: the name may be its own,
            // Qt's and kept as written, or the root's, which Ljós renames.
            Rename::Keep if matches!(self.scope, Ty::Kept | Ty::AsWritten(_)) => {
                if !matches!(self.pass.member(name, self.root), Rename::Keep) {
                    self.keep(
                        Cause::MaybeMember {
                            name: name.to_owned(),
                        },
                        it.span.start,
                    );
                }
                return;
            }
            Rename::Keep => (self.root, true),
            _ => (self.scope, false),
        };
        match self.pass.member(name, on) {
            Rename::To(new) => self.rename_read(name, new, of_root, it.span),
            Rename::Keep => {}
            Rename::No(cause) => self.keep(cause, it.span.start),
            Rename::Unknown => self.keep(
                Cause::MaybeMember {
                    name: name.to_owned(),
                },
                it.span.start,
            ),
        }
    }

    fn visit_binding_identifier(&mut self, it: &BindingIdentifier<'a>) {
        if matches!(it.name.as_str(), "model" | "modelData" | "index") {
            self.declared.push(it.name.to_string());
        }
        // A local of a renamed name hides the member; renaming its uses
        // would rename the local's. Only where the member is what the name
        // could read: on an object that is no ListView, `remove` is free.
        let hides = |on: Ty| !matches!(self.pass.member(&it.name, on), Rename::Keep);
        if is_renamed_member(&it.name) && (hides(self.scope) || hides(self.root)) {
            self.keep(
                Cause::LocalCalledRenamed {
                    name: it.name.to_string(),
                },
                it.span.start,
            );
        }
    }
}

/// What a name a script reads unqualified is ([`Script::meaning`]).
#[derive(Clone, Copy)]
enum Meaning {
    /// A parameter, a local, a function or a class of the script's, in
    /// whose scope it is read.
    Own,
    /// A qualifier the file imports a module under.
    Qualifier,
    /// A type's name: of a module the file imports, of the project, or of
    /// none, and then perhaps the context's.
    Type,
    /// An id of the file, of the type it names.
    Id(Ty),
    /// A member of an object around the script, or a global.
    Free,
}

impl Ty {
    fn is_known(self) -> bool {
        !matches!(self, Ty::Unknown)
    }
}

#[cfg(test)]
mod tests;
