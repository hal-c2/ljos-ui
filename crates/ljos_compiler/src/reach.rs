//! What a project reaches from its root, and what a build that leaves the
//! rest out could not see (docs/research/14-tree-shaking.md §3, §6.1).
//!
//! The pass reads compiled files and their sources only, so it runs
//! wherever the compiler does: `ljos check` and the language server say
//! what it found, and a build writes it beside the pack as `reach.json`.
//! A build that shakes (`ljos::build::Options::with_shake`) leaves out of
//! its program what this says nothing reaches: the types of the modules,
//! the component files, the style files and the files beside the QML.
//!
//! A program that links the compiler keeps everything whatever this says
//! (ARCHITECTURE.md goal 1): an edit on the device may reach any of it.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque};
use std::fmt;

use ljos_front::{AnyOracle, AnyType, TypeOracle};
use ljos_ir::{
    Arg, Binding, CompIdx, CompiledFile, ComponentKind, Dialect, Import, ImportSource, Literal,
    Members, ObjectDef, Param, Resolved, SourceSpan, TypeRef, is_script_path,
};
use ljos_syntax::JsText as _;
use oxc_allocator::Allocator;
use oxc_ast::ast::{
    Argument, ArrowFunctionBody, BindingProperty, CallExpression, ComputedMemberExpression,
    Expression, IdentifierReference, NewExpression, Program, Statement, StaticMemberExpression,
    StringLiteral, TaggedTemplateExpression, TemplateLiteral,
};
use oxc_ast_visit::{Visit, walk};
use oxc_parser::Parser;
use oxc_span::{GetSpan, SourceType};
use oxc_syntax::operator::{BinaryOperator, LogicalOperator};
use serde::{Deserialize, Serialize};

use crate::script::module_names;
use crate::{Code, Diagnostic, Severity, js};

mod styles;
pub use styles::{PointSize, TextStyle};

/// The version of [`Reach`] as `reach.json` holds it: a reader that finds
/// another knows the file is not one it can trust.
pub const VERSION: u32 = 1;

/// The name of the file a build writes beside its pack.
pub const FILE_NAME: &str = "reach.json";

/// How many values a computed address may stand for before the pass
/// takes it as anything: a chain of conditions doubles them each time.
const ALTERNATIVES: usize = 32;

/// How far a component built on another is followed for what its
/// properties are: a chain this long is a cycle the compiler reported.
const DEPTH: usize = 16;

/// How deeply an expression is followed for the values it may have: past
/// it the value is computed, so a long chain of `+` cannot run the pass
/// out of stack.
const NESTING: usize = 256;

/// The number of Markdown among the text formats, Qt's and Ljós's alike
/// (`Text.MarkdownText`, `TextFormat.Markdown`): the runtime's
/// `text_format::MARKDOWN_TEXT`, which this crate does not link.
const MARKDOWN_TEXT: f64 = 3.0;

/// The runtime's types that need a dependency of their own, once for each
/// module that registers one. The pass takes them by module and name: a
/// type of the same name a program registers in a module of its own
/// (`Slow.Worker`) is that program's, and links nothing of these. A build
/// that keeps a type by `--keep` reads the module too, so
/// `Ljos.Ui.RegularExpressionValidator` keeps the need as `QtQuick.…` does.
///
/// A type that decodes pictures whose format nothing in the QML says (a
/// Lottie animation's own images, the file a script hands a
/// `TextureData`) needs every picture reader ([`Need::PICTURES`]).
pub const TYPE_NEEDS: &[(&str, &str, &[Need])] = &[
    ("QtQuick", "RegularExpressionValidator", &[Need::Regex]),
    ("Ljos.Ui", "RegularExpressionValidator", &[Need::Regex]),
    ("QtQml", "WorkerScript", &[Need::Worker]),
    ("QtQml.WorkerScript", "WorkerScript", &[Need::Worker]),
    ("Ljos.Core", "Worker", &[Need::Worker]),
    ("Qt.labs.lottieqt", "LottieAnimation", &Need::PICTURES),
    ("Ljos.Lottie", "LottieAnimation", &Need::PICTURES),
    ("QtQuick3D", "TextureData", &Need::PICTURES),
];

/// What the runtime's types `reach` reaches need ([`TYPE_NEEDS`]), each
/// matched by its module and its name.
pub fn type_needs(reach: &Reach) -> BTreeSet<Need> {
    TYPE_NEEDS
        .iter()
        .filter(|(module, name, _)| {
            reach
                .modules
                .get(*module)
                .is_some_and(|types| types.contains(*name))
        })
        .flat_map(|&(_, _, needs)| needs.iter().copied())
        .collect()
}

/// The runtime's types that only a GPU draws, once for each module that
/// registers one: a `ShaderEffect` runs the author's own program on it, as
/// does Ljós's `ShaderItem`, which a shader file imported as a type is, and
/// a 3D view renders with one. The processor, which draws everything
/// else, leaves each out, so a program built to be drawn by it alone is
/// refused where one of these is placed ([`Reach::gpu`]).
pub const GPU_TYPES: &[(&str, &str)] = &[
    ("QtQuick", "ShaderEffect"),
    ("Ljos.Ui", "ShaderItem"),
    ("QtQuick3D", "View3D"),
    ("Ljos.Scene3D", "View3D"),
];

/// What a script calls to send a request over the network.
const NETWORK_GLOBALS: &[&str] = &["XMLHttpRequest", "fetch"];

/// What a script orders text by the locale's alphabet with: the only
/// caller of the collator the QML has (the script engine has no `Intl`).
const COLLATING: &[&str] = &["localeCompare"];

/// What a script calls to translate a text or to mark one for
/// translation. The pass reads the texts of the QML's own bindings, not
/// those of a script module, so a build cannot tell which messages a
/// script that names one of these shows; nor which a binding shows that
/// calls one with a key it computes (`qsTr(key)`).
const TRANSLATING: &[&str] = &[
    "qsTr",
    "qsTranslate",
    "qsTrId",
    "qsTrNoOp",
    "qsTranslateNoOp",
    "qsTrIdNoOp",
    "QT_TR_NOOP",
    "QT_TRANSLATE_NOOP",
    "QT_TRID_NOOP",
    "QT_TR_N_NOOP",
    "QT_TRANSLATE_N_NOOP",
    "QT_TRID_N_NOOP",
];

/// Ljós's macros that make or translate a message (docs/DIALECT.md
/// §4.13): a template they tag (`` t`Save` ``) is the message, a call of
/// one (`t(m)`) takes a message made elsewhere. `plural` and `select` are
/// only ever inside a message, which is read with it.
const MESSAGE_MACROS: &[&str] = &["t", "msg"];

/// What the compiler makes of a script's translations (`qsTr` bound to
/// its context, a message lowered to a call): a script compiled before
/// the pass reads it says it translates by these.
const TRANSLATING_RUNTIME: &[&str] = &["__ljos_qsTr", "__ljos_message", "__ljos_msg"];

/// What a canvas decodes a picture with.
const PICTURE_LOADER: &str = "loadImage";

/// What a script makes a character from its number with.
const GLYPH_CALLS: &[&str] = &["fromCharCode", "fromCodePoint"];

/// The extensions of the font files a QML program loads, lower case.
pub const FONT_FILES: &[&str] = &["ttf", "otf", "ttc", "otc", "woff", "woff2"];

/// The tags rich text sets in the fixed-pitch face: HTML's `code`, `tt`,
/// `kbd`, `samp` and `pre`, and styled text's `pre`.
const FIXED_PITCH_TAGS: &[&str] = &["code", "tt", "kbd", "samp", "pre"];

/// What a project reaches from its root. Every collection is sorted, so
/// two builds of one project write the same file.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Reach {
    pub version: u32,
    /// The file everything is reached from (`Main`), or none when the
    /// project has no such file and every file is a root.
    pub root: Option<String>,
    /// The types of the runtime reached, by the module that has them.
    pub modules: BTreeMap<String, BTreeSet<String>>,
    /// The component files reached, with their extensions.
    pub files: BTreeSet<String>,
    /// Of each file reached that declares inline components, whether
    /// each is reached.
    pub inline: BTreeMap<String, Vec<InlineReach>>,
    /// Each script reached, by its key, with the names of it something
    /// reads: `*` where the pass cannot see which.
    pub scripts: BTreeMap<String, BTreeSet<String>>,
    /// The files a url names that are not components: pictures, fonts.
    pub assets: BTreeSet<String>,
    /// Strings written in the files and scripts reached that may name a
    /// file the program loads (`icons/sun.png`, `qrc:/icons/sun.png`),
    /// read wherever they are: a property of the author's own, a list, a
    /// script's variable. Where such a string is read is not known, so
    /// neither is the directory it is read from: a build keeps each file
    /// whose path ends with one. A reach written before they were
    /// recorded names none.
    pub named: BTreeSet<String>,
    /// The dependencies of the runtime what is reached needs, of those a
    /// shaken build links only when needed. A reach written before they
    /// were recorded reads as needing none, as `reach.json` of a build
    /// that shakes nothing is not read for them.
    pub needs: BTreeSet<Need>,
    /// Each place in the files reached that only a GPU draws
    /// ([`GPU_TYPES`]). Beside `needs` and not among them, as it is no
    /// dependency a program links by name: what draws is chosen for a
    /// program whole. Written only where there is one.
    #[serde(skip_serializing_if = "BTreeSet::is_empty")]
    pub gpu: BTreeSet<GpuPlace>,
    /// Each window in the files reached whose colour, as it is written,
    /// lets what is behind it through. The processor draws all of it but
    /// that, over black, so such a program works without a GPU and is
    /// told of rather than refused. Written only where there is one.
    ///
    /// DECISION: a colour the pass would have to work out (a property, a
    /// theme's) is not named; the running program's log says it.
    #[serde(skip_serializing_if = "BTreeSet::is_empty")]
    pub see_through: BTreeSet<GpuPlace>,
    /// The translatable texts reached, by their context: the id where a
    /// text has one, else the source text.
    pub strings: BTreeMap<String, BTreeSet<String>>,
    /// What reaches a text for translation the pass cannot name: a script
    /// that translates (`qsTr`, `` t`…` ``) by its key, a file whose
    /// binding computes the key (`qsTr(key)`) or whose text the pass does
    /// not have, by its name. A build keeps every message of the
    /// catalogues it carries when there is one.
    pub translating: BTreeSet<String>,
    /// Every character written in a string of the files and scripts
    /// reached (the text between a template's holes too) and in the texts
    /// marked for translation, each once, in code point order: what a
    /// build that subsets a font (`--subset-font`) keeps the glyphs of.
    /// A character made from its number while the program runs is not
    /// among them; it is a [`DynamicKind::Glyph`].
    pub characters: String,
    /// The text styles written in what is reached, each once: the sizes,
    /// weights and families a build that bakes glyphs draws (see
    /// [`TextStyle`]). One a value computed while the program runs sets
    /// is a [`DynamicKind::TextStyle`]. Written only where there is one,
    /// so a reach without text reads as before.
    #[serde(skip_serializing_if = "BTreeSet::is_empty")]
    pub text_styles: BTreeSet<TextStyle>,
    /// The modules and types that stand in as empty Items.
    pub stood_in: BTreeSet<String>,
    /// What each file names that the pass could not find, by file.
    pub unresolved: BTreeMap<String, BTreeSet<String>>,
    /// What is named by a value computed while the program runs, with
    /// the patterns a build would have to keep to be sure of it.
    pub dynamic: Vec<Dynamic>,
    /// The component files nothing reaches from the root.
    pub unreached: BTreeSet<String>,
}

impl Reach {
    /// The characters a cut font, or a bake of glyphs, keeps for this
    /// reach: those it writes out, printable ASCII, those every program
    /// writes while it runs ([`WRITTEN_WHILE_RUNNING`]) and `more` (the
    /// texts of the catalogues a pack carries). The text of a data file
    /// the program reads (a JSON model of icon code points) is not among
    /// them.
    pub fn kept_characters(&self, more: impl IntoIterator<Item = char>) -> BTreeSet<char> {
        self.characters
            .chars()
            .chain(' '..='~')
            .chain(WRITTEN_WHILE_RUNNING)
            .chain(more)
            .collect()
    }

    /// The names of every runtime type reached, whichever module has it.
    pub fn types(&self) -> BTreeSet<&str> {
        self.modules
            .values()
            .flatten()
            .map(String::as_str)
            .collect()
    }

    /// As `reach.json` holds it.
    pub fn to_json(&self) -> Result<String, serde_json::Error> {
        let mut text = serde_json::to_string_pretty(self)?;
        text.push('\n');
        Ok(text)
    }

    /// Reads what [`to_json`](Self::to_json) wrote. `Err` for text that is
    /// not a reach, or one of a version this pass does not write.
    pub fn from_json(text: &str) -> Result<Self, ReachError> {
        let reach: Reach = serde_json::from_str(text)?;
        match reach.version {
            VERSION => Ok(reach),
            // Every field has a default, so a file without the version
            // reads as version 0, which no pass writes.
            0 => Err(ReachError::NoVersion),
            found => Err(ReachError::Version { found }),
        }
    }
}

/// The no-break and narrow no-break spaces, the minus sign and the
/// direction marks number formatting writes (`ljos_i18n::number`), and
/// the ellipsis of an elided text (`ljos_text::elide`): characters no
/// program writes out that every program may draw.
pub const WRITTEN_WHILE_RUNNING: [char; 6] = [
    '\u{a0}', '\u{202f}', '\u{2212}', '\u{200e}', '\u{200f}', '\u{2026}',
];

/// Why a `reach.json` cannot be read.
#[derive(Debug, thiserror::Error)]
pub enum ReachError {
    /// The text is not a reach.
    #[error(transparent)]
    Json(#[from] serde_json::Error),
    /// A reach that says no version: not one a build wrote.
    #[error("{FILE_NAME} has no version, where {VERSION} is read; build it again")]
    NoVersion,
    /// A reach another version wrote, which may mean other things.
    #[error("{FILE_NAME} version {found} where {VERSION} is read; build it again")]
    Version { found: u32 },
}

/// Where a file makes an object only a GPU draws, or draws as it is meant.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct GpuPlace {
    /// The file it is written in, with its extension.
    pub file: String,
    /// 0 where only the file is known: a script the pass cannot parse.
    pub line: u32,
    /// 0 in a script, whose compiled text keeps the lines of the file and
    /// not its columns.
    pub column: u32,
    /// The type made there: `ShaderEffect`, `Window`, or the shader file a
    /// `.ljos` file imports as one (`tint.frag`).
    #[serde(rename = "type")]
    pub type_name: String,
}

impl fmt::Display for GpuPlace {
    /// `Main.qml:4:5: ShaderEffect`; `effects.js:4: ShaderEffect` in a
    /// script.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.file)?;
        for part in [self.line, self.column] {
            if part > 0 {
                write!(f, ":{part}")?;
            }
        }
        write!(f, ": {}", self.type_name)
    }
}

/// An inline component of a file reached.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct InlineReach {
    pub name: String,
    /// Other files may name it: a `.qml` file's always may, a `.ljos`
    /// file's when it is written `export component`.
    pub exported: bool,
    pub reached: bool,
}

/// One value a build cannot follow.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Dynamic {
    /// The file it is written in, with its extension.
    pub file: String,
    pub line: u32,
    pub column: u32,
    pub kind: DynamicKind,
    /// What a build would keep for it, as `--keep` takes it: `*.qml`,
    /// `icons/*.png`, `QtQuick.*`.
    pub keep: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum DynamicKind {
    /// A Loader's `source`.
    Loader,
    /// A component file made by its address: `Qt.createComponent(url)`,
    /// `setSource`, `Component.load`.
    Component,
    /// A type made by its module and name: `Qt.createComponent(module, type)`.
    Type,
    /// A url that names no component: a picture, a font.
    Asset,
    /// A text format computed while the program runs, which may be
    /// Markdown: there is no file to keep, only the Markdown reader to
    /// link (`--with markdown`).
    TextFormat,
    /// A character made from its number while the program runs
    /// (`String.fromCodePoint(code)`): there is no file to keep, but a
    /// build that subsets a font cannot see which glyph it draws, so it
    /// keeps every font it would subset whole.
    Glyph,
    /// A picture whose format is not known before the program runs: an
    /// address computed with no extension written out (`source: name`),
    /// a canvas's `loadImage` of a computed address. There is no file to
    /// keep: the build reads every picture format (`Need::PICTURES`), and
    /// writing the extension out reads only that one.
    Picture,
    /// A type that decodes pictures of its own choosing (a Lottie
    /// animation's images, a `TextureData`'s): like [`Self::Picture`] the
    /// build reads every picture format, but no address in the QML names
    /// them, so there is no extension the author could write out.
    PictureType,
    /// A picture fetched from an address on the network that names no
    /// format by its extension (`https://example.org/photo?id=7`): like
    /// [`Self::Picture`] the build reads every picture format, since what
    /// the server sends is told by its bytes when it comes; an address
    /// that names its format (`…/photo.jpg`) reads only that one.
    NetworkPicture,
    /// A font size, weight or family computed while the program runs
    /// (`font.size: theme.big`): a build that bakes glyphs cannot know
    /// which to bake. A build that draws text with a shaper draws any, so
    /// only the baker tells the author of it.
    TextStyle,
}

/// A dependency of the runtime that a shaken build links only when what
/// it reaches needs it (docs/research/14-tree-shaking.md §5, S5). Each is
/// a feature of `ljos` of the name [`Need::feature`] gives, which a build
/// that shakes nothing, or links the compiler, always turns on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Need {
    /// The locale's alphabet, which orders text: a script that calls
    /// `localeCompare` (S8). Without it every locale orders text as the
    /// `C` locale does, by its UTF-16 code units.
    Collation,
    /// The GIF reader (gif): a picture of the format the QML names
    /// (`img/spinner.gif`, `data:image/gif`) or the build packs, still or
    /// animated. Without it such a picture is an error that names the
    /// feature. Every picture reader is a need of this kind: PNG alone is
    /// always read.
    Gif,
    /// The JPEG readers (zune-jpeg, and jpeg-decoder for the arithmetic
    /// coded and lossless kinds): a `.jpg` or `.jpeg` picture.
    Jpeg,
    /// The Markdown reader: `textFormat: Text.MarkdownText`, a `.md`
    /// document.
    Markdown,
    /// The bundled fixed-pitch face (S8): text set in `monospace`, which
    /// a string written out names (`font.family: "monospace"`, a style
    /// sheet's `ui-monospace`), rich text's `<code>` and `<pre>`, and
    /// Markdown's code. Without it such text is set in Liberation Sans
    /// where the system has no fixed-pitch face of its own.
    Monospace,
    /// The network client: an `http:` or `https:` address, a request a
    /// script sends (`XMLHttpRequest`, `fetch`).
    Network,
    /// The regular expressions a `RegularExpressionValidator` matches
    /// with. A script's `RegExp` is the script engine's own, and needs
    /// nothing.
    Regex,
    /// The SVG renderer (resvg): a `.svg` or `.svgz` picture. It draws
    /// the pictures an SVG embeds itself, so it brings GIF, JPEG and WebP
    /// decoders of its own.
    Svg,
    /// The TIFF reader (tiff): a `.tif` or `.tiff` picture.
    Tiff,
    /// The WebP reader (image-webp): a `.webp` picture.
    Webp,
    /// The reader of WOFF2 and WOFF fonts (S8): a font file of those
    /// packings that the QML names (`FontLoader { source: "a.woff2" }`).
    /// Without it such a font is an error that names the feature.
    Woff,
    /// The workers a script runs on a thread of its own in (a script
    /// runtime and a thread pool of their own): a `WorkerScript` or a
    /// `Worker`. Without them a file that makes one fails to load, saying
    /// which feature brings them.
    Worker,
}

impl Need {
    /// Every one, in the order they are printed.
    pub const ALL: [Need; 12] = [
        Need::Collation,
        Need::Gif,
        Need::Jpeg,
        Need::Markdown,
        Need::Monospace,
        Need::Network,
        Need::Regex,
        Need::Svg,
        Need::Tiff,
        Need::Webp,
        Need::Woff,
        Need::Worker,
    ];

    /// The picture readers, which a picture of a format not known before
    /// the program runs needs every one of.
    pub const PICTURES: [Need; 5] = [Need::Gif, Need::Jpeg, Need::Svg, Need::Tiff, Need::Webp];

    /// The feature that links it, as `--with` and `ljos`'s Cargo features
    /// name it.
    pub fn feature(self) -> &'static str {
        match self {
            Need::Collation => "collation",
            Need::Gif => "gif",
            Need::Jpeg => "jpeg",
            Need::Markdown => "markdown",
            Need::Monospace => "monospace",
            Need::Network => "network",
            Need::Regex => "regex",
            Need::Svg => "svg",
            Need::Tiff => "tiff",
            Need::Webp => "webp",
            Need::Woff => "woff",
            Need::Worker => "worker",
        }
    }

    /// The one a feature links, if it is one of them.
    pub fn from_feature(name: &str) -> Option<Need> {
        Self::ALL.into_iter().find(|need| need.feature() == name)
    }
}

impl fmt::Display for Need {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.feature())
    }
}

/// One file of the project as the pass reads it.
#[derive(Debug, Clone, Copy)]
pub struct ReachFile<'a> {
    /// Its key: its path from the project's root without its extension.
    pub key: &'a str,
    pub compiled: &'a CompiledFile,
    /// Its text, where the pass is to read the scripts in it: without it
    /// a computed value is at its binding's place and the names a script
    /// reads of a module are taken to be all of them.
    pub source: Option<&'a str>,
}

impl ReachFile<'_> {
    /// Its name with its extension: `parts/Gauge.ljos`.
    pub fn name(&self) -> String {
        self.compiled.dialect.file_name(self.key)
    }
}

/// Whether `compiled` was compiled from `text` (its
/// [`CompiledFile::source_hash`]): a text edited since, or another copy of
/// the path, would have the pass read scripts the compiled file does not
/// run, at the same places.
pub fn compiled_from(compiled: &CompiledFile, text: &str) -> bool {
    blake3::hash(text.as_bytes()).as_bytes() == &compiled.source_hash
}

/// What the pass found: what is reached, and what to tell the author.
#[derive(Debug, Clone, Default)]
pub struct Analysis {
    pub reach: Reach,
    /// A `dynamic-reach` warning for each value a build cannot follow
    /// that the author can write out, and an `unreached-file` hint for
    /// each file nothing reaches from the root.
    pub findings: Vec<Finding>,
}

/// A finding of the pass, with the file it is in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finding {
    /// The file's name with its extension.
    pub file: String,
    pub diagnostic: Diagnostic,
}

impl Finding {
    /// As `ljos check` prints it, with the file named `shown`: at its
    /// place, or after the name alone where it is about the whole file.
    pub fn line(&self, shown: &str) -> String {
        let d = &self.diagnostic;
        if d.span.line == 0 {
            let severity = match d.severity {
                Severity::Error => "error",
                Severity::Warning => "warning",
                Severity::Hint => "hint",
            };
            format!("{shown}: {severity}: {} [{}]", d.message, d.code)
        } else {
            format!("{shown}:{d} [{}]", d.code)
        }
    }
}

