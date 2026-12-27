//! Why the pass keeps a file, as a value. Each kind of reason is one
//! variant, worded once in its `Display`, so a test or a tool asks which
//! reason it is instead of matching its prose; the wording is what
//! `ljos migrate` and `--compat lower` print.

use std::fmt;

use crate::{CONTROLS, CONTROLS_STYLE, LAYOUT, MODULE};

/// Why a file is kept as it was written.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Cause {
    /// The file does not parse.
    Unparsed,
    /// What the pass made of the file does not parse.
    LoweredUnparsed,
    /// The build has no type table of a module the pass reads.
    NoDescription {
        module: &'static str,
    },
    /// The build has no type table of a Qt module the pass reads with
    /// Ljós's module that takes its place (the controls, the media), or of
    /// that module of Ljós's.
    NoPairedDescription {
        uri: String,
        ljos: &'static str,
    },
    /// `import X as Y` of a module whose names the pass would rename.
    ImportedUnderName {
        uri: String,
    },
    /// `QtQuick.Controls` where the style the program starts with is not
    /// Ljós's (`None`: it is chosen as the program starts).
    ControlsStyle {
        style: Option<String>,
    },
    /// An import of a module of the project whose types are native.
    NativeModule {
        uri: String,
    },
    /// An import of a module the pass does not lower.
    ModuleNotLowered {
        uri: String,
    },
    /// An import of a module of Qt's that Ljós's API names nothing of, for
    /// the reason `why`: the file is kept by design, not for a gap.
    ModuleUnnamed {
        uri: String,
        why: &'static str,
    },
    /// An import of `QtTest`: a test stays `.qml`, as `ljos test` runs it
    /// as written, so the file is kept by design, not for a gap (#1293).
    TestStaysQml,
    /// A member of a style's attached type (`Material`, `Universal`) set
    /// on an item that Ljós's look has nothing like (`Material.roundedScale`).
    LookMember {
        /// The style's attached type: `Material`.
        look: &'static str,
        /// The Ljós module its controls lower to.
        module: &'static str,
        member: String,
    },
    /// A style's `theme` set to a value that is not made of its `Dark` and
    /// `Light` (`Material.theme: app.theme`): it may be `System`, and
    /// Ljós's `dark` is a bool.
    LookTheme {
        look: &'static str,
        module: &'static str,
    },
    /// A member of a style's attached type that Ljós's `Appearance` has,
    /// in a file where `Appearance` is a name of its own (an inline
    /// component, a file beside it, a qualifier).
    LookTaken {
        look: &'static str,
        name: &'static str,
    },
    /// A member or key of a style's attached type read in a script, or a
    /// key a member of Ljós's appearance has nothing like
    /// (`Material.System`).
    LookRead {
        look: &'static str,
        module: &'static str,
        name: String,
    },
    /// A key of `Qt`'s read through a type of Qt's that has no key, and no
    /// enum, of that name (`Button.ClickFocus`): Qt's QML reads it as
    /// `undefined`.
    NotAKey {
        ty: String,
        key: String,
    },
    /// An import of a module of the program's own (its name is not one of
    /// Qt's) that nothing describes: neither a description of its types nor
    /// the import path has it, so what the names it brings are is not known. The
    /// message says how the description is written, as one who meets it has
    /// often never seen it.
    ProgramModule {
        uri: String,
    },
    /// An import of a module of Qt's that Ljós's API has nothing of yet,
    /// with what it lacks.
    NoLjosApi {
        uri: String,
        missing: &'static str,
    },
    /// An import, beside Qt's modules, of a Ljós module the pass writes
    /// for them: the lowered file would import it twice, and its types
    /// stand for Qt's where they share a name.
    ImportsWhatItLowersTo {
        uri: String,
    },
    /// A Qt type the Ljós module it lowers to does not have yet.
    NotInModule {
        name: String,
        module: &'static str,
    },
    /// A Qt type Ljós's API has no name for, for the reason `why`: the file
    /// is kept by design, not for a gap.
    Unnamed {
        name: String,
        why: &'static str,
    },
    /// A layout's attached properties, which `Ljos.Layout` lacks.
    AttachedNotInLayout {
        name: String,
    },
    /// An object made as `Module.Type`.
    QualifiedType {
        name: String,
    },
    /// A name that a Ljós module the lowered file imports would take;
    /// `is` is whose the name is, `None` when no module the file imports
    /// has it.
    FoundFirst {
        name: String,
        is: Option<Owner>,
        module: &'static str,
    },
    /// Qt's type, which in the lowered file the project's or the program's
    /// `name`, imported after `module`'s line, would shadow.
    ShadowedInLowered {
        name: String,
        by: Owner,
        module: &'static str,
    },
    /// A type of the Qt module `qt`, whose name `module` has too, on a later
    /// line of the lowered file than the Ljós module `qt` lowers to.
    AnotherIsLater {
        name: String,
        qt: &'static str,
        module: &'static str,
    },
    /// The name of a type of Ljós's that the lowered file would write,
    /// which `by` has there: `component Row: RowLayout { }` would be a
    /// `Row` based on itself.
    NameTaken {
        name: String,
        by: Taker,
    },
    /// A name that is neither a file beside the file nor a type of the
    /// program's modules.
    NotBesideNorNative {
        name: String,
        modules: Vec<String>,
    },
    /// A member set through a `PropertyChanges`'s `target`; `what` is as
    /// written (`` `font { … }` ``, `` `Layout.fillWidth` ``).
    ThroughTarget {
        what: String,
    },
    /// A property declared under a name Ljós renames on its type.
    DeclaresRenamed {
        name: String,
    },
    /// A property declared under the name of a member the lowered type's
    /// `owner` has as final, which Ljós does not let a declaration override.
    DeclaresFinal {
        name: String,
        owner: String,
    },
    /// A member set on something whose type is not known; `on` says what
    /// (`the object`, `a value source's target`).
    SetOnUnknown {
        name: String,
        on: &'static str,
    },
    /// A member set on an object whose type is not known.
    SetOnUnknownObject {
        name: String,
    },
    /// A handler of a signal of an object whose type is not known.
    HandlerOnUnknown {
        handler: String,
    },
    /// A member of a program's type that its toolkit base has under a name
    /// Ljós renames.
    NativeRenamed {
        name: String,
        native: String,
        base: String,
        new: String,
    },
    /// `grabPermissions`, which Ljós's API has as a gesture's `takeOver`.
    GrabPermissions,
    /// `createQmlObject` read off something other than the global `Qt`.
    ComponentText,
    /// A file kept for a reason of its own also makes objects from QML
    /// text (`createQmlObject`), which may bind Qt's names on the files it
    /// uses.
    TextObjects,
    /// An attached object read off a non-item `on`.
    AttachedOffNoItem {
        name: String,
        on: String,
    },
    /// An attached object read off a program's type built on nothing of the
    /// toolkit's.
    AttachedOffNative {
        name: String,
    },
    /// An attached object read off something whose type is not known.
    AttachedOffUnknown {
        name: String,
    },
    /// A member read off something whose type is not known.
    ReadOffUnknown {
        name: String,
    },
    /// `x["name"]`, of a member Ljós renames.
    ComputedRenamed {
        key: String,
    },
    /// A free name that, lowered, would be a member of the scope or root.
    OwnOnceLowered {
        name: String,
        new: String,
        old: String,
    },
    /// A free name that may be a member of an object whose type is not
    /// known.
    MaybeMember {
        name: String,
    },
    /// A name the script of `handler` reads, which may be its signal's: the
    /// pass does not see what declares that.
    MaybeParameter {
        name: String,
        handler: String,
    },
    /// A script's local called as a member Ljós renames.
    LocalCalledRenamed {
        name: String,
    },
    Font(Font),
    /// A translated text the pass cannot write as Ljós's.
    Message(Message),
    Loader(Loader),
    Shader(Shader),
    Animated(Animated),
    Synchronized(Synchronized),
    Row(Row),
    Layout(Layout),
    /// A module of Qt's imported under a name (`import QtQuick as Q`) that
    /// the file is not lowered without (`crate::unalias`).
    Aliased(Aliased),
    /// A file lowered alone that `with` (`Main.qml`), which is kept, uses.
    Group {
        with: String,
        cause: Box<Cause>,
    },
    /// A file that a file the pass leaves as it is, `by` (`Main.ljos`), uses, binding on
    /// it `name`: what Ljós's `ty`, which the file's root is lowered to,
    /// calls `now`.
    BoundAsQt {
        by: String,
        name: String,
        ty: String,
        now: String,
    },
    /// A script at the path of the rows module, which is the project's own.
    RowsScript {
        path: String,
    },
    /// A file found only through another, which `ljos migrate` was not
    /// named.
    NotNamed,
    /// A file `ljos migrate` would lower and rename to `to`, a name another
    /// file has: written, it would be Ljós's API in a `.qml` file.
    InTheWay {
        to: String,
    },
    /// A file `ljos migrate --write` would lower, with something of it
    /// that cannot be written, as `why` says: its own new text, a module it
    /// would import, or its new name in a file that names it.
    Unwritten {
        why: String,
    },
    /// What the catalogue `ljos migrate --catalogue` reads says of the
    /// file's translated texts, as `why` says: two calls that would be one
    /// message are translated differently, or a translation is not one the
    /// rewrite writes.
    Catalogue {
        why: String,
    },
    /// An `XMLHttpRequest` that is not of the shape written as `fetch`.
    Xhr(Xhr),
    /// A member of `Qt` with no home in Ljós's API yet (docs/DIALECT.md
    /// §4.3.1): `member` as written after `Qt.`.
    QtNoHome {
        member: String,
    },
    /// A member of `Qt` whose home is a name the lowered file could not
    /// reach: `name`, which `by` takes there.
    QtHomeHidden {
        member: String,
        name: &'static str,
        by: Hider,
    },
    /// `Qt.resolvedUrl` given the object to resolve against, which `url`
    /// does not take.
    QtResolvedAgainst,
    /// A colour named by `Qt` (`Qt.red`) where the value is no `color`:
    /// it is a number there.
    QtColourNumber {
        name: String,
    },
    /// `Qt.formatDate` and its family given a format that is not written as
    /// a string, or a locale: a locale's `formatDate` reads a number as
    /// another enum.
    QtFormatNotText {
        member: String,
    },
    /// A script of a file of `pragma ValueTypeBehavior: Addressable` names a
    /// value type, which Ljós's API has no names for.
    ValueTypeNamed {
        name: String,
    },
    /// `Qt.application` handed on whole, as a target or a value: `App` is
    /// the application read member by member, not the object.
    QtApplicationWhole,
    /// `Qt.createComponent` or `Qt.createQmlObject` given other than the
    /// arguments `Component.load` and `Component.createFromText` take.
    QtMakerArguments {
        member: String,
    },
    /// A type a script names whose name in Ljós's API is a global of
    /// JavaScript's there (`QtObject`, which is `Object`).
    RenamedToGlobal {
        name: String,
        new: &'static str,
    },
    /// A script reads by the name of a global of JavaScript's something of
    /// the project's that no import can give another name: in the file's
    /// `.ljos` form the name would be JavaScript's.
    NamedAsGlobal {
        name: String,
        what: OwnGlobal,
    },
}