/// What `files` reach from `root` (a key, `Main`), with what a build
/// could not see. Without a root, or with one that is not among the
/// files, every file is a root and none is unreached.
pub fn analyse(
    files: &[ReachFile<'_>],
    root: Option<&str>,
    oracle: impl Into<AnyOracle>,
) -> Analysis {
    analyse_with(files, root, &oracle.into())
}

fn analyse_with(files: &[ReachFile<'_>], root: Option<&str>, oracle: &AnyOracle) -> Analysis {
    let root = root.filter(|root| files.iter().any(|file| file.key == *root));
    // A text read after its file compiled may hold an edit since: its
    // imports and scripts are not the ones the compiled file runs, so it
    // is read as no text at all.
    let files: Vec<ReachFile<'_>> = files
        .iter()
        .map(|file| ReachFile {
            source: file
                .source
                .filter(|text| compiled_from(file.compiled, text)),
            ..*file
        })
        .collect();
    let files = files.as_slice();
    let project = Project::new(files, root, oracle);
    let roots: Vec<&str> = match root {
        Some(root) => vec![root],
        None => files.iter().map(|file| file.key).collect(),
    };
    let Walked {
        mut reach,
        mut findings,
        ..
    } = project.walk(&roots);
    reach.version = VERSION;
    reach.root = root.map(str::to_owned);
    if let Some(root) = root {
        let seen = project.seen(&roots);
        let mut unreached = BTreeSet::new();
        for file in files {
            let name = file.name();
            // A module's Controller is made from the module.
            if seen.contains(&name) || crate::is_generated(file.key) {
                continue;
            }
            unreached.insert(name);
        }
        for name in &unreached {
            findings.push(Finding {
                file: name.clone(),
                diagnostic: Diagnostic::hint(
                    Code::UnreachedFile,
                    format!("nothing reaches this file from {root}"),
                    SourceSpan::default(),
                ),
            });
        }
        reach.unreached = unreached;
    }
    findings.sort_by(|a, b| {
        (a.diagnostic.severity, &a.file, a.diagnostic.span.start).cmp(&(
            b.diagnostic.severity,
            &b.file,
            b.diagnostic.span.start,
        ))
    });
    findings.dedup();
    Analysis { reach, findings }
}

/// Whether the key is a test's (`tst_button`), which a test runner makes
/// on its own.
fn is_test(key: &str) -> bool {
    key.rsplit('/')
        .next()
        .is_some_and(|stem| stem.starts_with("tst_"))
}

struct Project<'r> {
    files: HashMap<&'r str, &'r ReachFile<'r>>,
    /// The key of the file everything is reached from, which the program
    /// loads itself rather than placing it in another file.
    root: Option<String>,
    /// Of each `.ljos` file with its text, the name each name it imports
    /// from a script is exported as: `count` of `import { count as tally }`.
    exports: HashMap<&'r str, HashMap<String, String>>,
    oracle: &'r AnyOracle,
}

/// One file or inline component: what a type names.
type Unit = (String, Option<String>);

#[derive(Default)]
struct Walk {
    reach: Reach,
    findings: Vec<Finding>,
    units: HashSet<Unit>,
    queue: VecDeque<Unit>,
    files: BTreeSet<String>,
    reads: BTreeMap<String, BTreeSet<String>>,
    /// The scripts whose text has been read for what it needs: one may be
    /// imported by many files.
    scripts: HashSet<String>,
    /// Each text format computed, with what to tell the author of it: kept
    /// only when nothing else the walk reaches needs Markdown already.
    formats: Vec<(Dynamic, Finding)>,
    /// Every character of the strings written in what is reached.
    characters: BTreeSet<char>,
    /// Each character made from its number, with what to tell the author
    /// of it: told only where the reach names a font file, the only kind
    /// a build subsets.
    glyphs: Vec<(Dynamic, Finding)>,
    /// The files and scripts that read a member by a name worked out as
    /// they run (`item[key]`).
    by_key: BTreeSet<String>,
    /// Every string written in what is reached that may name a type.
    type_names: BTreeSet<String>,
}

impl Walk {
    fn need(&mut self, need: Need) {
        self.reach.needs.insert(need);
    }

    /// An object of the type `name` of `module` made at `span` of `file`:
    /// noted when only a GPU draws it.
    fn made(&mut self, file: &str, span: SourceSpan, module: &str, name: &str) {
        if GPU_TYPES.contains(&(module, name)) {
            self.only_gpu(file, span, name);
        }
    }

    /// What only a GPU draws, a `type_name`, made at `span` of `file`.
    fn only_gpu(&mut self, file: &str, span: SourceSpan, type_name: &str) {
        self.reach.gpu.insert(gpu_place(file, span, type_name));
    }

    /// A picture of a format not known before the program runs, at `span`
    /// of `file`: every picture reader, and where it is and why
    /// (`kind`), so the build can say which part of the QML made it read
    /// them all.
    fn any_picture(&mut self, file: &str, span: SourceSpan, kind: DynamicKind) {
        for need in Need::PICTURES {
            self.need(need);
        }
        let dynamic = Dynamic {
            file: file.to_owned(),
            line: span.line,
            column: span.column,
            kind,
            keep: Vec::new(),
        };
        if !self.reach.dynamic.contains(&dynamic) {
            self.reach.dynamic.push(dynamic);
        }
    }

    /// The pictures a value may name (a `loadImage` argument, a picture's
    /// computed `source`): the reader of each format it writes out, every
    /// one where it writes none.
    fn pictures(&mut self, file: &str, span: SourceSpan, value: &[Parts]) {
        for parts in value {
            match picture_value_needs(parts) {
                Some(needs) => {
                    for &need in needs {
                        self.need(need);
                    }
                }
                // `"https://example.org/" + name + ".php?id=7"`: what the
                // server sends is told by its bytes, so there is no
                // extension the author could write out to read fewer.
                None => {
                    let kind = match address(parts) {
                        Value::Written(text) | Value::Pattern(text)
                            if is_network_address(&text) =>
                        {
                            DynamicKind::NetworkPicture
                        }
                        _ => DynamicKind::Picture,
                    };
                    self.any_picture(file, span, kind);
                }
            }
        }
    }

    /// A string written in what is reached: its characters, and the parts
    /// of the runtime what it says needs to set or load it.
    fn text(&mut self, text: &str) {
        self.characters.extend(text.chars());
        if is_type_name(text) {
            self.type_names.insert(text.to_owned());
        }
        if names_fixed_pitch(text) {
            self.need(Need::Monospace);
        }
        if is_woff_file(text) {
            self.need(Need::Woff);
        }
        for &need in picture_needs(text) {
            self.need(need);
        }
        // Rich text's `<img src="…">` and Markdown's `![…](…)`: a
        // picture the text shows, whose address is not the whole string.
        for address in embedded_pictures(text) {
            for &need in picture_needs(address) {
                self.need(need);
            }
        }
        if COLLATING.contains(&text) {
            // `text["localeCompare"](other)`: the method by its name.
            self.need(Need::Collation);
        }
    }

    fn enqueue(&mut self, key: &str, inline: Option<&str>) {
        let unit = (key.to_owned(), inline.map(str::to_owned));
        if self.units.insert(unit.clone()) {
            self.queue.push_back(unit);
        }
    }

    fn unresolved(&mut self, here: &Here<'_>, name: &str) {
        self.reach
            .unresolved
            .entry(here.name.clone())
            .or_default()
            .insert(name.to_owned());
    }

    fn read(&mut self, script: &str, name: &str) {
        self.reads
            .entry(script.to_owned())
            .or_default()
            .insert(name.to_owned());
    }

    /// A string written in what is reached, which may name a file.
    fn name(&mut self, text: &str) {
        if let Some(path) = file_named(text) {
            self.reach.named.insert(path);
        }
    }
}

struct Walked {
    reach: Reach,
    findings: Vec<Finding>,
    /// Each file and inline component the walk went through.
    units: HashSet<Unit>,
}

fn gpu_place(file: &str, span: SourceSpan, type_name: &str) -> GpuPlace {
    GpuPlace {
        file: file.to_owned(),
        line: span.line,
        column: span.column,
        type_name: type_name.to_owned(),
    }
}

/// The file a part of the walk is in.
struct Here<'r> {
    file: &'r ReachFile<'r>,
    name: String,
    /// Its directory from the project's root, `""` at the root.
    dir: &'r str,
}

impl<'r> Here<'r> {
    fn new(file: &'r ReachFile<'r>) -> Self {
        Self {
            file,
            name: file.name(),
            dir: file.key.rsplit_once('/').map_or("", |(dir, _)| dir),
        }
    }

    fn compiled(&self) -> &'r CompiledFile {
        self.file.compiled
    }
}

/// What a property that holds a url is, for what to say of a value
/// computed for it.
struct UrlProperty {
    /// The type of the object, as it is named: `Image`.
    owner: String,
    /// The property, with the group it is in: `source`, `icon.source`.
    property: String,
    /// A Loader's `source`, which names a component.
    loader: bool,
    /// The runtime's, which the author did not declare: a value the
    /// author computes for a property of their own they know about.
    native: bool,
    /// Not known to hold a url, only not known not to: what it may name
    /// is kept, and nothing is said of it.
    quiet: bool,
    /// Of a component's root, so read from the file that places it, which
    /// may be in any directory.
    placed: bool,
}

impl UrlProperty {
    fn kind(&self) -> DynamicKind {
        if self.loader {
            DynamicKind::Loader
        } else {
            DynamicKind::Asset
        }
    }
}

/// What an object's members set: the object's own properties, or a
/// PropertyChanges's target's, which may be one the pass cannot find.
#[derive(Clone, Copy)]
enum Set<'r> {
    Object(&'r ObjectDef),
    /// The PropertyChanges whose target is not known.
    Unknown(&'r ObjectDef),
}

/// The bindings of a unit the pass reads for more than the names in
/// them, by the index of their program.
#[derive(Default)]
struct Watched {
    urls: HashMap<usize, UrlProperty>,
    formats: HashMap<usize, FormatProperty>,
    /// What each object's `font` group writes, by the object.
    styles: Vec<styles::Written>,
    /// A binding of a member of one: which object's, and which member.
    fonts: HashMap<usize, (usize, styles::Member)>,
    /// The bindings of a window's `color`, to where the window is.
    windows: HashMap<usize, GpuPlace>,
}

/// A property of the runtime's that says how an object's text is read:
/// `textFormat`, Ljós's `format`.
struct FormatProperty {
    /// The type of the object, as it is named: `Text`.
    owner: String,
    property: String,
}

impl<'r> Project<'r> {
    fn new(files: &'r [ReachFile<'r>], root: Option<&str>, oracle: &'r AnyOracle) -> Self {
        Self {
            files: files.iter().map(|file| (file.key, file)).collect(),
            root: root.map(str::to_owned),
            exports: files
                .iter()
                .filter(|file| file.compiled.dialect == ljos_ir::Dialect::Ljos)
                .filter_map(|file| Some((file.key, imported_names(file.source?))))
                .collect(),
            oracle,
        }
    }

    fn walk(&self, roots: &[&str]) -> Walked {
        let mut w = Walk::default();
        for root in roots {
            w.enqueue(root, None);
        }
        while let Some((key, inline)) = w.queue.pop_front() {
            let Some(file) = self.files.get(key.as_str()).copied() else {
                continue;
            };
            if w.files.insert(key.clone()) {
                self.file_level(file, &mut w);
            }
            self.unit(file, inline.as_deref(), &mut w);
        }
        let files = std::mem::take(&mut w.files);
        for key in &files {
            let Some(file) = self.files.get(key.as_str()) else {
                continue;
            };
            let inline = inline_reach(file, &w.units);
            if !inline.is_empty() {
                w.reach.inline.insert(file.name(), inline);
            }
        }
        for (script, mut names) in std::mem::take(&mut w.reads) {
            if names.contains("*") {
                names = BTreeSet::from(["*".to_owned()]);
            }
            w.reach.scripts.insert(script, names);
        }
        self.attached_by_key(&files, &mut w);
        let needed = type_needs(&w.reach);
        w.reach.needs.extend(needed);
        // A format that may be Markdown says nothing where Markdown is
        // linked anyway: the build has what it needs whichever it is.
        if !w.reach.needs.contains(&Need::Markdown) {
            for (dynamic, finding) in std::mem::take(&mut w.formats) {
                w.reach.dynamic.push(dynamic);
                w.findings.push(finding);
            }
        }
        // DECISION: Markdown's code (`` `x` ``, a fenced block) is set in
        // the fixed-pitch face, and what a Markdown document holds is not
        // read here: Markdown links the face.
        if w.reach.needs.contains(&Need::Markdown) {
            w.need(Need::Monospace);
        }
        // A character made from its number is recorded always, as a build
        // may subset a font it keeps by `--keep`; the author is told of it
        // only where the QML names a font, as only then may it matter.
        let fonts = w
            .reach
            .assets
            .iter()
            .chain(&w.reach.named)
            .any(|file| is_font_file(file));
        for (dynamic, finding) in std::mem::take(&mut w.glyphs) {
            w.reach.dynamic.push(dynamic);
            if fonts {
                w.findings.push(finding);
            }
        }
        w.reach.characters = std::mem::take(&mut w.characters).into_iter().collect();
        w.reach.dynamic.sort();
        w.reach.dynamic.dedup();
        Walked {
            reach: w.reach,
            findings: w.findings,
            units: w.units,
        }
    }

    /// The native types `item[key]` may read: those in scope of each file
    /// with such a read, its own or a script's it imports. A file of
    /// Ljós's API reads only those that attach so, any other all of them.
    /// The project's own are in [`CompiledFile::named`].
    ///
    /// DECISION: a type is kept where a string written in the program is
    /// its name. One put together as the program runs, or brought from
    /// outside it, keeps nothing: every type would have to be kept for any
    /// `rows[index]`.
    fn attached_by_key(&self, files: &BTreeSet<String>, w: &mut Walk) {
        let names = std::mem::take(&mut w.type_names);
        for file in files.iter().filter_map(|key| self.files.get(key.as_str())) {
            let compiled = Here::new(file).compiled();
            let reads = w.by_key.contains(file.key)
                || compiled
                    .scripts
                    .iter()
                    .any(|script| w.by_key.contains(&script.key));
            if !reads {
                continue;
            }
            let gives_any = compiled.dialect != Dialect::Ljos;
            for import in &compiled.imports {
                let ImportSource::Module(uri) = &import.source else {
                    continue;
                };
                // `item[alias][key]`: the name of the import is a key too.
                if let Some(alias) = import.alias.as_deref()
                    && !(gives_any && names.contains(alias))
                {
                    continue;
                }
                for name in &names {
                    if let Some(ty) = self.oracle.module_type(uri, name)
                        && (gives_any || self.oracle.attached(ty).is_some())
                    {
                        self.native(uri, ty, w);
                    }
                }
            }
        }
    }

    /// The files the program may load from `roots`: what they reach, what
    /// a test reaches (a test is run on its own, so what it reaches is not
    /// unused, though a build of the program leaves it out), and each file
    /// a computed address may name, with what that reaches in turn, until
    /// nothing is added. A file a pattern keeps is not known to be unused,
    /// and nor is what it reaches.
    fn seen(&self, roots: &[&str]) -> BTreeSet<String> {
        let mut roots: Vec<&str> = roots.to_vec();
        roots.extend(self.files.keys().copied().filter(|key| is_test(key)));
        loop {
            let walked = self.walk(&roots);
            // A type made by its module and name is the runtime's: the
            // engine makes it from the registry, never from a file.
            let keeps: Vec<&str> = walked
                .reach
                .dynamic
                .iter()
                .filter(|dynamic| dynamic.kind != DynamicKind::Type)
                .flat_map(|dynamic| dynamic.keep.iter().map(String::as_str))
                .collect();
            let more: Vec<&str> = self
                .files
                .values()
                // A file is in the report once any part of it is walked:
                // only its inline component may be, and a kept file's own
                // root, with all it reaches, may still be loaded.
                .filter(|file| {
                    !walked.units.contains(&(file.key.to_owned(), None))
                        && keeps.iter().any(|keep| keeps_file(keep, file))
                })
                .map(|file| file.key)
                .collect();
            if more.is_empty() {
                return walked.reach.files;
            }
            roots.extend(more);
        }
    }

    /// What any part of a file reaching it takes: its scripts, the texts
    /// it marks for translation, the singletons its programs call into.
    fn file_level(&self, file: &'r ReachFile<'r>, w: &mut Walk) {
        let here = Here::new(file);
        let compiled = here.compiled();
        w.reach.files.insert(here.name.clone());
        for script in &compiled.scripts {
            w.reads.entry(script.key.clone()).or_default();
            // A script only scripts import is read by code the pass does
            // not follow.
            if script.path.is_empty() {
                w.read(&script.key, "*");
            }
            for import in &script.imports {
                w.read(&import.key, "*");
            }
        }
        // A binding reads a named import by its local name, which a
        // renamed one (`import { count as n }`) does not share with the
        // export: the export each names is read where it is imported.
        if compiled.dialect == ljos_ir::Dialect::Ljos
            && let Some(source) = here.file.source
        {
            for (script, name) in named_imports(compiled, source) {
                w.read(&script, &name);
            }
        }
        for script in &compiled.scripts {
            if w.scripts.insert(script.key.clone()) {
                let read = read_script(&script.source);
                if read.network {
                    w.need(Need::Network);
                }
                if read.collates {
                    w.need(Need::Collation);
                }
                // A script that translates says which texts only as it
                // runs (`qsTr(key)`): its file's catalogue is kept whole.
                if read.translates {
                    w.reach.translating.insert(script.key.clone());
                }
                // A script's text is the compiler's making of it, whose
                // places are not the file's: it is told of as a whole.
                if read.by_key {
                    w.by_key.insert(script.key.clone());
                }
                if read.glyphs {
                    w.glyphs
                        .push(glyph(script.key.clone(), SourceSpan::default()));
                }
                w.pictures(&script.key, SourceSpan::default(), &read.pictures);
                for (module, ty) in &read.types {
                    self.script_type(module, ty.as_deref(), w);
                }
                // DECISION: of `Qt.createComponent(module, type)` in a
                // script, the types written out are followed. One it works
                // out is told of nowhere, as an address it works out is not.
                for made in &read.made {
                    if let Some(found) = self.oracle.module_type(&made.module, &made.name) {
                        let span = SourceSpan {
                            line: made.line,
                            ..SourceSpan::default()
                        };
                        w.made(&script.key, span, &made.module, &made.name);
                        self.native(&made.module, found, w);
                    }
                }
                // DECISION: a script's strings name the files beside the
                // QML it loads; a component file a script names is not
                // followed, as a script's addresses never were.
                for text in &read.strings {
                    w.name(text);
                }
                for text in &read.texts {
                    w.text(text);
                }
            }
        }
        for text in &compiled.translations {
            w.text(&text.source);
            w.reach
                .strings
                .entry(text.context.clone())
                .or_default()
                .insert(text.id.clone().unwrap_or_else(|| text.source.clone()));
        }
        match here.file.source {
            // The compiler records a text marked for translation where it
            // is a binding's whole value; one inside an expression
            // (`qsTr("Total") + ": " + n`) is read from the file's text,
            // as `ljos i18n` reads it for the catalogue, under the same
            // context and key.
            Some(source) => self.translated_in(&here, source, w),
            // DECISION: a file whose text the pass does not have may mark
            // any text in its expressions: its catalogue is kept whole.
            None if !compiled.exprs.is_empty() => {
                w.reach.translating.insert(here.name.clone());
            }
            None => {}
        }
        for invocable in &compiled.invocable {
            self.type_edge(&here, &invocable.ty, w);
        }
        for named in &compiled.named {
            self.type_edge(&here, &named.ty, w);
        }
        for script in &compiled.scripts {
            for name in &script.names {
                self.script_name(&here, name, w);
            }
        }
        for import in compiled.imports.iter().filter(|import| import.stands_in) {
            let ImportSource::Module(uri) = &import.source else {
                continue;
            };
            match &import.stood_in {
                None => {
                    w.reach.stood_in.insert(uri.clone());
                }
                Some(types) => {
                    for ty in types {
                        w.reach.stood_in.insert(format!("{uri}.{}", ty.name));
                    }
                }
            }
        }
    }

    /// What a script reads by an import of the file that imports it.
    fn script_name(&self, here: &Here<'r>, name: &Param, w: &mut Walk) {
        match &name.arg {
            Arg::Type(ty) | Arg::Singleton(ty) => self.type_edge(here, ty, w),
            Arg::Types { types, scripts, .. } => {
                for named in types {
                    self.type_edge(here, &named.ty, w);
                }
                self.scripts_behind(here, scripts, w);
            }
            // Another script of the file's: which of its members this one
            // reads is not followed, as for one it imports itself.
            Arg::Namespace {
                source: ImportSource::Path(path),
                ..
            } => {
                if let Some(other) = script_key(here.compiled(), path) {
                    w.read(other, "*");
                }
            }
            _ => {}
        }
    }

    /// The scripts behind an import whose name a script keeps, or reads by
    /// a name it works out: any of them may be read, and any of its names.
    fn scripts_behind(&self, here: &Here<'r>, scripts: &[ljos_ir::NamedScript], w: &mut Walk) {
        for named in scripts {
            if let Some(script) = script_key(here.compiled(), &named.path) {
                w.read(script, "*");
            }
        }
    }

    /// A type a script names through a module it imports (`.import
    /// QtQuick.Controls as C`, then `C.Button` or `C["Button"]`), or, with
    /// no `ty`, any of the module's.
    fn script_type(&self, module: &str, ty: Option<&str>, w: &mut Walk) {
        // Looked up where the running script looks: in the module, then in
        // QtQml. What neither has is undefined in a build that does not
        // shake as well, so it is not an unresolved name.
        let homes = [module, "QtQml"];
        let keep = |ty: &str, w: &mut Walk| {
            let found = |uri| Some((uri, self.oracle.module_type(uri, ty)?));
            if let Some((uri, found)) = homes.into_iter().find_map(found) {
                self.native(uri, found, w);
            }
        };
        if let Some(ty) = ty {
            keep(ty, w);
            return;
        }
        // DECISION: which one a script takes by a name it works out, or of
        // a module it hands on, is known only as it runs: each is kept, as
        // for the name of a file's import (`Arg::Types`), and none is
        // warned of, as nothing is missing then.
        for ty in homes
            .into_iter()
            .flat_map(|uri| self.oracle.type_names(uri))
        {
            keep(&ty, w);
        }
    }

    /// The texts a file's text marks for translation, written out:
    /// `qsTr` and its family, and Ljós's messages (`` t`…` ``).
    fn translated_in(&self, here: &Here<'r>, source: &str, w: &mut Walk) {
        let stem = here.file.key.rsplit('/').next().unwrap_or(here.file.key);
        let dialect = here.file.compiled.dialect;
        let extraction = crate::i18n::extract_qml(source, stem, dialect);
        for message in &extraction.messages {
            w.text(&message.source);
            w.reach
                .strings
                .entry(message.context.clone())
                .or_default()
                .insert(message.id.clone().unwrap_or_else(|| message.source.clone()));
        }
        let messages = crate::i18n::extract::messages_qml(source, dialect);
        for found in &messages.messages {
            let call = &found.call;
            if let Some(message) = &call.message {
                w.text(message);
            }
            if let Some(key) = call.key() {
                w.reach
                    .strings
                    .entry(call.context.clone().unwrap_or_default())
                    .or_default()
                    .insert(key.to_owned());
            }
        }
        // DECISION: what did not parse may mark any text: the catalogue
        // is kept whole rather than lose a text the program shows.
        if extraction.syntax_errors > 0 || messages.syntax_errors > 0 {
            w.reach.translating.insert(here.name.clone());
        }
    }

    /// A file's own component (`inline` none) or one of its inline
    /// components, with the templates written in it.
    fn unit(&self, file: &'r ReachFile<'r>, inline: Option<&str>, w: &mut Walk) {
        let here = Here::new(file);
        let compiled = here.compiled();
        let components: Vec<usize> = (0..compiled.components.len())
            .filter(|&i| owner(compiled, CompIdx(i as u32)) == inline)
            .collect();
        if components.is_empty() {
            if let Some(inline) = inline {
                w.unresolved(
                    &here,
                    &format!("{}.{inline}", ljos_ir::files::stem(&here.name)),
                );
            }
            return;
        }
        let mut watched = Watched::default();
        for &index in &components {
            let at = CompIdx(index as u32);
            let component = &compiled.components[index];
            // A component's root is placed by the file that uses it, and its
            // relative urls are read from there (`ljos_engine`'s
            // `resolve_url`): which file that is, the walk does not carry.
            let placed = !matches!(component.kind, ComponentKind::Template { .. })
                && self.root.as_deref() != Some(file.key);
            for (index, object) in component.objects.iter().enumerate() {
                self.object(&here, at, object, placed && index == 0, &mut watched, w);
            }
        }
        for (index, binding) in compiled.exprs.iter().enumerate() {
            if owner(compiled, binding.scope.component) == inline {
                self.binding(
                    &here,
                    binding,
                    watched.urls.get(&index),
                    watched.formats.get(&index),
                    watched.windows.get(&index),
                    w,
                );
                if let Some(&(object, member)) = watched.fonts.get(&index) {
                    let mut odd = Vec::new();
                    let known = bound_values(&here, index).is_some_and(|values| {
                        watched.styles[object].add(member, &values, &mut odd)
                    });
                    if !known {
                        text_style_computed(&here, binding.span, w);
                    }
                    odd_sizes(&here, odd, binding.span, w);
                }
            }
        }
        for written in &watched.styles {
            written.styles(&mut w.reach.text_styles);
        }
    }

    /// What an object writes of its `font`, for the styles it draws in.
    /// A PropertyChanges's is its target's, changed.
    fn font(
        &self,
        here: &Here<'r>,
        at: CompIdx,
        object: &'r ObjectDef,
        watched: &mut Watched,
        w: &mut Walk,
    ) {
        if self.is_native(&object.ty, "PropertyChanges") {
            self.changed_font(here, at, object, watched, w);
            return;
        }
        if !self.holds_font(here.compiled(), object, 0) {
            return;
        }
        let writes = FontWrites::of(object, &["font"]);
        if let Some(span) = writes.whole {
            text_style_computed(here, span, w);
        }
        if writes.any {
            // An instance writes its members over the font its component's
            // root writes.
            let (mut written, whole) = self.placed_font(&object.ty, 0);
            if whole && let Some((_, write)) = writes.members.first() {
                text_style_computed(here, write.span(), w);
            }
            for (member, _) in &writes.members {
                written.clear(*member);
            }
            self.write_font(here, written, &writes, watched, w);
        }
    }

    /// What the root of the component `ty` names writes of its font, and
    /// of the roots it places in turn: where an instance's font starts.
    /// The default's for a native type. True where a root computes the
    /// whole font, which that root's own walk tells of.
    fn placed_font(&self, ty: &TypeRef, depth: usize) -> (styles::Written, bool) {
        let TypeRef::Component {
            file: other,
            inline,
        } = ty
        else {
            return Default::default();
        };
        let Some(other) = self.files.get(other.as_str()).copied() else {
            return Default::default();
        };
        let Some(root) = component_root(other.compiled, inline.as_deref()) else {
            return Default::default();
        };
        if depth >= DEPTH {
            return Default::default();
        }
        let writes = FontWrites::of(root, &["font"]);
        let (placed, whole) = self.placed_font(&root.ty, depth + 1);
        (
            known_font(&Here::new(other), &writes, placed),
            whole || writes.whole.is_some(),
        )
    }

    /// The fonts a PropertyChanges sets: for each target it names
    /// (`target: label` with `font.size: 40`, or `label.font.size: 40`),
    /// what the target writes of its own, with each member the state
    /// writes in place of the target's.
    fn changed_font(
        &self,
        here: &Here<'r>,
        at: CompIdx,
        changes: &'r ObjectDef,
        watched: &mut Watched,
        w: &mut Walk,
    ) {
        let mut targets: Vec<(Option<&'r ObjectDef>, FontWrites<'r>)> = Vec::new();
        let own = FontWrites::of(changes, &["font"]);
        if own.any || own.whole.is_some() {
            targets.push((target(here, changes), own));
        }
        let mut ids: Vec<&str> = changes
            .grouped
            .iter()
            .filter_map(|group| match group.path.as_slice() {
                [id, font] if font == "font" => Some(id.as_str()),
                // `label.font: other.font`, the target's whole font.
                [id] if group.members.bindings.iter().any(|b| b.name == "font")
                    || group.members.assignments.iter().any(|a| a.name == "font") =>
                {
                    Some(id.as_str())
                }
                _ => None,
            })
            .collect();
        ids.sort_unstable();
        ids.dedup();
        for id in ids {
            let writes = FontWrites::of(changes, &[id, "font"]);
            targets.push((by_id(here.compiled(), at, id), writes));
        }
        for (target, writes) in targets {
            let Some(target) = target else {
                // `target: loader.item`: which font the state changes, and
                // so what its other members are, the pass cannot know.
                if let Some(span) = writes.whole {
                    text_style_computed(here, span, w);
                }
                if let Some(span) = writes.members.first().map(|(_, write)| write.span()) {
                    text_style_computed(here, span, w);
                }
                continue;
            };
            // A target's `font` that is no font (`property string font`)
            // draws in no style, whatever the state writes of it.
            if !self.holds_font(here.compiled(), target, 0) {
                continue;
            }
            if let Some(span) = writes.whole {
                text_style_computed(here, span, w);
            }
            if !writes.any {
                continue;
            }
            let (placed, _) = self.placed_font(&target.ty, 0);
            let mut written = known_font(here, &FontWrites::of(target, &["font"]), placed);
            for (member, _) in &writes.members {
                written.clear(*member);
            }
            self.write_font(here, written, &writes, watched, w);
        }
    }

    /// Adds `writes` to `written`, and keeps it for the unit's styles: a
    /// binding's values are added once the unit's bindings are read.
    fn write_font(
        &self,
        here: &Here<'r>,
        mut written: styles::Written,
        writes: &FontWrites<'r>,
        watched: &mut Watched,
        w: &mut Walk,
    ) {
        let at = watched.styles.len();
        for &(member, write) in &writes.members {
            match write {
                FontWrite::Literal(value, span) => {
                    let mut odd = Vec::new();
                    if !styles::literal(value)
                        .is_some_and(|values| written.add(member, &values, &mut odd))
                    {
                        text_style_computed(here, span, w);
                    }
                    odd_sizes(here, odd, span, w);
                }
                FontWrite::Bound(expr, _) => {
                    watched.fonts.insert(expr, (at, member));
                }
            }
        }
        watched.styles.push(written);
    }

    /// Whether `object`'s `font` is a font, which a style is read from.
    /// One the object declares is the author's: a font where it is typed
    /// one or aliases one. A component's is found on its root; a native
    /// type's is one unless the type table says it holds something else.
    fn holds_font(&self, file: &CompiledFile, object: &ObjectDef, depth: usize) -> bool {
        if depth >= DEPTH {
            return false;
        }
        if let Some(declared) = object.properties.iter().find(|p| p.name == "font") {
            let Some(alias) = &declared.alias else {
                return declared.ty == "font" && !declared.is_list;
            };
            let [aliased] = alias.path.as_slice() else {
                return false;
            };
            let target = alias.object.and_then(|at| {
                file.components
                    .get(at.component.index())?
                    .objects
                    .get(at.object.index())
            });
            // An alias the pass cannot follow may be a font.
            return target.is_none_or(|target| {
                aliased == "font" && self.holds_font(file, target, depth + 1)
            });
        }
        if let TypeRef::Component {
            file: other,
            inline,
        } = &object.ty
        {
            return self.files.get(other.as_str()).is_none_or(|other| {
                component_root(other.compiled, inline.as_deref())
                    .is_none_or(|root| self.holds_font(other.compiled, root, depth + 1))
            });
        }
        let Some(ty) = self.native_of(&object.ty, 0) else {
            return true;
        };
        self.oracle
            .property_type(ty, "font")
            .is_none_or(|written| written.to_ascii_lowercase().contains("font"))
    }

    /// `at`: the component the object is in. `placed`: the object is the
    /// root of a component another file may place.
    #[allow(clippy::too_many_arguments)]
    fn object(
        &self,
        here: &Here<'r>,
        at: CompIdx,
        object: &'r ObjectDef,
        placed: bool,
        watched: &mut Watched,
        w: &mut Walk,
    ) {
        self.type_edge(here, &object.ty, w);
        match &object.ty {
            // Only the compiler writes the type of a shader file, so the
            // place is where the author puts it.
            TypeRef::Native { module, name } if self.shader_of(here.file.key).is_none() => {
                w.made(&here.name, object.span, module, name);
            }
            TypeRef::Component { file, .. } => {
                if let Some(shader) = self.shader_of(file) {
                    w.only_gpu(&here.name, object.span, shader);
                }
            }
            _ => {}
        }
        if let TypeRef::Native { module, name } = &object.ty
            && TYPE_NEEDS.iter().any(|&(m, n, needs)| {
                module.as_str() == m && name.as_str() == n && needs == Need::PICTURES
            })
        {
            w.any_picture(&here.name, object.span, DynamicKind::PictureType);
        }
        for declared in &object.properties {
            self.declared_type(here, &declared.ty, w);
        }
        for attached in &object.attached {
            self.type_edge(here, &attached.ty, w);
            let set = Set::Object(object);
            self.members(here, set, None, false, &attached.members, watched, w);
        }
        // What a PropertyChanges sets is its target's: `source` there is
        // the target's, a Loader's maybe.
        let changes = self.is_native(&object.ty, "PropertyChanges");
        let set = if changes {
            target(here, object).map_or(Set::Unknown(object), Set::Object)
        } else {
            Set::Object(object)
        };
        let placed = placed && !changes;
        self.members(
            here,
            set,
            Some(&[][..]),
            placed,
            &object.members,
            watched,
            w,
        );
        for group in &object.grouped {
            // `rect.source: …` of a PropertyChanges: the group is the
            // object with that id, as the PropertyChanges sees it.
            let by_id = group
                .path
                .split_first()
                .filter(|_| changes)
                .and_then(|(id, rest)| Some((by_id(here.compiled(), at, id)?, rest)));
            let (set, path, placed) = match by_id {
                Some((found, rest)) => (Set::Object(found), rest, false),
                None => (set, group.path.as_slice(), placed),
            };
            self.members(here, set, Some(path), placed, &group.members, watched, w);
        }
        self.font(here, at, object, watched, w);
        // A Worker's thread calls its module's `onMessage`, which no file
        // names: that export is read. Named `Worker` is enough, as the
        // compiler ships the module of any object so named.
        if type_name(&object.ty) == "Worker" || self.is_native(&object.ty, "Worker") {
            for assignment in &object.members.assignments {
                if assignment.name == "module"
                    && let Literal::String(path) = &assignment.value
                    && let Some(script) = script_key(here.compiled(), path)
                {
                    w.read(script, "onMessage");
                }
            }
        }
        // A Binding's `value` is what it sets on its target's property.
        if self.is_native(&object.ty, "Binding")
            && let Some(format) = self.bound_format(here, at, object)
        {
            let members = &object.members;
            if members.assignments.iter().any(|assignment| {
                assignment.name == "value"
                    && matches!(assignment.value, Literal::Number(number) if number == MARKDOWN_TEXT)
            }) {
                w.need(Need::Markdown);
            }
            if let Some(binding) = members.bindings.iter().find(|b| b.name == "value") {
                watched.formats.insert(binding.expr.index(), format);
            }
        }
    }

    /// `path` is the group the members are in, none for what a type
    /// attaches, whose urls the pass does not look up. `placed`: they are
    /// of a component's root.
    #[allow(clippy::too_many_arguments)]
    fn members(
        &self,
        here: &Here<'r>,
        set: Set<'r>,
        path: Option<&[String]>,
        placed: bool,
        members: &Members,
        watched: &mut Watched,
        w: &mut Walk,
    ) {
        let url_member = |name: &str| {
            let mut url = self.url_member(here, set, path?, name)?;
            url.placed = placed && !url.quiet;
            Some(url)
        };
        for assignment in &members.assignments {
            let url = url_member(&assignment.name);
            let is_url = url.as_ref().is_some_and(|url| !url.quiet);
            self.literal(here, &assignment.value, is_url, w);
            // `source: "https://…/photo.php?id=7"`, written out: what the
            // server sends is told by its bytes, as a computed one is.
            if let Literal::String(text) = &assignment.value
                && url.as_ref().is_some_and(shows_picture)
                && is_unnamed_network_picture(text)
            {
                w.any_picture(&here.name, assignment.span, DynamicKind::NetworkPicture);
            }
            if names_icon(path, &assignment.name)
                && !matches!(&assignment.value, Literal::String(name) if name.is_empty())
            {
                w.need(Need::Svg);
            }
            // `textFormat: 3` is Markdown as `Text.MarkdownText` is, where
            // the property is the runtime's.
            if let Literal::Number(number) = &assignment.value
                && *number == MARKDOWN_TEXT
                && path.is_some_and(<[String]>::is_empty)
                && self.format_property(here, set, &assignment.name).is_some()
            {
                w.need(Need::Markdown);
            }
            if let Literal::Color(text) | Literal::String(text) = &assignment.value
                && is_see_through(text)
                && let Some(window) = self.window_colour(here, set, path, &assignment.name)
            {
                w.reach.see_through.insert(window);
            }
            if let Some(url) = url.filter(|url| url.placed) {
                let mut keeps = Vec::new();
                placed_keeps(&assignment.value, &mut keeps);
                placed_dynamic(here, &url, assignment.span, keeps, w);
            }
        }
        for binding in &members.bindings {
            if let Some(url) = url_member(&binding.name) {
                watched.urls.insert(binding.expr.index(), url);
            }
            if names_icon(path, &binding.name) {
                w.need(Need::Svg);
            }
            if path.is_some_and(<[String]>::is_empty)
                && let Some(format) = self.format_property(here, set, &binding.name)
            {
                watched.formats.insert(binding.expr.index(), format);
            }
            if let Some(window) = self.window_colour(here, set, path, &binding.name) {
                watched.windows.insert(binding.expr.index(), window);
            }
        }
    }

    /// The window the members set, where `name` of them is its colour,
    /// which what is behind it may be seen through.
    fn window_colour(
        &self,
        here: &Here<'r>,
        set: Set<'r>,
        path: Option<&[String]>,
        name: &str,
    ) -> Option<GpuPlace> {
        let Set::Object(object) = set else {
            return None;
        };
        (name == "color"
            && path.is_some_and(<[String]>::is_empty)
            && self.is_native(&object.ty, "Window"))
        .then(|| gpu_place(&here.name, object.span, type_name(&object.ty)))
    }

    /// The shader file, without its directory, whose type the file `key`
    /// is ([`crate::shader`]). A pass over some of a project's files alone
    /// has no such file to read, and goes by its key.
    fn shader_of<'k>(&self, key: &'k str) -> Option<&'k str> {
        match self.files.get(key) {
            Some(file) => crate::shader::of_type(key, file.compiled),
            None => crate::shader::at(key),
        }
    }

    /// `name` of what the members set, where it is a property that says
    /// how text is read.
    fn format_property(&self, here: &Here<'r>, set: Set<'r>, name: &str) -> Option<FormatProperty> {
        match set {
            Set::Object(object) => {
                self.is_text_format(here.compiled(), object, name)
                    .then(|| FormatProperty {
                        owner: type_name(&object.ty).to_owned(),
                        property: name.to_owned(),
                    })
            }
            // A PropertyChanges's own (`explicit`) is no format.
            Set::Unknown(changes)
                if self
                    .native_of(&changes.ty, 0)
                    .is_some_and(|ty| self.oracle.property(ty, name).is_some()) =>
            {
                None
            }
            Set::Unknown(changes) => may_be_format(name).then(|| FormatProperty {
                owner: format!("{}'s target", type_name(&changes.ty)),
                property: name.to_owned(),
            }),
        }
    }

    /// What a Binding object's `value` sets, where that says how text is
    /// read: `Binding { target: label; property: "textFormat"; value: 3 }`,
    /// or `Binding on textFormat { value: 3 }` in the Text.
    fn bound_format(
        &self,
        here: &Here<'r>,
        at: CompIdx,
        binding: &ObjectDef,
    ) -> Option<FormatProperty> {
        let file = here.compiled();
        if let Some(on) = &binding.on {
            let [name] = on.as_slice() else {
                return None;
            };
            let parent = file
                .components
                .get(at.index())?
                .objects
                .get(binding.parent?.index())?;
            return self.format_property(here, Set::Object(parent), name);
        }
        // DECISION: a property computed by name (`property: which`) is
        // not followed: which one it is is the program's.
        let name = binding
            .members
            .assignments
            .iter()
            .find(|assignment| assignment.name == "property")
            .and_then(|assignment| match &assignment.value {
                Literal::String(name) => Some(name),
                _ => None,
            })?;
        let set = target(here, binding).map_or(Set::Unknown(binding), Set::Object);
        self.format_property(here, set, name)
    }

    /// Whether `name`, in the group `path`, of what the members set, is a
    /// property that holds a url.
    fn url_member(
        &self,
        here: &Here<'r>,
        set: Set<'r>,
        path: &[String],
        name: &str,
    ) -> Option<UrlProperty> {
        match set {
            Set::Object(object) => self.url_property(here.compiled(), object, path, name),
            // A PropertyChanges's own (`target`, `explicit`) is no url.
            Set::Unknown(changes)
                if path.is_empty()
                    && self
                        .native_of(&changes.ty, 0)
                        .is_some_and(|ty| self.oracle.property(ty, name).is_some()) =>
            {
                None
            }
            // DECISION: what a PropertyChanges sets on a target the pass
            // cannot find (`target: loader.item`) may be a Loader's source:
            // what it may name is kept, and not warned of, so no file it
            // loads is said to be unused.
            Set::Unknown(_) => Some(UrlProperty {
                owner: "PropertyChanges".to_owned(),
                property: path
                    .iter()
                    .map(String::as_str)
                    .chain([name])
                    .collect::<Vec<_>>()
                    .join("."),
                loader: true,
                native: false,
                quiet: true,
                placed: false,
            }),
        }
    }

    /// Whether `name` is the property of the runtime's that says how the
    /// object's text is read: `textFormat`, or one whose type is a text
    /// format (Ljós's `format`). One the object of `file` declares is the
    /// author's, unless it aliases one that is; a component's is found on
    /// its root, then on what that is built on.
    fn is_text_format(&self, file: &CompiledFile, object: &ObjectDef, name: &str) -> bool {
        self.text_format_of(file, object, name, 0)
    }

    fn text_format_of(
        &self,
        file: &CompiledFile,
        object: &ObjectDef,
        name: &str,
        depth: usize,
    ) -> bool {
        if depth >= DEPTH {
            return false;
        }
        if let Some(declared) = object.properties.iter().find(|p| p.name == name) {
            // `property alias format: t.textFormat` is the Text's.
            let Some(alias) = &declared.alias else {
                return false;
            };
            let [aliased] = alias.path.as_slice() else {
                return false;
            };
            let target = alias.object.and_then(|at| {
                file.components
                    .get(at.component.index())?
                    .objects
                    .get(at.object.index())
            });
            return target
                .is_some_and(|target| self.text_format_of(file, target, aliased, depth + 1));
        }
        if let TypeRef::Component {
            file: other,
            inline,
        } = &object.ty
        {
            return self.files.get(other.as_str()).is_some_and(|other| {
                component_root(other.compiled, inline.as_deref())
                    .is_some_and(|root| self.text_format_of(other.compiled, root, name, depth + 1))
            });
        }
        let Some(ty) = self.native_of(&object.ty, 0) else {
            return false;
        };
        if self.oracle.property(ty, name).is_none() {
            return false;
        }
        name == "textFormat"
            || self
                .oracle
                .property_type(ty, name)
                .is_some_and(|written| written.ends_with("TextFormat"))
    }

    fn literal(&self, here: &Here<'r>, value: &Literal, is_url: bool, w: &mut Walk) {
        if let Literal::String(text) = value {
            w.text(text);
        }
        if let Literal::String(text) = value
            && is_network_address(text)
        {
            // DECISION: any string written out that is an address on the
            // network links the client, whatever reads it: one opened in
            // the system's browser (`Qt.openUrlExternally`) links it too.
            w.need(Need::Network);
        }
        match value {
            Literal::String(text) if is_url => self.url_value(here, text, w),
            Literal::String(text) => {
                self.named_file(here, text, w);
                w.name(text);
            }
            Literal::Enum(value) => {
                if is_markdown(value) {
                    w.need(Need::Markdown);
                }
                self.type_edge(here, &value.ty, w);
            }
            Literal::Translatable(text) => {
                // The text shown where no catalogue has it: its source.
                w.text(&text.source);
                w.reach
                    .strings
                    .entry(text.context.clone())
                    .or_default()
                    .insert(text.id.clone().unwrap_or_else(|| text.source.clone()));
            }
            Literal::List(items) => {
                for item in items {
                    self.literal(here, item, is_url, w);
                }
            }
            Literal::Object(fields) => {
                for (_, value) in fields {
                    self.literal(here, value, false, w);
                }
            }
            _ => {}
        }
    }

    /// A url written out: a component file, or a file to keep as it is.
    fn url_value(&self, here: &Here<'r>, text: &str, w: &mut Walk) {
        // One computed (`"https" + "://…"`) has no string that says so.
        if is_network_address(text) {
            w.need(Need::Network);
        }
        // A document the runtime reads by its name (`textDocument.source`)
        // is Markdown by its extension, wherever it is.
        if is_markdown_file(text) {
            w.need(Need::Markdown);
        }
        let path = locate(here.dir, text).filter(|path| !path.is_empty());
        if let Some(path) = &path {
            if self.file_at(path, w) {
                return;
            }
            if ljos_ir::files::is_component_file(path) {
                w.unresolved(here, text);
                return;
            }
        }
        // A program's own file at an address of its module, or one its
        // build lists (`qrc:/qt/qml/Shapes/icons/dot.png`, or Qt's `:/`
        // for one): kept by the address the pack has as well as by the
        // project's file of that path.
        if is_resource_address(text) {
            w.name(text);
            return;
        }
        match path {
            Some(path) => {
                w.reach.assets.insert(path);
            }
            // It climbs above the project's root: from where, in a build
            // of several directories, is not known, so it is read as a
            // string that may name a file (one with a scheme names none).
            None => w.name(text),
        }
    }

    /// Any string that names a component file of the project reaches it:
    /// `property string page: "Page.qml"` is read by a Loader somewhere.
    fn named_file(&self, here: &Here<'r>, text: &str, w: &mut Walk) {
        if let Some(path) = locate(here.dir, text)
            && ljos_ir::files::is_component_file(&path)
        {
            self.file_at(&path, w);
        }
    }

    /// Reaches the component file at `path`, from the project's root, as
    /// the engine finds it: by its key, the path without its extension, so
    /// `Page.qml` loads `Page.ljos` where that is the file there is.
    fn file_at(&self, path: &str, w: &mut Walk) -> bool {
        let key = ljos_ir::files::stem(path);
        if !self.files.contains_key(key) {
            return false;
        }
        w.enqueue(key, None);
        true
    }

    fn type_edge(&self, here: &Here<'r>, ty: &TypeRef, w: &mut Walk) {
        match ty {
            TypeRef::Native { module, name } => {
                if !module.is_empty() && !name.is_empty() {
                    w.reach
                        .modules
                        .entry(module.clone())
                        .or_default()
                        .insert(name.clone());
                }
            }
            TypeRef::Component { file, inline } => {
                if self.files.contains_key(file.as_str()) {
                    w.enqueue(file, inline.as_deref());
                } else {
                    w.unresolved(here, file);
                }
            }
            TypeRef::Unresolved(name) => {
                if !name.is_empty() {
                    w.unresolved(here, name);
                }
            }
        }
    }

    fn native(&self, uri: &str, ty: AnyType, w: &mut Walk) {
        let module = self.oracle.module(ty).unwrap_or_else(|| uri.to_owned());
        w.reach
            .modules
            .entry(module)
            .or_default()
            .insert(self.oracle.name(ty).to_owned());
    }

    /// The type a property is declared with (`property Item content`),
    /// which the IR keeps as written: found as the compiler finds a type.
    /// DECISION: a name that starts in lower case is a value type
    /// (`int`, `url`, `var`) and reaches nothing.
    fn declared_type(&self, here: &Here<'r>, written: &str, w: &mut Walk) {
        let written = written.trim();
        let name = written
            .strip_prefix("list<")
            .and_then(|inner| inner.strip_suffix('>'))
            .unwrap_or(written)
            .trim();
        if !name.starts_with(|c: char| c.is_ascii_uppercase()) {
            return;
        }
        let compiled = here.compiled();
        if let Some((alias, ty)) = name.split_once('.') {
            if !self.imported_type(here, Some(alias), ty, w) {
                w.unresolved(here, name);
            }
            return;
        }
        if compiled
            .components
            .iter()
            .any(|c| matches!(c.kind, ComponentKind::Inline) && c.name == name)
        {
            w.enqueue(here.file.key, Some(name));
            return;
        }
        // `import "ripple.wgsl" as Ripple`: the type the shader is.
        for import in &compiled.imports {
            if let ImportSource::Path(path) = &import.source
                && import.alias.as_deref() == Some(name)
                && ljos_ir::is_shader_path(path)
                && self.dir_type(here, path, crate::shader::TYPE, w)
            {
                return;
            }
        }
        if !self.imported_type(here, None, name, w) {
            w.unresolved(here, name);
        }
    }

    /// The type `name` of what the file imports under `alias` is found:
    /// reach it. The order is `ljos_front`'s `Types`': the imports the file
    /// writes from the last to the first (in a `.qml` file those that only
    /// bring the type after those that have it), the file's own directory,
    /// then the prelude.
    fn imported_type(
        &self,
        here: &Here<'r>,
        alias: Option<&str>,
        name: &str,
        w: &mut Walk,
    ) -> bool {
        let compiled = here.compiled();
        let imports = |implicit: bool| {
            compiled
                .imports
                .iter()
                .rev()
                .filter(move |i| i.implicit == implicit && i.alias.as_deref() == alias)
        };
        let module = |import: &'r Import| match &import.source {
            ImportSource::Module(uri) => Some((uri, self.oracle.module_type(uri, name)?)),
            ImportSource::Path(_) => None,
        };
        let mut brought = None;
        for import in imports(false) {
            if let ImportSource::Path(path) = &import.source {
                if !is_script_path(path) && self.dir_type(here, path, name, w) {
                    return true;
                }
            } else if let Some((uri, found)) = module(import) {
                if compiled.dialect == ljos_ir::Dialect::Ljos || !self.oracle.only_brings(uri, name)
                {
                    self.native(uri, found, w);
                    return true;
                }
                brought.get_or_insert((uri, found));
            }
        }
        if brought.is_none() && alias.is_none() && self.dir_type(here, ".", name, w) {
            return true;
        }
        let Some((uri, found)) = brought.or_else(|| imports(true).find_map(module)) else {
            return false;
        };
        self.native(uri, found, w);
        true
    }

    /// The type `name` of the directory `dir` (from the file's own) is a
    /// file of the project: reach it.
    fn dir_type(&self, here: &Here<'r>, dir: &str, name: &str, w: &mut Walk) -> bool {
        let Some(dir) = resolve(here.dir, dir) else {
            return false;
        };
        let key = if dir.is_empty() {
            name.to_owned()
        } else {
            format!("{dir}/{name}")
        };
        if self.files.contains_key(key.as_str()) {
            w.enqueue(&key, None);
            true
        } else {
            false
        }
    }

    /// Whether `name`, in the group `path`, is a property of the object
    /// of `file` that holds a url. A property the object declares is its
    /// own, or the one it aliases; a component's is found on its root, then
    /// on what that is built on.
    fn url_property(
        &self,
        file: &CompiledFile,
        object: &ObjectDef,
        path: &[String],
        name: &str,
    ) -> Option<UrlProperty> {
        let (loader, native) = self.url_kind(file, object, path, name, 0)?;
        let property = if path.is_empty() {
            name.to_owned()
        } else {
            format!("{}.{name}", path.join("."))
        };
        Some(UrlProperty {
            owner: type_name(&object.ty).to_owned(),
            property,
            loader,
            native,
            quiet: false,
            placed: false,
        })
    }

    /// Whether the property holds a url: (it is a Loader's `source`, it is
    /// the runtime's).
    fn url_kind(
        &self,
        file: &CompiledFile,
        object: &ObjectDef,
        path: &[String],
        name: &str,
        depth: usize,
    ) -> Option<(bool, bool)> {
        if depth >= DEPTH {
            return None;
        }
        if path.is_empty() {
            if let Some(declared) = object.properties.iter().find(|p| p.name == name) {
                // `property alias page: loader.source` is the Loader's.
                if let Some(alias) = &declared.alias {
                    let at = alias.object?;
                    let target = file
                        .components
                        .get(at.component.index())?
                        .objects
                        .get(at.object.index())?;
                    let (last, group) = alias.path.split_last()?;
                    return self.url_kind(file, target, group, last, depth + 1);
                }
                return (declared.ty == "url" && !declared.is_list).then_some((false, false));
            }
            return self.url_of_type(&object.ty, name, depth + 1);
        }
        // `icon.source`: a group is the runtime's, through the type of
        // the value of each property on the way.
        let mut ty = self.native_of(&object.ty, 0)?;
        for part in path {
            ty = self.oracle.property(ty, part)?.value?;
        }
        let property = self.oracle.property(ty, name)?;
        (property.is_url && !property.is_list).then_some((false, true))
    }

    /// Whether the property `name` of `ty` holds a url: (it is a Loader's
    /// `source`, it is the runtime's).
    fn url_of_type(&self, ty: &TypeRef, name: &str, depth: usize) -> Option<(bool, bool)> {
        match ty {
            TypeRef::Native {
                module,
                name: type_name,
            } => {
                let found = self.oracle.module_type(module, type_name)?;
                let property = self.oracle.property(found, name)?;
                if !property.is_url || property.is_list {
                    return None;
                }
                Some((name == "source" && self.is_loader(found), true))
            }
            TypeRef::Component { file, inline } => {
                let other = self.files.get(file.as_str())?.compiled;
                let root = component_root(other, inline.as_deref())?;
                self.url_kind(other, root, &[], name, depth)
            }
            TypeRef::Unresolved(_) => None,
        }
    }

    /// The runtime's type a component is built on.
    fn native_of(&self, ty: &TypeRef, depth: usize) -> Option<AnyType> {
        match ty {
            TypeRef::Native { module, name } => self.oracle.module_type(module, name),
            TypeRef::Component { file, inline } if depth < DEPTH => {
                let other = self.files.get(file.as_str())?.compiled;
                let root = component_root(other, inline.as_deref())?;
                self.native_of(&root.ty, depth + 1)
            }
            _ => None,
        }
    }

    fn is_loader(&self, ty: AnyType) -> bool {
        self.descends(ty, "Loader")
    }

    /// Whether what `ty` is built on is the runtime's `name` or made from it.
    fn is_native(&self, ty: &TypeRef, name: &str) -> bool {
        self.native_of(ty, 0)
            .is_some_and(|ty| self.descends(ty, name))
    }

    /// Whether the id `name`, as the binding reads it, is an object of the
    /// file built on a type of the runtime that is no Loader.
    fn is_not_loader(&self, here: &Here<'r>, binding: &Binding, name: &str) -> bool {
        let Some(reference) = binding.refs.iter().find(|r| r.name == name) else {
            return false;
        };
        let (Resolved::Id(at) | Resolved::OuterId(at)) = &reference.resolved else {
            return false;
        };
        let Some(object) = here
            .compiled()
            .components
            .get(at.component.index())
            .and_then(|component| component.objects.get(at.object.index()))
        else {
            return false;
        };
        self.native_of(&object.ty, 0)
            .is_some_and(|ty| !self.is_loader(ty))
    }

    fn descends(&self, ty: AnyType, name: &str) -> bool {
        let mut at = Some(ty);
        for _ in 0..DEPTH {
            let Some(ty) = at else {
                return false;
            };
            if self.oracle.name(ty) == name {
                return true;
            }
            at = self.oracle.prototype(ty);
        }
        false
    }

    /// One script of the file: the types and singletons its names are,
    /// what it reads of the scripts the file imports, and what it names
    /// by a string.
    #[allow(clippy::too_many_arguments)]
    fn binding(
        &self,
        here: &Here<'r>,
        binding: &Binding,
        url: Option<&UrlProperty>,
        format: Option<&FormatProperty>,
        window: Option<&GpuPlace>,
        w: &mut Walk,
    ) {
        let compiled = here.compiled();
        // Each name a script module is imported under (`Calc`, or the
        // `$import0` a named import is read through; `S.Prices` for one a
        // `qmldir` lists behind an import's name), to the module's key.
        let mut namespaces: HashMap<&str, &str> = HashMap::new();
        for param in &binding.params {
            self.arg(here, &param.arg, compiled, &mut namespaces, w);
        }
        for reference in &binding.refs {
            self.resolved(
                here,
                &reference.name,
                &reference.resolved,
                compiled,
                &namespaces,
                w,
            );
        }
        let text = here
            .file
            .source
            .and_then(|source| source.get(binding.span.start as usize..binding.span.end as usize));
        let Some(scanned) = text.and_then(|text| scan(text, &namespaces)) else {
            // DECISION: a script the pass cannot read may read anything of
            // what it imports, and its value may be anything.
            for script in namespaces.values() {
                w.read(script, "*");
            }
            if let Some(text) = text {
                if mentions_network(text) {
                    w.need(Need::Network);
                }
                if mentions_collation(text) {
                    w.need(Need::Collation);
                }
                if mentions_translation(text) {
                    w.reach.translating.insert(here.name.clone());
                }
                if mentions_glyph(text) {
                    w.glyphs.push(glyph(here.name.clone(), binding.span));
                }
                // DECISION: one the pass cannot read may read by a key.
                w.by_key.insert(here.file.key.to_owned());
                if text.contains(PICTURE_LOADER) {
                    w.any_picture(&here.name, binding.span, DynamicKind::Picture);
                }
                let quotes = quoted(text);
                for quote in &quotes {
                    w.name(quote);
                    w.text(quote);
                }
                for made in made_from_quotes(text, &quotes) {
                    if let Some(found) = self.oracle.module_type(&made.module, &made.name) {
                        w.made(&here.name, binding.span, &made.module, &made.name);
                        self.native(&made.module, found, w);
                    }
                }
                if let Some(window) = window
                    && quotes.iter().any(|quote| is_see_through(quote))
                {
                    w.reach.see_through.insert(window.clone());
                }
            }
            if let Some(url) = url {
                self.url_binding(here, binding, url, &[vec![None]], w);
            }
            if let Some(format) = format {
                self.format_binding(here, binding, format, w);
            }
            return;
        };
        if scanned.network {
            w.need(Need::Network);
        }
        if scanned.collates {
            w.need(Need::Collation);
        }
        if scanned.by_key {
            w.by_key.insert(here.file.key.to_owned());
        }
        // A text translated by a key it computes (`qsTr(key)`) may be any
        // of the catalogue's.
        if scanned.computes_translation {
            w.reach.translating.insert(here.name.clone());
        }
        for text in &scanned.texts {
            w.text(text);
        }
        for &at in &scanned.glyphs {
            w.glyphs
                .push(glyph(here.name.clone(), place(here, binding, at)));
        }
        for (value, at) in &scanned.pictures {
            w.pictures(&here.name, place(here, binding, *at), value);
        }
        for (alias, member) in &scanned.reads {
            if let Some(script) = namespaces.get(alias.as_str()) {
                w.read(script, member.as_deref().unwrap_or("*"));
            }
        }
        for text in &scanned.strings {
            self.named_file(here, text, w);
            w.name(text);
        }
        for call in &scanned.calls {
            self.call(here, binding, call, w);
        }
        if let Some(window) = window
            && (scanned.see_through || scanned.strings.iter().any(|text| is_see_through(text)))
        {
            w.reach.see_through.insert(window.clone());
        }
        if let Some(url) = url {
            let value = scanned.value.unwrap_or_else(|| vec![vec![None]]);
            self.url_binding(here, binding, url, &value, w);
        }
        if let Some(format) = format {
            match scanned.format {
                Some(true) => w.need(Need::Markdown),
                Some(false) => {}
                None => self.format_binding(here, binding, format, w),
            }
        }
    }

    fn arg<'b>(
        &self,
        here: &Here<'r>,
        arg: &'b Arg,
        compiled: &'b CompiledFile,
        namespaces: &mut HashMap<&'b str, &'b str>,
        w: &mut Walk,
    ) {
        match arg {
            Arg::Type(ty) | Arg::Singleton(ty) | Arg::Attached { ty, .. } => {
                self.type_edge(here, ty, w);
            }
            // DECISION: which of an import's types a script reads by a name
            // it works out is known only as it runs: each of them is kept,
            // and none is warned of, as nothing is missing then.
            Arg::Types { types, scripts, .. } => {
                for named in types {
                    self.type_edge(here, &named.ty, w);
                }
                self.scripts_behind(here, scripts, w);
            }
            Arg::Context {
                fallback: Some(fallback),
                ..
            }
            | Arg::MadeIn {
                fallback: Some(fallback),
                ..
            } => self.arg(here, fallback, compiled, namespaces, w),
            Arg::Namespace {
                alias,
                source: ImportSource::Path(path),
            } if is_script_path(path) => {
                if let Some(script) = script_key(compiled, path) {
                    namespaces.insert(alias, script);
                }
            }
            _ => {}
        }
    }

    fn resolved(
        &self,
        here: &Here<'r>,
        name: &str,
        resolved: &Resolved,
        compiled: &CompiledFile,
        namespaces: &HashMap<&str, &str>,
        w: &mut Walk,
    ) {
        match resolved {
            Resolved::Attached { ty, .. } | Resolved::Singleton(ty) | Resolved::Type(ty) => {
                self.type_edge(here, ty, w);
            }
            Resolved::Enum(value) => {
                if is_markdown(value) {
                    w.need(Need::Markdown);
                }
                self.type_edge(here, &value.ty, w);
            }
            Resolved::Global { .. } | Resolved::Unknown if NETWORK_GLOBALS.contains(&name) => {
                w.need(Need::Network);
            }
            Resolved::ContextProp {
                fallback: Some(fallback),
                ..
            } => self.resolved(here, name, fallback, compiled, namespaces, w),
            // `count` of `import { count } from "./logic.lts"`: the name
            // is the export read. `Logic` of `import * as Logic` is a
            // namespace, whose members the script's text says.
            Resolved::ImportNs(ImportSource::Path(path))
                if is_script_path(path) && !namespaces.contains_key(name) =>
            {
                if let Some(script) = script_key(compiled, path)
                    && !is_behind(namespaces, name, script)
                {
                    // DECISION: without the file's text the export a name
                    // stands for is not known, so all of them are read.
                    let export = self
                        .exports
                        .get(here.file.key)
                        .and_then(|names| names.get(name))
                        .map_or("*", String::as_str);
                    w.read(script, export);
                }
            }
            _ => {}
        }
    }

    /// A text format computed while the program runs: it may be Markdown,
    /// which a shaken build cannot see.
    fn format_binding(
        &self,
        here: &Here<'r>,
        binding: &Binding,
        format: &FormatProperty,
        w: &mut Walk,
    ) {
        let FormatProperty { owner, property } = format;
        // The way out is written as the file's own dialect writes it.
        let written = match here.compiled().dialect {
            ljos_ir::Dialect::Ljos => {
                format!("{property}: rich ? TextFormat.Markdown : TextFormat.Plain")
            }
            ljos_ir::Dialect::Qml => {
                format!("{property}: rich ? Text.MarkdownText : Text.PlainText")
            }
        };
        let dynamic = Dynamic {
            file: here.name.clone(),
            line: binding.span.line,
            column: binding.span.column,
            kind: DynamicKind::TextFormat,
            keep: Vec::new(),
        };
        let finding = Finding {
            file: here.name.clone(),
            diagnostic: Diagnostic::warning(
                Code::DynamicReach,
                format!(
                    "this {owner}'s {property} is computed; a shaken build cannot see whether it \
                     is Markdown. Write the formats out (`{written}`) or build Markdown in \
                     (`--with markdown`)"
                ),
                binding.span,
            ),
        };
        w.formats.push((dynamic, finding));
    }

    /// A value computed for a property that holds a url.
    fn url_binding(
        &self,
        here: &Here<'r>,
        binding: &Binding,
        url: &UrlProperty,
        value: &[Parts],
        w: &mut Walk,
    ) {
        let mut keeps: Vec<String> = Vec::new();
        let mut placed: Vec<String> = Vec::new();
        let mut only_anything = true;
        for parts in value {
            let pattern = match address(parts) {
                // Of a property not known to hold a url, a string is one
                // only where it names a component file.
                Value::Written(text) if url.quiet => {
                    self.named_file(here, &text, w);
                    continue;
                }
                Value::Written(text) => {
                    // `"icons/" + "ok" + ".svg"`, whose extension no one
                    // string has.
                    for &need in picture_needs(&text) {
                        w.need(need);
                    }
                    if shows_picture(url) && is_unnamed_network_picture(&text) {
                        w.any_picture(&here.name, binding.span, DynamicKind::NetworkPicture);
                    }
                    self.url_value(here, &text, w);
                    if url.placed {
                        placed.extend(anywhere(&text).filter(|keep| keep != "*"));
                    }
                    continue;
                }
                Value::Pattern(pattern) => {
                    if is_network_address(&pattern) {
                        w.need(Need::Network);
                    }
                    // `"docs/" + page + ".md"`: Markdown by its
                    // extension, as a written one is.
                    if is_markdown_file(&pattern) {
                        w.need(Need::Markdown);
                    }
                    // DECISION: a picture's address computed with no
                    // extension written out (`source: name`) may be of
                    // any format: every picture reader is linked, and
                    // `ljos check --reaches` says where.
                    if shows_picture(url) {
                        w.pictures(&here.name, binding.span, std::slice::from_ref(parts));
                    }
                    pattern
                }
            };
            // A `qrc:` or `file:` address is from the project's root
            // wherever it is read.
            let keep = if url.placed && !is_from_root(&pattern) {
                anywhere(&pattern)
            } else {
                locate(here.dir, &pattern)
            };
            let Some(keep) = keep else {
                continue;
            };
            only_anything &= keep == "*";
            let more = if url.loader {
                component_keeps(keep, here.file.compiled.dialect)
            } else {
                vec![keep]
            };
            for keep in more {
                if !keeps.contains(&keep) {
                    keeps.push(keep);
                }
            }
        }
        placed_dynamic(here, url, binding.span, placed, w);
        if keeps.is_empty() {
            return;
        }
        w.reach.dynamic.push(Dynamic {
            file: here.name.clone(),
            line: binding.span.line,
            column: binding.span.column,
            kind: url.kind(),
            keep: keeps.clone(),
        });
        if url.quiet {
            return;
        }
        // DECISION: a picture whose address is all computed
        // (`modelData.icon`) has nothing the author could write out, so
        // it is recorded and not warned of; one of the author's own
        // `url` properties neither, as the author computes it knowingly.
        let flags = keep_flags(&keeps);
        let UrlProperty {
            owner, property, ..
        } = url;
        let message = if url.loader {
            format!(
                "this {owner}'s {property} is computed; a shaken build cannot see which files it \
                 names. Name the component (`sourceComponent: Page`) or keep the files it may load \
                 (`{flags}`)"
            )
        } else if url.native && !only_anything {
            format!(
                "this {owner}'s {property} is computed; a shaken build cannot see which files it \
                 names. Write the path out or keep the files it may load (`{flags}`); if it may \
                 be an `http:` or `https:` address, build `--with network`"
            )
        } else {
            return;
        };
        w.findings.push(Finding {
            file: here.name.clone(),
            diagnostic: Diagnostic::warning(Code::DynamicReach, message, binding.span),
        });
    }

    fn call(&self, here: &Here<'r>, binding: &Binding, call: &Call, w: &mut Walk) {
        match call {
            Call::Address {
                callee,
                receiver,
                value,
                at,
                warn,
                or_module,
            } => {
                // DECISION: `setSource` on an object of the file known to be
                // no Loader (`settings.setSource(x)` of a Settings) loads
                // nothing; on anything else (a Loader, a name the pass cannot
                // find) it may load a component, and is kept and warned of.
                if receiver
                    .as_deref()
                    .is_some_and(|receiver| self.is_not_loader(here, binding, receiver))
                {
                    return;
                }
                let mut keeps: Vec<String> = Vec::new();
                for parts in value {
                    match address(parts) {
                        Value::Written(text) => {
                            if let Some(path) =
                                locate(here.dir, &text).filter(|path| !path.is_empty())
                                && !self.file_at(&path, w)
                                && !*or_module
                            {
                                w.unresolved(here, &text);
                            }
                        }
                        Value::Pattern(pattern) => {
                            let Some(keep) = locate(here.dir, &pattern) else {
                                continue;
                            };
                            for keep in component_keeps(keep, here.file.compiled.dialect) {
                                if !keeps.contains(&keep) {
                                    keeps.push(keep);
                                }
                            }
                        }
                    }
                }
                if keeps.is_empty() {
                    return;
                }
                let span = place(here, binding, *at);
                w.reach.dynamic.push(Dynamic {
                    file: here.name.clone(),
                    line: span.line,
                    column: span.column,
                    kind: DynamicKind::Component,
                    keep: keeps.clone(),
                });
                // DECISION: `Component.load` of a computed address is
                // recorded and not warned of: Ljós's API pins it clean
                // (features/language/ljos-component-load.feature) until
                // the build steps that use reach.json say what to keep.
                if !warn {
                    return;
                }
                let flags = keep_flags(&keeps);
                w.findings.push(Finding {
                    file: here.name.clone(),
                    diagnostic: Diagnostic::warning(
                        Code::DynamicReach,
                        format!(
                            "this `{callee}` address is computed; a shaken build cannot see which \
                             file it names. Name the component (`Page.createObject(parent)`) or \
                             keep the files it may load (`{flags}`)"
                        ),
                        span,
                    ),
                });
            }
            Call::Type { module, ty, at } => {
                let mut keeps: Vec<String> = Vec::new();
                for module in module {
                    for ty in ty {
                        match (joined(module), joined(ty)) {
                            (Value::Written(module), Value::Written(name)) => {
                                match self.oracle.module_type(&module, &name) {
                                    Some(found) => {
                                        let span = place(here, binding, *at);
                                        w.made(&here.name, span, &module, &name);
                                        self.native(&module, found, w);
                                    }
                                    None => w.unresolved(here, &format!("{module}.{name}")),
                                }
                            }
                            (module, name) => {
                                let keep = format!("{}.{}", module.text(), name.text());
                                if !keeps.contains(&keep) {
                                    keeps.push(keep);
                                }
                            }
                        }
                    }
                }
                if keeps.is_empty() {
                    return;
                }
                let span = place(here, binding, *at);
                w.reach.dynamic.push(Dynamic {
                    file: here.name.clone(),
                    line: span.line,
                    column: span.column,
                    kind: DynamicKind::Type,
                    keep: keeps.clone(),
                });
                let flags = keep_flags(&keeps);
                w.findings.push(Finding {
                    file: here.name.clone(),
                    diagnostic: Diagnostic::warning(
                        Code::DynamicReach,
                        format!(
                            "this `Qt.createComponent` module or type is computed; a shaken build \
                             cannot see which type it names. Write both out or keep the types it \
                             may make (`{flags}`)"
                        ),
                        span,
                    ),
                });
            }
        }
    }
}