/// What of the project's has the name of a global ([`Cause::NamedAsGlobal`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum OwnGlobal {
    /// An inline component of the file.
    InlineComponent,
    /// The name the file gives an import.
    Import,
    /// A script a `qmldir` lists.
    Script,
}

/// What takes a name a member of `Qt` lowers to.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Hider {
    /// A property, a function or a variable of the file of that name.
    Own,
    /// A member of the type of one of the file's objects.
    Member,
    /// A role of a delegate's model.
    Role,
    /// An object of a type the pass does not know, which may have it: the
    /// type, by the name the file writes.
    UnknownType(String),
    /// A type of a directory or module the file imports by path.
    Directory,
    /// A file beside the file, or what the root of one declares.
    Beside,
    /// Another word of the file: a local, a parameter, a type it names.
    Word,
}

impl Hider {
    /// What takes the name, as a keep reason says it after the name.
    fn which(&self) -> std::borrow::Cow<'static, str> {
        match self {
            Hider::Own => "which a property of the file hides".into(),
            Hider::Member => "which a member of an object's type hides".into(),
            Hider::Role => "which a role of a delegate could hide".into(),
            // Named so that a program can describe the type to the pass
            // (`--types`), or the file can be lowered by hand there.
            Hider::UnknownType(ty) => {
                format!("which an object of `{ty}`, a type the pass does not know, could have")
                    .into()
            }
            Hider::Directory => "which a type of a directory the file imports could be".into(),
            Hider::Beside => "which a file beside it has".into(),
            Hider::Word => "which the file names something else".into(),
        }
    }
}

/// What has the name of a type or a member of Ljós's in the lowered file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Taker {
    /// An inline component of the file.
    Component,
    /// A name the file imports something under.
    Qualifier,
    /// A type of an import after the line Ljós's module takes.
    Import,
    /// A variable of the script the name is written in, or a parameter of
    /// the signal it handles.
    Local,
    /// An id of the file.
    Id,
    /// A member of the object the script is written in, where the name is
    /// the root's.
    Member,
}

impl Taker {
    fn is(self) -> &'static str {
        match self {
            Taker::Component => "an inline component of the file",
            Taker::Qualifier => "a name the file imports something under",
            Taker::Import => "a type of an import of the file's",
            Taker::Local => "a variable of the script",
            Taker::Id => "an id of the file",
            Taker::Member => "a member of the object that reads it",
        }
    }
}

/// Whose a name is, as a keep reason says it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Owner {
    /// One of the program's own types.
    Program,
    /// A file of the project.
    Project,
}

impl Owner {
    fn is(self) -> &'static str {
        match self {
            Owner::Program => "is one of the program's own types",
            Owner::Project => "is a file of the project",
        }
    }

    fn whose(self) -> &'static str {
        match self {
            Owner::Program => "the program's",
            Owner::Project => "the project's",
        }
    }
}

/// Why a font's member keeps a file.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Font {
    /// `.pointSize` read or written in a script: Ljós's font has only a
    /// size in pixels.
    PointSize,
    /// `font.pointSize` beside `font.pixelSize`.
    PointAndPixelSize,
    /// `font.pointSize` given by a block.
    PointSizeBlock,
    /// `font.pointSize`, whose lowering names `Screen`, which `by` takes.
    ScreenHidden { by: Hider },
    /// `font.bold` beside `font.weight`.
    BoldAndWeight,
    /// `font.bold` given by a block.
    BoldBlock,
    /// `.bold` read or written in a script.
    BoldRead,
}