/// The addresses written in a value given to a url of a component's root,
/// as [`anywhere`] keeps them.
fn placed_keeps(value: &Literal, keeps: &mut Vec<String>) {
    match value {
        Literal::String(text) => keeps.extend(anywhere(text).filter(|keep| keep != "*")),
        Literal::List(items) => {
            for item in items {
                placed_keeps(item, keeps);
            }
        }
        _ => {}
    }
}

/// DECISION: a url written on a component's root is read from the file
/// that places the component, which the walk does not carry: it reaches
/// the file beside the component's own, and what it names beside any
/// other file is kept too, without a word, so no file it loads is said to
/// be unused.
fn placed_dynamic(
    here: &Here<'_>,
    url: &UrlProperty,
    span: SourceSpan,
    mut keeps: Vec<String>,
    w: &mut Walk,
) {
    keeps.dedup();
    if keeps.is_empty() {
        return;
    }
    let kind = url.kind();
    let keeps = if kind == DynamicKind::Loader {
        keeps
            .into_iter()
            .flat_map(|keep| component_keeps(keep, here.file.compiled.dialect))
            .collect()
    } else {
        keeps
    };
    w.reach.dynamic.push(Dynamic {
        file: here.name.clone(),
        line: span.line,
        column: span.column,
        kind,
        keep: keeps,
    });
}

/// What an address written in a file of any directory may name: what
/// follows its leading `./` and `../`, after anything (`*icons/a.png`).
/// None for one outside the project, or a `qrc:` one, which is from the
/// project's root wherever it is written.
fn anywhere(text: &str) -> Option<String> {
    let text = strip_query(text);
    if is_outside(text) {
        return None;
    }
    let mut tail = text;
    while let Some(rest) = tail.strip_prefix("./").or_else(|| tail.strip_prefix("../")) {
        tail = rest;
    }
    resolve("", &format!("*{}", tail.trim_start_matches('*')))
}

/// Of a `.ljos` file's text, each name it imports from a module by the
/// name the module exports it as.
fn imported_names(source: &str) -> HashMap<String, String> {
    let allocator = ljos_syntax::Allocator::default();
    let parsed = ljos_syntax::parse_as(&allocator, source, ljos_syntax::Scripts::Typed);
    let summary = ljos_front::project::summarize(&parsed.document, true);
    summary
        .module_imports
        .iter()
        .flat_map(|import| &import.names)
        .map(|name| (name.local.clone(), name.imported.clone()))
        .collect()
}

/// The file's own component (none) or the inline component a component
/// of the file is part of: a template is its outer component's.
pub(crate) fn owner(file: &CompiledFile, mut at: CompIdx) -> Option<&str> {
    // A template's outer component comes before it; the bound only stops
    // an IR that is not so from looping.
    for _ in 0..=file.components.len() {
        let component = file.components.get(at.index())?;
        match &component.kind {
            ComponentKind::File => return None,
            ComponentKind::Inline => return Some(&component.name),
            ComponentKind::Template { outer, .. } => at = *outer,
        }
    }
    None
}

pub(crate) fn component_root<'f>(
    file: &'f CompiledFile,
    inline: Option<&str>,
) -> Option<&'f ObjectDef> {
    let component = match inline {
        None => file.components.first()?,
        Some(name) => file
            .components
            .iter()
            .find(|c| matches!(c.kind, ComponentKind::Inline) && c.name == name)?,
    };
    component.objects.first()
}