/// Why a translated text keeps a file (docs/DIALECT.md §4.13). `name` is
/// Qt's function as written.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Message {
    /// Its text, or its context, is a value: no catalogue holds it.
    NotWrittenOut { name: String },
    /// The function read, not called.
    NotCalled { name: String },
    /// An `.arg` that is not of one value, or has no `%N` left to fill, or
    /// a `%LN`.
    Placeholders { name: String },
    /// A value written in another place than where it stands, over
    /// several lines.
    MovedLines { name: String },
    /// `qsTrId` given a count or `.arg`.
    IdWithValues { name: String },
    /// `qsTranslate` given a disambiguation beside its context.
    TwoContexts { name: String },
    /// `QT_TR_NOOP` and its family: a string to Qt, which `msg` is not.
    Marked { name: String },
    /// A value written in another place than where it stands that is not
    /// a name, a property of a QML object or value, or a literal, so it may read differently.
    Moved { name: String },
    /// A count that is not an `int`, which Qt cuts and `String(n)` does
    /// not.
    NotWhole { name: String },
    /// A counted text that says `#`, `{` or `}`, which `plural` reads.
    CountedBraces { name: String },
    /// The name the rewrite writes is another of the file's.
    Taken { name: &'static str },
}

/// Why a `Loader` keeps a file.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Loader {
    /// `source` is computed.
    SourceMade,
    /// `source` is no file beside this one.
    SourceNotBeside { file: String },
    /// `source`'s name is not a type's.
    SourceNotType { file: String },
    /// Both `source` and `sourceComponent`.
    Both,
    /// `source` is read or set elsewhere.
    SourceRead,
    /// `sourceComponent` is read or heard.
    ComponentRead,
}

/// Why a `ShaderEffect` or a `ShaderEffectSource` keeps a file.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Shader {
    /// A member of Qt's type (`mesh`, `wrapMode`) that Ljós's `ShaderItem`
    /// or `Capture` has nothing of by that name, or whose value it writes
    /// otherwise.
    Member { ty: &'static str, name: String },
    /// A `vertexShader` that is not the `.vert` of the fragment shader's
    /// name, written out; `None` where it is made as it runs.
    Vertex { file: Option<String> },
    /// A script names Qt's type itself (`ShaderEffect.Compiled`).
    Named { ty: &'static str },
}

/// Why an animation's `property` or `properties` keeps a file: the names
/// it holds as strings are members (docs/DIALECT.md R7), renamed as the
/// objects it animates rename them.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Animated {
    /// `property` or `properties` (`binding`) is not a string written out.
    Made { binding: String },
    /// `name` is a member Ljós renames, and what the animation moves is
    /// not known.
    Unknown { name: String },
    /// `name` is `new` on some of what the animation moves and keeps its
    /// name on others.
    Split { name: String, new: String },
}

/// Why a `Synchronizer`'s `sourceProperty` or `targetProperty` keeps a
/// file: each names a member of its object as a string, renamed as that
/// object renames it.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Synchronized {
    /// `sourceProperty` or `targetProperty` (`binding`) is not a string
    /// written out.
    Made { binding: String },
    /// `name` is a member Ljós renames, and the object it is of is not
    /// known.
    Unknown { name: String },
    /// `sourceProperty` or `targetProperty` (`binding`) is a string written
    /// with escapes (`"c\u006flor"`), which the pass does not read as the
    /// name it is.
    Escaped { binding: String },
    /// A name is renamed by its object's type, but the synchronizer may be
    /// given another object, whose type renames it otherwise or not at
    /// all: it is the root of its file or of a component (`id` none), or
    /// the file names its `id` other than where it gives it.
    Reached { id: Option<String> },
}

/// Why what a delegate reads of its model's row keeps a file.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Row {
    /// `what` would be written `name`, a member of an object here.
    Taken { what: String, name: &'static str },
    /// `what` reads `part` of a row the file does not show; the root (or,
    /// `in_component`, the `Component`'s root) should declare `declare`.
    Unshown {
        what: String,
        part: &'static str,
        declare: String,
        in_component: bool,
    },
    /// A role the model does not have.
    MissingRole { what: String },
    /// A role of an array.
    RoleOfArray { what: String, member: String },
    /// A role of a model of values.
    RoleOfValues { what: String },
    /// A role of a model the file does not show.
    RoleOfUnshown { what: String, member: String },
    /// `model.member` where `model` may be an object's.
    ModelMemberUnknown { member: String },
    /// `model` may be a member of an object whose type is not known.
    ModelMaybeMember,
    /// `model` of a model whose roles the file does not show.
    ModelRolesUnshown,
    /// A local called `model`.
    LocalModel,
    /// A local called as the row's `name`.
    LocalRow { name: String },
}

/// Why a positioner or a layout keeps a file (`rules/layout/arrange.rs`).
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Layout {
    /// A member of Qt's positioner `qt` that Ljós's has not.
    PositionerOnly { name: String, qt: &'static str },
    /// A member that keeps a `Flow` as Qt's.
    FlowOnly { name: String },
    /// A name only Qt's positioners have.
    PositionersUse { name: String },
    /// A child's `Layout.*`, ignored by Qt's positioner; `root` is the
    /// type whose root binds it, when the child does not.
    Ignored {
        name: String,
        root: Option<String>,
        qt: &'static str,
    },
    /// A child's cross coordinate `name`, which Qt's positioner leaves.
    Crossed {
        name: String,
        root: Option<String>,
        qt: &'static str,
    },
    /// A child's `anchors.*`.
    Anchored {
        name: String,
        qt: &'static str,
        ljos: &'static str,
    },
    /// A positioner's child's anchor across it, which Qt's positioner
    /// honours.
    AnchoredAcross {
        name: String,
        qt: &'static str,
        ljos: &'static str,
    },
    /// A member Ljós's `ljos` lacks.
    NotYet { name: String, ljos: &'static str },
    /// A name the layout declares that the lowering would set on Ljós's
    /// `ljos` as its own.
    Declared { name: String, ljos: &'static str },
    /// `rows` or `columns` of a `Grid` that is not a whole number.
    GridCount { name: String },
    /// Where Qt's `Grid` differs from Ljós's; `for_some`: for some of the
    /// numbers of children it may show.
    Grid { differs: Differs, for_some: bool },
    /// How many children a `Grid` shows is not known.
    GridShown { why: String },
    /// A `Grid`'s `name` that is not one the pass can read.
    GridUnread { name: String },
    /// The count a `GridLayout` ignores along its flow.
    GridLayoutIgnored {
        name: &'static str,
        flow: &'static str,
    },
    /// Room no child fills; `fill` is what a child should be given.
    Spreads {
        qt: &'static str,
        ljos: &'static str,
        root: bool,
        fill: &'static str,
        maximum: &'static str,
    },
    /// A layout in a layout.
    Fills {
        name: String,
        qt: &'static str,
        ljos: &'static str,
    },
    /// A size that is not a whole number.
    NotWhole {
        what: String,
        qt: &'static str,
        ljos: &'static str,
    },
    /// A child's size, which is not its size in Qt's layout.
    NotSize {
        name: String,
        qt: &'static str,
        ljos: &'static str,
        size: &'static str,
        preferred: &'static str,
    },
    /// `Layout.alignment` that is not an expression.
    AlignmentNoExpression,
    /// `Layout.alignment` the pass cannot read.
    AlignmentUnread {
        qt: &'static str,
        ljos: &'static str,
    },
    /// A file of the project whose size is not known.
    FileSize { name: String, qt: &'static str },
    /// A file of the project whose root is a `Repeater`: what it makes is
    /// not read, so no size declared on it helps.
    FileRepeater { name: String, qt: &'static str },
    /// An item of a module imported as written whose size is not known.
    WrittenSize {
        name: String,
        module: &'static str,
        qt: &'static str,
    },
    /// An item of the program's own module whose size is not known.
    NativeSize {
        name: String,
        module: String,
        qt: &'static str,
    },
    /// Children given through `children` or `data`.
    ChildrenThrough { qt: &'static str, through: String },
    /// A `Repeater`'s delegate the pass cannot read.
    RepeaterDelegate,
    /// A child of an object of a file's type (`Field`), which that file
    /// puts in its `qt`, and what of the child keeps it there.
    Content {
        name: String,
        qt: &'static str,
        cause: Box<Layout>,
    },
    /// A layout in a layout that files using this one give children to.
    Given {
        name: String,
        qt: &'static str,
        fill: &'static str,
    },
    /// The file's layout, whose children a kept file writes for Qt's.
    GivenQt {
        by: String,
        qt: &'static str,
        ljos: &'static str,
    },
}

/// How Qt's `Grid` places children where Ljós's does not.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Differs {
    /// A child beyond its rows and columns.
    Beyond,
    /// The spacing after a line it does not fill.
    SpacingAfter { line: &'static str },
    /// The spacing of a line it leaves empty.
    EmptyLine {
        line: &'static str,
        lines: usize,
        children: usize,
        per_line: usize,
    },
}

impl fmt::Display for Cause {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Cause::Unparsed => f.write_str("it does not parse"),
            Cause::LoweredUnparsed => f.write_str("the lowered text does not parse"),
            Cause::NoDescription { module } => {
                write!(f, "this build has no description of {module}")
            }
            Cause::NoPairedDescription { uri, ljos } => {
                write!(f, "this build has no description of `{uri}` or {ljos}")
            }
            Cause::ImportedUnderName { uri } => write!(f, "it imports `{uri}` under a name"),
            Cause::ControlsStyle { style: Some(style) } => write!(
                f,
                "it imports `QtQuick.Controls`, which is the {style} style where it runs, and {CONTROLS} is {CONTROLS_STYLE}"
            ),
            Cause::ControlsStyle { style: None } => f.write_str(
                "it imports `QtQuick.Controls`, whose style is chosen as the program starts",
            ),
            Cause::NativeModule { uri } => write!(
                f,
                "it imports `{uri}`, a module of the project whose types are native: they are \
                 not lowered"
            ),
            Cause::ModuleNotLowered { uri } => {
                write!(f, "it imports `{uri}`, which is not lowered yet")
            }
            Cause::ModuleUnnamed { uri, why } => write!(
                f,
                "it imports `{uri}`, which has no name in Ljós's API: {why}"
            ),
            Cause::TestStaysQml => f.write_str(
                "it is a test (it imports `QtTest`): tests stay `.qml`, and `ljos test` runs \
                 them as written",
            ),
            Cause::LookMember {
                look,
                module,
                member,
            } => write!(
                f,
                "it sets `{look}.{member}`, which {module}'s theme has nothing like yet"
            ),
            Cause::LookTheme { look, module } => write!(
                f,
                "it sets `{look}.theme` to a value that is not `{look}.Dark` or \
                 `{look}.Light`: it may be `{look}.System`, which {module}'s theme has nothing \
                 like yet"
            ),
            Cause::LookTaken { look, name } => write!(
                f,
                "it sets a member of `{look}` that is `{name}`'s in Ljós, and `{name}` is \
                 another name of the file"
            ),
            Cause::LookRead { look, module, name } => write!(
                f,
                "it reads `{look}.{name}`, which {module}'s theme has nothing like yet"
            ),
            Cause::NotAKey { ty, key } => write!(
                f,
                "it reads `{ty}.{key}`, and `{key}` is a key of `Qt`, not of `{ty}`: \
                 Qt reads it as `undefined`"
            ),
            Cause::ProgramModule { uri } => write!(
                f,
                "it imports `{uri}`, a module of the program's own, not one of Qt's: \
                 neither a description of its types (`ljostypes.json`) nor the import path has it: \
                 the program's test writes one with `ljos::types::check_file`, \
                 run as `LJOS_TYPES=write cargo test --no-fail-fast`"
            ),
            Cause::NoLjosApi { uri, missing } => write!(
                f,
                "it imports `{uri}`, which is not lowered yet: Ljós's API has no {missing} yet"
            ),
            Cause::ImportsWhatItLowersTo { uri } => write!(
                f,
                "it imports `{uri}` beside Qt's modules, which lower to it"
            ),
            Cause::NotInModule { name, module } => write!(f, "`{name}` is not in {module} yet"),
            Cause::Unnamed { name, why } => {
                write!(f, "`{name}` has no name in Ljós's API: {why}")
            }
            Cause::AttachedNotInLayout { name } => {
                write!(f, "`{name}`'s attached properties are not in {LAYOUT} yet")
            }
            Cause::QualifiedType { name } => {
                write!(f, "`{name}` is a type of a module named in the file")
            }
            Cause::FoundFirst { name, is, module } => write!(
                f,
                "`{name}` {}, and {module}, which the lowered file imports, has a `{name}` that would be found first",
                match is {
                    Some(owner) => owner.is(),
                    None => "is not a type of the modules the file imports",
                }
            ),
            Cause::ShadowedInLowered { name, by, module } => write!(
                f,
                "`{name}` is Qt's, but in the lowered file {} `{name}`, imported after the line {module} takes, would be found first",
                by.whose()
            ),
            Cause::AnotherIsLater { name, qt, module } => write!(
                f,
                "`{name}` is `{qt}`'s, but {module}, which the lowered file imports later, has a `{name}` that would be found first"
            ),
            Cause::NameTaken { name, by } => write!(
                f,
                "lowered, it names Ljós's `{name}` here, and `{name}` is {}: give that another \
                 name",
                by.is()
            ),
            Cause::NotBesideNorNative { name, modules } => write!(
                f,
                "`{name}` is neither a file beside it nor a type of `{}` as the program describes it",
                modules.join("`, `")
            ),
            Cause::ThroughTarget { what } => write!(
                f,
                "{what} is set through the target of a `PropertyChanges`, which Ljós's API names \
                 in each change"
            ),
            Cause::DeclaresRenamed { name } => {
                write!(
                    f,
                    "it declares `{name}` on a type whose `{name}` Ljós renames"
                )
            }
            Cause::DeclaresFinal { name, owner } => write!(
                f,
                "it declares `{name}`, which Ljós's `{owner}` has as a final member: give it \
                 another name"
            ),
            Cause::SetOnUnknown { name, on } => {
                write!(f, "`{name}` is set on {on}, whose type is not known")
            }
            Cause::SetOnUnknownObject { name } => {
                write!(f, "`{name}` is set on an object whose type is not known")
            }
            Cause::HandlerOnUnknown { handler } => write!(
                f,
                "`{handler}` handles a signal of an object whose type is not known"
            ),
            Cause::NativeRenamed {
                name,
                native,
                base,
                new,
            } => write!(
                f,
                "`{name}` of `{native}` is {base}'s, which {MODULE} calls `{new}`, and the program's type has it as `{name}`"
            ),
            Cause::GrabPermissions => f.write_str(
                "`grabPermissions` is a gesture's `takeOver` in Ljós's API only as `PointerHandler.CanTakeOverFromAnything`, set on a gesture that has one",
            ),
            Cause::ComponentText => {
                f.write_str("it makes objects from QML text through an object other than `Qt`, which the pass cannot follow")
            }
            Cause::AttachedOffNoItem { name, on } => write!(
                f,
                "`.{name}` is read off a `{on}`, which is no item, and only an item's is Qt's attached `{name}`"
            ),
            Cause::AttachedOffNative { name } => write!(
                f,
                "`.{name}` is read off one of the program's own types, built on no type of the toolkit's, and only an item's is Qt's attached `{name}`"
            ),
            Cause::AttachedOffUnknown { name } => write!(
                f,
                "`.{name}` is read off something whose type is not known, and only an item's is Qt's attached `{name}`"
            ),
            Cause::ReadOffUnknown { name } => {
                write!(f, "`.{name}` is read off something whose type is not known")
            }
            Cause::ComputedRenamed { key } => {
                write!(f, "`[\"{key}\"]` names a member Ljós renames")
            }
            Cause::OwnOnceLowered { name, new, old } => write!(
                f,
                "`{name}` would be the `{new}`'s own once lowered (Qt's `{old}`), not what it names in Qt"
            ),
            Cause::MaybeMember { name } => write!(
                f,
                "`{name}` may be a member of an object whose type is not known"
            ),
            Cause::MaybeParameter { name, handler } => write!(
                f,
                "`{name}` may be a parameter of the signal `{handler}` handles, and what declares \
                 that signal is not known: write the handler as a function that names its parameters"
            ),
            Cause::LocalCalledRenamed { name } => {
                write!(f, "a local is called `{name}`, as a member Ljós renames is")
            }
            Cause::Font(font) => font.fmt(f),
            Cause::Message(message) => message.fmt(f),
            Cause::Loader(loader) => loader.fmt(f),
            Cause::Shader(shader) => shader.fmt(f),
            Cause::Animated(animated) => animated.fmt(f),
            Cause::Synchronized(synchronized) => synchronized.fmt(f),
            Cause::Row(row) => row.fmt(f),
            Cause::Layout(layout) => layout.fmt(f),
            Cause::Aliased(aliased) => aliased.fmt(f),
            Cause::Group { with, cause } => {
                write!(f, "it is used by `{with}`, which is kept: {cause}")
            }
            Cause::BoundAsQt { by, name, ty, now } => write!(
                f,
                "`{by}` is left as it is and binds `{name}` on it, which Ljós's `{ty}` calls `{now}`: rename it there as this file is lowered"
            ),
            Cause::RowsScript { path } => write!(
                f,
                "`{path}` is a script of the project's, not the module of this file's rows"
            ),
            Cause::NotNamed => f.write_str("it is not named: name it too"),
            Cause::TextObjects => f.write_str(
                "it makes objects from QML text, which may bind Qt's names on the files it uses",
            ),
            Cause::InTheWay { to } => {
                write!(f, "it would be renamed to {to}, but {to} is in the way")
            }
            Cause::Unwritten { why } => write!(f, "it cannot be written ({why})"),
            Cause::Catalogue { why } => f.write_str(why),
            Cause::Xhr(xhr) => xhr.fmt(f),
            Cause::QtNoHome { member } => {
                write!(f, "`Qt.{member}` has no home in Ljós's API yet")
            }
            Cause::QtHomeHidden { member, name, by } => {
                write!(f, "`Qt.{member}` needs `{name}`, {}", by.which())
            }
            Cause::QtResolvedAgainst => f.write_str(
                "`Qt.resolvedUrl` given an object to resolve against has no home in Ljós's API yet",
            ),
            Cause::QtColourNumber { name } => write!(
                f,
                "`Qt.{name}` is a number here: Ljós's API names a colour only where it goes to a `color`"
            ),
            Cause::QtFormatNotText { member } => write!(
                f,
                "`Qt.{member}` given a format that is not a string has no home in Ljós's API yet"
            ),
            Cause::ValueTypeNamed { name } => write!(
                f,
                "`{name}` is a value type here, as the file's `pragma ValueTypeBehavior: Addressable` says, and Ljós's API has no names for the value types"
            ),
            Cause::QtApplicationWhole => f.write_str(
                "`Qt.application` handed on whole has no home in Ljós's API yet: `App` is read member by member",
            ),
            Cause::QtMakerArguments { member } => write!(
                f,
                "`Qt.{member}` given other than {} has no home in Ljós's API yet",
                match member.as_str() {
                    "createComponent" => "one address (a mode, a parent, a module)",
                    _ => "a text, a parent and a place",
                }
            ),
            Cause::RenamedToGlobal { name, new } => write!(
                f,
                "`{name}` is `{new}` in Ljós's API, which a script reads as JavaScript's"
            ),
            Cause::NamedAsGlobal { name, what } => {
                let what = match what {
                    OwnGlobal::InlineComponent => "an inline component",
                    OwnGlobal::Import => "the name of an import",
                    OwnGlobal::Script => "a script a `qmldir` lists",
                };
                write!(
                    f,
                    "a script reads `{name}`, which is {what} here and JavaScript's own in a `.ljos` file; give it another name first"
                )
            }
        }
    }
}

impl fmt::Display for Font {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Font::PointSize => f.write_str(
                "`.pointSize` of a font is read or written, and Ljós's font has only a `size` in pixels",
            ),
            Font::PointAndPixelSize => f.write_str(
                "`font.pointSize` and `font.pixelSize` are both set, and are one `size` in Ljós",
            ),
            Font::PointSizeBlock => {
                f.write_str("`font.pointSize` is given by a block, which is not lowered yet")
            }
            Font::ScreenHidden { by } => {
                write!(f, "`font.pointSize` needs `Screen`, {}", by.which())
            }
            Font::BoldAndWeight => f.write_str(
                "`font.bold` and `font.weight` are both set, and are one `weight` in Ljós",
            ),
            Font::BoldBlock => {
                f.write_str("`font.bold` is given by a block, which is not lowered yet")
            }
            Font::BoldRead => f.write_str(
                "`.bold` of a font is read or written, and Ljós's font has only a `weight`",
            ),
        }
    }
}

impl fmt::Display for Message {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Message::NotWrittenOut { name } => {
                write!(f, "`{name}` of a value that is not written out")
            }
            Message::NotCalled { name } => {
                write!(f, "`{name}` is read as a value, not called")
            }
            Message::Placeholders { name } => write!(
                f,
                "an `.arg` of `{name}` is not of one value, has no `%N` left to fill, or fills a `%LN`"
            ),
            Message::MovedLines { name } => write!(
                f,
                "a value of `{name}` is written in another place than where it stands, and spans lines"
            ),
            Message::IdWithValues { name } => write!(
                f,
                "`{name}` is given a count or `.arg`, which `t({{ id }})` does not say yet"
            ),
            Message::TwoContexts { name } => write!(
                f,
                "`{name}` has a disambiguation beside its context, and a message of `t` has one context"
            ),
            Message::Marked { name } => write!(
                f,
                "`{name}`'s value is a string to Qt and `msg`'s a message descriptor, so neither stands for the other"
            ),
            Message::Moved { name } => write!(
                f,
                "a value of `{name}` is written in another place than where it stands, and is not a name, a property of a QML object or value, or a literal"
            ),
            Message::NotWhole { name } => write!(
                f,
                "the count of `{name}` is not known to be an `int`, which Qt cuts to whole and `plural` does not"
            ),
            Message::CountedBraces { name } => write!(
                f,
                "`{name}`'s counted text says `#`, `{{` or `}}`, which `plural` reads as its own"
            ),
            Message::Taken { name } => write!(
                f,
                "a translated text is `{name}` in Ljós's API, and `{name}` is another name of the file"
            ),
        }
    }
}