/// The object a PropertyChanges sets, by the id its `target` is written
/// as: none where it is anything else (`loader.item`), or where the text
/// that would say so is gone.
fn target<'r>(here: &Here<'r>, changes: &ObjectDef) -> Option<&'r ObjectDef> {
    let file = here.compiled();
    let binding = changes
        .members
        .bindings
        .iter()
        .find(|binding| binding.name == "target")?;
    let expr = file.exprs.get(binding.expr.index())?;
    let [only] = expr.refs.as_slice() else {
        return None;
    };
    let written = here
        .file
        .source?
        .get(expr.span.start as usize..expr.span.end as usize)?
        .trim()
        .trim_end_matches(';')
        .trim();
    if written != only.name {
        return None;
    }
    match &only.resolved {
        Resolved::Id(at) | Resolved::OuterId(at) => file
            .components
            .get(at.component.index())?
            .objects
            .get(at.object.index()),
        _ => None,
    }
}

/// The object with the id `id` as the component `at` sees it, as the
/// engine finds it: its own, then a template's outer component's; none
/// where no component it sees has one.
fn by_id<'f>(file: &'f CompiledFile, mut at: CompIdx, id: &str) -> Option<&'f ObjectDef> {
    // Each component has its own ids (an inline component may reuse one of
    // the file's); a template sees its outer component's too. The bound
    // only stops an IR whose outers loop.
    for _ in 0..=file.components.len() {
        let component = file.components.get(at.index())?;
        if let Some(found) = component
            .objects
            .iter()
            .find(|object| object.id.as_deref() == Some(id))
        {
            return Some(found);
        }
        match &component.kind {
            ComponentKind::Template { outer, .. } => at = *outer,
            ComponentKind::File | ComponentKind::Inline => return None,
        }
    }
    None
}

pub(crate) fn type_name(ty: &TypeRef) -> &str {
    match ty {
        TypeRef::Native { name, .. } => name,
        TypeRef::Component {
            inline: Some(name), ..
        } => name,
        TypeRef::Component { file, inline: None } => ljos_ir::files::component_name(file),
        TypeRef::Unresolved(name) => name,
    }
}

fn script_key<'f>(file: &'f CompiledFile, path: &str) -> Option<&'f str> {
    file.scripts
        .iter()
        .find(|script| script.path == path)
        .map(|script| script.key.as_str())
}

/// The inline components of a file, and whether each is reached.
fn inline_reach(file: &ReachFile<'_>, units: &HashSet<Unit>) -> Vec<InlineReach> {
    let compiled = file.compiled;
    let names: Vec<&str> = compiled
        .components
        .iter()
        .filter(|c| matches!(c.kind, ComponentKind::Inline))
        .map(|c| c.name.as_str())
        .collect();
    if names.is_empty() {
        return Vec::new();
    }
    let exported = match (compiled.dialect, file.source) {
        (ljos_ir::Dialect::Ljos, Some(source)) => Some(exported_inline(source)),
        _ => None,
    };
    let mut out: Vec<InlineReach> = names
        .into_iter()
        .map(|name| InlineReach {
            name: name.to_owned(),
            // Every inline component of a QML file is its file's to
            // other files; a `.ljos` file's is when it says `export`.
            // DECISION: without the text, one is taken as exported.
            exported: exported
                .as_ref()
                .is_none_or(|exported| exported.get(name).copied().unwrap_or(true)),
            reached: units.contains(&(file.key.to_owned(), Some(name.to_owned()))),
        })
        .collect();
    out.sort();
    out
}

/// What a `.ljos` file imports by name from its script modules: each
/// module's key with the name it exports (`count` of
/// `import { count as n } from "./logic.lts"`). A type imported alone
/// (`import type`, `{ type Row }`) runs nothing, so it reads nothing.
fn named_imports(file: &CompiledFile, source: &str) -> Vec<(String, String)> {
    let allocator = ljos_syntax::Allocator::default();
    let parsed = ljos_syntax::parse_as(&allocator, source, ljos_syntax::Scripts::Typed);
    let mut out = Vec::new();
    for import in &parsed.document.module_imports {
        if import.type_only {
            continue;
        }
        let Some(script) = script_key(file, import.specifier) else {
            continue;
        };
        for name in import.names.iter().filter(|name| !name.type_only) {
            out.push((script.to_owned(), name.imported.name.to_string()));
        }
    }
    out
}

/// Which inline components of a `.ljos` file are written `export`.
fn exported_inline(source: &str) -> HashMap<String, bool> {
    let allocator = ljos_syntax::Allocator::default();
    let parsed = ljos_syntax::parse_as(&allocator, source, ljos_syntax::Scripts::Typed);
    let mut out = HashMap::new();
    collect_inline(&parsed.document.root, &mut out);
    out
}

fn collect_inline(object: &ljos_syntax::ast::LjosObject<'_>, out: &mut HashMap<String, bool>) {
    for member in &object.members {
        match member {
            ljos_syntax::ast::LjosMember::InlineComponent(component) => {
                out.insert(component.name.name.to_string(), component.export.is_some());
                collect_inline(&component.object, out);
            }
            ljos_syntax::ast::LjosMember::Object(object) => collect_inline(object, out),
            _ => {}
        }
    }
}

/// Where in the file the argument `at` bytes into a binding's text is.
fn place(here: &Here<'_>, binding: &Binding, at: u32) -> SourceSpan {
    let start = binding.span.start + at;
    match here.file.source {
        Some(source) => {
            let (line, column) = ljos_syntax::position(source, start);
            SourceSpan {
                start,
                end: start,
                line: line as u32,
                column: column as u32,
            }
        }
        None => binding.span,
    }
}

fn keep_flags(keeps: &[String]) -> String {
    keeps
        .iter()
        .map(|keep| format!("--keep \"{keep}\""))
        .collect::<Vec<_>>()
        .join(" ")
}

/// `Text.MarkdownText`, Ljós's `TextFormat.Markdown`.
fn is_markdown(value: &ljos_ir::EnumRef) -> bool {
    value.key == "MarkdownText" || (value.key == "Markdown" && type_name(&value.ty) == "TextFormat")
}

/// Whether `name`, of an object the pass cannot find (`loader.item`), may
/// say how its text is read.
// DECISION: with no type to ask, the runtime's format properties are
// known by their names: `textFormat`, and Ljós's `format`.
fn may_be_format(name: &str) -> bool {
    name == "textFormat" || name == "format"
}

/// A document named by a url that the runtime reads as Markdown.
fn is_markdown_file(path: &str) -> bool {
    let path = path.split(['?', '#']).next().unwrap_or(path);
    let lower = path.to_ascii_lowercase();
    lower.ends_with(".md") || lower.ends_with(".markdown")
}

/// An address on the network: what only the network client fetches.
fn is_network_address(text: &str) -> bool {
    let text = text.trim_start();
    ["http:", "https:"].iter().any(|scheme| {
        text.get(..scheme.len())
            .is_some_and(|head| head.eq_ignore_ascii_case(scheme))
    })
}

/// Whether text the pass cannot parse may send a request: it names what
/// sends one, or an address on the network. DECISION: it says so of more
/// than it should (`prefetch`, an address in a comment) rather than less.
fn mentions_network(text: &str) -> bool {
    let lower = text.to_ascii_lowercase();
    NETWORK_GLOBALS.iter().any(|name| text.contains(name))
        || lower.contains("http:")
        || lower.contains("https:")
}

/// Whether text the pass cannot parse may order text by the locale's
/// alphabet. DECISION: a word is enough, as for the network.
fn mentions_collation(text: &str) -> bool {
    COLLATING.iter().any(|name| text.contains(name))
}

/// Whether text the pass cannot parse may translate a text: it names a
/// function that does, or tags a template as a message.
fn mentions_translation(text: &str) -> bool {
    TRANSLATING.iter().any(|name| text.contains(name))
        || TRANSLATING_RUNTIME.iter().any(|name| text.contains(name))
        || MESSAGE_MACROS
            .iter()
            .any(|name| text.contains(&format!("{name}`")))
}

/// Whether text the pass cannot parse may make a character from its
/// number.
fn mentions_glyph(text: &str) -> bool {
    GLYPH_CALLS.iter().any(|name| text.contains(name))
}

/// What an object (or a PropertyChanges, of its target) writes of a
/// `font`, in the group at `path`.
struct FontWrites<'o> {
    /// It writes any member, or a `font: { … }` object.
    any: bool,
    /// `font: theme.font`: the whole font computed, where it is written.
    whole: Option<SourceSpan>,
    members: Vec<(styles::Member, FontWrite<'o>)>,
}

#[derive(Clone, Copy)]
enum FontWrite<'o> {
    Literal(&'o Literal, SourceSpan),
    /// A binding's program, by its index.
    Bound(usize, SourceSpan),
}

impl FontWrite<'_> {
    fn span(self) -> SourceSpan {
        match self {
            Self::Literal(_, span) | Self::Bound(_, span) => span,
        }
    }
}

impl<'o> FontWrites<'o> {
    fn of(object: &'o ObjectDef, path: &[&str]) -> Self {
        let mut writes = Self {
            any: false,
            whole: None,
            members: Vec::new(),
        };
        // `font: …` is written on the object itself, or in the group the
        // path ends in for a PropertyChanges (`label.font: …`).
        let (owner, last) = path.split_at(path.len() - 1);
        let holders = std::iter::once(&object.members)
            .filter(|_| owner.is_empty())
            .chain(
                object
                    .grouped
                    .iter()
                    .filter(|group| group.path == owner)
                    .map(|group| &group.members),
            );
        for members in holders {
            if let Some(binding) = members.bindings.iter().find(|b| b.name == last[0]) {
                writes.whole = Some(binding.name_span);
            }
            for assignment in &members.assignments {
                // `font: { size: 15 }`: an object literal, each of its
                // values a member's.
                if assignment.name == last[0]
                    && let Literal::Object(entries) = &assignment.value
                {
                    writes.any = true;
                    for (name, value) in entries {
                        if let Some(member) = styles::Member::of(name) {
                            writes
                                .members
                                .push((member, FontWrite::Literal(value, assignment.span)));
                        }
                    }
                }
            }
        }
        for group in object.grouped.iter().filter(|group| group.path == path) {
            writes.any = true;
            for assignment in &group.members.assignments {
                if let Some(member) = styles::Member::of(&assignment.name) {
                    writes.members.push((
                        member,
                        FontWrite::Literal(&assignment.value, assignment.span),
                    ));
                }
            }
            for binding in &group.members.bindings {
                if let Some(member) = styles::Member::of(&binding.name) {
                    writes.members.push((
                        member,
                        FontWrite::Bound(binding.expr.index(), binding.name_span),
                    ));
                }
            }
        }
        writes
    }
}

/// What `writes` say of a font over `written`, where each value is written
/// out; a member computed is the default's. What is odd in it, and what is
/// computed, is told where the font is the object's own.
fn known_font(
    here: &Here<'_>,
    writes: &FontWrites<'_>,
    mut written: styles::Written,
) -> styles::Written {
    for (member, _) in &writes.members {
        written.clear(*member);
    }
    let odd = &mut Vec::new();
    for &(member, write) in &writes.members {
        let values = match write {
            FontWrite::Literal(value, _) => styles::literal(value),
            FontWrite::Bound(expr, _) => bound_values(here, expr),
        };
        if let Some(values) = values {
            written.add(member, &values, odd);
        }
    }
    written
}

/// The values the binding whose program is `expr` may have, where each is
/// written out.
fn bound_values(here: &Here<'_>, expr: usize) -> Option<Vec<styles::Value>> {
    let span = here.compiled().exprs.get(expr)?.span;
    let text = here
        .file
        .source?
        .get(span.start as usize..span.end as usize)?;
    styles::binding(text)
}

/// Tells the author of each size written at `span` that does not draw at
/// what is written: it is known when it is written, so it is no
/// [`DynamicKind::TextStyle`].
fn odd_sizes(here: &Here<'_>, odd: Vec<styles::OddSize>, span: SourceSpan, w: &mut Walk) {
    for odd in odd {
        w.findings.push(Finding {
            file: here.name.clone(),
            diagnostic: Diagnostic::warning(Code::FontSize, odd.message(), span),
        });
    }
}

/// A font member computed while the program runs: recorded, and told of
/// by the baker only (see [`DynamicKind::TextStyle`]).
fn text_style_computed(here: &Here<'_>, span: SourceSpan, w: &mut Walk) {
    w.reach.dynamic.push(Dynamic {
        file: here.name.clone(),
        line: span.line,
        column: span.column,
        kind: DynamicKind::TextStyle,
        keep: Vec::new(),
    });
}

/// A character made from its number in `file`, at `span` (line 0 where
/// the place is not known), with what to tell the author of it.
fn glyph(file: String, span: SourceSpan) -> (Dynamic, Finding) {
    let dynamic = Dynamic {
        file: file.clone(),
        line: span.line,
        column: span.column,
        kind: DynamicKind::Glyph,
        keep: Vec::new(),
    };
    let finding = Finding {
        file,
        diagnostic: Diagnostic::warning(
            Code::DynamicReach,
            "this character is made from its number while the program runs; a build that \
             subsets a font (`--subset-font`) cannot see which glyph it draws, so it keeps the \
             font whole. Write the character out (`\"\\u{e88a}\"`)",
            span,
        ),
    };
    (dynamic, finding)
}

/// The extension of a file a string names, in lower case: `ttf` of
/// `fonts/Icons.TTF?v=2`.
fn extension_of(text: &str) -> Option<String> {
    let path = text.split(['?', '#']).next().unwrap_or(text);
    let name = path.rsplit(['/', '\\']).next().unwrap_or(path);
    let (stem, extension) = name.rsplit_once('.')?;
    if stem.is_empty() || extension.is_empty() {
        return None;
    }
    Some(extension.to_ascii_lowercase())
}

/// Whether a string names a font file the runtime loads (`FONT_FILES`).
pub fn is_font_file(text: &str) -> bool {
    extension_of(text).is_some_and(|extension| FONT_FILES.contains(&extension.as_str()))
}

/// Whether a string names a font packed as WOFF or WOFF2, which only the
/// `woff` feature reads.
pub fn is_woff_file(text: &str) -> bool {
    extension_of(text).is_some_and(|extension| extension == "woff" || extension == "woff2")
}

/// The picture readers a string needs: the one of the format its
/// extension names (`img/Logo.SVG?v=2`), or of a `data:` address's media
/// type (`data:image/jpeg;base64,…`). PNG needs none, being always read.
/// A `data:` address whose type says nothing of its picture's format
/// (none, `application/octet-stream`, an image type the runtime does not
/// name) may hold any, which its bytes tell: every reader.
pub fn picture_needs(text: &str) -> &'static [Need] {
    if let Some(media) = data_media_type(text) {
        return match media.as_str() {
            "image/svg+xml" => &[Need::Svg],
            "image/jpeg" | "image/jpg" | "image/pjpeg" => &[Need::Jpeg],
            "image/gif" => &[Need::Gif],
            "image/tiff" => &[Need::Tiff],
            "image/webp" => &[Need::Webp],
            "image/png" | "image/apng" => &[],
            "" | "application/octet-stream" => &Need::PICTURES,
            image if image.starts_with("image/") => &Need::PICTURES,
            _ => &[],
        };
    }
    extension_of(text).map_or(&[], |extension| picture_extension_needs(&extension))
}

/// The runtime's types whose url properties hold no picture: a font, a
/// sound, a video, a model, a document, a page, a folder, a shader.
const NOT_PICTURES: &[&str] = &[
    "AmbientSound",
    "Audio",
    "CustomMaterial",
    "FileDialog",
    "FolderDialog",
    "FolderListModel",
    "FontLoader",
    "JsonListModel",
    "LottieAnimation",
    "MediaPlayer",
    "MediaRecorder",
    "Model",
    "PdfDocument",
    "RuntimeLoader",
    "Settings",
    "Shader",
    "ShaderEffect",
    "SoundEffect",
    "SpatialSound",
    "Video",
    "WebEngineView",
    "WebView",
    "WorkerScript",
    "XmlListModel",
];

/// The runtime's url properties that hold no picture, whatever has them.
const NOT_PICTURE_PROPERTIES: &[&str] = &[
    "baseUrl",
    "currentFile",
    "currentFolder",
    "folder",
    "fragmentShader",
    "location",
    "outputLocation",
    "rootFolder",
    "selectedFile",
    "textDocument.source",
    "url",
    "vertexShader",
];

/// Whether `name` of the group `path` is a control's `icon.name`: the
/// name of an icon the system's theme draws, which on a Linux desktop is
/// often an SVG file (`ljos_controls`' freedesktop themes read PNG and
/// SVG). By its name: an `icon` group of the author's own is taken alike.
fn names_icon(path: Option<&[String]>, name: &str) -> bool {
    name == "name" && path.is_some_and(|path| matches!(path, [group] if group == "icon"))
}

/// Whether a computed value of the url property may be a picture the
/// runtime decodes: one of the runtime's (`Image.source`, `icon.source`,
/// a 3D `Texture.source`), of no type known to hold something else. An
/// author's own url property is not: where it is shown, as a picture's
/// `source`, it is one of these.
fn shows_picture(url: &UrlProperty) -> bool {
    url.native
        && !url.loader
        && !url.quiet
        && !NOT_PICTURES.contains(&url.owner.as_str())
        && !NOT_PICTURE_PROPERTIES.contains(&url.property.as_str())
}

/// The picture readers an address a value may have needs: those of the
/// format it writes out, none for PNG; None where its format is computed
/// (`name`, `"icons/" + name`), which may be any.
fn picture_value_needs(parts: &Parts) -> Option<&'static [Need]> {
    match address(parts) {
        Value::Written(text) if is_unnamed_network_picture(&text) => None,
        Value::Written(text) => Some(picture_needs(&text)),
        Value::Pattern(pattern) => {
            // `"data:image/svg+xml;base64," + encoded`.
            if data_media_type(&pattern).is_some() {
                return Some(picture_needs(&pattern));
            }
            // `"https://example.org/" + name + ".php?id=7"`: told by its
            // bytes, as a written one is.
            if is_unnamed_network_picture(&pattern) {
                return None;
            }
            let extension = extension_of(&pattern)?;
            (!extension.contains('*')).then(|| picture_extension_needs(&extension))
        }
    }
}

/// Whether a picture's address is on the network and names no format by
/// its extension (`https://example.org/photo?id=7`, `…/photo.php`): what
/// it sends is told by its bytes when it comes, which no build sees, so it
/// may be of any format. A PNG's address needs no reader.
fn is_unnamed_network_picture(text: &str) -> bool {
    is_network_address(text)
        && picture_needs(text).is_empty()
        && !matches!(extension_of(text).as_deref(), Some("png" | "apng"))
}

/// The picture reader a file of this extension (lower case) needs.
pub fn picture_extension_needs(extension: &str) -> &'static [Need] {
    match extension {
        "svg" | "svgz" => &[Need::Svg],
        "jpg" | "jpeg" => &[Need::Jpeg],
        "gif" => &[Need::Gif],
        "tif" | "tiff" => &[Need::Tiff],
        "webp" => &[Need::Webp],
        _ => &[],
    }
}

/// How many of a file's first bytes [`picture_bytes_needs`] reads.
pub const PICTURE_HEAD: usize = 4096;

/// The picture reader a file's bytes need, by the format they start
/// with, as the runtime tells a picture's format: by its bytes, whatever
/// its name says. SVG is told as the runtime tells it, by an `<svg` root
/// after the prolog, comments and DOCTYPE in the first
/// [`PICTURE_HEAD`] bytes, or by being compressed (`.svgz`).
pub fn picture_bytes_needs(bytes: &[u8]) -> &'static [Need] {
    if bytes.starts_with(&[0xff, 0xd8, 0xff]) {
        return &[Need::Jpeg];
    }
    if bytes.starts_with(b"GIF8") {
        return &[Need::Gif];
    }
    if bytes.starts_with(b"II*\0") || bytes.starts_with(b"MM\0*") {
        return &[Need::Tiff];
    }
    if bytes.len() >= 12 && bytes.starts_with(b"RIFF") && &bytes[8..12] == b"WEBP" {
        return &[Need::Webp];
    }
    if bytes.starts_with(&[0x1f, 0x8b]) || has_svg_root(bytes) {
        return &[Need::Svg];
    }
    &[]
}

/// Whether text starts with an `<svg` root element, after what may come
/// before it: the runtime's own test, which ljos_quick keeps beside its
/// SVG reader; the two read the same files alike.
fn has_svg_root(bytes: &[u8]) -> bool {
    let text = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes);
    let head = String::from_utf8_lossy(&text[..text.len().min(PICTURE_HEAD)]);
    let mut rest = head.trim_start();
    loop {
        if rest.starts_with("<svg") {
            return true;
        }
        let skipped = if let Some(r) = rest.strip_prefix("<?") {
            r.split_once("?>").map(|(_, r)| r)
        } else if let Some(r) = rest.strip_prefix("<!--") {
            r.split_once("-->").map(|(_, r)| r)
        } else if let Some(r) = rest.strip_prefix("<!") {
            // A DOCTYPE may hold an internal subset in brackets.
            match (r.find('['), r.find('>')) {
                (Some(open), Some(close)) if open < close => r.split_once("]>").map(|(_, r)| r),
                _ => r.split_once('>').map(|(_, r)| r),
            }
        } else {
            return false;
        };
        match skipped {
            Some(r) => rest = r.trim_start(),
            None => return false,
        }
    }
}

/// The media type of a `data:` address, in lower case and without its
/// parameters: `image/svg+xml` of `data:image/svg+xml;base64,…`, empty
/// of `data:,…`. None of text that is no such address (`data: loading`).
fn data_media_type(text: &str) -> Option<String> {
    let scheme = text.get(..5)?;
    if !scheme.eq_ignore_ascii_case("data:") {
        return None;
    }
    let (head, _) = text[5..].split_once(',')?;
    let media = head.split(';').next().unwrap_or_default().trim();
    let token = |part: &str| {
        !part.is_empty()
            && part
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || "!#$&-^_.+".contains(c))
    };
    match media.split_once('/') {
        _ if media.is_empty() => Some(String::new()),
        Some((kind, sub)) if token(kind) && token(sub) => Some(media.to_ascii_lowercase()),
        _ => None,
    }
}

/// Where `needle`, written in lower case ASCII, first appears in `hay`
/// in any case. It searches the text itself rather than a lowered copy,
/// because every reached string goes through here; the match starts on
/// an ASCII byte, so the offset is a character boundary of `hay`.
fn find_ascii_case_insensitive(hay: &str, needle: &str) -> Option<usize> {
    hay.as_bytes()
        .windows(needle.len())
        .position(|w| w.eq_ignore_ascii_case(needle.as_bytes()))
}

/// The addresses of the pictures a rich text shows: each `<img>`'s `src`
/// (`<img src="icons/ok.svg">`) and each of Markdown's images
/// (`![ok](icons/ok.svg "title")`).
fn embedded_pictures(text: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut from = 0;
    while let Some(at) = find_ascii_case_insensitive(&text[from..], "<img") {
        let start = from + at + 4;
        let end = text[start..]
            .find('>')
            .map_or(text.len(), |end| start + end);
        let mut rest = start;
        while let Some(found) = find_ascii_case_insensitive(&text[rest..end], "src") {
            let mut at = rest + found + 3;
            rest = at;
            let tail = &text[at..end];
            let trimmed = tail.trim_start();
            let Some(after) = trimmed.strip_prefix('=') else {
                continue;
            };
            at = end - after.trim_start().len();
            let value = &text[at..end];
            let address = match value.chars().next() {
                Some(quote @ ('"' | '\'')) => value[1..].split(quote).next().unwrap_or_default(),
                // `<img src=ok.svg/>`: the tag's own slash ends it.
                _ => value
                    .split(char::is_whitespace)
                    .next()
                    .unwrap_or_default()
                    .trim_end_matches('/'),
            };
            out.push(address);
            break;
        }
        from = end.min(text.len());
        if from >= text.len() {
            break;
        }
    }
    let mut from = 0;
    while let Some(at) = text[from..].find("![") {
        let start = from + at + 2;
        from = start;
        let Some(close) = text[start..].find("](") else {
            break;
        };
        let open = start + close + 2;
        let address = text[open..]
            .split(|c: char| c == ')' || c.is_whitespace())
            .next()
            .unwrap_or_default();
        let address = address
            .strip_prefix('<')
            .and_then(|a| a.strip_suffix('>'))
            .unwrap_or(address);
        out.push(address);
    }
    out
}

/// Whether a string may set text in the fixed-pitch face: it names the
/// generic family (`monospace`, a style sheet's `ui-monospace`), or it is
/// rich text with a tag that is set in it (`<code>`, `<pre>`, `<tt>`).
/// DECISION: it says so of more than it should (`"monospaced"`, a `<pre`
/// in words) rather than less: a face too many costs size, one too few
/// sets code in a proportional face.
fn names_fixed_pitch(text: &str) -> bool {
    if find_ascii_case_insensitive(text, "monospace").is_some() {
        return true;
    }
    text.match_indices('<').any(|(at, _)| {
        let after = &text.as_bytes()[at + 1..];
        FIXED_PITCH_TAGS.iter().any(|tag| {
            after.len() > tag.len()
                && after[..tag.len()].eq_ignore_ascii_case(tag.as_bytes())
                && matches!(after[tag.len()], b'>' | b'/' | b' ' | b'\t' | b'\n' | b'\r')
        })
    })
}

/// What the pass reads of a script module's text.
struct ScriptRead {
    /// It sends a request or names an address on the network.
    network: bool,
    /// Every string written in it, which may name a file.
    strings: Vec<String>,
    /// Every text written in it: its strings and the text between a
    /// template's holes, whose characters a subset font keeps.
    texts: Vec<String>,
    /// It orders text by the locale's alphabet (`localeCompare`).
    collates: bool,
    /// It translates a text, which the compiler records nowhere for a
    /// script.
    translates: bool,
    /// It makes a character from its number.
    glyphs: bool,
    /// It reads a member by a name it works out.
    by_key: bool,
    /// The addresses its canvas `loadImage` calls may ask for.
    pictures: Vec<Parts>,
    /// The types it names through the modules it imports, as (module,
    /// type); a module it may take any type of as (module, none).
    types: BTreeSet<(String, Option<String>)>,
    /// The types it makes by their module and name, both written out.
    made: Vec<Made>,
}

/// A type a script makes with `Qt.createComponent(module, type)`.
#[derive(Debug, PartialEq, Eq)]
struct Made {
    module: String,
    name: String,
    /// Which line of the script does, as [`GpuPlace::line`].
    line: u32,
}

/// The types only a GPU draws that `text`, which the pass cannot parse,
/// may make, going by the strings in it (`quotes`).
///
/// DECISION: the call and the two names anywhere in it are enough: a
/// program refused for a word too many has a flag to build it, and one
/// built for a call too few draws nothing where the type is.
fn made_from_quotes(text: &str, quotes: &[String]) -> Vec<Made> {
    if !text.contains(COMPONENT_MAKER) {
        return Vec::new();
    }
    let quoted = |name: &str| quotes.iter().any(|quote| quote == name);
    GPU_TYPES
        .iter()
        .filter(|(module, name)| quoted(module) && quoted(name))
        .map(|&(module, name)| Made {
            module: module.to_owned(),
            name: name.to_owned(),
            line: 0,
        })
        .collect()
}

/// Reads a script module's text as an expression, which is what the
/// compiler makes of it; one that does not parse is taken from its words
/// and its quotes.
fn read_script(source: &str) -> ScriptRead {
    let modules = module_names(source);
    // It is JavaScript by now, where `a < b > (c)` reads both.
    match scan_as(SourceType::script(), source, &modules) {
        Some(scanned) => ScriptRead {
            types: scanned
                .reads
                .into_iter()
                .map(|(alias, ty)| (modules[alias.as_str()].to_owned(), ty))
                .collect(),
            network: scanned.network,
            strings: scanned.strings,
            texts: scanned.texts,
            collates: scanned.collates,
            translates: scanned.translates,
            glyphs: !scanned.glyphs.is_empty(),
            by_key: scanned.by_key,
            pictures: scanned
                .pictures
                .into_iter()
                .flat_map(|(value, _)| value)
                .collect(),
            made: scanned
                .calls
                .iter()
                .flat_map(|call| made_by(call, source))
                .collect(),
        },
        None => {
            let strings = quoted(source);
            ScriptRead {
                made: made_from_quotes(source, &strings),
                // DECISION: one the pass cannot read may take any type of
                // what it imports, as a binding it cannot read does.
                types: modules
                    .into_values()
                    .map(|module| (module.to_owned(), None))
                    .collect(),
                network: mentions_network(source),
                texts: strings.clone(),
                strings,
                collates: mentions_collation(source),
                translates: mentions_translation(source),
                glyphs: mentions_glyph(source),
                by_key: true,
                // DECISION: a word is enough, as for the network.
                pictures: if source.contains(PICTURE_LOADER) {
                    vec![vec![None]]
                } else {
                    Vec::new()
                },
            }
        }
    }
}

/// The types `call` of the script `source` makes by a module and a name
/// written out. The compiler makes a script's text without moving a line
/// of it, so the lines are the file's.
fn made_by(call: &Call, source: &str) -> Vec<Made> {
    let Call::Type { module, ty, at } = call else {
        return Vec::new();
    };
    let before = &source.as_bytes()[..source.len().min(*at as usize)];
    let line = 1 + before.iter().filter(|&&b| b == b'\n').count() as u32;
    let mut out = Vec::new();
    for module in module {
        for ty in ty {
            if let (Value::Written(module), Value::Written(name)) = (joined(module), joined(ty)) {
                out.push(Made { module, name, line });
            }
        }
    }
    out
}

/// Whether a colour written as `text` lets through what is behind it.
fn is_see_through(text: &str) -> bool {
    ljos_ir::color::parse(text).is_some_and(|[.., alpha]| alpha < u16::MAX)
}

/// The strings quoted in `text` (`'a'`, `"b"`, `` `c` ``), for text the
/// pass cannot parse (a `.pragma library` script, a module). Comments
/// are skipped, so an apostrophe in one (`// don't`) does not swallow
/// the strings after it, and a `'` or `"` string ends with its line, as
/// JavaScript's do. A template's holes are taken as text: what is read
/// of it only keeps files, so a string too many keeps too much rather
/// than too little.
fn quoted(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '/' if chars.peek() == Some(&'/') => {
                for next in chars.by_ref() {
                    if next == '\n' {
                        break;
                    }
                }
                continue;
            }
            '/' if chars.peek() == Some(&'*') => {
                chars.next();
                let mut last = ' ';
                for next in chars.by_ref() {
                    if last == '*' && next == '/' {
                        break;
                    }
                    last = next;
                }
                continue;
            }
            '\'' | '"' | '`' => {}
            _ => continue,
        }
        let mut string = String::new();
        let mut closed = false;
        while let Some(next) = chars.next() {
            match next {
                '\\' => unescape(&mut chars, &mut string),
                next if next == c => {
                    closed = true;
                    break;
                }
                '\n' if c != '`' => break,
                next => string.push(next),
            }
        }
        if closed {
            out.push(string);
        }
    }
    out
}

/// A quoted string's characters from just after one of its `\`s.
type Escaped<'t> = std::iter::Peekable<std::str::Chars<'t>>;

/// One escape of a quoted string, after its `\`, as JavaScript reads it:
/// `\n`, `\x41`, `\u0041`, `\u{1F600}`, a pair of `\u` halves, and a
/// line end that goes on with the next line. The characters are what a
/// subset font keeps, so `"\u{e88a}"` has to be the glyph's. An escape it
/// cannot read is the character after the `\`, as JavaScript's own are.
fn unescape(chars: &mut Escaped<'_>, out: &mut String) {
    let Some(c) = chars.next() else {
        return;
    };
    match c {
        'n' => out.push('\n'),
        't' => out.push('\t'),
        'r' => out.push('\r'),
        'b' => out.push('\u{8}'),
        'f' => out.push('\u{c}'),
        'v' => out.push('\u{b}'),
        '0' if !chars.peek().is_some_and(char::is_ascii_digit) => out.push('\0'),
        '\r' => {
            if chars.peek() == Some(&'\n') {
                chars.next();
            }
        }
        '\n' | '\u{2028}' | '\u{2029}' => {}
        'x' => match hex(chars, 2) {
            Some(code) => out.extend(char::from_u32(code)),
            None => out.push('x'),
        },
        'u' => {
            let Some(code) = braced(chars).or_else(|| hex(chars, 4)) else {
                out.push('u');
                return;
            };
            // A high half and a low one after it are one character; a
            // half alone is none.
            if (0xD800..0xDC00).contains(&code) {
                let mut ahead = chars.clone();
                if ahead.next() == Some('\\')
                    && ahead.next() == Some('u')
                    && let Some(low) = hex(&mut ahead, 4)
                    && (0xDC00..0xE000).contains(&low)
                {
                    *chars = ahead;
                    out.extend(char::from_u32(
                        0x10000 + ((code - 0xD800) << 10) + (low - 0xDC00),
                    ));
                    return;
                }
            }
            out.extend(char::from_u32(code));
        }
        c => out.push(c),
    }
}

/// `count` hex digits at the front, as a number, taken only when all of
/// them are there.
fn hex(chars: &mut Escaped<'_>, count: usize) -> Option<u32> {
    let mut ahead = chars.clone();
    let mut code = 0u32;
    for _ in 0..count {
        code = code * 16 + ahead.next()?.to_digit(16)?;
    }
    *chars = ahead;
    Some(code)
}

/// `{1F600}`: a code point in braces, taken only when it is one.
fn braced(chars: &mut Escaped<'_>) -> Option<u32> {
    let mut ahead = chars.clone();
    if ahead.next()? != '{' {
        return None;
    }
    let mut code = 0u32;
    let mut digits = 0;
    loop {
        let c = ahead.next()?;
        if c == '}' {
            break;
        }
        code = code.checked_mul(16)?.checked_add(c.to_digit(16)?)?;
        digits += 1;
    }
    if digits == 0 || code > 0x10_FFFF {
        return None;
    }
    *chars = ahead;
    Some(code)
}

/// The longest string read as a file's name: longer ones are text.
const LONGEST_NAME: usize = 512;

/// What a string written in a file or script names as a file the
/// program may load: `icons/sun.png`, `../img/a.png` as `img/a.png`, a
/// `qrc:/` address as it is. None for a string that names no such file:
/// words, a component file (the walk follows those), an address on the
/// network or of another scheme. DECISION: a string names a file when
/// its name has an extension (`sun.png`) or it has a directory
/// (`icons/sun`, a picture named without its suffix). What is read of it
/// only keeps files, so a word that looks like a file's name keeps too
/// much rather than too little.
pub fn file_named(text: &str) -> Option<String> {
    let text = text.split(['?', '#']).next().unwrap_or_default();
    if text.is_empty()
        || text.len() > LONGEST_NAME
        || text.chars().any(char::is_whitespace)
        || ljos_ir::files::is_component_file(text)
    {
        return None;
    }
    let (scheme, path) = if let Some(rest) = text.strip_prefix("qrc:") {
        ("qrc:/", rest.trim_start_matches('/'))
    } else if let Some(rest) = text.strip_prefix(":/") {
        ("qrc:/", rest.trim_start_matches('/'))
    } else if is_outside(text) {
        return None;
    } else {
        // Read from a directory the pass does not know: what it climbs
        // out of is not known either.
        let mut rest = text;
        while let Some(inner) = rest.strip_prefix("./").or_else(|| rest.strip_prefix("../")) {
            rest = inner;
        }
        ("", rest)
    };
    let path = resolve("", path)?;
    let file = path.rsplit('/').next().unwrap_or_default();
    let (stem, extension) = match file.rsplit_once('.') {
        Some((stem, extension)) => (stem, Some(extension)),
        None => (file, None),
    };
    if stem.is_empty() || text.ends_with('/') {
        return None;
    }
    let has_extension = extension.is_some_and(|x| {
        (1..=10).contains(&x.len())
            && x.chars().all(|c| c.is_ascii_alphanumeric())
            && x.chars().any(|c| c.is_ascii_alphabetic())
    });
    (has_extension || path.contains('/') || !scheme.is_empty()).then(|| format!("{scheme}{path}"))
}

/// A `qrc:` address, or Qt's `:/` for one: a file the program keeps
/// inside itself.
fn is_resource_address(text: &str) -> bool {
    text.starts_with("qrc:") || text.starts_with(":/")
}

/// Whether a text format written out may be Markdown, or none where some
/// of it is computed: `Text.MarkdownText`, `3`, a choice between written
/// ones. DECISION: a name of a type's (`Text.PlainText`) is a format
/// written out; a property or a call is computed.
fn written_format(expression: &Expression<'_>) -> Option<bool> {
    match expression {
        Expression::NumericLiteral(number) => Some(number.value == MARKDOWN_TEXT),
        Expression::StaticMemberExpression(member) => {
            let named = match &member.object {
                Expression::Identifier(object) => is_type_name(object.name.as_str()),
                // `Text.TextFormat.MarkdownText`: a key with its enum.
                Expression::StaticMemberExpression(inner) => {
                    matches!(
                        &inner.object,
                        Expression::Identifier(object) if is_type_name(object.name.as_str())
                    )
                }
                _ => false,
            };
            if !named {
                return None;
            }
            // Only the format keys are known: `Settings.format` is a
            // property read, and `Settings.Md` may be a program's own enum
            // with Markdown's value. Either is computed.
            match member.property.name.as_str() {
                "MarkdownText" | "Markdown" => Some(true),
                "PlainText" | "StyledText" | "AutoText" | "RichText" | "Plain" | "Styled"
                | "Auto" | "Rich" => Some(false),
                _ => None,
            }
        }
        Expression::ConditionalExpression(conditional) => markdown_either(
            written_format(&conditional.consequent),
            written_format(&conditional.alternate),
        ),
        Expression::LogicalExpression(logical)
            if matches!(
                logical.operator,
                LogicalOperator::Or | LogicalOperator::Coalesce
            ) =>
        {
            markdown_either(
                written_format(&logical.left),
                written_format(&logical.right),
            )
        }
        Expression::ParenthesizedExpression(inner) => written_format(&inner.expression),
        Expression::TSAsExpression(inner) => written_format(&inner.expression),
        Expression::TSSatisfiesExpression(inner) => written_format(&inner.expression),
        Expression::TSNonNullExpression(inner) => written_format(&inner.expression),
        Expression::CallExpression(call) => arms(call)?
            .into_iter()
            .map(written_format)
            .reduce(markdown_either)?,
        _ => None,
    }
}

/// Of two formats one may be: Markdown where either may be, whatever the
/// other; plain only where both are written out as plain.
fn markdown_either(a: Option<bool>, b: Option<bool>) -> Option<bool> {
    match (a, b) {
        (Some(true), _) | (_, Some(true)) => Some(true),
        (Some(false), Some(false)) => Some(false),
        _ => None,
    }
}

/// A type is named with a capital; an id or a property is not.
fn is_type_name(name: &str) -> bool {
    name.starts_with(|c: char| c.is_ascii_uppercase())
}

/// A path the project does not hold: one with a scheme (`qrc:`, `http:`,
/// `image:`) or from the root of the machine.
fn is_outside(path: &str) -> bool {
    path.starts_with('/') || path.starts_with('\\') || path.contains(':')
}

/// `path`, written in a file of the directory `dir`, from the project's
/// root; none when it leaves the project. A `..` that steps back over a
/// computed part (`*`) may land wherever that part reaches, which may be
/// directories deep: what is left is what follows, after anything.
///
/// DECISION: a computed part may itself hold `/` and `..`
/// (`"pages/" + name + ".qml"` with `name` `../Help` loads `Help.qml`),
/// so nothing written before it is sure to be in the path: a pattern
/// keeps what follows its last computed part, after anything
/// (`pages/*.qml` is `*.qml`). A keep that is too wide ships a file
/// more; one too narrow loses a page.
fn resolve(dir: &str, path: &str) -> Option<String> {
    let mut parts: Vec<&str> = dir.split('/').filter(|part| !part.is_empty()).collect();
    let mut loose = false;
    for segment in path.split('/') {
        match segment {
            "" | "." => {}
            ".." => match parts.pop() {
                Some(part) if part.contains('*') => {
                    loose = true;
                    parts.clear();
                }
                Some(_) => {}
                None if loose => {}
                None => return None,
            },
            segment => parts.push(segment),
        }
    }
    let path = parts.join("/");
    if let Some(at) = path.rfind('*') {
        return Some(format!("*{}", path[at + 1..].trim_start_matches('/')));
    }
    Some(if loose { format!("*{path}") } else { path })
}

/// Where the address `text`, written in a file of the directory `dir`,
/// is in the project, as the engine reads it: without its query or
/// fragment, a `file:` or `qrc:` address from the project's root
/// (`ljos_engine`'s `plain_key`, which keys the project's own files as
/// `file:///{key}.qml`), and a pattern that starts computed from
/// anywhere, as what is computed may hold directories and `..`. None for
/// an address outside the project.
fn locate(dir: &str, text: &str) -> Option<String> {
    let text = strip_query(text);
    // `plain_key`'s order: `file:///` before `file://`, so the third slash
    // is not left on the key.
    if let Some(rest) = text
        .strip_prefix("file:///")
        .or_else(|| text.strip_prefix("file://"))
    {
        // `file:///C:/x` is a path of the machine, never a key the
        // engine holds.
        return if is_outside(rest) {
            None
        } else {
            resolve("", rest)
        };
    }
    if let Some(rest) = text.strip_prefix("qrc:") {
        return resolve("", rest);
    }
    if is_outside(text) {
        return None;
    }
    if text.starts_with('*') {
        return resolve("", text);
    }
    resolve(dir, text)
}

/// Whether an address is read from the project's root wherever it is
/// written, as [`locate`] reads it.
fn is_from_root(text: &str) -> bool {
    text.starts_with("qrc:") || text.starts_with("file:")
}

/// An address without its query or fragment, which name no file.
fn strip_query(url: &str) -> &str {
    url.find(['?', '#']).map_or(url, |at| &url[..at])
}

/// What to keep for a component address that is a pattern: one that is
/// all computed may name a file of either API, as the engine finds a
/// component by its key (`Page.qml` loads `Page.ljos`); the file's own
/// comes first.
fn component_keeps(keep: String, dialect: ljos_ir::Dialect) -> Vec<String> {
    if keep != "*" {
        return vec![keep];
    }
    let other = match dialect {
        ljos_ir::Dialect::Qml => ljos_ir::Dialect::Ljos,
        ljos_ir::Dialect::Ljos => ljos_ir::Dialect::Qml,
    };
    vec![
        format!("*.{}", dialect.extension()),
        format!("*.{}", other.extension()),
    ]
}

/// Whether `name` is one of what `pattern` keeps, where `*` stands for
/// any run of characters.
pub fn matches(pattern: &str, name: &str) -> bool {
    let mut pieces = pattern.split('*');
    let first = pieces.next().unwrap_or_default();
    let Some(mut rest) = name.strip_prefix(first) else {
        return false;
    };
    let pieces: Vec<&str> = pieces.collect();
    let Some((last, middle)) = pieces.split_last() else {
        return rest.is_empty();
    };
    for piece in middle {
        match rest.find(piece) {
            Some(at) => rest = &rest[at + piece.len()..],
            None => return false,
        }
    }
    rest.ends_with(last)
}

/// Whether the keep `pattern` keeps `file`: by its name, or by its key,
/// as the engine finds a component by its address without the extension
/// (`ljos_engine`'s `plain_key`), so `pages/*.qml` keeps
/// `pages/Settings.ljos` too.
fn keeps_file(pattern: &str, file: &ReachFile<'_>) -> bool {
    matches(pattern, &file.name()) || matches(ljos_ir::files::stem(pattern), file.key)
}

/// One value an expression may have: what is written, with a hole (none)
/// for each part only the running program knows.
type Parts = Vec<Option<String>>;

enum Value {
    /// All of it is written out.
    Written(String),
    /// With `*` where a part is computed.
    Pattern(String),
}

impl Value {
    fn text(&self) -> &str {
        match self {
            Value::Written(text) | Value::Pattern(text) => text,
        }
    }
}

/// A value as an address: what of it the engine reads, cut at its query
/// or fragment, so `Page.qml?v=${n}` is written out.
fn address(parts: &Parts) -> Value {
    match joined(parts) {
        Value::Written(text) => Value::Written(strip_query(&text).to_owned()),
        Value::Pattern(text) => {
            let cut = strip_query(&text);
            if cut.contains('*') {
                Value::Pattern(cut.to_owned())
            } else {
                Value::Written(cut.to_owned())
            }
        }
    }
}

fn joined(parts: &Parts) -> Value {
    let mut text = String::new();
    let mut computed = false;
    for part in parts {
        match part {
            Some(written) => text.push_str(written),
            None => {
                computed = true;
                if !text.ends_with('*') {
                    text.push('*');
                }
            }
        }
    }
    if computed {
        Value::Pattern(text)
    } else {
        Value::Written(text)
    }
}

fn anything() -> Vec<Parts> {
    vec![vec![None]]
}

/// The values an expression may have, as far as they are written in it.
fn evaluate(expression: &Expression<'_>) -> Vec<Parts> {
    evaluate_at(expression, 0)
}

/// [`evaluate`] of an expression `depth` deep in the one evaluated.
fn evaluate_at(expression: &Expression<'_>, depth: usize) -> Vec<Parts> {
    if depth > NESTING {
        return anything();
    }
    match expression {
        Expression::StringLiteral(string) => vec![vec![Some(string.value.exact().into_owned())]],
        Expression::TemplateLiteral(template) => {
            let mut out: Vec<Parts> = vec![Vec::new()];
            for (i, quasi) in template.quasis.iter().enumerate() {
                let text = quasi.value.cooked.map(|cooked| cooked.exact().into_owned());
                out = concat(&out, &[vec![text]]);
                if let Some(inner) = template.expressions.get(i) {
                    out = concat(&out, &evaluate_at(inner, depth + 1));
                }
            }
            out
        }
        Expression::BinaryExpression(binary) if binary.operator == BinaryOperator::Addition => {
            concat(
                &evaluate_at(&binary.left, depth + 1),
                &evaluate_at(&binary.right, depth + 1),
            )
        }
        Expression::ConditionalExpression(conditional) => either(
            evaluate_at(&conditional.consequent, depth + 1),
            evaluate_at(&conditional.alternate, depth + 1),
        ),
        Expression::LogicalExpression(logical)
            if matches!(
                logical.operator,
                LogicalOperator::Or | LogicalOperator::Coalesce
            ) =>
        {
            either(
                evaluate_at(&logical.left, depth + 1),
                evaluate_at(&logical.right, depth + 1),
            )
        }
        Expression::ParenthesizedExpression(inner) => evaluate_at(&inner.expression, depth + 1),
        Expression::TSAsExpression(inner) => evaluate_at(&inner.expression, depth + 1),
        Expression::TSSatisfiesExpression(inner) => evaluate_at(&inner.expression, depth + 1),
        Expression::TSNonNullExpression(inner) => evaluate_at(&inner.expression, depth + 1),
        Expression::CallExpression(call) if is_url_call(call) => call
            .arguments
            .first()
            .map_or_else(anything, |argument| value_at(argument, depth + 1)),
        // `new URL("pics/a.png", import.meta.url)`, and its `href`: the
        // address of a file beside the one that names it, as a relative
        // url is.
        Expression::NewExpression(new) if is_meta_url(new) => new
            .arguments
            .first()
            .map_or_else(anything, |argument| value_at(argument, depth + 1)),
        Expression::StaticMemberExpression(member)
            if member.property.name.as_str() == "href"
                && matches!(&member.object, Expression::NewExpression(new) if is_meta_url(new)) =>
        {
            evaluate_at(&member.object, depth + 1)
        }
        Expression::CallExpression(call) => match arms(call) {
            Some(arms) => arms
                .into_iter()
                .map(|arm| evaluate_at(arm, depth + 1))
                .reduce(either)
                .unwrap_or_else(anything),
            None => anything(),
        },
        _ => anything(),
    }
}

/// The values a function called where it is written returns, one for each
/// `return`: what a `match` is once it is written away. None of any other
/// call, nor of a function that may end without a `return` and so give
/// undefined.
fn arms<'b, 'a>(call: &'b CallExpression<'a>) -> Option<Vec<&'b Expression<'a>>> {
    let Expression::ArrowFunctionExpression(arrow) = call.callee.without_parentheses() else {
        return None;
    };
    if arrow.r#async || !call.arguments.is_empty() {
        return None;
    }
    let ArrowFunctionBody::FunctionBody(body) = &arrow.body else {
        return None;
    };
    let mut out = Vec::new();
    returns_of(&body.statements, &mut out)?.then_some(out)
}

/// Adds what `statements`, run in their order, may return to `out`, up to
/// the first that always returns: whether one does. None as of
/// [`returns`].
fn returns_of<'b, 'a>(
    statements: &'b [Statement<'a>],
    out: &mut Vec<&'b Expression<'a>>,
) -> Option<bool> {
    for statement in statements {
        if returns(statement, out)? {
            return Some(true);
        }
    }
    Some(false)
}