impl From<Message> for Cause {
    fn from(message: Message) -> Self {
        Cause::Message(message)
    }
}

impl fmt::Display for Shader {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let ljos = |ty: &str| {
            if ty == "ShaderEffect" {
                "ShaderItem"
            } else {
                "Capture"
            }
        };
        match self {
            Shader::Member { ty, name } => write!(
                f,
                "a `{ty}`'s `{name}` is not lowered to Ljos.Ui's `{}` yet",
                ljos(ty)
            ),
            Shader::Vertex { file: Some(file) } => write!(
                f,
                "a `ShaderEffect`'s `vertexShader` is \"{file}\", and a `ShaderItem` reads only the `.vert` of its fragment shader's name"
            ),
            Shader::Vertex { file: None } => f.write_str(
                "a `ShaderEffect`'s `vertexShader` is made as it runs, and a `ShaderItem` reads only the `.vert` of its fragment shader's name",
            ),
            Shader::Named { ty } => write!(
                f,
                "a script names `{ty}`, which is `{}` in Ljos.Ui, whose values are not lowered yet",
                ljos(ty)
            ),
        }
    }
}

impl fmt::Display for Loader {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Loader::SourceMade => f.write_str(
                "a `Loader`'s `source` is made as it runs, so what it loads is not known",
            ),
            Loader::SourceNotBeside { file } => write!(
                f,
                "a `Loader`'s `source` is \"{file}\", which is not a file beside this one"
            ),
            Loader::SourceNotType { file } => write!(
                f,
                "a `Loader`'s `source` is \"{file}\", whose name is not a type's"
            ),
            Loader::Both => {
                f.write_str("a `Loader` is given both a `source` and a `sourceComponent`")
            }
            Loader::SourceRead => {
                f.write_str("a `Loader`'s `source` is read or set as well as written")
            }
            Loader::ComponentRead => f.write_str(
                "a `Loader`'s `sourceComponent` is read or heard, and lowered it is not empty",
            ),
        }
    }
}

impl fmt::Display for Row {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Row::Taken { what, name } => write!(
                f,
                "`{what}` would be `{name}`, which an object here has a member of"
            ),
            Row::Unshown {
                what,
                part,
                declare,
                in_component: true,
            } => write!(
                f,
                "`{what}` reads {part} of a view the `Component` it is in is not written in the `delegate:` of, or given to by id alone; give the Component's root `required property {declare}`"
            ),
            Row::Unshown {
                what,
                part,
                declare,
                in_component: false,
            } => write!(
                f,
                "`{what}` reads {part} of a view the file is not shown in; give the root `required property {declare}`"
            ),
            Row::MissingRole { what } => write!(
                f,
                "`{what}` reads a role the model does not have, which is `undefined`; take it out"
            ),
            Row::RoleOfArray { what, member } => write!(
                f,
                "`{what}` reads a role of an array, which gives none; read `modelData.{member}`, the element's"
            ),
            Row::RoleOfValues { what } => write!(
                f,
                "`{what}` reads a role of a model of values, which gives none; take it out"
            ),
            Row::RoleOfUnshown { what, member } => write!(
                f,
                "`{what}` reads a role of a model the file does not show, which `modelData.{member}` reads only of a model of several roles; give the delegate `required property var {member}`"
            ),
            Row::ModelMemberUnknown { member } => write!(
                f,
                "`model.{member}` may read a member of an object whose type is not known"
            ),
            Row::ModelMaybeMember => {
                f.write_str("`model` may be a member of an object whose type is not known")
            }
            Row::ModelRolesUnshown => f.write_str(
                "`model` is the row of a model whose roles the file does not show; read the roles it needs by name",
            ),
            Row::LocalModel => f.write_str("a local is called `model`, as a delegate's row is"),
            Row::LocalRow { name } => {
                write!(f, "a local is called `{name}`, as the row's `{name}` is")
            }
        }
    }
}