/// Adds what `statement` may return to `out`: whether nothing after it
/// runs, as every way through it returns or throws. None where it is of a
/// kind a `match` is not written as, which may return more.
fn returns<'b, 'a>(
    statement: &'b Statement<'a>,
    out: &mut Vec<&'b Expression<'a>>,
) -> Option<bool> {
    match statement {
        Statement::ReturnStatement(statement) => {
            let value = statement.argument.as_ref()?;
            // It throws, and returns nothing.
            let throws = matches!(value, Expression::CallExpression(call)
                if matches!(&call.callee, Expression::Identifier(callee) if callee.name == "$nomatch"));
            if !throws {
                out.push(value);
            }
            Some(true)
        }
        Statement::IfStatement(statement) => {
            let consequent = returns(&statement.consequent, out)?;
            let alternate = match &statement.alternate {
                Some(alternate) => returns(alternate, out)?,
                None => false,
            };
            Some(consequent && alternate)
        }
        Statement::BlockStatement(block) => returns_of(&block.body, out),
        Statement::VariableDeclaration(_) | Statement::ExpressionStatement(_) => Some(false),
        _ => None,
    }
}

/// `new URL(x, import.meta.url)`: `x` from the file it is written in.
fn is_meta_url(new: &NewExpression<'_>) -> bool {
    let is_url =
        matches!(&new.callee, Expression::Identifier(callee) if callee.name.as_str() == "URL");
    let base = new.arguments.get(1).and_then(|base| match base {
        Argument::SpreadElement(_) => None,
        base => Some(base.to_expression()),
    });
    let from_here = matches!(
        base,
        Some(Expression::StaticMemberExpression(member))
            if member.property.name.as_str() == "url"
                && matches!(&member.object, Expression::ImportMeta(_))
    );
    is_url && new.arguments.len() == 2 && from_here
}

fn value_of(argument: &Argument<'_>) -> Vec<Parts> {
    value_at(argument, 0)
}

fn value_at(argument: &Argument<'_>, depth: usize) -> Vec<Parts> {
    match argument {
        Argument::SpreadElement(_) => anything(),
        argument => evaluate_at(argument.to_expression(), depth),
    }
}

/// `Qt.resolvedUrl(x)` and `url(x)` are the address `x` is.
fn is_url_call(call: &CallExpression<'_>) -> bool {
    match &call.callee {
        Expression::Identifier(callee) => callee.name.as_str() == "url",
        Expression::StaticMemberExpression(member) => {
            member.property.name.as_str() == "resolvedUrl"
                && matches!(&member.object, Expression::Identifier(object) if object.name.as_str() == "Qt")
        }
        _ => false,
    }
}

fn concat(left: &[Parts], right: &[Parts]) -> Vec<Parts> {
    if left.len() * right.len() > ALTERNATIVES {
        return anything();
    }
    let mut out = Vec::with_capacity(left.len() * right.len());
    for l in left {
        for r in right {
            let mut parts = l.clone();
            parts.extend(r.iter().cloned());
            out.push(parts);
        }
    }
    out
}

fn either(mut first: Vec<Parts>, second: Vec<Parts>) -> Vec<Parts> {
    first.extend(second);
    if first.len() > ALTERNATIVES {
        return anything();
    }
    first
}

/// Whether `call`, of a function named `method`, gives a colour an alpha
/// below 1 that is written out: `Qt.rgba(r, g, b, 0.5)`, `c.alpha(0.5)`,
/// `Qt.alpha(c, 0.5)`.
fn makes_see_through(method: &str, call: &CallExpression<'_>) -> bool {
    let alpha = match method {
        "rgba" | "hsla" | "hsva" => call.arguments.get(3),
        "alpha" => call.arguments.last(),
        _ => None,
    };
    matches!(
        alpha.and_then(Argument::as_expression).map(Expression::get_inner_expression),
        Some(Expression::NumericLiteral(alpha)) if alpha.value < 1.0
    )
}

/// The function of `Qt` that makes a component by its address, or a type
/// by its module and name.
const COMPONENT_MAKER: &str = "createComponent";

/// A call that makes a component by what it is given.
enum Call {
    /// `Qt.createComponent(url)`, `loader.setSource(url)`,
    /// `Component.load(url)`.
    Address {
        callee: String,
        /// The id the method is called on: `loader` of `loader.setSource`.
        receiver: Option<String>,
        value: Vec<Parts>,
        /// Where the argument starts, in bytes into the binding's text.
        at: u32,
        warn: bool,
        /// A written value may be a module's name instead
        /// (`Qt.createComponent("QtQuick", kind)`): one that names no file
        /// is no unresolved address.
        or_module: bool,
    },
    /// `Qt.createComponent(module, type)`.
    Type {
        module: Vec<Parts>,
        ty: Vec<Parts>,
        at: u32,
    },
}

/// What a binding's text says the pass needs.
struct Scanned {
    calls: Vec<Call>,
    /// Every string written out, which may name a file.
    strings: Vec<String>,
    /// `Calc.add` as (`Calc`, `add`), of the names it was given (a file's
    /// script imports, a script's modules); a namespace used whole as
    /// (`Calc`, none).
    reads: Vec<(String, Option<String>)>,
    /// The values the text may have, when it is an expression.
    value: Option<Vec<Parts>>,
    /// Whether it may send a request over the network.
    network: bool,
    /// As a text format, whether it may be Markdown; none where it is
    /// computed (see [`written_format`]).
    format: Option<bool>,
    /// Every text written out: its strings, and the text between a
    /// template's holes.
    texts: Vec<String>,
    /// It orders text by the locale's alphabet (`localeCompare`).
    collates: bool,
    /// It names a function that translates, or tags a template as a
    /// message.
    translates: bool,
    /// It translates a text by a key it computes (`qsTr(key)`, `t(m)`).
    computes_translation: bool,
    /// Where each character made from its number is, in bytes into the
    /// text.
    glyphs: Vec<u32>,
    /// What each canvas `loadImage` call asks for, with where its
    /// argument starts, in bytes into the text.
    pictures: Vec<(Vec<Parts>, u32)>,
    /// It reads a member by a name it works out: `item[key]`,
    /// `Reflect.get(item, key)`, `const { [key]: it } = item`.
    by_key: bool,
    /// It makes a colour with an alpha below 1 written out
    /// (`rgba(0, 0, 0, 0.5)`).
    see_through: bool,
}

/// Reads a binding's text as the compiler wraps it: an expression, else
/// a block of statements. One with `match`, `is` or `|>` is read with them
/// written away, as the compiler reads it. None where it parses as neither.
fn scan(text: &str, namespaces: &HashMap<&str, &str>) -> Option<Scanned> {
    scan_as(SourceType::ts(), text, namespaces)
}

/// [`scan`] of a text in the grammar `grammar`.
fn scan_as(grammar: SourceType, text: &str, namespaces: &HashMap<&str, &str>) -> Option<Scanned> {
    let wrappers = [
        ("function $h() { return (", "\n); }", true),
        ("function $h() {\n", "\n}", false),
    ];
    let plain = wrappers.iter().find_map(|&(prefix, suffix, expression)| {
        let wrapped = format!("{prefix}{text}{suffix}");
        let shift = prefix.len() as u32;
        scan_wrapped(grammar, &wrapped, shift, expression, None, namespaces)
    });
    plain.or_else(|| {
        wrappers.iter().find_map(|&(prefix, suffix, expression)| {
            let sugared = ljos_syntax::desugar(&format!("{prefix}{text}{suffix}"));
            if sugared.uses.is_empty() || !sugared.diagnostics.is_empty() {
                return None;
            }
            let (shift, map) = (prefix.len() as u32, Some(&sugared.map));
            scan_wrapped(grammar, &sugared.text, shift, expression, map, namespaces)
        })
    })
}

/// [`scan`] of a binding in its wrapper, which starts `shift` bytes before
/// it. `map` leads back from a text whose sugar is written away.
fn scan_wrapped(
    grammar: SourceType,
    wrapped: &str,
    shift: u32,
    expression: bool,
    map: Option<&ljos_syntax::SpanMap>,
    namespaces: &HashMap<&str, &str>,
) -> Option<Scanned> {
    let allocator = Allocator::default();
    // A piece of a QML document, where a string literal may go on over the
    // end of a line.
    let parsed = Parser::new(&allocator, wrapped, grammar).parse_qml_script();
    if !parsed.diagnostics.is_empty() {
        return None;
    }
    let mut scanner = Scanner {
        namespaces,
        shift,
        map,
        calls: Vec::new(),
        strings: Vec::new(),
        reads: Vec::new(),
        network: false,
        texts: Vec::new(),
        collates: false,
        translates: false,
        computes_translation: false,
        glyphs: Vec::new(),
        pictures: Vec::new(),
        by_key: false,
        see_through: false,
    };
    scanner.visit_program(&parsed.program);
    let result = if expression {
        returned(&parsed.program)
    } else {
        None
    };
    Some(Scanned {
        calls: scanner.calls,
        strings: scanner.strings,
        reads: scanner.reads,
        value: result.map(evaluate),
        network: scanner.network,
        format: result.and_then(written_format),
        texts: scanner.texts,
        collates: scanner.collates,
        translates: scanner.translates,
        computes_translation: scanner.computes_translation,
        glyphs: scanner.glyphs,
        pictures: scanner.pictures,
        by_key: scanner.by_key,
        see_through: scanner.see_through,
    })
}

/// Whether `script` is one a `qmldir` lists that is read through the import
/// name `alias`: the text says which of its members are.
fn is_behind(namespaces: &HashMap<&str, &str>, alias: &str, script: &str) -> bool {
    namespaces.iter().any(|(name, key)| {
        *key == script
            && name
                .split_once('.')
                .is_some_and(|(import, _)| import == alias)
    })
}

/// What the wrapper of an expression returns: the expression.
fn returned<'b, 'a>(program: &'b Program<'a>) -> Option<&'b Expression<'a>> {
    let Some(Statement::FunctionDeclaration(function)) = program.body.first() else {
        return None;
    };
    let body = function.body.as_ref()?;
    match body.statements.first()? {
        Statement::ReturnStatement(statement) => statement.argument.as_ref(),
        _ => None,
    }
}

struct Scanner<'n> {
    namespaces: &'n HashMap<&'n str, &'n str>,
    /// The wrapper's length: a span less it is into the binding's text.
    shift: u32,
    /// Where the text read comes from, when it is not the binding's own.
    map: Option<&'n ljos_syntax::SpanMap>,
    calls: Vec<Call>,
    strings: Vec<String>,
    reads: Vec<(String, Option<String>)>,
    /// It names what sends a request, or an address on the network.
    network: bool,
    texts: Vec<String>,
    collates: bool,
    translates: bool,
    computes_translation: bool,
    glyphs: Vec<u32>,
    pictures: Vec<(Vec<Parts>, u32)>,
    by_key: bool,
    see_through: bool,
}

impl Scanner<'_> {
    /// Where what starts at `start` of the text read is in the binding's.
    fn at(&self, start: u32) -> u32 {
        self.map
            .map_or(start, |map| map.start(start))
            .saturating_sub(self.shift)
    }

    /// Notes `object.name`, or `object["name"]`, as a read of one of the
    /// names the text was given, if `object` is one. `S.Prices` alone, one
    /// of those names itself, is a read of all there is behind it.
    fn namespace_member(&mut self, object: &Expression<'_>, name: &str) -> bool {
        if self.namespaces.is_empty() {
            return false;
        }
        let (known, member) = match object.get_inner_expression() {
            Expression::Identifier(object) => {
                let dotted = format!("{}.{name}", object.name);
                if self.namespaces.contains_key(dotted.as_str()) {
                    (dotted, None)
                } else {
                    (object.name.to_string(), Some(name.to_owned()))
                }
            }
            Expression::StaticMemberExpression(within) => {
                let Expression::Identifier(import) = within.object.get_inner_expression() else {
                    return false;
                };
                let dotted = format!("{}.{}", import.name, within.property.name);
                (dotted, Some(name.to_owned()))
            }
            _ => return false,
        };
        if !self.namespaces.contains_key(known.as_str()) {
            return false;
        }
        self.reads.push((known, member));
        true
    }

    fn call(&mut self, call: &CallExpression<'_>) {
        // A canvas's `loadImage(url)`, called on the canvas or, in its own
        // handler, bare: the only way it decodes a picture (`drawImage`
        // draws what it loaded).
        let callee = call.callee.get_inner_expression();
        let method = match callee {
            Expression::Identifier(callee) => Some(callee.name.as_str()),
            Expression::StaticMemberExpression(member) => Some(member.property.name.as_str()),
            _ => None,
        };
        self.see_through |= method.is_some_and(|method| makes_see_through(method, call));
        if method == Some(PICTURE_LOADER)
            && let Some(first) = call.arguments.first()
        {
            let at = self.at(first.span().start);
            self.pictures.push((value_of(first), at));
        }
        if let Expression::Identifier(callee) = callee {
            self.translation(callee.name.as_str(), call);
            return;
        }
        let Expression::StaticMemberExpression(member) = callee else {
            return;
        };
        // `(Qt).createComponent(…)` is Qt's as well.
        let object = match member.object.get_inner_expression() {
            Expression::Identifier(object) => Some(object.name.as_str()),
            _ => None,
        };
        let method = member.property.name.as_str();
        let Some(first) = call.arguments.first() else {
            return;
        };
        let at = self.at(first.span().start);
        match (object, method) {
            (Some("Qt"), COMPONENT_MAKER) => {
                let first = value_of(first);
                let by_address = |value: Vec<Parts>, or_module: bool| Call::Address {
                    callee: "Qt.createComponent".to_owned(),
                    receiver: None,
                    value,
                    at,
                    warn: true,
                    or_module,
                };
                match call.arguments.get(1) {
                    // `(url, mode, parent)` or `(module, type, mode,
                    // parent)`: the second is a type when it is a string.
                    Some(second) if is_text(second) => self.calls.push(Call::Type {
                        module: first,
                        ty: value_of(second),
                        at,
                    }),
                    None => self.calls.push(by_address(first, false)),
                    Some(second) if is_mode(second) => self.calls.push(by_address(first, false)),
                    // DECISION: a second the text does not say is a mode
                    // or a string (`mode`, `names[i]`) may be either: the
                    // first is taken both ways, but for what it cannot be.
                    // A written first with no component extension is both:
                    // the engine loads `pages/Help` by its key as a url.
                    Some(second) => {
                        let (component, module): (Vec<Parts>, Vec<Parts>) =
                            first.into_iter().partition(|parts| {
                                ljos_ir::files::is_component_file(address(parts).text())
                            });
                        let urls: Vec<Parts> = module.iter().cloned().chain(component).collect();
                        if !urls.is_empty() {
                            self.calls.push(by_address(urls, !module.is_empty()));
                        }
                        if !module.is_empty() {
                            self.calls.push(Call::Type {
                                module,
                                ty: value_of(second),
                                at,
                            });
                        }
                    }
                }
            }
            (Some("Component"), "load") => self.calls.push(Call::Address {
                callee: "Component.load".to_owned(),
                receiver: None,
                value: value_of(first),
                at,
                warn: false,
                or_module: false,
            }),
            (object, "setSource") => self.calls.push(Call::Address {
                callee: object.map_or_else(|| "setSource".to_owned(), |o| format!("{o}.setSource")),
                receiver: object.map(str::to_owned),
                value: value_of(first),
                at,
                warn: true,
                or_module: false,
            }),
            (Some("String"), method) if GLYPH_CALLS.contains(&method) => self.glyphs.push(at),
            _ => {}
        }
    }

    /// A call of a function by its name that may translate: whether the
    /// key it looks the text up by is written out, so read with the
    /// file's texts, or computed.
    fn translation(&mut self, callee: &str, call: &CallExpression<'_>) {
        if !MESSAGE_MACROS.contains(&callee) && !TRANSLATING.contains(&callee) {
            return;
        }
        self.translates = true;
        // `qsTranslate(context, text)`: both say which text it is.
        let keys = if callee.contains("ranslate") || callee.contains("TRANSLATE") {
            2
        } else {
            1
        };
        let written = call.arguments.len() >= keys
            && call
                .arguments
                .iter()
                .take(keys)
                .all(|argument| match argument {
                    Argument::SpreadElement(_) => false,
                    argument => match argument.to_expression() {
                        Expression::StringLiteral(_) => true,
                        Expression::TemplateLiteral(template) => template.expressions.is_empty(),
                        _ => false,
                    },
                });
        // DECISION: `t(m)` of a message `msg` made elsewhere is read as a
        // computed key, as the message may be in a script.
        if !written {
            self.computes_translation = true;
        }
    }
}

/// A string, written or put together: the type of `Qt.createComponent`.
fn is_text(argument: &Argument<'_>) -> bool {
    match argument {
        Argument::SpreadElement(_) => false,
        argument => matches!(
            argument.to_expression().without_parentheses(),
            Expression::StringLiteral(_) | Expression::TemplateLiteral(_)
        ),
    }
}

/// `Component.Asynchronous`, or a number: a mode of `Qt.createComponent`.
fn is_mode(argument: &Argument<'_>) -> bool {
    match argument {
        Argument::SpreadElement(_) => false,
        argument => match argument.to_expression() {
            Expression::NumericLiteral(_) => true,
            Expression::StaticMemberExpression(member) => matches!(
                &member.object,
                Expression::Identifier(object) if object.name.as_str() == "Component"
            ),
            _ => false,
        },
    }
}

impl<'a> Visit<'a> for Scanner<'_> {
    fn visit_call_expression(&mut self, it: &CallExpression<'a>) {
        self.call(it);
        walk::walk_call_expression(self, it);
    }

    fn visit_string_literal(&mut self, it: &StringLiteral<'a>) {
        // The `"string"` of a pattern's `typeof` test is not the author's.
        if self.map.is_some_and(|map| map.is_written(it.span.start)) {
            return;
        }
        let text = it.value.text();
        self.network |= is_network_address(&text);
        // `text["localeCompare"](other)`: the method by its name.
        self.collates |= COLLATING.contains(&&*text);
        self.strings.push(it.value.exact().into_owned());
        self.texts.push(text.into_owned());
    }

    fn visit_template_literal(&mut self, it: &TemplateLiteral<'a>) {
        // `https://${host}/feed`: the scheme is written before the first
        // hole, if anywhere.
        if let Some(head) = it.quasis.first().and_then(|q| q.value.cooked) {
            self.network |= is_network_address(&head.text());
        }
        if it.expressions.is_empty()
            && let Some(text) = it.quasis.first().and_then(|q| q.value.cooked)
        {
            self.strings.push(text.exact().into_owned());
        }
        // The text around the holes is shown as it is written: `${n} €`.
        for quasi in &it.quasis {
            if let Some(text) = quasi.value.cooked {
                self.texts.push(text.text().into_owned());
            }
        }
        walk::walk_template_literal(self, it);
    }

    fn visit_tagged_template_expression(&mut self, it: &TaggedTemplateExpression<'a>) {
        // A message's key is its text, written out: the file's texts
        // have it. The script still translates.
        if let Expression::Identifier(tag) = &it.tag
            && MESSAGE_MACROS.contains(&tag.name.as_str())
        {
            self.translates = true;
        }
        walk::walk_tagged_template_expression(self, it);
    }

    fn visit_static_member_expression(&mut self, it: &StaticMemberExpression<'a>) {
        if COLLATING.contains(&it.property.name.as_str()) {
            self.collates = true;
        }
        if self.namespace_member(&it.object, &it.property.name) {
            return;
        }
        walk::walk_static_member_expression(self, it);
    }

    fn visit_computed_member_expression(&mut self, it: &ComputedMemberExpression<'a>) {
        if let Some(name) = js::constant_key(&it.expression)
            && self.namespace_member(&it.object, name)
        {
            self.visit_expression(&it.expression);
            return;
        }
        self.by_key |= !matches!(it.expression, Expression::NumericLiteral(_));
        walk::walk_computed_member_expression(self, it);
    }

    fn visit_binding_property(&mut self, it: &BindingProperty<'a>) {
        self.by_key |= it.key.is_computed();
        walk::walk_binding_property(self, it);
    }

    fn visit_identifier_reference(&mut self, it: &IdentifierReference<'a>) {
        // DECISION: a local the script names `fetch` is taken as the
        // global: the client is linked for a name, never left out for one.
        if NETWORK_GLOBALS.contains(&it.name.as_str()) {
            self.network = true;
        }
        self.by_key |= it.name == "Reflect";
        if TRANSLATING.contains(&it.name.as_str())
            || TRANSLATING_RUNTIME.contains(&it.name.as_str())
        {
            self.translates = true;
        }
        if self.namespaces.contains_key(it.name.as_str()) {
            self.reads.push((it.name.to_string(), None));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pattern_keeps_what_its_stars_stand_for() {
        assert!(matches("*.qml", "Page.qml"));
        assert!(matches("*.qml", "pages/Page.qml"));
        assert!(matches("icons/*.png", "icons/a.png"));
        assert!(!matches("icons/*.png", "icons/a.svg"));
        assert!(!matches("icons/*.png", "Main.qml"));
        assert!(matches("Main.qml", "Main.qml"));
        assert!(!matches("Main.qml", "Main.qmlx"));
        assert!(matches("a*b*c", "abc"));
        assert!(!matches("a*b*c", "acb"));
    }

    #[test]
    fn a_path_is_from_the_project_root_and_none_leaves_it() {
        assert_eq!(resolve("", "Page.qml").as_deref(), Some("Page.qml"));
        assert_eq!(
            resolve("views", "./Page.qml").as_deref(),
            Some("views/Page.qml")
        );
        assert_eq!(
            resolve("views", "../icons/a.png").as_deref(),
            Some("icons/a.png")
        );
        assert_eq!(resolve("", "../a.png"), None);
        // A `..` over a computed part lands wherever that part reaches.
        assert_eq!(
            resolve("", "pages/*/../Details.qml").as_deref(),
            Some("*Details.qml")
        );
        assert_eq!(resolve("", "*/../../a.png").as_deref(), Some("*a.png"));
        // What is computed may hold `..` and `/` itself: nothing written
        // before it is sure to be in the path.
        assert_eq!(resolve("", "pages/*/x.qml").as_deref(), Some("*x.qml"));
        assert_eq!(resolve("", "pages/*.qml").as_deref(), Some("*.qml"));
        assert_eq!(resolve("views", "*/icons/*.png").as_deref(), Some("*.png"));
        assert_eq!(resolve("", "*Page.qml").as_deref(), Some("*Page.qml"));
    }

    #[test]
    fn an_address_is_found_as_the_engine_reads_it() {
        assert_eq!(
            locate("views", "Page.qml?v=3").as_deref(),
            Some("views/Page.qml")
        );
        assert_eq!(
            locate("views", "Page.qml#top").as_deref(),
            Some("views/Page.qml")
        );
        assert_eq!(
            locate("views", "qrc:/pages/A.qml").as_deref(),
            Some("pages/A.qml")
        );
        // The engine's own address of a project file (`file:///{key}.qml`).
        assert_eq!(
            locate("views", "file:///proj/Page.qml").as_deref(),
            Some("proj/Page.qml")
        );
        assert_eq!(
            locate("views", "file://proj/Page.qml?v=2").as_deref(),
            Some("proj/Page.qml")
        );
        assert_eq!(locate("views", "file:///C:/proj/Page.qml"), None);
        assert_eq!(locate("views", "*.qml").as_deref(), Some("*.qml"));
        assert_eq!(locate("views", "http://host/a.qml"), None);
        assert_eq!(locate("views", "/abs/a.qml"), None);
        let written = |text: &str| match address(&vec![Some(text.to_owned()), None]) {
            Value::Written(text) => format!("written {text}"),
            Value::Pattern(text) => format!("pattern {text}"),
        };
        // What follows the query is no part of the file's name.
        assert_eq!(written("Page.qml?v="), "written Page.qml");
        assert_eq!(written("pages/"), "pattern pages/*");
    }

    #[test]
    fn a_component_address_all_computed_keeps_both_apis() {
        assert_eq!(
            component_keeps("*".to_owned(), ljos_ir::Dialect::Qml),
            ["*.qml", "*.ljos"]
        );
        assert_eq!(
            component_keeps("*".to_owned(), ljos_ir::Dialect::Ljos),
            ["*.ljos", "*.qml"]
        );
        assert_eq!(
            component_keeps("pages/*.qml".to_owned(), ljos_ir::Dialect::Qml),
            ["pages/*.qml"]
        );
    }

    #[test]
    fn an_address_on_a_components_root_may_be_beside_any_file() {
        assert_eq!(anywhere("Page.qml").as_deref(), Some("*Page.qml"));
        assert_eq!(anywhere("./icons/a.png").as_deref(), Some("*icons/a.png"));
        assert_eq!(anywhere("../../a.png?x").as_deref(), Some("*a.png"));
        assert_eq!(anywhere("pages/*.qml").as_deref(), Some("*.qml"));
        assert_eq!(anywhere("qrc:/a.png"), None);
    }

    #[test]
    fn create_component_is_made_by_its_address_unless_its_second_is_a_string() {
        let calls = |text: &str| {
            scan(text, &HashMap::new())
                .unwrap()
                .calls
                .iter()
                .map(|call| match call {
                    Call::Address { value, .. } => format!(
                        "address {}",
                        value
                            .iter()
                            .map(|p| joined(p).text().to_owned())
                            .collect::<Vec<_>>()
                            .join("|")
                    ),
                    Call::Type { module, .. } => format!(
                        "type {}",
                        module
                            .iter()
                            .map(|p| joined(p).text().to_owned())
                            .collect::<Vec<_>>()
                            .join("|")
                    ),
                })
                .collect::<Vec<_>>()
        };
        assert_eq!(
            calls(r#"Qt.createComponent("QtQuick", "Text")"#),
            ["type QtQuick"]
        );
        assert_eq!(calls(r#"Qt.createComponent(m, `${t}`)"#), ["type *"]);
        assert_eq!(
            calls(r#"Qt.createComponent("A.qml", Component.Asynchronous)"#),
            ["address A.qml"]
        );
        assert_eq!(
            calls(r#"Qt.createComponent("A.qml", 1)"#),
            ["address A.qml"]
        );
        // A second the text cannot tell: the first both ways, but for what
        // it cannot be.
        assert_eq!(
            calls(r#"Qt.createComponent("pages/" + n + ".qml", mode)"#),
            ["address pages/*.qml"]
        );
        // A written first is a key the engine may load as much as a module.
        assert_eq!(
            calls(r#"Qt.createComponent("QtQuick", kind)"#),
            ["address QtQuick", "type QtQuick"]
        );
        assert_eq!(
            calls(r#"Qt.createComponent("pages/Help", mode)"#),
            ["address pages/Help", "type pages/Help"]
        );
        assert_eq!(
            calls(r#"Qt.createComponent(m, kind)"#),
            ["address *", "type *"]
        );
    }

    #[test]
    fn a_computed_address_is_a_pattern_with_its_written_parts() {
        let scanned = scan(
            r#"Qt.createComponent(cond ? "A.qml" : `pages/${name}.qml`)"#,
            &HashMap::new(),
        )
        .unwrap();
        let [Call::Address { value, .. }] = scanned.calls.as_slice() else {
            panic!("one call");
        };
        let values: Vec<String> = value
            .iter()
            .map(|parts| joined(parts).text().to_owned())
            .collect();
        assert_eq!(values, ["A.qml", "pages/*.qml"]);
    }

    /// Without the cap each `+` is a frame of `evaluate`: this many runs
    /// a test's thread out of stack.
    #[test]
    fn a_long_chain_of_additions_is_computed_past_the_nesting_followed() {
        let terms = vec![r#""a""#; 200_000].join(" + ");
        // Parsed and evaluated alone: the scanner's walk of the tree is
        // oxc's, and as deep.
        let text = format!("function $h() {{ return ({terms}); }}");
        let allocator = Allocator::default();
        let parsed = Parser::new(&allocator, &text, SourceType::ts()).parse_qml_script();
        assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
        let expression = returned(&parsed.program).expect("an expression");
        let value = evaluate(expression);
        let [parts] = value.as_slice() else {
            panic!("one value: {}", value.len());
        };
        let Value::Pattern(pattern) = joined(parts) else {
            panic!("a computed value");
        };
        assert!(pattern.starts_with('*'), "{pattern}");
        assert!(pattern.ends_with('a'), "{pattern}");
        assert!(pattern.len() <= NESTING + 2, "{}", pattern.len());
    }

    #[test]
    fn an_address_on_the_network_has_its_scheme_in_any_case() {
        assert!(is_network_address("https://example.org/a.png"));
        assert!(is_network_address("  HTTP://example.org"));
        assert!(!is_network_address("file:///a.png"));
        assert!(!is_network_address("icons/http.png"));
        assert!(!is_network_address("ht"));
    }

    #[test]
    fn a_binding_that_sends_a_request_needs_the_network() {
        let scanned = |text| scan(text, &HashMap::new()).unwrap();
        assert!(scanned(r#"cond ? "https://example.org/a.png" : "a.png""#).network);
        assert!(scanned("`http://${host}/feed.json`").network);
        assert!(scanned("{ const xhr = new XMLHttpRequest(); xhr.send() }").network);
        assert!(scanned("fetch(address)").network);
        assert!(!scanned(r#"cond ? "a.png" : "b.png""#).network);
        assert!(!scanned("`${base}/feed.json`").network);
    }

    #[test]
    fn a_format_written_out_says_whether_it_is_markdown() {
        let format = |text| scan(text, &HashMap::new()).unwrap().format;
        assert_eq!(format("Text.MarkdownText"), Some(true));
        assert_eq!(format("TextFormat.Markdown"), Some(true));
        assert_eq!(format("Text.TextFormat.MarkdownText"), Some(true));
        assert_eq!(format("3"), Some(true));
        assert_eq!(format("Text.PlainText"), Some(false));
        assert_eq!(
            format("rich ? Text.MarkdownText : Text.PlainText"),
            Some(true)
        );
        assert_eq!(format("rich ? Text.RichText : Text.PlainText"), Some(false));
        assert_eq!(format("rich ? format : Text.PlainText"), None);
        assert_eq!(format("format"), None);
        assert_eq!(format("root.format"), None);
    }

    #[test]
    fn a_match_is_read_arm_by_arm() {
        let scanned = |text| scan(text, &HashMap::new()).unwrap();
        let values = |text| -> Vec<String> {
            let value = scanned(text).value.unwrap();
            value.iter().map(|p| joined(p).text().to_owned()).collect()
        };
        assert_eq!(
            values(r#"match (kind) { when 0: "a.svg"; default: "b.png"; }"#),
            ["a.svg", "b.png"]
        );
        // Without a default it throws where nothing matches.
        assert_eq!(
            values(r#"match (kind) { when "x": "a.svg"; when "y": "b.png"; }"#),
            ["a.svg", "b.png"]
        );
        assert_eq!(
            values(r#"kind is String ? "a.svg" : "b.png""#),
            ["a.svg", "b.png"]
        );
        assert_eq!(
            scanned("match (rich) { when true: Text.MarkdownText; default: Text.PlainText; }")
                .format,
            Some(true)
        );
        assert_eq!(
            scanned("match (rich) { when true: Text.PlainText; default: chosen; }").format,
            None
        );
        // What tests the patterns is not the program's own text.
        let strings = scanned(r#"match (kind) { when String: "a.svg"; default: "b.svg"; }"#);
        assert_eq!(strings.strings, ["a.svg", "b.svg"]);
    }

    #[test]
    fn a_call_in_a_match_is_where_the_author_wrote_it() {
        let text = r#"match (kind) { when 0: canvas.loadImage("a.svg"); default: 1; }"#;
        let scanned = scan(text, &HashMap::new()).unwrap();
        assert_eq!(scanned.pictures.len(), 1);
        assert_eq!(
            scanned.pictures[0].1 as usize,
            text.find("\"a.svg\"").unwrap()
        );
    }

    #[test]
    fn a_function_called_where_it_is_written_may_return_anything_a_loop_does() {
        let value = |text| scan(text, &HashMap::new()).unwrap().value.unwrap();
        assert_eq!(value("(() => { return 'a.svg'; })()").len(), 1);
        let chosen = "(() => { if (dark) return 'a.svg'; else { return 'b.svg'; } })()";
        assert_eq!(value(chosen).len(), 2);
        for text in [
            "(() => { for (;;) { return name; } })()",
            "(async () => { return 'a.svg'; })()",
            "((name) => { return name; })('a.svg')",
            // Where it ends without a `return` it is undefined.
            "(() => { if (chosen) return 'a.svg'; })()",
            "(() => { if (chosen) { return 'a.svg'; } else { log(); } })()",
            "(() => { if (chosen) {} else return 'a.svg'; })()",
        ] {
            assert_eq!(joined(&value(text)[0]).text(), "*", "{text}");
        }
        let picture = "'images/' + (() => { if (chosen) return 'known'; })() + '.webp'";
        assert_eq!(joined(&value(picture)[0]).text(), "images/*.webp");
    }

    #[test]
    fn a_format_read_from_a_types_property_is_computed() {
        let format = |text| scan(text, &HashMap::new()).unwrap().format;
        assert_eq!(format("Settings.format"), None);
        assert_eq!(format("Theme.Text.textFormat"), None);
        assert_eq!(
            format("Settings.textFormat ? 3 : Text.PlainText"),
            Some(true)
        );
    }

    #[test]
    fn a_key_of_a_programs_own_enum_is_computed() {
        let format = |text| scan(text, &HashMap::new()).unwrap().format;
        // `enum Fmt { Plain, Rich, Md = 3 }` in a singleton: Markdown's value.
        assert_eq!(format("Settings.Md"), None);
        assert_eq!(format("Text.PlainText"), Some(false));
        assert_eq!(format("Text.TextFormat.RichText"), Some(false));
        assert_eq!(format("TextEdit.MarkdownText"), Some(true));
    }

    #[test]
    fn markdown_on_either_side_is_markdown_whatever_the_other_is() {
        let format = |text| scan(text, &HashMap::new()).unwrap().format;
        assert_eq!(format("rich ? 3 : selectedFormat"), Some(true));
        assert_eq!(
            format("rich ? selectedFormat : Text.MarkdownText"),
            Some(true)
        );
        assert_eq!(format("selected || Text.MarkdownText"), Some(true));
        assert_eq!(format("selected ?? 3"), Some(true));
        assert_eq!(format("rich ? Text.PlainText : selected"), None);
        assert_eq!(format("selected || Text.PlainText"), None);
    }

    #[test]
    fn a_document_named_md_is_read_as_markdown() {
        assert!(is_markdown_file("docs/README.md"));
        assert!(is_markdown_file("notes.Markdown?v=2"));
        assert!(!is_markdown_file("a.mdx"));
        assert!(!is_markdown_file("page.html#a.md"));
    }

    #[test]
    fn a_string_names_a_file_when_it_has_an_extension_or_a_directory() {
        let named = |text| file_named(text);
        assert_eq!(named("sun.png").as_deref(), Some("sun.png"));
        assert_eq!(named("icons/sun").as_deref(), Some("icons/sun"));
        assert_eq!(named("./icons/sun.png").as_deref(), Some("icons/sun.png"));
        assert_eq!(
            named("../../icons/sun.png").as_deref(),
            Some("icons/sun.png")
        );
        assert_eq!(named("icons/./sun.png").as_deref(), Some("icons/sun.png"));
        assert_eq!(named("sun.png?size=2").as_deref(), Some("sun.png"));
        assert_eq!(
            named("qrc:///qt/qml/Shapes/dot.png").as_deref(),
            Some("qrc:/qt/qml/Shapes/dot.png")
        );
        assert_eq!(
            named(":/icons/sun.png").as_deref(),
            Some("qrc:/icons/sun.png")
        );
        // Words, numbers, colours, directories and other files are not.
        for text in [
            "",
            "Hello world",
            "OK",
            "3.14",
            "#ff0000",
            ".png",
            "icons/",
            "Page.qml",
            "https://example.org/a.png",
            "file:///a.png",
            "image://theme/sun",
            "/usr/share/sun.png",
        ] {
            assert_eq!(named(text), None, "{text:?}");
        }
    }

    #[test]
    fn quotes_are_read_where_a_script_does_not_parse() {
        assert_eq!(
            quoted(r#"match (x) { "a.png" => 'b\'s.png', _ => `c.png` }"#),
            ["a.png", "b's.png", "c.png"]
        );
        assert_eq!(
            quoted(r#"no quotes, and one "left open"#),
            Vec::<String>::new()
        );
        // An apostrophe in a comment, or a string left open on its line,
        // does not swallow what follows.
        let script = ".pragma library\n// don't\n/* it's */ var a = \"img/a.png\";\nvar b = 'x\nvar c = \"img/c.png\"";
        assert_eq!(quoted(script), ["img/a.png", "img/c.png"]);
    }

    #[test]
    fn a_url_from_the_module_is_the_file_beside_it() {
        let value = |text| {
            scan(text, &HashMap::new())
                .unwrap()
                .value
                .unwrap()
                .iter()
                .map(|parts| joined(parts).text().to_owned())
                .collect::<Vec<_>>()
        };
        assert_eq!(
            value(r#"new URL("pics/a.png", import.meta.url)"#),
            ["pics/a.png"]
        );
        assert_eq!(
            value(r#"new URL("pics/a.png", import.meta.url).href"#),
            ["pics/a.png"]
        );
        assert_eq!(value(r#"new URL("pics/a.png", base)"#), ["*"]);
    }

    #[test]
    fn a_script_s_strings_are_read_parsed_or_not() {
        let read = read_script(r#"var used = "img/a.png"; fetch("https://example.org")"#);
        assert!(read.network);
        assert!(read.strings.contains(&"img/a.png".to_owned()));
        let read = read_script(r#"export const used = match (x) { _ => "img/b.png" }"#);
        assert!(read.strings.contains(&"img/b.png".to_owned()));
    }

    #[test]
    fn a_script_says_which_types_it_makes_and_on_which_line() {
        let made = |text: &str| {
            read_script(text)
                .made
                .iter()
                .map(|made| format!("{}.{} {}", made.module, made.name, made.line))
                .collect::<Vec<_>>()
        };
        assert_eq!(
            made("(function () {\n\nQt.createComponent(\"QtQuick\",\n  \"ShaderEffect\")\n})"),
            ["QtQuick.ShaderEffect 3"]
        );
        assert_eq!(
            made(r#"(Qt).createComponent("QtQuick", big ? "Text" : "Image")"#),
            ["QtQuick.Text 1", "QtQuick.Image 1"]
        );
        assert!(made(r#"Qt.createComponent("QtQuick", kind)"#).is_empty());
        assert!(made(r#"Qt.createComponent("Page.qml")"#).is_empty());
        // One the pass cannot parse, by its words: only what needs a GPU.
        let unread = |call: &str| format!("export const a = match (x) {{ _ => {call} }}");
        assert_eq!(
            made(&unread(r#"Qt.createComponent("QtQuick", "ShaderEffect")"#)),
            ["QtQuick.ShaderEffect 0"]
        );
        assert!(made(&unread(r#"Qt.createComponent("QtQuick", "Text")"#)).is_empty());
        assert!(made(&unread(r#"say("QtQuick", "ShaderEffect")"#)).is_empty());
    }

    #[test]
    fn a_colour_with_an_alpha_written_out_is_seen_through() {
        assert!(is_see_through("transparent"));
        assert!(is_see_through("#80ffffff"));
        assert!(!is_see_through("#ff102030"));
        assert!(!is_see_through("white"));
        assert!(!is_see_through("no colour"));
        let made = |text: &str| scan(text, &HashMap::new()).unwrap().see_through;
        assert!(made("Qt.rgba(0, 0, 0, 0.5)"));
        assert!(made("rgba(0, 0, 0, 0)"));
        assert!(made("accent.alpha(0.2)"));
        assert!(made("Qt.alpha(accent, 0.2)"));
        assert!(!made("Qt.rgba(0, 0, 0, 1)"));
        assert!(!made("Qt.rgba(0, 0, 0.5)"));
        assert!(!made("Qt.rgba(0, 0, 0, fade)"));
        assert!(!made("Qt.darker(accent, 0.5)"));
    }

    #[test]
    fn a_string_says_which_faces_and_readers_it_needs() {
        let needs = |text: &str| {
            let mut w = Walk::default();
            w.text(text);
            w.reach.needs
        };
        assert!(needs("monospace").contains(&Need::Monospace));
        assert!(needs("ui-monospace, Menlo").contains(&Need::Monospace));
        assert!(needs("Run <code>ljos check</code>").contains(&Need::Monospace));
        assert!(needs("<PRE>\nx</PRE>").contains(&Need::Monospace));
        assert!(!needs("<p>a <b>b</b> <ttl></p>").contains(&Need::Monospace));
        assert!(needs("fonts/Icons.woff2").contains(&Need::Woff));
        assert!(needs("fonts/Icons.WOFF?v=2").contains(&Need::Woff));
        assert!(!needs("fonts/Icons.ttf").contains(&Need::Woff));
        assert!(!needs("woff2").contains(&Need::Woff));
        assert!(needs("localeCompare").contains(&Need::Collation));
        assert!(is_font_file("fonts/Icons.TTF"));
        assert!(!is_font_file("ttf"));
    }

    #[test]
    fn a_string_says_which_picture_reader_it_needs() {
        let needs = |text: &str| {
            let mut w = Walk::default();
            w.text(text);
            w.reach.needs
        };
        assert_eq!(needs("img/Logo.SVG?v=2"), BTreeSet::from([Need::Svg]));
        assert_eq!(needs("art/cover.svgz"), BTreeSet::from([Need::Svg]));
        assert_eq!(needs("photo.jpeg"), BTreeSet::from([Need::Jpeg]));
        assert_eq!(needs("photo.JPG#top"), BTreeSet::from([Need::Jpeg]));
        assert_eq!(needs("spinner.gif"), BTreeSet::from([Need::Gif]));
        assert_eq!(needs("scan.tif"), BTreeSet::from([Need::Tiff]));
        assert_eq!(needs("tile.webp"), BTreeSet::from([Need::Webp]));
        // PNG is always read, and a word is no file.
        assert!(needs("img/logo.png").is_empty());
        assert!(needs("svg").is_empty());
        assert!(needs(".gif").is_empty());
        // A `data:` address by its media type.
        assert_eq!(
            needs("data:image/svg+xml;utf8,<svg/>"),
            BTreeSet::from([Need::Svg])
        );
        assert_eq!(
            needs("DATA:Image/JPEG;base64,/9j/"),
            BTreeSet::from([Need::Jpeg])
        );
        assert!(needs("data:image/png;base64,iVBO").is_empty());
        // One whose type does not say which may be any.
        assert_eq!(needs("data:;base64,R0lG"), BTreeSet::from(Need::PICTURES));
        assert_eq!(
            needs("data:image/x-icon;base64,AAAB"),
            BTreeSet::from(Need::PICTURES)
        );
        assert!(needs("data:text/plain,a.gif").is_empty());
        assert!(needs("data: loading").is_empty());
        // Rich text's pictures, by their own addresses.
        assert_eq!(
            needs(r#"<p>Done <IMG width=16 SRC="icons/ok.svg"> now</p>"#),
            BTreeSet::from([Need::Svg])
        );
        assert_eq!(
            needs("<img src=ok.gif/> and ![map](maps/old.jpg \"Old\")"),
            BTreeSet::from([Need::Gif, Need::Jpeg])
        );
    }

    #[test]
    fn a_files_first_bytes_say_which_picture_reader_it_needs() {
        assert_eq!(picture_bytes_needs(&[0xff, 0xd8, 0xff, 0xe0]), [Need::Jpeg]);
        assert_eq!(picture_bytes_needs(b"GIF89a\x01\0"), [Need::Gif]);
        assert_eq!(picture_bytes_needs(b"II*\0\x08\0\0\0"), [Need::Tiff]);
        assert_eq!(picture_bytes_needs(b"MM\0*\0\0\0\x08"), [Need::Tiff]);
        assert_eq!(picture_bytes_needs(b"RIFF\x1a\0\0\0WEBPVP8L"), [Need::Webp]);
        assert_eq!(picture_bytes_needs(&[0x1f, 0x8b, 8, 0]), [Need::Svg]);
        assert_eq!(
            picture_bytes_needs(
                b"\xef\xbb\xbf<?xml version=\"1.0\"?>\n<!-- c -->\n<!DOCTYPE svg [<!ENTITY a \"b\">]>\n<svg/>"
            ),
            [Need::Svg]
        );
        assert!(picture_bytes_needs(b"\x89PNG\r\n\x1a\n").is_empty());
        assert!(picture_bytes_needs(b"<html><svg/></html>").is_empty());
        assert!(picture_bytes_needs(b"RIFF\x1a\0\0\0WAVEfmt ").is_empty());
        assert!(picture_bytes_needs(b"").is_empty());
    }

    #[test]
    fn a_controls_icon_name_is_a_themes_picture() {
        let icon = ["icon".to_owned()];
        assert!(names_icon(Some(&icon), "name"));
        assert!(!names_icon(Some(&icon), "source"));
        assert!(!names_icon(None, "name"));
        let deeper = ["icon".to_owned(), "name".to_owned()];
        assert!(!names_icon(Some(&deeper), "name"));
    }

    #[test]
    fn the_characters_of_what_is_written_are_kept_once_in_order() {
        let mut w = Walk::default();
        w.text("ba");
        w.text("ab\u{e88a}");
        assert_eq!(w.characters.into_iter().collect::<String>(), "ab\u{e88a}");
    }

    #[test]
    fn a_binding_says_what_it_collates_translates_and_draws() {
        let scanned = |text| scan(text, &HashMap::new()).unwrap();
        assert!(scanned("a.name.localeCompare(b.name)").collates);
        assert!(!scanned("a.name < b.name").collates);
        assert!(!scanned(r#"qsTr("Save")"#).computes_translation);
        assert!(!scanned(r#"qsTranslate("Main", "Save")"#).computes_translation);
        assert!(scanned("qsTr(key)").computes_translation);
        assert!(scanned(r#"qsTranslate(context, "Save")"#).computes_translation);
        assert!(scanned("t(message)").computes_translation);
        assert!(!scanned("t`Save ${name}`").computes_translation);
        assert!(scanned("t`Save ${name}`").translates);
        // Where the argument is, in bytes into the binding's text.
        assert_eq!(scanned("String.fromCodePoint(0xe88a)").glyphs, [21]);
        assert!(scanned("text.charCodeAt(0)").glyphs.is_empty());
        assert_eq!(scanned("`${n} \u{20ac}`").texts, ["", " \u{20ac}"]);
    }

    #[test]
    fn a_script_says_which_types_it_names_of_the_modules_it_imports() {
        let types = |text: &str| {
            let front = ljos_front::project::Project::default();
            let read = read_script(&crate::script::lower("k.js", "k.js", text, &front).source);
            let named = |(module, ty): (String, Option<String>)| {
                format!("{module}.{}", ty.as_deref().unwrap_or("*"))
            };
            read.types.into_iter().map(named).collect::<Vec<_>>()
        };
        // Whether the import is on the script's first line or not.
        assert_eq!(
            types(
                ".import QtQuick.Controls 2.15 as C\n.import QtQuick as Q\n\
                 function is(o) { return o instanceof C.Button || o instanceof Q.Item }\n"
            ),
            ["QtQuick.Item", "QtQuick.Controls.Button"]
        );
        // The type is what is named, not its enum's key.
        assert_eq!(
            types(".pragma library\n.import QtQuick as Q\nvar mid = Q.Text.AlignHCenter\n"),
            ["QtQuick.Text"]
        );
        assert_eq!(
            types(".import QtQuick as Q\nfunction is(o, name) { return o instanceof Q[name] }\n"),
            ["QtQuick.*"]
        );
        // Two comparisons in JavaScript, a type argument in TypeScript.
        assert_eq!(
            types(
                ".import QtQuick as Q\nfunction of(a, c) { return a < Q.Text.AlignLeft > (c) }\n"
            ),
            ["QtQuick.Text"]
        );
        // One it only imports, and one that does not parse.
        assert!(types(".import QtQuick as Q\nvar n = 1\n").is_empty());
        assert_eq!(types(".import QtQuick as Q\nvar = Q.Item\n"), ["QtQuick.*"]);
    }

    #[test]
    fn a_script_says_what_it_translates_parsed_or_not() {
        assert!(read_script(r#"function label() { return qsTr("Save") }"#).translates);
        assert!(read_script("export const m = msg`Save`").translates);
        assert!(!read_script(r#"var t = 1; var s = "Save""#).translates);
        assert!(read_script("var c = String.fromCharCode(code)").glyphs);
        assert!(read_script("names.sort((a, b) => a.localeCompare(b))").collates);
    }

    #[test]
    fn a_quoted_string_s_escapes_are_its_characters() {
        assert_eq!(
            quoted(r#"x = "\u{e88a}" + '' + "\x41\n""#),
            ["\u{e88a}", "\u{e88a}", "A\n"]
        );
        assert_eq!(quoted(r#""\uD83D\uDE00""#), ["\u{1F600}"]);
        // An escape that is none is the character after the `\`.
        assert_eq!(quoted(r#""a\u{zz}b""#), ["au{zz}b"]);
    }
}