impl fmt::Display for Layout {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Layout::PositionerOnly { name, qt } => {
                write!(f, "`{name}` is a member of Qt's `{qt}` that Ljós's has not")
            }
            Layout::FlowOnly { name } => write!(
                f,
                "`{name}` keeps a `Flow` as Qt's until the Box rules reach a wrapping line"
            ),
            Layout::PositionersUse { name } => {
                write!(f, "it uses `{name}`, which only Qt's positioners have")
            }
            Layout::Ignored {
                name,
                root: None,
                qt,
            } => write!(
                f,
                "`{name}` is ignored by Qt's `{qt}` and would be honoured by Ljós's"
            ),
            Layout::Ignored {
                name,
                root: Some(root),
                qt,
            } => write!(
                f,
                "`{root}`'s root sets `{name}`, which is ignored by Qt's `{qt}` and would be \
                 honoured by Ljós's"
            ),
            Layout::Crossed {
                name,
                root: None,
                qt,
            } => write!(
                f,
                "Qt's `{qt}` leaves a child's `{name}` to it, and Ljós's sets it"
            ),
            Layout::Crossed {
                name,
                root: Some(root),
                qt,
            } => write!(
                f,
                "`{root}`'s root sets `{name}`, which Qt's `{qt}` leaves to it, and Ljós's sets"
            ),
            Layout::Anchored { name, qt, ljos } => write!(
                f,
                "`{name}` on a child of a `{qt}` is overridden by it, and is an error in Ljós's `{ljos}`"
            ),
            Layout::AnchoredAcross { name, qt, ljos } => write!(
                f,
                "`{name}` places a child across Qt's `{qt}`, which honours it; Ljós's `{ljos}` places it across with `Layout.alignment`"
            ),
            Layout::NotYet { name, ljos } => write!(f, "`{name}` is not in Ljós's `{ljos}` yet"),
            Layout::Declared { name, ljos } => write!(
                f,
                "the layout declares a `{name}` of its own, and Ljós's `{ljos}` would read it as its `{name}`"
            ),
            Layout::GridCount { name } => write!(
                f,
                "`{name}` of a `Grid` is not a whole number the pass can read, so it cannot tell \
                 where Qt's `Grid` counts room Ljós's does not"
            ),
            Layout::Grid { differs, for_some } => {
                differs.fmt(f)?;
                if *for_some {
                    f.write_str(", for as many children as it may show")?;
                }
                Ok(())
            }
            Layout::GridShown { why } => write!(
                f,
                "{why}, and how many children Qt's `Grid` places tells where it counts room \
                 Ljós's `Grid` does not"
            ),
            Layout::GridUnread { name } => {
                write!(f, "`{name}` of a `Grid` is not one the pass can read")
            }
            Layout::GridLayoutIgnored { name, flow } => write!(
                f,
                "`{name}` of a `GridLayout` is ignored along a {flow} flow, and Ljós's `Grid` \
                 would not ignore it"
            ),
            Layout::Spreads {
                qt,
                ljos,
                root,
                fill,
                maximum,
            } => {
                let sized_by = if *root {
                    " (a file that uses it may size it)"
                } else {
                    ""
                };
                write!(
                    f,
                    "`{qt}` spreads the room no child fills over its children, and Ljós's \
                     `{ljos}` leaves it at the end{sized_by}; give a child `{fill}: true` and no \
                     `{maximum}`"
                )
            }
            Layout::Fills { name, qt, ljos } => write!(
                f,
                "a `{name}` in a `{qt}` grows only where a child of it fills and is bounded by \
                 its children, and Ljós's `{ljos}` reads what this one is given otherwise"
            ),
            Layout::NotWhole { what, qt, ljos } => write!(
                f,
                "`{what}` is not a whole number the pass can read; `{qt}` rounds a child's size \
                 up and Ljós's `{ljos}` does not"
            ),
            Layout::NotSize {
                name,
                qt,
                ljos,
                size,
                preferred,
            } => write!(
                f,
                "`{size}` of a `{name}` in a `{qt}` is not its size there, and would be in \
                 Ljós's `{ljos}`; give it `{preferred}`"
            ),
            Layout::AlignmentNoExpression => f.write_str("`Layout.alignment` is not an expression"),
            Layout::AlignmentUnread { qt, ljos } => write!(
                f,
                "`Layout.alignment` is not one the pass can read, and `{qt}` centres a child that \
                 says nothing of how it is aligned across the row, where Ljós's `{ljos}` puts it \
                 at the top"
            ),
            Layout::FileSize { name, qt } => write!(
                f,
                "`{name}` is a file of the project, whose size in a `{qt}` the pass does not \
                 know; give its root `Layout.preferredWidth` and `Layout.preferredHeight`, with \
                 `Layout.fillWidth: false` and `Layout.fillHeight: false`"
            ),
            Layout::FileRepeater { name, qt } => write!(
                f,
                "`{name}` is a file of the project whose root is a `Repeater`, and the pass does \
                 not read the items a `Repeater` root makes, in a `{qt}` or anywhere"
            ),
            Layout::WrittenSize { name, module, qt } => write!(
                f,
                "`{name}` is a type of `{module}`, which stays as written, whose size in a `{qt}` \
                 the pass does not know"
            ),
            Layout::NativeSize { name, module, qt } => write!(
                f,
                "`{name}` is a type of the program's own `{module}`, whose size in a `{qt}` the \
                 pass does not know"
            ),
            Layout::ChildrenThrough { qt, through } => {
                write!(f, "the children of a `{qt}` are given through `{through}`")
            }
            Layout::RepeaterDelegate => {
                f.write_str("the delegate of a `Repeater` is not one the pass can read")
            }
            Layout::Content { name, qt, cause } => {
                write!(f, "`{name}` puts it in its `{qt}`, where {cause}")
            }
            Layout::Given { name, qt, fill } => write!(
                f,
                "files that use this one give this `{name}` children, and in a `{qt}` it grows \
                 only where one of them fills; if none should, give it `{fill}: false`"
            ),
            Layout::GivenQt { by, qt, ljos } => write!(
                f,
                "`{by}` is kept and gives its `{qt}` children written for Qt's, which Ljós's \
                 `{ljos}` would lay out otherwise"
            ),
        }
    }
}

impl fmt::Display for Differs {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Differs::Beyond => f.write_str(
                "Qt's `Grid` leaves a child beyond its rows and columns where it is, and Ljós's \
                 `Grid` places it",
            ),
            Differs::SpacingAfter { line } => write!(
                f,
                "Qt's `Grid` counts the spacing after a {line} of children it does not fill, and \
                 Ljós's `Grid` does not"
            ),
            Differs::EmptyLine {
                line,
                lines,
                children,
                per_line,
            } => write!(
                f,
                "Qt's `Grid` counts the spacing of a {line} it leaves empty, and Ljós's `Grid` \
                 does not; it has {lines} {line}s and {children} children to fill them, \
                 {per_line} to a {line}"
            ),
        }
    }
}

impl From<Font> for Cause {
    fn from(font: Font) -> Self {
        Cause::Font(font)
    }
}

impl fmt::Display for Animated {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Animated::Made { binding } => write!(
                f,
                "an animation's `{binding}` is made as it runs, so the members it names are not known"
            ),
            Animated::Unknown { name } => write!(
                f,
                "an animation's \"{name}\" names a member Ljós renames, on objects whose type is not known"
            ),
            Animated::Split { name, new } => write!(
                f,
                "an animation's \"{name}\" is `{new}` on some of what it moves and `{name}` on the rest"
            ),
        }
    }
}

impl fmt::Display for Synchronized {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Synchronized::Made { binding } => write!(
                f,
                "a synchronizer's `{binding}` is made as it runs, so the member it names is not known"
            ),
            Synchronized::Unknown { name } => write!(
                f,
                "a synchronizer's \"{name}\" names a member Ljós renames, on an object whose type is not known"
            ),
            Synchronized::Escaped { binding } => write!(
                f,
                "a synchronizer's `{binding}` is written with escapes, so the member it names is not read"
            ),
            Synchronized::Reached { id: None } => write!(
                f,
                "a synchronizer whose names Ljós renames is the root of a type, so who makes one may give it an object that names them otherwise"
            ),
            Synchronized::Reached { id: Some(id) } => write!(
                f,
                "a synchronizer whose names Ljós renames is named as `{id}` in the file, which may give it an object that names them otherwise"
            ),
        }
    }
}

impl From<Synchronized> for Cause {
    fn from(synchronized: Synchronized) -> Self {
        Cause::Synchronized(synchronized)
    }
}

impl From<Animated> for Cause {
    fn from(animated: Animated) -> Self {
        Cause::Animated(animated)
    }
}

impl From<Loader> for Cause {
    fn from(loader: Loader) -> Self {
        Cause::Loader(loader)
    }
}

impl From<Shader> for Cause {
    fn from(shader: Shader) -> Self {
        Cause::Shader(shader)
    }
}

impl From<Row> for Cause {
    fn from(row: Row) -> Self {
        Cause::Row(row)
    }
}

impl From<Layout> for Cause {
    fn from(layout: Layout) -> Self {
        Cause::Layout(layout)
    }
}

/// Why an `XMLHttpRequest` is not written as `fetch`
/// (`rules::network::request`): what of it has no `fetch` of its usual
/// shape.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Xhr {
    /// `open`'s third argument is `false`: the script waits for the reply.
    Waits,
    /// A member of the request's, set, read or called, that its usual shape
    /// does not have.
    Member { name: String },
    /// `readyState` read other than to wait for the request to be done.
    ReadyState,
    /// The request is a value given to something else.
    HandedOn,
    /// The handler is a `function` that reads `this`.
    This,
    /// A statement that is not the request's between its first and its
    /// `send`.
    Between,
    /// It is not opened, answered in `onreadystatechange` and sent, each
    /// once.
    Unfinished,
    /// Its `onreadystatechange` does not wait for `readyState` 4 first.
    Unguarded,
    /// The handler is not a function of no parameters written there.
    Handler,
    /// Made where it is not a local of its own (`[new XMLHttpRequest()]`).
    Made,
    /// What it is sent with spans lines, which a lowered file cannot gather
    /// onto one.
    Lines,
    /// A name the pass renames is in what it is sent with.
    Moved,
}

impl fmt::Display for Xhr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Xhr::Waits => f.write_str(
                "the request waits for its reply (`open`'s third argument is `false`), and \
                 `fetch` does not: make the function async and await `fetch`",
            ),
            Xhr::Member { name } => write!(
                f,
                "the request's `{name}` has no `fetch` of its usual shape: write it with `fetch`"
            ),
            Xhr::ReadyState => f.write_str(
                "the request's `readyState` is read where `fetch` has no such thing: write it \
                 with `fetch`",
            ),
            Xhr::HandedOn => f.write_str(
                "the request is handed on, and what is done with it is not known: write it \
                 with `fetch`",
            ),
            Xhr::This => f.write_str(
                "the handler reads `this`, which an arrow function does not have: name the \
                 request instead",
            ),
            Xhr::Between => f.write_str(
                "code runs between the request's `open` and its `send`, which `fetch` is one \
                 call for: write it with `fetch`",
            ),
            Xhr::Unfinished => f.write_str(
                "the request is not opened, answered in `onreadystatechange` and sent, each \
                 once: write it with `fetch`",
            ),
            Xhr::Unguarded => f.write_str(
                "the request's `onreadystatechange` runs as the request goes, not once it is \
                 done (`readyState` 4): write it with `fetch`",
            ),
            Xhr::Handler => f.write_str(
                "the request's `onreadystatechange` is not a function of its own: write it \
                 with `fetch`",
            ),
            Xhr::Made => f.write_str(
                "an `XMLHttpRequest` is made where it is not a local of its own: write it \
                 with `fetch`",
            ),
            Xhr::Lines => f.write_str(
                "what the request is sent with spans lines, and a lowered file keeps every \
                 line: write it with `fetch`",
            ),
            Xhr::Moved => f.write_str(
                "what the request is sent with reads a name Ljós renames: write it with `fetch`",
            ),
        }
    }
}

impl From<Xhr> for Cause {
    fn from(xhr: Xhr) -> Self {
        Cause::Xhr(xhr)
    }
}

/// Why a module of Qt's imported under a name keeps its file: the pass
/// writes `Q.Item` as `Item` under the import without its name, which says
/// the same only where nothing else in the file is, or reads, what `Item`
/// or `Q` would then be.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Aliased {
    /// `Q.Name` where none of the modules imported as `Q` has a type
    /// `Name`.
    NotAType { qualifier: String, name: String },
    /// A script reads the value type `Q.name` (`v as Q.color`), which
    /// Ljós's API has no name for.
    ValueType { qualifier: String, name: String },
    /// `Q` read other than as `Q.Type`: as a value, `Q[…]`, `Q.A.B`.
    Read { qualifier: String },
    /// A script binds `name`, which `Q.Name` would read once written
    /// without its `Q.`.
    Local { name: String },
    /// `Q` is also the name of an import the pass keeps as it is.
    Shared { qualifier: String, uri: String },
    /// The file names `name` without its qualifier, as Qt does not find
    /// it: written without `Q.`, the other uses would make it a type.
    Bare { name: String, qualifier: String },
    /// `Q.Name` written as `Name` would be another type: an import after
    /// it, or an inline component of the file, has that name.
    Shadowed { name: String, qualifier: String },
    /// A file in Ljós's API names `Q.Name`, a type no module of Ljós's API
    /// has: its `.ljos` file could import neither (`ljos-qt-import`).
    Missing { qualifier: String, name: String },
    /// As [`Aliased::Missing`], of a type Ljós's API has no name for, for
    /// the reason `why`.
    Unnamed {
        qualifier: String,
        name: String,
        why: &'static str,
    },
    /// A file in Ljós's API names `Q.Name` where `ljos`, which it imports,
    /// has a type of that name that is not Qt's.
    OwnType {
        qualifier: String,
        name: String,
        ljos: String,
    },
    /// A file in Ljós's API names `Q.Name`, which is `ljos`'s, a module of
    /// Ljós's API the file does not import.
    NotImported {
        qualifier: String,
        name: String,
        ljos: String,
    },
}

impl std::fmt::Display for Aliased {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Aliased::ValueType { qualifier, name } => write!(
                f,
                "a script reads the value type `{qualifier}.{name}`, and Ljós's API has no names for the value types"
            ),
            Aliased::NotAType { qualifier, name } => {
                write!(
                    f,
                    "`{qualifier}.{name}` is not a type of the modules it imports as `{qualifier}`"
                )
            }
            Aliased::Read { qualifier } => write!(
                f,
                "it reads `{qualifier}`, which it imports a module of Qt's as, other than as `{qualifier}.Type`"
            ),
            Aliased::Local { name } => write!(
                f,
                "a script binds `{name}`, which a type of a module it imports under a name would be written as"
            ),
            Aliased::Shared { qualifier, uri } => write!(
                f,
                "it imports `{uri}` as `{qualifier}` too, the name it imports a module of Qt's as"
            ),
            Aliased::Bare { name, qualifier } => write!(
                f,
                "it names `{name}` without `{qualifier}.`, which Qt does not find: written without its name, the import would give it"
            ),
            Aliased::Shadowed { name, qualifier } => write!(
                f,
                "`{qualifier}.{name}` written as `{name}` would be another type of the file's"
            ),
            Aliased::Missing { qualifier, name } => write!(
                f,
                "it names `{qualifier}.{name}`, which is not lowered yet: Ljós's API has no {name} yet; \
                 until it is, a `.qml` file of Qt's API of its own can hold it, for this file to name"
            ),
            Aliased::Unnamed {
                qualifier,
                name,
                why,
            } => write!(
                f,
                "it names `{qualifier}.{name}`, which has no name in Ljós's API: {why}; \
                 a `.qml` file of Qt's API of its own can hold it, for this file to name"
            ),
            Aliased::OwnType {
                qualifier,
                name,
                ljos,
            } => write!(
                f,
                "it names `{qualifier}.{name}`, Qt's, where `{ljos}` has a `{name}` of its own: written in Ljós's API, it is `{ljos}`'s"
            ),
            Aliased::NotImported {
                qualifier,
                name,
                ljos,
            } => write!(
                f,
                "it names `{qualifier}.{name}`, which is `{ljos}`'s, a module it does not import"
            ),
        }
    }
}

impl From<Aliased> for Cause {
    fn from(aliased: Aliased) -> Self {
        Cause::Aliased(aliased)
    }
}
